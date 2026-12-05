#!/usr/bin/env python3
"""Memory of the update agent next to edgeslotd (faz-5/04).

One device: `edgeslotd run` on an empty slots folder and `edgeslot agent`
(every 1 s) against an HTTP repository served from here, which holds a
package with a large data member (default 64 MB). After the agent has
installed it and gone idle: VmRSS and VmHWM (peak) of both processes.
Run per build: the host (glibc) build and the static musl build that a
device gets.

Usage: python3 scripts/agent_memory.py [--member-mb 64] [--out results/<file>.json]
       [--bin-dir DIR]... (default: target/release and target/x86_64-unknown-linux-musl/release)
x86 numbers, not a board.
"""
import argparse
import functools
import http.server
import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        pass


def status(pid):
    out = {}
    for line in open(f"/proc/{pid}/status"):
        k, _, v = line.partition(":")
        if k in ("VmRSS", "VmHWM"):
            out[k] = int(v.split()[0])
    return out


def measure(bins, mb):
    es, tool = os.path.join(bins, "edgeslotd"), os.path.join(bins, "edgeslot")
    w = tempfile.mkdtemp(prefix="es-agentmem-")
    os.chmod(w, 0o755)
    procs = []
    try:
        run = functools.partial(subprocess.run, cwd=w, check=True, capture_output=True)
        run([es, "keygen", "k"])
        os.makedirs(os.path.join(w, "trust"))
        shutil.copy(os.path.join(w, "k.pub"), os.path.join(w, "trust"))
        os.makedirs(os.path.join(w, "p", "data"))
        open(os.path.join(w, "p", "slot.toml"), "w").write('name = "meter"\nversion = "1.0.0"\nexec = "edgeslotd"\n')
        with open(os.path.join(w, "p", "data", "blob"), "wb") as f:
            f.write(os.urandom(mb << 20))
        run([es, "pack", "p", "-o", "m.slot", "--bin", es, "--sign", "k.key"])
        run([tool, "repo", "add", "repo", "m.slot", "--sign", "k.key"])
        srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0),
                                              functools.partial(Quiet, directory=os.path.join(w, "repo")))
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        os.makedirs(os.path.join(w, "slots"))
        d = subprocess.Popen([es, "run", "slots", "--state-dir", "st"], cwd=w,
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        procs.append(d)
        time.sleep(0.5)
        base = status(d.pid)
        a = subprocess.Popen([tool, "agent", "--repo", f"http://127.0.0.1:{srv.server_address[1]}",
                              "--every", "1", "--want", "meter", "--trust", "trust", "--cache", "c",
                              "--root", "slots", "--report", "rep"], cwd=w,
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        procs.append(a)
        t0 = time.monotonic()
        while not os.path.exists(os.path.join(w, "slots", "meter", "current")):
            if time.monotonic() - t0 > 120:
                raise SystemExit("agent_memory: package never installed")
            time.sleep(0.2)
        time.sleep(10)  # idle rounds
        srv.shutdown()
        kind = subprocess.run(["file", "-b", es], capture_output=True, text=True).stdout
        return {"bin_dir": os.path.relpath(bins, ROOT),
                "libc": "musl static" if "static" in kind else "glibc dynamic",
                "agent": status(a.pid), "edgeslotd": status(d.pid), "edgeslotd_before_agent": base}
    finally:
        for p in procs:
            p.terminate()
            p.wait(10)
        shutil.rmtree(w, ignore_errors=True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--member-mb", type=int, default=64)
    ap.add_argument("--bin-dir", action="append")
    ap.add_argument("--out")
    a = ap.parse_args()
    dirs = a.bin_dir
    if not dirs:
        for extra in ([], ["--target", "x86_64-unknown-linux-musl"]):
            subprocess.run(["cargo", "build", "-q", "--release", *extra, "-p", "edgeslotd", "-p", "edgeslot-tool"],
                           cwd=ROOT, check=True)
        dirs = [os.path.join(ROOT, "target/release"), os.path.join(ROOT, "target/x86_64-unknown-linux-musl/release")]
    runs = [measure(os.path.abspath(b), a.member_mb) for b in dirs]
    for r in runs:
        print(f"{r['libc']:14} agent rss {r['agent']['VmRSS']:6} KB peak {r['agent']['VmHWM']:6} KB | "
              f"edgeslotd rss {r['edgeslotd']['VmRSS']:6} KB peak {r['edgeslotd']['VmHWM']:6} KB", file=sys.stderr)
    res = {"step": "faz-5/04-ajan-bellek", "machine": f"x86_64 container ({os.uname().release}); board: ölçülmedi",
           "member_mb": a.member_mb, "runs": runs,
           "criterion": "agent idle RSS <= edgeslotd + 256 KB (code pages of the larger binary); "
                        "agent peak <= 2x edgeslotd (no package member held in memory)",
           "passed": all(r["agent"]["VmRSS"] <= r["edgeslotd"]["VmRSS"] + 256
                         and r["agent"]["VmHWM"] <= 2 * r["edgeslotd"]["VmHWM"] for r in runs)}
    text = json.dumps(res, indent=2, ensure_ascii=False)
    print(text)
    if a.out:
        open(a.out, "w").write(text + "\n")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
