#!/usr/bin/env python3
"""Phase 17 gate (faz-17/06), x86_64 container; native aarch64 from the
arm-native workflow's results (D-049: no board).

  native    scripts/native_limits_check.py on this machine: compose limits
            become the plugins' [limits]; where cgroup v2 is not delegated
            (this container) it must say why and fall back (RLIMIT_DATA:
            the 16 MB plugin cannot fill 64 MB and is restarted)
            (faz-17/04)
  limits    scripts/compose_limits_check.py (Faz 16 gate's quick part)
  serial    scripts/serial_at_check.py (Faz 13 gate's quick part)
  units     cargo test: compose variables, file secrets/configs (compose
            reader), busybox through an applet link (import), the
            never-ready dependency (supervisor) (faz-17/02, 03, 04)
  profile   packaging/apparmor/edgeslotd parses, when apparmor_parser is
            installed
  arm       results/*-{native-limits,compose-limits}-aarch64-native.json
            and *-compose-vars-aarch64-native.txt (cloud VM aarch64, not a
            board): labelled and passed; native limits measured under
            cgroup v2 (memory.max, cpu.max, OOM restarts)

Needs: root, podman, network to the image registries. Starts the podman API
service on /run/podman/podman.sock and stops it after.
x86 and cloud VM numbers; board: not measured.

Usage: sudo python3 scripts/gate_faz17.py [--out results/<date>-gate-faz17.json]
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
    ("native", ["scripts/native_limits_check.py", *BIN]),
    ("limits", ["scripts/compose_limits_check.py", *BIN]),
    ("serial", ["scripts/serial_at_check.py", *BIN]),
]
UNITS = [["-p", "edgeslot-tool", "--lib", "variables_come"],
         ["-p", "edgeslot-tool", "--lib", "file_secrets"],
         ["-p", "edgeslot-tool", "--test", "import", "busybox_is_told"],
         ["-p", "edgeslotd", "--test", "supervisor", "a_dependency_that_never"]]


def summary(name, r):
    if name == "native":
        return {k: r.get(k) for k in ("measured", "not_measured_because", "manifest_limits")} | {
            n: {k: r.get(n, {}).get(k) for k in ("state", "restarts", "last_exit", "rss_kb", "memory.max")}
            for n in ("mosquitto", "hog")}
    if name == "limits":
        return {k: r.get(k) for k in ("port_1880_s", "user", "env", "memory", "nano_cpus",
                                      "cgroup_memory_max", "mem_usage")}
    if name == "device":
        return {k: r.get(k) for k in ("at", "host_node", "port_1880_s", "serial_line")}
    if name == "serial":
        return {k: r.get(k) for k in ("serial_line", "read", "read_after_s")}
    return {"runs": [(x["answer"], x["seconds"], len(x["seed_files"])) for x in r.get("runs", [])]}


def passed(name, r):
    if name == "native" and not r.get("measured"):
        # No delegated cgroup v2 here: the reason is given, the limits are
        # in the manifests and the fallback stops the hog.
        lim = r.get("manifest_limits", {})
        hog = r.get("hog", {})
        return (bool(r.get("not_measured_because")) and "memory_mb = 64" in lim.get("mosquitto", [])
                and "cpu_percent = 50" in lim.get("mosquitto", []) and "memory_mb = 16" in lim.get("hog", [])
                and r.get("mosquitto", {}).get("state") == "running" and (hog.get("restarts") or 0) >= 1)
    return bool(r.get("passed"))


def tmp():
    """check.sh's scoping (D-132): a test binary's scratch folders land in
    the run's TMPDIR, none new under /tmp."""
    def outside():
        return {e for e in os.listdir("/tmp") if e.startswith("edgeslot-") and not e.startswith("edgeslot-check.log")}
    before = outside()
    run_tmp = tempfile.mkdtemp(prefix="es.", dir="/tmp")
    os.chmod(run_tmp, 0o1777)
    try:
        p = subprocess.run(["cargo", "test", "-q", "-p", "edgeslotd", "--test", "supervisor"], cwd=ROOT,
                           capture_output=True, text=True, env={**os.environ, "TMPDIR": run_tmp})
        inside = len(os.listdir(run_tmp))
        new = sorted(outside() - before)
    finally:
        shutil.rmtree(run_tmp, ignore_errors=True)
    return {"passed": p.returncode == 0 and inside > 0 and not new, "seconds": 0,
            "left_in_run_tmp": inside, "new_outside": new[:5]}


def profile():
    if not shutil.which("apparmor_parser"):
        return {"passed": True, "seconds": 0, "note": "apparmor_parser not installed: not checked"}
    p = subprocess.run(["apparmor_parser", "-Q", "-K", os.path.join(ROOT, "packaging", "apparmor", "edgeslotd")],
                       capture_output=True, text=True)
    return {"passed": p.returncode == 0, "seconds": 0, "parser": p.stderr.strip()[-200:]}


def latest(pattern):
    files = sorted(glob.glob(os.path.join(ROOT, "results", pattern)))
    return files[-1] if files else None


def arm():
    out, ok = {"seconds": 0, "files": []}, True
    for kind in ("native-limits", "compose-limits"):
        f = latest(f"*-{kind}-aarch64-native.json")
        r = json.load(open(f)) if f else {}
        good = "cloud VM aarch64" in r.get("machine", "") and bool(r.get("passed"))
        if kind == "native-limits":
            good = good and r.get("measured") and r.get("hog", {}).get("last_exit") == "oom"
        out["files"].append(os.path.relpath(f, ROOT) if f else None)
        out[kind] = bool(good)
        ok = ok and bool(good)
    f = latest("*-compose-vars-aarch64-native.txt")
    good = bool(f) and "test result: ok. 4 passed" in open(f).read()
    out["files"].append(os.path.relpath(f, ROOT) if f else None)
    out["compose-vars"] = good
    out["passed"] = ok and good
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
    for _ in range(30):
        if os.path.exists(SOCK):
            break
        time.sleep(1)
    runs = {}
    try:
        for name, cmd in RUNS:
            out = os.path.join(tempfile.gettempdir(), f"gate-faz17-{name}.json")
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
                rc_ok = p.returncode == 0 or (name == "native" and not r.get("measured"))
                runs[name] = {"passed": passed(name, r) and rc_ok, "seconds": secs, **summary(name, r)}
            print(f"{name:8} {str(runs[name]['passed']):5} {secs:5}s  {runs[name].get('error', '')}",
                  file=sys.stderr)
    finally:
        engine.terminate()
        engine.wait(timeout=30)
    runs["units"] = units()
    runs["tmp"] = tmp()
    runs["profile"] = profile()
    runs["arm"] = arm()
    for n in ("units", "tmp", "profile", "arm"):
        print(f"{n:8} {str(runs[n]['passed']):5}     -", file=sys.stderr)
    res = {"bench": "gate-faz17",
           "host": f"{platform.machine()} {platform.release()} (development container)",
           "board": "not measured (D-049)",
           "note": "x86 and cloud VM aarch64 numbers are not board numbers",
           "passed": all(r["passed"] for r in runs.values()), "runs": runs}
    if a.out:
        with open(a.out, "w") as f:
            f.write(json.dumps(res, indent=1, ensure_ascii=False) + "\n")
    print("gate-faz17:", "PASS" if res["passed"] else "FAIL")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
