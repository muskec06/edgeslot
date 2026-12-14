#!/usr/bin/env python3
"""Scoped access scan of the fleet API (faz-34/03), x86_64 container.

The demo (24 devices over four sites, --history-by site) gets a config set,
a restart action and a rollout aimed at ankara. Then every GET route the
server has (the list below; scripts/scope_scan.py --routes prints it) is
asked:

  control   the admin's answers do name them (the detector works)
  scoped    by an operator and a viewer scoped to site=izmir, with the ids
            of ankara's device, set, action and rollout and with izmir's
            own: the answer is 403 or 404, or a 200 that names no device,
            set, action or rollout outside izmir (ids and device names)
  anonymous without a token: 401 (or the routes that are public by design)
  viewer    a viewer's writes (POST, PATCH, DELETE on each kind): 403

Usage: python3 scripts/scope_scan.py [--out results/<date>-scope-scan.json]
Exits 1 on any leak or unexpected status. x86 only; board: not measured.
"""
import argparse
import json
import os
import shutil
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gate_faz23 import ROOT, start  # noqa: E402
from gate_faz26 import REL, call, token  # noqa: E402
from gate_faz30 import scoped_token  # noqa: E402

# Every ("GET", [...]) route of crates/edgeslot-fleet/src (faz-34/03).
ROUTES = [
    "/api/v1/actions", "/api/v1/actions/{action}", "/api/v1/alerts", "/api/v1/approvals",
    "/api/v1/audit/report", "/api/v1/backup", "/api/v1/configs", "/api/v1/configs/{config}",
    "/api/v1/configs/{config}/diff", "/api/v1/configs/{config}/diff?device={device}", "/api/v1/device-names",
    "/api/v1/devices", "/api/v1/devices?q={name}", "/api/v1/devices/{device}", "/api/v1/devices/{device}/events",
    "/api/v1/devices/{device}/metrics", "/api/v1/devices/{device}/preview?plugin=meter&key=power_w",
    "/api/v1/enroll-tokens", "/api/v1/events", "/api/v1/events?format=csv", "/api/v1/events/export",
    "/api/v1/groups?by=site", "/api/v1/history", "/api/v1/history?group={site}", "/api/v1/info",
    "/api/v1/releases", "/api/v1/rollouts", "/api/v1/rollouts/{rollout}", "/api/v1/sites",
    "/api/v1/sites/report", "/api/v1/sites/report?site={site}", "/api/v1/sites/report?format=csv",
    "/api/v1/summary", "/api/v1/tokens", "/api/v1/users", "/api/v1/users/me/sessions",
    "/api/v1/users/ada/sessions", "/api/v1/windows",
]
# Answer without a token by design: probes, the device installer and the
# sign-in starts (they hold nothing of the fleet).
PUBLIC = {"/healthz", "/readyz", "/install.sh", "/api/v1/sso", "/api/v1/info"}


