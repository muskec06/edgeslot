#!/usr/bin/env python3
"""Phase 27 gate (faz-27/05): Faz 26's leftovers closed, end to end,
x86_64 container (D-049: no board).

  load        heartbeat p99 < 50 ms with 10 000 devices sending while the
              history of 10 000 more is written every 10 s, and at most
              2x the quiet p99 of the same run (faz-27/01; 1000 + 1000 with
              --quick: only < 50 ms)
  tmp         a test run through the gates' runner leaves nothing new in
              /tmp, and check.sh removes old scratch folders (faz-27/02)
  config_approval
              over real HTTP with --require-approval: an operator's new
              config is pending and in effect on no device, she cannot
              approve it, an admin does and devices get it; her next
              revision is rejected and revision 1 stays; the unit test
              (faz-27/03). Bulk actions: none exist (D-185)
  anchor      a server with --audit-anchor-every prints a signed head and
              sends it to a webhook; a later export passes `edgeslot
              verify-events --anchor`; the log rewritten on disk and signed
              again by the server passes without the anchor and fails with
              it (faz-27/04)
  approval, chain, idle, lockout, qr, journal
              the phase 26 and 24 gates' own checks, again
  units       cargo test: edgeslot-fleet, edgeslotd, edgeslot-tool
  size        edgeslot-fleet binary (x86_64 musl), panel assets (review)

Usage: python3 scripts/gate_faz27.py [--out results/<date>-gate-faz27.json] [--quick]
x86 numbers only; board: not measured.
"""
import argparse
import hashlib
import http.server
import json
import os
import platform
import queue
import shutil
import subprocess
import sys
import tempfile
import threading
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gate_faz21 import run  # noqa: E402
from gate_faz22 import stop  # noqa: E402
from gate_faz23 import ROOT, cargo_tests, start  # noqa: E402
from gate_faz24 import check_journal, check_lockout, check_qr  # noqa: E402
from gate_faz26 import REL, call, check_approval, check_chain, check_idle, token  # noqa: E402


def check_load(quick):
    n = "1000" if quick else "10000"
    secs = "30" if quick else "180"
    p = subprocess.run([sys.executable, os.path.join(ROOT, "scripts", "history_load.py"), "--devices", n,
                        "--history", n, "--seconds", secs],
                       cwd=ROOT, capture_output=True, text=True)
    try:
        r = json.loads(p.stdout)
    except ValueError:
        return False, {"rc": p.returncode, "tail": (p.stdout + p.stderr)[-600:]}
    out = {"devices": r["devices"], "history_devices": r["history_devices"], "seconds": r["seconds"],
           "quiet_ms": r["quiet"]["latency_ms"], "writing_ms": r["writing"]["latency_ms"],
           "errors": r["writing"]["errors"], "writes": len(r["writing"]["writes"]),
           "max_hold_ms": max((w["hold_ms"] for w in r["writing"]["writes"]), default=None)}
    ok = bool(r["pass"])
    if not quick:
        ok = ok and r["writing"]["latency_ms"]["p99"] <= 2 * r["quiet"]["latency_ms"]["p99"]
    return ok, out


def check_tmp():
    def entries():
        return set(os.listdir("/tmp"))

    before = entries()
    unit = cargo_tests("tmp", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib"])
    # Files other programs on the machine make meanwhile (the session's own
    # tooling: claude-*) are not the tests'.
    new = sorted(x for x in entries() - before if not x.startswith("claude-"))
    script = open(os.path.join(ROOT, "scripts", "check.sh")).read()
    cleans = "-mmin +120" in script and "es.????" in script
    return unit["ok"] and not new and cleans, {"unit": unit, "new_in_tmp": new[:10],
                                                "check_sh_cleans_old": cleans}


def check_config_approval(fleet, w, procs):
    data = os.path.join(w, "cfg")
    os.makedirs(data)
    ada, olga = token(fleet, data, "ada", "admin"), token(fleet, data, "olga", "operator")
    srv, base = start(fleet, data, ["--demo", "6", "--require-approval"], procs)
    r = {}

    def get(cid):
        return json.loads(call(base, "GET", f"/api/v1/configs/{cid}", ada)[1])

    try:
        s, b = call(base, "POST", "/api/v1/configs", olga,
                    {"plugin": "meter", "file": "gate.toml", "content": "a = 1\n", "note": "gate"})
        c = json.loads(b)
        cid = c.get("id", "")
        r["propose"] = [s, (c.get("pending") or {}).get("rev"), c.get("rev")]
        time.sleep(1.5)
        c = get(cid)
        r["while_pending"] = {"devices": len(c.get("devices", [])), "counts": c.get("counts")}
        r["olga_approves"] = call(base, "POST", f"/api/v1/configs/{cid}/approve", olga, {})[0]
        s, b = call(base, "POST", f"/api/v1/configs/{cid}/approve", ada, {"note": "gate"})
        c = json.loads(b)
        r["ada_approves"] = [s, c.get("rev"), "pending" in c]
        r["after_devices"] = len(c.get("devices", []))
        s, b = call(base, "POST", f"/api/v1/configs/{cid}/revisions", olga, {"content": "a = 2\n"})
        r["second"] = [s, (json.loads(b).get("pending") or {}).get("rev")]
        r["second_again"] = call(base, "POST", f"/api/v1/configs/{cid}/revisions", olga, {"content": "a = 3\n"})[0]
        r["reject"] = call(base, "POST", f"/api/v1/configs/{cid}/reject", ada, {"note": "no"})[0]
        c = get(cid)
        r["after_reject"] = {"rev": c.get("rev"), "content": c["revisions"][0]["content"], "pending": "pending" in c}
        s, b = call(base, "GET", "/api/v1/events?limit=100", ada)
        kinds = [e["kind"] for e in json.loads(b)["events"]]
        r["events"] = {k: kinds.count(k) for k in ("config.approve", "config.reject")}
    finally:
        stop(srv)
    unit = cargo_tests("cfgap", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "--",
                                 "a_revision_waits_for_another_admin"])
    r["unit"] = unit
    r["bulk_actions"] = "none exist (single-device actions, D-185)"
    ok = (r["propose"] == [201, 1, None] and r["while_pending"]["devices"] == 0
          and r["olga_approves"] == 403 and r["ada_approves"] == [200, 1, False] and r["after_devices"] == 6
          and r["second"] == [200, 2] and r["second_again"] == 409 and r["reject"] == 200
          and r["after_reject"] == {"rev": 1, "content": "a = 1\n", "pending": False}
          and r["events"] == {"config.approve": 1, "config.reject": 1} and unit["ok"])
    return ok, r


