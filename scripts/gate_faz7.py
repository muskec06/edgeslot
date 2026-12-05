#!/usr/bin/env python3
"""Phase 7 gate (faz-7/06), x86_64 and registry:2 (D-049: no board).

  import    scripts/import_batch.py: all 20 convertible images import; at
            least 11 run with no option, caddy, traefik and coredns among
            them (ports below 1024, faz-7/03)
  ocidelta  scripts/delta_measure.py --oci --split: delta downloads from a
            registry namespace (faz-7/04); none costs more than a whole
            download, a manifest-only change saves >= 90 %
  postgres  scripts/postgres_check.py: postgres 16 imported with --init
            starts from an empty data folder and answers SQL (faz-7/05)
  oci       scripts/fleet_sim.py --oci, 5 devices (Faz 6): staged rollout,
            rollback and runtime update with the repository in registry:2
  agent     scripts/agent_memory.py: agent memory budget (Faz 5)

Needs: root, docker (daemon; registry:2 and images from mirror.gcr.io),
network to the image registries. x86 numbers; board: not measured.

Usage: python3 scripts/gate_faz7.py [--out results/<date>-gate-faz7.json]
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
BIN = ["--bin-dir", "target/release"]

RUNS = [
    ("import", ["scripts/import_batch.py", *BIN]),
    ("ocidelta", ["scripts/delta_measure.py", "--oci", "--split", *BIN]),
    ("postgres", ["scripts/postgres_check.py", *BIN]),
    ("oci", ["scripts/fleet_sim.py", "--oci", "--devices", "5", "--canary", "2"]),
    ("agent", ["scripts/agent_memory.py"]),
]
LOW_PORT = ("caddy", "traefik", "coredns")


def summary(name, r):
    if name == "import":
        serving = [i["name"] for i in r.get("images", []) if i.get("result") in ("serves", "runs")]
        return {"counts": r.get("counts"), "works_unchanged": r.get("works_unchanged"), "working": serving}
    if name == "ocidelta":
        return {p["name"]: {"new_sent": p.get("new_sent"), "saved_percent": p.get("saved_percent")}
                for p in r.get("pairs", [])}
    if name == "postgres":
        return {k: r.get(k) for k in ("package_bytes", "port_open_s", "query", "run")}
    if name == "oci":
        return {"phases": r.get("phases"), "rss_kb": r.get("rss_kb"),
                "failed_checks": [k for k, v in (r.get("checks") or {}).items() if not v]}
    if name == "agent":
        return {x["libc"]: {"agent": x["agent"], "edgeslotd": x["edgeslotd"]} for x in r.get("runs", [])}
    return {}


def passed(name, r):
    if name == "import":
        c = r.get("counts", {})
        ok = {i["name"] for i in r.get("images", []) if i.get("result") in ("serves", "runs")}
        return (len(r.get("images", [])) == 20 and "import" not in c and r.get("works_unchanged", 0) >= 11
                and all(n in ok for n in LOW_PORT))
    return bool(r.get("passed"))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    a = ap.parse_args()
    subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool"],
                   cwd=ROOT, check=True)
    runs = {}
    for name, cmd in RUNS:
        out = os.path.join(tempfile.gettempdir(), f"gate-faz7-{name}.json")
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
        print(f"{name:9} {str(runs[name]['passed']):5} {secs:5}s  {runs[name].get('error', '')}", file=sys.stderr)
    res = {"bench": "gate-faz7",
           "host": f"{platform.machine()} {platform.release()} (development container)",
           "board": "not measured (D-049)",
           "note": "x86 numbers are not board numbers; byte counts do not depend on the machine",
           "passed": all(r["passed"] for r in runs.values()), "runs": runs}
    if a.out:
        with open(a.out, "w") as f:
            f.write(json.dumps(res, indent=1, ensure_ascii=False) + "\n")
    print("gate-faz7:", "PASS" if res["passed"] else "FAIL")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
