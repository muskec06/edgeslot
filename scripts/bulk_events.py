#!/usr/bin/env python3
"""One bulk change of 1000 devices: event log growth and request time
(faz-31/04).

A data folder with 1000 devices (the history_size example, `--keep`) is
copied for each server binary; one `POST /api/v1/devices/bulk` with a
selector that picks all of them, three times (a label set, changed,
removed). Prints the event lines and bytes it wrote and its time.

Usage: python3 scripts/bulk_events.py [--old PATH-TO-OLD-edgeslot-fleet] [--out FILE]
x86 numbers only; board: not measured.
"""
import argparse
import json
import os
import platform
import shutil
import socket
import subprocess
import tempfile
import time
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
N = 1000


def free_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    p = s.getsockname()[1]
    s.close()
    return p


def events_size(data):
    size = lines = 0
    for f in os.listdir(data):
        if f.startswith("events") and f.endswith(".jsonl"):
            with open(os.path.join(data, f), "rb") as fh:
                b = fh.read()
            size += len(b)
            lines += b.count(b"\n")
    return size, lines


def measure(binary, seed):
    data = tempfile.mkdtemp(prefix="es-bulkev-")
    shutil.rmtree(data)
    shutil.copytree(seed, data)
    token = subprocess.run([binary, "admin", "token", "--data", data, "--name", "m", "--role", "admin"],
                           check=True, capture_output=True, text=True).stdout.strip()
    port = free_port()
    srv = subprocess.Popen([binary, "serve", "--quiet", "--listen", f"127.0.0.1:{port}", "--data", data],
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    runs = []
    try:
        for _ in range(100):
            try:
                urllib.request.urlopen(f"http://127.0.0.1:{port}/healthz", timeout=1)
                break
            except OSError:
                time.sleep(0.1)
        for body in ({"selector": {}, "labels": {"batch": "a"}},
                     {"selector": {}, "labels": {"batch": "b"}},
                     {"selector": {}, "remove_labels": ["batch"]}):
            s0, l0 = events_size(data)
            req = urllib.request.Request(f"http://127.0.0.1:{port}/api/v1/devices/bulk", method="POST",
                                         data=json.dumps(body).encode(),
                                         headers={"Authorization": f"Bearer {token}",
                                                  "Content-Type": "application/json"})
            t = time.monotonic()
            with urllib.request.urlopen(req, timeout=120) as r:
                v = json.load(r)
            ms = (time.monotonic() - t) * 1000
            s1, l1 = events_size(data)
            runs.append({"changed": v["changed"], "ms": round(ms, 1), "event_lines": l1 - l0, "event_bytes": s1 - s0})
    finally:
        srv.terminate()
        srv.wait(10)
        shutil.rmtree(data, ignore_errors=True)
    return runs


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--old")
    ap.add_argument("--out")
    a = ap.parse_args()
    subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslot-fleet", "--bin", "edgeslot-fleet",
                    "--example", "history_size"], cwd=ROOT, check=True)
    new = os.path.join(ROOT, "target", "release", "edgeslot-fleet")
    seed = tempfile.mkdtemp(prefix="es-bulkseed-")
    subprocess.run([os.path.join(ROOT, "target", "release", "examples", "history_size"), str(N), seed, "--keep"],
                   check=True, capture_output=True)
    out = {"step": "faz-31/04-toplu-olay-ozeti",
           "machine": f"{platform.machine()} container (x86; board: not measured)",
           "setup": f"history_size {N} --keep; serve; POST /devices/bulk selector {{}} x3 (set, change, remove)",
           "new": measure(new, seed)}
    if a.old:
        out["old"] = measure(a.old, seed)
    shutil.rmtree(seed, ignore_errors=True)
    text = json.dumps(out, indent=1)
    print(text)
    if a.out:
        with open(a.out, "w") as f:
            f.write(text + "\n")


if __name__ == "__main__":
    main()
