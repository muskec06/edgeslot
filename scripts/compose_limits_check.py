#!/usr/bin/env python3
"""Compose `env_file`, `user` and resource limits on the container path
(faz-16/03, 04), end to end with podman: a compose file runs node-red (an
interpreted image: the container path) with an env file, `user`,
`mem_limit: 256m` and `cpus: 0.5`. `edgeslot import-compose --container`,
`edgeslotd install` and `run`; once port 1880 answers, the container must
carry the variable, the user, Memory/NanoCpus, and its cgroup
`memory.max` (v1: `memory.limit_in_bytes`) must be the limit. Its memory use is recorded (podman stats).

Usage: sudo python3 scripts/compose_limits_check.py [--out results/<file>.json] [--bin-dir target/release]
       [--image nodered/node-red:4.0] [--label L]
Needs root, podman and its API service on /run/podman/podman.sock
(`podman system service --time=0`), network for the pull. Board: not measured.
"""
import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.request

import engine_sock  # scripts/engine_sock.py

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SOCK = "/run/podman/podman.sock"
NAME = "edgeslot-node-red"
LIMIT = 256 * 1024 * 1024


def get(url):
    try:
        with urllib.request.urlopen(url, timeout=2) as r:
            return r.status
    except OSError:
        return None


def podman(*a):
    return subprocess.run(["podman", *a], capture_output=True, text=True, timeout=120)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--bin-dir")
    ap.add_argument("--image", default="nodered/node-red:4.0")
    ap.add_argument("--label", default="container")
    a = ap.parse_args()
    if not a.bin_dir:
        subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool",
                        "-p", "container-run"], cwd=ROOT, check=True)
    bins = os.path.abspath(a.bin_dir or os.path.join(ROOT, "target", "release"))
    es, tool = os.path.join(bins, "edgeslotd"), os.path.join(bins, "edgeslot")
    if not os.path.exists(SOCK):
        sys.exit(f"compose_limits_check: {SOCK} missing: start `podman system service --time=0`")
    engine_sock.group_socket(SOCK)
    arch = os.uname().machine
    w = tempfile.mkdtemp(prefix="es-limits-")
    os.chmod(w, 0o755)
    res = {"step": "faz-16/05-arm-yerel-faz16", "image": a.image,
           "compose": {"env_file": "nr.env", "user": "1000:1000", "mem_limit": "256m", "cpus": 0.5}}
    try:
        subprocess.run([es, "keygen", "k"], cwd=w, check=True, capture_output=True)
        os.makedirs(os.path.join(w, "trust"))
        shutil.copy(os.path.join(w, "k.pub"), os.path.join(w, "trust"))
        c = os.path.join(w, "compose")
        os.makedirs(c)
        open(os.path.join(c, "nr.env"), "w").write("# from the env file\nEDGESLOT_CHECK=\"from-env-file\"\nTZ=UTC\n")
        open(os.path.join(c, "docker-compose.yml"), "w").write(f"""services:
  node-red:
    image: {a.image}
    ports: ["1880:1880"]
    env_file: nr.env
    environment:
      TZ: Europe/Istanbul
    user: "1000:1000"
    mem_limit: 256m
    cpus: 0.5
""")
        out = os.path.join(w, "out")
        p = subprocess.run([tool, "import-compose", os.path.join(c, "docker-compose.yml"), "-o", out,
                            "--sign", os.path.join(w, "k.key"), "--arch", arch,
                            "--container", os.path.join(bins, "container-run")],
                           capture_output=True, text=True, timeout=1800)
        res["import_rc"] = p.returncode
        res["import_notes"] = [l.strip() for l in p.stderr.splitlines()
                               if any(k in l for k in ("not mapped", "user", "cpus", "error"))][:6]
        if p.returncode == 0:
            root, state = os.path.join(w, "slots"), os.path.join(w, "state")
            subprocess.run([es, "install", os.path.join(out, "node-red.slot"), "--root", root,
                            "--trust", os.path.join(w, "trust")], check=True, capture_output=True)
            d = subprocess.Popen([es, "run", root, "--state-dir", state],
                                 stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
            t0, up = time.monotonic(), None
            while time.monotonic() - t0 < 300 and up is None:
                if get("http://127.0.0.1:1880/") is not None:
                    up = round(time.monotonic() - t0, 1)
                time.sleep(1)
            res["port_1880_s"] = up
            if up is not None:
                time.sleep(5)
                i = json.loads(podman("inspect", NAME).stdout or "[{}]")[0]
                cfg, hc = i.get("Config", {}), i.get("HostConfig", {})
                res["user"] = cfg.get("User")
                res["env"] = sorted(e for e in cfg.get("Env", []) if e.split("=")[0] in ("EDGESLOT_CHECK", "TZ"))
                res["memory"] = hc.get("Memory")
                res["nano_cpus"] = hc.get("NanoCpus")
                # cgroup v2 memory.max, else v1 memory.limit_in_bytes.
                res["cgroup_memory_max"] = podman(
                    "exec", NAME, "sh", "-c",
                    "cat /sys/fs/cgroup/memory.max 2>/dev/null || cat /sys/fs/cgroup/memory/memory.limit_in_bytes"
                ).stdout.strip()
                res["id_in_container"] = podman("exec", NAME, "id", "-u").stdout.strip()
                st = podman("stats", "--no-stream", "--format", "{{.MemUsage}}", NAME).stdout.strip()
                res["mem_usage"] = st
            d.terminate()
            _, err = d.communicate(timeout=60)
            res["daemon_errors"] = [l for l in err.splitlines() if "error" in l.lower()][:3]
    finally:
        podman("rm", "-f", NAME)
        shutil.rmtree(w, ignore_errors=True)
    res["passed"] = (res.get("port_1880_s") is not None
                     and res.get("user") == "1000:1000"
                     and "EDGESLOT_CHECK=from-env-file" in res.get("env", [])
                     and "TZ=Europe/Istanbul" in res.get("env", [])
                     and res.get("memory") == LIMIT
                     and res.get("nano_cpus") == 500_000_000
                     and res.get("cgroup_memory_max") == str(LIMIT))
    res["machine"] = f"{arch} {a.label} ({os.uname().release}); board: ölçülmedi"
    text = json.dumps(res, indent=1, ensure_ascii=False)
    print(text)
    if a.out:
        open(a.out, "w").write(text + "\n")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
