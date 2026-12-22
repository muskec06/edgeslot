#!/usr/bin/env python3
"""A release key handed over to three devices, with the real binaries (faz-36/02).

One HTTP repository served from here, three devices, each its own trust
folder (holding the old key), cache and package root, updated by
`edgeslot agent --once` as the update service does:

  0. meter 1.0.0 signed by the old key reaches every device
  1. `edgeslot repo keys --add-key new.pub`, signed by both keys; meter
     1.1.0 and the index signed by both; d3 is away. d1 and d2 trust the
     new key (their reports list both key ids) and run 1.1.0
  2. `repo keys --revoke-key old.pub`, signed by both; meter 1.2.0 and the
     index signed by the new key only. All three, d3 included, trust only
     the new key and run 1.2.0
  3. revocation: a package signed by the old key only does not install on
     any device, even with the old .pub copied back into the trust folder
  4. a second key trusted by d1 (a package repository's own) signs a list
     revoking the release key: not applied; then the list is held back:
     both are errors in d1's report

Usage: python3 scripts/key_handover_check.py [--bin-dir target/release] [--out results/<file>.json]
"""
import argparse
import functools
import http.server
import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        pass


def run(cmd, ok=True):
    p = subprocess.run(cmd, capture_output=True, text=True)
    if ok and p.returncode != 0:
        sys.exit(f"key_handover_check: {' '.join(cmd)}: {p.stderr.strip()}")
    return p


