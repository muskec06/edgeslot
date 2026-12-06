#!/usr/bin/env python3
"""Phase 9 gate (faz-9/06), x86_64 container; native aarch64 from the
arm-native workflow's results (D-049: no board).

  links     scripts/nginx_log_check.py: nginx --mounts serves (200) and its
            access and error logs reach plugin.log through the package's
            signed [[link]]s (faz-9/02, root fix in faz-9/05)
  nonroot   scripts/nginx_log_check.py --nonroot: the same with the runtime
            running as nobody, mounts in a user namespace (faz-9/03)
  try       scripts/import_try.py: `import --try` suggestions, --config
            included, fix at least 6 of the 7 remaining images (faz-9/05)
  arm       results/*-aarch64-native.json of the arm-native workflow (cloud
            VM aarch64, not a board): bench and Docker comparison present,
            labelled, passed (faz-9/04); not re-run here (needs the runner)
  pgmounts  scripts/postgres_check.py --mounts (Faz 8 gate's quick part)
  pull      scripts/delta_measure.py --split --pull (Faz 8 gate's quick part)

Needs: root, docker, network to the image registries.
x86 and cloud VM numbers; board: not measured.

Usage: python3 scripts/gate_faz9.py [--out results/<date>-gate-faz9.json]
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
    ("links", ["scripts/nginx_log_check.py", *BIN]),
    ("nonroot", ["scripts/nginx_log_check.py", *BIN, "--nonroot"]),
    ("try", ["scripts/import_try.py", *BIN]),
    ("pgmounts", ["scripts/postgres_check.py", *BIN, "--mounts"]),
    ("pull", ["scripts/delta_measure.py", "--split", "--pull", *BIN]),
]


def summary(name, r):
    if name in ("links", "nonroot"):
        return {"http_codes": r.get("http_codes"), "run": r.get("run"),
                "access_log": bool(r.get("access_log_in_plugin_log")),
                "user_namespace_mount": (r.get("features") or {}).get("user_namespace_mount")}
    if name == "try":
        return {"fixed_by_suggestion": r.get("fixed_by_suggestion"), "with_suggestion": r.get("with_suggestion"),
                "fixed": {i["name"]: i["options"] for i in r.get("images", []) if i.get("fixed_by_suggestion")}}
    if name == "pgmounts":
        return {k: r.get(k) for k in ("init", "port_open_s", "query", "run")}
    if name == "pull":
        return {p["name"]: {"fetch": p.get("new_sent"), "pull": p.get("pull_new_sent"),
                            "saved_percent": p.get("pull_saved_percent")} for p in r.get("pairs", [])}
    return {}


def passed(name, r):
    if name == "try":
        return r.get("fixed_by_suggestion", 0) >= 6
    return bool(r.get("passed"))


def arm():
    """The newest native aarch64 results in results/."""
    def newest(pat):
        files = sorted(glob.glob(os.path.join(ROOT, "results", pat)))
        return (os.path.relpath(files[-1], ROOT), json.load(open(files[-1]))) if files else (None, {})
    bf, b = newest("*-bench-aarch64-native.json")
    cf, c = newest("*-import-compare-aarch64-native.json")
    rows = (b.get("footprint") or {}).get("rows") or [{}]
    ok = (b.get("arch") == "aarch64" and "not a board" in b.get("label", "")
          and c.get("passed") is True and "cloud VM aarch64" in c.get("machine", ""))
    return {"passed": ok, "seconds": 0, "files": [bf, cf],
            "idle_rss_kb": rows[0].get("daemon_rss_kb"), "boot_ms": rows[0].get("boot_ms"),
            "p99_us": ((b.get("bus") or {}).get("latency") or {}).get("p99_us"),
            "start_ms": {x["name"]: [x.get("edgeslot", {}).get("start_ms"), x.get("docker", {}).get("start_ms")]
                         for x in c.get("cases", [])}}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    a = ap.parse_args()
    subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool"],
                   cwd=ROOT, check=True)
    runs = {}
    for name, cmd in RUNS:
        out = os.path.join(tempfile.gettempdir(), f"gate-faz9-{name}.json")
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
    res = {"bench": "gate-faz9",
           "host": f"{platform.machine()} {platform.release()} (development container)",
           "board": "not measured (D-049)",
           "note": "x86 and cloud VM aarch64 numbers are not board numbers",
           "passed": all(r["passed"] for r in runs.values()), "runs": runs}
    if a.out:
        with open(a.out, "w") as f:
            f.write(json.dumps(res, indent=1, ensure_ascii=False) + "\n")
    print("gate-faz9:", "PASS" if res["passed"] else "FAIL")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
