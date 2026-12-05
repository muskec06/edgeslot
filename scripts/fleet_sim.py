#!/usr/bin/env python3
"""Pull-update scenario with N virtual x86 devices (faz-4/05).

Each device is its own package roots, its own `edgeslotd run` (started
through the runtime's `current` link, as the service does) and its own
`edgeslot agent`, all polling one HTTP repository served from here. The
first --canary devices are on the canary channel.

  1. meter 1.0.0 (stable) reaches every device
  2. meter 1.1.0 (good) on canary -> canary devices keep it; promote with
     --reports -> every device runs it; spread time measured
  3. meter 1.2.0 (crashes) on canary -> rolled back on canary devices,
     not installed again, promote refused, stable devices never see it
  4. runtime update through the same path (canary, then promoted)
  5. meter 1.3.0 passes probation but crashes every 4 s (canary) -> the
     restarts reach the reports through edgeslotd's run.json, promote
     --max-restarts 1 refuses it (faz-6/04); report size measured

With --vm armv7|aarch64 one more canary device runs in a full-system ARM VM
(scripts/vm_fleet.sh): it reaches the repository over qemu's user network
and uploads its report with HTTP PUT; the packages then carry both
architectures. Its timings are emulated.

With --oci the repository is a registry namespace instead (registry:2 in
Docker, `oci+http://127.0.0.1:<port>/fleet`, faz-6/03): `repo add/promote`
and the agents use it; the signed index is an artifact there. Byte counts
then cover only the reports.

Usage: python3 scripts/fleet_sim.py [--devices 20] [--canary 4] [--every 1]
       [--bin-dir target/release] [--vm armv7|aarch64 | --oci] [--out results/<file>.json]
"""
import argparse
import functools
import http.server
import json
import os
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


class Counter:
    def __init__(self):
        self.lock = threading.Lock()
        self.bytes = 0
        self.requests = 0

    def snap(self):
        with self.lock:
            return self.bytes, self.requests


def serve(directory, counter, reports):
    class Handler(http.server.SimpleHTTPRequestHandler):
        def do_PUT(self):
            # Device reports: PUT /reports/<device>.json
            name = self.path[len("/reports/"):] if self.path.startswith("/reports/") else ""
            n = int(self.headers.get("Content-Length", 0))
            body = self.rfile.read(n)
            if not name.endswith(".json") or "/" in name or name.startswith("."):
                self.send_response(403)
            else:
                tmp = os.path.join(reports, "." + name)
                with open(tmp, "wb") as f:
                    f.write(body)
                os.replace(tmp, os.path.join(reports, name))
                self.send_response(201)
            self.send_header("Content-Length", "0")
            self.end_headers()

        def copyfile(self, src, dst):
            data = src.read()
            dst.write(data)
            with counter.lock:
                counter.bytes += len(data)

        def send_head(self):
            with counter.lock:
                counter.requests += 1
            return super().send_head()

        def log_message(self, *a):
            pass

    h = functools.partial(Handler, directory=directory)
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), h)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    return srv


def run(cmd, **kw):
    return subprocess.run(cmd, check=True, capture_output=True, text=True, **kw)


def rss_kb(pid):
    try:
        with open(f"/proc/{pid}/status") as f:
            for line in f:
                if line.startswith("VmRSS:"):
                    return int(line.split()[1])
    except OSError:
        pass
    return 0


def link(path):
    try:
        return os.readlink(path)
    except OSError:
        return None


def status(slot):
    try:
        with open(os.path.join(slot, "update.json")) as f:
            return json.load(f)
    except (OSError, ValueError):
        return {}


