#!/usr/bin/env python3
"""Phase 1 gate (faz-1/07), on virtual hardware (D-049): runs gate-faz1
(Modbus simulator -> modbus-reader -> mqtt-bridge -> broker under the real
edgeslotd) on every target this machine can run:

  x86_64   natively (static musl build)
  i686     natively on the x86_64 kernel
  armv7    qemu-system VM, Debian 5.10 kernel, 512 MB and 128 MB
  aarch64  qemu-system VM, Debian 5.10 kernel, 512 MB

and writes one summary. VM timings are emulated; memory figures are the
VM kernel's own accounting, not a board's. Board columns stay "not measured".

Usage: python3 scripts/gate_faz1.py [--out results/<date>-gate-faz1.json]
         [--skip-vm]  (x86 targets only, a few minutes instead of ~40)
"""
import argparse
import json
import os
import platform
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def native(target):
    subprocess.run(["cargo", "build", "-q", "--release", "--target", target, "--workspace", "--bins"],
                   cwd=ROOT, check=True)
    bins = os.path.join(ROOT, "target", target, "release")
    p = subprocess.run([os.path.join(bins, "gate-faz1")], capture_output=True, text=True, timeout=600)
    sys.stderr.write(p.stderr)
    line = next((l for l in p.stdout.splitlines() if l.startswith("{")), None)
    return json.loads(line) if line else {"passed": False, "error": p.stderr[-500:]}


def vm(arch, mem):
    out = os.path.join("/tmp", f"gate-faz1-vm-{arch}-{mem}.json")
    p = subprocess.run(["bash", "scripts/vm_run.sh", arch, "--mem", str(mem), "--out", out], cwd=ROOT)
    if p.returncode != 0 or not os.path.exists(out):
        return {"passed": False, "error": f"vm_run.sh exit {p.returncode}"}
    r = json.load(open(out))
    gate = r.get("gate") or {"passed": False, "error": "no gate output"}
    failed_tests = [t for t in r.get("tests", []) if "exit=0 " not in t]
    gate["vm_tests_failed"] = failed_tests
    gate["mem_total_kb"] = r.get("mem_total_kb")
    gate["passed"] = bool(gate.get("passed")) and not failed_tests
    return gate


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--skip-vm", action="store_true")
    a = ap.parse_args()
    runs = {}
    runs["x86_64"] = native("x86_64-unknown-linux-musl")
    runs["i686"] = native("i686-unknown-linux-musl")
    if not a.skip_vm:
        runs["armv7-vm-512mb"] = vm("armv7", 512)
        runs["armv7-vm-128mb"] = vm("armv7", 128)
        runs["aarch64-vm-512mb"] = vm("aarch64", 512)
    print(f"{'run':18} {'pass':5} {'daemon RSS':>10} {'p50/p99 ms':>12}  failed checks")
    for name, r in runs.items():
        failed = [c["name"] for c in r.get("checks", []) if not c["ok"]] + r.get("vm_tests_failed", [])
        lat = r.get("latency_ms", {})
        rss = r.get("rss_kb", {}).get("edgeslotd", "-")
        print(f"{name:18} {str(r.get('passed')):5} {str(rss) + ' KB':>10} "
              f"{str(lat.get('p50', '-')) + '/' + str(lat.get('p99', '-')):>12}  {', '.join(failed) or '-'}")
    res = {
        "bench": "gate-faz1",
        "host": f"{platform.machine()} {platform.release()} (development machine)",
        "board": "not measured (D-045, D-049)",
        "passed": all(r.get("passed") for r in runs.values()),
        "runs": runs,
    }
    if a.out:
        with open(a.out, "w") as f:
            f.write(json.dumps(res) + "\n")
    print("gate-faz1:", "PASS" if res["passed"] else "FAIL")
    sys.exit(0 if res["passed"] else 1)


if __name__ == "__main__":
    main()
