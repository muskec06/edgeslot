#!/usr/bin/env python3
"""Phase 8 gate (faz-8/06), x86_64 and registry:2; ARM under qemu-user (D-049: no board).

  mounts    scripts/import_batch.py --import-arg=--mounts: all 20 images
            import, at least 12 run unchanged, nginx among them (faz-8/02)
  pgmounts  scripts/postgres_check.py --mounts: postgres with only
            `initdb -U postgres` (socket in its built-in /run/postgresql)
  try       scripts/import_try.py: `import --try` suggestions fix at
            least 4 of the remaining images (faz-8/03)
  pull      scripts/delta_measure.py --split --pull: `edgeslot pull` saves
            what a repository fetch saves (faz-8/04)
  armv7     scripts/import_batch.py --arch armv7 on nats, mosquitto, redis,
            nginx under qemu-user (emulation, faz-8/05): all four serve
  pgarmv7   scripts/postgres_check.py --arch armv7 --mounts (emulation)
  oci       scripts/fleet_sim.py --oci, 5 devices (Faz 7 gate's quick part)
  agent     scripts/agent_memory.py (Faz 7 gate's quick part)

The native aarch64 run (.github/workflows/arm-native.yml, GitHub arm64
runner) is not part of this gate: its results are in results/.

Needs: root, docker, qemu-user, network to the image registries.
x86 and emulation numbers; board: not measured.

Usage: python3 scripts/gate_faz8.py [--out results/<date>-gate-faz8.json]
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

ARM4 = "nats,mosquitto,redis,nginx"
RUNS = [
    ("mounts", ["scripts/import_batch.py", *BIN, "--import-arg=--mounts"]),
    ("pgmounts", ["scripts/postgres_check.py", *BIN, "--mounts"]),
    ("try", ["scripts/import_try.py", *BIN]),
    ("pull", ["scripts/delta_measure.py", "--split", "--pull", *BIN]),
    ("armv7", ["scripts/import_batch.py", *BIN, "--arch", "armv7", "--only", ARM4, "--import-arg=--mounts"]),
    ("pgarmv7", ["scripts/postgres_check.py", *BIN, "--arch", "armv7", "--mounts"]),
    ("oci", ["scripts/fleet_sim.py", "--oci", "--devices", "5", "--canary", "2"]),
    ("agent", ["scripts/agent_memory.py"]),
]


def working(r):
    return [i["name"] for i in r.get("images", []) if i.get("result") in ("serves", "runs")]


def summary(name, r):
    if name in ("mounts", "armv7"):
        return {"counts": r.get("counts"), "works_unchanged": r.get("works_unchanged"), "working": working(r)}
    if name in ("pgmounts", "pgarmv7"):
        return {k: r.get(k) for k in ("init", "port_open_s", "query", "run")}
    if name == "try":
        return {"fixed_by_suggestion": r.get("fixed_by_suggestion"), "with_suggestion": r.get("with_suggestion"),
                "fixed": {i["name"]: i["options"] for i in r.get("images", []) if i.get("fixed_by_suggestion")}}
    if name == "pull":
        return {p["name"]: {"fetch": p.get("new_sent"), "pull": p.get("pull_new_sent"),
                            "saved_percent": p.get("pull_saved_percent")} for p in r.get("pairs", [])}
    if name == "oci":
        return {"phases": r.get("phases"), "rss_kb": r.get("rss_kb"),
                "failed_checks": [k for k, v in (r.get("checks") or {}).items() if not v]}
    if name == "agent":
        return {x["libc"]: {"agent": x["agent"], "edgeslotd": x["edgeslotd"]} for x in r.get("runs", [])}
    return {}


def passed(name, r):
    if name == "mounts":
        return (len(r.get("images", [])) == 20 and "import" not in r.get("counts", {})
                and r.get("works_unchanged", 0) >= 12 and "nginx" in working(r))
    if name == "armv7":
        return sorted(working(r)) == sorted(ARM4.split(","))
    return bool(r.get("passed"))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    a = ap.parse_args()
    subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool"],
                   cwd=ROOT, check=True)
    runs = {}
    for name, cmd in RUNS:
        out = os.path.join(tempfile.gettempdir(), f"gate-faz8-{name}.json")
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
    res = {"bench": "gate-faz8",
           "host": f"{platform.machine()} {platform.release()} (development container)",
           "board": "not measured (D-049)",
           "note": "x86 and qemu-user numbers are not board numbers; byte counts do not depend on the machine",
           "passed": all(r["passed"] for r in runs.values()), "runs": runs}
    if a.out:
        with open(a.out, "w") as f:
            f.write(json.dumps(res, indent=1, ensure_ascii=False) + "\n")
    print("gate-faz8:", "PASS" if res["passed"] else "FAIL")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
