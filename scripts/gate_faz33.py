#!/usr/bin/env python3
"""Phase 33 gate (faz-33/04): proof of change, end to end, x86_64 container
(D-049: no board).

  config_diff    over real HTTP with --require-approval: a proposed
                 revision against the approved one as the approver sees it
                 (+/- counts, unified text), the same as one device gets it
                 (label variables filled), errors for a bad revision and an
                 unknown one (faz-33/01)
  frozen_report  over real HTTP with --demo and --history-by site: each past
                 month is frozen once, the stored CSV and JSON have the
                 digests the audit chain holds, the export passes
                 `edgeslot verify-events`, a scoped operator gets its own row
                 and not the file, a restart keeps the months intact; the
                 webhook body is checked by the unit test (faz-33/02)
  site_devices   the worst devices of a site from each device's own days; a
                 caller scoped to another site gets 404; examples/device_days:
                 10 000 devices add <= 5 MB and reload the same (faz-33/03)
  config_waves, sites_report, import_changes and the phase 31..24 checks
                 the earlier gates' own checks, again
  units          cargo test: edgeslot-fleet, edgeslotd, edgeslot-tool
  size           edgeslot-fleet binary (x86_64 musl), panel assets (review)

Usage: python3 scripts/gate_faz33.py [--out results/<date>-gate-faz33.json] [--quick] [--only a,b]
x86 numbers only; board: not measured.
"""
import argparse
import hashlib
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
from gate_faz23 import ROOT, cargo_tests, start  # noqa: E402
from gate_faz24 import check_journal, check_lockout, check_qr  # noqa: E402
from gate_faz26 import REL, call, check_approval, check_chain, check_idle, token  # noqa: E402
from gate_faz27 import check_anchor, check_config_approval, check_tmp  # noqa: E402
from gate_faz28 import check_approval_notify, check_audit_visibility, check_bulk, check_rss  # noqa: E402
from gate_faz29 import check_lock, check_report, check_scoped  # noqa: E402
from gate_faz30 import (check_audit_scan, check_backup30, check_bulk30, check_history,  # noqa: E402
                        check_oidc, check_tokens, scoped_token)
from gate_faz31 import check_bulk_events, check_config_fill, check_sessions, check_sites  # noqa: E402
from gate_faz32 import (check_config_waves, check_import_changes, check_sites_report,  # noqa: E402
                        json_tail, stop_one)


def js(b):
    try:
        return json.loads(b)
    except ValueError:
        return {}


def check_config_diff(fleet, w, procs):
    data = os.path.join(w, "diff")
    os.makedirs(data)
    ada, bob = token(fleet, data, "ada", "admin"), token(fleet, data, "bob", "admin")
    srv, base = start(fleet, data, ["--demo", "24", "--require-approval"], procs)
    r = {}
    v1 = ('site = "${label:site}"\nunit_id = 1\npoll_ms = 1000\ntimeout_ms = 500\nretries = 3\n'
          'topic = "plant/${label:site}/meter"\n')
    v2 = (v1.replace("poll_ms = 1000", "poll_ms = 500").replace("retries = 3\n", "retries = 5\nbackoff_ms = 200\n")
          .replace('/meter"', '/meter/${label:ring}"'))
    try:
        s, b = call(base, "POST", "/api/v1/configs", ada,
                    {"plugin": "modbus-reader", "file": "meter.toml", "name": "Meter", "content": v1, "note": "base"})
        cid = js(b).get("id")
        r["create"] = s
        r["approve"] = call(base, "POST", f"/api/v1/configs/{cid}/approve", bob, {"note": "ok"})[0]
        r["propose"] = call(base, "POST", f"/api/v1/configs/{cid}/revisions", ada, {"content": v2, "note": "faster"})[0]
        s, b = call(base, "GET", f"/api/v1/configs/{cid}/diff", bob)
        d = js(b)
        r["written"] = [s, (d.get("from") or {}).get("rev"), (d.get("to") or {}).get("rev"),
                        (d.get("to") or {}).get("pending"), d.get("added"), d.get("removed")]
        devs = js(call(base, "GET", "/api/v1/devices?limit=500", bob)[1]).get("devices", [])
        dev = next((x for x in devs if (x.get("labels") or {}).get("ring") and (x.get("labels") or {}).get("site")),
                   None)
        s, b = call(base, "GET", f"/api/v1/configs/{cid}/diff?device={dev['id'] if dev else 'none'}", bob)
        d = js(b)
        lab = (dev or {}).get("labels") or {}
        filled = f'+topic = "plant/{lab.get("site")}/meter/{lab.get("ring")}"'
        r["device"] = [s, d.get("added"), d.get("removed"), filled in (d.get("unified") or "").splitlines()]
        r["bad_rev"] = call(base, "GET", f"/api/v1/configs/{cid}/diff?to=x", bob)[0]
        r["unknown_rev"] = call(base, "GET", f"/api/v1/configs/{cid}/diff?from=9", bob)[0]
    finally:
        stop_one(srv)
    unit = cargo_tests("config_diff", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "diff"])
    r["unit"] = unit
    ok = (r["create"] == 201 and r["approve"] == 200 and r["propose"] == 200
          and r["written"] == [200, 1, 2, True, 4, 3] and r["device"] == [200, 4, 3, True]
          and r["bad_rev"] == 400 and r["unknown_rev"] == 404 and unit["ok"])
    return ok, r


