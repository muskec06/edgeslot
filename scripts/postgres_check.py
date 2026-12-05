#!/usr/bin/env python3
"""postgres imported as is, run on a data folder initialised once (faz-7/05b).

`edgeslot import postgres:16-alpine` with no option, install, then the
data folder the image's entrypoint would create on first start is made
once with the image's own initdb (in docker, as uid 65534, the plugin's
user; the Unix socket in the data folder instead of /run/postgresql) and put into the plugin's work folder (`vol/var/lib/postgresql/
data`, the image volume). `edgeslotd run` must then keep postgres running
and port 5432 must accept connections. The first-start init itself (the
entrypoint) is not converted: that is a separate step.

Usage: python3 scripts/postgres_check.py [--out results/<file>.json] [--bin-dir target/release]
Needs: root (plugins run as nobody), docker. x86_64; board: not measured.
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
IMAGE = "mirror.gcr.io/library/postgres:16-alpine"


def sh(cmd, **kw):
    return subprocess.run(cmd, capture_output=True, text=True, **kw)


def port_open(port, timeout):
    t0 = time.monotonic()
    while time.monotonic() - t0 < timeout:
        try:
            with socket.create_connection(("127.0.0.1", port), timeout=0.3):
                return round(time.monotonic() - t0, 2)
        except OSError:
            time.sleep(0.2)
    return None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--bin-dir")
    a = ap.parse_args()
    if not a.bin_dir:
        sh(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool"], cwd=ROOT, check=True)
    bins = os.path.abspath(a.bin_dir or os.path.join(ROOT, "target", "release"))
    es, tool = os.path.join(bins, "edgeslotd"), os.path.join(bins, "edgeslot")
    w = tempfile.mkdtemp(prefix="es-pg-")
    os.chmod(w, 0o755)
    res = {"step": "faz-7/05b-postgres-agaci", "image": IMAGE,
           "machine": f"x86_64 container ({os.uname().release}); board: ölçülmedi"}
    try:
        sh([es, "keygen", "k"], cwd=w, check=True)
        trust = os.path.join(w, "trust")
        os.makedirs(trust)
        shutil.copy(os.path.join(w, "k.pub"), trust)
        pkg = os.path.join(w, "postgres.slot")
        imp = sh([tool, "import", IMAGE, "-o", pkg, "--sign", os.path.join(w, "k.key"), "--name", "postgres",
                  "--arch", "x86_64"], check=True)
        res["package_bytes"] = os.path.getsize(pkg)
        res["notes"] = [l[6:] for l in imp.stderr.splitlines() if l.startswith("note: ")]
        root, state = os.path.join(w, "slots"), os.path.join(w, "state")
        sh([es, "install", pkg, "--root", root, "--trust", trust], check=True)
        # The image's first-start work, done once: initdb as the plugin's user.
        data = os.path.join(state, "postgres", "work", "vol", "var", "lib", "postgresql", "data")
        os.makedirs(data)
        for d in [os.path.join(state, "postgres", "work")] + [data]:
            os.chown(d, 65534, 65534)
        p = sh(["docker", "run", "--rm", "--user", "65534:65534", "-v", f"{data}:/data", "--entrypoint", "initdb",
                IMAGE, "-D", "/data", "--auth=trust", "-U", "postgres",
                # The socket in the data folder: the compiled-in /run/postgresql
                # is the host's (the image's entrypoint world had its own /run).
                "-c", "unix_socket_directories=."])
        res["initdb"] = "ok" if p.returncode == 0 else p.stderr.strip()[-300:]
        log = os.path.join(w, "daemon.log")
        d = subprocess.Popen([es, "run", root, "--state-dir", state], stdout=open(log, "w"),
                             stderr=subprocess.STDOUT)
        try:
            res["port_open_s"] = port_open(5432, 30)
            # A query over TCP with the image's own client.
            q = sh(["docker", "run", "--rm", "--network", "host", "--entrypoint", "psql", IMAGE,
                    "-h", "127.0.0.1", "-U", "postgres", "-tAc",
                    "create table t(x int); insert into t values (42); select x from t"], timeout=60)
            res["query"] = q.stdout.strip().splitlines()[-1] if q.returncode == 0 and q.stdout.strip() else q.stderr.strip()[-200:]
            time.sleep(2)
            try:
                run = json.load(open(os.path.join(root, "postgres", "run.json")))
            except (OSError, ValueError):
                run = {}
        finally:
            d.terminate()
            try:
                d.wait(15)
            except subprocess.TimeoutExpired:
                d.kill()
        res["run"] = {k: run.get(k) for k in ("state", "restarts", "last_exit", "rss_kb")}
        plog = os.path.join(state, "postgres", "plugin.log")
        if os.path.exists(plog):
            res["log_tail"] = [l[-200:] for l in open(plog, errors="replace").read().splitlines()[-6:]]
    finally:
        shutil.rmtree(w, ignore_errors=True)
    res["passed"] = bool(res.get("port_open_s") is not None and res.get("query") == "42" and res.get("run", {}).get("state") == "running"
                         and res["run"].get("restarts") == 0)
    text = json.dumps(res, indent=1, ensure_ascii=False)
    print(text)
    if a.out:
        open(a.out, "w").write(text + "\n")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
