#!/usr/bin/env python3
"""Phase 30 gate (faz-30/06): enterprise identity and site management, end
to end, x86_64 container (D-049: no board).

  history     over real HTTP with --history-by site: an operator scoped to
              site=izmir gets izmir's own curve (every sample at most
              izmir's devices); one scoped to two labels is refused; the
              cost example: one sample of 10 000 devices / 64 sites under
              1 ms (faz-30/01)
  bulk        over real HTTP: an admin labels devices by id list and by
              CSV-like rows; the izmir operator's rows change only izmir's
              devices (another site's comes back unknown) and setting the
              `site` label is refused (faz-30/02)
  tokens      a token expiring in 3 days opens the built-in expiry alert;
              a rotation with a 1 h grace keeps both secrets working, one
              with none refuses the old secret as `token_rotated` (faz-30/03)
  oidc        a real server and scripts/mock_idp.py: start → provider →
              callback → session over HTTP (PKCE, state, nonce, RS256); the
              mapped role and scope; a user no rule maps refused (401) and
              logged; password sign-in refused for the SSO user; a replayed
              callback refused (400) (faz-30/04)
  backup      the faz-29 backup run again, now also the longest heartbeat
              answer during backups < 50 ms (faz-30/05)
  audit_scan  1 000 000 events: the report's read takes no lock a writer
              waits for (< 5 ms) and matches the old full decode (faz-30/05)
  scoped, report, bulk28, approval_notify, audit_visibility,
  config_approval, anchor, approval, chain, tmp, idle, lockout, qr,
  journal, lock, rss
              the phase 29, 28, 27, 26 and 24 gates' own checks, again
  units       cargo test: edgeslot-fleet, edgeslotd, edgeslot-tool
  size        edgeslot-fleet binary (x86_64 musl), panel assets (review)

Usage: python3 scripts/gate_faz30.py [--out results/<date>-gate-faz30.json] [--quick] [--only a,b]
x86 numbers only; board: not measured.
"""
import argparse
import hashlib
import http.client
import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.parse

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gate_faz21 import run  # noqa: E402
from gate_faz22 import free_port, stop  # noqa: E402
from gate_faz23 import ROOT, cargo_tests, start  # noqa: E402
from gate_faz24 import check_journal, check_lockout, check_qr  # noqa: E402
from gate_faz26 import REL, call, check_approval, check_chain, check_idle, token  # noqa: E402
from gate_faz27 import check_anchor, check_config_approval, check_tmp  # noqa: E402
from gate_faz28 import check_approval_notify, check_audit_visibility, check_bulk, check_rss  # noqa: E402
from gate_faz29 import check_backup, check_lock, check_report, check_scoped  # noqa: E402


def scoped_token(fleet, data, name, role, scope):
    return subprocess.run([fleet, "admin", "token", "--data", data, "--name", name, "--role", role,
                           "--scope", scope], check=True, capture_output=True, text=True).stdout.strip()


def check_history(fleet, w, procs):
    data = os.path.join(w, "history")
    os.makedirs(data)
    ada = token(fleet, data, "ada", "admin")
    ida = scoped_token(fleet, data, "ida", "operator", "site=izmir")
    two = scoped_token(fleet, data, "two", "operator", "site=izmir,ring=a")
    srv, base = start(fleet, data, ["--demo", "24", "--history-by", "site"], procs)
    r = {}
    try:
        everyone = json.loads(call(base, "GET", "/api/v1/devices?limit=500", ada)[1])["devices"]
        izmir = sum(1 for d in everyone if (d.get("labels") or {}).get("site") == "izmir")
        s, b = call(base, "GET", "/api/v1/history", ida)
        h = json.loads(b) if s == 200 else {}
        samples = h.get("samples", [])
        r["izmir"] = {"status": s, "group": h.get("group"), "samples": len(samples), "devices_in_site": izmir,
                      "max_devices": max((x.get("devices", 0) for x in samples), default=None)}
        r["two_labels"] = call(base, "GET", "/api/v1/history", two)[0]
        r["admin_group"] = call(base, "GET", "/api/v1/history?group=izmir", ada)[0]
    finally:
        stop(srv)
    p = subprocess.run([os.path.join(ROOT, "target", "release", "examples", "history_groups"), "10000", "64"],
                       capture_output=True, text=True)
    try:
        r["example"] = json.loads(p.stdout.strip().splitlines()[-1])
    except (ValueError, IndexError):
        r["example"] = {"rc": p.returncode, "tail": (p.stdout + p.stderr)[-400:]}
    per = r["example"].get("count_one_sample_ms")
    r["example_ms_per_sample"] = per
    iz = r["izmir"]
    ok = (iz["status"] == 200 and iz["group"] == "izmir" and iz["samples"] > 0 and 0 < izmir < len(everyone)
          and iz["max_devices"] is not None and iz["max_devices"] <= izmir
          and r["two_labels"] == 403 and r["admin_group"] == 200 and per is not None and per < 1.0)
    return ok, r


