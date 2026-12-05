#!/usr/bin/env python3
"""The 20 convertible images of the Docker survey, imported and run as is (faz-6/05).

For each image (scripts/docker_survey.py, docs/DOCKER.md: 13 static,
5 musl, 2 glibc): `edgeslot import <ref> --arch x86_64` with no extra
options, install, `edgeslotd run` for a while, then read the slot's
run.json (state, restarts) and try the first TCP port the image exposes.

  serves       running, no restart, the exposed port accepts connections
  runs         running, no restart; the image exposes no port
  port-closed  running, but the port does not open in 20 s
  crashes      exited or restarting (the plugin log tail is kept)
  import       `edgeslot import` refused the image

Official images come from mirror.gcr.io, Prometheus images from quay.io,
the rest from Docker Hub (7 anonymous pulls).

Usage: python3 scripts/import_batch.py [--out results/<file>.json] [--bin-dir target/release] [--only a,b]
       [--import-arg=--mounts]   (faz-8/02: image folders as [[mount]]s)
With --arch armv7|aarch64 (faz-8/05) the image's ARM variant is imported
and run by the ARM build of edgeslotd (target/<triple>/release) under
qemu-user through binfmt_misc (registered here if missing): an emulation
check, not a board measurement. qemu-user has no Landlock or seccomp, so
the sandbox is reduced there (mount and net namespaces remain).

Board: not measured.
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

IMAGES = [
    # static
    ("nats", "mirror.gcr.io/library/nats:2.10-alpine"),
    ("telegraf", "mirror.gcr.io/library/telegraf:1.32-alpine"),
    ("vector", "timberio/vector:0.42.0-alpine"),
    ("node-exporter", "quay.io/prometheus/node-exporter:v1.8.2"),
    ("blackbox-exporter", "quay.io/prometheus/blackbox-exporter:v0.25.0"),
    ("pushgateway", "quay.io/prometheus/pushgateway:v1.10.0"),
    ("victoria-metrics", "victoriametrics/victoria-metrics:v1.106.1"),
    ("influxdb", "mirror.gcr.io/library/influxdb:2.7-alpine"),
    ("prometheus", "quay.io/prometheus/prometheus:v2.55.1"),
    ("loki", "grafana/loki:3.2.1"),
    ("caddy", "mirror.gcr.io/library/caddy:2-alpine"),
    ("traefik", "mirror.gcr.io/library/traefik:v3.2"),
    ("coredns", "coredns/coredns:1.11.3"),
    # musl
    ("mosquitto", "mirror.gcr.io/library/eclipse-mosquitto:2"),
    ("redis", "mirror.gcr.io/library/redis:7-alpine"),
    ("edgex-core-data", "edgexfoundry/core-data:3.1.1"),
    ("postgres", "mirror.gcr.io/library/postgres:16-alpine"),
    ("nginx", "mirror.gcr.io/library/nginx:alpine"),
    # glibc
    ("fluent-bit", "fluent/fluent-bit:3.1"),
    ("promtail", "grafana/promtail:3.4.2"),
]

RUN_SECONDS = 8

TRIPLES = {"armv7": "armv7-unknown-linux-musleabihf", "aarch64": "aarch64-unknown-linux-musl"}


def binfmt():
    """qemu-user for ARM programs, as scripts/emu_gate.sh registers it."""
    bf = "/proc/sys/fs/binfmt_misc"
    if not os.path.exists(bf + "/register"):
        subprocess.run(["mount", "-t", "binfmt_misc", "binfmt_misc", bf], check=True)
    for q in ("arm", "aarch64"):
        if not os.path.exists(f"{bf}/qemu-{q}"):
            conf = f"/usr/lib/binfmt.d/qemu-{q}.conf"
            lines = [l for l in open(conf) if not l.startswith("#") and l.strip()]
            open(bf + "/register", "w").write(lines[0])


def sh(cmd, **kw):
    return subprocess.run(cmd, capture_output=True, text=True, **kw)


def port_open(port, timeout):
    t0 = time.monotonic()
    while time.monotonic() - t0 < timeout:
        try:
            with socket.create_connection(("127.0.0.1", port), timeout=0.3):
                return True
        except OSError:
            time.sleep(0.2)
    return False


def tail(path, n=4):
    try:
        lines = open(path, errors="replace").read().strip().splitlines()
    except OSError:
        return []
    return [ln[-200:] for ln in lines[-n:]]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--bin-dir")
    ap.add_argument("--only")
    ap.add_argument("--arch", default="x86_64", choices=["x86_64", "armv7", "aarch64"])
    ap.add_argument("--import-arg", action="append", default=[],
                    help="extra option for every `edgeslot import` (e.g. --mounts)")
    a = ap.parse_args()
    if not a.bin_dir:
        sh(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool"], cwd=ROOT, check=True)
    bins = os.path.abspath(a.bin_dir or os.path.join(ROOT, "target", "release"))
    es, tool = os.path.join(bins, "edgeslotd"), os.path.join(bins, "edgeslot")
    emulated = a.arch != os.uname().machine
    if emulated:
        triple = TRIPLES[a.arch]
        binfmt()
        sh(["cargo", "build", "-q", "--release", "--target", triple, "-p", "edgeslotd"], cwd=ROOT, check=True)
        es = os.path.join(ROOT, "target", triple, "release", "edgeslotd")
    w = tempfile.mkdtemp(prefix="es-batch-")
    os.chmod(w, 0o755)  # plugins run as another user
    rows = []
    try:
        sh([es, "keygen", "k"], cwd=w, check=True)
        trust = os.path.join(w, "trust")
        os.makedirs(trust)
        shutil.copy(os.path.join(w, "k.pub"), trust)
        for name, ref in IMAGES:
            if a.only and name not in a.only.split(","):
                continue
            r = {"name": name, "image": ref}
            rows.append(r)
            pkg = os.path.join(w, name + ".slot")
            imp = sh([tool, "import", ref, "-o", pkg, "--sign", os.path.join(w, "k.key"), "--name", name,
                      "--arch", a.arch, *a.import_arg])
            if imp.returncode != 0:
                r.update(result="import", detail=(imp.stderr.strip().splitlines() or ["?"])[-1])
                print(f"{name:18} import  {r['detail']}", file=sys.stderr)
                continue
            r["kind"] = imp.stdout.strip().split("(")[-1].split(",")[0]
            r["package_bytes"] = os.path.getsize(pkg)
            ports = re.findall(r"(\d+)/tcp", "".join(l for l in imp.stderr.splitlines() if "image ports" in l))
            r["port"] = int(ports[0]) if ports else None
            r["notes"] = [l[6:] for l in imp.stderr.splitlines() if l.startswith("note: ")]
            root, state = os.path.join(w, "slots-" + name), os.path.join(w, "st-" + name)
            sh([es, "install", pkg, "--root", root, "--trust", trust], check=True)
            log = os.path.join(w, name + ".daemon.log")
            d = subprocess.Popen([es, "run", root, "--state-dir", state],
                                 stdout=open(log, "w"), stderr=subprocess.STDOUT)
            try:
                serving = port_open(r["port"], 90 if emulated else 20) if r["port"] else None
                time.sleep((RUN_SECONDS if not r["port"] else 2) * (4 if emulated else 1))
                try:
                    run = json.load(open(os.path.join(root, name, "run.json")))
                except (OSError, ValueError):
                    run = {}
            finally:
                d.terminate()
                try:
                    d.wait(15)
                except subprocess.TimeoutExpired:
                    d.kill()
            r["run"] = {k: run.get(k) for k in ("state", "restarts", "last_exit", "rss_kb")}
            ok = run.get("state") == "running" and run.get("restarts") == 0
            if not ok:
                r["result"] = "crashes"
            elif r["port"] is None:
                r["result"] = "runs"
            else:
                r["result"] = "serves" if serving else "port-closed"
            if r["result"] in ("crashes", "port-closed"):
                logs = [os.path.join(dp, f) for dp, _, fs in os.walk(state) for f in fs if f.endswith(".log")]
                r["log_tail"] = tail(logs[0]) if logs else tail(log)
            print(f"{name:18} {r['result']:12} {r['run']}", file=sys.stderr)
            shutil.rmtree(root, ignore_errors=True)
            os.remove(pkg)
    finally:
        shutil.rmtree(w, ignore_errors=True)
    counts = {}
    for r in rows:
        counts[r["result"]] = counts.get(r["result"], 0) + 1
    res = {"step": "faz-8/05-arm-oykunme" if emulated else ("faz-6/05-import-eksikleri" if not a.import_arg else "faz-8/02-imaj-gorunumu"),
           "import_args": a.import_arg,
           "arch": a.arch,
           "machine": (f"qemu-user {a.arch} on x86_64 ({os.uname().release}): öykünme, kart değil; board: ölçülmedi"
                       if emulated else f"{os.uname().machine} ({os.uname().release}), native; board: ölçülmedi"),
           "note": f"imported with --arch {a.arch} and no other option; run under edgeslotd as root "
                   "(plugins as nobody, sandboxed); 'works unchanged' = serves + runs",
           "counts": counts,
           "works_unchanged": counts.get("serves", 0) + counts.get("runs", 0),
           "images": rows,
           "passed": len(rows) == len(IMAGES) or bool(a.only)}
    text = json.dumps(res, indent=1, ensure_ascii=False)
    print(text)
    if a.out:
        open(a.out, "w").write(text + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
