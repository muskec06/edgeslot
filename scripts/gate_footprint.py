#!/usr/bin/env python3
"""Footprint gate: runs the example chain (sensor -> filter -> logger) under the
real edgeslotd daemon on x86 and checks it end to end:

1. data correctness through the chain (outliers dropped, order kept),
2. killing one plugin restarts only that plugin, data keeps flowing,
3. a plugin without the device in its manifest cannot open it,
4. idle daemon memory <= 5 MB,
5. shutdown leaves no plugin process behind.

Needs root (private /dev per plugin, plugins run as other users).
Usage: python3 scripts/gate_footprint.py [--out results/<date>-<name>.json]
         [--prebuilt <dir>] [--machine <label>] [--no-memory]
--prebuilt uses binaries from <dir> instead of building (e.g. armv7 binaries
run through qemu-user binfmt); --no-memory records the memory check as not
measured (under emulation RSS is qemu's own).
"""
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REL = os.path.join(ROOT, "target", "release")


def opt(name):
    return sys.argv[sys.argv.index(name) + 1] if name in sys.argv else None
MAX_IDLE_RSS_KB = 5 * 1024
results = []


def check(name, ok, detail=""):
    results.append({"check": name, "ok": bool(ok), "detail": detail})
    print(f"  {'PASS' if ok else 'FAIL'}  {name}{': ' + detail if detail else ''}")


def wait(pred, timeout=15.0, what="condition"):
    end = time.time() + timeout
    while time.time() < end:
        v = pred()
        if v:
            return v
        time.sleep(0.01)
    raise TimeoutError(f"timed out waiting for {what}")


def read(path):
    try:
        with open(path) as f:
            return f.read()
    except OSError:
        return ""


def children(pid):
    out = {}
    for d in os.listdir("/proc"):
        if not d.isdigit():
            continue
        stat = read(f"/proc/{d}/stat")
        if not stat:
            continue
        ppid = int(stat.rsplit(")", 1)[1].split()[1])
        if ppid == pid:
            # Under qemu binfmt argv starts with the interpreter: take the
            # first element that names one of our binaries.
            names = [os.path.basename(a) for a in read(f"/proc/{d}/cmdline").split("\0") if a]
            ours = [n for n in names if n.startswith(("chain-", "edgeslot"))]
            out[int(d)] = (ours or names or ["?"])[0]
    return out


def rss_kb(pid):
    for line in read(f"/proc/{pid}/smaps_rollup").splitlines():
        if line.startswith("Rss:"):
            return int(line.split()[1])
    return -1


def machine():
    if opt("--machine"):
        return opt("--machine")
    model = read("/proc/device-tree/model").strip("\0").strip()
    return f"board: {model}" if model else f"{os.uname().machine} development machine, not a board"


def manifest(src, dst, exec_path, serial=None, args=None):
    with open(src) as f:
        text = f.read()
    lines = []
    for line in text.splitlines():
        if line.startswith("exec = "):
            line = f'exec = "{exec_path}"'
            if args:
                line += "\nargs = [" + ", ".join(json.dumps(a) for a in args) + "]"
        if serial and line.startswith("serial = "):
            line = f'serial = [{{ path = "{serial}", baud = 9600 }}]'
        lines.append(line)
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    with open(dst, "w") as f:
        f.write("\n".join(lines) + "\n")