def wait(pred, timeout, what):
    t0 = time.monotonic()
    while time.monotonic() - t0 < timeout:
        if pred():
            return time.monotonic() - t0
        time.sleep(0.1)
    raise SystemExit(f"fleet_sim: timed out waiting for {what}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--devices", type=int, default=20)
    ap.add_argument("--canary", type=int, default=4)
    ap.add_argument("--every", type=int, default=1)
    ap.add_argument("--bin-dir")
    ap.add_argument("--vm", choices=["armv7", "aarch64"])
    ap.add_argument("--oci", action="store_true")
    ap.add_argument("--out")
    a = ap.parse_args()
    if a.oci and a.vm:
        ap.error("--oci and --vm are not combined")
    vm_target = {"armv7": "armv7-unknown-linux-musleabihf", "aarch64": "aarch64-unknown-linux-musl"}.get(a.vm)
    if vm_target:
        run(["cargo", "build", "-q", "--release", "--target", vm_target, "-p", "edgeslotd", "-p", "edgeslot-tool",
             "--bin", "edgeslotd", "--bin", "edgeslot-testee", "--bin", "edgeslot"], cwd=ROOT)
        vm_bins = os.path.join(ROOT, "target", vm_target, "release")
    slow = 900 if a.vm else 60  # an emulated device boots and runs slowly

    if a.bin_dir:
        bins = os.path.abspath(a.bin_dir)
    else:
        run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool",
             "--bin", "edgeslotd", "--bin", "edgeslot-testee", "--bin", "edgeslot"], cwd=ROOT)
        bins = os.path.join(ROOT, "target", "release")
    es, tool = os.path.join(bins, "edgeslotd"), os.path.join(bins, "edgeslot")

    w = tempfile.mkdtemp(prefix="es-fleet-")
    os.chmod(w, 0o755)  # plugins run as another user and must reach their folder
    procs = []
    checks = {}
    vm = None
    registry = None
    try:
        run([es, "keygen", "release"], cwd=w)
        trust = os.path.join(w, "trusted")
        os.makedirs(trust)
        shutil.copy(os.path.join(w, "release.pub"), trust)
        key = os.path.join(w, "release.key")
        repo = os.path.join(w, "repo")
        reports = os.path.join(w, "reports")

        testee = os.path.join(bins, "edgeslot-testee")

        def arch_bins(name):
            b = ["--bin", os.path.join(bins, name)]
            return b + ["--bin", os.path.join(vm_bins, name)] if vm_target else b

        def meter(version, good=True, args=None):
            # The plugin is the runtime's test binary (sandboxed plugins see
            # no /bin/sh); the bad version crashes 200 ms after start.
            src = os.path.join(w, f"meter-{version}")
            os.makedirs(src)
            args = args or ('["sleep"]' if good else '["crash", "200"]')
            with open(os.path.join(src, "slot.toml"), "w") as f:
                f.write(f'name = "meter"\nversion = "{version}"\nexec = "meter"\nargs = {args}\n\n'
                        '[health]\nstable_seconds = 2\n')
            out = src + ".slot"
            run([es, "pack", src, "-o", out, *arch_bins("edgeslot-testee"), "--sign", key])
            return out

        def runtime(version):
            src = os.path.join(w, f"rt-{version}")
            os.makedirs(src)
            with open(os.path.join(src, "slot.toml"), "w") as f:
                f.write(f'name = "edgeslotd"\nversion = "{version}"\nexec = "edgeslotd"\n\n[health]\nstable_seconds = 3\n')
            out = src + ".slot"
            run([es, "pack", src, "-o", out, *arch_bins("edgeslotd"), "--sign", key])
            return out

        if a.oci:
            with socket.socket() as so:
                so.bind(("127.0.0.1", 0))
                rport = so.getsockname()[1]
            registry = subprocess.run(
                ["docker", "run", "-d", "--rm", "-p", f"127.0.0.1:{rport}:5000", "mirror.gcr.io/library/registry:2"],
                capture_output=True, text=True, check=True).stdout.strip()
            t0 = time.monotonic()
            while time.monotonic() - t0 < 30:
                try:
                    urllib.request.urlopen(f"http://127.0.0.1:{rport}/v2/", timeout=1).read()
                    break
                except OSError:
                    time.sleep(0.2)
            repo = f"oci+http://127.0.0.1:{rport}/fleet"

        def publish(pkg, channel):
            run([tool, "repo", "add", repo, pkg, "--sign", key, "--channel", channel])

        def promote(name, version, min_ok, *extra):
            return subprocess.run(
                [tool, "repo", "promote", repo, name, version, "stable", "--sign", key,
                 "--reports", reports, "--min-ok", str(min_ok), *extra],
                capture_output=True, text=True)

        rt0 = runtime("1.0.0")
        publish(meter("1.0.0"), "stable")
        publish(rt0, "stable")
        counter = Counter()
        os.makedirs(reports)
        srv = serve(w if a.oci else repo, counter, reports)
        port = srv.server_address[1]
        url = repo if a.oci else f"http://127.0.0.1:{port}/"

        devs = []
        b0 = counter.snap()
        for i in range(a.devices):
            d = os.path.join(w, f"dev{i:02d}")
            for sub in ("slots", "runtime", "state", "cache"):
                os.makedirs(os.path.join(d, sub))
            run([es, "install", rt0, "--root", os.path.join(d, "runtime"), "--trust", trust])
            channel = "canary" if i < a.canary else "stable"
            agent_cmd = [
                tool, "agent", "--repo", url, "--channel", channel, "--every", str(a.every),
                "--want", "meter", "--report", reports, "--device", f"dev{i:02d}",
                "--trust", trust, "--cache", os.path.join(d, "cache"),
                "--root", os.path.join(d, "slots"), "--runtime-root", os.path.join(d, "runtime")]
            log = open(os.path.join(d, "daemon.log"), "w")
            daemon = subprocess.Popen(
                [os.path.join(d, "runtime/edgeslotd/current/edgeslotd"), "run", os.path.join(d, "slots"),
                 "--state-dir", os.path.join(d, "state"), "--runtime-root", os.path.join(d, "runtime")],
                stdout=log, stderr=subprocess.STDOUT)
            alog = open(os.path.join(d, "agent.log"), "w")
            agent = subprocess.Popen(agent_cmd, stdout=alog, stderr=subprocess.STDOUT)
            procs += [daemon, agent]
            devs.append({"dir": d, "channel": channel, "daemon": daemon, "agent": agent})
        vm = None
        if a.vm:
            vdir = os.path.join(w, "vm")
            os.makedirs(os.path.join(vdir, "trusted"))
            shutil.copy(os.path.join(w, "release.pub"), os.path.join(vdir, "trusted"))
            shutil.copy(rt0, os.path.join(vdir, "runtime.slot"))
            console = open(os.path.join(w, "vm-console.log"), "w")
            proc = subprocess.Popen(
                ["bash", os.path.join(ROOT, "scripts/vm_fleet.sh"), a.vm, "--files", vdir,
                 "--repo", f"http://10.0.2.2:{port}/", "--report", f"http://10.0.2.2:{port}/reports/",
                 "--device", f"vm-{a.vm}", "--channel", "canary", "--every", "2"],
                stdout=console, stderr=subprocess.STDOUT, start_new_session=True)
            vm = {"name": f"vm-{a.vm}", "channel": "canary", "vm": proc}
        host_canary = [x for x in devs if x["channel"] == "canary"]
        canary = host_canary + ([vm] if vm else [])
        stable = [x for x in devs if x["channel"] == "stable"]

        def name(x):
            return x.get("name") or os.path.basename(x["dir"])

        def report(x):
            try:
                with open(os.path.join(reports, name(x) + ".json")) as f:
                    return json.load(f)
            except (OSError, ValueError):
                return {}

        def reported(x, slot, v, ok):
            return any(s["name"] == slot and s["running"] == v and
                       (not ok or ((s["status"] or {}).get("event") == "ok" and (s["status"] or {}).get("tried") == v))
                       for s in report(x).get("slots", []))

        def meter_at(x, v, ok):
            if "vm" in x:
                return reported(x, "meter", v, ok)
            slot = os.path.join(x["dir"], "slots/meter")
            s = status(slot)
            return link(os.path.join(slot, "current")) == v and (
                not ok or (s.get("event") == "ok" and s.get("tried") == v))

        def report_has(x, v):
            return reported(x, "meter", v, True)

        phases = {}
        # 1. daemons start with no plugins; the agents install meter 1.0.0
        t = wait(lambda: all(meter_at(x, "1.0.0", False) for x in devs), 60, "meter 1.0.0 everywhere")
        if vm:
            t_vm = wait(lambda: meter_at(vm, "1.0.0", False), slow, "meter 1.0.0 on the VM device")
            phases["vm_first_install_seconds"] = round(t_vm, 1)
        time.sleep(1)
        checks["started_empty_then_provisioned"] = all(x["daemon"].poll() is None for x in devs) and all(
            "waiting for installed slots" in open(os.path.join(x["dir"], "daemon.log")).read() for x in devs)
        phases["first_install"] = {"seconds_after_last_start": round(t, 2)}

        # 2. good version, canary first
        time.sleep(a.every + 1)  # the agents' "nothing new" rounds
        publish(meter("1.1.0"), "canary")
        b1 = counter.snap()
        t_c = wait(lambda: all(meter_at(x, "1.1.0", True) and report_has(x, "1.1.0") for x in canary), slow,
                   "meter 1.1.0 on canary")
        checks["stable_waits_for_promotion"] = all(meter_at(x, "1.0.0", False) for x in stable)
        p = promote("meter", "1.1.0", len(canary))
        checks["good_promotion_accepted"] = p.returncode == 0
        b2 = counter.snap()
        t_s = wait(lambda: all(meter_at(x, "1.1.0", True) for x in devs), 60, "meter 1.1.0 everywhere")
        b3 = counter.snap()
        phases["good_update"] = {
            "canary_seconds": round(t_c, 2), "spread_after_promote_seconds": round(t_s, 2),
            "bytes": b3[0] - b1[0], "requests": b3[1] - b1[1], "bytes_after_promote": b3[0] - b2[0]}

        # 3. bad version stays on canary
        bad = meter("1.2.0", good=False)
        publish(bad, "canary")

        def failed_on(x):
            return ["meter", "1.2.0"] in report(x).get("failed", [])

        t_b = wait(lambda: all(failed_on(x) for x in canary), slow, "rollback of meter 1.2.0 on canary")
        time.sleep(3 * a.every + 1)
        p = promote("meter", "1.2.0", 1)
        checks["bad_promotion_refused"] = p.returncode != 0 and "rolled back" in p.stderr
        checks["canary_back_on_good"] = all(meter_at(x, "1.1.0", False) for x in canary)
        installs = [open(os.path.join(x["dir"], "agent.log")).read().count("installed meter 1.2.0")
                    for x in host_canary]
        checks["bad_installed_once_per_canary"] = installs == [1] * len(host_canary)
        checks["stable_never_saw_bad"] = all(
            "1.2.0" not in open(os.path.join(x["dir"], "agent.log")).read() and meter_at(x, "1.1.0", True)
            for x in stable)
        phases["bad_update"] = {"rollback_seen_seconds": round(t_b, 2)}

        # 4. runtime update through the agent
        pids = [x["daemon"].pid for x in devs]
        publish(runtime("1.0.1"), "canary")

        def rt_ok(x):
            if "vm" in x:
                return reported(x, "edgeslotd", "1.0.1", True)
            slot = os.path.join(x["dir"], "runtime/edgeslotd")
            s = status(slot)
            return link(os.path.join(slot, "current")) == "1.0.1" and s.get("event") == "ok" and s.get("tried") == "1.0.1"

        t_rc = wait(lambda: all(rt_ok(x) for x in canary), max(90, slow), "runtime 1.0.1 on canary")
        wait(lambda: promote("edgeslotd", "1.0.1", len(canary)).returncode == 0, 30, "runtime reports")
        t_rs = wait(lambda: all(rt_ok(x) for x in devs), 90, "runtime 1.0.1 everywhere")
        checks["runtime_update_same_pid"] = all(x["daemon"].poll() is None for x in devs) and \
            [x["daemon"].pid for x in devs] == pids
        checks["plugins_back_after_runtime_update"] = all(meter_at(x, "1.1.0", False) for x in devs)
        phases["runtime_update"] = {"canary_seconds": round(t_rc, 2), "spread_after_promote_seconds": round(t_rs, 2)}
        time.sleep(2)

        # 5. a version that passes probation, then keeps crashing
        publish(meter("1.3.0", args='["crash", "4000"]'), "canary")

        def restarts(x, v):
            runs = [s.get("run") or {} for s in report(x).get("slots", []) if s["name"] == "meter"]
            return max([r.get("restarts", 0) for r in runs if r.get("version") == v] or [-1])

        t_f = wait(lambda: all(restarts(x, "1.3.0") >= 2 for x in canary), max(60, slow),
                   "restarts of meter 1.3.0 on canary")
        checks["flaky_passed_probation"] = all(meter_at(x, "1.3.0", True) for x in canary)
        p = promote("meter", "1.3.0", len(canary), "--max-restarts", "1")
        checks["flaky_promotion_refused_by_restarts"] = p.returncode != 0 and "restarted more than" in p.stderr
        checks["stable_never_saw_flaky"] = all(meter_at(x, "1.1.0", True) for x in stable)
        sizes = [os.path.getsize(os.path.join(reports, f)) for f in os.listdir(reports) if f.endswith(".json")]
        phases["flaky_update"] = {"restarts_seen_seconds": round(t_f, 2),
                                  "report_bytes_max": max(sizes), "report_bytes_median": sorted(sizes)[len(sizes) // 2]}

        agent_rss = sorted(rss_kb(x["agent"].pid) for x in devs)
        daemon_rss = sorted(rss_kb(x["daemon"].pid) for x in devs)
        bend = counter.snap()
        vm_result = None
        if vm:
            checks["vm_device_alive"] = vm["vm"].poll() is None
            lines = open(os.path.join(w, "vm-console.log"), errors="replace").read().splitlines()
            rss = [ln for ln in lines if ln.startswith("@@ rss ")]
            kernel = [ln[3:] for ln in lines if ln.startswith("@@ kernel ")]
            vm_result = {"arch": a.vm, "kernel": kernel[0] if kernel else None,
                         "last_rss_kb": rss[-1][7:] if rss else None,
                         "machine": f"qemu-system {a.vm}, 256 MB, emulated (not a board)"}
        result = {
            "step": "faz-4/05b-ajan-kurulum" if a.vm else "faz-6/04-durum-raporu" + (" (--oci, faz-6/03)" if a.oci else ""),
            "machine": f"x86_64 container ({os.uname().release}); board: ölçülmedi",
            "devices": a.devices, "canary": len(canary), "poll_seconds": a.every,
            "repository": "oci (registry:2)" if a.oci else "http",
            "phases": phases,
            "traffic_total": {"bytes": bend[0] - b0[0], "requests": bend[1] - b0[1]},
            "package_bytes": {"meter": os.path.getsize(bad), "runtime": os.path.getsize(rt0)},
            "rss_kb": {"agent_median": agent_rss[len(agent_rss) // 2], "agent_max": agent_rss[-1],
                       "edgeslotd_median": daemon_rss[len(daemon_rss) // 2], "edgeslotd_max": daemon_rss[-1]},
            "vm_device": vm_result,
            "checks": checks,
            "passed": all(checks.values()),
        }
        text = json.dumps(result, indent=2, ensure_ascii=False)
        print(text)
        if a.out:
            with open(a.out, "w") as f:
                f.write(text + "\n")
        return 0 if result["passed"] else 1
    finally:
        if vm and vm["vm"].poll() is None:
            os.killpg(vm["vm"].pid, signal.SIGTERM)
            try:
                vm["vm"].wait(10)
            except subprocess.TimeoutExpired:
                os.killpg(vm["vm"].pid, signal.SIGKILL)
        for p in procs:
            if p.poll() is None:
                p.send_signal(signal.SIGTERM)
        for p in procs:
            try:
                p.wait(5)
            except subprocess.TimeoutExpired:
                p.kill()
        if registry:
            subprocess.run(["docker", "rm", "-f", registry], capture_output=True)
        if os.environ.get("FLEET_KEEP"):
            print(f"kept {w}", file=sys.stderr)
        else:
            shutil.rmtree(w, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
