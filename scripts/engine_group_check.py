#!/usr/bin/env python3
"""Checks the podman.socket drop-in of `install.sh --engine-group` (D-129)
under real systemd: the socket comes up root:edgeslot-engine 0660, a
process given the group reaches the API (GET /_ping), one without it is
refused. /run/podman is root 0700, so, as the runtime does for a plugin
(D-124), the child binds the socket to an open path in its own mount
namespace before it drops to nobody. Needs root, systemd and podman's podman.socket unit.

The drop-in text is read from scripts/install.sh, so the check follows it.

Usage: sudo python3 scripts/engine_group_check.py [--out results/<file>.json] [--label L]
"""
import argparse
import grp
import json
import os
import re
import socket
import stat
import subprocess
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DROPIN = "/etc/systemd/system/podman.socket.d/edgeslot.conf"
SOCK = "/run/podman/podman.sock"
GROUP = "edgeslot-engine"


def sh(*a):
    return subprocess.run(a, capture_output=True, text=True)


def dropin_text():
    src = open(os.path.join(ROOT, "scripts", "install.sh")).read()
    m = re.search(r"printf '(\[Socket\][^']*)' >\"\$engine_dropin\"", src)
    if not m:
        sys.exit("engine_group_check: drop-in printf not found in install.sh")
    return m.group(1).replace("\\n", "\n")


def ping_as(gids):
    """GET /_ping in a child running as nobody with supplementary `gids`."""
    r, w = os.pipe()
    pid = os.fork()
    if pid == 0:
        os.close(r)
        try:
            os.unshare(os.CLONE_NEWNS)
            subprocess.run(["mount", "--make-rprivate", "/"], check=True)
            at = "/tmp/edgeslot-engine-check.sock"
            open(at, "a").close()
            subprocess.run(["mount", "--bind", SOCK, at], check=True)
            os.setgroups(gids)
            os.setgid(65534)
            os.setuid(65534)
            s = socket.socket(socket.AF_UNIX)
            s.settimeout(10)
            s.connect(at)
            s.sendall(b"GET /_ping HTTP/1.0\r\nHost: d\r\n\r\n")
            out = s.recv(200).decode(errors="replace").split("\r\n")[0]
        except (OSError, subprocess.CalledProcessError) as e:
            out = f"error: {getattr(e, 'strerror', None) or e}"
        os.write(w, out.encode())
        os._exit(0)
    os.close(w)
    os.waitpid(pid, 0)
    out = os.read(r, 400).decode()
    os.close(r)
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--label", default="systemd")
    a = ap.parse_args()
    res = {"label": a.label, "arch": os.uname().machine,
           "date": time.strftime("%Y-%m-%d")}
    if sh("systemctl", "cat", "podman.socket").returncode != 0:
        res["detail"] = "no podman.socket unit"
        res["passed"] = False
    else:
        if sh("getent", "group", GROUP).returncode != 0:
            sh("groupadd", "-r", GROUP)
        gid = grp.getgrnam(GROUP).gr_gid
        os.makedirs(os.path.dirname(DROPIN), exist_ok=True)
        with open(DROPIN, "w") as f:
            f.write(dropin_text())
        sh("systemctl", "stop", "podman.service", "podman.socket")
        sh("systemctl", "daemon-reload")
        st = sh("systemctl", "restart", "podman.socket")
        res["socket_start"] = st.returncode == 0 and "ok" or st.stderr.strip()
        for _ in range(20):
            if os.path.exists(SOCK):
                break
            time.sleep(0.5)
        try:
            s = os.stat(SOCK)
            res["socket_group"] = grp.getgrgid(s.st_gid).gr_name
            res["socket_mode"] = oct(stat.S_IMODE(s.st_mode))
            res["folder_mode"] = oct(stat.S_IMODE(os.stat(os.path.dirname(SOCK)).st_mode))
        except OSError as e:
            res["socket_group"] = f"error: {e}"
        res["with_group"] = ping_as([gid])
        res["without_group"] = ping_as([])
        res["passed"] = (res.get("socket_group") == GROUP
                         and res.get("socket_mode") == "0o660"
                         and " 200" in res["with_group"]
                         and "denied" in res["without_group"].lower())
    text = json.dumps(res, indent=1, ensure_ascii=False)
    print(text)
    if a.out:
        with open(a.out, "w") as f:
            f.write(text + "\n")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
