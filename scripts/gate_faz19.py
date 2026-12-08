#!/usr/bin/env python3
"""Phase 19 gate (faz-19/06): OTA and remote configuration end to end,
x86_64 container (D-049: no board).

Twenty simulated boards, each a real `edgeslotd run` (its plugin is the
static edgeslot-testee binary) and a real `edgeslot agent --fleet`, with
their own keys, caches and slot folders, report to one fleet server.

  enroll    the 20 boards enroll and run meter 1.0.0; two get
            ring=canary through the bulk API
  good      a rollout of meter 1.1.0 (canary 2, then 25/50/100 %) reaches
            every board wave by wave and is `done`; each board's edgeslotd
            runs 1.1.0 (time measured)
  bad       a rollout of meter 1.2.0, which crashes: edgeslotd on the
            canaries rolls it back on probation, the server halts the
            rollout and pins them back to 1.1.0; no other board ever
            installs 1.2.0 (time to halt measured)
  config    a signed config set reaches all 20 boards (agent writes it,
            edgeslotd restarts the plugin and copies it to the work
            folder); a new revision, then a rollback to revision 1, reach
            all 20 again
  audit     the CSV export holds every step: device.bulk, rollout.create,
            rollout.wave, rollout.done, rollout.halted, config.create,
            config.update, config.rollback
  panel     scripts/panel_shots.js against `serve --demo 24` (every page,
            rollouts and configuration included) without console errors
  units     cargo test -p edgeslot-fleet, the agent fleet test and the
            edgeslotd live update test

Usage: python3 scripts/gate_faz19.py [--out results/<date>-gate-faz19.json]
x86 numbers only; board: not measured.
"""
import argparse
import csv
import io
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
CANARY = (1, 2)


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

    def raw(self, method, path, body=None):
        h = {"Authorization": f"Bearer {self.token}"}
        data = None
        if body is not None:
            data = json.dumps(body).encode()
            h["Content-Type"] = "application/json"
        req = urllib.request.Request(self.base + path, data=data, method=method, headers=h)
        try:
            with urllib.request.urlopen(req, timeout=20) as r:
                return r.status, r.read()
        except urllib.error.HTTPError as e:
            return e.code, e.read()

    def call(self, method, path, body=None):
        s, text = self.raw(method, path, body)
        try:
            return s, json.loads(text) if text else None
        except ValueError:
            return s, None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    a = ap.parse_args()
    run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool", "-p", "edgeslot-fleet",
         "--bin", "edgeslotd", "--bin", "edgeslot-testee", "--bin", "edgeslot", "--bin", "edgeslot-fleet"], cwd=ROOT)
    bins = os.path.join(ROOT, "target", "release")
    es, testee, tool, fleet = (os.path.join(bins, b) for b in ("edgeslotd", "edgeslot-testee", "edgeslot", "edgeslot-fleet"))

    w = tempfile.mkdtemp(prefix="es-gate19-")
    # Plugins run as their own user: the folders on their way must be open.
    os.chmod(w, 0o755)
    procs, agents = [], {}
    checks, out = {}, {"machine": f"{platform.machine()} container (x86; board: not measured)"}
    try:
        # Signed repository: meter 1.0.0 (stable); 1.1.0 (good) and 1.2.0
        # (crashes) only on a channel no board follows: rollouts pin them.
        run([es, "keygen", "release"], cwd=w)
        trust = os.path.join(w, "trusted")
        os.makedirs(trust)
        shutil.copy(os.path.join(w, "release.pub"), trust)
        repo = os.path.join(w, "repo")
        for v, mode, ch in (("1.0.0", "sleep", "stable"), ("1.1.0", "sleep", "candidate"), ("1.2.0", "crash", "candidate")):
            src = os.path.join(w, f"meter-{v}")
            os.makedirs(src)
            shutil.copy(testee, os.path.join(src, "meter"))
            with open(os.path.join(src, "slot.toml"), "w") as f:
                f.write(f'name = "meter"\nversion = "{v}"\nexec = "meter"\nargs = ["{mode}"]\n'
                        '[health]\nstable_seconds = 4\n')
            run([es, "pack", src, "-o", src + ".slot", "--sign", "release.key"], cwd=w)
            run([tool, "repo", "add", repo, src + ".slot", "--sign", os.path.join(w, "release.key"), "--channel", ch])

        data = os.path.join(w, "fleet")
        token = run([fleet, "admin", "token", "--data", data, "--name", "gate"]).stdout.strip()
        srv = subprocess.Popen([fleet, "serve", "--quiet", "--listen", "127.0.0.1:0", "--data", data,
                                "--repo", repo, "--trust", trust, "--repo-every", "5"],
                               stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        procs.append(srv)
        base = srv.stdout.readline().strip().rsplit(" ", 1)[1]
        api = Api(base, token)
        s, t = api.call("POST", "/api/v1/enroll-tokens", {"name": "gate", "labels": {"site": "gate"}, "uses": N})
        enroll = t["token"]

        def gw(i, *p):
            return os.path.join(w, f"gw-{i:02}", *p)

        def start(i):
            os.makedirs(gw(i, "slots"), exist_ok=True)
            os.chmod(gw(i), 0o755)
            d = subprocess.Popen([es, "run", gw(i, "slots"), "--state-dir", gw(i, "state")],
                                 stdout=subprocess.DEVNULL, stderr=open(gw(i) + ".edgeslotd.log", "a"))
            ag = subprocess.Popen(
                [tool, "agent", "--every", str(EVERY), "--want", "meter", "--device", f"gw-{i:02}",
                 "--fleet", base, "--enroll-token", enroll, "--repo", repo, "--trust", trust,
                 "--cache", gw(i, "cache"), "--root", gw(i, "slots"), "--device-key", gw(i, "key", "device.key")],
                stdout=subprocess.DEVNULL, stderr=open(gw(i) + ".agent.log", "a"))
            agents[i] = ag
            procs.extend([d, ag])

        def running(i):
            try:
                v = os.path.basename(os.readlink(gw(i, "slots", "meter", "current")))
                with open(gw(i, "slots", "meter", "run.json")) as f:
                    r = json.load(f)
                return v if r.get("version") == v and r.get("state") == "running" else None
            except (OSError, ValueError):
                return None

        def devices():
            return api.call("GET", "/api/v1/devices")[1]["devices"]

        def rollout(rid):
            return api.call("GET", f"/api/v1/rollouts/{rid}")[1]

        # enroll
        t0 = time.monotonic()
        for i in range(1, N + 1):
            start(i)
        took = wait(lambda: all(running(i) == "1.0.0" for i in range(1, N + 1))
                    and len(devices()) == N and all(d["online"] and d["plugins"] == 1 for d in devices()), 120)
        ids = {d["name"]: d["id"] for d in devices()}
        s, b = api.call("POST", "/api/v1/devices/bulk",
                        {"selector": {"site": "gate"}, "labels": {"line": "a"}})
        for i in CANARY:
            api.call("PATCH", f"/api/v1/devices/{ids[f'gw-{i:02}']}",
                     {"labels": {"site": "gate", "line": "a", "ring": "canary"}})
        # The server must see 1.0.0 running everywhere before planning.
        seen = wait(lambda: all(d["status"]["plugins"][0]["version"] == "1.0.0" for d in
                                (api.call("GET", f"/api/v1/devices/{x}")[1] for x in ids.values())), 30)
        checks["enroll"] = took is not None and len(ids) == N and s == 200 and b["changed"] == N and seen is not None
        out["enroll"] = {"boards": len(ids), "all_running_1_0_0_s": took, "wall_s": round(time.monotonic() - t0, 2)}

        # good rollout
        body = {"package": "meter", "canary": 2, "steps": [25, 50, 100], "soak": 6, "max_failures": 1,
                "timeout": 120}
        t0 = time.monotonic()
        s, r = api.call("POST", "/api/v1/rollouts", body | {"version": "1.1.0"})
        good_id = r["id"] if s == 201 else None
        canaries = sorted(k for k, x in r["targets"].items() if x["wave"] == 0) if s == 201 else []
        done = wait(lambda: rollout(good_id)["state"] in ("done", "rolled_back"), 300, 1)
        g = rollout(good_id)
        everywhere = wait(lambda: all(running(i) == "1.1.0" for i in range(1, N + 1)), 30)
        checks["good"] = (done is not None and g["state"] == "done" and g["counts"].get("healthy") == N
                          and everywhere is not None
                          and canaries == sorted(ids[f"gw-{i:02}"] for i in CANARY))
        out["good"] = {"state": g["state"], "waves": g["waves"], "counts": g["counts"],
                       "done_after_s": done, "wall_s": round(time.monotonic() - t0, 2)}

        # bad rollout
        t0 = time.monotonic()
        s, r = api.call("POST", "/api/v1/rollouts", body | {"version": "1.2.0"})
        bad_id = r["id"] if s == 201 else None
        halted = wait(lambda: rollout(bad_id)["state"] != "running", 180, 1)
        b = rollout(bad_id)
        back = wait(lambda: all(running(i) == "1.1.0" for i in range(1, N + 1)), 60)
        touched = [i for i in range(1, N + 1) if os.path.isdir(gw(i, "slots", "meter", "1.2.0"))
                   or "meter 1.2.0" in open(gw(i) + ".agent.log").read()]
        rolled = [i for i in range(1, N + 1)
                  if "1.2.0 crashed" in open(gw(i) + ".edgeslotd.log").read()]
        pins = {n: d["pins"].get("meter") for n, d in ((d["name"], d) for d in devices())}
        checks["bad"] = (halted is not None and b["state"] == "rolled_back" and back is not None
                         and set(touched) <= set(CANARY) and len(rolled) >= 1 and set(rolled) <= set(CANARY)
                         and all(pins[f"gw-{i:02}"] == "1.1.0" for i in CANARY))
        out["bad"] = {"state": b["state"], "reason": b.get("reason"), "counts": b["counts"],
                      "halted_after_s": halted, "boards_that_installed_1_2_0": [f"gw-{i:02}" for i in touched],
                      "boards_whose_edgeslotd_rolled_back": [f"gw-{i:02}" for i in rolled],
                      "all_back_on_1_1_0_s": back, "wall_s": round(time.monotonic() - t0, 2)}

        # config
        def cfg_ok(cid, rev, text):
            v = api.call("GET", f"/api/v1/configs/{cid}")[1]
            states = [d for d in v["devices"] if d["state"] == "applied" and d["rev"] == rev]
            if len(states) != N:
                return False
            for i in range(1, N + 1):
                try:
                    with open(gw(i, "state", "meter", "work", "config", "meter.toml")) as f:
                        if f.read() != text:
                            return False
                except OSError:
                    return False
            return True

        c1, c2 = "rate = 5\nunit = \"kWh\"\n", "rate = 7\nunit = \"kWh\"\n"
        t0 = time.monotonic()
        s, c = api.call("POST", "/api/v1/configs", {"plugin": "meter", "file": "meter.toml",
                                                    "selector": {"site": "gate"}, "content": c1, "note": "gate"})
        cid = c["id"] if s == 201 else None
        r1 = wait(lambda: cfg_ok(cid, 1, c1), 60, 1)
        api.call("POST", f"/api/v1/configs/{cid}/revisions", {"content": c2})
        r2 = wait(lambda: cfg_ok(cid, 2, c2), 60, 1)
        s3, v3 = api.call("POST", f"/api/v1/configs/{cid}/rollback", {"rev": 1})
        r3 = wait(lambda: cfg_ok(cid, 3, c1), 60, 1)
        restarts = sum(open(gw(i) + ".edgeslotd.log").read().count("configuration changed, restarted")
                       for i in range(1, N + 1))
        checks["config"] = None not in (r1, r2, r3) and s3 == 200 and v3["rev"] == 3 and restarts >= 2 * N
        out["config"] = {"rev1_on_20_s": r1, "rev2_on_20_s": r2, "rollback_on_20_s": r3,
                         "plugin_restarts_for_config": restarts, "wall_s": round(time.monotonic() - t0, 2)}

        # audit
        s, text = api.raw("GET", "/api/v1/events?format=csv")
        rows = list(csv.DictReader(io.StringIO(text.decode())))
        kinds = {r["kind"] for r in rows}
        want = {"device.bulk", "rollout.create", "rollout.wave", "rollout.done", "rollout.halted",
                "rollout.device_failed", "config.create", "config.update", "config.rollback", "device.enroll"}
        checks["audit"] = s == 200 and want <= kinds
        out["audit"] = {"events_exported": len(rows), "missing": sorted(want - kinds)}

        for p in procs:
            p.terminate()
        for p in procs:
            p.wait()
        procs.clear()

        # panel
        if os.environ.get("GATE_QUICK"):
            pass
        elif shutil.which("node"):
            d2 = os.path.join(w, "demo")
            tok2 = run([fleet, "admin", "token", "--data", d2]).stdout.strip()
            demo = subprocess.Popen([fleet, "serve", "--quiet", "--listen", "127.0.0.1:0", "--data", d2, "--demo", "24"],
                                    stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
            procs.append(demo)
            url = demo.stdout.readline().strip().rsplit(" ", 1)[1]
            shots = os.path.join(w, "shot")
            r = subprocess.run(["node", os.path.join(ROOT, "scripts", "panel_shots.js"), url, tok2, shots, "1"],
                               capture_output=True, text=True, timeout=600)
            checks["panel"] = r.returncode == 0
            out["panel"] = {"pages": 15, "output": (r.stdout + r.stderr).strip()[-300:]}
        else:
            checks["panel"] = False
            out["panel"] = {"not_run_because": "node not installed"}

        # units
        if os.environ.get("GATE_QUICK"):
            raise SystemExit(print(json.dumps(out, indent=1), checks))
        r = subprocess.run(["cargo", "test", "-q", "-p", "edgeslot-fleet"], cwd=ROOT, capture_output=True, text=True)
        r2 = subprocess.run(["cargo", "test", "-q", "-p", "edgeslot-tool", "--test", "fleet"], cwd=ROOT,
                            capture_output=True, text=True)
        r3 = subprocess.run(["cargo", "test", "-q", "-p", "edgeslotd", "--test", "live_update"], cwd=ROOT,
                            capture_output=True, text=True)
        checks["units"] = r.returncode == 0 and r2.returncode == 0 and r3.returncode == 0
    finally:
        for p in procs:
            p.terminate()
        for p in procs:
            try:
                p.wait(timeout=5)
            except subprocess.TimeoutExpired:
                p.kill()
        if os.environ.get("GATE_KEEP"):
            print(f"kept: {w}")
        else:
            shutil.rmtree(w, ignore_errors=True)

    out["checks"] = checks
    out["passed"] = all(checks.values())
    for k, v in checks.items():
        print(f"  {'ok  ' if v else 'FAIL'}  {k}")
    print(json.dumps({k: out[k] for k in ("enroll", "good", "bad", "config", "audit") if k in out}))
    if a.out:
        with open(os.path.join(ROOT, a.out), "w") as f:
            json.dump(out, f, indent=2)
            f.write("\n")
    print(f"gate faz19: {'PASS' if out['passed'] else 'FAIL'} ({sum(checks.values())}/{len(checks)})")
    sys.exit(0 if out["passed"] else 1)


if __name__ == "__main__":
    main()
