#!/usr/bin/env python3
"""Phase 3 gate (faz-3/06), on virtual hardware (D-049): only the release
files, used the way the docs say, on every target this machine can run.

Per target, scripts/gate_faz3.sh: install.sh --with-examples, the example
chain, a good and a bad plugin update, a runtime update in place, uninstall
and purge. On x86_64 and i686 also the README quick start (doc_check.py)
with the installed edgeslotd; the busybox VMs have no Python for it.

  x86_64   natively
  i686     natively on the x86_64 kernel (setarch i686)
  armv7    qemu-system VM, Debian 5.10 kernel, 512 MB and 128 MB
  aarch64  qemu-system VM, Debian 5.10 kernel, 512 MB

Release files are built with a throwaway signing key; nothing is published
(D-062). VM timings are emulated; board columns stay "not measured".

Usage: python3 scripts/gate_faz3.py [--out results/<date>-gate-faz3.json] [--skip-vm]
"""
import argparse
import json
import os
import platform
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CHECKS = ["install", "version_known", "chain_runs", "plugin_update_kept", "plugin_bad_rolled_back",
          "runtime_update_kept", "chain_after_updates", "uninstall_keeps_plugins", "purge"]


def parse(out):
    checks = [{"name": l.split()[1], "ok": l.startswith("PASS")}
              for l in out.splitlines() if l.startswith(("PASS ", "FAIL "))]
    summ = next((l for l in out.splitlines() if l.startswith("gate3 ")), "")
    return checks, dict(kv.split("=", 1) for kv in summ.split()[1:] if "=" in kv)


def native(arch, dist, key, work):
    pre = ["setarch", "i686"] if arch == "i686" else []
    p = subprocess.run(pre + ["sh", "scripts/gate_faz3.sh", dist, key], cwd=ROOT,
                       capture_output=True, text=True, timeout=600)
    checks, summ = parse(p.stdout)
    if p.returncode != 0:
        sys.stderr.write(p.stdout[-3000:])
    # The README quick start with the released binary.
    prefix = os.path.join(work, f"qs-{arch}")
    inst = subprocess.run(pre + ["sh", "scripts/install.sh", "--from", dist, "--prefix", prefix],
                          cwd=ROOT, capture_output=True, text=True)
    binary = os.path.join(prefix, "var/lib/edgeslot/runtime/edgeslotd/current")
    qs = subprocess.run(pre + [sys.executable, "scripts/doc_check.py", "--bin-dir", binary, "README.md"],
                        cwd=ROOT, capture_output=True, text=True, timeout=300)
    checks.append({"name": "readme_quick_start", "ok": inst.returncode == 0 and qs.returncode == 0})
    if qs.returncode != 0:
        sys.stderr.write(inst.stderr[-1000:] + qs.stdout[-2000:])
    return result(checks, summ, p.returncode)


def vm(arch, mem):
    out = os.path.join(tempfile.gettempdir(), f"gate-faz3-vm-{arch}-{mem}.json")
    if os.path.exists(out):
        os.remove(out)
    p = subprocess.run(["bash", "scripts/vm_run.sh", arch, "--mem", str(mem), "--gate3", "--out", out], cwd=ROOT)
    if p.returncode != 0 or not os.path.exists(out):
        return {"passed": False, "error": f"vm_run.sh exit {p.returncode}"}
    r = json.load(open(out))
    checks = [{"name": n.split()[1], "ok": n.startswith("PASS")}
              for n in r.get("notes", []) if n.startswith(("PASS ", "FAIL "))]
    res = result(checks, r.get("gate3", {}), r.get("gate3_exit", 1))
    res["mem_total_kb"] = r.get("mem_total_kb")
    res["readme_quick_start"] = "not run: no Python in the busybox VM (runs on x86_64/i686)"
    return res


def result(checks, summ, rc):
    names = {c["name"] for c in checks}
    missing = [n for n in CHECKS if n not in names]
    return {"passed": rc == 0 and not missing and all(c["ok"] for c in checks),
            "checks": checks, "missing": missing, **summ}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--skip-vm", action="store_true")
    a = ap.parse_args()
    work = tempfile.mkdtemp(prefix="gate-faz3-")
    os.chmod(work, 0o755)
    es = os.path.join(ROOT, "target/release/edgeslotd")
    subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslotd"], cwd=ROOT, check=True)
    subprocess.run([es, "keygen", os.path.join(work, "gate")], check=True, capture_output=True)
    key, dist = os.path.join(work, "gate.key"), os.path.join(work, "dist")
    subprocess.run(["bash", "scripts/release.sh", "--key", key, "--out", dist, "--targets",
                    "x86_64-unknown-linux-musl i686-unknown-linux-musl"], cwd=ROOT, check=True,
                   stdout=subprocess.DEVNULL)
    runs = {"x86_64": native("x86_64", dist, key, work), "i686": native("i686", dist, key, work)}
    if not a.skip_vm:
        runs["armv7-vm-512mb"] = vm("armv7", 512)
        runs["armv7-vm-128mb"] = vm("armv7", 128)
        runs["aarch64-vm-512mb"] = vm("aarch64", 512)
    print(f"{'run':18} {'pass':5} {'install':>8} {'rss':>8} {'rt upd':>8}  failed checks")
    for name, r in runs.items():
        failed = [c["name"] for c in r.get("checks", []) if not c["ok"]] + r.get("missing", [])
        print(f"{name:18} {str(r.get('passed')):5} {r.get('install_ms', '-'):>6}ms "
              f"{r.get('rss_kb', '-'):>6}KB {r.get('runtime_update_ms', '-'):>6}ms  "
              f"{', '.join(failed) or r.get('error', '-')}")
    res = {
        "bench": "gate-faz3",
        "host": f"{platform.machine()} {platform.release()} (development machine)",
        "board": "not measured (D-045, D-049)",
        "note": "install_ms/start_ms/runtime_update_ms in VMs are emulated; runtime_update_ms "
                "includes the 5 s trial of the test package",
        "passed": all(r.get("passed") for r in runs.values()),
        "runs": runs,
    }
    if a.out:
        with open(a.out, "w") as f:
            f.write(json.dumps(res) + "\n")
    print("gate-faz3:", "PASS" if res["passed"] else "FAIL")
    sys.exit(0 if res["passed"] else 1)


if __name__ == "__main__":
    main()
