#!/usr/bin/env python3
"""Label variables in a config set, end to end (faz-31/02).

Two boards, each a real edgeslotd and a real `edgeslot agent --fleet`,
enrolled with different labels (site=izmir unit=1, site=bursa unit=2)
against a real fleet server. One config set uses `${label:site}` and
`${label:unit}`; each board must write its own filled text (the agent
checks the server's per-device signature, unchanged). Then a label of one
board changes: it must get the new text without a new revision of the set,
and the other board must keep its file. A third board without the `unit`
label must get nothing and show `missing_label`.

Usage: python3 scripts/config_fill.py [--out results/<date>-config-fill.json]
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
import time
import urllib.error
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
EVERY = 1
TEMPLATE = 'site = "${label:site}"\naddress = ${label:unit}\nraw = "$${label:site}"\n'


def run(cmd, **kw):
    return subprocess.run(cmd, check=True, capture_output=True, text=True, **kw)


def wait(pred, timeout, step=0.3):
    t0 = time.monotonic()
    while time.monotonic() - t0 < timeout:
        if pred():
            return round(time.monotonic() - t0, 2)
        time.sleep(step)
    return None


class Api:
    def __init__(self, base, token):
        self.base, self.token = base, token

    def call(self, method, path, body=None):
        h = {"Authorization": f"Bearer {self.token}"}
        data = None
        if body is not None:
            data = json.dumps(body).encode()
            h["Content-Type"] = "application/json"
        req = urllib.request.Request(self.base + path, data=data, method=method, headers=h)
        try:
            with urllib.request.urlopen(req, timeout=20) as r:
                s, text = r.status, r.read()
        except urllib.error.HTTPError as e:
            s, text = e.code, e.read()
        try:
            return s, json.loads(text) if text else None
        except ValueError:
            return s, None


def expected(site, unit):
    return f'site = "{site}"\naddress = {unit}\nraw = "${{label:site}}"\n'


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    a = ap.parse_args()
    run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool", "-p", "edgeslot-fleet",
         "--bin", "edgeslotd", "--bin", "edgeslot-testee", "--bin", "edgeslot", "--bin", "edgeslot-fleet"], cwd=ROOT)
    bins = os.path.join(ROOT, "target", "release")
    es, testee, tool, fleet = (os.path.join(bins, b) for b in ("edgeslotd", "edgeslot-testee", "edgeslot", "edgeslot-fleet"))

    w = tempfile.mkdtemp(prefix="es-cfgfill-")
    os.chmod(w, 0o755)
    procs = []
    checks, out = {}, {"machine": f"{platform.machine()} container (x86; board: not measured)"}
    try:
        run([es, "keygen", "release"], cwd=w)
        trust = os.path.join(w, "trusted")
        os.makedirs(trust)
        shutil.copy(os.path.join(w, "release.pub"), trust)
        repo = os.path.join(w, "repo")
        src = os.path.join(w, "meter-1.0.0")
        os.makedirs(src)
        shutil.copy(testee, os.path.join(src, "meter"))
        with open(os.path.join(src, "slot.toml"), "w") as f:
            f.write('name = "meter"\nversion = "1.0.0"\nexec = "meter"\nargs = ["sleep"]\n')
        run([es, "pack", src, "-o", src + ".slot", "--sign", "release.key"], cwd=w)
        run([tool, "repo", "add", repo, src + ".slot", "--sign", os.path.join(w, "release.key"), "--channel", "stable"])

        data = os.path.join(w, "fleet")
        token = run([fleet, "admin", "token", "--data", data, "--name", "fill"]).stdout.strip()
        srv = subprocess.Popen([fleet, "serve", "--quiet", "--listen", "127.0.0.1:0", "--data", data,
                                "--repo", repo, "--trust", trust, "--repo-every", "5"],
                               stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        procs.append(srv)
        base = srv.stdout.readline().strip().rsplit(" ", 1)[1]
        api = Api(base, token)

        boards = {"gw-izmir": {"site": "izmir", "unit": "1"},
                  "gw-bursa": {"site": "bursa", "unit": "2"},
                  "gw-ankara": {"site": "ankara"}}

        def gw(name, *p):
            return os.path.join(w, name, *p)

        for name, labels in boards.items():
            t = api.call("POST", "/api/v1/enroll-tokens", {"name": name, "labels": {"fill": "yes", **labels}, "uses": 1})[1]
            os.makedirs(gw(name, "slots"), exist_ok=True)
            os.chmod(gw(name), 0o755)
            procs.append(subprocess.Popen([es, "run", gw(name, "slots"), "--state-dir", gw(name, "state")],
                                          stdout=subprocess.DEVNULL, stderr=open(gw(name) + ".edgeslotd.log", "a")))
            procs.append(subprocess.Popen(
                [tool, "agent", "--every", str(EVERY), "--want", "meter", "--device", name,
                 "--fleet", base, "--enroll-token", t["token"], "--repo", repo, "--trust", trust,
                 "--cache", gw(name, "cache"), "--root", gw(name, "slots"), "--device-key", gw(name, "key", "device.key")],
                stdout=subprocess.DEVNULL, stderr=open(gw(name) + ".agent.log", "a")))

        def file_of(name):
            try:
                with open(gw(name, "state", "meter", "work", "config", "meter.toml")) as f:
                    return f.read()
            except OSError:
                return None

        def ids():
            return {d["name"]: d["id"] for d in api.call("GET", "/api/v1/devices")[1]["devices"]}

        up = wait(lambda: len(ids()) == 3 and all(
            os.path.exists(gw(n, "slots", "meter", "run.json")) for n in boards), 90, 1)
        out["boards_up_s"] = up

        s, c = api.call("POST", "/api/v1/configs", {"plugin": "meter", "file": "meter.toml", "selector": {"fill": "yes"},
                                                    "content": TEMPLATE, "note": "label variables"})
        cid = c["id"] if s == 201 else None

        def states():
            v = api.call("GET", f"/api/v1/configs/{cid}")[1]
            names = {d["id"]: d["name"] for d in api.call("GET", "/api/v1/devices")[1]["devices"]}
            return {names[d["id"]]: (d["state"], d["rev"], d["error"]) for d in v["devices"]}

        filled = wait(lambda: file_of("gw-izmir") == expected("izmir", 1) and file_of("gw-bursa") == expected("bursa", 2)
                      and states().get("gw-izmir", ("",))[0] == "applied" and states().get("gw-bursa", ("",))[0] == "applied", 60, 0.5)
        st = states()
        checks["filled_per_device"] = filled is not None
        checks["missing_label"] = st.get("gw-ankara", ("",))[0] == "missing_label" and file_of("gw-ankara") is None
        out["filled"] = {"both_applied_s": filled, "izmir": file_of("gw-izmir"), "bursa": file_of("gw-bursa"),
                         "ankara": {"state": st.get("gw-ankara"), "file": file_of("gw-ankara")}}

        # A label changes: refill, no new revision of the set.
        izmir = ids()["gw-izmir"]
        bursa_before = file_of("gw-bursa")
        s, _ = api.call("PATCH", f"/api/v1/devices/{izmir}", {"labels": {"fill": "yes", "site": "izmir", "unit": "7"}})
        refill = wait(lambda: file_of("gw-izmir") == expected("izmir", 7) and states()["gw-izmir"][0] == "applied", 60, 0.5)
        v = api.call("GET", f"/api/v1/configs/{cid}")[1]
        reported = json.load(open(gw("gw-izmir", "cache", "fleet-configs.json")))[cid]["rev"]
        events = api.call("GET", "/api/v1/events?kind=config.refill")[1]
        ev = [e["message"] for e in (events or {}).get("events", []) if e.get("kind") == "config.refill"]
        checks["refill"] = (s == 200 and refill is not None and v["rev"] == 1 and reported == 2
                            and file_of("gw-bursa") == bursa_before)
        out["refill"] = {"applied_s": refill, "set_rev": v["rev"], "device_rev": reported,
                         "izmir": file_of("gw-izmir"), "bursa_unchanged": file_of("gw-bursa") == bursa_before,
                         "events": ev}
        restarts = open(gw("gw-izmir") + ".edgeslotd.log").read().count("configuration changed, restarted")
        out["izmir_plugin_restarts_for_config"] = restarts
        checks["plugin_restarted"] = restarts >= 2

        # The missing label arrives: the board gets its text.
        ank = ids()["gw-ankara"]
        api.call("PATCH", f"/api/v1/devices/{ank}", {"labels": {"fill": "yes", "site": "ankara", "unit": "3"}})
        late = wait(lambda: file_of("gw-ankara") == expected("ankara", 3), 60, 0.5)
        checks["label_arrives"] = late is not None
        out["label_arrives_s"] = late
    finally:
        for p in procs:
            p.terminate()
        for p in procs:
            try:
                p.wait(10)
            except subprocess.TimeoutExpired:
                p.kill()
    ok = all(checks.values())
    out["checks"] = checks
    out["ok"] = ok
    text = json.dumps(out, indent=2, ensure_ascii=False)
    print(text)
    if a.out:
        with open(a.out, "w") as f:
            f.write(text + "\n")
    shutil.rmtree(w, ignore_errors=True)
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
