#!/usr/bin/env python3
"""influxdb 2.7 imported with --mounts: data at its own path (faz-10/05).

`edgeslot import influxdb:2.7-alpine --mounts` with the two paths the
dropped entrypoint script set (INFLUXD_BOLT_PATH, INFLUXD_ENGINE_PATH, both
in the image volume /var/lib/influxdb2). The volumes are `[[mount]]`s of
the work folder at their own paths, so nothing in args/env is rewritten.
Then: /health passes, the setup API makes an org and bucket, a point is
written and read back, and after a restart of the runtime it is still there.

Usage: sudo python3 scripts/influx_check.py [--out results/<file>.json] [--bin-dir target/release]
Needs root and network. This machine's arch; board: not measured.
"""
import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import tomllib
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
IMAGE = "mirror.gcr.io/library/influxdb:2.7-alpine"
ENV = ["INFLUXD_BOLT_PATH=/var/lib/influxdb2/influxd.bolt",
       "INFLUXD_ENGINE_PATH=/var/lib/influxdb2/engine"]
BASE = "http://127.0.0.1:8086"


def call(method, path, body=None, token=None, ctype="application/json"):
    data = body.encode() if isinstance(body, str) else (json.dumps(body).encode() if body else None)
    req = urllib.request.Request(BASE + path, data=data, method=method)
    if data:
        req.add_header("Content-Type", ctype)
    if token:
        req.add_header("Authorization", f"Token {token}")
    try:
        with urllib.request.urlopen(req, timeout=5) as r:
            return r.status, r.read().decode()
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode()
    except OSError as e:
        return None, str(e)


def wait_health(secs):
    t0 = time.monotonic()
    while time.monotonic() - t0 < secs:
        st, body = call("GET", "/health")
        if st == 200 and '"pass"' in body:
            return round(time.monotonic() - t0, 2)
        time.sleep(0.3)
    return None


def query(token):
    flux = 'from(bucket:"edge") |> range(start: -1h) |> filter(fn: (r) => r._measurement == "temp")'
    st, body = call("POST", "/api/v2/query?org=edgeslot", {"query": flux, "type": "flux"}, token)
    vals = [l.split(",")[6] for l in body.splitlines()[1:] if l.count(",") > 6 and "_value" not in l]
    return vals[-1] if st == 200 and vals else f"{st}: {body[:200]}"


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
    w = tempfile.mkdtemp(prefix="es-influx-")
    os.chmod(w, 0o755)
    res = {"step": "faz-10/05-veri-baglama", "image": IMAGE, "env": ENV,
           "machine": f"{os.uname().machine} {a.label or 'container'} ({os.uname().release}); board: ölçülmedi"}
    d = None
    try:
        subprocess.run([es, "keygen", "k"], cwd=w, check=True, capture_output=True)
        os.makedirs(os.path.join(w, "trust"))
        shutil.copy(os.path.join(w, "k.pub"), os.path.join(w, "trust"))
        pkg = os.path.join(w, "influxdb.slot")
        cmd = [tool, "import", IMAGE, "-o", pkg, "--sign", os.path.join(w, "k.key"),
               "--arch", os.uname().machine, "--mounts"]
        for e in ENV:
            cmd += ["--env", e]
        imp = subprocess.run(cmd, capture_output=True, text=True, timeout=1800)
        if imp.returncode:
            raise SystemExit(imp.stderr)
        m = tomllib.loads(subprocess.run(["tar", "-xOf", pkg, "slot.toml"], capture_output=True,
                                         text=True).stdout)
        named = m.get("args", []) + list(m.get("env", {}).values())
        res["paths_rewritten"] = any("vol/" in x for x in named) or "rewritten" in imp.stderr
        res["data_mounts"] = [x for x in m.get("mount", []) if str(x.get("work", "")).startswith("vol/")]
        root, state = os.path.join(w, "slots"), os.path.join(w, "state")
        subprocess.run([es, "install", pkg, "--root", root, "--trust", os.path.join(w, "trust")],
                       check=True, capture_output=True)

        def start():
            return subprocess.Popen([es, "run", root, "--state-dir", state],
                                    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        d = start()
        res["health_s"] = wait_health(30)
        st, body = call("POST", "/api/v2/setup", {"username": "edge", "password": "edgeslot-pass",
                                                  "org": "edgeslot", "bucket": "edge"})
        token = json.loads(body).get("auth", {}).get("token") if st == 201 else None
        res["setup"] = st
        st, _ = call("POST", "/api/v2/write?org=edgeslot&bucket=edge&precision=s",
                     f"temp,room=1 value=21.5 {int(time.time())}", token, "text/plain")
        res["write"] = st
        time.sleep(0.5)
        res["query"] = query(token)
        d.terminate()
        d.wait(timeout=30)
        d = start()
        res["health_after_restart_s"] = wait_health(30)
        res["query_after_restart"] = query(token)
        time.sleep(1)
        run = json.load(open(os.path.join(root, "influxdb", "run.json")))
        res["run"] = {k: run.get(k) for k in ("state", "restarts", "rss_kb")}
        res["data_on_disk"] = sorted(os.listdir(os.path.join(state, "influxdb", "work", "vol",
                                                             "var", "lib", "influxdb2")))
    finally:
        if d:
            d.terminate()
            d.wait(timeout=30)
        shutil.rmtree(w, ignore_errors=True)
    res["passed"] = bool(not res.get("paths_rewritten") and res.get("data_mounts")
                         and res.get("query") == "21.5" and res.get("query_after_restart") == "21.5"
                         and res.get("run", {}).get("restarts") == 0)
    text = json.dumps(res, indent=1, ensure_ascii=False)
    print(text)
    if a.out:
        open(a.out, "w").write(text + "\n")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
