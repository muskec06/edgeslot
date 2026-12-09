#!/usr/bin/env python3
"""Fleet server scale measurement (faz-21/04).

For each device count: a fresh data directory, a release edgeslot-fleet
server on a free port, an operator token, then the fleet_load example
(signed heartbeats over real HTTP, one connection each, spread over the
interval) with the server's pid for RSS / CPU / disk writes. Writes one
JSON file with the machine it ran on. The load generator shares the
machine (and its CPUs) with the server.

python3 scripts/fleet_scale.py --out results/<date>-fleet-scale.json
python3 scripts/fleet_scale.py --devices 1000 --seconds 30   # quick
"""
import argparse
import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MUSL = "target/x86_64-unknown-linux-musl/release/edgeslot-fleet"
SERVER = os.path.join(ROOT, MUSL)
LOAD = os.path.join(ROOT, "target/release/examples/fleet_load")


def machine():
    cpu = ""
    try:
        for line in open("/proc/cpuinfo"):
            if line.startswith("model name"):
                cpu = line.split(":", 1)[1].strip()
                break
    except OSError:
        pass
    mem = 0
    try:
        for line in open("/proc/meminfo"):
            if line.startswith("MemTotal:"):
                mem = int(line.split()[1]) // 1024
    except OSError:
        pass
    return {
        "arch": platform.machine(),
        "cpu": cpu,
        "cpus": os.cpu_count(),
        "mem_mb": mem,
        "kernel": platform.release(),
        "note": "x86 cloud VM; load generator on the same machine; not a board",
    }


def du_kb(path):
    total = 0
    for d, _, files in os.walk(path):
        for f in files:
            try:
                total += os.path.getsize(os.path.join(d, f))
            except OSError:
                pass
    return total // 1024


def one(n, args):
    data = tempfile.mkdtemp(prefix="edgeslot-scale-")
    try:
        token = subprocess.run(
            [SERVER, "admin", "token", "--data", data, "--name", "load", "--role", "operator"],
            check=True, capture_output=True, text=True).stdout.strip()
        srv = subprocess.Popen(
            [SERVER, "serve", "--listen", "127.0.0.1:0", "--data", data, "--quiet",
             "--workers", str(args.workers)],
            stdout=subprocess.PIPE, stderr=open(os.environ.get("FLEET_STDERR", os.devnull), "w"), text=True)
        try:
            line = srv.stdout.readline()
            url = line.strip().rsplit(" ", 1)[-1]
            if not url.startswith("http://"):
                raise SystemExit(f"server did not start: {line!r}")
            cmd = [LOAD, "--url", url, "--token", token, "--devices", str(n),
                   "--every", str(args.every), "--seconds", str(args.seconds),
                   "--threads", str(args.threads), "--pid", str(srv.pid),
                   "--panel-every", str(args.panel_every), "--waiters", str(args.waiters)] \
                + (["--panel-full"] if args.panel_full else []) \
                + (["--preview", str(args.preview)] if args.preview else [])
            out = subprocess.run(cmd, check=True, capture_output=True, text=True,
                                 timeout=args.seconds + args.every + 1800)
            r = json.loads(out.stdout)
            r["data_kb"] = du_kb(data)
            r["server_workers"] = args.workers
            return r
        finally:
            srv.terminate()
            try:
                srv.wait(timeout=10)
            except subprocess.TimeoutExpired:
                srv.kill()
    finally:
        shutil.rmtree(data, ignore_errors=True)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--devices", default="1000,5000,10000")
    p.add_argument("--every", type=int, default=30)
    p.add_argument("--seconds", type=int, default=90)
    p.add_argument("--threads", type=int, default=64)
    p.add_argument("--workers", type=int, default=8)
    p.add_argument("--waiters", type=int, default=0, help="devices that also wait at the server (faz-22/01)")
    p.add_argument("--panel-every", type=int, default=5, help="seconds between panel polls, 0: none")
    p.add_argument("--panel-full", action="store_true", help="poll the whole device list (the panel before faz-22/03)")
    p.add_argument("--preview", type=int, default=0, help="numbers in each heartbeat's preview (faz-22/04)")
    p.add_argument("--out")
    p.add_argument("--no-build", action="store_true")
    p.add_argument("--glibc", action="store_true",
                   help="measure target/release (glibc malloc) instead of the musl binary that ships")
    args = p.parse_args()
    global SERVER
    if args.glibc:
        SERVER = os.path.join(ROOT, "target/release/edgeslot-fleet")
    if not args.no_build:
        subprocess.run(["cargo", "build", "--release", "-q", "-p", "edgeslot-fleet",
                        "--bin", "edgeslot-fleet", "--example", "fleet_load"],
                       cwd=ROOT, check=True)
        if not args.glibc:
            subprocess.run(["cargo", "build", "--release", "-q", "-p", "edgeslot-fleet",
                            "--bin", "edgeslot-fleet", "--target", "x86_64-unknown-linux-musl"],
                           cwd=ROOT, check=True)
    runs = []
    for n in [int(x) for x in args.devices.split(",")]:
        t = time.time()
        r = one(n, args)
        r["wall_s"] = round(time.time() - t, 1)
        lat = r["latency_ms"]
        print(f"{n:6d} devices: p50 {lat['p50']:.2f} ms p99 {lat['p99']:.2f} ms "
              f"max {lat['max']:.1f} ms, errors {r['errors']}, server {r['server']}, "
              f"panel {r['panel_ms']}",
              file=sys.stderr)
        runs.append(r)
    target_ok = all(r["devices"] < 5000 or (r["latency_ms"]["p99"] < 100 and not r["errors"])
                    for r in runs)
    res = {"date": time.strftime("%Y-%m-%d"), "machine": machine(),
           "target": "5000 devices, 30 s heartbeats: p99 < 100 ms, no errors",
           "server_binary": os.path.relpath(SERVER, ROOT),
           "target_met": target_ok, "runs": runs}
    text = json.dumps(res, indent=2, ensure_ascii=False)
    if args.out:
        with open(args.out, "w") as f:
            f.write(text + "\n")
    print(text)


if __name__ == "__main__":
    main()