def check_bulk30(fleet, w, procs):
    data = os.path.join(w, "bulk30")
    os.makedirs(data)
    ada = token(fleet, data, "ada", "admin")
    ida = scoped_token(fleet, data, "ida", "operator", "site=izmir")
    srv, base = start(fleet, data, ["--demo", "12"], procs)
    r = {}
    try:
        devs = json.loads(call(base, "GET", "/api/v1/devices?limit=500", ada)[1])["devices"]
        site = {d["id"]: (d.get("labels") or {}).get("site") for d in devs}
        mine = sorted(i for i, s in site.items() if s == "izmir")
        other = sorted(i for i, s in site.items() if s != "izmir")
        s, b = call(base, "POST", "/api/v1/devices/bulk", ada, {"devices": other[:3], "labels": {"team": "ops"}})
        r["admin_list"] = [s, json.loads(b).get("changed")]
        rows = [{"device": i, "labels": {"team": f"t{k}"}} for k, i in enumerate(other[3:6])]
        s, b = call(base, "POST", "/api/v1/devices/bulk", ada, {"rows": rows})
        r["admin_rows"] = [s, json.loads(b).get("changed")]
        s, b = call(base, "POST", "/api/v1/devices/bulk", ida,
                    {"rows": [{"device": mine[0], "labels": {"team": "izm"}},
                              {"device": other[0], "labels": {"team": "izm"}}]})
        v = json.loads(b)
        r["scoped_rows"] = [s, v.get("changed"), v.get("unknown")]
        r["scoped_site"] = call(base, "POST", "/api/v1/devices/bulk", ida,
                                {"devices": mine[:1], "labels": {"site": "bursa"}})[0]
        after = {d["id"]: d.get("labels") or {}
                 for d in json.loads(call(base, "GET", "/api/v1/devices?limit=500", ada)[1])["devices"]}
        r["labels"] = {"izmir_team": after[mine[0]].get("team"), "izmir_site": after[mine[0]].get("site"),
                       "other_team": after[other[0]].get("team"), "row_team": after[other[4]].get("team")}
    finally:
        stop(srv)
    unit = cargo_tests("groups", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "groups::"])
    r["unit"] = unit
    lb = r["labels"]
    ok = (r["admin_list"] == [200, 3] and r["admin_rows"] == [200, 3]
          and r["scoped_rows"][0] == 200 and r["scoped_rows"][1] == 1 and r["scoped_rows"][2] == [other[0]]
          and r["scoped_site"] == 403 and lb["izmir_team"] == "izm" and lb["izmir_site"] == "izmir"
          and lb["other_team"] == "ops" and lb["row_team"] == "t1" and unit["ok"])
    return ok, r


