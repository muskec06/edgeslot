#!/usr/bin/env python3
"""Compose resource limits on the native path (faz-17/04): a compose file
with mosquitto (`mem_limit: 64m`, `cpus: 0.5`) and an alpine shell that
fills 64 MB under `mem_limit: 16m`. `edgeslot import-compose` (native),
`edgeslotd install` and `run`, under `systemd-run --scope -p Delegate=yes`
when systemd is PID 1 (the delegated cgroup v2 subtree the runtime needs).
Recorded: the plugins' `memory.max` / `cpu.max`, mosquitto's
`memory.current`, the hog's restarts and last exit (the kernel kills it
over its limit; the runtime restarts it). Without cgroup v2 the runtime's
warning is the reason, and nothing is measured.

Usage: sudo python3 scripts/native_limits_check.py [--out results/<file>.json] [--bin-dir target/release]
       [--label L]
Needs root and network for the image pulls (mirror.gcr.io). Board: not measured.
"""
import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
COMPOSE = """services:
  mosquitto:
    image: mirror.gcr.io/library/eclipse-mosquitto:2
    mem_limit: 64m
    cpus: 0.5
  hog:
    image: mirror.gcr.io/library/alpine:3.20
    entrypoint: ["/bin/sh", "-c", "a=x; i=0; while [ $$i -lt 26 ]; do a=$$a$$a; i=$$((i+1)); done; echo filled; sleep 60"]
    mem_limit: 16m
"""


def cgroup_dir(name):
    for top, dirs, _ in os.walk("/sys/fs/cgroup"):
        if f"slot-{name}" in dirs:
            return os.path.join(top, f"slot-{name}")
        if top.count("/") > 8:
            dirs[:] = []
    return None


def read(p):
    try:
        return open(p).read().strip()
    except OSError:
        return None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--bin-dir")
    ap.add_argument("--label", default="native")
    ap.add_argument("--secs", type=int, default=25)
    a = ap.parse_args()
    if not a.bin_dir:
        subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool"],
                       cwd=ROOT, check=True)
    bins = os.path.abspath(a.bin_dir or os.path.join(ROOT, "target", "release"))
    es, tool = os.path.join(bins, "edgeslotd"), os.path.join(bins, "edgeslot")
    arch = os.uname().machine
    systemd = read("/proc/1/comm") == "systemd" and shutil.which("systemd-run") is not None
    w = tempfile.mkdtemp(prefix="es-nlim-")
    os.chmod(w, 0o755)
    res = {"step": "faz-17/04-yerel-sinir-vm", "compose": {"mosquitto": "mem_limit 64m, cpus 0.5",
                                                          "hog": "mem_limit 16m, fills 64 MB"},
           "cgroup2": "cgroup2" in (read("/proc/self/mounts") or ""), "systemd_scope": systemd}
    try:
        subprocess.run([es, "keygen", "k"], cwd=w, check=True, capture_output=True)
        os.makedirs(os.path.join(w, "trust"))
        shutil.copy(os.path.join(w, "k.pub"), os.path.join(w, "trust"))
        c = os.path.join(w, "compose")
        os.makedirs(c)
        open(os.path.join(c, "docker-compose.yml"), "w").write(COMPOSE)
        out = os.path.join(w, "out")
        p = subprocess.run([tool, "import-compose", os.path.join(c, "docker-compose.yml"), "-o", out,
                            "--sign", os.path.join(w, "k.key"), "--arch", arch],
                           capture_output=True, text=True, timeout=1800,
                           env={**os.environ, "EDGESLOT_BLOB_CACHE": os.environ.get(
                               "EDGESLOT_BLOB_CACHE", "/tmp/edgeslot-blob-cache")})
        res["import_rc"] = p.returncode
        res["import_errors"] = [l.strip() for l in p.stderr.splitlines()
                                if not l.startswith("note:")][-4:] if p.returncode else []
        pkgs = sorted(f for f in os.listdir(out) if f.endswith(".slot")) if os.path.isdir(out) else []
        res["packages"] = pkgs
        limits = {}
        for f in pkgs:
            m = subprocess.run(["tar", "-xOf", os.path.join(out, f), "slot.toml"], capture_output=True,
                               text=True).stdout
            limits[f[:-5]] = [l for l in m.splitlines() if l.startswith(("memory_mb", "cpu_percent"))]
        res["manifest_limits"] = limits
        if pkgs:
            root, state = os.path.join(w, "slots"), os.path.join(w, "state")
            for f in pkgs:
                subprocess.run([es, "install", os.path.join(out, f), "--root", root,
                                "--trust", os.path.join(w, "trust")], check=True, capture_output=True)
            cmd = [es, "run", root, "--state-dir", state]
            if systemd:
                cmd = ["systemd-run", "--scope", "--quiet", "-p", "Delegate=yes", *cmd]
            d = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
            time.sleep(a.secs)
            for n in ("mosquitto", "hog"):
                cg = cgroup_dir(n)
                run = {}
                try:
                    run = json.load(open(os.path.join(root, n, "run.json")))
                except (OSError, ValueError):
                    pass
                res[n] = {"cgroup": cg, "memory.max": cg and read(os.path.join(cg, "memory.max")),
                          "cpu.max": cg and read(os.path.join(cg, "cpu.max")),
                          "memory.current": cg and read(os.path.join(cg, "memory.current")),
                          "oom_kill": cg and next((l.split()[1] for l in (read(os.path.join(cg, "memory.events"))
                                                   or "").splitlines() if l.startswith("oom_kill ")), None),
                          "state": run.get("state"), "restarts": run.get("restarts"),
                          "last_exit": run.get("last_exit"), "rss_kb": run.get("rss_kb")}
            d.terminate()
            try:
                _, err = d.communicate(timeout=60)
            except subprocess.TimeoutExpired:
                d.kill()
                _, err = d.communicate()
            res["runtime_warnings"] = [l.strip() for l in err.splitlines() if "cgroup" in l][:3]
    finally:
        shutil.rmtree(w, ignore_errors=True)
    mq, hog = res.get("mosquitto", {}), res.get("hog", {})
    res["measured"] = bool(mq.get("cgroup"))
    if not res["measured"]:
        res["not_measured_because"] = (res.get("runtime_warnings") or ["no plugin cgroup found"])[0]
    res["passed"] = (res["measured"]
                     and mq.get("memory.max") == str(64 << 20)
                     and mq.get("cpu.max") == "50000 100000"
                     and mq.get("state") == "running"
                     and hog.get("memory.max") == str(16 << 20)
                     and (hog.get("restarts") or 0) >= 1)
    res["machine"] = f"{arch} {a.label} ({os.uname().release}); board: ölçülmedi"
    text = json.dumps(res, indent=1, ensure_ascii=False)
    print(text)
    if a.out:
        open(a.out, "w").write(text + "\n")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
