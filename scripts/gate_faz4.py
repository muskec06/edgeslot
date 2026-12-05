#!/usr/bin/env python3
"""Phase 4 gate (faz-4/08), on virtual hardware (D-049).

  chain    x86_64: a Docker image (nats, static) is imported into a signed
           package, pushed to an OCI registry (registry:2 in Docker) and
           installed from it with `edgeslot pull --install`; the same package
           goes into an HTTP repository and an agent (`--once --want`)
           installs it on a second device. Both run under `edgeslotd run`
           and must accept TCP connections on the service's port.
  fleet    scripts/fleet_sim.py: 20 x86 devices (4 canary) plus one armv7 VM
           device: staged update, the bad version stops on canary and its
           promotion is refused, runtime update in place.
  fleet64  the same with 3 x86 devices and one aarch64 VM device.
  devices  scripts/vm_devices.sh armv7 and aarch64: virtual board v2, device
           access through real kernel drivers (8250/PL011 UART, PL061 GPIO,
           Versatile I2C).

VM timings are emulated; board numbers stay "not measured".

Usage: python3 scripts/gate_faz4.py [--out results/<date>-gate-faz4.json] [--skip-vm]
Needs: docker (daemon running; images from mirror.gcr.io), qemu-system-arm/aarch64.
"""
import argparse
import functools
import http.server
import json
import os
import platform
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
IMAGE = "mirror.gcr.io/library/nats:2.10-alpine"
PORT = 4222
REGISTRY_IMAGE = "mirror.gcr.io/library/registry:2"


def sh(cmd, **kw):
    return subprocess.run(cmd, capture_output=True, text=True, **kw)


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def wait_port(port, timeout=30):
    t0 = time.monotonic()
    while time.monotonic() - t0 < timeout:
        try:
            with socket.create_connection(("127.0.0.1", port), timeout=0.2):
                return True
        except OSError:
            time.sleep(0.05)
    return False


def runs_service(es, root, state, log):
    """Start edgeslotd on a slots folder; True if the service port opens."""
    d = subprocess.Popen([es, "run", root, "--state-dir", state],
                         stdout=open(log, "w"), stderr=subprocess.STDOUT)
    try:
        return wait_port(PORT)
    finally:
        d.terminate()
        d.wait(10)
        # The port must be free for the next device.
        t0 = time.monotonic()
        while wait_port(PORT, 0.2) and time.monotonic() - t0 < 10:
            time.sleep(0.2)


def chain(work):
    es = os.path.join(ROOT, "target/release/edgeslotd")
    tool = os.path.join(ROOT, "target/release/edgeslot")
    checks, info = {}, {}
    sh([es, "keygen", "k"], cwd=work, check=True)
    trust = os.path.join(work, "trust")
    os.makedirs(trust)
    shutil.copy(os.path.join(work, "k.pub"), trust)
    key = os.path.join(work, "k.key")
    pkg = os.path.join(work, "nats.slot")
    p = sh([tool, "import", IMAGE, "-o", pkg, "--sign", key, "--arch", "x86_64"])
    checks["import"] = p.returncode == 0
    if p.returncode != 0:
        info["import_error"] = p.stderr.strip()[-300:]
        return checks, info
    info["package_bytes"] = os.path.getsize(pkg)

    # OCI: registry:2 on a free port, push, pull --install, run.
    rport = free_port()
    cid = sh(["docker", "run", "-d", "--rm", "-p", f"127.0.0.1:{rport}:5000", REGISTRY_IMAGE]).stdout.strip()
    try:
        # docker-proxy opens the port before the registry answers: wait for /v2/.
        t0 = time.monotonic()
        while time.monotonic() - t0 < 30:
            try:
                urllib.request.urlopen(f"http://127.0.0.1:{rport}/v2/", timeout=1).read()
                break
            except OSError:
                time.sleep(0.2)
        ref = f"http://127.0.0.1:{rport}/edge/nats:2.10"
        p = sh([tool, "push", pkg, ref])
        checks["oci_push"] = p.returncode == 0
        a = os.path.join(work, "dev-a")
        p = sh([tool, "pull", ref, "--install", "--trust", trust, "--cache", os.path.join(a, "cache"),
                "--root", os.path.join(a, "slots")])
        checks["oci_pull_install"] = p.returncode == 0
        if p.returncode != 0:
            info["oci_error"] = p.stderr.strip()[-300:]
        checks["oci_device_runs_imported"] = checks["oci_pull_install"] and runs_service(
            es, os.path.join(a, "slots"), os.path.join(a, "state"), os.path.join(a, "run.log"))
    finally:
        if cid:
            sh(["docker", "rm", "-f", cid])

    # HTTP repository + agent.
    repo = os.path.join(work, "repo")
    p = sh([tool, "repo", "add", repo, pkg, "--sign", key])
    checks["repo_add"] = p.returncode == 0
    handler = functools.partial(QuietHandler, directory=repo)
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    try:
        b = os.path.join(work, "dev-b")
        url = f"http://127.0.0.1:{srv.server_address[1]}"
        p = sh([tool, "agent", "--repo", url, "--once", "--want", "nats", "--trust", trust,
                "--cache", os.path.join(b, "cache"), "--root", os.path.join(b, "slots"),
                "--report", os.path.join(b, "report"), "--device", "gate-b"])
        checks["agent_installs_from_repo"] = p.returncode == 0 and os.path.isdir(os.path.join(b, "slots"))
        if p.returncode != 0:
            info["agent_error"] = p.stderr.strip()[-300:]
        checks["repo_device_runs_imported"] = checks["agent_installs_from_repo"] and runs_service(
            es, os.path.join(b, "slots"), os.path.join(b, "state"), os.path.join(b, "run.log"))
    finally:
        srv.shutdown()
    return checks, info


