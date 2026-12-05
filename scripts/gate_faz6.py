#!/usr/bin/env python3
"""Phase 6 gate (faz-6/06), x86_64 and registry:2 (D-049: no board).

  delta     scripts/delta_measure.py --split: delta downloads with one
            package per architecture (5 image pairs); none costs more than
            a whole download, a manifest-only change saves >= 90 %
  oci       scripts/fleet_sim.py --oci, 5 devices: staged rollout, rollback
            and runtime update with the repository in registry:2
  status    scripts/fleet_sim.py, 20 devices: as before plus a version that
            passes probation and keeps crashing, refused by --max-restarts
  import    scripts/import_batch.py: all 20 convertible images import; at
            least 5 run with no option (the faz-6/05 measurement)
  glibc     scripts/import_compare.py --only fluent-bit,promtail (Faz 5)
  agent     scripts/agent_memory.py: agent memory budget (Faz 5)

Needs: docker (daemon; registry:2 and images from mirror.gcr.io), network
to the image registries. x86 numbers; board: not measured.

Usage: python3 scripts/gate_faz6.py [--out results/<date>-gate-faz6.json]
"""
import argparse
import json
import os
import platform
import subprocess
import sys
import tempfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

RUNS = [
    ("delta", ["scripts/delta_measure.py", "--split"]),
    ("oci", ["scripts/fleet_sim.py", "--oci", "--devices", "5", "--canary", "2"]),
    ("status", ["scripts/fleet_sim.py"]),
    ("import", ["scripts/import_batch.py"]),
    ("glibc", ["scripts/import_compare.py", "--only", "fluent-bit,promtail"]),
    ("agent", ["scripts/agent_memory.py"]),
]


def summary(name, r):
    if name == "delta":
        return {p["name"]: {"new_sent": p.get("new_sent"), "saved_percent": p.get("saved_percent")}
                for p in r.get("pairs", [])}
    if name in ("oci", "status"):
        return {"phases": r.get("phases"), "rss_kb": r.get("rss_kb"),
                "failed_checks": [k for k, v in (r.get("checks") or {}).items() if not v]}
    if name == "import":
        return {"counts": r.get("counts"), "works_unchanged": r.get("works_unchanged")}
    if name == "glibc":
        return {c["name"]: {"start_ms": c.get("edgeslot", {}).get("start_ms"),
                            "docker_start_ms": c.get("docker", {}).get("start_ms")}
                for c in r.get("cases", [])}
    if name == "agent":
        return {x["libc"]: {"agent": x["agent"], "edgeslotd": x["edgeslotd"]} for x in r.get("runs", [])}
    return {}


def passed(name, r):
    if name == "import":
        c = r.get("counts", {})
        return len(r.get("images", [])) == 20 and "import" not in c and r.get("works_unchanged", 0) >= 5
    return bool(r.get("passed"))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    a = ap.parse_args()
    subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool"],
                   cwd=ROOT, check=True)
    runs = {}
    for name, cmd in RUNS:
        out = os.path.join(tempfile.gettempdir(), f"gate-faz6-{name}.json")
        if os.path.exists(out):
            os.remove(out)
        t0 = time.monotonic()
        p = subprocess.run([sys.executable, *cmd, "--out", out], cwd=ROOT, capture_output=True, text=True,
                           timeout=5400)
        secs = round(time.monotonic() - t0)
        if not os.path.exists(out):
            runs[name] = {"passed": False, "seconds": secs,
                          "error": f"exit {p.returncode}: {p.stderr.strip()[-400:]}"}
        else:
            r = json.load(open(out))
            runs[name] = {"passed": passed(name, r) and p.returncode == 0, "seconds": secs, **summary(name, r)}
        print(f"{name:8} {str(runs[name]['passed']):5} {secs:5}s  {runs[name].get('error', '')}", file=sys.stderr)
    res = {"bench": "gate-faz6",
           "host": f"{platform.machine()} {platform.release()} (development container)",
           "board": "not measured (D-049)",
           "note": "x86 numbers are not board numbers; byte counts do not depend on the machine",
           "passed": all(r["passed"] for r in runs.values()), "runs": runs}
    if a.out:
        with open(a.out, "w") as f:
            f.write(json.dumps(res, indent=1, ensure_ascii=False) + "\n")
    print("gate-faz6:", "PASS" if res["passed"] else "FAIL")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