def check_tokens(fleet, w, procs):
    data = os.path.join(w, "tokens")
    os.makedirs(data)
    ada = token(fleet, data, "ada", "admin")
    srv, base = start(fleet, data, [], procs)
    r = {}
    try:
        s, b = call(base, "POST", "/api/v1/tokens", ada, {"name": "ci", "role": "viewer", "expires_in_days": 3})
        t = json.loads(b)
        r["create"] = [s, bool(t.get("expires"))]
        t0, alert = time.monotonic(), None
        while time.monotonic() - t0 < 40 and not alert:
            al = json.loads(call(base, "GET", "/api/v1/alerts", ada)[1])["open"]
            alert = next((a for a in al if a.get("rule") == "builtin-token-expiry"), None)
            if not alert:
                time.sleep(1)
        r["alert_s"] = round(time.monotonic() - t0, 1) if alert else None
        old = t["token"]
        s, b = call(base, "POST", f"/api/v1/tokens/{t['id']}/rotate", ada, {"grace_hours": 1})
        new = json.loads(b).get("token")
        r["rotate_grace"] = [s, call(base, "GET", "/api/v1/info", old)[0], call(base, "GET", "/api/v1/info", new)[0]]
        s, b = call(base, "POST", f"/api/v1/tokens/{t['id']}/rotate", ada, {})
        newer = json.loads(b).get("token")
        s2, b2 = call(base, "GET", "/api/v1/info", new)
        r["rotate_now"] = [s, s2, json.loads(b2).get("error", {}).get("code"),
                           call(base, "GET", "/api/v1/info", newer)[0]]
    finally:
        stop(srv)
    unit = cargo_tests("tokens", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "tokens::"])
    r["unit"] = unit
    ok = (r["create"] == [201, True] and r["alert_s"] is not None and r["rotate_grace"] == [200, 200, 200]
          and r["rotate_now"] == [200, 401, "token_rotated", 200] and unit["ok"])
    return ok, r


def http_get(url, cookie=None):
    """One GET without following redirects: (status, headers, body)."""
    u = urllib.parse.urlsplit(url)
    c = http.client.HTTPConnection(u.hostname, u.port, timeout=30)
    path = u.path + ("?" + u.query if u.query else "")
    c.request("GET", path, headers={"Cookie": cookie} if cookie else {})
    resp = c.getresponse()
    body = resp.read()
    hdrs = {k.lower(): v for k, v in resp.getheaders()}
    c.close()
    return resp.status, hdrs, body


