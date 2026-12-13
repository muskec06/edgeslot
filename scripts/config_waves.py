#!/usr/bin/env python3
"""A config revision rolled out in waves, end to end (faz-32/01).

Four boards, each a real edgeslotd and a real `edgeslot agent --fleet`,
against a real fleet server. Revision 1 of a config set reaches every
board. Revision 2 is saved with waves 25/50/100 % and a short soak: only
the first wave's board may get it; once it has applied it and the soak
has passed, the second wave starts. The second wave's new board has a
label (crash=true) that the revision's `${label:crash}` puts in its file,
and its plugin crashes on it: the rollout must halt there, raise a
`config.halted` alert, and the third wave must keep revision 1. A
rollback to revision 1's content then reaches every board at once and the
plugin runs again.

The order is the server's: a hash of set and device id (sha256 of
"<set>:<device>"), recomputed here to pick the second wave's board.

Usage: python3 scripts/config_waves.py [--out results/<date>-config-waves.json]
x86 numbers only; board: not measured.
"""
import argparse
import hashlib
import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from config_fill import Api, run, wait  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
EVERY = 1
SOAK = 3
REV1 = "mode = 1\n"
REV2 = "mode = 2\ncrash = ${label:crash}\n"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    a = ap.parse_args()
    run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool", "-p", "edgeslot-fleet",
         "--bin", "edgeslotd", "--bin", "edgeslot-testee", "--bin", "edgeslot", "--bin", "edgeslot-fleet"], cwd=ROOT)
    bins = os.path.join(ROOT, "target", "release")
    es, testee, tool, fleet = (os.path.join(bins, b) for b in ("edgeslotd", "edgeslot-testee", "edgeslot", "edgeslot-fleet"))
    w = tempfile.mkdtemp(prefix="es-cfgwave-")
    os.chmod(w, 0o755)
    procs = []
    checks, out = {}, {"machine": f"{platform.machine()} container (x86; board: not measured)",
                       "waves": [25, 50, 100], "soak_s": SOAK}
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
            f.write('name = "meter"\nversion = "1.0.0"\nexec = "meter"\nargs = ["config-crash", "meter.toml", "2500"]\n')
        run([es, "pack", src, "-o", src + ".slot", "--sign", "release.key"], cwd=w)
        run([tool, "repo", "add", repo, src + ".slot", "--sign", os.path.join(w, "release.key"), "--channel", "stable"])

        data = os.path.join(w, "fleet")
        token = run([fleet, "admin", "token", "--data", data, "--name", "waves"]).stdout.strip()
        srv = subprocess.Popen([fleet, "serve", "--quiet", "--listen", "127.0.0.1:0", "--data", data,
                                "--repo", repo, "--trust", trust, "--repo-every", "5"],
                               stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        procs.append(srv)
        base = srv.stdout.readline().strip().rsplit(" ", 1)[1]
        api = Api(base, token)
        boards = ["gw-a", "gw-b", "gw-c", "gw-d"]

        def gw(name, *p):
            return os.path.join(w, name, *p)

        for name in boards:
            t = api.call("POST", "/api/v1/enroll-tokens", {"name": name, "labels": {"wv": "yes", "crash": "false"}, "uses": 1})[1]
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

        out["boards_up_s"] = wait(lambda: len(ids()) == 4 and all(
            os.path.exists(gw(n, "slots", "meter", "run.json")) for n in boards), 90, 1)
        s, c = api.call("POST", "/api/v1/configs", {"plugin": "meter", "file": "meter.toml", "selector": {"wv": "yes"},
                                                    "content": REV1, "note": "first"})
        cid = c["id"]
        out["rev1_all_s"] = wait(lambda: all(file_of(n) == REV1 for n in boards), 60, 0.5)

        # The server's order; the second wave's new board gets crash=true.
        dev = ids()
        order = sorted(boards, key=lambda n: hashlib.sha256(f"{cid}:{dev[n]}".encode()).hexdigest())
        out["order"] = order
        api.call("PATCH", f"/api/v1/devices/{dev[order[1]]}", {"labels": {"wv": "yes", "crash": "true"}})

        def view():
            return api.call("GET", f"/api/v1/configs/{cid}")[1]

        def on_rev2():
            return sorted(n for n in boards if (file_of(n) or "").startswith("mode = 2"))

        s, _ = api.call("POST", "/api/v1/alert-rules", {"name": "Staged config halted", "kind": "config.halted", "minutes": 0})
        checks["alert_rule"] = s == 201
        t0 = time.monotonic()
        s, v = api.call("POST", f"/api/v1/configs/{cid}/revisions",
                        {"content": REV2, "note": "in waves", "waves": [25, 50], "soak": SOAK})
        checks["saved_in_waves"] = s == 200 and v["rollout"]["waves"] == [25, 50, 100] and v["rollout"]["reach"] == 1
        # Wave 1: one board, then (after its soak) wave 2.
        first = wait(lambda: on_rev2() == [order[0]], 30, 0.2)
        others_old = all(file_of(n) == REV1 for n in order[1:])
        wave2 = wait(lambda: view()["rollout"]["wave"] == 1, 60, 0.3)
        out["wave1"] = {"applied_s": first, "others_kept_rev1": others_old,
                        "wave2_started_s": round(time.monotonic() - t0, 2) if wave2 is not None else None}
        checks["wave1_only_first"] = first is not None and others_old
        checks["wave2_after_soak"] = wave2 is not None and out["wave1"]["wave2_started_s"] >= SOAK

        # Wave 2: the crash board halts it.
        halted = wait(lambda: view()["rollout"]["state"] == "halted", 60, 0.3)
        v = view()
        out["wave2"] = {"halted_s": round(time.monotonic() - t0, 2) if halted is not None else None,
                        "reason": v["rollout"]["reason"], "reach": v["rollout"]["reach"],
                        "crash_board_file": file_of(order[1])}
        checks["halted_on_crash"] = halted is not None and "crashed after the change" in v["rollout"]["reason"]
        time.sleep(SOAK + 3)
        v = view()
        third = [file_of(n) for n in order[2:]]
        out["wave3_files"] = third
        checks["wave3_kept_rev1"] = (v["rollout"]["state"] == "halted" and v["rollout"]["wave"] == 1
                                     and all(f == REV1 for f in third))
        alert = wait(lambda: any(x["kind"] == "config.halted" for x in api.call("GET", "/api/v1/alerts")[1]["open"]), 20, 0.5)
        ev = [e["kind"] for e in api.call("GET", "/api/v1/events?limit=200")[1]["events"] if e["kind"].startswith("config.")]
        out["events"] = ev
        checks["event_and_alert"] = "config.halted" in ev and "config.wave" in ev and alert is not None

        # Roll back: revision 1's content to every board at once.
        t1 = time.monotonic()
        s, v = api.call("POST", f"/api/v1/configs/{cid}/rollback", {"rev": 1})
        back = wait(lambda: all(file_of(n) == REV1 for n in boards), 60, 0.3)
        settled = wait(lambda: view()["counts"].get("applied") == 4, 30, 0.5)
        run_ok = wait(lambda: json.load(open(gw(order[1], "slots", "meter", "run.json"))).get("state") == "running", 30, 0.5)
        out["rollback"] = {"status": s, "rev": v.get("rev"), "all_rev1_content_s": back and round(time.monotonic() - t1, 2),
                           "applied_everywhere": settled is not None, "crash_board_running": run_ok is not None,
                           "rollout_gone": "rollout" not in view()}
        checks["rollback_reaches_all"] = (s == 200 and back is not None and settled is not None
                                          and run_ok is not None and out["rollback"]["rollout_gone"])
    finally:
        for p in procs:
            p.terminate()
        for p in procs:
            try:
                p.wait(10)
            except subprocess.TimeoutExpired:
                p.kill()
    ok = all(checks.values()) and len(checks) == 8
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
