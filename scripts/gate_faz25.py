#!/usr/bin/env python3
"""Phase 25 gate (faz-25/05): security and endurance, end to end, x86_64
container (D-049: no board).

  edge_audit  the device-side audit's regressions (faz-25/01): private
              config files, capped answers, a link or FIFO as plugin log,
              the pinned server key, the plain-http warning, 3000 hostile
              answers + 2000 signed hostile config names; a second agent
              on one cache refuses to start (real agent processes)
  dns         a webhook goes to the address that was checked (fake
              resolver: public first, local after) and https pinned
              through curl --resolve against a local TLS server (faz-25/02)
  load        heartbeat p99 < 50 ms with 10 000 devices sending while the
              history of 10 000 more is written every 10 s (faz-25/03;
              1000 + 1000 with --quick)
  window      window_wait skips a device whose window never opens; the
              agent end to end with the device and config views (faz-25/04)
  lockout, qr, journal, timeout
              the phase 24 gate's own checks, again
  units       cargo test: edgeslot-fleet, edgeslotd, edgeslot-tool
  size        edgeslot-fleet binary (x86_64 musl), panel assets (review)

Usage: python3 scripts/gate_faz25.py [--out results/<date>-gate-faz25.json] [--quick]
x86 numbers only; board: not measured.
"""
import argparse
import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gate_faz21 import run  # noqa: E402
from gate_faz23 import ROOT, cargo_tests  # noqa: E402
from gate_faz24 import check_journal, check_lockout, check_qr  # noqa: E402


def check_load(quick):
    n = "1000" if quick else "10000"
    secs = "30" if quick else "180"
    p = subprocess.run([sys.executable, os.path.join(ROOT, "scripts", "history_load.py"), "--devices", n,
                        "--history", n, "--seconds", secs], cwd=ROOT, capture_output=True, text=True)
    try:
        r = json.loads(p.stdout)
    except ValueError:
        return False, {"rc": p.returncode, "tail": (p.stdout + p.stderr)[-600:]}
    out = {"devices": r["devices"], "history_devices": r["history_devices"], "seconds": r["seconds"],
           "quiet_ms": r["quiet"]["latency_ms"], "writing_ms": r["writing"]["latency_ms"],
           "errors": r["writing"]["errors"], "writes": len(r["writing"]["writes"]),
           "snapshots": sum(w["kind"] == "snapshot" for w in r["writing"]["writes"]),
           "max_hold_ms": max((w["hold_ms"] for w in r["writing"]["writes"]), default=None)}
    return bool(r["pass"]), out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--quick", action="store_true", help="fewer devices; skip the long cargo checks")
    a = ap.parse_args()
    run(["cargo", "build", "-q", "--release", "-p", "edgeslot-fleet", "--bin", "edgeslot-fleet",
         "--example", "fleet_load", "--example", "history_size"], cwd=ROOT)
    fleet = os.path.join(ROOT, "target", "release", "edgeslot-fleet")
    checks, out = {}, {"machine": f"{platform.machine()} container, {os.cpu_count()} CPUs (x86; board: not measured)"}

    tool_lib = ["cargo", "test", "-q", "-p", "edgeslot-tool", "--lib", "--"]
    fleet_test = ["cargo", "test", "-q", "-p", "edgeslot-tool", "--test", "fleet", "--"]
    fleet_lib = ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "--"]
    out["edge_audit"] = {
        "agent": cargo_tests("edge", tool_lib + ["fleet::tests::"]),
        "lock": cargo_tests("edge", fleet_test + ["a_second_agent_on_the_same_cache_refuses_to_start"]),
    }
    out["dns"] = {
        "webhook": cargo_tests("dns", fleet_lib + ["a_webhook_goes_to_the_address_that_was_checked",
                                                   "webhooks_to_this_machine"]),
        "https": cargo_tests("dns", ["cargo", "test", "-q", "-p", "edgeslot-tool", "--test", "https"]),
    }
    out["window"] = {
        "engine": cargo_tests("window", fleet_lib + ["window", "windows::"]),
        "agent": cargo_tests("window", fleet_test + ["a_closed_maintenance_window_holds_updates_back"]),
    }
    out["timeout"] = cargo_tests("timeout", fleet_lib + ["a_device_stuck_on_trial_times_out"])
    for k in ("edge_audit", "dns", "window"):
        checks[k] = all(v["ok"] for v in out[k].values())
    checks["timeout"] = out["timeout"]["ok"]

    w = tempfile.mkdtemp(prefix="es-gate25-")
    procs = []
    try:
        checks["lockout"], out["lockout"] = check_lockout(fleet, w, procs)
    finally:
        for p in procs:
            if p.poll() is None:
                p.terminate()
                p.wait(timeout=30)
        shutil.rmtree(w, ignore_errors=True)
    checks["qr"], out["qr"] = check_qr()
    checks["journal"], out["journal"] = check_journal(1000 if a.quick else 10_000)
    checks["load"], out["load"] = check_load(a.quick)

    if a.quick:
        print(json.dumps({"checks": checks, **out}, indent=2))
        sys.exit(0 if all(checks.values()) else 1)

    t = {}
    for name, cmd in (("fleet", ["cargo", "test", "-q", "-p", "edgeslot-fleet"]),
                      ("edgeslotd", ["cargo", "test", "-q", "-p", "edgeslotd"]),
                      ("tool", ["cargo", "test", "-q", "-p", "edgeslot-tool"])):
        t[name] = cargo_tests(name, cmd)
    checks["units"] = all(v["ok"] for v in t.values())
    out["units"] = t

    musl = os.path.join(ROOT, "target", "x86_64-unknown-linux-musl", "release", "edgeslot-fleet")
    run(["cargo", "build", "-q", "--release", "-p", "edgeslot-fleet", "--target", "x86_64-unknown-linux-musl"],
        cwd=ROOT)
    web = os.path.join(ROOT, "crates", "edgeslot-fleet", "web")
    out["size"] = {"edgeslot_fleet_x86_64_musl_bytes": os.path.getsize(musl),
                   "panel_assets_bytes": sum(os.path.getsize(os.path.join(web, f)) for f in os.listdir(web))}

    out["checks"] = checks
    out["pass"] = sum(bool(v) for v in checks.values())
    out["total"] = len(checks)
    text = json.dumps(out, indent=2, ensure_ascii=False)
    print(text)
    if a.out:
        with open(a.out, "w") as f:
            f.write(text + "\n")
    sys.exit(0 if all(checks.values()) else 1)


if __name__ == "__main__":
    main()
