#!/usr/bin/env python3
"""install.sh under a real init system, in a full-system VM.

The container that runs the other checks has no init, so the services
install.sh writes (edgeslotd and edgeslot-agent) were never started by
one. Here a VM with its own kernel and a real init boots twice: Debian 12
(systemd) or Alpine 3.20 (OpenRC, services under supervise-daemon):

  boot 1  install.sh --from <release files> --repo <host repo> --want meter
          (the services are enabled and started; the agent installs meter)
  boot 2  after a reboot: both services active and enabled, meter running;
          the host publishes meter 1.1.0 and the agent installs it; the
          runtime is killed with SIGKILL and its service restarts it;
          install.sh --uninstall --purge stops and removes everything

The VM is x86_64 (qemu TCG, no KVM; init behaviour does not depend on the
architecture). Release files are built with a throwaway key; the
repository is served from here (10.0.2.2 inside the VM). Timings are
emulated, not board numbers.

Usage: python3 scripts/vm_init.py [--distro debian|alpine] [--out results/<file>.json] [--keep]
Needs: mke2fs, qemu-system-x86_64, chroot (root); debootstrap and
deb.debian.org for Debian, dl-cdn.alpinelinux.org for Alpine (the first run
builds and caches the root file system; Alpine's from the official
minirootfs, checked against its SHA-256, packages verified by apk).
"""
import argparse
import functools
import glob
import hashlib
import http.server
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ALPINE = "https://dl-cdn.alpinelinux.org/alpine/v3.20"
TARGET = "x86_64-unknown-linux-musl"

GUEST = r"""#!/bin/sh
# Runs at every boot (edgeslot-gate.service); the stage survives the reboot.
say() { echo "@@ $*" > /dev/ttyS0; }
running() { grep -qx "$1" /proc/[0-9]*/comm 2>/dev/null; }
pid_of() { for p in /proc/[0-9]*; do [ "$(cat $p/comm 2>/dev/null)" = "$1" ] && { echo ${p#/proc/}; return; }; done; echo 0; }
ms() { awk '{ printf "%d", $1 * 1000 }' /proc/uptime; }
if [ -d /run/systemd/system ]; then
    active() { systemctl is-active "$1"; }
    enabled() { systemctl is-enabled "$1"; }
    off() { systemctl "$1"; }
else
    active() { rc-service "$1" status >/dev/null 2>&1 && echo active || echo inactive; }
    enabled() { rc-update show default | grep -qw "$1" && echo enabled || echo disabled; }
    off() { "$1"; }
fi
lib=/var/lib/edgeslot
stage=$(cat /gate/stage 2>/dev/null || echo 1)
if [ "$stage" = 1 ]; then
    say "boot1 pid1=$(cat /proc/1/comm) kernel=$(uname -r)"
    t0=$(ms)
    sh /gate/install.sh --from /gate/dist --repo @REPO@ --want meter --every 2 > /gate/install.log 2>&1
    say "install rc=$? ms=$(( $(ms) - t0 ))"
    sed 's/^/@@ log: /' /gate/install.log > /dev/ttyS0
    echo 2 > /gate/stage
    sync
    off reboot
    exit 0
fi
say "boot2 uptime=$(cut -d' ' -f1 /proc/uptime)"
for s in edgeslotd edgeslot-agent; do
    say "service $s $(active $s) $(enabled $s)"
done
i=0; while ! running meter && [ $i -lt 60 ]; do sleep 1; i=$((i + 1)); done
say "meter $(readlink $lib/slots/meter/current) running=$(running meter && echo yes || echo no)"
set -- $(grep VmRSS /proc/$(pid_of edgeslotd)/status); say "rss edgeslotd=$2"
set -- $(grep VmRSS /proc/$(pid_of edgeslot)/status); say "rss agent=$2"
nnp() { sed -n 's/^NoNewPrivs:[[:space:]]*//p' /proc/$1/status; }
bnd() { sed -n 's/^CapBnd:[[:space:]]*//p' /proc/$1/status; }
say "hardening agent_nnp=$(nnp $(pid_of edgeslot)) agent_bnd=$(bnd $(pid_of edgeslot)) runtime_bnd=$(bnd $(pid_of edgeslotd)) all_bnd=$(bnd 1)"
say "READY2"
t0=$(ms); i=0
while [ "$(readlink $lib/slots/meter/current)" != "1.1.0" ] && [ $i -lt 300 ]; do sleep 1; i=$((i + 1)); done
say "update $(readlink $lib/slots/meter/current) ms=$(( $(ms) - t0 )) running=$(running meter && echo yes || echo no)"
old=$(pid_of edgeslotd)
kill -9 "$old"
t0=$(ms); i=0
while { new=$(pid_of edgeslotd); [ "$new" = "$old" ] || [ "$new" = 0 ] || ! running meter; } && [ $i -lt 60 ]; do
    sleep 1; i=$((i + 1))
done
say "restart old=$old new=$new $(active edgeslotd) meter=$(running meter && echo yes || echo no) ms=$(( $(ms) - t0 ))"
sh /gate/install.sh --uninstall --purge > /gate/uninstall.log 2>&1
say "uninstall rc=$?"
sed 's/^/@@ log: /' /gate/uninstall.log > /dev/ttyS0
say "after $(active edgeslotd) $(active edgeslot-agent) lib=$([ -e $lib ] && echo left || echo gone) unit=$([ -e /etc/systemd/system/edgeslotd.service ] || [ -e /etc/init.d/edgeslotd ] && echo left || echo gone) bin=$([ -e /usr/local/bin/edgeslotd ] && echo left || echo gone) plugins=$(running meter && echo left || echo gone)"
say "DONE"
off poweroff
"""