def key_id(pub):
    return open(pub).read().split()[1][:16]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin-dir", default=os.path.join(ROOT, "target", "release"))
    ap.add_argument("--out")
    a = ap.parse_args()
    run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool",
         "--bin", "edgeslotd", "--bin", "edgeslot", "--manifest-path", os.path.join(ROOT, "Cargo.toml")])
    es, tool = (os.path.join(a.bin_dir, b) for b in ("edgeslotd", "edgeslot"))
    w = tempfile.mkdtemp(prefix="es-keys-")
    checks, notes = {}, []
    try:
        old, new = os.path.join(w, "release"), os.path.join(w, "release-2027")
        run([es, "keygen", old])
        run([es, "keygen", new, "--comment", "release 2027"])
        old_id, new_id = key_id(old + ".pub"), key_id(new + ".pub")
        repo = os.path.join(w, "repo")
        os.makedirs(repo)

        def pkg(version, *keys):
            src = os.path.join(w, f"src-{version}")
            os.makedirs(src)
            with open(os.path.join(src, "slot.toml"), "w") as f:
                f.write(f'name = "meter"\nversion = "{version}"\nexec = "run.sh"\n')
            with open(os.path.join(src, "run.sh"), "w") as f:
                f.write("#!/bin/sh\nexec sleep 3600\n")
            os.chmod(os.path.join(src, "run.sh"), 0o755)
            out = os.path.join(w, f"meter-{version}.slot")
            signs = [x for k in keys for x in ("--sign", k + ".key")]
            run([es, "pack", src, "-o", out] + signs)
            return out, signs

        def publish(version, *keys):
            out, signs = pkg(version, *keys)
            run([tool, "repo", "add", repo, out] + signs)
            return out

        srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=repo))
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        url = f"http://127.0.0.1:{srv.server_address[1]}/"
        reports = os.path.join(w, "reports")
        devs = {}
        for d in ("d1", "d2", "d3"):
            t = os.path.join(w, d, "trusted")
            os.makedirs(t)
            shutil.copy(old + ".pub", os.path.join(t, "release.pub"))
            devs[d] = t

        def agent(d):
            p = run([tool, "agent", "--repo", url, "--once", "--want", "meter", "--device", d,
                     "--trust", devs[d], "--cache", os.path.join(w, d, "cache"),
                     "--root", os.path.join(w, d, "slots"), "--report", reports], ok=False)
            rep = json.load(open(os.path.join(reports, f"{d}.json")))
            running = {s["name"]: s["running"] for s in rep["slots"]}.get("meter")
            return p.returncode, rep["trusted_keys"], running, p.stderr

        publish("1.0.0", old)
        step0 = {d: agent(d) for d in devs}
        checks["0_all_run_1.0.0_with_the_old_key"] = all(
            r[0] == 0 and r[1] == [old_id] and r[2] == "1.0.0" for r in step0.values())

        run([tool, "repo", "keys", repo, "--add-key", new + ".pub", "--comment", "release 2027",
             "--sign", old + ".key", "--sign", new + ".key"])
        both_pkg = publish("1.1.0", old, new)
        signed = run([es, "inspect", both_pkg]).stdout
        checks["1_package_signed_by_both"] = old_id in signed and new_id in signed
        step1 = {d: agent(d) for d in ("d1", "d2")}
        checks["1_d1_d2_trust_both_and_run_1.1.0"] = all(
            r[0] == 0 and sorted(r[1]) == sorted([old_id, new_id]) and r[2] == "1.1.0"
            for r in step1.values())
        notes += [f"{d}: {m}" for d, r in step1.items() for m in r[3].splitlines() if "key" in m]

        run([tool, "repo", "keys", repo, "--revoke-key", old + ".pub", "--comment", "handed over",
             "--sign", old + ".key", "--sign", new + ".key"])
        publish("1.2.0", new)
        step2 = {d: agent(d) for d in devs}
        checks["2_all_three_trust_only_the_new_key_and_run_1.2.0"] = all(
            r[0] == 0 and r[1] == [new_id] and r[2] == "1.2.0" for r in step2.values())
        checks["2_d3_away_for_step_1_caught_up"] = step2["d3"][1] == [new_id]
        notes += [f"{d}: {m}" for d, r in step2.items() for m in r[3].splitlines() if "key" in m]

        bad, _ = pkg("9.0.0", old)
        refused = {}
        for d, t in devs.items():
            shutil.copy(old + ".pub", os.path.join(t, "release.pub"))  # an old installer run
            p = run([es, "install", bad, "--root", os.path.join(w, d, "slots"), "--trust", t], ok=False)
            refused[d] = p.returncode != 0 and "trusted" in p.stderr
        checks["3_old_key_package_refused_everywhere"] = all(refused.values())

        repo_key = os.path.join(w, "repo-key")
        run([es, "keygen", repo_key])
        os.remove(os.path.join(devs["d1"], "release.pub"))
        shutil.copy(repo_key + ".pub", os.path.join(devs["d1"], "repo.pub"))
        good = {f: open(os.path.join(repo, f)).read() for f in ("keys", "keys.sig")}
        for f in good:
            os.remove(os.path.join(repo, f))
        for _ in range(3):  # a serial above the one applied
            run([tool, "repo", "keys", repo, "--add-key", repo_key + ".pub", "--sign", repo_key + ".key"])
        run([tool, "repo", "keys", repo, "--revoke-key", new + ".pub", "--sign", repo_key + ".key"])

        def told(what):
            _, trusted, running, _ = agent("d1")
            errors = json.load(open(os.path.join(reports, "d1.json")))["errors"]
            return new_id in trusted and running == "1.2.0" and any(what in e for e in errors)

        checks["4_another_trusted_key_cannot_revoke_the_release_key"] = told("related")
        for f in good:
            os.remove(os.path.join(repo, f))
        checks["4_a_list_held_back_is_reported"] = told("no key list any more")
        srv.shutdown()
    finally:
        shutil.rmtree(w, ignore_errors=True)  # our own mkdtemp folder
    res = {"step": "faz-36/02-imza-anahtari-devri",
           "machine": "x86_64 container, real binaries, one HTTP repository; board: not measured",
           "devices": 3, "checks": checks, "passed": all(checks.values()), "agent_messages": notes}
    text = json.dumps(res, indent=2, ensure_ascii=False)
    print(text)
    if a.out:
        with open(a.out, "w") as f:
            f.write(text + "\n")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