def check_oidc(fleet, w, procs):
    data = os.path.join(w, "oidc")
    os.makedirs(data)
    idp_port, port = free_port(), free_port()
    with open(os.path.join(w, "oidc-secret"), "w") as f:
        f.write("s3cret\n")
    with open(os.path.join(w, "oidc-map.json"), "w") as f:
        json.dump({"claim": "groups", "rules": [
            {"value": "fleet-admins", "role": "admin"},
            {"value": "izmir-ops", "role": "operator", "scope": {"site": "izmir"}}]}, f)
    idp = subprocess.Popen([sys.executable, os.path.join(ROOT, "scripts", "mock_idp.py"), "--port", str(idp_port)],
                           stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    procs.append(idp)
    idp.stdout.readline()
    ada = token(fleet, data, "ada", "admin")
    base = f"http://127.0.0.1:{port}"
    srv = subprocess.Popen([fleet, "serve", "--quiet", "--listen", f"127.0.0.1:{port}", "--data", data,
                            "--demo", "6", "--public-url", base,
                            "--oidc-issuer", f"http://127.0.0.1:{idp_port}", "--oidc-client-id", "fleet",
                            "--oidc-secret-file", os.path.join(w, "oidc-secret"),
                            "--oidc-map", os.path.join(w, "oidc-map.json"), "--oidc-label", "Mock IdP"],
                           stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    procs.append(srv)
    if "listening" not in srv.stdout.readline():
        return False, {"error": "server did not start"}
    r = {}

    def sign_in(user):
        s, h, _ = http_get(base + "/api/v1/oidc/start")
        auth = urllib.parse.urlsplit(h.get("location", ""))
        q = dict(urllib.parse.parse_qsl(auth.query))
        pkce = q.get("code_challenge_method") == "S256" and len(q.get("code_challenge", "")) == 43
        approve = urllib.parse.urlencode({"user": user, **{k: q.get(k, "") for k in
                                                           ("redirect_uri", "state", "nonce", "code_challenge")}})
        s2, h2, _ = http_get(f"http://127.0.0.1:{idp_port}/approve?{approve}")
        callback = h2.get("location", "")
        s3, h3, body = http_get(callback)
        cookie = (h3.get("set-cookie") or "").split(";")[0]
        return {"start": s, "pkce": pkce, "idp": s2, "callback": s3, "cookie": cookie, "url": callback,
                "body": body.decode(errors="replace")}

    try:
        r["sso"] = json.loads(http_get(base + "/api/v1/sso")[2])
        iris = sign_in("iris.op")
        info = json.loads(http_get(base + "/api/v1/info", iris["cookie"])[2]) if iris["cookie"] else {}
        r["iris"] = {k: iris[k] for k in ("start", "pkce", "idp", "callback")}
        r["iris"].update({"operator": info.get("operator"), "role": info.get("role"), "scope": info.get("scope"),
                          "devices": None})
        if iris["cookie"]:
            devs = json.loads(http_get(base + "/api/v1/devices?limit=500", iris["cookie"])[2])["devices"]
            r["iris"]["devices"] = [(d.get("labels") or {}).get("site") for d in devs]
        r["replay"] = http_get(iris["url"])[0]
        bob = sign_in("bob")
        r["bob"] = [bob["callback"], bool(bob["cookie"]), "not in a group" in bob["body"]]
        s, b = call(base, "POST", "/api/v1/session", "", {"user": "iris-op", "password": ""})
        r["password"] = s
        users = json.loads(call(base, "GET", "/api/v1/users", ada)[1])["users"]
        r["users"] = [[u["name"], u["role"], u.get("sso")] for u in users]
        ev = json.loads(call(base, "GET", "/api/v1/events?limit=100", ada)[1])["events"]
        r["events"] = {k: sum(1 for e in ev if e["kind"] == k) for k in ("session.login", "session.failed")}
    finally:
        stop(srv)
        idp.terminate()
        idp.wait(timeout=10)
    unit = cargo_tests("oidc", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "oidc::"])
    r["unit"] = unit
    i = r["iris"]
    ok = (r["sso"] == {"enabled": True, "label": "Mock IdP"} and i["start"] == 302 and i["pkce"]
          and i["idp"] == 302 and i["callback"] == 200 and i["operator"] == "iris-op" and i["role"] == "operator"
          and i["scope"] == {"site": "izmir"} and i["devices"] and set(i["devices"]) == {"izmir"}
          and r["replay"] == 400 and r["bob"] == [401, False, True] and r["password"] == 401
          and ["iris-op", "operator", True] in r["users"] and r["events"]["session.login"] >= 1
          and r["events"]["session.failed"] >= 2 and unit["ok"])
    return ok, r


def check_backup30(quick):
    ok, r = check_backup(quick)
    r["backup_max_ms"] = r.get("backup_ms", {}).get("max")
    return ok and r["backup_max_ms"] is not None and r["backup_max_ms"] < 50, r


def check_audit_scan(quick):
    n = "200000" if quick else "1000000"
    p = subprocess.run([os.path.join(ROOT, "target", "release", "examples", "audit_scan"), n],
                       capture_output=True, text=True)
    try:
        r = json.loads(p.stdout.strip().splitlines()[-1])
    except (ValueError, IndexError):
        return False, {"rc": p.returncode, "tail": (p.stdout + p.stderr)[-600:]}
    ok = (p.returncode == 0 and r["matched"] == int(n) // 50 and r["new"]["longest_lock_wait_ms"] < 5
          and r["new"]["peak_rss_mb_over_start"] < 64)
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
    w = tempfile.mkdtemp(prefix="es-gate30-")
    procs = []
    server_checks = (("history", check_history), ("bulk", check_bulk30), ("tokens", check_tokens),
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
