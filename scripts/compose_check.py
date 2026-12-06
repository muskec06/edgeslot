#!/usr/bin/env python3
"""A docker-compose stack as plugins (faz-10/03).

`edgeslot import-compose scripts/compose/edge-stack/docker-compose.yml`
(mosquitto, influxdb 1.11, telegraf with `depends_on` on both), install the
three packages into one root (`--mounts`: service names such as
`mosquitto` in telegraf.conf resolve to 127.0.0.1, faz-11/02), `edgeslotd run` it, then: every plugin running
without a restart, an MQTT message published to the broker reaches InfluxDB
through telegraf, and telegraf's host memory metrics are there too.

Usage: sudo python3 scripts/compose_check.py [--out results/<file>.json] [--bin-dir target/release]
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
import tomllib
import urllib.parse
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
COMPOSE = os.path.join(ROOT, "scripts", "compose", "edge-stack", "docker-compose.yml")


def mqtt_publish(topic, payload, port=1883):
    """One QoS 0 message over MQTT 3.1.1, by hand (no client library)."""
    def s(b):
        return len(b).to_bytes(2, "big") + b

    def packet(kind, body):
        n, enc = len(body), b""
        while True:
            d, n = n % 128, n // 128
            enc += bytes([d | (0x80 if n else 0)])
            if not n:
                break
        return bytes([kind]) + enc + body
    with socket.create_connection(("127.0.0.1", port), timeout=3) as c:
        c.sendall(packet(0x10, s(b"MQTT") + bytes([4, 2, 0, 30]) + s(b"edgeslot-check")))
        if c.recv(4)[:1] != b"\x20":
            raise RuntimeError("no CONNACK")
        c.sendall(packet(0x30, s(topic.encode()) + payload.encode()))
        c.sendall(b"\xe0\x00")


def influx(q):
    url = "http://127.0.0.1:8086/query?" + urllib.parse.urlencode({"db": "edge", "q": q})
    try:
        return json.load(urllib.request.urlopen(url, timeout=3))
    except OSError:
        return {}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--bin-dir")
    ap.add_argument("--label", help="the machine, e.g. a cloud VM (default: this container)")
    a = ap.parse_args()
    if not a.bin_dir:
        subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool"],
                       cwd=ROOT, check=True)
    bins = os.path.abspath(a.bin_dir or os.path.join(ROOT, "target", "release"))
    es, tool = os.path.join(bins, "edgeslotd"), os.path.join(bins, "edgeslot")
    w = tempfile.mkdtemp(prefix="es-compose-")
    os.chmod(w, 0o755)
    d = None
    try:
        subprocess.run([es, "keygen", "k"], cwd=w, check=True, capture_output=True)
        os.makedirs(os.path.join(w, "trust"))
        shutil.copy(os.path.join(w, "k.pub"), os.path.join(w, "trust"))
        t0 = time.monotonic()
        imp = subprocess.run([tool, "import-compose", COMPOSE, "-o", os.path.join(w, "out"),
                              "--sign", os.path.join(w, "k.key"), "--arch", os.uname().machine, "--mounts"],
                             capture_output=True, text=True, timeout=1800)
        if imp.returncode != 0:
            raise SystemExit(imp.stderr)
        import_s = round(time.monotonic() - t0, 1)
        notes = [l[6:] for l in imp.stderr.splitlines() if l.startswith("note: ") and "license" not in l]
        root, state = os.path.join(w, "slots"), os.path.join(w, "state")
        pkgs = sorted(os.listdir(os.path.join(w, "out")))
        manifests = {p[:-5]: tomllib.loads(subprocess.run(
            ["tar", "-xOf", os.path.join(w, "out", p), "slot.toml"], capture_output=True, text=True).stdout)
            for p in pkgs}
        wiring = {n: {"after": m.get("after"), "ready_port": m.get("ready_port"),
                      "hosts_mounted": any(x.get("target") == "/etc/hosts" for x in m.get("mount", []))}
                  for n, m in manifests.items()}
        for p in pkgs:
            subprocess.run([es, "install", os.path.join(w, "out", p), "--root", root,
                            "--trust", os.path.join(w, "trust")], check=True, capture_output=True)
        d = subprocess.Popen([es, "run", root, "--state-dir", state],
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        t0 = time.monotonic()
        mem = None
        while time.monotonic() - t0 < 30:
            r = influx("SHOW MEASUREMENTS")
            if "mem" in json.dumps(r):
                mem = round(time.monotonic() - t0, 1)
                break
            time.sleep(0.5)
        mqtt_publish("sensors/room1", "temperature,room=1 value=21.5")
        got = None
        for _ in range(20):
            r = influx("SELECT value FROM temperature")
            vals = (r.get("results") or [{}])[0].get("series", [{}])[0].get("values") if r else None
            if vals:
                got = vals[-1][-1]
                break
            time.sleep(0.5)
        time.sleep(1)
        runs = {}
        for p in pkgs:
            n = p[:-5]
            runs[n] = {k: json.load(open(os.path.join(root, n, "run.json"))).get(k)
                       for k in ("state", "restarts", "rss_kb")}
    finally:
        if d:
            d.terminate()
            d.wait(timeout=20)
        shutil.rmtree(w, ignore_errors=True)
    ok = (all(r["state"] == "running" and r["restarts"] == 0 for r in runs.values())
          and mem is not None and got == 21.5
          and all(x["hosts_mounted"] for x in wiring.values()))
    res = {"step": "faz-11/02-compose-ad-cozme",
           "machine": f"{os.uname().machine} {a.label or 'container'} ({os.uname().release}); board: ölçülmedi",
           "compose": os.path.relpath(COMPOSE, ROOT), "import_seconds": import_s, "notes": notes,
           "wiring": wiring, "runs": runs, "mem_in_influx_s": mem, "mqtt_value_in_influx": got, "passed": ok}
    text = json.dumps(res, indent=1, ensure_ascii=False)
    print(text)
    if a.out:
        open(a.out, "w").write(text + "\n")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
