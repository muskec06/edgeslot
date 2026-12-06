#!/usr/bin/env python3
"""Phase 10 gate (faz-10/06), x86_64 container (D-049: no board).

  after     scripts/after_check.py: telegraf waits for mosquitto with
            `after`; restarts without it, none with it (faz-10/02)
  compose   scripts/compose_check.py: mosquitto + influxdb + telegraf from
            a compose file, MQTT -> telegraf -> influx (faz-10/03)
  subuid    scripts/subuid_check.py: a runtime that is not root gives each
            plugin an id of its subuid range (faz-10/04)
  influx    scripts/influx_check.py: influxdb 2.7 --mounts, data at its own
            path, kept across a restart (faz-10/05)
  pgmounts  scripts/postgres_check.py --mounts: no rewritten path (faz-10/05)
  links     scripts/nginx_log_check.py (Faz 9 gate's quick part)
  nonroot   scripts/nginx_log_check.py --nonroot (Faz 9 gate's quick part)

Needs: root, docker, network to the image registries.
x86 numbers; board: not measured.

Usage: sudo python3 scripts/gate_faz10.py [--out results/<date>-gate-faz10.json]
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
    ("after", ["scripts/after_check.py", *BIN]),
    ("compose", ["scripts/compose_check.py", *BIN]),
    ("subuid", ["scripts/subuid_check.py", *BIN]),
    ("influx", ["scripts/influx_check.py", *BIN]),
    ("pgmounts", ["scripts/postgres_check.py", *BIN, "--mounts"]),
    ("links", ["scripts/nginx_log_check.py", *BIN]),
    ("nonroot", ["scripts/nginx_log_check.py", *BIN, "--nonroot"]),
]

KEEP = {
    "after": None,
    "compose": ("runs", "mem_in_influx_s", "mqtt_value_in_influx"),
    "subuid": ("uids", "a_uid_reads_b_secret", "a_escape_tmp", "c_mount_write", "features_subuid"),
    "influx": ("paths_rewritten", "query", "query_after_restart", "run"),
    "pgmounts": ("paths_rewritten", "port_open_s", "query", "run"),
    "links": ("http_codes", "run"),
    "nonroot": ("http_codes", "run"),
}


def summary(name, r):
    keys = KEEP.get(name)
    if keys is None:  # after_check: keep the top-level numbers
        return {k: v for k, v in r.items() if not isinstance(v, (list, dict)) or k in ("without", "with")}
    return {k: r.get(k) for k in keys}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    a = ap.parse_args()
    subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool"],
                   cwd=ROOT, check=True)
    runs = {}
    for name, cmd in RUNS:
        out = os.path.join(tempfile.gettempdir(), f"gate-faz10-{name}.json")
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
            runs[name] = {"passed": bool(r.get("passed")) and p.returncode == 0, "seconds": secs,
                          **summary(name, r)}
        print(f"{name:9} {str(runs[name]['passed']):5} {secs:5}s  {runs[name].get('error', '')}", file=sys.stderr)
    res = {"bench": "gate-faz10",
           "host": f"{platform.machine()} {platform.release()} (development container)",
           "board": "not measured (D-049)",
           "note": "x86 numbers are not board numbers",
           "passed": all(r["passed"] for r in runs.values()), "runs": runs}
    if a.out:
        with open(a.out, "w") as f:
            f.write(json.dumps(res, indent=1, ensure_ascii=False) + "\n")
    print("gate-faz10:", "PASS" if res["passed"] else "FAIL")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
