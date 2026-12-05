#!/usr/bin/env python3
"""Phase 5 gate (faz-5/06), on virtual hardware (D-049).

  glibc      scripts/import_compare.py --only fluent-bit,promtail: glibc
             images imported, run under edgeslotd, compared with Docker
  container  scripts/container_plugin.py: node-red (interpreted) run by
             podman under container-run; crash restarts only it
  agent      scripts/agent_memory.py: agent within its budget after
             installing a 64 MB member (glibc and musl builds)
  systemd    scripts/vm_init.py --distro debian
  openrc     scripts/vm_init.py --distro alpine
  phase4     scripts/gate_faz4.py --skip-vm (import -> OCI -> run, repo +
             agent, 20-device staged update): nothing regressed

Needs: docker (daemon), podman with `podman system service` on
/run/podman/podman.sock, qemu-system-x86_64, debootstrap, network to the
image registries and to deb.debian.org / dl-cdn.alpinelinux.org.
x86 and emulated-VM numbers; board: not measured.

Usage: python3 scripts/gate_faz5.py [--out results/<date>-gate-faz5.json]
"""
import argparse
import json
import os
import platform
import subprocess
import sys
import tempfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

RUNS = [
    ("glibc", ["scripts/import_compare.py", "--only", "fluent-bit,promtail"]),
    ("container", ["scripts/container_plugin.py"]),
    ("agent", ["scripts/agent_memory.py"]),
    ("systemd", ["scripts/vm_init.py", "--distro", "debian"]),
    ("openrc", ["scripts/vm_init.py", "--distro", "alpine"]),
    ("phase4", ["scripts/gate_faz4.py", "--skip-vm"]),
]


def summary(name, r):
    """The few numbers of each run worth a line in the gate result."""
    if name == "glibc":
        return {c["name"]: {"start_ms": c.get("edgeslot", {}).get("start_ms"),
                            "docker_start_ms": c.get("docker", {}).get("start_ms"),
                            "disk_mb": round(c.get("edgeslot", {}).get("disk_bytes", 0) / 1e6, 1)}
                for c in r.get("cases", [])}
    if name == "container":
        return {k: r.get(k) for k in ("start_ms", "crash_back_seconds", "rss_kb", "checks")}
    if name == "agent":
        return {x["libc"]: {"agent": x["agent"], "edgeslotd": x["edgeslotd"]} for x in r.get("runs", [])}
    if name in ("systemd", "openrc"):
        return {k: r.get(k) for k in ("distro", "install_ms", "update_after_publish_ms", "restart_ms",
                                      "rss_kb", "checks")}
    return {k: {"passed": v.get("passed")} for k, v in r.get("runs", {}).items()}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    a = ap.parse_args()
    runs = {}
    for name, cmd in RUNS:
        out = os.path.join(tempfile.gettempdir(), f"gate-faz5-{name}.json")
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
            runs[name] = {"passed": bool(r.get("passed")) and p.returncode == 0, "seconds": secs,
                          **summary(name, r)}
        print(f"{name:10} {str(runs[name]['passed']):5} {secs:5}s  {runs[name].get('error', '')}", file=sys.stderr)
    res = {"bench": "gate-faz5",
           "host": f"{platform.machine()} {platform.release()} (development container)",
           "board": "not measured (D-049)",
           "note": "VM timings are emulated (qemu TCG); x86 numbers are not board numbers",
           "passed": all(r["passed"] for r in runs.values()), "runs": runs}
    if a.out:
        with open(a.out, "w") as f:
            f.write(json.dumps(res, indent=1, ensure_ascii=False) + "\n")
    print("gate-faz5:", "PASS" if res["passed"] else "FAIL")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
