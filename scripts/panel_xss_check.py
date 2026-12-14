#!/usr/bin/env python3
"""Hostile text from a device and from operators never becomes markup in
the fleet panel (faz-22/07; the changes card and the sites report since
faz-34/03).

A real device (Ed25519 key, signed requests) enrolls with a name that is
an HTML tag and sends a heartbeat whose version, architecture, plugin
names, versions, states and preview values are HTML too; an enroll token
is named the same way. Then scripts/panel_xss_check.js visits every page
of the panel as an admin: the tag must show as text somewhere and never
become an element.

Usage: python3 scripts/panel_xss_check.py [--bin target/release/edgeslot-fleet]
       [--out results/<file>.json]
Exits 1 if any page made an element of the probe.
"""
import argparse
import hashlib
import json
import os
import secrets
import socket
import subprocess
import sys
import tempfile
import time
import urllib.request

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives.serialization import Encoding, PublicFormat

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PROBE = '<b class="xss-probe">x</b>'
DOMAIN = b"edgeslot fleet request v1\n"


def call(base, method, path, body=None, headers=None):
    data = None if body is None else json.dumps(body).encode()
    req = urllib.request.Request(base + path, data=data, method=method, headers=headers or {})
    if data is not None:
        req.add_header("Content-Type", "application/json")
    try:
        with urllib.request.urlopen(req, timeout=10) as r:
            return r.status, json.loads(r.read() or b"null")
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"null")


def signed(base, key, dev, path, body):
    raw = json.dumps(body).encode()
    t, nonce = int(time.time()), secrets.token_hex(8)
    text = f"POST\n{path}\n{t}\n{nonce}\n{hashlib.sha256(raw).hexdigest()}"
    sig = key.sign(DOMAIN + text.encode()).hex()
    req = urllib.request.Request(base + path, data=raw, method="POST", headers={
        "Content-Type": "application/json", "X-Edgeslot-Device": dev, "X-Edgeslot-Time": str(t),
        "X-Edgeslot-Nonce": nonce, "X-Edgeslot-Signature": sig})
    with urllib.request.urlopen(req, timeout=10) as r:
        return r.status


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin", default=os.path.join(ROOT, "target/release/edgeslot-fleet"))
    ap.add_argument("--out")
    a = ap.parse_args()
    with tempfile.TemporaryDirectory() as data:
        s = socket.socket()
        s.bind(("127.0.0.1", 0))
        port = s.getsockname()[1]
        s.close()
        base = f"http://127.0.0.1:{port}"
        token = subprocess.run([a.bin, "admin", "token", "--data", data, "--name", "xss"],
                               capture_output=True, text=True, check=True).stdout.split()[-1]
        srv = subprocess.Popen([a.bin, "serve", "--listen", f"127.0.0.1:{port}", "--data", data,
                                "--quiet", "--history-by", "site"], stderr=subprocess.DEVNULL)
        try:
            for _ in range(100):
                try:
                    urllib.request.urlopen(base + "/healthz", timeout=1)
                    break
                except OSError:
                    time.sleep(0.05)
            auth = {"Authorization": f"Bearer {token}"}
            st, t = call(base, "POST", "/api/v1/enroll-tokens", {"name": PROBE, "labels": {"site": "izmir"}}, auth)
            assert st == 201, (st, t)
            key = Ed25519PrivateKey.generate()
            pub = key.public_key().public_bytes(Encoding.Raw, PublicFormat.Raw).hex()
            st, e = call(base, "POST", "/api/v1/enroll",
                         {"token": t["token"], "public_key": pub, "name": PROBE})
            assert st == 201, (st, e)
            dev = e["device"]
            beat = {"version": PROBE, "arch": PROBE, "every": 10, "uptime": PROBE,
                    "mem_kb": PROBE, "plugins": [
                        {"name": PROBE, "version": PROBE, "state": PROBE, "restarts": PROBE,
                         "rss_kb": PROBE, "error": PROBE},
                        {"name": "meter", "version": "1", "state": "failed", "error": PROBE}],
                    "preview": {"meter": {"values": {"note": PROBE, "volts": 230.5},
                                          "time": int(time.time())}}}
            for _ in range(2):
                assert signed(base, key, dev, f"/api/v1/devices/{dev}/heartbeat", beat) == 200
            # A config set whose name, notes and text are the probe, in two
            # revisions: the changes card shows their difference (faz-34/03).
            st, c = call(base, "POST", "/api/v1/configs", {"plugin": "meter", "file": "x.toml", "name": PROBE,
                                                          "content": PROBE + "\n", "note": PROBE}, auth)
            assert st == 201, (st, c)
            st, _ = call(base, "POST", f"/api/v1/configs/{c['id']}/revisions",
                         {"content": PROBE + "\nb = 1\n", "note": PROBE}, auth)
            assert st in (200, 201), st
            # The device in its site's worst devices: after a sample (30 s).
            for _ in range(80):
                st, v = call(base, "GET", "/api/v1/sites/report?site=izmir", None, auth)
                if st == 200 and (v.get("site") or {}).get("devices"):
                    break
                time.sleep(1)
            out = subprocess.run(["node", os.path.join(ROOT, "scripts/panel_xss_check.js"), base,
                                  token, dev, c["id"]], capture_output=True, text=True, timeout=180)
            if out.returncode != 0:
                print(out.stderr[-2000:], file=sys.stderr)
                return 1
            r = json.loads(out.stdout)
        finally:
            srv.terminate()
            srv.wait()
    bad = [p for p, v in r["pages"].items() if v["probes"]]
    shown = [p for p, v in r["pages"].items() if v["shown"]]
    res = {"what": "hostile device/operator text in the fleet panel (scripts/panel_xss_check.py)",
           "probe": PROBE, "pages": r["pages"], "shown_as_text_on": shown,
           "became_markup_on": bad, "page_errors": r["errors"], "ok": not bad and bool(shown)}
    print(json.dumps(res, indent=2))
    if a.out:
        with open(a.out, "w") as f:
            json.dump(res, f, indent=2)
            f.write("\n")
    return 0 if res["ok"] else 1


sys.exit(main())
