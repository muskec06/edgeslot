#!/usr/bin/env python3
"""Phase 12 gate (faz-12/06), x86_64 container; native aarch64 from the
arm-native workflow's results (D-049: no board).

  ready     scripts/after_timeout_check.py: a plugin `after` one whose
            ready_port never opens starts at after_timeout (60 s) with a
            warning; with `--ready-port none` at once (faz-12/02)
  survey    scripts/compose_survey.py: the field-style compose files; at
            least 3 services imported and 2 running, and every service that
            does not run has its reason (import error or plugin log) (faz-12/04)
  profile   packaging/apparmor/edgeslotd parses (apparmor_parser -Q), when
            the parser is installed (faz-12/03)
  arm       results/*-{after-timeout,compose-survey,subuid-apparmor,
            nginx-nonroot-apparmor}-aarch64-native.json (cloud VM aarch64,
            not a board): labelled and passed (faz-12/03, 05); not re-run here
  compose   scripts/compose_check.py (Faz 11 gate's quick part)
  subuid    scripts/subuid_check.py (Faz 11 gate's quick part)

Needs: root, network to the image registries.
x86 and cloud VM numbers; board: not measured.

Usage: sudo python3 scripts/gate_faz12.py [--out results/<date>-gate-faz12.json]
"""
import argparse
import glob
import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BIN = ["--bin-dir", "target/release"]

RUNS = [
    ("ready", ["scripts/after_timeout_check.py", *BIN]),
    ("survey", ["scripts/compose_survey.py", *BIN]),
    ("compose", ["scripts/compose_check.py", *BIN]),
    ("subuid", ["scripts/subuid_check.py", *BIN]),
]


def explained(sv):
    if sv.get("state") == "running" and sv.get("restarts") == 0:
        return True
    return bool(sv.get("error") or sv.get("log_tail"))


def summary(name, r):
    if name == "ready":
        return {"cases": [(c["telegraf_ready_port"], c["port_1883_s"]) for c in r.get("cases", [])]}
    if name == "survey":
        return {k: r.get(k) for k in ("services", "imported", "running_no_restart", "causes")}
    if name == "compose":
        return {"runs": r.get("runs"), "mqtt_value_in_influx": r.get("mqtt_value_in_influx")}
    return {"uids": r.get("uids"), "b_dev": r.get("b_dev")}


def passed(name, r):
    if name == "survey":
        svs = [sv for st in r.get("stacks", {}).values() for sv in st["services"].values()]
        return (r.get("imported", 0) >= 3 and r.get("running_no_restart", 0) >= 2
                and all(explained(sv) for sv in svs))
    return bool(r.get("passed"))


def profile():
    if not shutil.which("apparmor_parser"):
        return {"passed": True, "seconds": 0, "note": "apparmor_parser not installed: not checked"}
    p = subprocess.run(["apparmor_parser", "-Q", "-K", os.path.join(ROOT, "packaging", "apparmor", "edgeslotd")],
                       capture_output=True, text=True)
    return {"passed": p.returncode == 0, "seconds": 0, "parser": p.stderr.strip()[-200:]}


def arm():
    out, ok = {"seconds": 0, "files": []}, True
    for kind in ("after-timeout", "compose-survey", "subuid-apparmor", "nginx-nonroot-apparmor"):
        files = sorted(glob.glob(os.path.join(ROOT, "results", f"*-{kind}-aarch64-native.json")))
        r = json.load(open(files[-1])) if files else {}
        good = "cloud VM aarch64" in r.get("machine", "") and passed("survey" if kind == "compose-survey" else kind, r)
        out["files"].append(os.path.relpath(files[-1], ROOT) if files else None)
        out[kind] = good
        ok = ok and good
    out["passed"] = ok
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    a = ap.parse_args()
    subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool"],
                   cwd=ROOT, check=True)
    runs = {}
    for name, cmd in RUNS:
        out = os.path.join(tempfile.gettempdir(), f"gate-faz12-{name}.json")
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
    runs["profile"] = profile()
    runs["arm"] = arm()
    for n in ("profile", "arm"):
        print(f"{n:8} {str(runs[n]['passed']):5}     -", file=sys.stderr)
    res = {"bench": "gate-faz12",
           "host": f"{platform.machine()} {platform.release()} (development container)",
           "board": "not measured (D-049)",
           "note": "x86 and cloud VM aarch64 numbers are not board numbers",
           "passed": all(r["passed"] for r in runs.values()), "runs": runs}
    if a.out:
        with open(a.out, "w") as f:
            f.write(json.dumps(res, indent=1, ensure_ascii=False) + "\n")
    print("gate-faz12:", "PASS" if res["passed"] else "FAIL")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
