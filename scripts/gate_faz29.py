#!/usr/bin/env python3
"""Phase 29 gate (faz-29/05): enterprise operation, end to end, x86_64
container (D-049: no board).

  backup      heartbeat p99 < 50 ms with 10 000 devices sending while a
              backup of 10 000 more devices' history is pulled every 30 s;
              the server's RSS peak during backups at most 20 % over the
              same run without them, every backup complete (faz-29/01;
              1000 + 1000 with --quick)
  lock        the whole tests/fleet.rs binary run again and again, 4 at a
              time, with no retries, and the lock unit tests (faz-29/02)
  scoped      over real HTTP, an operator scoped to site=izmir sees only
              izmir's devices, groups and events; another site's device,
              a rollout without her site, the fleet history, enrollment and
              the event export are refused (404/403) and logged (faz-29/03)
  report      over real HTTP with --require-approval: proposals, a refused
              self-approval, an approval and a rejection appear in the
              audit report with their waits; the report's signed head is
              found in an export taken after it (`edgeslot verify-events
              --anchor`); a viewer and an operator get 403 (faz-29/04)
  rss, bulk, approval_notify, audit_visibility, config_approval, anchor,
  approval, chain, tmp, idle, lockout, qr, journal
              the phase 28, 27, 26 and 24 gates' own checks, again
  units       cargo test: edgeslot-fleet, edgeslotd, edgeslot-tool
  size        edgeslot-fleet binary (x86_64 musl), panel assets (review)

Usage: python3 scripts/gate_faz29.py [--out results/<date>-gate-faz29.json] [--quick] [--only a,b]
x86 numbers only; board: not measured.
"""
import argparse
import concurrent.futures
import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gate_faz21 import run  # noqa: E402
from gate_faz22 import stop  # noqa: E402
from gate_faz23 import ROOT, cargo_tests, start  # noqa: E402
from gate_faz24 import check_journal, check_lockout, check_qr  # noqa: E402
from gate_faz26 import REL, call, check_approval, check_chain, check_idle, token  # noqa: E402
from gate_faz27 import check_anchor, check_config_approval, check_tmp  # noqa: E402
from gate_faz28 import check_approval_notify, check_audit_visibility, check_bulk, check_rss  # noqa: E402


def check_backup(quick):
    n = "1000" if quick else "10000"
    secs = "60" if quick else "180"
    p = subprocess.run([sys.executable, os.path.join(ROOT, "scripts", "history_load.py"), "--devices", n,
                        "--history", n, "--seconds", secs, "--runs", "quiet,backup", "--no-build"],
                       cwd=ROOT, capture_output=True, text=True)
    try:
        r = json.loads(p.stdout)
    except ValueError:
        return False, {"rc": p.returncode, "tail": (p.stdout + p.stderr)[-600:]}
    q, b = r["quiet"], r["backup"]
    backups = b.get("backups", [])
    out = {"devices": int(n), "seconds": int(secs), "quiet_ms": q["latency_ms"], "backup_ms": b["latency_ms"],
           "errors": b["errors"], "rss_quiet_max_kb": q["rss_max_kb"], "rss_backup_max_kb": b["rss_max_kb"],
           "rss_backup_extra_kb": r["rss_backup_extra_kb"],
           "backups": [x.get("bytes") or x.get("error") for x in backups]}
    # The last one may be cut by the end of the run.
    whole = [x for x in backups[:-1] if "bytes" in x]
    ok = (bool(q["rss_max_kb"]) and r["rss_backup_extra_kb"] <= 0.2 * q["rss_max_kb"]
          and b["latency_ms"]["p99"] < 50 and not b["errors"] and len(whole) >= 1
          and len(whole) == len(backups) - 1)
    return ok, out


def check_lock(quick):
    runs = 8 if quick else 40
    build = subprocess.run(["cargo", "test", "-q", "-p", "edgeslot-tool", "--test", "fleet", "--no-run",
                            "--message-format=json"], cwd=ROOT, capture_output=True, text=True)
    exe = None
    for line in build.stdout.splitlines():
        try:
            m = json.loads(line)
        except ValueError:
            continue
        if m.get("reason") == "compiler-artifact" and m.get("executable") and m["target"]["name"] == "fleet":
            exe = m["executable"]
    if not exe:
        return False, {"build": build.stderr[-600:]}

    def one(_):
        t0 = time.monotonic()
        p = subprocess.run([exe], cwd=os.path.join(ROOT, "crates", "edgeslot-tool"), capture_output=True, text=True)
        return p.returncode == 0, round(time.monotonic() - t0, 1), "" if p.returncode == 0 else p.stdout[-400:]

    with concurrent.futures.ThreadPoolExecutor(4) as ex:
        res = list(ex.map(one, range(runs)))
    unit = cargo_tests("lockfile", ["cargo", "test", "-q", "-p", "edgeslotd", "--lib", "lockfile"])
    out = {"runs": runs, "passed": sum(r[0] for r in res), "slowest_s": max(r[1] for r in res),
           "failures": [r[2] for r in res if not r[0]][:2], "unit": unit}
    return out["passed"] == runs and unit["ok"], out


