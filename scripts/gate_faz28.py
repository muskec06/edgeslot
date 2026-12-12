#!/usr/bin/env python3
"""Phase 28 gate (faz-28/05): investor-grade fleet manager, part 2,
end to end, x86_64 container (D-049: no board).

  rss         heartbeat p99 < 50 ms with 10 000 devices sending while the
              history of 10 000 more is written every 30 s, the server's
              RSS while writing at most 20 % over its quiet peak, p99 at
              most 2x quiet (faz-28/01; 1000 + 1000 with --quick)
  bulk        over real HTTP with --require-approval: an operator's bulk
              restart is proposed and reaches no device, she cannot approve
              it, an admin does and each picked device gets one action that
              the (demo) devices carry out; the unit and agent tests
              (faz-28/02)
  approval_notify
              an approval.pending rule pages a local webhook when a config
              revision is proposed and sends "resolved" once it is
              approved; /approvals, /summary and the metric count it
              (faz-28/03)
  audit_visibility
              anchors that cannot be delivered open the built-in alert,
              the metric says so, /info shows the anchor head to an admin
              and not to a viewer (faz-28/04)
  config_approval, anchor, approval, chain, tmp, idle, lockout, qr, journal
              the phase 27, 26 and 24 gates' own checks, again
  units       cargo test: edgeslot-fleet, edgeslotd, edgeslot-tool
  size        edgeslot-fleet binary (x86_64 musl), panel assets (review)

Usage: python3 scripts/gate_faz28.py [--out results/<date>-gate-faz28.json] [--quick]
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
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gate_faz21 import run  # noqa: E402
from gate_faz22 import stop  # noqa: E402
from gate_faz23 import ROOT, cargo_tests, free_port, parse_metrics, start  # noqa: E402
from gate_faz24 import check_journal, check_lockout, check_qr  # noqa: E402
from gate_faz26 import REL, call, check_approval, check_chain, check_idle, token  # noqa: E402
from gate_faz27 import check_anchor, check_config_approval, check_tmp  # noqa: E402


def check_rss(quick):
    n = "1000" if quick else "10000"
    secs = "30" if quick else "180"
    p = subprocess.run([sys.executable, os.path.join(ROOT, "scripts", "history_load.py"), "--devices", n,
                        "--history", n, "--seconds", secs],
                       cwd=ROOT, capture_output=True, text=True)
    try:
        r = json.loads(p.stdout)
    except ValueError:
        return False, {"rc": p.returncode, "tail": (p.stdout + p.stderr)[-600:]}
    quiet = r["quiet"].get("server") or {}
    writing = r["writing"].get("server") or {}
    out = {"devices": r["devices"], "history_devices": r["history_devices"], "seconds": r["seconds"],
           "quiet_ms": r["quiet"]["latency_ms"], "writing_ms": r["writing"]["latency_ms"],
           "errors": r["writing"]["errors"], "writes": len(r["writing"]["writes"]),
           "max_hold_ms": max((w["hold_ms"] for w in r["writing"]["writes"]), default=None),
           "rss_quiet_max_kb": quiet.get("rss_max_kb"), "rss_writing_max_kb": writing.get("rss_max_kb"),
           "rss_write_extra_kb": r["rss_write_extra_kb"],
           "snapshot_bytes": (r.get("prefill") or {}).get("snapshot_bytes")}
    ok = bool(r["pass"]) and bool(quiet.get("rss_max_kb")) and r["rss_write_extra_kb"] <= 0.2 * quiet["rss_max_kb"]
    if not quick:
        ok = ok and r["writing"]["latency_ms"]["p99"] <= 2 * r["quiet"]["latency_ms"]["p99"]
    return ok, out


def check_bulk(fleet, w, procs):
    data = os.path.join(w, "bulk")
    os.makedirs(data)
    ada, olga = token(fleet, data, "ada", "admin"), token(fleet, data, "olga", "operator")
    srv, base = start(fleet, data, ["--demo", "6", "--require-approval"], procs)
    r = {}

    def get(bid):
        return json.loads(call(base, "GET", f"/api/v1/actions/{bid}", ada)[1])

    try:
        # Heartbeats fill in each device's plugins first.
        body = {"action": "restart-plugin", "plugin": "mqtt-bridge", "selector": {"env": "demo"}, "note": "gate"}
        t0 = time.time()
        while True:
            s, b = call(base, "POST", "/api/v1/actions", olga, body)
            if s != 404 or time.time() - t0 > 30:
                break
            time.sleep(1)
        v = json.loads(b)
        bid = v.get("id", "")
        r["propose"] = [s, v.get("state"), v.get("targets")]
        time.sleep(1.5)
        v = get(bid)
        r["while_proposed"] = {"state": v.get("state"), "counts": v.get("counts"), "rows": len(v.get("rows", []))}
        r["olga_approves"] = call(base, "POST", f"/api/v1/actions/{bid}/approve", olga, {})[0]
        s, b = call(base, "POST", f"/api/v1/actions/{bid}/approve", ada, {"note": "gate"})
        v = json.loads(b)
        r["ada_approves"] = [s, v.get("state")]
        r["targets"], r["skipped"] = v.get("targets"), v.get("skipped")
        r["sent_actions"] = len(v.get("rows", []))
        r["again"] = call(base, "POST", f"/api/v1/actions/{bid}/approve", ada, {})[0]
        # The demo devices carry restarts out on their next heartbeat.
        t0 = time.time()
        while time.time() - t0 < 40:
            v = get(bid)
            if sum(n for k, n in v.get("counts", {}).items() if k not in ("queued", "sent")) == r["sent_actions"]:
                break
            time.sleep(1)
        r["after"] = {"counts": v.get("counts"), "s": round(time.time() - t0, 1)}
        dev = (v.get("rows") or [{}])[0].get("device", "")
        s, b = call(base, "GET", f"/api/v1/devices/{dev}/actions", ada)
        acts = json.loads(b).get("actions", []) if s == 200 else []
        r["device_action_has_bulk"] = any(a.get("bulk") == bid for a in acts)
        s, b = call(base, "GET", "/api/v1/events?limit=200", ada)
        kinds = [e["kind"] for e in json.loads(b)["events"]]
        r["events"] = {k: kinds.count(k) for k in ("bulk.request", "bulk.approve")}
    finally:
        stop(srv)
    unit = cargo_tests("bulk", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "--",
                                "a_bulk_action_waits_for_another_admin"])
    agent = cargo_tests("agent", ["cargo", "test", "-q", "-p", "edgeslot-tool", "--test", "fleet", "--",
                                  "a_remote_restart_reaches_the_plugin_and_reports_back"])
    r["unit"], r["agent"] = unit, agent
    done = r["after"]["counts"].get("done", 0)
    ok = (r["propose"][0] == 201 and r["propose"][1] == "proposed" and (r["propose"][2] or 0) >= 2
          and r["while_proposed"] == {"state": "proposed", "counts": {}, "rows": 0}
          and r["olga_approves"] == 403 and r["ada_approves"] == [200, "sent"]
          and r["sent_actions"] == r["targets"] - r["skipped"] and r["sent_actions"] >= 2
          and r["again"] == 409 and done >= 2
          # The demo takes a device down now and then: its restart waits queued.
          and done + r["after"]["counts"].get("queued", 0) == r["sent_actions"]
          and "failed" not in r["after"]["counts"] and r["device_action_has_bulk"]
          and r["events"] == {"bulk.request": 1, "bulk.approve": 1} and unit["ok"] and agent["ok"])
    return ok, r


def receiver():
    got = []

    class H(http.server.BaseHTTPRequestHandler):
        def do_POST(self):
            got.append(json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0)))))
            self.send_response(200)
            self.end_headers()

        def log_message(self, *a):
            pass

    hook = http.server.HTTPServer(("127.0.0.1", 0), H)
    threading.Thread(target=hook.serve_forever, daemon=True).start()
    return hook, got


def metrics(port):
    with urllib.request.urlopen(f"http://127.0.0.1:{port}/metrics", timeout=30) as r:
        return parse_metrics(r.read().decode())


def wait(cond, secs):
    t0 = time.time()
    while time.time() - t0 < secs:
        if cond():
            return round(time.time() - t0, 1)
        time.sleep(0.5)
    return None


def check_approval_notify(fleet, w, procs):
    hook, got = receiver()
    data = os.path.join(w, "notify")
    os.makedirs(data)
    ada, olga = token(fleet, data, "ada", "admin"), token(fleet, data, "olga", "operator")
    mport = free_port()
    srv, base = start(fleet, data, ["--demo", "6", "--require-approval", "--allow-local-webhooks",
                                    "--metrics-listen", f"127.0.0.1:{mport}"], procs)
    r = {}
    try:
        s, b = call(base, "POST", "/api/v1/alert-rules", ada,
                    {"name": "Waiting", "kind": "approval.pending", "minutes": 0,
                     "targets": [f"http://127.0.0.1:{hook.server_address[1]}/hook"]})
        r["rule"] = s
        s, b = call(base, "POST", "/api/v1/configs", olga,
                    {"plugin": "meter", "file": "gate.toml", "content": "a = 1\n", "note": "gate"})
        cid = json.loads(b).get("id", "")
        r["propose"] = s
        r["open_after_s"] = wait(lambda: any(g.get("state") == "open" for g in got), 30)
        opened = next((g for g in got if g.get("state") == "open"), {})
        r["open"] = {"kind": opened.get("rule", {}).get("kind"), "url": opened.get("url"),
                     "message": opened.get("message")}
        s, b = call(base, "GET", "/api/v1/approvals", ada)
        r["approvals"] = [x.get("kind") for x in json.loads(b).get("approvals", [])] if s == 200 else s
        r["summary_pending"] = json.loads(call(base, "GET", "/api/v1/summary", ada)[1]).get("approvals_pending")
        m = metrics(mport)
        r["metric"] = {k: v for k, v in m.items() if k.startswith("edgeslot_fleet_pending_approvals")}
        r["approve"] = call(base, "POST", f"/api/v1/configs/{cid}/approve", ada, {"note": "gate"})[0]
        r["resolved_after_s"] = wait(lambda: any(g.get("state") == "resolved" for g in got), 30)
        r["summary_after"] = json.loads(call(base, "GET", "/api/v1/summary", ada)[1]).get("approvals_pending")
        r["deliveries"] = [g.get("state") for g in got]
    finally:
        stop(srv)
        hook.shutdown()
    unit = cargo_tests("notify", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "--",
                                  "a_proposal_left_waiting_pages_and_resolves_once_decided"])
    r["unit"] = unit
    ok = (r["rule"] == 201 and r["propose"] == 201 and r["open_after_s"] is not None
          and r["open"]["kind"] == "approval.pending" and "olga" in (r["open"]["message"] or "")
          and r["approvals"] == ["config"] and r["summary_pending"] == 1
          and r["metric"].get('edgeslot_fleet_pending_approvals{kind="config"}') == 1
          and r["approve"] == 200 and r["resolved_after_s"] is not None and r["summary_after"] == 0
          and r["deliveries"] == ["open", "resolved"] and unit["ok"])
    return ok, r


def check_audit_visibility(fleet, w, procs):
    data = os.path.join(w, "audit")
    os.makedirs(data)
    ada, vera = token(fleet, data, "ada", "admin"), token(fleet, data, "vera", "viewer")
    mport = free_port()
    # Port 9 (discard) refuses: every anchor fails and is given up.
    srv, base = start(fleet, data, ["--audit-anchor-every", "10", "--allow-local-webhooks",
                                    "--audit-anchor-url", "http://127.0.0.1:9/none",
                                    "--metrics-listen", f"127.0.0.1:{mport}"], procs)
    r = {}
    try:
        call(base, "POST", "/api/v1/enroll-tokens", ada, {})
        r["failed_after_s"] = wait(lambda: metrics(mport).get("edgeslot_fleet_audit_anchor_failed") == 1, 150)
        m = metrics(mport)
        r["metric"] = {k: v for k, v in m.items() if "audit_anchor" in k}
        s, b = call(base, "GET", "/api/v1/alerts", ada)
        open_ = json.loads(b).get("open", [])
        r["alert"] = [[a.get("kind"), a.get("rule")] for a in open_]
        r["info_admin"] = sorted(json.loads(call(base, "GET", "/api/v1/info", ada)[1]).get("audit_anchor", {}))
        r["info_viewer"] = sorted(json.loads(call(base, "GET", "/api/v1/info", vera)[1]).get("audit_anchor", {}))
    finally:
        stop(srv)
    unit = cargo_tests("audit", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "--",
                                 "an_anchor_given_up_opens_the_built_in_alert"])
    r["unit"] = unit
    ok = (r["failed_after_s"] is not None and r["metric"].get("edgeslot_fleet_audit_anchor_last_time_seconds", 0) > 0
          and ["audit.anchor_failed", "builtin-audit-anchor"] in r["alert"]
          and "last_head" in r["info_admin"] and "last_head" not in r["info_viewer"]
          and "failed" in r["info_viewer"] and unit["ok"])
    return ok, r


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--quick", action="store_true", help="fewer devices; skip the long cargo checks")
    ap.add_argument("--only", help="comma-separated checks (development)")
    a = ap.parse_args()
    run(["cargo", "build", "-q", "--release", "-p", "edgeslot-fleet", "--bin", "edgeslot-fleet",
         "--example", "fleet_load", "--example", "history_size"], cwd=ROOT)
    fleet = os.path.join(REL, "edgeslot-fleet")
    checks, out = {}, {"machine": f"{platform.machine()} container, {os.cpu_count()} CPUs (x86; board: not measured)"}
    only = set(a.only.split(",")) if a.only else None

    def want(name):
        return only is None or name in only

    if want("tmp"):
        checks["tmp"], out["tmp"] = check_tmp()
    w = tempfile.mkdtemp(prefix="es-gate28-")
    procs = []
    server_checks = (("bulk", check_bulk), ("approval_notify", check_approval_notify),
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