def rewrite(path):
    """Changes the first line's message and chains the rest again, as
    someone holding the data folder would."""
    lines = open(path).read().splitlines()
    out, prev = [], None
    for i, l in enumerate(lines):
        v = json.loads(l)
        if i == 0:
            v["message"] = "nothing happened"
            prev = v.get("prev")
        else:
            v["prev"] = prev
        if prev is None:
            v.pop("prev", None)
        line = json.dumps(v, separators=(",", ":"), ensure_ascii=False)
        prev = hashlib.sha256(line.encode()).hexdigest()
        out.append(line)
    open(path, "w").write("\n".join(out) + "\n")


def check_anchor(fleet, w, procs):
    run(["cargo", "build", "-q", "--release", "-p", "edgeslot-tool", "--bin", "edgeslot"], cwd=ROOT)
    tool = os.path.join(REL, "edgeslot")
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
    data = os.path.join(w, "anchor")
    os.makedirs(data)
    ada = token(fleet, data, "ada", "admin")
    srv, base = start(fleet, data, ["--audit-anchor-every", "10", "--allow-local-webhooks", "--audit-anchor-url",
                                    f"http://127.0.0.1:{hook.server_address[1]}/anchors"], procs)
    r = {}
    lines = queue.Queue()
    threading.Thread(target=lambda: [lines.put(x) for x in srv.stdout], daemon=True).start()
    try:
        # Something to anchor besides the start.
        call(base, "POST", "/api/v1/enroll-tokens", ada, {})
        try:
            first = json.loads(lines.get(timeout=30))
        except (queue.Empty, ValueError):
            first = {}
        r["stdout_anchor"] = sorted(first.get("anchor", {}).keys())
        t0 = time.time()
        while not got and time.time() - t0 < 15:
            time.sleep(0.2)
        r["webhook_same_head"] = bool(got) and got[0].get("anchor", {}).get("last") == first["anchor"]["last"]
        call(base, "POST", "/api/v1/enroll-tokens", ada, {})
        s, body = call(base, "GET", "/api/v1/events/export", ada)
    finally:
        stop(srv)
    hook.shutdown()
    key = open(os.path.join(data, "server.pub")).read().split()[1]
    af = os.path.join(w, "anchor.json")
    open(af, "w").write(json.dumps(first) + "\n")

    def verify(name, text, anchor=True):
        f = os.path.join(w, f"{name}.jsonl")
        open(f, "wb").write(text)
        cmd = [tool, "verify-events", f, "--server-key", key] + (["--anchor", af] if anchor else [])
        p = subprocess.run(cmd, capture_output=True, text=True)
        return {"rc": p.returncode, "out": (p.stdout + p.stderr).strip().splitlines()[-1][-160:]}

    r["good"] = verify("good", body)
    rewrite(os.path.join(data, "events.jsonl"))
    srv, base = start(fleet, data, [], procs)
    try:
        s2, forged = call(base, "GET", "/api/v1/events/export", ada)
    finally:
        stop(srv)
    r["forged_without_anchor"] = verify("forged0", forged, anchor=False)
    r["forged_with_anchor"] = verify("forged", forged)
    unit = cargo_tests("anchor", ["cargo", "test", "-q", "-p", "edgeslot-fleet", "--lib", "--", "anchor::"])
    unit2 = cargo_tests("anchor", ["cargo", "test", "-q", "-p", "edgeslot-tool", "--lib", "--", "audit::"])
    r["unit"] = {"fleet": unit, "tool": unit2}
    ok = (r["stdout_anchor"] == ["count", "last", "server_key", "signature", "time"] and r["webhook_same_head"]
          and s == 200 and s2 == 200 and r["good"]["rc"] == 0 and r["forged_without_anchor"]["rc"] == 0
          and r["forged_with_anchor"]["rc"] != 0 and "missing" in r["forged_with_anchor"]["out"]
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

    checks["tmp"], out["tmp"] = check_tmp()
    w = tempfile.mkdtemp(prefix="es-gate27-")
    procs = []
    try:
        checks["config_approval"], out["config_approval"] = check_config_approval(fleet, w, procs)
        checks["anchor"], out["anchor"] = check_anchor(fleet, w, procs)
        checks["approval"], out["approval"] = check_approval(fleet, w, procs)
        checks["chain"], out["chain"] = check_chain(fleet, w, procs)
        checks["idle"], out["idle"] = check_idle(w, procs)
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
