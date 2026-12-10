#!/usr/bin/env python3
"""Phase 22 gate (faz-22/08): the instant channel, live topics, a large
fleet, field history, backups and the security fixes, end to end,
x86_64 container (D-049: no board).

  instant   a real board (edgeslotd + agent) with a 300 s heartbeat: a
            restart asked in the API is done, with a new pid in run.json,
            in < 5 s (the agent waits at the server, faz-22/01)
  live      a second board's edgeslotd runs before its plugin with new
            topics is installed; the plugin runs and edgeslotd keeps its
            pid (faz-22/02)
  history   that plugin reads modbus-sim; its `[fleet] preview` numbers
            reach the server and have a history (faz-22/04)
  backup    `admin backup --url` from the running server, `admin restore`
            into a new folder, a server on it on the same address: the
            board reports to it without enrolling again (faz-22/05)
  slowloris 50 clients sending one header byte every 3 s at a server
            with 2 workers: a normal request still answers in < 1 s
            (faz-22/07)
  scale     scripts/fleet_scale.py, 10 000 devices, 1000 waiting at the
            server, 8 preview numbers each, the panel open: heartbeat
            p99 < 20 ms, panel < 200 KB per 5 s round, no errors
            (faz-22/03)
  security  panel XSS check (when Playwright is here) and the regression
            tests of the audit findings (faz-22/06, faz-22/07)
  units     cargo test: edgeslot-fleet, edgeslotd, the agent fleet tests
  size      edgeslot-fleet binary (x86_64 musl), panel assets (review)

Usage: python3 scripts/gate_faz22.py [--out results/<date>-gate-faz22.json] [--keep] [--quick]
x86 numbers only; board: not measured.
"""
import argparse
import json
import os
import platform
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gate_faz21 import Api, run, token, wait  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def free_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    return port