def frozen_months(base, tok, months):
    out = {}
    for m in months:
        v = js(call(base, "GET", f"/api/v1/sites/report?month={m}", tok)[1])
        f = v.get("frozen") or {}
        csv = call(base, "GET", f"/api/v1/sites/report?month={m}&format=csv", tok)[1]
        raw = call(base, "GET", f"/api/v1/sites/report?month={m}&format=frozen", tok)[1]
        out[m] = {"intact": f.get("intact"), "sites": len(v.get("sites", [])),
                  "csv_matches": hashlib.sha256(csv).hexdigest() == f.get("csv_sha256"),
                  "json_matches": hashlib.sha256(raw).hexdigest() == f.get("json_sha256"),
                  "json_sha256": f.get("json_sha256")}
    return out


def check_frozen_report(fleet, w, procs):
    data = os.path.join(w, "frozen")
    os.makedirs(data)
    ada = token(fleet, data, "ada", "admin")
    ida = scoped_token(fleet, data, "ida", "operator", "site=izmir")
    srv, base = start(fleet, data, ["--demo", "24", "--history-by", "site"], procs)
    r = {}
    try:
        cur, past = {}, []
        # The first tick freezes the backfilled months (a few seconds).
        for _ in range(60):
            cur = js(call(base, "GET", "/api/v1/sites/report", ada)[1])
            past = [m for m in cur.get("months", []) if m < cur.get("month", "")]
            if past and all(js(call(base, "GET", f"/api/v1/sites/report?month={m}", ada)[1]).get("frozen")
                            for m in past):
                break
            time.sleep(0.5)
        r["current"] = [cur.get("month"), cur.get("frozen")]
        r["frozen"] = frozen_months(base, ada, past)
        last = past[-1] if past else "none"
        s = js(call(base, "GET", f"/api/v1/sites/report?month={last}", ida)[1])
        r["scoped"] = [[x["value"] for x in s.get("sites", [])], s.get("fleet"),
                       call(base, "GET", f"/api/v1/sites/report?month={last}&format=frozen", ida)[0]]
        r["not_frozen"] = call(base, "GET", f"/api/v1/sites/report?month={cur.get('month')}&format=frozen", ada)[0]
        ex = call(base, "GET", "/api/v1/events/export", ada)[1]
        path = os.path.join(w, "frozen-export.jsonl")
        with open(path, "wb") as f:
            f.write(ex)
        evs = [json.loads(x) for x in ex.decode().splitlines() if x.strip()]
        evs = [e for e in evs if e.get("kind") == "sites.report"]
        r["events"] = len(evs)
        r["event_digests"] = all(any(e["message"].startswith(m + ":") and v["json_sha256"] in e["message"]
                                     for e in evs) for m, v in r["frozen"].items())
        p = subprocess.run([os.path.join(REL, "edgeslot"), "verify-events", path], capture_output=True, text=True)
        r["verify"] = [p.returncode, (p.stdout + p.stderr).strip()[-160:]]
    finally:
        stop_one(srv)
    srv, base = start(fleet, data, ["--history-by", "site"], procs)
    try:
        again = frozen_months(base, ada, list(r["frozen"]))
        r["after_restart"] = all(again[m] == r["frozen"][m] for m in r["frozen"])
        ex = call(base, "GET", "/api/v1/events/export", ada)[1]
        r["events_after_restart"] = sum(1 for x in ex.decode().splitlines()
                                        if x.strip() and json.loads(x).get("kind") == "sites.report")
    finally:
        stop_one(srv)
    unit = cargo_tests("frozen_report", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "frozen_once"])
    r["unit"] = unit
    fz = r["frozen"]
    ok = (len(fz) >= 1 and r["current"][1] is None
          and all(v["intact"] is True and v["csv_matches"] and v["json_matches"] and v["sites"] == 4
                  for v in fz.values())
          and r["scoped"] == [["izmir"], None, 403] and r["not_frozen"] == 404
          and r["events"] == len(fz) and r["event_digests"] and r["verify"][0] == 0
          and r["after_restart"] and r["events_after_restart"] == len(fz) and unit["ok"])
    return ok, r


