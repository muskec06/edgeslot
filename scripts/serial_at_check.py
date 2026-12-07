#!/usr/bin/env python3
"""Compose `devices` to a serial port at a path (faz-13/04, D-122), end to
end: a pty stands in for a USB serial adapter (no board, D-049). A compose
file passes its slave as `/dev/ttyACM0` to a busybox service that writes to
it; `edgeslot import-compose`, `edgeslotd install` and `edgeslotd run`, then
the master must read what the plugin wrote.

Usage: sudo python3 scripts/serial_at_check.py [--out results/<file>.json] [--bin-dir target/release] [--label L]
Needs root (a private /dev) and network for the pull. This machine's arch; board: not measured.
"""
import argparse
import grp
import json
import os
import select
import shutil
import subprocess
import sys
import tempfile
import time
import tty

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BUSYBOX = "mirror.gcr.io/library/busybox:1.36"
AT = "/dev/ttyACM0"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--bin-dir")
    ap.add_argument("--label", default="container")
    a = ap.parse_args()
    if not a.bin_dir:
        subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool"],
                       cwd=ROOT, check=True)
    bins = os.path.abspath(a.bin_dir or os.path.join(ROOT, "target", "release"))
    es, tool = os.path.join(bins, "edgeslotd"), os.path.join(bins, "edgeslot")
    arch = os.uname().machine
    master, slave = os.openpty()
    tty.setraw(slave)
    host = os.ttyname(slave)
    try:
        gid = grp.getgrnam("dialout").gr_gid
    except KeyError:
        gid = 20
    # A USB adapter's node: root:dialout 0660, as udev makes it.
    os.chown(host, 0, gid)
    os.chmod(host, 0o660)
    w = tempfile.mkdtemp(prefix="es-serial-at-")
    os.chmod(w, 0o755)
    res = {"step": "faz-13/04-devices", "image": BUSYBOX, "host_device": "pty slave (root:dialout 0660)",
           "at": AT}
    got = b""
    try:
        subprocess.run([es, "keygen", "k"], cwd=w, check=True, capture_output=True)
        os.makedirs(os.path.join(w, "trust"))
        shutil.copy(os.path.join(w, "k.pub"), os.path.join(w, "trust"))
        compose = os.path.join(w, "docker-compose.yml")
        with open(compose, "w") as f:
            f.write(f"""services:
  reader:
    image: {BUSYBOX}
    command: ["sh", "-c", "echo hello-serial > {AT}; ls /dev; sleep 60"]
    devices:
      - {host}:{AT}
""")
        out = os.path.join(w, "out")
        p = subprocess.run([tool, "import-compose", compose, "-o", out, "--sign", os.path.join(w, "k.key"),
                            "--arch", arch], capture_output=True, text=True, timeout=900)
        res["import_rc"] = p.returncode
        res["import_notes"] = [l for l in p.stderr.splitlines() if "device" in l or "serial" in l][:5]
        manifest = ""
        if p.returncode == 0:
            pkg = os.path.join(out, "reader.slot")
            subprocess.run([es, "install", pkg, "--root", os.path.join(w, "r"),
                            "--trust", os.path.join(w, "trust")], check=True, capture_output=True)
            for root, _, files in os.walk(os.path.join(w, "r")):
                if "slot.toml" in files:
                    manifest = open(os.path.join(root, "slot.toml")).read()
                    break
            d = subprocess.Popen([es, "run", os.path.join(w, "r"), "--state-dir", os.path.join(w, "s")],
                                 stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
            t0 = time.monotonic()
            while time.monotonic() - t0 < 20 and b"\n" not in got:
                r, _, _ = select.select([master], [], [], 0.5)
                if r:
                    got += os.read(master, 256)
            res["read_after_s"] = round(time.monotonic() - t0, 2) if got else None
            d.terminate()
            _, err = d.communicate(timeout=15)
            res["daemon_errors"] = [l for l in err.splitlines() if "error" in l.lower()][:5]
        res["serial_line"] = next((l.strip() for l in manifest.splitlines() if l.startswith("serial")), None)
    finally:
        shutil.rmtree(w, ignore_errors=True)
        os.close(master)
        os.close(slave)
    res["read"] = got.decode(errors="replace").strip()
    res["passed"] = (res.get("import_rc") == 0 and res["read"] == "hello-serial"
                     and (res["serial_line"] or "").find(f'at = "{AT}"') >= 0)
    res["machine"] = f"{arch} {a.label} ({os.uname().release}); board: ölçülmedi"
    text = json.dumps(res, indent=1, ensure_ascii=False)
    print(text)
    if a.out:
        open(a.out, "w").write(text + "\n")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