def serve(fleet, listen, args, procs):
    p = subprocess.Popen([fleet, "serve", "--quiet", "--listen", listen] + args,
                         stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    procs.append(p)
    return p, p.stdout.readline().strip().rsplit(" ", 1)[1]


def stop(p):
    p.terminate()
    try:
        p.wait(timeout=10)
    except subprocess.TimeoutExpired:
        p.kill()
        p.wait()


def slowloris(fleet, w, procs):
    data = os.path.join(w, "slow")
    tok = token(fleet, data)
    _, base = serve(fleet, "127.0.0.1:0", ["--data", data, "--workers", "2"], procs)
    host, port = base.split("//")[1].split(":")
    end = time.monotonic() + 12
    held = []

    def slow():
        try:
            s = socket.create_connection((host, int(port)))
            s.sendall(b"GET / HTTP/1.1\r\n")
            held.append(s)
            while time.monotonic() < end:
                s.sendall(b"X")
                time.sleep(3)
        except OSError:
            pass

    ts = [threading.Thread(target=slow, daemon=True) for _ in range(50)]
    for t in ts:
        t.start()
    time.sleep(2)
    r = {"slow_clients": len(held), "workers": 2}
    t0 = time.monotonic()
    s, v = Api(base, tok).call("GET", "/api/v1/summary")
    r["normal_request_s"] = round(time.monotonic() - t0, 3)
    r["status"] = s
    for t in ts:
        t.join()
    return s == 200 and r["slow_clients"] == 50 and r["normal_request_s"] < 1, r


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--keep", action="store_true", help="keep the work folder (debugging)")
    ap.add_argument("--quick", action="store_true", help="skip scale, security and units (debugging)")
    a = ap.parse_args()
    run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool", "-p", "edgeslot-fleet",
         "-p", "modbus-reader", "--bin", "edgeslotd", "--bin", "edgeslot-testee", "--bin", "edgeslot",
         "--bin", "edgeslot-fleet", "--bin", "modbus-reader", "--bin", "modbus-sim"], cwd=ROOT)
    bins = os.path.join(ROOT, "target", "release")
    es, testee, tool, fleet, reader, sim = (os.path.join(bins, b) for b in (
        "edgeslotd", "edgeslot-testee", "edgeslot", "edgeslot-fleet", "modbus-reader", "modbus-sim"))

    w = tempfile.mkdtemp(prefix="es-gate22-")
    os.chmod(w, 0o755)
    procs = []
    checks, out = {}, {"machine": f"{platform.machine()} container (x86; board: not measured)"}
    try:
        simp = subprocess.Popen([sim, "tcp", "127.0.0.1:0"], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                                text=True)
        procs.append(simp)
        sim_addr = simp.stdout.readline().strip().rsplit(" ", 1)[1]

        # The boards' repository: meter is the testee, grid is modbus-reader
        # with two topics of its own and a preview of two points.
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
        tok = token(fleet, data)
        listen = f"127.0.0.1:{free_port()}"
        server, base = serve(fleet, listen, ["--data", data], procs)
        admin = Api(base, tok)
        enroll = admin.call("POST", "/api/v1/enroll-tokens", {"name": "gate", "labels": {"site": "gate"}, "uses": 5})[1]["token"]

        def gw(i, *p):
            return os.path.join(w, f"gw-{i}", *p)

        # gw-1: a 300 s heartbeat (the instant channel); gw-2: 5 s, so it
        # finds the restored server soon after the backup check.
        want, every = {1: "meter", 2: "grid"}, {1: 300, 2: 5}
        daemons = {}
        for i in (1, 2):
            os.makedirs(gw(i, "slots"), exist_ok=True)
            os.chmod(gw(i), 0o755)
            daemons[i] = subprocess.Popen([es, "run", gw(i, "slots"), "--state-dir", gw(i, "state")],
                                          stdout=subprocess.DEVNULL, stderr=open(gw(i) + ".edgeslotd.log", "a"))
            procs.append(daemons[i])
        time.sleep(1)
        for i in (1, 2):
            procs.append(subprocess.Popen(
                [tool, "agent", "--every", str(every[i]), "--want", want[i], "--device", f"gw-{i}",
                 "--fleet", base, "--enroll-token", enroll, "--repo", brepo, "--trust", btrust,
                 "--cache", gw(i, "cache"), "--root", gw(i, "slots"), "--device-key", gw(i, "key", "device.key"),
                 "--state-dir", gw(i, "state")],
                stdout=subprocess.DEVNULL, stderr=open(gw(i) + ".agent.log", "a")))

        def devices():
            return admin.call("GET", "/api/v1/devices")[1]["devices"]

        def run_json(i, name):
            try:
                with open(gw(i, "slots", name, "run.json")) as f:
                    return json.load(f)
            except (OSError, ValueError):
                return {}

        up = wait(lambda: len(devices()) == 2 and all(d["online"] and d["plugins"] == 1 for d in devices())
                  and run_json(1, "meter").get("state") == "running"
                  and run_json(2, "grid").get("state") == "running", 120)
        ids = {d["name"]: d["id"] for d in devices()}
        out["boards_up_s"] = up

        # live: grid's topics came after edgeslotd started
        lv = {"edgeslotd_pid": daemons[2].pid, "edgeslotd_alive": daemons[2].poll() is None,
              "grid": run_json(2, "grid").get("state")}
        checks["live"] = up is not None and lv["edgeslotd_alive"] and lv["grid"] == "running"
        out["live"] = lv

        # instant: restart on the 300 s board; wait for it to sit at the server
        time.sleep(8)
        rs = {"every_s": 300}
        pid0 = run_json(1, "meter").get("pid")
        t0 = time.monotonic()
        s, act = admin.call("POST", f"/api/v1/devices/{ids['gw-1']}/actions",
                            {"action": "restart-plugin", "plugin": "meter"})
        rs["request"] = s

        def done():
            v = admin.call("GET", f"/api/v1/devices/{ids['gw-1']}/actions")[1]
            a0 = next((x for x in v["actions"] if x["id"] == act["id"]), {})
            rs["state"] = a0.get("state")
            return rs["state"] in ("done", "failed") and run_json(1, "meter").get("pid") not in (None, pid0)

        rs["done_after_s"] = wait(done, 60, 0.1)
        pid1 = run_json(1, "meter").get("pid")
        rs["pids"] = [pid0, pid1]
        checks["instant"] = (s == 201 and rs["state"] == "done" and rs["done_after_s"] is not None
                             and rs["done_after_s"] < 5)
        out["instant"] = rs

        # history: modbus-sim → modbus-reader → edgeslotd → agent → server
        hs = {}

        def history():
            d = admin.call("GET", f"/api/v1/devices/{ids['gw-2']}")[1] or {}
            hs["keys"] = d.get("preview_history")
            s, v = admin.call("GET", f"/api/v1/devices/{ids['gw-2']}/preview?plugin=grid&key=energy_kwh&span=24h")
            hs["status"] = s
            pts = (v or {}).get("points") or []
            hs["points"] = len(pts)
            hs["last"] = pts[-1] if pts else None
            return s == 200 and pts and isinstance(pts[-1].get("value"), (int, float))

        hs["after_s"] = wait(history, 90, 1)
        checks["history"] = (hs["after_s"] is not None and ["grid", "energy_kwh"] in (hs["keys"] or [])
                             and ["grid", "power_kw"] in (hs["keys"] or []))
        out["history"] = hs

        # backup → restore → the board reports to the restored server
        bk = {}
        bfile = os.path.join(w, "fleet.backup")
        env = dict(os.environ, EDGESLOT_FLEET_TOKEN=tok)
        p = subprocess.run([fleet, "admin", "backup", "-o", bfile, "--url", base], env=env,
                           capture_output=True, text=True)
        bk["backup_rc"], bk["backup_bytes"] = p.returncode, os.path.getsize(bfile) if os.path.exists(bfile) else 0
        stop(server)
        data2 = os.path.join(w, "fleet-restored")
        p = subprocess.run([fleet, "admin", "restore", bfile, "--data", data2], capture_output=True, text=True)
        bk["restore_rc"] = p.returncode
        t0 = time.time()
        server, base2 = serve(fleet, listen, ["--data", data2], procs)
        bk["same_address"] = base2 == base

        def back():
            s, v = admin.call("GET", f"/api/v1/devices/{ids['gw-2']}")
            bk["status"] = s
            return s == 200 and v.get("online") and v.get("last_seen", 0) >= int(t0)

        bk["reported_after_s"] = wait(back, 60, 1)
        names = sorted(d["name"] for d in devices())
        bk["devices"] = names
        checks["backup"] = (bk["backup_rc"] == 0 and bk["restore_rc"] == 0 and bk["same_address"]
                            and bk["reported_after_s"] is not None and names == ["gw-1", "gw-2"])
        out["backup"] = bk

        checks["slowloris"], out["slowloris"] = slowloris(fleet, w, procs)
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
        print(json.dumps({"checks": checks, **out}, indent=2), "\nwork:", w)
        sys.exit(0)

    # scale (nothing else running)
    p = subprocess.run([sys.executable, os.path.join(ROOT, "scripts", "fleet_scale.py"), "--devices", "10000",
                        "--seconds", "60", "--waiters", "1000", "--preview", "8"],
                       cwd=ROOT, capture_output=True, text=True)
    sc = {"rc": p.returncode}
    try:
        res = json.loads(p.stdout)
        r0 = res["runs"][0]
        sc.update({k: r0[k] for k in ("devices", "waiters", "wait_answers", "wait_errors", "latency_ms",
                                      "errors", "server", "panel_ms")})
        sc["machine"] = res["machine"]
        checks["scale"] = (p.returncode == 0 and r0["latency_ms"]["p99"] < 20 and not r0["errors"]
                           and not r0["wait_errors"] and r0["panel_ms"]["round_bytes"] < 200_000)
    except (ValueError, KeyError, IndexError):
        sc["stderr"] = p.stderr[-500:]
        checks["scale"] = False
    out["scale"] = sc

    # security: the panel and the regression tests of the audit findings
    sec = {}
    if subprocess.run(["node", "-e", 'require("playwright")'], capture_output=True).returncode == 0:
        p = subprocess.run([sys.executable, os.path.join(ROOT, "scripts", "panel_xss_check.py")],
                           cwd=ROOT, capture_output=True, text=True)
        sec["panel_xss"] = p.returncode == 0
    else:
        sec["panel_xss"] = "skipped: no playwright"
    for name, cmd in (
            ("sandbox", ["cargo", "test", "-q", "-p", "edgeslotd", "--test", "sandbox", "--",
                         "a_subscriber_cannot_reopen_its_ring_writable",
                         "a_plugin_cannot_reach_another_plugins_descriptors"]),
            ("state_files", ["cargo", "test", "-q", "-p", "edgeslotd", "--lib", "--",
                             "a_state_folder", "a_config_file"]),
            ("http", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "--",
                      "slow_clients", "keep_alive", "oversized", "a_panicking_handler", "parked",
                      "reloads_are_throttled", "webhooks_to_this_machine"]),
            ("fuzz", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--test", "fuzz"])):
        p = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True)
        ran = sum(int(x.split()[0]) for x in p.stdout.split("test result: ok. ")[1:])
        sec[name] = {"ok": p.returncode == 0, "tests": ran}
    sec["dep_audit"] = "by hand (needs the advisory database): results/2026-12-09-dep-audit.json"
    checks["security"] = (sec["panel_xss"] is not False
                          and all(v["ok"] and v["tests"] > 0 for v in sec.values() if isinstance(v, dict)))
    out["security"] = sec

    # units
    t = {}
    for name, cmd in (("fleet", ["cargo", "test", "-q", "-p", "edgeslot-fleet"]),
                      ("edgeslotd", ["cargo", "test", "-q", "-p", "edgeslotd"]),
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
