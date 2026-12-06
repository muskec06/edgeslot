#!/usr/bin/env python3
"""Phase 11 gate (faz-11/06), x86_64 container; native aarch64 from the
arm-native workflow's results (D-049: no board).

  compose   scripts/compose_check.py: the edge stack names its services
            (`tcp://mosquitto:1883`), import-compose --mounts resolves them;
            healthcheck -> ready_port (faz-11/02)
  subuid    scripts/subuid_check.py: an id per plugin and a private /dev in
            a runtime that is not root (faz-10/04, faz-11/03)
  try       scripts/import_try.py: --try suggestions (the entrypoint
            script's defaults as --env) fix at least 6 of 7 with no
            hand-written advice (faz-11/04)
  arm       results/*-{compose,influx,subuid}-aarch64-native.json (cloud VM
            aarch64, not a board): compose and influx passed; subuid labelled
            with its fallback reason (faz-11/05); not re-run here
  influx    scripts/influx_check.py (Faz 10 gate's quick part)
  pgmounts  scripts/postgres_check.py --mounts (Faz 10 gate's quick part)
  nonroot   scripts/nginx_log_check.py --nonroot (Faz 10 gate's quick part)

Needs: root, docker, network to the image registries.
x86 and cloud VM numbers; board: not measured.

Usage: sudo python3 scripts/gate_faz11.py [--out results/<date>-gate-faz11.json]
"""
import argparse
import glob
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
    ("compose", ["scripts/compose_check.py", *BIN]),
    ("subuid", ["scripts/subuid_check.py", *BIN]),
    ("try", ["scripts/import_try.py", *BIN]),
    ("influx", ["scripts/influx_check.py", *BIN]),
    ("pgmounts", ["scripts/postgres_check.py", *BIN, "--mounts"]),
    ("nonroot", ["scripts/nginx_log_check.py", *BIN, "--nonroot"]),
]

KEEP = {
    "compose": ("wiring", "runs", "mqtt_value_in_influx"),
    "subuid": ("uids", "a_uid_reads_b_secret", "b_dev", "b_dev_null", "features_subuid"),
    "influx": ("paths_rewritten", "query", "query_after_restart", "run"),
    "pgmounts": ("paths_rewritten", "port_open_s", "query", "run"),
    "nonroot": ("http_codes", "run"),
}


def summary(name, r):
    if name == "try":
        return {"fixed_by_suggestion": r.get("fixed_by_suggestion"),
                "advice_applied": [i["name"] for i in r.get("images", []) if i.get("advice_applied")],
                "fixed": {i["name"]: i["options"] for i in r.get("images", []) if i.get("fixed_by_suggestion")}}
    return {k: r.get(k) for k in KEEP.get(name, ())}


def passed(name, r):
    if name == "try":
        return (r.get("fixed_by_suggestion", 0) >= 6
                and not any(i.get("advice_applied") for i in r.get("images", [])))
    return bool(r.get("passed"))


def arm():
    """The newest native aarch64 results of faz-11/05 in results/."""
    def newest(kind):
        files = sorted(glob.glob(os.path.join(ROOT, "results", f"*-{kind}-aarch64-native.json")))
        return (os.path.relpath(files[-1], ROOT), json.load(open(files[-1]))) if files else (None, {})
    (cf, c), (inf, i), (sf, s) = newest("compose"), newest("influx"), newest("subuid")
    labelled = all("cloud VM aarch64" in x.get("machine", "") for x in (c, i, s))
    ok = (labelled and c.get("passed") is True and i.get("passed") is True
          and (s.get("passed") is True or "plugins run as the runtime's user" in (s.get("features_subuid") or "")))
    return {"passed": ok, "seconds": 0, "files": [cf, inf, sf],
            "compose": c.get("passed"), "influx": i.get("passed"),
            "subuid": s.get("passed"), "subuid_note": s.get("features_subuid")}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    a = ap.parse_args()
    subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool"],
                   cwd=ROOT, check=True)
    runs = {}
    for name, cmd in RUNS:
        out = os.path.join(tempfile.gettempdir(), f"gate-faz11-{name}.json")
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
    runs["arm"] = arm()
    print(f"{'arm':9} {str(runs['arm']['passed']):5}     -  (results/, cloud VM)", file=sys.stderr)
    res = {"bench": "gate-faz11",
           "host": f"{platform.machine()} {platform.release()} (development container)",
           "board": "not measured (D-049)",
           "note": "x86 and cloud VM aarch64 numbers are not board numbers",
           "passed": all(r["passed"] for r in runs.values()), "runs": runs}
    if a.out:
        with open(a.out, "w") as f:
            f.write(json.dumps(res, indent=1, ensure_ascii=False) + "\n")
    print("gate-faz11:", "PASS" if res["passed"] else "FAIL")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
