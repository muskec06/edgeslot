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

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REL = os.path.join(ROOT, "target", "release")
SERVER = os.path.join(REL, "edgeslot-fleet")


def run_one(name, data, every, a, w, trial=""):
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
            out = subprocess.run(cmd, check=True, capture_output=True, text=True,
                                 timeout=a.seconds + a.every + 1800)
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
            "writes": writes, "loaded": loaded}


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
    a = p.parse_args()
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
        runs = [r for r in (("quiet", 0, ""), ("writing", 10, "")) if r[0] in a.runs.split(",")]
        runs += [(t, 10, t) for t in a.trials.split(",") if t]
        for name, every, trial in runs:
            data = os.path.join(w, name)
            shutil.copytree(base, data)
            res[name] = run_one(name, data, every, a, w, trial)
            shutil.rmtree(data, ignore_errors=True)
    finally:
        shutil.rmtree(w, ignore_errors=True)
    if not {"quiet", "writing"} <= res.keys():
        print(json.dumps({k: {"latency_ms": v["latency_ms"], "errors": v["errors"],
                              "writes_ms": [x["ms"] for x in v["writes"]]} for k, v in res.items()}, indent=2))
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