class QuietHandler(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        pass


def fleet(devices, canary, vm, tag):
    out = os.path.join(tempfile.gettempdir(), f"gate-faz4-{tag}.json")
    if os.path.exists(out):
        os.remove(out)
    cmd = [sys.executable, "scripts/fleet_sim.py", "--devices", str(devices), "--canary", str(canary),
           "--bin-dir", os.path.join(ROOT, "target/release"), "--out", out]
    if vm:
        cmd += ["--vm", vm]
    p = sh(cmd, cwd=ROOT, timeout=3600)
    if not os.path.exists(out):
        return {"passed": False, "error": f"fleet_sim exit {p.returncode}: {p.stderr.strip()[-300:]}"}
    r = json.load(open(out))
    keep = {k: r.get(k) for k in ("devices", "canary", "phases", "rss_kb", "vm_device", "checks", "passed")}
    return keep


def devices(arch):
    out = os.path.join(tempfile.gettempdir(), f"gate-faz4-devices-{arch}.json")
    if os.path.exists(out):
        os.remove(out)
    p = sh(["bash", "scripts/vm_devices.sh", arch, "--out", out], cwd=ROOT, timeout=3600)
    if not os.path.exists(out):
        return {"passed": False, "error": f"vm_devices exit {p.returncode}: {p.stderr.strip()[-300:]}"}
    return json.load(open(out))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--skip-vm", action="store_true")
    a = ap.parse_args()
    subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool"],
                   cwd=ROOT, check=True)
    work = tempfile.mkdtemp(prefix="gate-faz4-")
    os.chmod(work, 0o755)
    runs = {}
    try:
        t0 = time.monotonic()
        c, info = chain(work)
        runs["chain"] = {"passed": bool(c) and all(c.values()) and len(c) == 7, "checks": c, **info,
                         "seconds": round(time.monotonic() - t0, 1)}
    finally:
        shutil.rmtree(work, ignore_errors=True)
    if a.skip_vm:
        runs["fleet"] = fleet(20, 4, None, "fleet")
    else:
        runs["fleet"] = fleet(20, 4, "armv7", "fleet")
        runs["fleet64"] = fleet(3, 1, "aarch64", "fleet64")
        runs["devices-armv7"] = devices("armv7")
        runs["devices-aarch64"] = devices("aarch64")
    for name, r in runs.items():
        failed = [k for k, v in (r.get("checks") or {}).items() if v is False]
        print(f"{name:16} {str(r.get('passed')):5}  {', '.join(failed) or r.get('error', '-')}")
    res = {
        "bench": "gate-faz4",
        "host": f"{platform.machine()} {platform.release()} (development container)",
        "board": "not measured (D-049)",
        "note": "VM timings are emulated; x86 numbers are not board numbers",
        "vm": not a.skip_vm,
        "passed": all(r.get("passed") for r in runs.values()),
        "runs": runs,
    }
    if a.out:
        with open(a.out, "w") as f:
            f.write(json.dumps(res, indent=1, ensure_ascii=False) + "\n")
    print("gate-faz4:", "PASS" if res["passed"] else "FAIL")
    sys.exit(0 if res["passed"] else 1)


if __name__ == "__main__":
    main()
