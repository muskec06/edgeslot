#!/usr/bin/env python3
"""Phase 21 gate (faz-21/06): operations depth and scale, end to end,
x86_64 container (D-049: no board).

  metrics   `serve --demo 24`: a device's metrics cover a day (24 h view,
            300 s points) and the last hour (60 s points)
  restart   a real board (edgeslotd + agent): a restart asked in the API
            reaches the plugin, edgeslotd restarts it (another pid in
            run.json) and the action ends `done`
  alerts    a server with --public-url and one offline rule with three
            webhook targets (generic, `slack:`, `teams:`): the board's
            agent stops, each target gets its format with a link to the
            device; it comes back, the resolved message says so
  scale     scripts/fleet_scale.py with 5000 devices, 30 s heartbeats:
            p99 < 100 ms, no errors
  field     a second real board runs modbus-reader against modbus-sim
            with `[fleet] preview`: its values reach the device's
            `preview` through edgeslotd, the agent and the server (edgeslotd
            restarted once after the install: new topics)
  units     cargo test: edgeslot-fleet, the agent fleet tests, the
            modbus-reader plugin tests, edgeslotd live update
  size      edgeslot-fleet binary (x86_64 musl), panel assets (review)

Usage: python3 scripts/gate_faz21.py [--out results/<date>-gate-faz21.json] [--keep] [--quick]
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
PUBLIC = "https://fleet.example.com"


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
                text = r.read()
                s = r.status
        except urllib.error.HTTPError as e:
            text, s = e.read(), e.code
        try:
            return s, json.loads(text) if text else None
        except ValueError:
            return s, None


class Hooks(http.server.BaseHTTPRequestHandler):
    got = []

    def do_POST(self):
        n = int(self.headers.get("Content-Length") or 0)
        try:
            Hooks.got.append((self.path, json.loads(self.rfile.read(n))))
        except ValueError:
            pass
        self.send_response(204)
        self.end_headers()

    def log_message(self, *a):
        pass


def serve(fleet, args, procs):
    p = subprocess.Popen([fleet, "serve", "--quiet", "--listen", "127.0.0.1:0"] + args,
                         stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    procs.append(p)
    return p.stdout.readline().strip().rsplit(" ", 1)[1]


def token(fleet, data):
    out = run([fleet, "admin", "token", "--data", data, "--name", "gate"]).stdout
    return next(x for x in out.split() if x.startswith("esf_"))


def check_metrics(fleet, w, procs):
    data = os.path.join(w, "demo")
    tok = token(fleet, data)
    api = Api(serve(fleet, ["--data", data, "--demo", "24"], procs), tok)
    devs = [d for d in api.call("GET", "/api/v1/devices")[1]["devices"] if d["online"]]
    m = {"device": devs[0]["name"]}
    for span in ("24h", "1h"):
        s, v = api.call("GET", f"/api/v1/devices/{devs[0]['id']}/metrics?span={span}")
        pts = v["points"] if s == 200 else []
        m[span] = {"status": s, "step": v.get("step") if v else None, "points": len(pts),
                   "covers_h": round((pts[-1]["time"] - pts[0]["time"]) / 3600, 2) if pts else 0}
    m["list_has_trend"] = bool(devs[0].get("mem_trend"))
    ok = (m["24h"]["step"] == 300 and m["24h"]["covers_h"] >= 23 and m["24h"]["points"] >= 270
          and m["1h"]["step"] == 60 and m["1h"]["points"] >= 55 and m["list_has_trend"])
    return ok, m


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--keep", action="store_true", help="keep the work folder (debugging)")
    ap.add_argument("--quick", action="store_true", help="skip scale and units (debugging)")
    a = ap.parse_args()
    run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool", "-p", "edgeslot-fleet",
         "-p", "modbus-reader", "--bin", "edgeslotd", "--bin", "edgeslot-testee", "--bin", "edgeslot",
         "--bin", "edgeslot-fleet", "--bin", "modbus-reader", "--bin", "modbus-sim"], cwd=ROOT)
    bins = os.path.join(ROOT, "target", "release")
    es, testee, tool, fleet, reader, sim = (os.path.join(bins, b) for b in (
        "edgeslotd", "edgeslot-testee", "edgeslot", "edgeslot-fleet", "modbus-reader", "modbus-sim"))

    w = tempfile.mkdtemp(prefix="es-gate21-")
    os.chmod(w, 0o755)
    procs = []
    checks, out = {}, {"machine": f"{platform.machine()} container (x86; board: not measured)"}
    try:
        checks["metrics"], out["metrics"] = check_metrics(fleet, w, procs)

        # A Modbus simulator for the field board.
        simp = subprocess.Popen([sim, "tcp", "127.0.0.1:0"], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                                text=True)
        procs.append(simp)
        sim_addr = simp.stdout.readline().strip().rsplit(" ", 1)[1]

        # The boards' repository: meter is the testee, grid is modbus-reader
        # declaring a preview of two points.
        run([es, "keygen", "release"], cwd=w)
        btrust = os.path.join(w, "btrust")
        os.makedirs(btrust)
        shutil.copy(os.path.join(w, "release.pub"), btrust)
        brepo = os.path.join(w, "brepo")
        pkgs = {
            "meter": (testee, 'name = "meter"\nversion = "1.0.0"\nexec = "meter"\nargs = ["sleep"]\n'),
            "grid": (reader, 'name = "grid"\nversion = "1.0.0"\nexec = "grid"\n'
                     f'args = ["--tcp", "{sim_addr}", "--unit", "1", "--poll-ms", "500", "--topic", "grid/values",\n'
                     '  "--point", "energy_kwh:holding:10:u32:0.001", "--point", "power_kw:holding:7:i16:0.01"]\n'
                     f'[needs]\nconnect = ["{sim_addr}"]\n'
                     '[[publish]]\ntopic = "grid/values"\nrecord_size = 24\n'
                     '[[publish]]\ntopic = "grid/values/stats"\nrecord_size = 32\n'
                     '[fleet]\npreview = ["energy_kwh", "power_kw"]\n'),
        }
        for name, (exe, manifest) in pkgs.items():
            src = os.path.join(w, f"{name}-src")
            os.makedirs(src)
            shutil.copy(exe, os.path.join(src, name))
            with open(os.path.join(src, "slot.toml"), "w") as f:
                f.write(manifest)
            run([es, "pack", src, "-o", src + ".slot", "--sign", "release.key"], cwd=w)
            run([tool, "repo", "add", brepo, src + ".slot", "--sign", os.path.join(w, "release.key")])

        data = os.path.join(w, "fleet")
        admin = Api(serve(fleet, ["--data", data, "--public-url", PUBLIC + "/"], procs), token(fleet, data))
        base = admin.base
        enroll = admin.call("POST", "/api/v1/enroll-tokens", {"name": "gate", "labels": {"site": "gate"}, "uses": 5})[1]["token"]

        def gw(i, *p):
            return os.path.join(w, f"gw-{i}", *p)

        agents = {}
        want = {1: "meter", 2: "grid"}

        def agent(i):
            agents[i] = subprocess.Popen(
                [tool, "agent", "--every", str(EVERY), "--want", want[i], "--device", f"gw-{i}",
                 "--fleet", base, "--enroll-token", enroll, "--repo", brepo, "--trust", btrust,
                 "--cache", gw(i, "cache"), "--root", gw(i, "slots"), "--device-key", gw(i, "key", "device.key"),
                 "--state-dir", gw(i, "state")],
                stdout=subprocess.DEVNULL, stderr=open(gw(i) + ".agent.log", "a"))
            procs.append(agents[i])

        daemons = {}

        def edgeslotd(i):
            daemons[i] = subprocess.Popen([es, "run", gw(i, "slots"), "--state-dir", gw(i, "state")],
                                          stdout=subprocess.DEVNULL, stderr=open(gw(i) + ".edgeslotd.log", "a"))
            procs.append(daemons[i])

        for i in (1, 2):
            os.makedirs(gw(i, "slots"), exist_ok=True)
            os.chmod(gw(i), 0o755)
            edgeslotd(i)
            agent(i)
        # A plugin with new topics takes an edgeslotd restart (the bus is
        # made at start): as an operator would after the first install.
        out["grid_installed_after_s"] = wait(lambda: os.path.exists(gw(2, "slots", "grid", "current")), 60)
        daemons[2].terminate()
        daemons[2].wait()
        edgeslotd(2)

        def devices():
            return admin.call("GET", "/api/v1/devices")[1]["devices"]

        def run_json(i, name):
            try:
                with open(gw(i, "slots", name, "run.json")) as f:
                    return json.load(f)
            except (OSError, ValueError):
                return {}

        up = wait(lambda: len(devices()) == 2 and all(d["online"] and d["plugins"] == 1 for d in devices())
                  and run_json(1, "meter").get("state") == "running", 120)
        ids = {d["name"]: d["id"] for d in devices()}
        out["boards_up_s"] = up

        # restart on the real board
        rs = {}
        pid0 = run_json(1, "meter").get("pid")
        t0 = time.monotonic()
        s, act = admin.call("POST", f"/api/v1/devices/{ids['gw-1']}/actions",
                            {"action": "restart-plugin", "plugin": "meter"})
        rs["request"] = s

        def done():
            v = admin.call("GET", f"/api/v1/devices/{ids['gw-1']}/actions")[1]
            a0 = next((x for x in v["actions"] if x["id"] == act["id"]), {})
            rs["state"], rs["result"] = a0.get("state"), a0.get("result")
            return rs["state"] in ("done", "failed")

        rs["done_after_s"] = wait(done, 60)
        pid1 = run_json(1, "meter").get("pid")
        rs["pids"] = [pid0, pid1]
        rs["wall_s"] = round(time.monotonic() - t0, 2)
        rs["edgeslotd_logged"] = "restart requested" in open(gw(1, "state", "meter", "plugin.log"),
                                                              errors="replace").read() if os.path.exists(
            gw(1, "state", "meter", "plugin.log")) else None
        alive = False
        try:
            os.kill(pid1, 0)
            alive = True
        except (OSError, TypeError):
            pass
        rs["new_pid_alive"] = alive
        checks["restart"] = (s == 201 and rs["state"] == "done" and pid0 and pid1 and pid0 != pid1 and alive)
        out["restart"] = rs

        # field data: modbus-sim → modbus-reader → edgeslotd → agent → server
        fd = {}

        def preview():
            d = admin.call("GET", f"/api/v1/devices/{ids['gw-2']}")[1] or {}
            fd["preview"] = d.get("preview")
            v = ((d.get("preview") or {}).get("grid") or {}).get("values") or {}
            return all(isinstance(v.get(k), (int, float)) for k in ("energy_kwh", "power_kw"))

        fd["arrived_after_s"] = wait(preview, 90, 1)
        t = ((fd.get("preview") or {}).get("grid") or {}).get("time", 0)
        fd["age_s"] = int(time.time()) - t if t else None
        fd["file"] = os.path.exists(gw(2, "state", "grid", "work", ".edgeslot-preview.json"))
        checks["field"] = fd["arrived_after_s"] is not None and fd["file"] and fd["age_s"] is not None and fd["age_s"] < 60
        out["field"] = fd

        # alerts: three formats, links, resolved wording
        hook = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Hooks)
        threading.Thread(target=hook.serve_forever, daemon=True).start()
        h = f"http://127.0.0.1:{hook.server_address[1]}"
        s, rule = admin.call("POST", "/api/v1/alert-rules", {
            "name": "Gate offline", "kind": "device.offline", "minutes": 0,
            "targets": [h + "/generic", "slack:" + h + "/slack", "teams:" + h + "/teams"]})
        al = {"rule": s}
        link = f"{PUBLIC}/#/devices/{ids['gw-1']}"
        t0 = time.monotonic()
        agents[1].terminate()
        agents[1].wait()

        def got(path, pred):
            return [b for p, b in Hooks.got if p == path and pred(b)]

        def opened():
            return (got("/generic", lambda b: b.get("state") == "open")
                    and got("/slack", lambda b: "FIRING" in b.get("text", ""))
                    and got("/teams", lambda b: "attachments" in b))

        al["firing_after_s"] = wait(opened, 60)
        g = (got("/generic", lambda b: b.get("state") == "open") or [{}])[0]
        sl = (got("/slack", lambda b: True) or [{}])[0]
        tm = (got("/teams", lambda b: True) or [{}])[0]
        card = ((tm.get("attachments") or [{}])[0])
        content = card.get("content") or {}
        al["generic"] = {"url": g.get("url"), "message": g.get("message")}
        al["slack_text"] = sl.get("text")
        al["teams"] = {"contentType": card.get("contentType"), "type": content.get("type"),
                       "open_url": ((content.get("actions") or [{}])[0]).get("url")}
        fmt_ok = (g.get("url") == link and bool(g.get("message"))
                  and f"<{link}|Open in Edgeslot>" in (sl.get("text") or "")
                  and card.get("contentType") == "application/vnd.microsoft.card.adaptive"
                  and content.get("type") == "AdaptiveCard" and al["teams"]["open_url"] == link)
        agent(1)

        def resolved():
            return (got("/generic", lambda b: b.get("state") == "resolved")
                    and got("/slack", lambda b: "RESOLVED" in b.get("text", ""))
                    and got("/teams", lambda b: "RESOLVED" in json.dumps(b)))

        al["resolved_after_s"] = wait(resolved, 240, 2)
        r = (got("/generic", lambda b: b.get("state") == "resolved") or [{}])[0]
        al["resolved_message"] = r.get("message")
        al["wall_s"] = round(time.monotonic() - t0, 2)
        checks["alerts"] = (s == 201 and al["firing_after_s"] is not None and fmt_ok
                            and al["resolved_after_s"] is not None and "back online" in (r.get("message") or ""))
        out["alerts"] = al
    finally:
        for p in procs:
            if p.poll() is None:
                p.terminate()
        for p in procs:
            try:
                p.wait(timeout=10)
            except subprocess.TimeoutExpired:
                p.kill()

    if a.quick:
        print(json.dumps(out, indent=2), "\nwork:", w)
        sys.exit(0)
    # scale (nothing else running)
    p = subprocess.run([sys.executable, os.path.join(ROOT, "scripts", "fleet_scale.py"), "--devices", "5000",
                        "--seconds", "60"], cwd=ROOT, capture_output=True, text=True)
    sc = {"rc": p.returncode}
    try:
        res = json.loads(p.stdout)
        r0 = res["runs"][0]
        sc.update({"devices": r0["devices"], "latency_ms": r0["latency_ms"], "errors": r0["errors"],
                   "server": r0["server"], "panel_ms": r0["panel_ms"], "machine": res["machine"]})
        checks["scale"] = p.returncode == 0 and r0["latency_ms"]["p99"] < 100 and not r0["errors"]
    except (ValueError, KeyError, IndexError):
        sc["stderr"] = p.stderr[-500:]
        checks["scale"] = False
    out["scale"] = sc

    # units
    t = {}
    for name, cmd in (("fleet", ["cargo", "test", "-q", "-p", "edgeslot-fleet"]),
                      ("agent", ["cargo", "test", "-q", "-p", "edgeslot-tool", "--test", "fleet"]),
                      ("modbus_plugin", ["cargo", "test", "-q", "-p", "modbus-reader", "--test", "plugin"]),
                      ("live_update", ["cargo", "test", "-q", "-p", "edgeslotd", "--test", "live_update"])):
        p = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True)
        t[name] = p.returncode == 0
    checks["units"] = all(t.values())
    out["units"] = t

    # size
    musl = os.path.join(ROOT, "target", "x86_64-unknown-linux-musl", "release", "edgeslot-fleet")
    run(["cargo", "build", "-q", "--release", "-p", "edgeslot-fleet", "--target", "x86_64-unknown-linux-musl"], cwd=ROOT)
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
    if not a.keep:
        shutil.rmtree(w, ignore_errors=True)
    sys.exit(0 if all(checks.values()) else 1)


if __name__ == "__main__":
    main()
