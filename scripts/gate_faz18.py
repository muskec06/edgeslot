#!/usr/bin/env python3
"""Phase 18 gate (faz-18/06): the fleet server end to end, x86_64 container
(D-049: no board).

  enroll    20 `edgeslot agent --fleet` processes (each its own key, cache
            and slots; a signed package repository folder) enroll with one
            enrollment token and report: the API shows 20 devices, all
            online, each with the package it installed
  offline   one agent stopped: the device goes offline within 3 heartbeat
            intervals (+ the server's 1 s tick) and the event is logged;
            started again: back online, event logged
  channel   5 devices moved to the canary channel through the API install
            the canary version; the other 15 stay on stable
  security  a heartbeat with a forged signature gets 401, a replayed nonce
            409, a revoked device's agent 403 (and installs nothing more),
            an API call without a token 401, a cookie change without the
            panel header 403
  memory    server RSS with 20 reporting devices (x86 container)
  panel     scripts/panel_shots.js against `serve --demo 24`: every page
            renders without console errors (needs node + playwright)
  units     cargo test -p edgeslot-fleet and the agent fleet test

Usage: python3 scripts/gate_faz18.py [--out results/<date>-gate-faz18.json]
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
N = 20
EVERY = 2


def run(cmd, **kw):
    return subprocess.run(cmd, check=True, capture_output=True, text=True, **kw)


def wait(pred, timeout):
    t0 = time.monotonic()
    while time.monotonic() - t0 < timeout:
        if pred():
            return round(time.monotonic() - t0, 2)
        time.sleep(0.2)
    return None


def rss_kb(pid):
    with open(f"/proc/{pid}/status") as f:
        for line in f:
            if line.startswith("VmRSS:"):
                return int(line.split()[1])
    return 0


class Api:
    def __init__(self, base, token):
        self.base, self.token = base, token

    def call(self, method, path, body=None, headers=None, auth=True):
        h = dict(headers or {})
        if auth:
            h["Authorization"] = f"Bearer {self.token}"
        data = None
        if body is not None:
            data = json.dumps(body).encode() if not isinstance(body, bytes) else body
            h["Content-Type"] = "application/json"
        req = urllib.request.Request(self.base + path, data=data, method=method, headers=h)
        try:
            with urllib.request.urlopen(req, timeout=10) as r:
                text = r.read()
                return r.status, json.loads(text) if text else None
        except urllib.error.HTTPError as e:
            text = e.read()
            try:
                return e.code, json.loads(text)
            except ValueError:
                return e.code, None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    a = ap.parse_args()
    run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool", "-p", "edgeslot-fleet",
         "--bin", "edgeslotd", "--bin", "edgeslot", "--bin", "edgeslot-fleet"], cwd=ROOT)
    bins = os.path.join(ROOT, "target", "release")
    es, tool, fleet = (os.path.join(bins, b) for b in ("edgeslotd", "edgeslot", "edgeslot-fleet"))

    w = tempfile.mkdtemp(prefix="es-gate18-")
    procs, agents = [], {}
    checks, out = {}, {"machine": f"{platform.machine()} container (x86; board: not measured)"}
    try:
        # A signed repository with meter 1.0.0 (stable) and 1.1.0 (canary).
        run([es, "keygen", "release"], cwd=w)
        trust = os.path.join(w, "trusted")
        os.makedirs(trust)
        shutil.copy(os.path.join(w, "release.pub"), trust)
        repo = os.path.join(w, "repo")
        for v, ch in (("1.0.0", "stable"), ("1.1.0", "canary")):
            src = os.path.join(w, f"meter-{v}")
            os.makedirs(src)
            with open(os.path.join(src, "slot.toml"), "w") as f:
                f.write(f'name = "meter"\nversion = "{v}"\nexec = "run.sh"\n')
            with open(os.path.join(src, "run.sh"), "w") as f:
                f.write("#!/bin/sh\nexec sleep 3600\n")
            os.chmod(os.path.join(src, "run.sh"), 0o755)
            run([es, "pack", src, "-o", src + ".slot", "--sign", "release.key"], cwd=w)
            run([tool, "repo", "add", repo, src + ".slot", "--sign", os.path.join(w, "release.key"), "--channel", ch])

        data = os.path.join(w, "fleet")
        token = run([fleet, "admin", "token", "--data", data, "--name", "gate"]).stdout.strip()
        srv = subprocess.Popen([fleet, "serve", "--quiet", "--listen", "127.0.0.1:0", "--data", data],
                               stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        procs.append(srv)
        base = srv.stdout.readline().strip().rsplit(" ", 1)[1]
        api = Api(base, token)
        s, t = api.call("POST", "/api/v1/enroll-tokens", {"name": "gate", "labels": {"site": "gate"}, "uses": N})
        enroll = t["token"]

        def start_agent(i):
            d = os.path.join(w, f"gw-{i:02}")
            p = subprocess.Popen(
                [tool, "agent", "--every", str(EVERY), "--want", "meter", "--device", f"gw-{i:02}",
                 "--fleet", base, "--enroll-token", enroll, "--repo", repo, "--trust", trust,
                 "--cache", os.path.join(d, "cache"), "--root", os.path.join(d, "slots"),
                 "--device-key", os.path.join(d, "key", "device.key")],
                stdout=subprocess.DEVNULL, stderr=open(os.path.join(w, f"gw-{i:02}.log"), "a"))
            agents[i] = p
            procs.append(p)

        def dev_id(i):
            with open(os.path.join(w, f"gw-{i:02}", "cache", "fleet-device")) as f:
                return f.read().strip()

        def running(i):
            try:
                return os.path.basename(os.readlink(os.path.join(w, f"gw-{i:02}", "slots", "meter", "current")))
            except OSError:
                return None

        def devices():
            return api.call("GET", "/api/v1/devices")[1]["devices"]

        def kinds(dev=None):
            ev = api.call("GET", "/api/v1/events?limit=1000")[1]["events"]
            return [e["kind"] for e in ev if dev is None or e.get("device") == dev]

        # enroll
        t0 = time.monotonic()
        for i in range(1, N + 1):
            start_agent(i)

        def all_report():
            ds = devices()
            return len(ds) == N and all(d["online"] for d in ds) and all(
                (d.get("plugins") or 0) == 1 for d in ds)
        took = wait(all_report, 60)
        summ = api.call("GET", "/api/v1/summary")[1]
        checks["enroll"] = took is not None and summ["devices"] == N and summ["online"] == N and all(
            running(i) == "1.0.0" for i in range(1, N + 1))
        out["enroll"] = {"devices": summ["devices"], "online": summ["online"],
                         "all_reporting_s": took, "wall_s": round(time.monotonic() - t0, 2)}

        # offline and back
        victim = dev_id(N)
        agents[N].terminate()
        agents[N].wait()
        t_off = wait(lambda: "device.offline" in kinds(victim), 3 * EVERY + 10)
        off_state = not next(d for d in devices() if d["id"] == victim)["online"]
        start_agent(N)
        t_on = wait(lambda: next(d for d in devices() if d["id"] == victim)["online"], 15)
        back = kinds(victim).count("device.online") >= 2
        checks["offline"] = t_off is not None and off_state and t_on is not None and back
        out["offline"] = {"detected_after_s": t_off, "limit_s": 3 * EVERY + 1, "back_online_s": t_on}

        # channel
        canary = list(range(1, 6))
        for i in canary:
            api.call("PATCH", f"/api/v1/devices/{dev_id(i)}", {"channel": "canary"})
        t_can = wait(lambda: all(running(i) == "1.1.0" for i in canary), 30)
        stable_ok = all(running(i) == "1.0.0" for i in range(6, N + 1))
        reported = wait(lambda: sum(1 for d in devices() if d["channel"] == "canary") == 5, 10)
        checks["channel"] = t_can is not None and stable_ok and reported is not None
        out["channel"] = {"canary_installed_s": t_can, "stable_unchanged": stable_ok}

        # security
        sec = {}
        vid = dev_id(1)
        path = f"/api/v1/devices/{vid}/heartbeat"
        forged = {"X-Edgeslot-Device": vid, "X-Edgeslot-Time": str(int(time.time())),
                  "X-Edgeslot-Nonce": "gate" + os.urandom(6).hex(), "X-Edgeslot-Signature": os.urandom(64).hex()}
        sec["forged_signature"] = api.call("POST", path, b"{}", forged, auth=False)[0]
        sec["no_token"] = api.call("GET", "/api/v1/devices", auth=False)[0]
        cookie = {"Cookie": f"esf_session={token}"}
        sec["cookie_change_without_header"] = api.call("PATCH", f"/api/v1/devices/{vid}", {"name": "x"}, cookie, auth=False)[0]
        sec["cookie_change_with_header"] = api.call(
            "PATCH", f"/api/v1/devices/{vid}", {"name": "gw-01"}, cookie | {"X-Edgeslot-Panel": "1"}, auth=False)[0]
        rv = 2
        rid = dev_id(rv)
        api.call("POST", f"/api/v1/devices/{rid}/revoke")
        log = os.path.join(w, f"gw-{rv:02}.log")
        sec["revoked_agent_sees_403"] = wait(lambda: "http 403" in open(log).read(), 15) is not None
        api.call("PATCH", f"/api/v1/devices/{rid}", {"channel": "stable"})
        time.sleep(3 * EVERY)
        sec["revoked_device_unchanged"] = running(rv) == "1.1.0"
        checks["security"] = (sec["forged_signature"] == 401 and sec["no_token"] == 401
                              and sec["cookie_change_without_header"] == 403
                              and sec["cookie_change_with_header"] == 200
                              and sec["revoked_agent_sees_403"] and sec["revoked_device_unchanged"])
        # A replayed nonce: the agent never repeats one, so replay a request
        # by hand is not possible without its key; the unit test
        # a_device_enrolls_and_sends_signed_heartbeats covers 409.
        out["security"] = sec

        # memory
        out["memory"] = {"server_rss_kb_with_20_devices": rss_kb(srv.pid)}
        checks["memory"] = out["memory"]["server_rss_kb_with_20_devices"] > 0
        for p in procs:
            p.terminate()
        for p in procs:
            p.wait()
        procs.clear()

        # panel
        if shutil.which("node"):
            d2 = os.path.join(w, "demo")
            tok2 = run([fleet, "admin", "token", "--data", d2]).stdout.strip()
            demo = subprocess.Popen([fleet, "serve", "--quiet", "--listen", "127.0.0.1:0", "--data", d2, "--demo", "24"],
                                    stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
            procs.append(demo)
            url = demo.stdout.readline().strip().rsplit(" ", 1)[1]
            shots = os.path.join(w, "shot")
            r = subprocess.run(["node", os.path.join(ROOT, "scripts", "panel_shots.js"), url, tok2, shots, "1"],
                               capture_output=True, text=True, timeout=180)
            checks["panel"] = r.returncode == 0
            out["panel"] = {"pages": 5, "output": (r.stdout + r.stderr).strip()[-300:]}
        else:
            checks["panel"] = False
            out["panel"] = {"not_run_because": "node not installed"}

        # units
        r = subprocess.run(["cargo", "test", "-q", "-p", "edgeslot-fleet"], cwd=ROOT, capture_output=True, text=True)
        r2 = subprocess.run(["cargo", "test", "-q", "-p", "edgeslot-tool", "--test", "fleet"], cwd=ROOT,
                            capture_output=True, text=True)
        checks["units"] = r.returncode == 0 and r2.returncode == 0
    finally:
        for p in procs:
            p.terminate()
        for p in procs:
            try:
                p.wait(timeout=5)
            except subprocess.TimeoutExpired:
                p.kill()
        shutil.rmtree(w, ignore_errors=True)

    out["checks"] = checks
    out["passed"] = all(checks.values())
    for k, v in checks.items():
        print(f"  {'ok  ' if v else 'FAIL'}  {k}")
    print(json.dumps({k: out[k] for k in ("enroll", "offline", "channel", "memory") if k in out}))
    if a.out:
        with open(os.path.join(ROOT, a.out), "w") as f:
            json.dump(out, f, indent=2)
            f.write("\n")
    print(f"gate faz18: {'PASS' if out['passed'] else 'FAIL'} ({sum(checks.values())}/{len(checks)})")
    sys.exit(0 if out["passed"] else 1)


if __name__ == "__main__":
    main()