def check_scoped(fleet, w, procs):
    data = os.path.join(w, "scoped")
    os.makedirs(data)
    ada = token(fleet, data, "ada", "admin")
    ida = subprocess.run([fleet, "admin", "token", "--data", data, "--name", "ida", "--role", "operator",
                          "--scope", "site=izmir"], check=True, capture_output=True, text=True).stdout.strip()
    srv, base = start(fleet, data, ["--demo", "6"], procs)
    r = {}
    try:
        everyone = json.loads(call(base, "GET", "/api/v1/devices?limit=500", ada)[1])["devices"]
        izmir = {d["id"] for d in everyone if (d.get("labels") or {}).get("site") == "izmir"}
        other = [d["id"] for d in everyone if d["id"] not in izmir]
        mine = json.loads(call(base, "GET", "/api/v1/devices?limit=500", ida)[1])["devices"]
        r["devices"] = {"fleet": len(everyone), "izmir": len(izmir), "seen": len(mine),
                        "only_izmir": {d["id"] for d in mine} == izmir}
        r["summary_devices"] = json.loads(call(base, "GET", "/api/v1/summary", ida)[1]).get("devices")
        if isinstance(r["summary_devices"], dict):
            r["summary_devices"] = r["summary_devices"].get("total")
        groups = json.loads(call(base, "GET", "/api/v1/groups", ida)[1])
        r["groups_text"] = "bursa" not in json.dumps(groups) and "ankara" not in json.dumps(groups)
        ev = json.loads(call(base, "GET", "/api/v1/events?limit=300", ida)[1])["events"]
        r["events_foreign"] = sum(1 for e in ev if e.get("device") and e["device"] not in izmir)
        r["events"] = len(ev)
        codes = {
            "other_device": call(base, "GET", f"/api/v1/devices/{other[0]}", ida)[0],
            "other_restart": call(base, "POST", f"/api/v1/devices/{other[0]}/actions", ida,
                                  {"action": "restart-plugin", "plugin": "modbus-reader"})[0],
            "rollout_all": call(base, "POST", "/api/v1/rollouts", ida,
                                {"package": "x", "version": "1.0.0", "selector": {}})[0],
            "history": call(base, "GET", "/api/v1/history", ida)[0],
            "enroll": call(base, "GET", "/api/v1/enroll-tokens", ida)[0],
            "export": call(base, "GET", "/api/v1/events/export", ida)[0],
            "csv": call(base, "GET", "/api/v1/events?format=csv", ida)[0],
            "own_device": call(base, "GET", f"/api/v1/devices/{sorted(izmir)[0]}", ida)[0],
        }
        r["codes"] = codes
        r["info_scope"] = json.loads(call(base, "GET", "/api/v1/info", ida)[1]).get("scope")
        ev = json.loads(call(base, "GET", "/api/v1/events?kind=access.denied&limit=50", ada)[1])["events"]
        r["denied_logged"] = sum(1 for e in ev if e.get("actor") == "ida")
    finally:
        stop(srv)
    unit = cargo_tests("scope", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "scope::"])
    r["unit"] = unit
    c = r["codes"]
    ok = (r["devices"]["only_izmir"] and 0 < len(izmir) < len(everyone) and r["events_foreign"] == 0
          and r["groups_text"] and r["info_scope"] == {"site": "izmir"}
          and c["other_device"] == 404 and c["other_restart"] == 404 and c["own_device"] == 200
          and all(c[k] == 403 for k in ("rollout_all", "history", "enroll", "export", "csv"))
          and r["denied_logged"] >= 5 and unit["ok"])
    return ok, r


