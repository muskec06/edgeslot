#!/usr/bin/env python3
"""Imported images under edgeslotd vs the same images in Docker (faz-4/07, faz-5/02).

For each case: `edgeslot import` the image, install the package, start
`edgeslotd run` and time until the service accepts TCP connections; then
the same image with `docker run --network host` and the same command.
Measured: start time to an open port, resident memory after a few seconds
(plugin + edgeslotd; container process + its containerd-shim), disk
(installed version folder; image size as Docker reports it). Images come
from mirror.gcr.io / quay.io (no Docker Hub rate limit).

Usage: python3 scripts/import_compare.py [--out results/<file>.json] [--bin-dir target/release] [--only a,b] [--label "<machine>"]
Needs: docker (daemon running), tar.
"""
import argparse
import json
import os
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

CASES = [
    {"name": "nats", "image": "mirror.gcr.io/library/nats:2.10-alpine", "port": 4222,
     "import_args": [], "docker_cmd": []},
    # An exporter reads the host's /sys and /proc: the sandbox needs to be told.
    {"name": "node-exporter", "image": "quay.io/prometheus/node-exporter:v1.8.2", "port": 9100,
     "import_args": ["--read", "/sys", "--read", "/proc"], "docker_cmd": []},
    # The image's config needs a dashboard folder; both sides run the
    # broker with its built-in defaults on the port instead.
    {"name": "mosquitto", "image": "mirror.gcr.io/library/eclipse-mosquitto:2", "port": 1883,
     "import_args": ["--arg", "-p", "--arg", "1883"], "docker_cmd": ["mosquitto", "-p", "1883"]},
    # glibc programs (faz-5/02): the image's loader and libraries come along.
    # fluent-bit: CPU input, null output, its HTTP server on 2020.
    {"name": "fluent-bit", "image": "fluent/fluent-bit:3.1", "port": 2020,
     "import_args": [a for x in ["-i", "cpu", "-o", "null", "-H", "-P", "2020"] for a in ("--arg", x)],
     "docker_cmd": ["-i", "cpu", "-o", "null", "-H", "-P", "2020"]},
    # promtail: the image's config (port 9080, no Loki reachable: it keeps
    # retrying). The image declares no port, so the sandbox is told: --net open.
    {"name": "promtail", "image": "grafana/promtail:3.4.2", "port": 9080,
     "import_args": ["--net", "open"], "docker_cmd": []},
]


def sh(cmd, **kw):
    return subprocess.run(cmd, capture_output=True, text=True, **kw)


def wait_port(port, timeout=30):
    t0 = time.monotonic()
    while time.monotonic() - t0 < timeout:
        try:
            with socket.create_connection(("127.0.0.1", port), timeout=0.2):
                return time.monotonic() - t0
        except OSError:
            time.sleep(0.01)
    return None


def rss_kb(pid):
    try:
        for line in open(f"/proc/{pid}/status"):
            if line.startswith("VmRSS:"):
                return int(line.split()[1])
    except OSError:
        pass
    return 0


def ppid(pid):
    try:
        return int(open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split()[1])
    except (OSError, IndexError, ValueError):
        return 0