def body_of(b):
    return b.decode(errors="replace") if isinstance(b, (bytes, bytearray)) else str(b)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--routes", action="store_true")
    a = ap.parse_args()
    if a.routes:
        print("\n".join(ROUTES))
        return
    fleet = os.path.join(REL, "edgeslot-fleet")
    w = tempfile.mkdtemp(prefix="es-scope-")
    data = os.path.join(w, "d")
    os.makedirs(data)
    ada = token(fleet, data, "ada", "admin")
    ida = scoped_token(fleet, data, "ida", "operator", "site=izmir")
    vic = scoped_token(fleet, data, "vic", "viewer", "site=izmir")
    procs = []
    r = {"leaks": [], "unexpected": []}
    try:
        srv, base = start(fleet, data, ["--demo", "24", "--history-by", "site"], procs)
        j = lambda tok, path: json.loads(call(base, "GET", path, tok)[1])  # noqa: E731
        devs = j(ada, "/api/v1/devices?limit=500")["devices"]
        mine = [d for d in devs if (d.get("labels") or {}).get("site") == "izmir"]
        foreign = [d for d in devs if (d.get("labels") or {}).get("site") != "izmir"]
        f_dev, m_dev = foreign[0], mine[0]
        s, b = call(base, "POST", "/api/v1/configs", ada,
                    {"plugin": "meter", "file": "a.toml", "name": "Ankara only", "content": "x = 1\n",
                     "selector": {"site": "ankara"}})
        f_cfg = json.loads(b).get("id") if s == 201 else None
        s, b = call(base, "POST", "/api/v1/configs", ada,
                    {"plugin": "meter", "file": "i.toml", "name": "Izmir only", "content": "x = 2\n",
                     "selector": {"site": "izmir"}})
        m_cfg = json.loads(b).get("id") if s == 201 else None
        s, b = call(base, "POST", "/api/v1/actions", ada,
                    {"action": "restart-plugin", "plugin": "meter", "selector": {"site": "ankara"}})
        f_act = json.loads(b).get("id") if s in (200, 201) else None
        rel = j(ada, "/api/v1/releases")
        pkgs = rel.get("packages") or []
        f_ro = None
        if pkgs:
            p = pkgs[0]
            ver = (p.get("versions") or [{}])[-1]
            ver = ver.get("version") if isinstance(ver, dict) else ver
            s, b = call(base, "POST", "/api/v1/rollouts", ada,
                        {"package": p.get("name"), "version": ver, "selector": {"site": "ankara"}})
            f_ro = json.loads(b).get("id") if s in (200, 201) else None
        r["setup"] = {"foreign_config": f_cfg, "own_config": m_cfg, "foreign_action": f_act,
                      "foreign_rollout": f_ro, "devices": [len(mine), len(foreign)]}
        secrets = set()
        for d in foreign:
            secrets.add(d["id"])
            secrets.add(d["name"])
        for x in (f_cfg, f_act, f_ro):
            if x:
                secrets.add(x)
        results = []
        for tok_name, tok in (("operator", ida), ("viewer", vic)):
            for path in ROUTES:
                for side, vals in (("foreign", {"device": f_dev["id"], "name": f_dev["name"], "site": "ankara",
                                                "config": f_cfg, "action": f_act, "rollout": f_ro}),
                                   ("own", {"device": m_dev["id"], "name": m_dev["name"], "site": "izmir",
                                            "config": m_cfg, "action": f_act, "rollout": f_ro})):
                    if "{" not in path and side == "own":
                        continue
                    if any(f"{{{k}}}" in path and not v for k, v in vals.items()):
                        continue
                    url = path.format(**vals)
                    s, b = call(base, "GET", url, tok)
                    text = body_of(b)
                    hit = sorted(x for x in secrets if x in text) if s == 200 else []
                    results.append([tok_name, url, s])
                    if hit:
                        r["leaks"].append({"as": tok_name, "path": url, "names": hit[:5]})
                    # 409: a token is not a user with sessions (users/me/sessions).
                    if s not in (200, 400, 403, 404, 409):
                        r["unexpected"].append({"as": tok_name, "path": url, "status": s})
        r["scoped"] = results
        r["scoped_status"] = {str(k): sum(1 for x in results if x[2] == k) for k in sorted({x[2] for x in results})}
        # The detector itself: the admin's answers name ankara's things.
        seen = set()
        for path in ("/api/v1/devices", "/api/v1/configs", "/api/v1/actions", "/api/v1/rollouts"):
            text = body_of(call(base, "GET", path, ada)[1])
            seen |= {x for x in secrets if x in text}
        r["control_admin_sees"] = len(seen)
        anon = []
        for path in ROUTES + sorted(PUBLIC):
            url = path.format(device=f_dev["id"], name="x", site="ankara", config=f_cfg or "x",
                              action=f_act or "x", rollout=f_ro or "x")
            s, b = call(base, "GET", url, "")
            anon.append([url, s])
            want_public = path.split("?")[0] in PUBLIC
            if (want_public and s >= 500) or (not want_public and s != 401):
                r["unexpected"].append({"as": "anonymous", "path": url, "status": s})
        r["anonymous"] = anon
        writes = [("POST", "/api/v1/configs", {"plugin": "meter", "file": "v.toml", "name": "v", "content": ""}),
                  ("POST", "/api/v1/actions", {"action": "restart-plugin", "plugin": "meter"}),
                  ("POST", "/api/v1/rollouts", {"package": "x", "version": "1"}),
                  ("POST", "/api/v1/alert-rules", {"name": "v", "kind": "device.offline"}),
                  ("POST", "/api/v1/windows", {"name": "v"}),
                  ("POST", "/api/v1/enroll-tokens", {"name": "v"}),
                  ("PATCH", f"/api/v1/devices/{m_dev['id']}", {"labels": {"site": "izmir", "x": "1"}}),
                  ("DELETE", f"/api/v1/devices/{m_dev['id']}", None)]
        if m_cfg:
            writes.append(("DELETE", f"/api/v1/configs/{m_cfg}", None))
        vw = []
        for m, path, body in writes:
            s = call(base, m, path, vic, body)[0]
            vw.append([m, path, s])
            if s != 403:
                r["unexpected"].append({"as": "viewer write", "path": f"{m} {path}", "status": s})
        r["viewer_writes"] = vw
    finally:
        for p in procs:
            if p.poll() is None:
                p.terminate()
                p.wait(timeout=30)
        shutil.rmtree(w, ignore_errors=True)
    r["asked"] = len(r["scoped"]) + len(r["anonymous"]) + len(r["viewer_writes"])
    r["ok"] = not r["leaks"] and not r["unexpected"] and r["control_admin_sees"] >= len(foreign) and all(
        r["setup"][k] for k in ("foreign_config", "own_config", "foreign_action"))
    text = json.dumps({"machine": "x86_64 container (x86; board: not measured)", "step": "faz-34/03", **r},
                      indent=1, ensure_ascii=False)
    print(text)
    if a.out:
        with open(a.out, "w") as f:
            f.write(text + "\n")
    sys.exit(0 if r["ok"] else 1)


if __name__ == "__main__":
    main()