def check_site_devices(fleet, w, procs):
    data = os.path.join(w, "sitedev")
    os.makedirs(data)
    ada = token(fleet, data, "ada", "admin")
    ida = scoped_token(fleet, data, "ida", "operator", "site=izmir")
    srv, base = start(fleet, data, ["--demo", "24", "--history-by", "site"], procs)
    r = {}
    try:
        s, b = call(base, "GET", "/api/v1/sites/report?site=ankara", ada)
        st = js(b).get("site") or {}
        devs = st.get("devices", [])
        shares = [d["online"] for d in devs if d.get("online") is not None]
        r["ankara"] = {"status": s, "value": st.get("value"), "counted": st.get("counted"),
                       "listed": len(devs), "kept_days": st.get("kept_days"),
                       "worst": [[d["name"], d["online"], d["outages"], d["longest_outage_min"]] for d in devs[:3]]}
        r["sorted"] = shares == sorted(shares)
        r["all_ankara"] = all(d["name"].startswith("ankara-") for d in devs)
        s, b = call(base, "GET", "/api/v1/sites/report?site=izmir", ida)
        r["izmir_own"] = [s, ((js(b).get("site") or {}).get("counted"))]
        r["izmir_other"] = call(base, "GET", "/api/v1/sites/report?site=ankara", ida)[0]
    finally:
        stop_one(srv)
    p = subprocess.run([os.path.join(REL, "examples", "device_days"), "10000"],
                       capture_output=True, text=True, timeout=600)
    try:
        r["size"] = json_tail(p.stdout)
    except ValueError:
        r["size"] = {"rc": p.returncode, "tail": (p.stdout + p.stderr)[-400:]}
    unit = cargo_tests("site_devices", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "devdays"])
    unit2 = cargo_tests("site_devices", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "worst_devices"])
    r["unit"] = [unit, unit2]
    a, z = r["ankara"], r["size"]
    ok = (a["status"] == 200 and a["value"] == "ankara" and (a["counted"] or 0) > 0
          and 0 < a["listed"] <= 20 and a["kept_days"] == 35 and r["sorted"] and r["all_ankara"]
          and r["izmir_own"][0] == 200 and (r["izmir_own"][1] or 0) > 0 and r["izmir_other"] == 404
          and z.get("same_after_reload") is True and 0 < z.get("rss_added_kb", 10**9) <= 5120
          and unit["ok"] and unit2["ok"])
    return ok, r


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--quick", action="store_true", help="fewer devices and runs; skip the long cargo checks")
    ap.add_argument("--only", help="comma-separated checks (development)")
    a = ap.parse_args()
    run(["cargo", "build", "-q", "--release", "-p", "edgeslot-fleet", "--bin", "edgeslot-fleet",
         "--example", "fleet_load", "--example", "history_size", "--example", "history_groups",
         "--example", "audit_scan", "--example", "daily_size", "--example", "device_days"], cwd=ROOT)
    run(["cargo", "build", "-q", "--release", "-p", "edgeslot-tool"], cwd=ROOT)
    fleet = os.path.join(REL, "edgeslot-fleet")
    checks, out = {}, {"machine": f"{platform.machine()} container, {os.cpu_count()} CPUs (x86; board: not measured)"}
    only = set(a.only.split(",")) if a.only else None

    def want(name):
        return only is None or name in only

    if want("tmp"):
        checks["tmp"], out["tmp"] = check_tmp()
    w = tempfile.mkdtemp(prefix="es-gate33-")
    procs = []
    server_checks = (("config_diff", check_config_diff), ("frozen_report", check_frozen_report),
                     ("site_devices", check_site_devices),
                     ("sites_report", check_sites_report), ("import_changes", check_import_changes),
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