def du(path):
    total = 0
    for d, _, files in os.walk(path):
        for f in files:
            p = os.path.join(d, f)
            if not os.path.islink(p):
                total += os.path.getsize(p)
    return total


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--bin-dir")
    ap.add_argument("--only", help="comma-separated case names")
    ap.add_argument("--label", help="what the machine is (default: <arch> container)")
    a = ap.parse_args()
    if not a.bin_dir:
        sh(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool"], cwd=ROOT, check=True)
    bins = os.path.abspath(a.bin_dir or os.path.join(ROOT, "target", "release"))
    es, tool = os.path.join(bins, "edgeslotd"), os.path.join(bins, "edgeslot")
    w = tempfile.mkdtemp(prefix="es-import-")
    os.chmod(w, 0o755)
    rows = []
    try:
        sh([es, "keygen", "k"], cwd=w, check=True)
        os.makedirs(os.path.join(w, "trust"))
        shutil.copy(os.path.join(w, "k.pub"), os.path.join(w, "trust"))
        for c in [c for c in CASES if not a.only or c["name"] in a.only.split(",")]:
            r = {"name": c["name"], "image": c["image"]}
            pkg = os.path.join(w, c["name"] + ".slot")
            t0 = time.monotonic()
            imp = sh([tool, "import", c["image"], "-o", pkg, "--sign", os.path.join(w, "k.key"),
                      "--arch", "x86_64,aarch64,armv7", *c["import_args"]])
            if imp.returncode != 0:
                r["error"] = imp.stderr.strip().splitlines()[-1]
                rows.append(r)
                print(f"{c['name']}: import failed: {r['error']}", file=sys.stderr)
                continue
            r["import_seconds"] = round(time.monotonic() - t0, 1)
            r["imported"] = imp.stdout.strip()
            r["package_bytes"] = os.path.getsize(pkg)
            root = os.path.join(w, "slots-" + c["name"])
            sh([es, "install", pkg, "--root", root, "--trust", os.path.join(w, "trust")], check=True)
            log = open(os.path.join(w, c["name"] + ".log"), "w")
            t0 = time.monotonic()
            d = subprocess.Popen([es, "run", root, "--state-dir", os.path.join(w, "st-" + c["name"])],
                                 stdout=log, stderr=subprocess.STDOUT)
            up = wait_port(c["port"]) is not None and time.monotonic() - t0
            time.sleep(3)
            text = open(os.path.join(w, c["name"] + ".log")).read()
            pids = re.findall(r"Running \{ pid: (\d+) \}", text)
            e = {"start_ms": round(up * 1000) if up else None,
                 "restarts": len(pids) - 1 if pids else None,
                 "rss_kb": {"service": rss_kb(int(pids[-1])) if pids else 0, "edgeslotd": rss_kb(d.pid)},
                 "disk_bytes": du(os.path.realpath(os.path.join(root, os.listdir(root)[0], "current")))}
            d.terminate()
            d.wait(10)
            r["edgeslot"] = e
            # Docker: same image (this platform), same command.
            pull = sh(["docker", "pull", "-q", c["image"]])
            if pull.returncode != 0:
                r["docker"] = {"error": pull.stderr.strip()[-200:]}
                rows.append(r)
                continue
            size = int(sh(["docker", "image", "inspect", "-f", "{{.Size}}", c["image"]]).stdout.strip() or 0)
            t0 = time.monotonic()
            cid = sh(["docker", "run", "-d", "--rm", "--network", "host", c["image"], *c["docker_cmd"]]).stdout.strip()
            up = wait_port(c["port"]) is not None and time.monotonic() - t0
            time.sleep(3)
            pid = int(sh(["docker", "inspect", "-f", "{{.State.Pid}}", cid]).stdout.strip() or 0)
            shim = ppid(pid)
            r["docker"] = {"start_ms": round(up * 1000) if up else None,
                           "rss_kb": {"service": rss_kb(pid), "containerd_shim": rss_kb(shim)},
                           "disk_bytes": size}
            sh(["docker", "rm", "-f", cid])
            sh(["docker", "rmi", "-f", c["image"]])
            rows.append(r)
            print(f"{c['name']}: edgeslot {r['edgeslot']} docker {r['docker']}", file=sys.stderr)
    finally:
        shutil.rmtree(w, ignore_errors=True)
    dockerd = sh(["pgrep", "-x", "dockerd"]).stdout.split()
    containerd = sh(["pgrep", "-x", "containerd"]).stdout.split()
    res = {"step": "faz-4/07-docker-import, faz-5/02-glibc-import",
           "machine": f"{a.label or os.uname().machine + ' container'} ({os.uname().release}), docker {sh(['docker', 'version', '-f', '{{.Server.Version}}']).stdout.strip()}; board: ölçülmedi",
           "note": "start_ms: process start (edgeslotd run / docker run) until the port accepts; rss after 3 s",
           "daemons_rss_kb": {"dockerd": rss_kb(int(dockerd[0])) if dockerd else 0,
                              "containerd": rss_kb(int(containerd[0])) if containerd else 0},
           "cases": rows,
           "passed": all("error" not in r and r.get("edgeslot", {}).get("start_ms") is not None
                         and r["edgeslot"].get("restarts") == 0 for r in rows)}
    text = json.dumps(res, indent=2, ensure_ascii=False)
    print(text)
    if a.out:
        open(a.out, "w").write(text + "\n")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
