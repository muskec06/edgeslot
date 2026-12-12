#!/usr/bin/env python3
"""Heartbeat latency while the history is written (faz-25/03).

A data folder with a full day of history for 10 000 devices (the
history_size example, --keep), copied twice; on each copy a release
edgeslot-fleet server, and the fleet_load example with N more devices
sending signed heartbeats with 8 preview numbers over real HTTP:

  quiet    --history-every 0: no history write while measuring
  writing  --history-every 10: a journal record (or a snapshot, when the
           journal passed half a snapshot) every 10 s, 30 times more often
           than the default 300 s
  backup   (--runs ...,backup) --history-every 0, an admin's
           GET /api/v1/backup every 30 s, read to the end (faz-29/01)

--trials adds writing runs that separate the cause (faz-26/01): normal
(writer at normal priority instead of SCHED_IDLE), nice (normal, nice 19),
nosync (no fsync), dry (encode, write nothing); --runs picks base runs.

Heartbeat p50/p99/max of every run, and the server's own lines about each
write (kind, bytes, ms, longest lock hold). The load generator shares the
machine with the server. x86 numbers only; board: not measured.

python3 scripts/history_load.py --out results/<date>-fleet-history-load.json
python3 scripts/history_load.py --devices 1000 --history 1000 --seconds 30   # quick
"""
import argparse
import json
import os
import platform
import re
import shutil
import subprocess
import tempfile
import threading
import time
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REL = os.path.join(ROOT, "target", "release")
SERVER = os.path.join(REL, "edgeslot-fleet")


def pull_backups(url, token, stop, got):
    """GET /api/v1/backup every 30 s until `stop`, reading it to the end."""
    while not stop.wait(5 if not got else 30):
        t0 = time.monotonic()
        req = urllib.request.Request(url + "/api/v1/backup", headers={"Authorization": "Bearer " + token})
        n = 0
        try:
            with urllib.request.urlopen(req, timeout=600) as r:
                while True:
                    b = r.read(1 << 16)
                    if not b:
                        break
                    n += len(b)
            got.append({"bytes": n, "s": round(time.monotonic() - t0, 2)})
        except OSError as e:
            got.append({"error": str(e)[:200]})


