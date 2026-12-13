#!/usr/bin/env python3
"""Phase 31 gate (faz-31/05): operating at site scale, end to end, x86_64
container (D-049: no board).

  sites        over real HTTP with --history-by site and the demo: every
               site with a 96-point chart, sorted by what needs attention;
               an operator scoped to site=izmir gets izmir alone; a scope
               on another label is refused (faz-31/01)
  config_fill  scripts/config_fill.py: real edgeslotd and agents, one set
               with ${label:...}: each board its own text, a label change
               refills without a new revision, a missing label sends
               nothing (faz-31/02)
  sessions     over real HTTP: two sessions of a user, the admin closes
               one (401, the other 200), "everywhere else" from the user's
               own; a single sign-on session (mock IdP) lasts
               --oidc-session-hours and closing it refuses its cookie
               (faz-31/03)
  bulk_events  one bulk change of the demo fleet is one device.bulk line;
               a scoped viewer sees its own count; the signed export
               passes `edgeslot verify-events`; 1000 devices: one line per
               change (scripts/bulk_events.py) (faz-31/04)
  history, bulk, tokens, oidc, backup, audit_scan, scoped, report,
  bulk28, approval_notify, audit_visibility, config_approval, anchor,
  approval, chain, tmp, idle, lockout, qr, journal, lock, rss
               the phase 30, 29, 28, 27, 26 and 24 gates' own checks, again
  units        cargo test: edgeslot-fleet, edgeslotd, edgeslot-tool
  size         edgeslot-fleet binary (x86_64 musl), panel assets (review)

Usage: python3 scripts/gate_faz31.py [--out results/<date>-gate-faz31.json] [--quick] [--only a,b]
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
import urllib.error
import urllib.parse
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gate_faz21 import run  # noqa: E402
from gate_faz22 import free_port, stop  # noqa: E402
from gate_faz23 import ROOT, cargo_tests, start  # noqa: E402
from gate_faz24 import check_journal, check_lockout, check_qr  # noqa: E402
from gate_faz26 import REL, call, check_approval, check_chain, check_idle, token  # noqa: E402
from gate_faz27 import check_anchor, check_config_approval, check_tmp  # noqa: E402
from gate_faz28 import check_approval_notify, check_audit_visibility, check_bulk, check_rss  # noqa: E402
from gate_faz29 import check_lock, check_report, check_scoped  # noqa: E402
from gate_faz30 import (check_audit_scan, check_backup30, check_bulk30, check_history,  # noqa: E402
                        check_oidc, check_tokens, http_get, scoped_token)


def check_sites(fleet, w, procs):
    data = os.path.join(w, "sites")
    os.makedirs(data)
    ada = token(fleet, data, "ada", "admin")
    ida = scoped_token(fleet, data, "ida", "operator", "site=izmir")
    ring = scoped_token(fleet, data, "rin", "viewer", "ring=canary")
    srv, base = start(fleet, data, ["--demo", "24", "--history-by", "site"], procs)
    r = {}
    try:
        s, b = call(base, "GET", "/api/v1/sites", ada)
        v = json.loads(b) if s == 200 else {}
        sites = v.get("sites", [])
        r["admin"] = {"status": s, "by": v.get("by"),
                      "sites": [[x["value"], x["devices"], x["online"], x["problems"], x["online_share_24h"],
                                 len(x["chart"])] for x in sites]}
        key = [(-x["offline"], -x["problems"], x["online_share_24h"] if x["online_share_24h"] is not None else 101,
                x["value"]) for x in sites]
        r["sorted"] = key == sorted(key)
        s, b = call(base, "GET", "/api/v1/sites", ida)
        r["izmir"] = [s, [x["value"] for x in json.loads(b).get("sites", [])] if s == 200 else None]
        r["other_label"] = call(base, "GET", "/api/v1/sites", ring)[0]
    finally:
        stop(srv)
    unit = cargo_tests("sites", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "sites_side_by_side"])
    r["unit"] = unit
    a = r["admin"]
    ok = (a["status"] == 200 and a["by"] == "site" and len(a["sites"]) == 4
          and sum(x[1] for x in a["sites"]) == 24 and all(x[5] == 96 for x in a["sites"]) and r["sorted"]
          and r["izmir"] == [200, ["izmir"]] and r["other_label"] == 403 and unit["ok"])
    return ok, r


def check_config_fill(w):
    p = subprocess.run([sys.executable, os.path.join(ROOT, "scripts", "config_fill.py")],
                       capture_output=True, text=True, timeout=900)
    try:
        r = json.loads(p.stdout[p.stdout.index("{"):])
    except ValueError:
        return False, {"rc": p.returncode, "tail": (p.stdout + p.stderr)[-600:]}
    return p.returncode == 0 and r.get("ok") is True, r


def ccall(base, method, path, cookie, body=None):
    """A request with a panel session cookie: (status, JSON or None)."""
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(base + path, data=data, method=method,
                                 headers={"Cookie": cookie, "X-Edgeslot-Panel": "1",
                                          "Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            raw, s = resp.read(), resp.status
    except urllib.error.HTTPError as e:
        raw, s = e.read(), e.code
    try:
        return s, json.loads(raw) if raw else None
    except ValueError:
        return s, None


def login(base, user, password):
    req = urllib.request.Request(base + "/api/v1/session", method="POST",
                                 data=json.dumps({"user": user, "password": password}).encode(),
                                 headers={"Content-Type": "application/json", "User-Agent": "gate31"})
    with urllib.request.urlopen(req, timeout=30) as resp:
        return resp.headers.get("Set-Cookie", "").split(";")[0]


def check_sessions(fleet, w, procs):
    data = os.path.join(w, "sessions")
    os.makedirs(data)
    idp_port, port = free_port(), free_port()
    with open(os.path.join(w, "s-secret"), "w") as f:
        f.write("s3cret\n")
    with open(os.path.join(w, "s-map.json"), "w") as f:
        json.dump({"claim": "groups", "rules": [{"value": "izmir-ops", "role": "operator",
                                                 "scope": {"site": "izmir"}}]}, f)
    idp = subprocess.Popen([sys.executable, os.path.join(ROOT, "scripts", "mock_idp.py"), "--port", str(idp_port)],
                           stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    procs.append(idp)
    idp.stdout.readline()
    ada = token(fleet, data, "ada", "admin")
    base = f"http://127.0.0.1:{port}"
    srv = subprocess.Popen([fleet, "serve", "--quiet", "--listen", f"127.0.0.1:{port}", "--data", data,
                            "--demo", "6", "--public-url", base,
                            "--oidc-issuer", f"http://127.0.0.1:{idp_port}", "--oidc-client-id", "fleet",
                            "--oidc-secret-file", os.path.join(w, "s-secret"),
                            "--oidc-map", os.path.join(w, "s-map.json"), "--oidc-session-hours", "1"],
                           stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    procs.append(srv)
    if "listening" not in srv.stdout.readline():
        return False, {"error": "server did not start"}
    r = {}
    try:
        call(base, "POST", "/api/v1/users", ada, {"name": "bo", "role": "operator", "password": "bo password!"})
        b1, b2 = login(base, "bo", "bo password!"), login(base, "bo", "bo password!")
        mine = ccall(base, "GET", "/api/v1/users/me/sessions", b1)[1]["sessions"]
        r["listed"] = [len(mine), sum(1 for x in mine if x["current"]), mine[0]["via"], mine[0]["addr"]]
        first = next(x["id"] for x in mine if x["current"])
        s, _ = call(base, "DELETE", f"/api/v1/users/bo/sessions/{first}", ada)
        r["close_one"] = [s, ccall(base, "GET", "/api/v1/info", b1)[0], ccall(base, "GET", "/api/v1/info", b2)[0]]
        b3 = login(base, "bo", "bo password!")
        s, v = ccall(base, "DELETE", "/api/v1/users/me/sessions", b3)
        r["everywhere_else"] = [s, v and v.get("closed"), ccall(base, "GET", "/api/v1/info", b2)[0],
                                ccall(base, "GET", "/api/v1/info", b3)[0]]
        # Single sign-on through the mock provider.
        s, h, _ = http_get(base + "/api/v1/oidc/start")
        q = dict(urllib.parse.parse_qsl(urllib.parse.urlsplit(h.get("location", "")).query))
        approve = urllib.parse.urlencode({"user": "iris.op", **{k: q.get(k, "") for k in
                                                               ("redirect_uri", "state", "nonce", "code_challenge")}})
        _, h2, _ = http_get(f"http://127.0.0.1:{idp_port}/approve?{approve}")
        s3, h3, _ = http_get(h2.get("location", ""))
        cookie = (h3.get("set-cookie") or "").split(";")[0]
        info = ccall(base, "GET", "/api/v1/info", cookie)[1] or {}
        sess = json.loads(call(base, "GET", "/api/v1/users/iris-op/sessions", ada)[1])["sessions"]
        r["sso"] = {"callback": s3, "max_age": "Max-Age=3600" in (h3.get("set-cookie") or ""),
                    "sso_user": info.get("sso_user"), "via": sess[0]["via"] if sess else None,
                    "secs": sess[0]["expires"] - sess[0]["opened"] if sess else None}
        call(base, "DELETE", "/api/v1/users/iris-op/sessions", ada)
        r["sso"]["after_close"] = ccall(base, "GET", "/api/v1/info", cookie)[0]
        ev = json.loads(call(base, "GET", "/api/v1/events?kind=session.close", ada)[1])["events"]
        r["close_events"] = len(ev)
    finally:
        stop(srv)
        idp.terminate()
        idp.wait(timeout=10)
    unit = cargo_tests("sessions", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "sessions_are"])
    r["unit"] = unit
    o = r["sso"]
    ok = (r["listed"][:3] == [2, 1, "password"] and r["close_one"] == [200, 401, 200]
          and r["everywhere_else"] == [200, 1, 401, 200] and o["callback"] == 200 and o["max_age"]
          and o["sso_user"] is True and o["via"] == "sso" and o["secs"] == 3600 and o["after_close"] == 401
          and r["close_events"] == 3 and unit["ok"])
    return ok, r


def check_bulk_events(fleet, w, procs):
    data = os.path.join(w, "bulkev")
    os.makedirs(data)
    ada = token(fleet, data, "ada", "admin")
    ida = scoped_token(fleet, data, "ida", "viewer", "site=izmir")
    srv, base = start(fleet, data, ["--demo", "24"], procs)
    r = {}
    try:
        before = json.loads(call(base, "GET", "/api/v1/events?kind=device.&limit=1000", ada)[1])["events"]
        s, b = call(base, "POST", "/api/v1/devices/bulk", ada,
                    {"selector": {"env": "demo"}, "labels": {"team": "field"}, "channel": "beta"})
        changed = json.loads(b).get("changed")
        after = json.loads(call(base, "GET", "/api/v1/events?kind=device.&limit=1000", ada)[1])["events"]
        new = after[:len(after) - len(before)] if len(after) > len(before) else []
        new = [e for e in new if e["kind"] in ("device.bulk", "device.update")]
        r["bulk"] = {"status": s, "changed": changed, "new_events": [[e["kind"], e.get("device_count")] for e in new]}
        izmir = [d["id"] for d in json.loads(call(base, "GET", "/api/v1/devices?limit=500", ada)[1])["devices"]
                 if (d.get("labels") or {}).get("site") == "izmir"]
        ev = json.loads(call(base, "GET", "/api/v1/events?kind=device.bulk", ida)[1])["events"]
        r["scoped"] = [ev[0].get("device_count"), ev[0]["message"]] if ev else None
        dev = json.loads(call(base, "GET", f"/api/v1/devices/{izmir[0]}/events", ida)[1])["events"]
        r["device_page"] = any(e["kind"] == "device.bulk" for e in dev)
        s, b = call(base, "GET", "/api/v1/events/export", ada)
        path = os.path.join(w, "bulk-export.jsonl")
        with open(path, "wb") as f:
            f.write(b)
        p = subprocess.run([os.path.join(REL, "edgeslot"), "verify-events", path], capture_output=True, text=True)
        r["verify"] = [p.returncode, (p.stdout + p.stderr).strip()[-200:]]
        r["izmir_devices"] = len(izmir)
    finally:
        stop(srv)
    p = subprocess.run([sys.executable, os.path.join(ROOT, "scripts", "bulk_events.py")],
                       capture_output=True, text=True, timeout=900)
    try:
        r["thousand"] = json.loads(p.stdout[p.stdout.index("{"):])["new"]
    except ValueError:
        r["thousand"] = {"rc": p.returncode, "tail": (p.stdout + p.stderr)[-400:]}
    unit = cargo_tests("bulk_events", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "bulk"])
    r["unit"] = unit
    t = r["thousand"]
    ok = (r["bulk"]["status"] == 200 and r["bulk"]["changed"] == 24 and r["bulk"]["new_events"] == [["device.bulk", 24]]
          and r["scoped"] == [r["izmir_devices"], f"labels +team=field; channel beta on {r['izmir_devices']} of your device(s)"]
          and r["device_page"] and r["verify"][0] == 0
          and isinstance(t, list) and len(t) == 3
          and all(x["changed"] == 1000 and x["event_lines"] == 1 and x["ms"] < 1000 for x in t) and unit["ok"])
    return ok, r


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--quick", action="store_true", help="fewer devices and runs; skip the long cargo checks")
    ap.add_argument("--only", help="comma-separated checks (development)")
    a = ap.parse_args()
    run(["cargo", "build", "-q", "--release", "-p", "edgeslot-fleet", "--bin", "edgeslot-fleet",
         "--example", "fleet_load", "--example", "history_size", "--example", "history_groups",
         "--example", "audit_scan"], cwd=ROOT)
    run(["cargo", "build", "-q", "--release", "-p", "edgeslot-tool"], cwd=ROOT)
    fleet = os.path.join(REL, "edgeslot-fleet")
    checks, out = {}, {"machine": f"{platform.machine()} container, {os.cpu_count()} CPUs (x86; board: not measured)"}
    only = set(a.only.split(",")) if a.only else None

    def want(name):
        return only is None or name in only

    if want("tmp"):
        checks["tmp"], out["tmp"] = check_tmp()
    w = tempfile.mkdtemp(prefix="es-gate31-")
    procs = []
    server_checks = (("sites", check_sites), ("sessions", check_sessions), ("bulk_events", check_bulk_events),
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
            if p.poll() is None:
                p.terminate()
                p.wait(timeout=30)
        shutil.rmtree(w, ignore_errors=True)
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
