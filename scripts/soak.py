#!/usr/bin/env python3
"""Long run with random plugin kills (faz-1/06d): does edgeslotd leak memory,
file descriptors or zombies, and does data keep flowing?

Runs the real edgeslotd with the chain src -> filter -> tally (chain-stage)
and, for --seconds, SIGKILLs a random src/filter process once it has run
longer than the runtime's stable period (so the restart policy never gives
up). Every --sample seconds it records the daemon's RSS, fd count, threads,
plugin processes, zombies and the state dir size.

Usage: python3 scripts/soak.py [--seconds 1800] [--bin-dir DIR] [--out FILE]
--bin-dir must hold edgeslotd and chain-stage (default: cargo build --release).
Pure standard library: runs on a board with python3 (board_run.sh soak).
"""
import argparse
import json
import os
import platform
import random
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
STABLE_S = 10  # supervisor Config::default().stable_after
ROLES = {
    "src": (["src", "1000"], '[[publish]]\ntopic = "cmp/raw"\nrecord_size = 16\n'),
    "filter": (["filter"], '[[subscribe]]\ntopic = "cmp/raw"\nrecord_size = 16\n'
               '[[publish]]\ntopic = "cmp/clean"\nrecord_size = 16\n'),
    "tally": (["tally", "tally.json"], '[[subscribe]]\ntopic = "cmp/clean"\nrecord_size = 16\n'),
}


def status(pid, key):
    try:
        for line in open(f"/proc/{pid}/status"):
            if line.startswith(key + ":"):
                return int(line.split()[1])
    except OSError:
        return None


def rss_kb(pid):
    """RSS from smaps_rollup (exact); status VmRSS can lag on older kernels."""
    try:
        for line in open(f"/proc/{pid}/smaps_rollup"):
            if line.startswith("Rss:"):
                return int(line.split()[1])
    except OSError:
        pass
    return status(pid, "VmRSS")


def children(pid):
    """{pid: (role, state, start_ticks)} of the daemon's direct children."""
    out = {}
    for p in os.listdir("/proc"):
        if not p.isdigit():
            continue
        try:
            stat = open(f"/proc/{p}/stat").read()
            fields = stat.rsplit(")", 1)[1].split()
            if int(fields[1]) != pid:
                continue
            args = open(f"/proc/{p}/cmdline", "rb").read().split(b"\0")
            role = args[1].decode() if len(args) > 1 else "?"
            out[int(p)] = (role, fields[0], int(fields[19]))
        except (OSError, IndexError, ValueError):
            pass
    return out


def machine():
    """Same labels as edgeslot-bench: a qemu virt machine is never a board."""
    try:
        m = open("/proc/device-tree/model").read().strip("\0").strip()
    except OSError:
        return "development machine, not a board"
    return "qemu virt machine (emulated), not a board" if "dummy-virt" in m else f"board: {m}"


