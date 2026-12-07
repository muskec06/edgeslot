#!/usr/bin/env python3
"""A serial port on the container path (faz-15/02, D-128), end to end with
podman: a pty (root:dialout 0660, as udev makes a USB adapter) is passed by
a compose file as /dev/ttyACM0 to node-red (an interpreted image: the
container path). `edgeslot import-compose --container`, `edgeslotd install`
and `run`; then the container's /dev/ttyACM0 must be the pty's node with its
group (a pty cannot be written outside its own devpts, so the data path
is checked natively by serial_at_check.py; container-run's refusal of an
ungranted device by its unit test).

Usage: sudo python3 scripts/container_device_check.py [--out results/<file>.json] [--bin-dir target/release]
       [--image nodered/node-red:4.0] [--label L]
Needs root, podman and its API service on /run/podman/podman.sock, network
for the pull. Board: not measured (no USB adapter, D-049).
"""
import argparse
import grp
import json
import os
import select
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import tty

import engine_sock  # scripts/engine_sock.py

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SOCK = "/run/podman/podman.sock"
AT = "/dev/ttyACM0"


def port_open(p):
    try:
        with socket.create_connection(("127.0.0.1", p), timeout=0.5):
            return True
    except OSError:
        return False


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--bin-dir")
    ap.add_argument("--image", default="nodered/node-red:4.0")
    ap.add_argument("--label", default="container")
    a = ap.parse_args()
    if not a.bin_dir:
        subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool",
                        "-p", "container-run"], cwd=ROOT, check=True)
    bins = os.path.abspath(a.bin_dir or os.path.join(ROOT, "target", "release"))
    es, tool = os.path.join(bins, "edgeslotd"), os.path.join(bins, "edgeslot")
    if not os.path.exists(SOCK):
        sys.exit(f"container_device_check: {SOCK} missing: start `podman system service --time=0`")
    engine_sock.group_socket(SOCK)
    arch = os.uname().machine
    master, slave = os.openpty()
    tty.setraw(slave)
    host = os.ttyname(slave)
    try:
        gid = grp.getgrnam("dialout").gr_gid
    except KeyError:
        gid = 20
    os.chown(host, 0, gid)
    os.chmod(host, 0o660)
    w = tempfile.mkdtemp(prefix="es-cdev-")
    os.chmod(w, 0o755)
    res = {"step": "faz-15/02-container-aygit", "image": a.image, "host_device": "pty slave (root:dialout 0660)",
           "at": AT}
    got = b""
    try:
        subprocess.run([es, "keygen", "k"], cwd=w, check=True, capture_output=True)
        os.makedirs(os.path.join(w, "trust"))
        shutil.copy(os.path.join(w, "k.pub"), os.path.join(w, "trust"))
        c = os.path.join(w, "compose")
        os.makedirs(c)
        open(os.path.join(c, "docker-compose.yml"), "w").write(f"""services:
  node-red:
    image: {a.image}
    ports: ["1880:1880"]
    devices:
      - {host}:{AT}
""")
        out = os.path.join(w, "out")
        p = subprocess.run([tool, "import-compose", os.path.join(c, "docker-compose.yml"), "-o", out,
                            "--sign", os.path.join(w, "k.key"), "--arch", arch,
                            "--container", os.path.join(bins, "container-run")],
                           capture_output=True, text=True, timeout=1800)
        res["import_rc"] = p.returncode
        res["import_errors"] = [l for l in p.stderr.splitlines() if "edgeslot:" in l][:3]
        if p.returncode == 0:
            manifest = subprocess.run(["tar", "-xOf", os.path.join(out, "node-red.slot"), "slot.toml"],
                                      capture_output=True, text=True).stdout
            res["serial_line"] = next((l for l in manifest.splitlines() if l.startswith("serial")), None)
            root, state = os.path.join(w, "slots"), os.path.join(w, "state")
            subprocess.run([es, "install", os.path.join(out, "node-red.slot"), "--root", root,
                            "--trust", os.path.join(w, "trust")], check=True, capture_output=True)
            d = subprocess.Popen([es, "run", root, "--state-dir", state],
                                 stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
            t0 = time.monotonic()
            while time.monotonic() - t0 < 300 and not port_open(1880):
                time.sleep(1)
            res["port_1880_s"] = round(time.monotonic() - t0, 1) if port_open(1880) else None
            ex = subprocess.run(["podman", "exec", "-u", "root", "edgeslot-node-red", "sh", "-c",
                                 f"stat -c '%t:%T %G %a' {AT}; echo hello-device > {AT}"],
                                capture_output=True, text=True, timeout=60)
            res["in_container"] = (ex.stdout + ex.stderr).strip()[:200]
            st = os.stat(host)
            res["host_node"] = f"{os.major(st.st_rdev):x}:{os.minor(st.st_rdev):x}"
            t1 = time.monotonic()
            while time.monotonic() - t1 < 10 and b"\n" not in got:
                r, _, _ = select.select([master], [], [], 0.5)
                if r:
                    got += os.read(master, 256)
            d.terminate()
            _, err = d.communicate(timeout=60)
            res["daemon_errors"] = [l for l in err.splitlines() if "error" in l.lower()][:3]
    finally:
        subprocess.run(["podman", "rm", "-f", "edgeslot-node-red"], capture_output=True)
        shutil.rmtree(w, ignore_errors=True)
        os.close(master)
        os.close(slave)
    res["read"] = got.decode(errors="replace").strip()
    # A pty node only works inside its own devpts: in the container the
    # write fails (EIO), unlike a USB adapter's node. The check is that the
    # granted node, with its group, is the container's /dev/ttyACM0; the
    # data path is the native one's (serial_at_check.py).
    node = (res.get("in_container") or "").splitlines()
    res["read_note"] = "a pty slave cannot be written outside its devpts; a USB adapter can (board: ölçülmedi)"
    res["passed"] = (res.get("import_rc") == 0 and bool(res.get("serial_line"))
                     and res.get("port_1880_s") is not None and bool(node)
                     and node[0] == f"{res.get('host_node')} dialout 660")
    res["machine"] = f"{arch} {a.label} ({os.uname().release}); board: ölçülmedi"
    text = json.dumps(res, indent=1, ensure_ascii=False)
    print(text)
    if a.out:
        open(a.out, "w").write(text + "\n")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
