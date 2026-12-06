#!/usr/bin/env python3
"""postgres imported with its first-start init, on an empty data folder (faz-7/05b, 05c).

`edgeslot import postgres:16-alpine --init "<initdb ...>"`: the package
carries the image's initdb as `[init]`, which the runtime runs once, in
the plugin's sandbox, before postgres's first start. `edgeslotd run` must
then keep postgres running, port 5432 must accept connections and a query
(with the image's psql, in docker) must work.

Usage: python3 scripts/postgres_check.py [--out results/<file>.json] [--bin-dir target/release] [--mounts] [--arch armv7|aarch64]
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
import tomllib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
IMAGE = "mirror.gcr.io/library/postgres:16-alpine"
# The entrypoint's first-start work: initdb into $PGDATA (the image volume,
# relocated to the work folder), superuser postgres, local connections
# trusted (initdb's default; no remote entry in pg_hba.conf), the Unix
# socket in the data folder (the compiled-in /run/postgresql is the host's).
INIT = "initdb -U postgres -c unix_socket_directories=."
# With --mounts (faz-8/02): /run/postgresql is a private tmpfs in the plugin's
# mount namespace, so initdb runs with no socket setting at all.
INIT_MOUNTS = "initdb -U postgres"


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
    ap.add_argument("--mounts", action="store_true", help="import with --mounts (faz-8/02)")
    ap.add_argument("--arch", default="x86_64", choices=["x86_64", "armv7", "aarch64"],
                    help="ARM: run under qemu-user, as import_batch.py --arch (faz-8/05)")
    a = ap.parse_args()
    init = INIT_MOUNTS if a.mounts else INIT
    if not a.bin_dir:
        sh(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool"], cwd=ROOT, check=True)
    bins = os.path.abspath(a.bin_dir or os.path.join(ROOT, "target", "release"))
    es, tool = os.path.join(bins, "edgeslotd"), os.path.join(bins, "edgeslot")
    emulated = a.arch != os.uname().machine
    if emulated:
        sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
        import import_batch
        triple = import_batch.TRIPLES[a.arch]
        import_batch.binfmt()
        sh(["cargo", "build", "-q", "--release", "--target", triple, "-p", "edgeslotd"], cwd=ROOT, check=True)
        es = os.path.join(ROOT, "target", triple, "release", "edgeslotd")
    w = tempfile.mkdtemp(prefix="es-pg-")
    os.chmod(w, 0o755)
    res = {"step": "faz-8/05-arm-oykunme" if emulated else ("faz-10/05-veri-baglama" if a.mounts else "faz-7/05c-ilk-acilis"),
           "init": init, "mounts": a.mounts, "image": IMAGE, "arch": a.arch,
           "machine": (f"qemu-user {a.arch} on x86_64 ({os.uname().release}): öykünme, kart değil; board: ölçülmedi"
                       if emulated else f"{os.uname().machine} ({os.uname().release}), native; board: ölçülmedi")}
    try:
        sh([es, "keygen", "k"], cwd=w, check=True)
        trust = os.path.join(w, "trust")
        os.makedirs(trust)
        shutil.copy(os.path.join(w, "k.pub"), trust)
        pkg = os.path.join(w, "postgres.slot")
        imp = sh([tool, "import", IMAGE, "-o", pkg, "--sign", os.path.join(w, "k.key"), "--name", "postgres",
                  "--arch", a.arch, "--init", init, *(["--mounts"] if a.mounts else [])], check=True)
        res["package_bytes"] = os.path.getsize(pkg)
        res["notes"] = [l[6:] for l in imp.stderr.splitlines() if l.startswith("note: ")]
        # faz-10/05: with --mounts the data folder keeps its path (no vol/ in args/env/configs).
        m = tomllib.loads(sh(["tar", "-xOf", pkg, "slot.toml"]).stdout or "")
        named = m.get("args", []) + list(m.get("env", {}).values()) + m.get("init", {}).get("args", [])
        res["paths_rewritten"] = any("rewritten" in n for n in res["notes"]) or any("vol/" in x for x in named)
        res["data_mount"] = [x for x in m.get("mount", []) if x.get("work")]
        root, state = os.path.join(w, "slots"), os.path.join(w, "state")
        sh([es, "install", pkg, "--root", root, "--trust", trust], check=True)
        log = os.path.join(w, "daemon.log")
        d = subprocess.Popen([es, "run", root, "--state-dir", state], stdout=open(log, "w"),
                             stderr=subprocess.STDOUT)
        try:
            res["port_open_s"] = port_open(5432, 300 if emulated else 30)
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
                         and res["run"].get("restarts") == 0
                         and not (a.mounts and res.get("paths_rewritten")))
    text = json.dumps(res, indent=1, ensure_ascii=False)
    print(text)
    if a.out:
        open(a.out, "w").write(text + "\n")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
