#!/usr/bin/env python3
"""Edgeslot vs Docker on the same three-stage workload (faz-1/06).

src -> filter -> sink (chain-stage), 16-byte records every --interval-us.
Edgeslot: three plugins on the shared-memory bus. Docker: three alpine
containers (--network none) talking over Unix datagram sockets on a shared
volume. Both use the same static chain-stage binary.

Measured: total memory of everything that has to run (Edgeslot: daemon +
plugins; Docker: dockerd + containerd + shims + containers, plus the
daemons alone before the containers start), time from start to the first
record at the sink, end-to-end latency, disk and update sizes.

usage: sudo python3 scripts/docker_compare.py [--bin-dir DIR] [--out FILE]
       [--n 2000] [--interval-us 1000] [--machine TEXT]
--bin-dir must hold static edgeslotd and chain-stage (default: build the
x86_64 musl ones). Needs root and a running docker daemon.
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
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
IMAGE = "edgeslot-cmp:latest"
BASE = "alpine:3.20"


def sh(*cmd, **kw):
    return subprocess.run(cmd, check=True, capture_output=True, text=True, **kw).stdout.strip()


def procs():
    """pid -> (ppid, comm)."""
    out = {}
    for d in Path("/proc").iterdir():
        if not d.name.isdigit():
            continue
        try:
            stat = (d / "stat").read_text()
        except OSError:
            continue
        comm = stat[stat.index("(") + 1 : stat.rindex(")")]
        ppid = int(stat[stat.rindex(")") + 2 :].split()[1])
        out[int(d.name)] = (ppid, comm)
    return out


def tree(roots):
    ps = procs()
    seen, todo = set(), list(roots)
    while todo:
        p = todo.pop()
        if p in seen or p not in ps:
            continue
        seen.add(p)
        todo.extend(c for c, (pp, _) in ps.items() if pp == p)
    return seen


def memory(pids):
    rss = pss = 0
    for p in pids:
        try:
            for line in Path(f"/proc/{p}/smaps_rollup").read_text().splitlines():
                if line.startswith("Rss:"):
                    rss += int(line.split()[1])
                elif line.startswith("Pss:"):
                    pss += int(line.split()[1])
        except OSError:
            pass
    return {"rss_kb": rss, "pss_kb": pss, "processes": len(pids)}


def by_name(*prefixes):
    """Pids whose command name starts with one of `prefixes` (comm is cut
    to 15 characters, e.g. "containerd-shim")."""
    return [p for p, (_, c) in procs().items() if c.startswith(prefixes)]


def wait_file(path, timeout):
    end = time.time() + timeout
    while time.time() < end:
        if path.exists() and path.stat().st_size > 0:
            return json.loads(path.read_text())
        time.sleep(0.01)
    raise SystemExit(f"docker_compare: timed out waiting for {path}")


def run_edgeslot(bins, work, n, interval):
    d = work / "edgeslot"
    roles = {
        "src": (["src", str(interval)], "[[publish]]\ntopic = \"cmp/raw\"\nrecord_size = 16\n"),
        "filter": (["filter"], "[[subscribe]]\ntopic = \"cmp/raw\"\nrecord_size = 16\n"
                   "[[publish]]\ntopic = \"cmp/clean\"\nrecord_size = 16\n"),
        "sink": (["sink", str(n), "result.json"], "[[subscribe]]\ntopic = \"cmp/clean\"\nrecord_size = 16\n"),
    }
    for name, (args, topics) in roles.items():
        p = d / "plugins" / name
        p.mkdir(parents=True)
        (p / "slot.toml").write_text(
            f'name = "{name}"\nversion = "1"\nexec = "{bins / "chain-stage"}"\n'
            f"args = {json.dumps(args)}\n{topics}"
        )
    result = d / "state" / "sink" / "work" / "result.json"
    t0 = time.time()
    daemon = subprocess.Popen(
        [str(bins / "edgeslotd"), "run", str(d / "plugins"), "--state-dir", str(d / "state")],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
    )
    try:
        r = wait_file(result, 60)
        time.sleep(1.0)  # steady state
        mem = memory(tree([daemon.pid]))
    finally:
        daemon.terminate()
        daemon.wait(10)
    size = sum((bins / b).stat().st_size for b in ("edgeslotd", "chain-stage"))
    return {
        "memory": mem,
        "start_to_first_record_ms": round(r["first_unix_ms"] - t0 * 1000, 1),
        "latency_us": {k: r[k] for k in ("p50_us", "p99_us", "max_us")},
        "disk_bytes": size,
        "update_bytes": (bins / "chain-stage").stat().st_size,
    }


def run_docker(bins, work, n, interval):
    ctx = work / "image"
    ctx.mkdir()
    shutil.copy(bins / "chain-stage", ctx / "chain-stage")
    (ctx / "Dockerfile").write_text(
        f"FROM {BASE}\nCOPY chain-stage /usr/local/bin/chain-stage\nENTRYPOINT [\"chain-stage\"]\n"
    )
    sh("docker", "pull", "-q", BASE)
    sh("docker", "build", "-q", "-t", IMAGE, str(ctx))
    daemons = memory(set(by_name("dockerd", "containerd")))
    vol = work / "chain"
    vol.mkdir()
    names = ["cmp-sink", "cmp-filter", "cmp-src"]
    for c in names:
        subprocess.run(["docker", "rm", "-f", c], capture_output=True)
    common = ["docker", "run", "-d", "--rm", "--network", "none", "-v", f"{vol}:/run/chain"]
    t0 = time.time()
    try:
        sh(*common, "--name", "cmp-sink", IMAGE, "sink", str(n), "result.json")
        sh(*common, "--name", "cmp-filter", IMAGE, "filter")
        sh(*common, "--name", "cmp-src", IMAGE, "src", str(interval))
        r = wait_file(vol / "result.json", 120)
        time.sleep(1.0)
        # Shims re-parent themselves to init; containers run under them.
        roots = by_name("dockerd", "containerd")
        mem = memory(tree(roots))
    finally:
        for c in names:
            subprocess.run(["docker", "rm", "-f", c], capture_output=True)
    image = int(sh("docker", "image", "inspect", "-f", "{{.Size}}", IMAGE))
    engine = 0
    for b in ("dockerd", "containerd", "containerd-shim-runc-v2", "runc", "docker"):
        p = shutil.which(b)
        if p:
            engine += Path(p).stat().st_size
    return {
        "memory": mem,
        "daemons_idle_memory": daemons,
        "start_to_first_record_ms": round(r["first_unix_ms"] - t0 * 1000, 1),
        "latency_us": {k: r[k] for k in ("p50_us", "p99_us", "max_us")},
        "image_bytes": image,
        "engine_binaries_bytes": engine,
        "disk_bytes": image + engine,
        # With the base image cached only the layer holding the binary changes.
        "update_bytes": (bins / "chain-stage").stat().st_size,
        "docker_version": sh("docker", "version", "-f", "{{.Server.Version}}"),
    }


def machine(default):
    try:
        return Path("/proc/device-tree/model").read_text().strip("\0\n")
    except OSError:
        return default


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin-dir")
    ap.add_argument("--out")
    ap.add_argument("--n", type=int, default=2000)
    ap.add_argument("--interval-us", type=int, default=1000)
    ap.add_argument("--machine", default="development machine, not a board")
    a = ap.parse_args()
    if os.geteuid() != 0:
        sys.exit("docker_compare: needs root (docker, /proc of other users)")
    if a.bin_dir:
        bins = Path(a.bin_dir).resolve()
    else:
        target = f"{platform.machine()}-unknown-linux-musl"
        subprocess.run(
            ["cargo", "build", "-q", "--release", "--target", target, "-p", "edgeslotd",
             "-p", "edgeslot-bench", "--bin", "edgeslotd", "--bin", "chain-stage"],
            check=True, cwd=ROOT,
        )
        bins = ROOT / "target" / target / "release"
    with tempfile.TemporaryDirectory(prefix="edgeslot-cmp-") as tmp:
        work = Path(tmp)
        es = run_edgeslot(bins, work, a.n, a.interval_us)
        dk = run_docker(bins, work, a.n, a.interval_us)
    res = {
        "bench": "docker-compare",
        "machine": machine(a.machine),
        "arch": platform.machine(),
        "kernel": platform.release(),
        "records": a.n,
        "interval_us": a.interval_us,
        "edgeslot": es,
        "docker": dk,
    }
    rows = [
        ("memory RSS MB", es["memory"]["rss_kb"] / 1024, dk["memory"]["rss_kb"] / 1024),
        ("memory PSS MB", es["memory"]["pss_kb"] / 1024, dk["memory"]["pss_kb"] / 1024),
        ("processes", es["memory"]["processes"], dk["memory"]["processes"]),
        ("start -> first record ms", es["start_to_first_record_ms"], dk["start_to_first_record_ms"]),
        ("latency p50 us", es["latency_us"]["p50_us"], dk["latency_us"]["p50_us"]),
        ("latency p99 us", es["latency_us"]["p99_us"], dk["latency_us"]["p99_us"]),
        ("disk MB", es["disk_bytes"] / 1e6, dk["disk_bytes"] / 1e6),
    ]
    print(f"{'':26} {'edgeslot':>10} {'docker':>10}")
    for name, e, d in rows:
        print(f"{name:26} {e:10.1f} {d:10.1f}")
    print(f"docker daemons alone: {dk['daemons_idle_memory']['rss_kb'] / 1024:.1f} MB RSS")
    text = json.dumps(res)
    print(text)
    if a.out:
        Path(a.out).write_text(text + "\n")


if __name__ == "__main__":
    main()
