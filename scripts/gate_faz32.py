#!/usr/bin/env python3
"""Phase 32 gate (faz-32/04): operating month to month, end to end, x86_64
container (D-049: no board).

  config_waves   scripts/config_waves.py: real edgeslotd and four agents,
                 a config set in waves with a soak; a crash halts it, the
                 last wave keeps the old revision, a rollback reaches every
                 board (faz-32/01)
  sites_report   over real HTTP with --demo and --history-by site: a month
                 per site (online share, worst day, outages), CSV; an
                 operator scoped to site=izmir gets izmir alone, a scope on
                 another label is refused; examples/daily_size: 400 days of
                 64 sites in history.bin and back the same (faz-32/02)
  import_changes over real HTTP: an import of three rows is one device.bulk
                 line with change_count 3, each device page shows its own
                 change, the export carries the changes and passes
                 `edgeslot verify-events` (faz-32/03)
  sites, sessions, bulk_events, config_fill and the phase 30..24 checks
                 the earlier gates' own checks, again
  units          cargo test: edgeslot-fleet, edgeslotd, edgeslot-tool
  size           edgeslot-fleet binary (x86_64 musl), panel assets (review)

Usage: python3 scripts/gate_faz32.py [--out results/<date>-gate-faz32.json] [--quick] [--only a,b]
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
from gate_faz23 import ROOT, cargo_tests, start  # noqa: E402
from gate_faz24 import check_journal, check_lockout, check_qr  # noqa: E402
from gate_faz26 import REL, call, check_approval, check_chain, check_idle, token  # noqa: E402
from gate_faz27 import check_anchor, check_config_approval, check_tmp  # noqa: E402
from gate_faz28 import check_approval_notify, check_audit_visibility, check_bulk, check_rss  # noqa: E402
from gate_faz29 import check_lock, check_report, check_scoped  # noqa: E402
from gate_faz30 import (check_audit_scan, check_backup30, check_bulk30, check_history,  # noqa: E402
                        check_oidc, check_tokens, scoped_token)
from gate_faz31 import check_bulk_events, check_config_fill, check_sessions, check_sites  # noqa: E402


def json_tail(stdout):
    """The JSON object a script prints last (it may log before it)."""
    return json.loads(stdout[stdout.index("{"):])


def check_config_waves(w):
    p = subprocess.run([sys.executable, os.path.join(ROOT, "scripts", "config_waves.py")],
                       capture_output=True, text=True, timeout=900)
    try:
        v = json_tail(p.stdout)
    except ValueError:
        return False, {"rc": p.returncode, "tail": (p.stdout + p.stderr)[-600:]}
    unit = cargo_tests("config_waves", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "configs"])
    v["unit"] = unit
    return p.returncode == 0 and v.get("ok") is True and unit["ok"], v


def check_sites_report(fleet, w, procs):
    data = os.path.join(w, "sitesrep")
    os.makedirs(data)
    ada = token(fleet, data, "ada", "admin")
    ida = scoped_token(fleet, data, "ida", "operator", "site=izmir")
    ring = scoped_token(fleet, data, "rin", "viewer", "ring=canary")
    srv, base = start(fleet, data, ["--demo", "24", "--history-by", "site"], procs)
    r = {}
    try:
        s, b = call(base, "GET", "/api/v1/sites/report", ada)
        months = json.loads(b).get("months", []) if s == 200 else []
        # The demo backfills 62 days: the month before this one is whole.
        month = months[-2] if len(months) >= 2 else None
        r["months"] = months
        s, b = call(base, "GET", f"/api/v1/sites/report?month={month}", ada)
        v = json.loads(b) if s == 200 else {}
        sites = v.get("sites", [])
        r["admin"] = {"status": s, "by": v.get("by"), "month": v.get("month"),
                      "fleet_online": (v.get("fleet") or {}).get("online"),
                      "sites": [[x["value"], x["online"], x["outages"], x["measured"],
                                 (x.get("worst_day") or {}).get("date")] for x in sites]}
        s, b = call(base, "GET", f"/api/v1/sites/report?month={month}&format=csv", ada)
        lines = b.decode().strip().splitlines() if isinstance(b, bytes) else str(b).strip().splitlines()
        r["csv"] = [s, len(lines), lines[0] if lines else None]
        s, b = call(base, "GET", f"/api/v1/sites/report?month={month}", ida)
        r["izmir"] = [s, [x["value"] for x in json.loads(b).get("sites", [])] if s == 200 else None]
        r["other_label"] = call(base, "GET", "/api/v1/sites/report", ring)[0]
        r["bad_month"] = call(base, "GET", "/api/v1/sites/report?month=2026-13", ada)[0]
    finally:
        stop_one(srv)
    plain = os.path.join(w, "plain")
    os.makedirs(plain)
    pt = token(fleet, plain, "ada", "admin")
    srv, base = start(fleet, plain, ["--demo", "4"], procs)
    try:
        r["no_groups"] = call(base, "GET", "/api/v1/sites/report", pt)[0]
    finally:
        stop_one(srv)
    p = subprocess.run([os.path.join(REL, "examples", "daily_size"), "10000", "64", "400"],
                       capture_output=True, text=True, timeout=600)
    try:
        r["size"] = json_tail(p.stdout)
    except ValueError:
        r["size"] = {"rc": p.returncode, "tail": (p.stdout + p.stderr)[-400:]}
    unit = cargo_tests("sites_report", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "monthly_report"])
    r["unit"] = unit
    a, z = r["admin"], r["size"]
    ok = (a["status"] == 200 and a["by"] == "site" and len(a["sites"]) == 4
          and all(x[1] is not None and 0 <= x[1] <= 100 and x[3] > 0 for x in a["sites"])
          and r["csv"][0] == 200 and r["csv"][1] == 6
          and r["izmir"] == [200, ["izmir"]] and r["other_label"] == 403
          and r["bad_month"] == 400 and r["no_groups"] == 400
          and z.get("same_after_reload") is True and z.get("rows", 0) > 0 and unit["ok"])
    return ok, r


def stop_one(p):
    if p.poll() is None:
        p.terminate()
        p.wait(timeout=30)


def check_import_changes(fleet, w, procs):
    data = os.path.join(w, "import")
    os.makedirs(data)
    ada = token(fleet, data, "ada", "admin")
    srv, base = start(fleet, data, ["--demo", "24"], procs)
    r = {}
    try:
        devs = json.loads(call(base, "GET", "/api/v1/devices?limit=500", ada)[1])["devices"]
        ids = [d["id"] for d in devs[:4]]
        rows = [{"device": ids[0], "labels": {"team": "field-ops", "room": "B2"}},
                {"device": ids[1], "labels": {"team": "field-ops"}},
                {"device": ids[2], "labels": {"room": "C1"}},
                {"device": ids[3], "labels": dict(devs[3].get("labels") or {})}]  # changes nothing
        s, b = call(base, "POST", "/api/v1/devices/bulk", ada, {"rows": rows})
        r["import"] = [s, json.loads(b).get("changed") if s == 200 else b[-200:].decode(errors="replace")]
        ev = json.loads(call(base, "GET", "/api/v1/events?kind=device.bulk", ada)[1])["events"]
        r["list"] = [ev[0].get("change_count"), ev[0].get("device_count"), "changes" in ev[0]] if ev else None
        de = json.loads(call(base, "GET", f"/api/v1/devices/{ids[0]}/events", ada)[1])["events"]
        bulk = [e for e in de if e["kind"] == "device.bulk"]
        r["device_page"] = bulk[0].get("change") if bulk else None
        s, b = call(base, "GET", "/api/v1/events/export", ada)
        path = os.path.join(w, "import-export.jsonl")
        with open(path, "wb") as f:
            f.write(b)
        lines = [json.loads(x) for x in b.decode().splitlines() if x.strip()]
        r["export_changes"] = sum(len(x.get("changes") or {}) for x in lines if x.get("kind") == "device.bulk")
        p = subprocess.run([os.path.join(REL, "edgeslot"), "verify-events", path], capture_output=True, text=True)
        r["verify"] = [p.returncode, (p.stdout + p.stderr).strip()[-200:]]
    finally:
        stop_one(srv)
    unit = cargo_tests("import_changes", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "an_import_keeps"])
    r["unit"] = unit
    ok = (r["import"] == [200, 3] and r["list"] == [3, 3, False]
          and r["device_page"] == {"room": [None, "B2"], "team": [None, "field-ops"]}
          and r["export_changes"] == 3 and r["verify"][0] == 0 and unit["ok"])
    return ok, r


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--quick", action="store_true", help="fewer devices and runs; skip the long cargo checks")
    ap.add_argument("--only", help="comma-separated checks (development)")
    a = ap.parse_args()
    run(["cargo", "build", "-q", "--release", "-p", "edgeslot-fleet", "--bin", "edgeslot-fleet",
         "--example", "fleet_load", "--example", "history_size", "--example", "history_groups",
         "--example", "audit_scan", "--example", "daily_size"], cwd=ROOT)
    run(["cargo", "build", "-q", "--release", "-p", "edgeslot-tool"], cwd=ROOT)
    fleet = os.path.join(REL, "edgeslot-fleet")
    checks, out = {}, {"machine": f"{platform.machine()} container, {os.cpu_count()} CPUs (x86; board: not measured)"}
    only = set(a.only.split(",")) if a.only else None

    def want(name):
        return only is None or name in only

    if want("tmp"):
        checks["tmp"], out["tmp"] = check_tmp()
    w = tempfile.mkdtemp(prefix="es-gate32-")
    procs = []
    server_checks = (("sites_report", check_sites_report), ("import_changes", check_import_changes),
                     ("sites", check_sites), ("sessions", check_sessions), ("bulk_events", check_bulk_events),
                     ("history", check_history), ("bulk", check_bulk30), ("tokens", check_tokens),
                     ("oidc", check_oidc), ("scoped", check_scoped), ("report", check_report),
                     ("bulk28", check_bulk), ("approval_notify", check_approval_notify),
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
            stop_one(p)
        shutil.rmtree(w, ignore_errors=True)
    if want("config_waves"):
        checks["config_waves"], out["config_waves"] = check_config_waves(w)
    if want("config_fill"):
        checks["config_fill"], out["config_fill"] = check_config_fill(w)
    if want("qr"):
        checks["qr"], out["qr"] = check_qr()
    if want("journal"):
        checks["journal"], out["journal"] = check_journal(1000 if a.quick else 10_000)
    if want("audit_scan"):
        checks["audit_scan"], out["audit_scan"] = check_audit_scan(a.quick)
    if want("lock"):
        checks["lock"], out["lock"] = check_lock(a.quick)
    if want("backup"):
        checks["backup"], out["backup"] = check_backup30(a.quick)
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