def check_report(fleet, w, procs):
    data = os.path.join(w, "report")
    os.makedirs(data)
    ada, bea = token(fleet, data, "ada", "admin"), token(fleet, data, "bea", "admin")
    olga, vera = token(fleet, data, "olga", "operator"), token(fleet, data, "vera", "viewer")
    srv, base = start(fleet, data, ["--demo", "6", "--require-approval"], procs)
    r = {}
    body = {"selector": {}, "action": "restart-plugin", "plugin": "modbus-reader"}
    try:
        b1 = json.loads(call(base, "POST", "/api/v1/actions", olga, body)[1])["id"]
        time.sleep(2)
        r["self_approve"] = call(base, "POST", f"/api/v1/actions/{b1}/approve", olga, {})[0]
        r["approve"] = call(base, "POST", f"/api/v1/actions/{b1}/approve", bea, {"note": "ticket 7"})[0]
        b2 = json.loads(call(base, "POST", "/api/v1/actions", olga, body)[1])["id"]
        r["reject"] = call(base, "POST", f"/api/v1/actions/{b2}/reject", ada, {"note": "not now"})[0]
        call(base, "POST", "/api/v1/actions", olga, body)
        r["viewer"] = call(base, "GET", "/api/v1/audit/report", vera)[0]
        r["operator"] = call(base, "GET", "/api/v1/audit/report", olga)[0]
        s, raw = call(base, "GET", "/api/v1/audit/report", ada)
        rep = json.loads(raw)
        r["summary"] = rep["summary"]
        r["pairs"] = [[p["by"], p["decision"], p["decided_by"], p["wait"]] for p in rep["proposals"]]
        s, csv = call(base, "GET", "/api/v1/audit/report?format=csv", ada)
        r["csv_rows"] = sum(1 for line in csv.decode().splitlines() if line and not line.startswith("#")) - 1
        s, export = call(base, "GET", "/api/v1/events/export", ada)
        ex, an = os.path.join(w, "export.jsonl"), os.path.join(w, "report-head.json")
        with open(ex, "wb") as f:
            f.write(export)
        with open(an, "w") as f:
            json.dump(rep["head"], f)
        key = open(os.path.join(data, "server.pub")).read().split()[1]
        cmd = [os.path.join(REL, "edgeslot"), "verify-events", ex, "--anchor", an, "--server-key", key]
        v = subprocess.run(cmd, capture_output=True, text=True)
        r["verify"] = {"rc": v.returncode, "out": (v.stdout + v.stderr).strip().splitlines()[-1:]}
        r["head_count"] = rep["head"]["export"]["count"]
        r["head_signed"] = bool(rep["head"]["export"].get("signature"))
    finally:
        stop(srv)
    unit = cargo_tests("report", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "report::"])
    r["unit"] = unit
    sm = r["summary"]
    ok = (r["self_approve"] == 403 and r["approve"] == 200 and r["reject"] == 200
          and r["viewer"] == 403 and r["operator"] == 403
          and sm["proposals"] == 3 and sm["approved"] == 1 and sm["rejected"] == 1 and sm["pending"] == 1
          and sm["four_eyes_violations"] == 0 and r["pairs"][0][:3] == ["olga", "approved", "bea"]
          and (r["pairs"][0][3] or 0) >= 2 and r["csv_rows"] == 3
          and r["head_signed"] and r["verify"]["rc"] == 0
          and any("anchored line found" in x for x in r["verify"]["out"]) and unit["ok"])
    return ok, r


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--quick", action="store_true", help="fewer devices and runs; skip the long cargo checks")
    ap.add_argument("--only", help="comma-separated checks (development)")
    a = ap.parse_args()
    run(["cargo", "build", "-q", "--release", "-p", "edgeslot-fleet", "--bin", "edgeslot-fleet",
         "--example", "fleet_load", "--example", "history_size"], cwd=ROOT)
    run(["cargo", "build", "-q", "--release", "-p", "edgeslot-tool"], cwd=ROOT)
    fleet = os.path.join(REL, "edgeslot-fleet")
    checks, out = {}, {"machine": f"{platform.machine()} container, {os.cpu_count()} CPUs (x86; board: not measured)"}
    only = set(a.only.split(",")) if a.only else None

    def want(name):
        return only is None or name in only

    if want("tmp"):
        checks["tmp"], out["tmp"] = check_tmp()
    w = tempfile.mkdtemp(prefix="es-gate29-")
    procs = []
    server_checks = (("scoped", check_scoped), ("report", check_report),
                     ("bulk", check_bulk), ("approval_notify", check_approval_notify),
                     ("audit_visibility", check_audit_visibility), ("config_approval", check_config_approval),
                     ("anchor", check_anchor), ("approval", check_approval), ("chain", check_chain),
                     ("lockout", check_lockout))
    try:
        for name, f in server_checks:
            if want(name):
                checks[name], out[name] = f(fleet, w, procs)
        if want("idle"):
            checks["idle"], out["idle"] = check_idle(w, procs)
    finally:
        for p in procs:
            if p.poll() is None:
                p.terminate()
                p.wait(timeout=30)
        shutil.rmtree(w, ignore_errors=True)
    if want("qr"):
        checks["qr"], out["qr"] = check_qr()
    if want("journal"):
        checks["journal"], out["journal"] = check_journal(1000 if a.quick else 10_000)
    if want("lock"):
        checks["lock"], out["lock"] = check_lock(a.quick)
    if want("backup"):
        checks["backup"], out["backup"] = check_backup(a.quick)
    if want("rss"):
        checks["rss"], out["rss"] = check_rss(a.quick)

    if a.quick or only:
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
