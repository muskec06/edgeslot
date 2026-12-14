#!/usr/bin/env python3
"""Upgrading a fleet server's data folder (faz-34/02), x86_64 container.

An older edgeslot-fleet (the phase 30 gate's commit by default, built in a
git worktree) runs the demo with --history-by site, gets a config set and
an alert rule, and stops. This tree's server then opens the same folder:

  upgraded       it says it upgraded from format 0 and names its backup,
                 which `admin restore` takes into a new folder
  same           devices, configs, alert rules, tokens and the history
                 curve are there; the old event log is the start of the new
                 one and `edgeslot verify-events` passes on it
  once           a second start takes no second backup
  newer_refused  a folder marked with a newer format is refused with the
                 version that wrote it, and nothing in it changes
  admin_refused  `admin token` is refused on it too

Usage: python3 scripts/upgrade_check.py [--old <commit>] [--out results/<date>-upgrade.json]
x86 numbers only; board: not measured.
"""
import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gate_faz23 import ROOT, start  # noqa: E402
from gate_faz26 import REL, call, token  # noqa: E402


def stop(p):
    if p.poll() is None:
        p.terminate()
        p.wait(timeout=60)


def snapshot(base, tok):
    get = lambda path: json.loads(call(base, "GET", path, tok)[1])  # noqa: E731
    hist = get("/api/v1/history").get("samples", [])
    ex = call(base, "GET", "/api/v1/events/export", tok)[1]
    return {
        "devices": sorted(d["id"] for d in get("/api/v1/devices?limit=500")["devices"]),
        "configs": sorted(c["id"] for c in get("/api/v1/configs")["configs"]),
        "alert_rules": sorted(r["id"] for r in get("/api/v1/alerts")["rules"]),
        "history": [len(hist), hist[0]["time"] if hist else None],
        "export": ex,
    }


