#!/usr/bin/env python3
"""Phase 14 gate (faz-14/06), x86_64 container; native aarch64 from the
arm-native workflow's results (D-049: no board).

  binds     scripts/container_binds_check.py: node-red on the container
            path serves a flow of its bound folder, twice (faz-14/03)
  survey    scripts/compose_survey.py --container --mirror: at least 5
            services imported and 5 running, grafana and node-red among
            them, every other one explained (faz-14/02, 04)
  units     cargo test: the engine socket in a 0700 folder (devices,
            root), 429 retries and the blob cache (oci) (faz-14/02, 04)
  serial    scripts/serial_at_check.py (Faz 13 gate's quick part)
  profile   packaging/apparmor/edgeslotd parses, when apparmor_parser is
            installed
  arm       results/*-{container-binds,compose-survey-container-faz14,
            serial-at}-aarch64-native.json (cloud VM aarch64, not a
            board): labelled and passed; the survey at 5 imported, 4 running

Needs: root, podman, network to the image registries. Starts the podman API
service on /run/podman/podman.sock for the survey and stops it after.
x86 and cloud VM numbers; board: not measured.

Usage: sudo python3 scripts/gate_faz14.py [--out results/<date>-gate-faz14.json]
"""
import argparse
import glob
import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BIN = ["--bin-dir", "target/release"]
SOCK = "/run/podman/podman.sock"

RUNS = [
    ("binds", ["scripts/container_binds_check.py", *BIN]),
    ("survey", ["scripts/compose_survey.py", *BIN, "--container", "--mirror", "mirror.gcr.io", "--secs", "90"]),
    ("serial", ["scripts/serial_at_check.py", *BIN]),
]
UNITS = [["-p", "edgeslotd", "--test", "devices", "engine"],
         ["-p", "edgeslot-tool", "--test", "oci", "image_pulls"]]


def explained(sv):
    if sv.get("state") == "running" and sv.get("restarts") == 0:
        return True
    return bool(sv.get("error") or sv.get("log_tail") or sv.get("detail"))


def services(r):
    return {n: sv for st in r.get("stacks", {}).values() for n, sv in st["services"].items()}


def survey_ok(r, imported, running, need=()):
    svs = services(r)
    ok = (r.get("imported", 0) >= imported and r.get("running_no_restart", 0) >= running
          and all(explained(sv) for sv in svs.values()))
    return ok and all(svs.get(n, {}).get("state") == "running" for n in need)


def summary(name, r):
    if name == "survey":
        return {**{k: r.get(k) for k in ("services", "imported", "running_no_restart", "serving_all_ports")},
                "states": {n: (sv.get("kind"), sv.get("state")) for n, sv in services(r).items()}}
    if name == "serial":
        return {k: r.get(k) for k in ("serial_line", "read", "read_after_s")}
    return {"runs": [(x["answer"], x["seconds"], len(x["seed_files"])) for x in r.get("runs", [])]}


def passed(name, r):
    if name == "survey":
        return survey_ok(r, 5, 5, ("grafana", "node-red", "influxdb"))
    return bool(r.get("passed"))


def profile():
    if not shutil.which("apparmor_parser"):
        return {"passed": True, "seconds": 0, "note": "apparmor_parser not installed: not checked"}
    p = subprocess.run(["apparmor_parser", "-Q", "-K", os.path.join(ROOT, "packaging", "apparmor", "edgeslotd")],
                       capture_output=True, text=True)
    return {"passed": p.returncode == 0, "seconds": 0, "parser": p.stderr.strip()[-200:]}


def arm():
    out, ok = {"seconds": 0, "files": []}, True
    for kind in ("container-binds", "compose-survey-container-faz14", "serial-at"):
        files = sorted(glob.glob(os.path.join(ROOT, "results", f"*-{kind}-aarch64-native.json")))
        r = json.load(open(files[-1])) if files else {}
        good = "cloud VM aarch64" in r.get("machine", "") and (
            survey_ok(r, 5, 4, ("grafana",)) if kind.startswith("compose") else bool(r.get("passed")))
        out["files"].append(os.path.relpath(files[-1], ROOT) if files else None)
        out[kind] = good
        ok = ok and good
    out["passed"] = ok
    return out


def units():
    out, ok, t0 = {"tests": []}, True, time.monotonic()
    for args in UNITS:
        p = subprocess.run(["cargo", "test", "-q", *args], cwd=ROOT, capture_output=True, text=True)
        line = next((l for l in p.stdout.splitlines() if l.startswith("test result")), p.stderr[-200:])
        out["tests"].append((" ".join(args), line))
        ok = ok and p.returncode == 0 and " 1 passed" in line
    out["passed"], out["seconds"] = ok, round(time.monotonic() - t0)
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    a = ap.parse_args()
    subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool",
                    "-p", "container-run"], cwd=ROOT, check=True)
    os.makedirs(os.path.dirname(SOCK), exist_ok=True)
    engine = subprocess.Popen(["podman", "system", "service", "--time=0", f"unix://{SOCK}"],
                              stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(3)
    runs = {}
    try:
        for name, cmd in RUNS:
            out = os.path.join(tempfile.gettempdir(), f"gate-faz14-{name}.json")
            if os.path.exists(out):
                os.remove(out)
            t0 = time.monotonic()
            p = subprocess.run([sys.executable, *cmd, "--out", out], cwd=ROOT, capture_output=True, text=True,
                               timeout=5400)
            secs = round(time.monotonic() - t0)
            if not os.path.exists(out):
                runs[name] = {"passed": False, "seconds": secs,
                              "error": f"exit {p.returncode}: {p.stderr.strip()[-400:]}"}
            else:
                r = json.load(open(out))
                # The survey exits non-zero when a service does not run; its bar is passed().
                rc_ok = p.returncode == 0 or name == "survey"
                runs[name] = {"passed": passed(name, r) and rc_ok, "seconds": secs, **summary(name, r)}
            print(f"{name:8} {str(runs[name]['passed']):5} {secs:5}s  {runs[name].get('error', '')}",
                  file=sys.stderr)
    finally:
        engine.terminate()
        engine.wait(timeout=30)
    runs["units"] = units()
    runs["profile"] = profile()
    runs["arm"] = arm()
    for n in ("units", "profile", "arm"):
        print(f"{n:8} {str(runs[n]['passed']):5}     -", file=sys.stderr)
    res = {"bench": "gate-faz14",
           "host": f"{platform.machine()} {platform.release()} (development container)",
           "board": "not measured (D-049)",
           "note": "x86 and cloud VM aarch64 numbers are not board numbers",
           "passed": all(r["passed"] for r in runs.values()), "runs": runs}
    if a.out:
        with open(a.out, "w") as f:
            f.write(json.dumps(res, indent=1, ensure_ascii=False) + "\n")
    print("gate-faz14:", "PASS" if res["passed"] else "FAIL")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
