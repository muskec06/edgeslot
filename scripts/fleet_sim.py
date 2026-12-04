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

Usage: python3 scripts/fleet_sim.py [--devices 20] [--canary 4] [--every 1]
       [--bin-dir target/release] [--out results/<file>.json]
"""
import argparse
import functools
import http.server
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


class Counter:
    def __init__(self):
        self.lock = threading.Lock()
        self.bytes = 0
        self.requests = 0

    def snap(self):
        with self.lock:
            return self.bytes, self.requests


def serve(directory, counter):
    class Handler(http.server.SimpleHTTPRequestHandler):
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
    ap.add_argument("--out")
    a = ap.parse_args()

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
    try:
        run([es, "keygen", "release"], cwd=w)
        trust = os.path.join(w, "trusted")
        os.makedirs(trust)
        shutil.copy(os.path.join(w, "release.pub"), trust)
        key = os.path.join(w, "release.key")
        repo = os.path.join(w, "repo")
        reports = os.path.join(w, "reports")

        testee = os.path.join(bins, "edgeslot-testee")

        def meter(version, good=True):
            # The plugin is the runtime's test binary (sandboxed plugins see
            # no /bin/sh); the bad version crashes 200 ms after start.
            src = os.path.join(w, f"meter-{version}")
            os.makedirs(src)
            args = '["sleep"]' if good else '["crash", "200"]'
            with open(os.path.join(src, "slot.toml"), "w") as f:
                f.write(f'name = "meter"\nversion = "{version}"\nexec = "meter"\nargs = {args}\n\n'
                        '[health]\nstable_seconds = 2\n')
            out = src + ".slot"
            run([es, "pack", src, "-o", out, "--bin", testee, "--sign", key])
            return out

        def runtime(version):
            src = os.path.join(w, f"rt-{version}")
            os.makedirs(src)
            with open(os.path.join(src, "slot.toml"), "w") as f:
                f.write(f'name = "edgeslotd"\nversion = "{version}"\nexec = "edgeslotd"\n\n[health]\nstable_seconds = 3\n')
            out = src + ".slot"
            run([es, "pack", src, "-o", out, "--bin", es, "--sign", key])
            return out

        def publish(pkg, channel):
            run([tool, "repo", "add", repo, pkg, "--sign", key, "--channel", channel])

        def promote(name, version, min_ok):
            return subprocess.run(
                [tool, "repo", "promote", repo, name, version, "stable", "--sign", key,
                 "--reports", reports, "--min-ok", str(min_ok)],
                capture_output=True, text=True)

        rt0 = runtime("1.0.0")
        publish(meter("1.0.0"), "stable")
        publish(rt0, "stable")
        counter = Counter()
        srv = serve(repo, counter)
        url = f"http://127.0.0.1:{srv.server_address[1]}/"

        devs = []
        provision_s = []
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
            # Provisioning: one agent round installs the plugins, since
            # `edgeslotd run` wants at least one slot to start.
            t_prov = time.monotonic()
            run(agent_cmd + ["--once"])
            provision_s.append(time.monotonic() - t_prov)
            log = open(os.path.join(d, "daemon.log"), "w")
            daemon = subprocess.Popen(
                [os.path.join(d, "runtime/edgeslotd/current/edgeslotd"), "run", os.path.join(d, "slots"),
                 "--state-dir", os.path.join(d, "state"), "--runtime-root", os.path.join(d, "runtime")],
                stdout=log, stderr=subprocess.STDOUT)
            alog = open(os.path.join(d, "agent.log"), "w")
            agent = subprocess.Popen(agent_cmd, stdout=alog, stderr=subprocess.STDOUT)
            procs += [daemon, agent]
            devs.append({"dir": d, "channel": channel, "daemon": daemon, "agent": agent})
        canary = [x for x in devs if x["channel"] == "canary"]
        stable = [x for x in devs if x["channel"] == "stable"]

        def meter_at(x, v, ok):
            slot = os.path.join(x["dir"], "slots/meter")
            s = status(slot)
            return link(os.path.join(slot, "current")) == v and (
                not ok or (s.get("event") == "ok" and s.get("tried") == v))

        def report_has(x, v):
            try:
                with open(os.path.join(reports, os.path.basename(x["dir"]) + ".json")) as f:
                    r = json.load(f)
            except (OSError, ValueError):
                return False
            return any(s["name"] == "meter" and s["running"] == v and
                       (s["status"] or {}).get("event") == "ok" for s in r["slots"])

        phases = {}
        # 1. first install everywhere (provisioning round), daemons up
        checks["provisioned"] = all(meter_at(x, "1.0.0", False) for x in devs)
        wait(lambda: all(x["daemon"].poll() is None for x in devs), 5, "daemons")
        time.sleep(1)
        checks["daemons_running"] = all(x["daemon"].poll() is None for x in devs)
        phases["first_install"] = {"agent_round_seconds_median": round(sorted(provision_s)[len(provision_s) // 2], 3)}

        # 2. good version, canary first
        time.sleep(a.every + 1)  # the agents' "nothing new" rounds
        publish(meter("1.1.0"), "canary")
        b1 = counter.snap()
        t_c = wait(lambda: all(meter_at(x, "1.1.0", True) and report_has(x, "1.1.0") for x in canary), 60,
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
            try:
                with open(os.path.join(reports, os.path.basename(x["dir"]) + ".json")) as f:
                    return ["meter", "1.2.0"] in json.load(f)["failed"]
            except (OSError, ValueError):
                return False

        t_b = wait(lambda: all(failed_on(x) for x in canary), 60, "rollback of meter 1.2.0 on canary")
        time.sleep(3 * a.every + 1)
        p = promote("meter", "1.2.0", 1)
        checks["bad_promotion_refused"] = p.returncode != 0 and "rolled back" in p.stderr
        checks["canary_back_on_good"] = all(meter_at(x, "1.1.0", False) for x in canary)
        installs = [open(os.path.join(x["dir"], "agent.log")).read().count("installed meter 1.2.0") for x in canary]
        checks["bad_installed_once_per_canary"] = installs == [1] * len(canary)
        checks["stable_never_saw_bad"] = all(
            "1.2.0" not in open(os.path.join(x["dir"], "agent.log")).read() and meter_at(x, "1.1.0", True)
            for x in stable)
        phases["bad_update"] = {"rollback_seen_seconds": round(t_b, 2)}

        # 4. runtime update through the agent
        pids = [x["daemon"].pid for x in devs]
        publish(runtime("1.0.1"), "canary")

        def rt_ok(x):
            slot = os.path.join(x["dir"], "runtime/edgeslotd")
            s = status(slot)
            return link(os.path.join(slot, "current")) == "1.0.1" and s.get("event") == "ok" and s.get("tried") == "1.0.1"

        t_rc = wait(lambda: all(rt_ok(x) for x in canary), 90, "runtime 1.0.1 on canary")
        wait(lambda: promote("edgeslotd", "1.0.1", len(canary)).returncode == 0, 30, "runtime reports")
        t_rs = wait(lambda: all(rt_ok(x) for x in devs), 90, "runtime 1.0.1 everywhere")
        checks["runtime_update_same_pid"] = all(x["daemon"].poll() is None for x in devs) and \
            [x["daemon"].pid for x in devs] == pids
        checks["plugins_back_after_runtime_update"] = all(meter_at(x, "1.1.0", False) for x in devs)
        phases["runtime_update"] = {"canary_seconds": round(t_rc, 2), "spread_after_promote_seconds": round(t_rs, 2)}
        time.sleep(2)

        agent_rss = sorted(rss_kb(x["agent"].pid) for x in devs)
        daemon_rss = sorted(rss_kb(x["daemon"].pid) for x in devs)
        bend = counter.snap()
        result = {
            "step": "faz-4/05a-cekme-guncelleme",
            "machine": f"x86_64 container ({os.uname().release}); board: ölçülmedi",
            "devices": a.devices, "canary": len(canary), "poll_seconds": a.every,
            "phases": phases,
            "traffic_total": {"bytes": bend[0] - b0[0], "requests": bend[1] - b0[1]},
            "package_bytes": {"meter": os.path.getsize(bad), "runtime": os.path.getsize(rt0)},
            "rss_kb": {"agent_median": agent_rss[len(agent_rss) // 2], "agent_max": agent_rss[-1],
                       "edgeslotd_median": daemon_rss[len(daemon_rss) // 2], "edgeslotd_max": daemon_rss[-1]},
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
        for p in procs:
            if p.poll() is None:
                p.send_signal(signal.SIGTERM)
        for p in procs:
            try:
                p.wait(5)
            except subprocess.TimeoutExpired:
                p.kill()
        if os.environ.get("FLEET_KEEP"):
            print(f"kept {w}", file=sys.stderr)
        else:
            shutil.rmtree(w, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