def dir_bytes(d):
    return sum(f.stat().st_size for f in Path(d).rglob("*") if f.is_file())


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--seconds", type=float, default=1800)
    ap.add_argument("--sample", type=float, default=5)
    ap.add_argument("--bin-dir")
    ap.add_argument("--out")
    ap.add_argument("--seed", type=int, default=1)
    a = ap.parse_args()
    rnd = random.Random(a.seed)

    if a.bin_dir:
        bins = Path(a.bin_dir)
    else:
        subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-bench",
                        "--bin", "edgeslotd", "--bin", "chain-stage"], cwd=ROOT, check=True)
        bins = ROOT / "target" / "release"
    work = Path(tempfile.mkdtemp(prefix="edgeslot-soak-"))
    for name, (args, topics) in ROLES.items():
        p = work / "plugins" / name
        p.mkdir(parents=True)
        (p / "slot.toml").write_text(
            f'name = "{name}"\nversion = "1"\nexec = "{bins / "chain-stage"}"\n'
            f"args = {json.dumps(args)}\n{topics}")
    tally = work / "state" / "tally" / "work" / "tally.json"
    daemon = subprocess.Popen(
        [str(bins / "edgeslotd"), "run", str(work / "plugins"), "--state-dir", str(work / "state")],
        stdout=subprocess.DEVNULL, stderr=open(work / "daemon.log", "w"))
    hz = os.sysconf("SC_CLK_TCK")
    boot = time.monotonic()
    samples, kills = [], {"src": 0, "filter": 0}
    t0 = time.monotonic()
    next_sample = t0 + 3
    received_at_last_kill = None
    try:
        while time.monotonic() - t0 < a.seconds:
            if daemon.poll() is not None:
                break
            now = time.monotonic()
            kids = children(daemon.pid)
            uptime = float(open("/proc/uptime").read().split()[0])
            for pid, (role, state, start) in kids.items():
                age = uptime - start / hz
                if role in kills and state != "Z" and age > STABLE_S + 1 and rnd.random() < 0.05:
                    os.kill(pid, signal.SIGKILL)
                    kills[role] += 1
                    try:
                        received_at_last_kill = json.loads(tally.read_text())["received"]
                    except (OSError, ValueError):
                        pass
            if now >= next_sample:
                next_sample += a.sample
                try:
                    got = json.loads(tally.read_text())["received"]
                except (OSError, ValueError):
                    got = 0
                samples.append({
                    "t": round(now - t0, 1),
                    "rss_kb": rss_kb(daemon.pid),
                    "fds": len(os.listdir(f"/proc/{daemon.pid}/fd")),
                    "threads": status(daemon.pid, "Threads"),
                    "plugins": sum(1 for r, s, _ in kids.values() if s != "Z"),
                    "zombies": sum(1 for r, s, _ in kids.values() if s == "Z"),
                    "state_bytes": dir_bytes(work / "state"),
                    "received": got,
                })
            time.sleep(0.2)
    finally:
        alive = daemon.poll() is None
        # Data must still flow after the last kill: let tally rewrite its
        # file (once a second) before reading the final count.
        time.sleep(2.5)
        try:
            final_received = json.loads(tally.read_text())["received"]
        except (OSError, ValueError):
            final_received = None
        daemon.send_signal(signal.SIGTERM)
        try:
            daemon.wait(10)
        except subprocess.TimeoutExpired:
            daemon.kill()
    steady = [s for s in samples if s["t"] >= 30] or samples
    final = samples[-1] if samples else {}
    res = {
        "bench": "soak",
        "machine": machine(),
        "arch": platform.machine(),
        "kernel": platform.release(),
        "seconds": round(time.monotonic() - t0, 1),
        "kills": kills,
        "daemon_alive": alive,
        "rss_kb": {"first": steady[0]["rss_kb"], "last": final.get("rss_kb"),
                   "max": max(s["rss_kb"] or 0 for s in samples)} if samples else None,
        "fds": {"first": steady[0]["fds"], "last": final.get("fds"),
                "max": max(s["fds"] for s in samples)} if samples else None,
        "max_zombies": max((s["zombies"] for s in samples), default=None),
        "final_plugins": final.get("plugins"),
        "state_bytes_max": max((s["state_bytes"] for s in samples), default=None),
        "received": final_received,
        "received_at_last_kill": received_at_last_kill,
        "samples": len(samples),
    }
    problems = []
    if not alive:
        problems.append("daemon died")
    if samples:
        if res["fds"]["last"] > res["fds"]["first"]:
            problems.append("fd count grew")
        if res["rss_kb"]["last"] > res["rss_kb"]["first"] + 512:
            problems.append("RSS grew by more than 512 KB")
        if final.get("plugins") != 3:
            problems.append(f"{final.get('plugins')} plugins running at the end")
        if received_at_last_kill is not None and (final_received or 0) <= received_at_last_kill:
            problems.append("no data after the last kill")
    res["problems"] = problems
    line = json.dumps(res)
    print(line)
    if a.out:
        Path(a.out).write_text(line + "\n")
    shutil.rmtree(work, ignore_errors=True)
    sys.exit(1 if problems else 0)


if __name__ == "__main__":
    main()