def run_one(name, data, every, a, w, trial=""):
    admin = subprocess.run([SERVER, "admin", "token", "--data", data, "--name", "backup", "--role", "admin"],
                           check=True, capture_output=True, text=True).stdout.strip()
    token = subprocess.run([SERVER, "admin", "token", "--data", data, "--name", "load", "--role", "operator"],
                           check=True, capture_output=True, text=True).stdout.strip()
    err_path = os.path.join(w, f"{name}.stderr")
    with open(err_path, "w") as err:
        srv = subprocess.Popen([SERVER, "serve", "--listen", "127.0.0.1:0", "--data", data,
                                "--history-every", str(every)],
                               stdout=subprocess.PIPE, stderr=err, text=True,
                               env={**os.environ, "EDGESLOT_FLEET_HISTORY_TRIAL": trial})
        try:
            line = srv.stdout.readline()
            url = line.strip().rsplit(" ", 1)[-1]
            if not url.startswith("http://"):
                raise SystemExit(f"server did not start: {line!r}")
            if trial == "nice":
                task = f"/proc/{srv.pid}/task"
                tid = next(t for t in os.listdir(task) if open(f"{task}/{t}/comm").read().strip() == "history")
                subprocess.run(["chrt", "-o", "-p", "0", tid], check=True, capture_output=True)
                subprocess.run(["renice", "-n", "19", "-p", tid], check=True, capture_output=True)
            cmd = [os.path.join(REL, "examples", "fleet_load"), "--url", url, "--token", token,
                   "--devices", str(a.devices), "--every", str(a.every), "--seconds", str(a.seconds),
                   "--pid", str(srv.pid), "--panel-every", "0", "--preview", "8"]
            stop, backups = threading.Event(), []
            if trial == "backup":
                threading.Thread(target=pull_backups, args=(url, admin, stop, backups), daemon=True).start()
            try:
                out = subprocess.run(cmd, check=True, capture_output=True, text=True,
                                     timeout=a.seconds + a.every + 1800)
            finally:
                stop.set()
            r = json.loads(out.stdout)
        finally:
            srv.terminate()
            try:
                srv.wait(timeout=60)
            except subprocess.TimeoutExpired:
                srv.kill()
    writes = []
    pat = re.compile(r"history saved \((\w+), (\d+) bytes, (\d+) ms, lock held at most (\d+) ms\)")
    loaded = ""
    for ln in open(err_path):
        m = pat.search(ln)
        if m:
            writes.append({"kind": m[1], "bytes": int(m[2]), "ms": int(m[3]), "hold_ms": int(m[4])})
        elif "history:" in ln and not loaded:
            loaded = ln.strip()
    writes = writes[:-1]  # the last one is the save at SIGTERM, after the measurement
    return {"history_every": every, "latency_ms": r["latency_ms"], "errors": r["errors"],
            "heartbeats": r.get("heartbeats"), "enroll_s": r.get("enroll_s"), "server": r.get("server"),
            "writes": writes, "loaded": loaded, **({"backups": backups} if trial == "backup" else {})}


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--devices", type=int, default=10_000, help="devices sending heartbeats")
    p.add_argument("--history", type=int, default=10_000, help="devices with a full day of history")
    p.add_argument("--every", type=int, default=30)
    p.add_argument("--seconds", type=int, default=240)
    p.add_argument("--runs", default="quiet,writing", help="base runs to do (both for the report)")
    p.add_argument("--trials", default="",
                   help="extra writing runs, comma separated: normal (writer at normal priority, as "
                        "before faz-26/01), nice (normal policy, nice 19), nosync (no fsync), "
                        "dry (encode only)")
    p.add_argument("--out")
    p.add_argument("--no-build", action="store_true")
    p.add_argument("--server", help="another edgeslot-fleet binary (a before/after comparison)")
    a = p.parse_args()
    global SERVER
    SERVER = a.server or SERVER
    if not a.no_build:
        subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslot-fleet", "--bin", "edgeslot-fleet",
                        "--example", "fleet_load", "--example", "history_size"], cwd=ROOT, check=True)
    w = tempfile.mkdtemp(prefix="es-history-load-")
    try:
        base = os.path.join(w, "base")
        out = subprocess.run([os.path.join(REL, "examples", "history_size"), str(a.history), base, "--keep"],
                             check=True, capture_output=True, text=True)
        prefill = json.loads(out.stdout.strip().splitlines()[-1])
        res = {}
        runs = [r for r in (("quiet", 0, ""), ("writing", 10, ""), ("backup", 0, "backup"))
                if r[0] in a.runs.split(",")]
        runs += [(t, 10, t) for t in a.trials.split(",") if t]
        for name, every, trial in runs:
            data = os.path.join(w, name)
            shutil.copytree(base, data)
            res[name] = run_one(name, data, every, a, w, trial)
            shutil.rmtree(data, ignore_errors=True)
    finally:
        shutil.rmtree(w, ignore_errors=True)
    if not {"quiet", "writing"} <= res.keys():
        short = {k: {"latency_ms": v["latency_ms"], "errors": v["errors"],
                     "writes_ms": [x["ms"] for x in v["writes"]],
                     "rss_max_kb": (v.get("server") or {}).get("rss_max_kb"),
                     **({"backups": v["backups"]} if "backups" in v else {})} for k, v in res.items()}
        if {"quiet", "backup"} <= res.keys():
            short["rss_backup_extra_kb"] = short["backup"]["rss_max_kb"] - short["quiet"]["rss_max_kb"]
        text = json.dumps(short, indent=2)
        print(text)
        if a.out:
            with open(a.out, "w") as f:
                f.write(text + "\n")
        return
    q, wr = res["quiet"]["latency_ms"], res["writing"]["latency_ms"]
    report = {
        "machine": f"{platform.machine()} container, {os.cpu_count()} CPUs (x86; board: not measured)",
        "devices": a.devices, "history_devices": a.history, "every": a.every, "seconds": a.seconds,
        "prefill": prefill, **res,
        "p99_delta_ms": round(wr["p99"] - q["p99"], 2),
        # Memory a write adds over the same run without writes (faz-28/01:
        # the snapshot was built whole in memory, then copied).
        "rss_write_extra_kb": ((res["writing"].get("server") or {}).get("rss_max_kb", 0)
                               - (res["quiet"].get("server") or {}).get("rss_max_kb", 0)),
        **({"rss_backup_extra_kb": (res["backup"].get("server") or {}).get("rss_max_kb", 0)
                                     - (res["quiet"].get("server") or {}).get("rss_max_kb", 0)}
           if "backup" in res else {}),
        "target": "heartbeat p99 < 50 ms while writing",
        "pass": wr["p99"] < 50 and not res["writing"]["errors"] and bool(res["writing"]["writes"]),
    }
    text = json.dumps(report, indent=2)
    print(text)
    if a.out:
        with open(a.out, "w") as f:
            f.write(text + "\n")


if __name__ == "__main__":
    main()
