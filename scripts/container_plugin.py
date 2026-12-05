#!/usr/bin/env python3
"""An interpreted image run by podman as an Edgeslot plugin (faz-5/03).

node-red (Node.js; does not convert, D-080) is packaged with
`edgeslot import --container` and installed next to nats (imported, static)
in one slots folder under `edgeslotd run`. Checked and measured:

  start      edgeslotd start until node-red answers HTTP on 1880
  memory     container-run + edgeslotd; conmon and the podman API service;
             the container (podman stats)
  crash      `podman kill` of the container: only node-red restarts (nats
             keeps its pid), back on 1880 after N s
  stop       edgeslotd stop removes the container

Needs: podman with its API service on /run/podman/podman.sock (made
accessible to the plugin's user here with chmod 666, a test shortcut: on a
device use a group), mirror.gcr.io reachable. x86 numbers, not a board.

Usage: python3 scripts/container_plugin.py [--out results/<file>.json] [--bin-dir target/release]
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SOCKET = "/run/podman/podman.sock"
NODE_RED = "nodered/node-red:4.0.5"
NATS = "mirror.gcr.io/library/nats:2.10-alpine"


def sh(cmd, **kw):
    return subprocess.run(cmd, capture_output=True, text=True, **kw)


def http_up(url, timeout):
    t0 = time.monotonic()
    while time.monotonic() - t0 < timeout:
        try:
            urllib.request.urlopen(url, timeout=1).read(1)
            return time.monotonic() - t0
        except OSError:
            time.sleep(0.1)
    return None


def rss_kb(pid):
    try:
        for line in open(f"/proc/{pid}/status"):
            if line.startswith("VmRSS:"):
                return int(line.split()[1])
    except (OSError, ValueError):
        pass
    return 0


def pids(log, name):
    return re.findall(rf"{name} Running \{{ pid: (\d+) \}}", open(log).read())


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--bin-dir")
    a = ap.parse_args()
    if not a.bin_dir:
        sh(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool", "-p", "container-run"],
           cwd=ROOT, check=True)
    bins = os.path.abspath(a.bin_dir or os.path.join(ROOT, "target", "release"))
    es, tool, cr = (os.path.join(bins, b) for b in ("edgeslotd", "edgeslot", "container-run"))
    if not os.path.exists(SOCKET):
        sys.exit(f"container_plugin: {SOCKET} missing: start `podman system service --time=0`")
    os.chmod(SOCKET, 0o666)
    w = tempfile.mkdtemp(prefix="es-container-")
    os.chmod(w, 0o755)
    checks, res = {}, {}
    daemon = None
    try:
        sh([es, "keygen", "k"], cwd=w, check=True)
        os.makedirs(os.path.join(w, "trust"))
        shutil.copy(os.path.join(w, "k.pub"), os.path.join(w, "trust"))
        key, trust, root = os.path.join(w, "k.key"), os.path.join(w, "trust"), os.path.join(w, "slots")
        sh(["podman", "pull", "-q", "docker.io/" + NODE_RED], check=True)  # not part of the start time
        for src, extra in ((NODE_RED, ["--container", cr]), (NATS, ["--arch", "x86_64"])):
            pkg = os.path.join(w, src.split("/")[-1].split(":")[0] + ".slot")
            p = sh([tool, "import", src, "-o", pkg, "--sign", key, *extra])
            if p.returncode != 0:
                sys.exit(f"import {src}: {p.stderr}")
            sh([es, "install", pkg, "--root", root, "--trust", trust], check=True)
        res["package_bytes"] = os.path.getsize(os.path.join(w, "node-red.slot"))
        log = os.path.join(w, "run.log")
        t0 = time.monotonic()
        daemon = subprocess.Popen([es, "run", root, "--state-dir", os.path.join(w, "state")],
                                  stdout=open(log, "w"), stderr=subprocess.STDOUT)
        up = http_up("http://127.0.0.1:1880/", 120)
        checks["node_red_up"] = up is not None
        res["start_ms"] = round((time.monotonic() - t0) * 1000) if up is not None else None
        time.sleep(3)
        nr, nats = pids(log, "node-red"), pids(log, "nats")
        conmon = int(sh(["podman", "inspect", "-f", "{{.State.ConmonPid}}", "edgeslot-node-red"]).stdout.strip() or 0)
        mem = sh(["podman", "stats", "--no-stream", "--format", "{{.MemUsage}}", "edgeslot-node-red"]).stdout.strip()
        service = sh(["pgrep", "-f", "podman system service"]).stdout.split()
        res["rss_kb"] = {"container_run": rss_kb(int(nr[-1])) if nr else 0, "edgeslotd": rss_kb(daemon.pid),
                         "conmon": rss_kb(conmon), "podman_service": rss_kb(int(service[0])) if service else 0,
                         "nats": rss_kb(int(nats[-1])) if nats else 0}
        res["container_memory"] = mem.split("/")[0].strip()
        # Crash: the container dies; only node-red restarts.
        sh(["podman", "kill", "edgeslot-node-red"])
        t1 = time.monotonic()
        time.sleep(0.5)
        back = http_up("http://127.0.0.1:1880/", 120)
        res["crash_back_seconds"] = round(time.monotonic() - t1, 2) if back is not None else None
        time.sleep(1)
        checks["node_red_restarted"] = back is not None and len(pids(log, "node-red")) == 2
        checks["nats_untouched"] = pids(log, "nats") == nats and len(nats) == 1
        daemon.terminate()
        daemon.wait(30)
        daemon = None
        left = sh(["podman", "ps", "-a", "--format", "{{.Names}}"]).stdout.split()
        checks["container_removed_on_stop"] = "edgeslot-node-red" not in left
    finally:
        if daemon:
            daemon.kill()
        sh(["podman", "rm", "-f", "edgeslot-node-red"])
        shutil.rmtree(w, ignore_errors=True)
    out = {"step": "faz-5/03-podman-eklenti",
           "machine": f"x86_64 container ({os.uname().release}), {sh(['podman', '--version']).stdout.strip()}; board: ölçülmedi",
           "note": "start_ms: edgeslotd start until node-red answers on 1880 (image already pulled)",
           **res, "checks": checks, "passed": all(checks.values()) and len(checks) == 4}
    text = json.dumps(out, indent=2, ensure_ascii=False)
    print(text)
    if a.out:
        open(a.out, "w").write(text + "\n")
    return 0 if out["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