UNIT = """[Unit]
Description=Edgeslot init check (scripts/vm_init.py)
After=network-online.target
Wants=network-online.target

[Service]
Type=oneshot
ExecStart=/bin/sh /gate/guest.sh

[Install]
WantedBy=multi-user.target
"""


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        pass


def run(cmd, **kw):
    return subprocess.run(cmd, check=True, capture_output=True, text=True, **kw)


def cache(distro):
    return os.path.join(tempfile.gettempdir(), f"edgeslot-vm-{distro}")


def debian_rootfs():
    base = os.path.join(cache("debian"), "rootfs")
    if not glob.glob(os.path.join(base, "boot", "vmlinuz-*")):
        os.makedirs(cache("debian"), exist_ok=True)
        shutil.rmtree(base, ignore_errors=True)
        print("vm_init: building the Debian root file system (debootstrap)", file=sys.stderr)
        run(["debootstrap", "--variant=minbase",
             "--include=systemd,systemd-sysv,udev,linux-image-amd64,iproute2,ca-certificates",
             "bookworm", base, "https://deb.debian.org/debian"])
    return base


def alpine_rootfs():
    """The official minirootfs (SHA-256 checked) plus openrc and linux-virt,
    installed by its own apk (signatures checked with its keys)."""
    c = cache("alpine")
    base = os.path.join(c, "rootfs")
    if os.path.exists(os.path.join(base, "boot", "vmlinuz-virt")):
        return base
    os.makedirs(c, exist_ok=True)
    shutil.rmtree(base, ignore_errors=True)
    print("vm_init: building the Alpine root file system", file=sys.stderr)
    rel = f"{ALPINE}/releases/x86_64"
    latest = urllib.request.urlopen(f"{rel}/latest-releases.yaml").read().decode()
    name = re.search(r"alpine-minirootfs-[0-9.]+-x86_64\.tar\.gz", latest).group(0)
    tar = os.path.join(c, name)
    urllib.request.urlretrieve(f"{rel}/{name}", tar)
    want = urllib.request.urlopen(f"{rel}/{name}.sha256").read().decode().split()[0]
    if hashlib.sha256(open(tar, "rb").read()).hexdigest() != want:
        sys.exit(f"vm_init: {name}: SHA-256 mismatch")
    os.makedirs(base)
    run(["tar", "-xzf", tar, "-C", base])
    shutil.copy("/etc/resolv.conf", os.path.join(base, "etc", "resolv.conf"))
    open(os.path.join(base, "etc/apk/repositories"), "w").write(f"{ALPINE}/main\n{ALPINE}/community\n")
    env = {"PATH": "/usr/sbin:/usr/bin:/sbin:/bin"}
    for k in ("HTTPS_PROXY", "https_proxy"):
        if os.environ.get(k):
            env[k] = os.environ[k]
    # A host CA bundle (an HTTPS proxy's) is visible to apk only during the install.
    ca = os.environ.get("SSL_CERT_FILE")
    if ca and os.path.exists(ca):
        shutil.copy(ca, os.path.join(base, "tmp", "host-ca.crt"))
        env["SSL_CERT_FILE"] = "/tmp/host-ca.crt"
    try:
        run(["chroot", base, "/sbin/apk", "add", "-q", "alpine-base", "openrc", "linux-virt"], env=env)
    finally:
        if os.path.exists(os.path.join(base, "tmp", "host-ca.crt")):
            os.remove(os.path.join(base, "tmp", "host-ca.crt"))
    return base


def write(root, rel, text, mode=0o644):
    p = os.path.join(root, rel.lstrip("/"))
    os.makedirs(os.path.dirname(p), exist_ok=True)
    if os.path.lexists(p):
        os.remove(p)  # the tree is hard-linked to the cached one
    with open(p, "w") as f:
        f.write(text)
    os.chmod(p, mode)


