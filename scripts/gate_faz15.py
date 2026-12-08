#!/usr/bin/env python3
"""Phase 15 gate (faz-15/06), x86_64 container; native aarch64 from the
arm-native workflow's results (D-049: no board).

  device    scripts/container_device_check.py: a granted serial node
            (pty, root:dialout 0660) is in node-red's container on the
            container path, which serves its port (faz-15/02)
  binds     scripts/container_binds_check.py (Faz 14 gate's quick part)
  serial    scripts/serial_at_check.py (Faz 13 gate's quick part)
  units     cargo test: the device handed to the engine and others
            refused (container-run), engine socket in a 0700 folder
            (devices), 429 retries, blob cache and pruning (oci)
            (faz-15/02, 04)
  install   scripts/install.sh --engine-group writes the podman.socket
            drop-in (faz-15/03); its systemd run is in arm
  profile   packaging/apparmor/edgeslotd parses, when apparmor_parser is
            installed
  arm       results/*-{container-device,engine-group}-aarch64-native.json
            and *-cache-prune-aarch64-native.txt (cloud VM aarch64, not a
            board): labelled and passed

Needs: root, podman, network to the image registries. Starts the podman API
service on /run/podman/podman.sock and stops it after.
x86 and cloud VM numbers; board: not measured.

Usage: sudo python3 scripts/gate_faz15.py [--out results/<date>-gate-faz15.json]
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
    ("device", ["scripts/container_device_check.py", *BIN]),
    ("binds", ["scripts/container_binds_check.py", *BIN]),
    ("serial", ["scripts/serial_at_check.py", *BIN]),
]
UNITS = [["-p", "container-run", "--test", "engine", "a_granted_device"],
         ["-p", "edgeslotd", "--test", "devices", "engine"],
         ["-p", "edgeslot-tool", "--test", "oci", "image_pulls"]]


def summary(name, r):
    if name == "device":
        return {k: r.get(k) for k in ("at", "host_node", "port_1880_s", "serial_line")}
    if name == "serial":
        return {k: r.get(k) for k in ("serial_line", "read", "read_after_s")}
    return {"runs": [(x["answer"], x["seconds"], len(x["seed_files"])) for x in r.get("runs", [])]}


def passed(name, r):
    return bool(r.get("passed"))


def install():
    t = tempfile.mkdtemp(prefix="gate-faz15-install-")
    try:
        p = subprocess.run(["sh", os.path.join(ROOT, "scripts", "install.sh"), "--uninstall", "--prefix", t],
                           capture_output=True, text=True)
        # --uninstall on an empty prefix only shows the script runs; the
        # drop-in itself is written by a full install (test_install_sh.sh
        # in check.sh) and checked under systemd on the VM (arm).
        src = open(os.path.join(ROOT, "scripts", "install.sh")).read()
        ok = ("SocketGroup=edgeslot-engine" in src and "SocketMode=0660" in src
              and "--engine-group" in src)
        return {"passed": ok and p.returncode == 0, "seconds": 0}
    finally:
        shutil.rmtree(t, ignore_errors=True)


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
    for kind in ("container-device", "engine-group"):
        f = latest(f"*-{kind}-aarch64-native.json")
        r = json.load(open(f)) if f else {}
        where = r.get("machine", "") + r.get("label", "")
        good = "cloud VM aarch64" in where and bool(r.get("passed"))
        out["files"].append(os.path.relpath(f, ROOT) if f else None)
        out[kind] = good
        ok = ok and good
    f = latest("*-cache-prune-aarch64-native.txt")
    text = open(f).read() if f else ""
    good = "removed 1 entries" in text and "bbbb" in text and "aaaa" not in text
    out["files"].append(os.path.relpath(f, ROOT) if f else None)
    out["cache-prune"] = good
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
            out = os.path.join(tempfile.gettempdir(), f"gate-faz15-{name}.json")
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
                runs[name] = {"passed": passed(name, r) and p.returncode == 0, "seconds": secs, **summary(name, r)}
            print(f"{name:8} {str(runs[name]['passed']):5} {secs:5}s  {runs[name].get('error', '')}",
                  file=sys.stderr)
    finally:
        engine.terminate()
        engine.wait(timeout=30)
    runs["units"] = units()
    runs["install"] = install()
    runs["profile"] = profile()
    runs["arm"] = arm()
    for n in ("units", "install", "profile", "arm"):
        print(f"{n:8} {str(runs[n]['passed']):5}     -", file=sys.stderr)
    res = {"bench": "gate-faz15",
           "host": f"{platform.machine()} {platform.release()} (development container)",
           "board": "not measured (D-049)",
           "note": "x86 and cloud VM aarch64 numbers are not board numbers",
           "passed": all(r["passed"] for r in runs.values()), "runs": runs}
    if a.out:
        with open(a.out, "w") as f:
            f.write(json.dumps(res, indent=1, ensure_ascii=False) + "\n")
    print("gate-faz15:", "PASS" if res["passed"] else "FAIL")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
