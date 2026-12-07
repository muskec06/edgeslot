#!/usr/bin/env python3
"""Upper bound on `after` (faz-12/02): a telegraf whose config opens none of
the image's ports (so the ready_port its import wrote never accepts) and a
mosquitto imported `--after telegraf`. Measured: what mosquitto's run file
says while it waits, and when its port 1883 opens (after_timeout, default
60 s). A second telegraf imported `--ready-port none` shows mosquitto then
starts without waiting.

Usage: sudo python3 scripts/after_timeout_check.py [--out results/<file>.json] [--bin-dir target/release]
Needs root and network for the pulls. This machine's arch; board: not measured.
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
    ap.add_argument("--label", default="container")
    a = ap.parse_args()
    if not a.bin_dir:
        subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool"],
                       cwd=ROOT, check=True)
    bins = os.path.abspath(a.bin_dir or os.path.join(ROOT, "target", "release"))
    es, tool = os.path.join(bins, "edgeslotd"), os.path.join(bins, "edgeslot")
    arch = os.uname().machine
    w = tempfile.mkdtemp(prefix="es-aftert-")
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
            ready = [l.split("=")[1].strip() for l in p.stderr.splitlines() if l.startswith("ready_port")]
            return pkg, (int(ready[0]) if ready else None)
        mq, _ = imp(MOSQUITTO, "mosquitto", "--arg", "-p", "--arg", "1883", "--after", "telegraf")
        conf = "scripts/configs/telegraf-nolisten.conf"
        tg = {"image_port": imp(TELEGRAF, "telegraf", "--config", conf),
              "none": imp(TELEGRAF, "telegraf-none", "--name", "telegraf", "--config", conf,
                          "--ready-port", "none")}
        for case, (pkg, ready) in tg.items():
            root, state = os.path.join(w, f"r-{case}"), os.path.join(w, f"s-{case}")
            for p in (pkg, mq):
                subprocess.run([es, "install", p, "--root", root, "--trust", os.path.join(w, "trust")],
                               check=True, capture_output=True)
            d = subprocess.Popen([es, "run", root, "--state-dir", state],
                                 stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
            t0 = time.monotonic()
            up, detail = None, None
            while time.monotonic() - t0 < 90:
                if port_open(1883):
                    up = round(time.monotonic() - t0, 2)
                    break
                if detail is None and time.monotonic() - t0 > 5:
                    try:
                        r = json.load(open(os.path.join(root, "mosquitto", "run.json")))
                        detail = f'{r.get("state")}: {r.get("detail")}'
                    except (OSError, ValueError):
                        pass
                time.sleep(0.05)
            d.terminate()
            _, err = d.communicate(timeout=15)
            while port_open(1883):
                time.sleep(0.1)
            rows.append({"telegraf_ready_port": case, "ready_port_in_manifest": ready,
                         "mosquitto_detail_at_5s": detail, "port_1883_s": up,
                         "timeout_warning": [l for l in err.splitlines() if "after_timeout" in l]})
            print(rows[-1], file=sys.stderr)
    finally:
        shutil.rmtree(w, ignore_errors=True)
    by = {r["telegraf_ready_port"]: r for r in rows}
    img, none = by["image_port"], by["none"]
    ok = (img["ready_port_in_manifest"] is not None and img["port_1883_s"] is not None
          and 59 <= img["port_1883_s"] <= 70 and bool(img["timeout_warning"])
          and none["ready_port_in_manifest"] is None and none["port_1883_s"] is not None
          and none["port_1883_s"] < 10)
    res = {"step": "faz-12/02-hazir-isareti",
           "machine": f"{arch} {a.label} ({os.uname().release}); board: ölçülmedi",
           "images": [MOSQUITTO, TELEGRAF], "after_timeout_default_s": 60, "cases": rows, "passed": ok}
    text = json.dumps(res, indent=1, ensure_ascii=False)
    print(text)
    if a.out:
        open(a.out, "w").write(text + "\n")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