def main():
    global REL
    out = opt("--out")
    if opt("--prebuilt"):
        REL = os.path.abspath(opt("--prebuilt"))
    if os.geteuid() != 0:
        print("gate_footprint: needs root (private /dev and plugin users are part of the gate)")
        return 2
    if not opt("--prebuilt"):
        print("gate_footprint: building release binaries")
        subprocess.run(
        ["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "chain-sensor",
         "-p", "chain-filter", "-p", "chain-logger"],
            cwd=ROOT, check=True)

    work = tempfile.mkdtemp(prefix="edgeslot-gate-")
    os.chmod(work, 0o755)
    plugins, state = os.path.join(work, "plugins"), os.path.join(work, "state")
    master, slave = os.openpty()
    slave_path = os.ttyname(slave)
    slots = os.path.join(ROOT, "examples", "chain", "slots")
    for name in ("sensor", "filter", "logger"):
        manifest(os.path.join(slots, name, "slot.toml"),
                 os.path.join(plugins, name, "slot.toml"),
                 os.path.join(REL, f"chain-{name}"),
                 serial=slave_path if name == "sensor" else None)
    os.makedirs(os.path.join(plugins, "intruder"), exist_ok=True)
    with open(os.path.join(plugins, "intruder", "slot.toml"), "w") as f:
        f.write('name = "intruder"\nversion = "1"\n'
                f'exec = "{os.path.join(REL, "edgeslot-testee")}"\n'
                f'args = ["try-open", "{slave_path}", "/dev/null"]\n')

    daemon = subprocess.Popen(
        [os.path.join(REL, "edgeslotd"), "run", plugins, "--state-dir", state],
        stderr=open(os.path.join(work, "daemon.log"), "w"))
    log = lambda n: read(os.path.join(state, n, "plugin.log"))
    readings = os.path.join(state, "logger", "work", "readings.txt")
    status = 1
    try:
        for n, marker in (("sensor", "ready sensor"), ("filter", "ready filter"),
                          ("logger", "ready logger"), ("intruder", "done")):
            wait(lambda: marker in log(n), what=f"{n} ready")
        os.close(slave)

        # 1. Data correctness.
        def send(first, count):
            expected = []
            for seq in range(first, first + count):
                v = 999.0 if seq % 10 == 7 else round(20 + (seq % 50) * 0.37, 2)
                os.write(master, f"T={v}\n".encode())
                if -40 <= v <= 125:
                    expected.append(f"{seq} {v:.2f}")
                time.sleep(0.002)
            return expected

        expected = send(0, 100)
        wait(lambda: len(read(readings).splitlines()) >= len(expected), what="readings")
        got = read(readings).splitlines()
        check("data through chain", got == expected,
              f"{len(got)} readings, {100 - len(expected)} outliers dropped")

        # 2. Kill the filter: only it restarts, data keeps flowing.
        before = {v: k for k, v in children(daemon.pid).items()}
        os.kill(before["chain-filter"], signal.SIGKILL)
        wait(lambda: log("filter").count("ready filter") >= 2, what="filter restart")
        after = {v: k for k, v in children(daemon.pid).items()}
        same = all(after.get(n) == before[n] for n in ("chain-sensor", "chain-logger"))
        check("killed plugin restarts alone",
              same and after.get("chain-filter") not in (None, before["chain-filter"]),
              f"filter pid {before['chain-filter']} -> {after.get('chain-filter')}")
        more = send(100, 50)
        wait(lambda: len(read(readings).splitlines()) >= len(expected) + len(more),
             what="readings after restart")
        check("data flows after restart", read(readings).splitlines() == expected + more)

        # 3. Undeclared device.
        il = log("intruder")
        check("undeclared device refused",
              f"open {slave_path}: Err(NotFound)" in il and "open /dev/null: Ok(())" in il,
              "pty slave invisible, /dev/null available")

        # 4. Idle memory.
        time.sleep(1)
        rss = rss_kb(daemon.pid)
        if "--no-memory" in sys.argv:
            results.append({"check": "idle daemon RSS <= 5 MB", "ok": None,
                            "detail": "not measured (emulator)"})
            print("  SKIP  idle daemon RSS: not measured (emulator)")
        else:
            check("idle daemon RSS <= 5 MB", 0 < rss <= MAX_IDLE_RSS_KB,
                  f"{rss} KB, 4 plugins, {os.uname().machine}")

        # 5. Clean shutdown.
        kids = list(children(daemon.pid))
        daemon.send_signal(signal.SIGTERM)
        daemon.wait(timeout=15)
        left = [k for k in kids if os.path.exists(f"/proc/{k}")]
        check("no processes after shutdown", not left and daemon.returncode == 0,
              f"exit {daemon.returncode}")
        status = 0 if all(r["ok"] is not False for r in results) else 1
    except Exception as e:  # noqa: BLE001 - report and fail the gate
        check("gate ran to completion", False, str(e))
        print(read(os.path.join(work, "daemon.log"))[-2000:])
    finally:
        if daemon.poll() is None:
            daemon.kill()
            daemon.wait()
        os.close(master)
        shutil.rmtree(work, ignore_errors=True)
    if out:
        with open(out, "w") as f:
            json.dump({"gate": "footprint", "machine": machine(),
                       "date": time.strftime("%Y-%m-%d"), "results": results}, f, indent=1)
            f.write("\n")
    print(f"gate_footprint: {'OK' if status == 0 else 'FAIL'}")
    return status


if __name__ == "__main__":
    sys.exit(main())
