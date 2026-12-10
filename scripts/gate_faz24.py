#!/usr/bin/env python3
"""Phase 24 gate (faz-24/05): what the phase 23 gate left open, end to
end, x86_64 container (D-049: no board).

  timeout     a device stuck on trial times out and counts as a failure
              (faz-24/01; engine test with a fake clock)
  lockout     over real HTTP: wrong passwords from one address (127.0.0.2)
              are limited, and the user still signs in from another
              (127.0.0.1) (faz-24/01)
  qr          the panel's QR encoder: 12 symbols against known digests,
              read back with zbarimg where it is installed (faz-24/02)
  journal     10 000 devices x 8 keys (1000 with --quick): the 5-minute
              write is a journal record smaller than the snapshot, the
              store lock is held < 20 ms, a reload gives the same data
              (faz-24/03)
  window      outside its maintenance window a real agent gets neither
              the rollout nor new configuration; when the window goes,
              both arrive; engine and calendar tests (faz-24/04)
  totp, metrics, history
              the phase 23 gate's own checks, again
  units       cargo test: edgeslot-fleet, edgeslotd, the agent fleet tests
  size        edgeslot-fleet binary (x86_64 musl), panel assets (review)

Usage: python3 scripts/gate_faz24.py [--out results/<date>-gate-faz24.json] [--keep] [--quick]
x86 numbers only; board: not measured.
"""
import argparse
import http.client
import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gate_faz21 import run  # noqa: E402
from gate_faz22 import stop  # noqa: E402
from gate_faz23 import (ROOT, cargo_tests, check_history, check_metrics,  # noqa: E402
                        check_totp, start)


def login_from(base, source, user, password):
    host, port = base.split("//")[1].split(":")
    c = http.client.HTTPConnection(host, int(port), timeout=20, source_address=(source, 0))
    c.request("POST", "/api/v1/session", json.dumps({"user": user, "password": password}),
              {"Content-Type": "application/json"})
    s = c.getresponse().status
    c.close()
    return s


def check_lockout(fleet, w, procs):
    r = {}
    data = os.path.join(w, "lockout")
    pw = "the right gate password"
    p = subprocess.run([fleet, "admin", "user", "ana", "--data", data, "--role", "operator"],
                       input=pw + "\n", capture_output=True, text=True)
    r["user_rc"] = p.returncode
    srv, base = start(fleet, data, [], procs)
    codes = [login_from(base, "127.0.0.2", "ana", f"wrong {i}") for i in range(15)]
    r["attacker"] = {str(c): codes.count(c) for c in sorted(set(codes))}
    r["attacker_right_password"] = login_from(base, "127.0.0.2", "ana", pw)
    r["user_other_address"] = login_from(base, "127.0.0.1", "ana", pw)
    stop(srv)
    ok = (r["user_rc"] == 0 and codes.count(401) >= 5 and codes[-1] == 429
          and r["attacker_right_password"] == 429 and r["user_other_address"] == 200)
    return ok, r


def check_qr():
    p = subprocess.run(["node", os.path.join(ROOT, "scripts", "qr_test.js")], cwd=ROOT,
                       capture_output=True, text=True)
    zbar = shutil.which("zbarimg") is not None
    return p.returncode == 0, {"ok": p.returncode == 0, "zbarimg": zbar,
                               "out": (p.stdout + p.stderr).strip()[-300:]}


def check_journal(devices):
    run(["cargo", "build", "-q", "--release", "-p", "edgeslot-fleet", "--example", "history_size"], cwd=ROOT)
    exe = os.path.join(ROOT, "target", "release", "examples", "history_size")
    p = subprocess.run([exe, str(devices)], cwd=ROOT, capture_output=True, text=True)
    lines = [x for x in p.stdout.splitlines() if x.startswith("{")]
    if p.returncode != 0 or not lines:
        return False, {"rc": p.returncode, "tail": (p.stdout + p.stderr)[-500:]}
    r = json.loads(lines[-1])
    keep = ("devices", "keys", "snapshot_bytes", "snapshot_ms", "journal_bytes", "journal_ms",
            "lock_hold_one_ms", "lock_hold_chunk_ms", "journal_hold_ms", "read_ms",
            "bytes_per_day_5min", "bytes_per_day_snapshots_only", "same_after_reload")
    r = {k: r.get(k) for k in keep}
    ok = (r["same_after_reload"] is True and r["journal_bytes"] < r["snapshot_bytes"]
          and r["lock_hold_chunk_ms"] < 20 and r["journal_hold_ms"] < 20)
    return ok, r


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--keep", action="store_true", help="keep the work folder (debugging)")
    ap.add_argument("--quick", action="store_true", help="fewer devices; skip the long cargo checks")
    a = ap.parse_args()
    run(["cargo", "build", "-q", "--release", "-p", "edgeslot-fleet", "--bin", "edgeslot-fleet"], cwd=ROOT)
    fleet = os.path.join(ROOT, "target", "release", "edgeslot-fleet")
    w = tempfile.mkdtemp(prefix="es-gate24-")
    procs = []
    checks, out = {}, {"machine": f"{platform.machine()} container (x86; board: not measured)"}
    try:
        checks["lockout"], out["lockout"] = check_lockout(fleet, w, procs)
        checks["totp"], out["totp"] = check_totp(fleet, w, procs)
        checks["history"], out["history"] = check_history(fleet, w, procs, a.quick)
        checks["metrics"], out["metrics"] = check_metrics(fleet, w, procs, 100 if a.quick else 10_000)
    finally:
        for p in procs:
            if p.poll() is None:
                p.terminate()
        for p in procs:
            try:
                p.wait(timeout=30)
            except subprocess.TimeoutExpired:
                p.kill()
    checks["qr"], out["qr"] = check_qr()
    checks["journal"], out["journal"] = check_journal(1000 if a.quick else 10_000)

    lib = ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "--"]
    out["timeout"] = cargo_tests("timeout", lib + ["a_device_stuck_on_trial_times_out"])
    fleet_test = ["cargo", "test", "-q", "-p", "edgeslot-tool", "--test", "fleet", "--"]
    out["window"] = {
        "agent": cargo_tests("window", fleet_test + ["a_closed_maintenance_window_holds_updates_back"]),
        "engine": cargo_tests("window", lib + ["windows::", "outside_its_window"]),
    }
    checks["timeout"] = out["timeout"]["ok"]
    checks["window"] = all(v["ok"] for v in out["window"].values())

    if a.quick:
        print(json.dumps({"checks": checks, **out}, indent=2), "\nwork:", w)
        sys.exit(0 if all(checks.values()) else 1)

    t = {}
    for name, cmd in (("fleet", ["cargo", "test", "-q", "-p", "edgeslot-fleet"]),
                      ("edgeslotd", ["cargo", "test", "-q", "-p", "edgeslotd"]),
                      ("agent", ["cargo", "test", "-q", "-p", "edgeslot-tool", "--test", "fleet"])):
        t[name] = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True).returncode == 0
    checks["units"] = all(t.values())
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
    if not a.keep:
        shutil.rmtree(w, ignore_errors=True)
    sys.exit(0 if all(checks.values()) else 1)


if __name__ == "__main__":
    main()
