#!/usr/bin/env python3
"""Start order between plugins (faz-10/02): mosquitto and a telegraf that
reads it (inputs.mqtt_consumer stops telegraf at start when the broker is
not reachable).

mosquitto is imported with `--init "sleep <s>"`: its first start prepares
for a while, as images with an initialisation step do (postgres initdb).
Both are imported, installed into one root and started together by
`edgeslotd run`, first without `after`, then with telegraf imported
`--after mosquitto` (mosquitto's manifest has `ready_port = 1883` from its
exposed port). Measured: telegraf's restarts and state after a few seconds,
and whether its port 8094 accepts.

Usage: sudo python3 scripts/after_check.py [--out results/<file>.json] [--bin-dir target/release] [--rounds 3]
Needs root and network for the pulls. x86_64 (this machine's arch); board: not measured.
"""
import argparse
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MOSQUITTO = "mirror.gcr.io/library/eclipse-mosquitto:2"
TELEGRAF = "mirror.gcr.io/library/telegraf:1.32-alpine"


def port_open(p):
    try:
        with socket.create_connection(("127.0.0.1", p), timeout=0.2):
            return True
    except OSError:
        return False


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--bin-dir")
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--init-secs", type=int, default=2, help="mosquitto's first-start [init] (0: none)")
    a = ap.parse_args()
    if not a.bin_dir:
        subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool"],
                       cwd=ROOT, check=True)
    bins = os.path.abspath(a.bin_dir or os.path.join(ROOT, "target", "release"))
    es, tool = os.path.join(bins, "edgeslotd"), os.path.join(bins, "edgeslot")
    arch = os.uname().machine
    w = tempfile.mkdtemp(prefix="es-after-")
    os.chmod(w, 0o755)
    rows = []
    try:
        subprocess.run([es, "keygen", "k"], cwd=w, check=True, capture_output=True)
        os.makedirs(os.path.join(w, "trust"))
        shutil.copy(os.path.join(w, "k.pub"), os.path.join(w, "trust"))

        def imp(ref, name, *extra):
            pkg = os.path.join(w, f"{name}.slot")
            p = subprocess.run([tool, "import", ref, "-o", pkg, "--sign", os.path.join(w, "k.key"),
                                "--name", name, "--arch", arch, *extra],
                               capture_output=True, text=True, timeout=900, cwd=ROOT)
            if p.returncode != 0:
                raise SystemExit(p.stderr)
            return pkg
        # A first start that prepares something first, as postgres's initdb
        # does: here `sleep 2` as mosquitto's [init] (busybox in the image).
        mq = imp(MOSQUITTO, "mosquitto", "--arg", "-p", "--arg", "1883",
                 *(["--init", f"sleep {a.init_secs}"] if a.init_secs else []))
        tg = {False: imp(TELEGRAF, "telegraf", "--config", "scripts/configs/telegraf-mqtt.conf"),
              True: imp(TELEGRAF, "telegraf-after", "--name", "telegraf",
                        "--config", "scripts/configs/telegraf-mqtt.conf", "--after", "mosquitto")}
        for after in (False, True):
            for n in range(a.rounds):
                root, state = os.path.join(w, f"r{after}{n}"), os.path.join(w, f"s{after}{n}")
                for pkg in (mq, tg[after]):
                    subprocess.run([es, "install", pkg, "--root", root, "--trust", os.path.join(w, "trust")],
                                   check=True, capture_output=True)
                d = subprocess.Popen([es, "run", root, "--state-dir", state],
                                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                t0 = time.monotonic()
                up = None
                while time.monotonic() - t0 < 15:
                    if port_open(8094):
                        up = round((time.monotonic() - t0) * 1000)
                        break
                    time.sleep(0.02)
                time.sleep(3)
                run = json.load(open(os.path.join(root, "telegraf", "run.json")))
                log = open(os.path.join(state, "telegraf", "plugin.log"), errors="replace").read()
                d.terminate()
                d.wait(timeout=15)
                while port_open(8094) or port_open(1883):
                    time.sleep(0.1)
                rows.append({"after": after, "round": n, "telegraf_restarts": run.get("restarts"),
                             "telegraf_state": run.get("state"), "port_8094_ms": up,
                             "broker_refused_in_log": "connection refused" in log.lower()})
                print(rows[-1], file=sys.stderr)
    finally:
        shutil.rmtree(w, ignore_errors=True)
    with_after = [r for r in rows if r["after"]]
    ok = all(r["telegraf_restarts"] == 0 and r["telegraf_state"] == "running" and r["port_8094_ms"]
             for r in with_after)
    res = {"step": "faz-10/02-baslatma-sirasi",
           "machine": f"{arch} container ({os.uname().release}); board: ölçülmedi",
           "images": [MOSQUITTO, TELEGRAF], "mosquitto_init_secs": a.init_secs, "rounds": rows,
           "without_after_restarts": [r["telegraf_restarts"] for r in rows if not r["after"]],
           "with_after_restarts": [r["telegraf_restarts"] for r in with_after], "passed": ok}
    text = json.dumps(res, indent=1, ensure_ascii=False)
    print(text)
    if a.out:
        open(a.out, "w").write(text + "\n")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
