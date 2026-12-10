#!/usr/bin/env python3
"""Phase 20 gate (faz-20/06): product features end to end, x86_64
container (D-049: no board).

  roles     admin makes a viewer and an operator user; they sign in with
            a password; the viewer reads but cannot change anything (403,
            webhook URLs masked), the operator cannot manage users;
            refusals are audited (access.denied)
  alert     two real boards (edgeslotd + agent); an offline rule posts to
            a local webhook receiver: one board's agent stops, the alert
            opens (FIRING delivered), the agent comes back, the alert
            closes (RESOLVED delivered)
  logs      a live log watch on a board's plugin returns lines that the
            real edgeslotd wrote to plugin.log
  install   a clean Alpine container (podman) runs the one-line install
            from the fleet server (`/install.sh --fleet ... --enroll-token`)
            and enrolls; the device is listed with its name and arch
  demo      `serve --demo 48 --story` recorded by scripts/demo_video.js:
            all eight chapters, no console errors, the last-24-hours
            summary shows the story's rollback and configuration rollback
  units     cargo test -p edgeslot-fleet and the agent fleet tests
  size      edgeslot-fleet binary size (x86_64 musl) and the panel assets
            it embeds (review only, not a pass/fail limit)

Usage: python3 scripts/gate_faz20.py [--out results/<date>-gate-faz20.json]
x86 numbers only; board: not measured.
"""
import argparse
import http.server
import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
EVERY = 2
IMAGE = "mirror.gcr.io/library/alpine:3.20"


def run(cmd, **kw):
    return subprocess.run(cmd, check=True, capture_output=True, text=True, **kw)


def wait(pred, timeout, step=0.5):
    t0 = time.monotonic()
    while time.monotonic() - t0 < timeout:
        if pred():
            return round(time.monotonic() - t0, 2)
        time.sleep(step)
    return None


class Api:
    def __init__(self, base, token=None, cookie=None):
        self.base, self.token, self.cookie = base, token, cookie

    def raw(self, method, path, body=None):
        h = {}
        if self.token:
            h["Authorization"] = f"Bearer {self.token}"
        if self.cookie:
            # As the panel: a session cookie needs the anti-CSRF header.
            h["Cookie"] = self.cookie
            h["X-Edgeslot-Panel"] = "1"
        data = None
        if body is not None:
            data = json.dumps(body).encode()
            h["Content-Type"] = "application/json"
        req = urllib.request.Request(self.base + path, data=data, method=method, headers=h)
        try:
            with urllib.request.urlopen(req, timeout=20) as r:
                return r.status, r.read(), r.headers
        except urllib.error.HTTPError as e:
            return e.code, e.read(), e.headers

    def call(self, method, path, body=None):
        s, text, _ = self.raw(method, path, body)
        try:
            return s, json.loads(text) if text else None
        except ValueError:
            return s, None

    def login(self, user, password):
        s, _, headers = Api(self.base).raw("POST", "/api/v1/session", {"user": user, "password": password})
        cookie = (headers.get("Set-Cookie") or "").split(";")[0]
        return s, Api(self.base, cookie=cookie)


class Hooks(http.server.BaseHTTPRequestHandler):
    got = []

    def do_POST(self):
        n = int(self.headers.get("Content-Length") or 0)
        try:
            Hooks.got.append(json.loads(self.rfile.read(n)))
        except ValueError:
            pass
        self.send_response(204)
        self.end_headers()

    def log_message(self, *a):
        pass


