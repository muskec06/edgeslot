#!/usr/bin/env python3
"""Phase 34 gate (faz-34/05): release readiness, end to end, x86_64
container (D-049: no board).

  install_fleet  scripts/release.sh (x86_64, a throwaway key) and
                 scripts/test_install_fleet.sh on its output: the signed
                 server slot installs, serves, upgrades in place; a forged
                 slot, a wrong key, a changed file and a unit injection are
                 refused (faz-34/01)
  upgrade        scripts/upgrade_check.py: the phase 30 server's folder opens
                 in this one after a backup, the same records and chain; a
                 newer folder is refused unchanged (faz-34/02)
  scope_scan     scripts/scope_scan.py: no site-scoped caller sees another
                 site on any GET route; anonymous 401; viewers write nothing
  panel_xss      scripts/panel_xss_check.py, the diff card and the site's
                 worst devices included (faz-34/03)
  docs           scripts/doc_check.py: the README's fleet quick start runs,
                 every scripts/ path and FLEET.md route exists (faz-34/04)
  config_diff, frozen_report, site_devices and the phase 32..24 checks
                 the earlier gates' own checks, again
  units          cargo test: edgeslot-fleet, edgeslotd, edgeslot-tool
  size           edgeslot-fleet binary (x86_64 musl), panel assets (review)

Usage: python3 scripts/gate_faz34.py [--out results/<date>-gate-faz34.json] [--quick] [--only a,b]
x86 numbers only; board: not measured.
"""
import argparse
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gate_faz21 import run  # noqa: E402
from gate_faz23 import ROOT, cargo_tests  # noqa: E402
from gate_faz24 import check_journal, check_lockout, check_qr  # noqa: E402
from gate_faz26 import REL, check_approval, check_chain, check_idle  # noqa: E402
from gate_faz27 import check_anchor, check_config_approval, check_tmp  # noqa: E402
from gate_faz28 import check_approval_notify, check_audit_visibility, check_bulk, check_rss  # noqa: E402
from gate_faz29 import check_lock, check_report, check_scoped  # noqa: E402
from gate_faz30 import (check_audit_scan, check_backup30, check_bulk30, check_history,  # noqa: E402
                        check_oidc, check_tokens)
from gate_faz31 import check_bulk_events, check_config_fill, check_sessions, check_sites  # noqa: E402
from gate_faz32 import check_config_waves, check_import_changes, check_sites_report, json_tail, stop_one  # noqa: E402
from gate_faz33 import check_config_diff, check_frozen_report, check_site_devices  # noqa: E402


def script(args, timeout=1800):
    p = subprocess.run([sys.executable] + args, cwd=ROOT, capture_output=True, text=True, timeout=timeout)
    try:
        return p.returncode, json_tail(p.stdout)
    except ValueError:
        return p.returncode, {"tail": (p.stdout + p.stderr)[-600:]}


def check_install_fleet():
    d = tempfile.mkdtemp(prefix="es-g34rel-")
    r = {}
    try:
        es = os.path.join(ROOT, "target", "x86_64-unknown-linux-musl", "release", "edgeslotd")
        run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "--target", "x86_64-unknown-linux-musl"], cwd=ROOT)
        os.makedirs(os.path.join(d, "trusted"))
        subprocess.run([es, "keygen", os.path.join(d, "trusted", "ci")], check=True, capture_output=True)
        p = subprocess.run(["bash", "scripts/release.sh", "--key", os.path.join(d, "trusted", "ci.key"), "--out",
                            os.path.join(d, "dist"), "--targets", "x86_64-unknown-linux-musl"],
                           cwd=ROOT, capture_output=True, text=True, timeout=1800)
        r["release"] = p.returncode
        slot = [f for f in os.listdir(os.path.join(d, "dist")) if re.match(r"edgeslot-fleet-.*\.slot$", f)] \
            if p.returncode == 0 else []
        r["fleet_slot"] = [slot[0], os.path.getsize(os.path.join(d, "dist", slot[0]))] if slot else None
        p = subprocess.run(["sh", "scripts/test_install_fleet.sh", os.path.join(d, "dist")], cwd=ROOT,
                           capture_output=True, text=True, timeout=900)
        lines = p.stdout.splitlines()
        r["pass"] = [x[5:] for x in lines if x.startswith("PASS ")]
        r["fail"] = [x[5:] for x in lines if x.startswith("FAIL ")]
        r["rc"] = p.returncode
    finally:
        shutil.rmtree(d, ignore_errors=True)
    ok = r.get("release") == 0 and r.get("fleet_slot") and r.get("rc") == 0 and not r.get("fail") \
        and len(r.get("pass", [])) >= 18
    return bool(ok), r


def check_upgrade():
    rc, v = script(["scripts/upgrade_check.py"])
    return rc == 0 and v.get("ok") is True, v


def check_scope_scan():
    rc, v = script(["scripts/scope_scan.py"])
    keep = {k: v.get(k) for k in ("setup", "asked", "scoped_status", "control_admin_sees", "leaks", "unexpected",
                                  "ok", "tail")}
    return rc == 0 and v.get("ok") is True, keep


def check_panel_xss():
    rc, v = script(["scripts/panel_xss_check.py"])
    keep = {k: v.get(k) for k in ("shown_as_text_on", "became_markup_on", "page_errors", "ok", "tail")}
    return rc == 0 and v.get("ok") is True, keep


def check_docs():
    p = subprocess.run([sys.executable, "scripts/doc_check.py"], cwd=ROOT, capture_output=True, text=True,
                       timeout=1800)
    last = (p.stdout.strip().splitlines() or [""])[-1]
    fails = [x for x in p.stdout.splitlines() if x.startswith("FAIL")]
    return p.returncode == 0 and "0 failed; 0 broken" in last, {"summary": last, "fail": fails[:10]}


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
    w = tempfile.mkdtemp(prefix="es-gate34-")
    procs = []
    for name, f in (("install_fleet", check_install_fleet), ("upgrade", check_upgrade),
                    ("scope_scan", check_scope_scan), ("docs", check_docs), ("panel_xss", check_panel_xss)):
        if want(name):
            checks[name], out[name] = f()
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