def tree_digest(d):
    h = hashlib.sha256()
    for root, dirs, files in os.walk(d):
        dirs.sort()
        for f in sorted(files):
            p = os.path.join(root, f)
            st = os.stat(p)
            h.update(f"{os.path.relpath(p, d)} {st.st_size} {st.st_mtime_ns}\n".encode())
    return h.hexdigest()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--old", default="d0bd3c8", help="the older commit (default: phase 30 gate)")
    ap.add_argument("--out")
    a = ap.parse_args()
    subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslot-fleet", "-p", "edgeslot-tool"],
                   cwd=ROOT, check=True)
    new = os.path.join(REL, "edgeslot-fleet")
    w = tempfile.mkdtemp(prefix="es-upgrade-")
    tree = os.path.join(w, "old-tree")
    r = {"old_commit": a.old}
    procs = []
    try:
        subprocess.run(["git", "worktree", "add", "-q", "--detach", tree, a.old], cwd=ROOT, check=True)
        t0 = time.monotonic()
        subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslot-fleet"], cwd=tree, check=True,
                       env={**os.environ, "CARGO_TARGET_DIR": os.path.join(ROOT, "target", "upgrade-old")})
        r["old_build_s"] = round(time.monotonic() - t0, 1)
        old = os.path.join(ROOT, "target", "upgrade-old", "release", "edgeslot-fleet")
        r["old_version"] = subprocess.run([old, "--version"], capture_output=True, text=True).stdout.strip()
        data = os.path.join(w, "data")
        ada = token(old, data, "ada", "admin")
        srv, base = start(old, data, ["--demo", "24", "--history-by", "site"], procs)
        s, b = call(base, "POST", "/api/v1/configs", ada,
                    {"plugin": "modbus-reader", "file": "meter.toml", "name": "Meter", "content": "poll_ms = 500\n"})
        r["old_config"] = s
        s, b = call(base, "POST", "/api/v1/alert-rules", ada,
                    {"name": "offline", "kind": "device.offline", "minutes": 5})
        r["old_rule"] = s
        time.sleep(2)
        before = snapshot(base, ada)
        stop(srv)
        r["old_marker"] = os.path.exists(os.path.join(data, "data-format.json"))

        srv, base = start(new, data, ["--history-by", "site"], procs)
        after = snapshot(base, ada)
        stop(srv)
        err = srv.stderr.read()
        r["upgrade_line"] = next((x for x in err.splitlines() if "upgraded from format" in x), None)
        bdir = os.path.join(data, "upgrade-backups")
        backups = sorted(os.listdir(bdir)) if os.path.isdir(bdir) else []
        r["backups"] = backups
        r["marker"] = json.load(open(os.path.join(data, "data-format.json")))
        r["same"] = {k: before[k] == after[k] for k in ("devices", "configs", "alert_rules")}
        r["history"] = [before["history"], after["history"]]
        r["counts"] = {"devices": len(before["devices"]), "configs": len(before["configs"]),
                       "alert_rules": len(before["alert_rules"])}
        # Event lines (the export ends with a signature line of its own).
        lines = lambda b: [x for x in b.decode().splitlines() if '"kind"' in x]  # noqa: E731
        old_lines, new_lines = lines(before["export"]), lines(after["export"])
        r["events"] = [len(old_lines), len(new_lines)]
        r["log_prefix"] = len(old_lines) > 0 and new_lines[:len(old_lines)] == old_lines
        path = os.path.join(w, "export.jsonl")
        with open(path, "wb") as f:
            f.write(after["export"])
        p = subprocess.run([os.path.join(REL, "edgeslot"), "verify-events", path], capture_output=True, text=True)
        r["verify"] = [p.returncode, (p.stdout + p.stderr).strip()[-120:]]
        if backups:
            rd = os.path.join(w, "restored")
            p = subprocess.run([new, "admin", "restore", os.path.join(bdir, backups[0]), "--data", rd],
                               capture_output=True, text=True)
            r["restore"] = [p.returncode, (p.stderr.strip().splitlines() or [""])[-1][:160]]

        srv, base = start(new, data, ["--history-by", "site"], procs)
        stop(srv)
        r["once"] = sorted(os.listdir(bdir)) == backups

        m = os.path.join(data, "data-format.json")
        v = dict(r["marker"], data_format=99, written_by="9.0.0 (commit future)")
        with open(m, "w") as f:
            json.dump(v, f)
        d0 = tree_digest(data)
        p = subprocess.run([new, "serve", "--quiet", "--listen", "127.0.0.1:0", "--data", data],
                           capture_output=True, text=True, timeout=60)
        r["newer_refused"] = [p.returncode, p.stderr.strip()[-240:]]
        p2 = subprocess.run([new, "admin", "token", "--data", data, "--name", "x"], capture_output=True, text=True)
        r["admin_refused"] = [p2.returncode, "data format 99" in p2.stderr]
        r["unchanged"] = tree_digest(data) == d0
    finally:
        for p in procs:
            if p.poll() is None:
                p.kill()
        subprocess.run(["git", "worktree", "remove", "--force", tree], cwd=ROOT)
        shutil.rmtree(w, ignore_errors=True)
    ok = (r.get("old_config") == 201 and r.get("old_rule") == 201 and r.get("old_marker") is False
          and bool(r.get("upgrade_line")) and len(r.get("backups", [])) == 1
          and r.get("marker", {}).get("data_format") == 1 and all(r.get("same", {"x": False}).values())
          and r["counts"]["devices"] > 0 and r["history"][1][0] >= r["history"][0][0] > 0
          and r["history"][1][1] == r["history"][0][1]
          and r["log_prefix"] and r["verify"][0] == 0 and r.get("restore", [1])[0] == 0 and r["once"]
          and r["newer_refused"][0] != 0
          and "data format 99, written by edgeslot-fleet 9.0.0" in r["newer_refused"][1]
          and r["admin_refused"][0] != 0 and r["admin_refused"][1] and r.get("unchanged") is True)
    r["ok"] = bool(ok)
    text = json.dumps({"machine": "x86_64 container (x86; board: not measured)", "step": "faz-34/02", **r},
                      indent=1, ensure_ascii=False)
    print(text)
    if a.out:
        with open(a.out, "w") as f:
            f.write(text + "\n")
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