def serve(fleet, args, procs):
    p = subprocess.Popen([fleet, "serve", "--quiet", "--listen", "127.0.0.1:0", "--allow-local-webhooks"] + args,
                         stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    procs.append(p)
    return p.stdout.readline().strip().rsplit(" ", 1)[1]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    a = ap.parse_args()
    run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool", "-p", "edgeslot-fleet",
         "--bin", "edgeslotd", "--bin", "edgeslot-testee", "--bin", "edgeslot", "--bin", "edgeslot-fleet"], cwd=ROOT)
    bins = os.path.join(ROOT, "target", "release")
    es, testee, tool, fleet = (os.path.join(bins, b) for b in ("edgeslotd", "edgeslot-testee", "edgeslot", "edgeslot-fleet"))

    w = tempfile.mkdtemp(prefix="es-gate20-")
    os.chmod(w, 0o755)
    procs = []
    checks, out = {}, {"machine": f"{platform.machine()} container (x86; board: not measured)"}
    try:
        # The demo story takes six minutes: it records while the rest runs.
        demo_data = os.path.join(w, "demo")
        demo_tok = run([fleet, "admin", "token", "--data", demo_data]).stdout
        demo_tok = next(x for x in demo_tok.split() if x.startswith("esf_"))
        demo_url = serve(fleet, ["--data", demo_data, "--demo", "48", "--story"], procs)
        video_dir = os.path.join(w, "video")
        video = subprocess.Popen(["node", os.path.join(ROOT, "scripts", "demo_video.js"), demo_url, demo_tok, video_dir],
                                 stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        procs.append(video)

        # Release files for the installer (musl x86_64, throwaway key) and a
        # repository with the release's meter, signed by its own key.
        os.makedirs(os.path.join(w, "trusted"))
        run([es, "keygen", os.path.join(w, "trusted", "ci")])
        dist = os.path.join(w, "dist")
        run(["bash", "scripts/release.sh", "--key", os.path.join(w, "trusted", "ci.key"), "--out", dist,
             "--targets", "x86_64-unknown-linux-musl"], cwd=ROOT)
        run([es, "keygen", "repokey"], cwd=w)
        repo = os.path.join(w, "repo")
        meters = [os.path.join(dist, f) for f in os.listdir(dist) if f.startswith("meter-") and f.endswith(".slot")]
        run([tool, "repo", "add", repo] + meters + ["--sign", os.path.join(w, "repokey.key")])
        fleet_trust = os.path.join(w, "fleet-trust")
        os.makedirs(fleet_trust)
        shutil.copy(os.path.join(w, "repokey.pub"), fleet_trust)

        # The boards' own repository: meter is the testee, which prints a
        # line when it starts (the live log's source).
        run([es, "keygen", "release"], cwd=w)
        btrust = os.path.join(w, "btrust")
        os.makedirs(btrust)
        shutil.copy(os.path.join(w, "release.pub"), btrust)
        brepo = os.path.join(w, "brepo")
        src = os.path.join(w, "meter-src")
        os.makedirs(src)
        shutil.copy(testee, os.path.join(src, "meter"))
        with open(os.path.join(src, "slot.toml"), "w") as f:
            f.write('name = "meter"\nversion = "1.0.0"\nexec = "meter"\nargs = ["sleep"]\n')
        run([es, "pack", src, "-o", src + ".slot", "--sign", "release.key"], cwd=w)
        run([tool, "repo", "add", brepo, src + ".slot", "--sign", os.path.join(w, "release.key")])

        data = os.path.join(w, "fleet")
        token = run([fleet, "admin", "token", "--data", data, "--name", "gate"]).stdout
        token = next(x for x in token.split() if x.startswith("esf_"))
        base = serve(fleet, ["--data", data, "--dist", dist, "--repo", repo, "--trust", fleet_trust], procs)
        admin = Api(base, token)
        s, t = admin.call("POST", "/api/v1/enroll-tokens", {"name": "gate", "labels": {"site": "gate"}, "uses": 5})
        enroll = t["token"]

        # roles
        r = {}
        for name, role in (("vera", "viewer"), ("omer", "operator")):
            s, _ = admin.call("POST", "/api/v1/users", {"name": name, "role": role, "password": f"gate-{name}-pass1"})
            r[f"create_{role}"] = s
        s1, viewer = admin.login("vera", "gate-vera-pass1")
        s2, op = admin.login("omer", "gate-omer-pass1")
        s3, _ = admin.login("vera", "wrong-password")
        r["login"] = [s1, s2, s3]
        r["viewer_reads"] = viewer.call("GET", "/api/v1/devices")[0]
        r["viewer_rollout"] = viewer.call("POST", "/api/v1/rollouts", {"package": "meter", "version": "1.0.0"})[0]
        r["viewer_enroll_token"] = viewer.call("POST", "/api/v1/enroll-tokens", {"name": "x"})[0]
        r["viewer_users"] = viewer.call("GET", "/api/v1/users")[0]
        r["operator_users"] = op.call("POST", "/api/v1/users", {"name": "x", "role": "admin", "password": "aaaaaaaaaa"})[0]

        # alert rule (operator) with a local webhook receiver
        hook = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Hooks)
        threading.Thread(target=hook.serve_forever, daemon=True).start()
        hook_url = f"http://127.0.0.1:{hook.server_address[1]}/hook"
        s, rule = op.call("POST", "/api/v1/alert-rules", {"name": "Gate offline", "kind": "device.offline",
                                                           "minutes": 0, "targets": [hook_url]})
        r["operator_rule"] = s
        vr = viewer.call("GET", "/api/v1/alert-rules")[1]
        r["viewer_sees_masked_url"] = hook_url not in json.dumps(vr)
        denied = [e for e in admin.call("GET", "/api/v1/events?limit=200")[1]["events"] if e["kind"] == "access.denied"]
        r["access_denied_events"] = len(denied)
        checks["roles"] = (r["create_viewer"] == 201 and r["create_operator"] == 201 and r["login"] == [200, 200, 401]
                           and r["viewer_reads"] == 200 and r["viewer_rollout"] == 403
                           and r["viewer_enroll_token"] == 403 and r["viewer_users"] == 403
                           and r["operator_users"] == 403 and r["operator_rule"] == 201
                           and r["viewer_sees_masked_url"] and len(denied) >= 4)
        out["roles"] = r

        # two real boards
        def gw(i, *p):
            return os.path.join(w, f"gw-{i}", *p)

        agents = {}

        def agent(i):
            agents[i] = subprocess.Popen(
                [tool, "agent", "--every", str(EVERY), "--want", "meter", "--device", f"gw-{i}",
                 "--fleet", base, "--enroll-token", enroll, "--repo", brepo, "--trust", btrust,
                 "--cache", gw(i, "cache"), "--root", gw(i, "slots"), "--device-key", gw(i, "key", "device.key"),
                 "--state-dir", gw(i, "state")],
                stdout=subprocess.DEVNULL, stderr=open(gw(i) + ".agent.log", "a"))
            procs.append(agents[i])

        for i in (1, 2):
            os.makedirs(gw(i, "slots"), exist_ok=True)
            os.chmod(gw(i), 0o755)
            procs.append(subprocess.Popen([es, "run", gw(i, "slots"), "--state-dir", gw(i, "state")],
                                          stdout=subprocess.DEVNULL, stderr=open(gw(i) + ".edgeslotd.log", "a")))
            agent(i)

        def devices():
            return admin.call("GET", "/api/v1/devices")[1]["devices"]

        up = wait(lambda: len(devices()) == 2 and all(d["online"] and d["plugins"] == 1 for d in devices()), 90)
        ids = {d["name"]: d["id"] for d in devices()}

        # logs: a watch on gw-1's meter; the line comes from edgeslotd's plugin.log
        logs = {"boards_up_s": up}
        lines = []

        def got_line():
            s, v = op.call("POST", f"/api/v1/devices/{ids['gw-1']}/logs", {"plugin": "meter"})
            lines[:] = [x[1] for x in (v or {}).get("lines", [])]
            logs["state"] = (v or {}).get("state")
            return any("testee up: sleep" in x for x in lines)

        logs["arrived_after_s"] = wait(got_line, 30, 1)
        plog = gw(1, "state", "meter", "plugin.log")
        logs["plugin_log_exists"] = os.path.exists(plog)
        logs["lines"] = lines[-3:]
        logs["viewer_watch"] = viewer.call("POST", f"/api/v1/devices/{ids['gw-1']}/logs", {"plugin": "meter"})[0]
        checks["logs"] = (up is not None and logs["arrived_after_s"] is not None and logs["plugin_log_exists"]
                          and logs["state"] == "live" and logs["viewer_watch"] == 403)
        out["logs"] = logs

        # alert: gw-2's agent stops, then comes back
        al = {}
        t0 = time.monotonic()
        agents[2].terminate()
        agents[2].wait()

        def fired(state):
            return any(h.get("state") == state and h["alert"].get("device") == ids["gw-2"] for h in Hooks.got)

        al["firing_after_s"] = wait(lambda: fired("open"), 60)
        agent(2)
        al["resolved_after_s"] = wait(lambda: fired("resolved"), 240, 2)
        al["wall_s"] = round(time.monotonic() - t0, 2)
        al["deliveries"] = [h["text"] for h in Hooks.got]
        closed = [x for x in admin.call("GET", "/api/v1/alerts")[1].get("closed", []) if x["device"] == ids["gw-2"]]
        al["closed_in_panel"] = len(closed)
        sent = [e for e in admin.call("GET", "/api/v1/events?limit=500")[1]["events"] if e["kind"] == "alert.sent"]
        al["alert_sent_events"] = len(sent)
        checks["alert"] = (al["firing_after_s"] is not None and al["resolved_after_s"] is not None
                           and al["closed_in_panel"] >= 1 and len(sent) >= 2)
        out["alert"] = al

        # install in a clean container
        ins = {}
        t0 = time.monotonic()
        cmd = (f"wget -qO- {base}/install.sh | sh -s -- --fleet {base} --enroll-token {enroll}"
               " --name ctr-01 --want meter")
        p = subprocess.run(["podman", "run", "--rm", "--network", "host", "-v", f"{w}:{w}:ro", IMAGE, "sh", "-c", cmd],
                           capture_output=True, text=True, timeout=300)
        ins["rc"] = p.returncode
        ins["wall_s"] = round(time.monotonic() - t0, 2)
        log = p.stdout + p.stderr
        ins["log_tail"] = log.strip().splitlines()[-4:]
        ctr = [d for d in devices() if d["name"] == "ctr-01"]
        ins["listed"] = bool(ctr)
        ins["arch"] = ctr[0]["arch"] if ctr else None
        checks["install"] = p.returncode == 0 and "enrolled as device" in log and bool(ctr) and ins["arch"] == "x86_64"
        out["install"] = ins

        # demo story
        try:
            vout, _ = video.communicate(timeout=600)
        except subprocess.TimeoutExpired:
            video.kill()
            vout = "timeout"
        demo_api = Api(demo_url, demo_tok)
        story = demo_api.call("GET", "/api/v1/info")[1].get("story") or {}
        day = demo_api.call("GET", "/api/v1/summary")[1].get("last_24h") or {}
        dm = {"rc": video.returncode, "output": vout.strip().splitlines()[-3:], "chapter": story.get("chapter"),
              "last_24h": day, "stills": sorted(f for f in os.listdir(video_dir) if f.endswith(".png"))
              if os.path.isdir(video_dir) else []}
        checks["demo"] = (video.returncode == 0 and story.get("chapter") == 8 and day.get("rolled_back", 0) >= 1
                          and day.get("config_rollbacks", 0) >= 1 and day.get("completed", 0) >= 1
                          and os.path.exists(os.path.join(video_dir, "story.webm")))
        out["demo"] = dm
    finally:
        for p in procs:
            if p.poll() is None:
                p.terminate()
        for p in procs:
            try:
                p.wait(timeout=10)
            except subprocess.TimeoutExpired:
                p.kill()

    # units
    t = {}
    for name, cmd in (("fleet", ["cargo", "test", "-q", "-p", "edgeslot-fleet"]),
                      ("agent", ["cargo", "test", "-q", "-p", "edgeslot-tool", "--test", "fleet"])):
        p = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True)
        t[name] = p.returncode == 0
    checks["units"] = all(t.values())
    out["units"] = t

    # size
    musl = os.path.join(ROOT, "target", "x86_64-unknown-linux-musl", "release", "edgeslot-fleet")
    run(["cargo", "build", "-q", "--release", "-p", "edgeslot-fleet", "--target", "x86_64-unknown-linux-musl"], cwd=ROOT)
    web = os.path.join(ROOT, "crates", "edgeslot-fleet", "web")
    out["size"] = {"edgeslot_fleet_x86_64_musl_bytes": os.path.getsize(musl),
                   "panel_assets_bytes": sum(os.path.getsize(os.path.join(web, f)) for f in os.listdir(web)),
                   "install_sh_bytes": os.path.getsize(os.path.join(ROOT, "scripts", "install.sh"))}

    out["checks"] = checks
    out["pass"] = sum(checks.values())
    out["total"] = len(checks)
    text = json.dumps(out, indent=2)
    print(text)
    if a.out:
        with open(a.out, "w") as f:
            f.write(text + "\n")
    try:
        shutil.rmtree(w)
    except OSError:
        pass
    sys.exit(0 if all(checks.values()) else 1)


if __name__ == "__main__":
    main()