def link(root, rel, target):
    p = os.path.join(root, rel.lstrip("/"))
    os.makedirs(os.path.dirname(p), exist_ok=True)
    if os.path.lexists(p):
        os.remove(p)
    os.symlink(target, p)


def meter(w, es, testee, key, version):
    src = os.path.join(w, f"meter-{version}")
    os.makedirs(src)
    with open(os.path.join(src, "slot.toml"), "w") as f:
        f.write(f'name = "meter"\nversion = "{version}"\nexec = "meter"\nargs = ["sleep"]\n\n'
                '[health]\nstable_seconds = 2\n')
    out = src + ".slot"
    run([es, "pack", src, "-o", out, "--bin", testee, "--sign", key])
    return out


def parse(lines):
    at = {}
    for ln in lines:
        if ln.startswith("@@ ") and not ln.startswith("@@ log:"):
            word, _, rest = ln[3:].partition(" ")
            if word == "service":
                name, _, rest = rest.partition(" ")
                word = f"service {name}"
            at.setdefault(word, {}).update(
                dict(kv.split("=", 1) if "=" in kv else (kv, True) for kv in rest.split()))
    return at


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--distro", default="debian", choices=["debian", "alpine"])
    ap.add_argument("--out")
    ap.add_argument("--keep", action="store_true")
    a = ap.parse_args()
    run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool"], cwd=ROOT)
    run(["cargo", "build", "-q", "--release", "--target", TARGET, "-p", "edgeslotd", "--bin", "edgeslot-testee"],
        cwd=ROOT)
    es, tool = (os.path.join(ROOT, "target/release", b) for b in ("edgeslotd", "edgeslot"))
    testee = os.path.join(ROOT, "target", TARGET, "release/edgeslot-testee")
    base = debian_rootfs() if a.distro == "debian" else alpine_rootfs()
    w = tempfile.mkdtemp(prefix="es-vminit-")
    lines, qemu = [], None
    try:
        run([es, "keygen", os.path.join(w, "rel")])
        key = os.path.join(w, "rel.key")
        dist = os.path.join(w, "dist")
        run(["bash", "scripts/release.sh", "--key", key, "--out", dist, "--targets", TARGET], cwd=ROOT)
        repo = os.path.join(w, "repo")
        run([tool, "repo", "add", repo, meter(w, es, testee, key, "1.0.0"), "--sign", key])
        srv = http.server.ThreadingHTTPServer(("0.0.0.0", 0), functools.partial(Quiet, directory=repo))
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        port = srv.server_address[1]

        guest = os.path.join(w, "root")
        run(["cp", "-al", base, guest])
        write(guest, "/etc/hostname", "edgeslot-vm\n")
        if a.distro == "debian":
            write(guest, "/etc/systemd/network/10-wired.network", "[Match]\nName=en* eth*\n\n[Network]\nDHCP=yes\n")
            wants = "/etc/systemd/system/multi-user.target.wants"
            link(guest, f"{wants}/systemd-networkd.service", "/lib/systemd/system/systemd-networkd.service")
            link(guest, "/etc/systemd/system/network-online.target.wants/systemd-networkd-wait-online.service",
                 "/lib/systemd/system/systemd-networkd-wait-online.service")
            write(guest, "/etc/systemd/system/edgeslot-gate.service", UNIT)
            link(guest, f"{wants}/edgeslot-gate.service", "/etc/systemd/system/edgeslot-gate.service")
            kernel = sorted(glob.glob(os.path.join(base, "boot", "vmlinuz-*")))[-1]
            initrd = sorted(glob.glob(os.path.join(base, "boot", "initrd.img-*")))[-1]
            append = "root=/dev/vda rw console=ttyS0 quiet"
        else:
            write(guest, "/etc/network/interfaces",
                  "auto lo\niface lo inet loopback\n\nauto eth0\niface eth0 inet dhcp\n")
            write(guest, "/etc/fstab", "/dev/vda / ext4 rw 0 1\n")
            for level, svcs in (("sysinit", ["devfs", "dmesg", "mdev", "hwdrivers"]),
                                ("boot", ["modules", "sysctl", "hostname", "bootmisc", "networking"]),
                                ("default", ["local"]), ("shutdown", ["mount-ro", "killprocs"])):
                for v in svcs:
                    link(guest, f"/etc/runlevels/{level}/{v}", f"/etc/init.d/{v}")
            # local runs /etc/local.d/*.start at the end of the default runlevel.
            write(guest, "/etc/local.d/edgeslot-gate.start", "#!/bin/sh\n(sh /gate/guest.sh &)\n", 0o755)
            kernel = os.path.join(base, "boot", "vmlinuz-virt")
            initrd = os.path.join(base, "boot", "initramfs-virt")
            append = "root=/dev/vda rootfstype=ext4 modules=ext4,virtio_blk rw console=ttyS0 quiet"
        write(guest, "/gate/guest.sh", GUEST.replace("@REPO@", f"http://10.0.2.2:{port}"), 0o755)
        shutil.copytree(dist, os.path.join(guest, "gate", "dist"))
        shutil.copy(os.path.join(ROOT, "scripts", "install.sh"), os.path.join(guest, "gate", "install.sh"))
        img = os.path.join(w, "disk.img")
        run(["mke2fs", "-q", "-t", "ext4", "-d", guest, img, "2G"])

        t0 = time.monotonic()
        qemu = subprocess.Popen(
            ["qemu-system-x86_64", "-accel", "tcg,thread=multi", "-cpu", "max", "-smp", "2", "-m", "1024",
             "-nographic", "-kernel", kernel, "-initrd", initrd,
             "-append", append,
             "-drive", f"file={img},format=raw,if=virtio",
             "-netdev", "user,id=n0", "-device", "virtio-net-pci,netdev=n0"],
            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, text=True, errors="replace")
        boot1_seen = None
        for ln in qemu.stdout:
            ln = ln.strip().replace("\r", "")
            if "@@ " in ln:
                ln = ln[ln.index("@@ "):]
                lines.append(ln)
                print(ln, file=sys.stderr)
                if ln.startswith("@@ boot1") and boot1_seen is None:
                    boot1_seen = time.monotonic() - t0
                if ln == "@@ READY2":
                    run([tool, "repo", "add", repo, meter(w, es, testee, key, "1.1.0"), "--sign", key])
            if time.monotonic() - t0 > 1800:
                print("vm_init: timed out", file=sys.stderr)
                break
        qemu.wait(60)
        total = time.monotonic() - t0
        srv.shutdown()
    finally:
        if qemu and qemu.poll() is None:
            qemu.kill()
        if a.keep:
            print(f"vm_init: kept {w}", file=sys.stderr)
        else:
            shutil.rmtree(w, ignore_errors=True)
    at = parse(lines)
    g = lambda k, f, d=None: at.get(k, {}).get(f, d)  # noqa: E731
    checks = {
        "pid1_is_the_init": g("boot1", "pid1") == ("systemd" if a.distro == "debian" else "init"),
        "install_ok": g("install", "rc") == "0",
        "services_active_after_reboot": all(
            at.get(f"service {s}", {}).get("active") and at.get(f"service {s}", {}).get("enabled")
            for s in ("edgeslotd", "edgeslot-agent")),
        "meter_running_after_reboot": g("meter", "running") == "yes",
        # systemd only: the units' sandbox is in force (and all else still passes).
        "units_hardened": a.distro != "debian" or (
            g("hardening", "agent_nnp") == "1"
            and g("hardening", "agent_bnd") not in (None, g("hardening", "all_bnd"))
            and g("hardening", "runtime_bnd") not in (None, g("hardening", "all_bnd"))),
        "agent_installed_update": "1.1.0" in at.get("update", {}) and g("update", "running") == "yes",
        "runtime_restarted_by_init": g("restart", "active") is True and g("restart", "meter") == "yes"
        and g("restart", "old") != g("restart", "new"),
        "uninstall_purge_clean": g("uninstall", "rc") == "0" and all(
            at.get("after", {}).get(k) == "gone" for k in ("lib", "unit", "bin", "plugins"))
        and at.get("after", {}).get("inactive") is True,
        "done": "DONE" in at,
    }
    res = {"step": "init-check",
           "distro": "Debian 12 (systemd)" if a.distro == "debian" else "Alpine 3.20 (OpenRC, supervise-daemon)",
           "machine": "qemu-system-x86_64 TCG (emulated, no KVM) on an x86_64 container; board: not measured",
           "kernel": g("boot1", "kernel"),
           "seconds": {"to_first_boot_script": round(boot1_seen, 1) if boot1_seen else None, "total": round(total, 1)},
           "install_ms": int(g("install", "ms", 0) or 0),
           "update_after_publish_ms": int(g("update", "ms", 0) or 0),
           "restart_ms": int(g("restart", "ms", 0) or 0),
           "rss_kb": {"edgeslotd": g("rss", "edgeslotd"), "agent": g("rss", "agent")},
           "checks": checks, "passed": all(checks.values()),
           "console": [ln for ln in lines if not ln.startswith("@@ log:")]}
    text = json.dumps(res, indent=2, ensure_ascii=False)
    print(text)
    if a.out:
        open(a.out, "w").write(text + "\n")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
