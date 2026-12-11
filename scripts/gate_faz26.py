#!/usr/bin/env python3
"""Phase 26 gate (faz-26/05): enterprise trust, end to end, x86_64
container (D-049: no board).

  load        heartbeat p99 < 50 ms with 10 000 devices sending while the
              history of 10 000 more is written every 10 s, and lower with
              the writer under SCHED_IDLE than at normal priority, same run
              (faz-26/01; 1000 + 1000 with --quick: only < 50 ms)
  idle        the musl server's "history" thread runs SCHED_IDLE (policy 5)
  server_key  enrollment tokens carry the server key; a device installed
              with it applies signed configuration, one pinned to another
              key refuses it (real agent processes, faz-26/02)
  approval    over real HTTP with --require-approval: an operator's rollout
              is proposed and pins nothing, she cannot approve it, an admin
              does and it runs; the unit test for reject and withdraw
              (faz-26/03)
  chain       a signed event export over real HTTP passes
              `edgeslot verify-events` with server.pub; a wrong key, an
              edited line, a removed line and a cut end fail (faz-26/04)
  lockout, qr, journal
              the phase 24 gate's own checks, again
  edge_audit, dns, window
              the phase 25 gate's test groups, again
  units       cargo test: edgeslot-fleet, edgeslotd, edgeslot-tool
  size        edgeslot-fleet binary (x86_64 musl), panel assets (review)

Usage: python3 scripts/gate_faz26.py [--out results/<date>-gate-faz26.json] [--quick]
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

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gate_faz21 import run  # noqa: E402
from gate_faz22 import stop  # noqa: E402
from gate_faz23 import ROOT, cargo_tests, start  # noqa: E402
from gate_faz24 import check_journal, check_lockout, check_qr  # noqa: E402

REL = os.path.join(ROOT, "target", "release")


def check_load(quick):
    n = "1000" if quick else "10000"
    secs = "30" if quick else "180"
    p = subprocess.run([sys.executable, os.path.join(ROOT, "scripts", "history_load.py"), "--devices", n,
                        "--history", n, "--seconds", secs, "--trials", "normal"],
                       cwd=ROOT, capture_output=True, text=True)
    try:
        r = json.loads(p.stdout)
    except ValueError:
        return False, {"rc": p.returncode, "tail": (p.stdout + p.stderr)[-600:]}
    out = {"devices": r["devices"], "history_devices": r["history_devices"], "seconds": r["seconds"],
           "quiet_ms": r["quiet"]["latency_ms"], "idle_writer_ms": r["writing"]["latency_ms"],
           "normal_writer_ms": r["normal"]["latency_ms"], "errors": r["writing"]["errors"],
           "writes": len(r["writing"]["writes"]),
           "max_hold_ms": max((w["hold_ms"] for w in r["writing"]["writes"]), default=None)}
    ok = bool(r["pass"])
    if not quick:
        ok = ok and r["writing"]["latency_ms"]["p99"] < r["normal"]["latency_ms"]["p99"]
    return ok, out


def check_idle(w, procs):
    run(["cargo", "build", "-q", "--release", "-p", "edgeslot-fleet", "--target", "x86_64-unknown-linux-musl"],
        cwd=ROOT)
    musl = os.path.join(ROOT, "target", "x86_64-unknown-linux-musl", "release", "edgeslot-fleet")
    srv, _ = start(musl, os.path.join(w, "idle"), [], procs)
    pol = None
    for _ in range(50):
        task = f"/proc/{srv.pid}/task"
        for t in os.listdir(task):
            try:  # short-lived threads come and go
                if open(f"{task}/{t}/comm").read().strip() == "history":
                    st = open(f"{task}/{t}/stat").read()
                    pol = int(st[st.rfind(")") + 2:].split(" ")[38])
            except OSError:
                continue
        if pol is not None:
            break
        time.sleep(0.1)
    stop(srv)
    return pol == 5, {"history_thread_policy": pol, "sched_idle": 5}


def call(base, method, path, token, body=None):
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(base + path, data=data, method=method,
                                 headers={"Authorization": "Bearer " + token, "Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            raw = r.read()
            return r.status, raw
    except urllib.error.HTTPError as e:
        return e.code, e.read()


def token(fleet, data, name, role):
    return subprocess.run([fleet, "admin", "token", "--data", data, "--name", name, "--role", role],
                          check=True, capture_output=True, text=True).stdout.strip()


def check_approval(fleet, w, procs):
    data = os.path.join(w, "approval")
    os.makedirs(data)
    ada, olga = token(fleet, data, "ada", "admin"), token(fleet, data, "olga", "operator")
    srv, base = start(fleet, data, ["--demo", "6", "--require-approval"], procs)
    r = {}
    try:
        s, b = call(base, "GET", "/api/v1/rollouts", ada)
        busy = {x["package"] for x in json.loads(b)["rollouts"]
                if x["state"] in ("running", "paused", "proposed")}
        pkg, ver = next(p for p in (("meter", "1.1.0"), ("node-red", "3.1.9"), ("mqtt-bridge", "2.1.0"))
                        if p[0] not in busy)
        s, b = call(base, "POST", "/api/v1/rollouts", olga, {"package": pkg, "version": ver, "steps": [100]})
        ro = json.loads(b)
        r["propose"] = [s, ro.get("state")]
        rid = ro.get("id", "")
        time.sleep(1.5)
        s, b = call(base, "GET", f"/api/v1/rollouts/{rid}", ada)
        ro = json.loads(b)
        r["while_proposed"] = {"state": ro.get("state"), "counts": ro.get("counts")}
        r["olga_approves"] = call(base, "POST", f"/api/v1/rollouts/{rid}/approve", olga, {})[0]
        s, b = call(base, "POST", f"/api/v1/rollouts/{rid}/approve", ada, {"note": "gate"})
        ro = json.loads(b)
        r["ada_approves"] = [s, ro.get("state"), ro.get("approved_by")]
        s, b = call(base, "GET", "/api/v1/events?limit=50", ada)
        r["event"] = any(e["kind"] == "rollout.approve" and e.get("actor") == "ada"
                         for e in json.loads(b)["events"])
        s, b = call(base, "GET", "/api/v1/info", olga)
        r["info_require_approval"] = json.loads(b).get("require_approval")
    finally:
        stop(srv)
    ok = (r["propose"] == [201, "proposed"] and r["while_proposed"]["state"] == "proposed"
          and not r["while_proposed"]["counts"].get("updating") and r["olga_approves"] == 403
          and r["ada_approves"] == [200, "running", "ada"] and r["event"] and r["info_require_approval"] is True)
    unit = cargo_tests("approval", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "--",
                                    "a_proposed_rollout_waits_for_another_admin"])
    r["unit"] = unit
    return ok and unit["ok"], r


def check_chain(fleet, w, procs):
    run(["cargo", "build", "-q", "--release", "-p", "edgeslot-tool", "--bin", "edgeslot"], cwd=ROOT)
    tool = os.path.join(REL, "edgeslot")
    data = os.path.join(w, "chain")
    os.makedirs(data)
    ada, olga = token(fleet, data, "ada", "admin"), token(fleet, data, "olga", "operator")
    srv, base = start(fleet, data, ["--demo", "6"], procs)
    r = {}
    try:
        s, body = call(base, "GET", "/api/v1/events/export", ada)
        r["export"] = s
        r["operator_export"] = call(base, "GET", "/api/v1/events/export", olga)[0]
    finally:
        stop(srv)
    key = open(os.path.join(data, "server.pub")).read().split()[1]
    lines = body.decode().splitlines()

    def verify(name, ls, k=key):
        f = os.path.join(w, f"{name}.jsonl")
        with open(f, "w") as fh:
            fh.write("\n".join(ls) + "\n")
        p = subprocess.run([tool, "verify-events", f, "--server-key", k], capture_output=True, text=True)
        return {"rc": p.returncode, "out": (p.stdout + p.stderr).strip().split(": ", 1)[-1][:160]}

    edited = list(lines)
    edited[2] = edited[2].replace('"message":"', '"message":"x', 1)
    r["events"] = len(lines) - 1
    r["good"] = verify("good", lines)
    r["wrong_key"] = verify("wrongkey", lines, "00" * 32)
    r["edited"] = verify("edited", edited)
    r["removed"] = verify("removed", lines[:3] + lines[4:])
    r["cut_end"] = verify("cut", lines[:-2] + lines[-1:])
    unit = cargo_tests("chain", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "--",
                                 "the_event_export_is_chained"])
    unit2 = cargo_tests("chain", ["cargo", "test", "-q", "-p", "edgeslot-tool", "--lib", "--", "audit::"])
    r["unit"] = {"fleet": unit, "tool": unit2}
    ok = (r["export"] == 200 and r["operator_export"] == 403 and r["events"] > 3 and r["good"]["rc"] == 0
          and all(r[k]["rc"] != 0 for k in ("wrong_key", "edited", "removed", "cut_end"))
          and unit["ok"] and unit2["ok"])
    return ok, r


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--quick", action="store_true", help="fewer devices; skip the long cargo checks")
    a = ap.parse_args()
    run(["cargo", "build", "-q", "--release", "-p", "edgeslot-fleet", "--bin", "edgeslot-fleet",
         "--example", "fleet_load", "--example", "history_size"], cwd=ROOT)
    fleet = os.path.join(REL, "edgeslot-fleet")
    checks, out = {}, {"machine": f"{platform.machine()} container, {os.cpu_count()} CPUs (x86; board: not measured)"}

    tool_lib = ["cargo", "test", "-q", "-p", "edgeslot-tool", "--lib", "--"]
    fleet_test = ["cargo", "test", "-q", "-p", "edgeslot-tool", "--test", "fleet", "--"]
    fleet_lib = ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "--"]
    out["server_key"] = cargo_tests("key", fleet_test + ["the_install_line_pins_the_server_key"])
    checks["server_key"] = out["server_key"]["ok"]
    out["edge_audit"] = {
        "agent": cargo_tests("edge", tool_lib + ["fleet::tests::"]),
        "lock": cargo_tests("edge", fleet_test + ["a_second_agent_on_the_same_cache_refuses_to_start"]),
    }
    out["dns"] = {
        "webhook": cargo_tests("dns", fleet_lib + ["a_webhook_goes_to_the_address_that_was_checked"]),
        "https": cargo_tests("dns", ["cargo", "test", "-q", "-p", "edgeslot-tool", "--test", "https"]),
    }
    out["window"] = {
        "engine": cargo_tests("window", fleet_lib + ["window"]),
        "agent": cargo_tests("window", fleet_test + ["a_closed_maintenance_window_holds_updates_back"]),
    }
    for k in ("edge_audit", "dns", "window"):
        checks[k] = all(v["ok"] for v in out[k].values())

    w = tempfile.mkdtemp(prefix="es-gate26-")
    procs = []
    try:
        checks["idle"], out["idle"] = check_idle(w, procs)
        checks["approval"], out["approval"] = check_approval(fleet, w, procs)
        checks["chain"], out["chain"] = check_chain(fleet, w, procs)
        checks["lockout"], out["lockout"] = check_lockout(fleet, w, procs)
    finally:
        for p in procs:
            if p.poll() is None:
                p.terminate()
                p.wait(timeout=30)
        shutil.rmtree(w, ignore_errors=True)
    checks["qr"], out["qr"] = check_qr()
    checks["journal"], out["journal"] = check_journal(1000 if a.quick else 10_000)
    checks["load"], out["load"] = check_load(a.quick)

    if a.quick:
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
