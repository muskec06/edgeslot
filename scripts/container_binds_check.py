#!/usr/bin/env python3
"""Bound folders on the container path (faz-14/03, D-125), end to end with
podman: a compose file runs node-red (an interpreted image: the container
path) with `./nr-data:/data`, where flows.json answers GET /edgeslot with
"seeded". `edgeslot import-compose --container`, `edgeslotd install` and
`run`; the answer proves the container sees the carried folder. A second
start must keep what the container wrote there (node-red's .config files).

Usage: sudo python3 scripts/container_binds_check.py [--out results/<file>.json] [--bin-dir target/release]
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
FLOWS = [
    {"id": "t1", "type": "tab", "label": "edgeslot"},
    {"id": "in1", "type": "http in", "z": "t1", "url": "/edgeslot", "method": "get", "wires": [["tpl1"]]},
    {"id": "tpl1", "type": "template", "z": "t1", "template": "seeded", "output": "str", "wires": [["out1"]]},
    {"id": "out1", "type": "http response", "z": "t1", "wires": []},
]


def get(url):
    try:
        with urllib.request.urlopen(url, timeout=2) as r:
            return r.read().decode()
    except OSError:
        return None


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
        sys.exit(f"container_binds_check: {SOCK} missing: start `podman system service --time=0`")
    engine_sock.group_socket(SOCK)
    arch = os.uname().machine
    w = tempfile.mkdtemp(prefix="es-binds-")
    os.chmod(w, 0o755)
    res = {"step": "faz-14/03-container-bagli-dosya", "image": a.image, "bind": "./nr-data:/data"}
    try:
        subprocess.run([es, "keygen", "k"], cwd=w, check=True, capture_output=True)
        os.makedirs(os.path.join(w, "trust"))
        shutil.copy(os.path.join(w, "k.pub"), os.path.join(w, "trust"))
        c = os.path.join(w, "compose")
        os.makedirs(os.path.join(c, "nr-data"))
        json.dump(FLOWS, open(os.path.join(c, "nr-data", "flows.json"), "w"))
        open(os.path.join(c, "docker-compose.yml"), "w").write(f"""services:
  node-red:
    image: {a.image}
    ports: ["1880:1880"]
    volumes:
      - ./nr-data:/data
""")
        out = os.path.join(w, "out")
        p = subprocess.run([tool, "import-compose", os.path.join(c, "docker-compose.yml"), "-o", out,
                            "--sign", os.path.join(w, "k.key"), "--arch", arch,
                            "--container", os.path.join(bins, "container-run")],
                           capture_output=True, text=True, timeout=1800)
        res["import_rc"] = p.returncode
        res["import_notes"] = [l for l in p.stderr.splitlines() if "nr-data" in l or "error" in l][:5]
        if p.returncode == 0:
            root, state = os.path.join(w, "slots"), os.path.join(w, "state")
            subprocess.run([es, "install", os.path.join(out, "node-red.slot"), "--root", root,
                            "--trust", os.path.join(w, "trust")], check=True, capture_output=True)
            runs = []
            for i in range(2):
                d = subprocess.Popen([es, "run", root, "--state-dir", state],
                                     stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
                t0, body = time.monotonic(), None
                while time.monotonic() - t0 < 300 and body is None:
                    body = get("http://127.0.0.1:1880/edgeslot")
                    time.sleep(1)
                up = round(time.monotonic() - t0, 1) if body is not None else None
                d.terminate()
                _, err = d.communicate(timeout=60)
                seeded = [os.path.join(r, f) for top in (root, state) for r, _, fs in os.walk(top)
                          for f in fs if "/seed/" in r]
                runs.append({"start": i + 1, "answer": body, "seconds": up,
                             "seed_files": sorted(f.split("/seed/", 1)[1] for f in seeded)[:8],
                             "daemon_errors": [l for l in err.splitlines() if "error" in l.lower()][:3]})
                print(runs[-1], file=sys.stderr)
                while get("http://127.0.0.1:1880/") is not None:
                    time.sleep(1)
            res["runs"] = runs
    finally:
        subprocess.run(["podman", "rm", "-f", "edgeslot-node-red"], capture_output=True)
        shutil.rmtree(w, ignore_errors=True)
    runs = res.get("runs", [])
    res["passed"] = (len(runs) == 2 and all(r["answer"] == "seeded" for r in runs)
                     and any(".config" in f for f in runs[0]["seed_files"]))
    res["machine"] = f"{arch} {a.label} ({os.uname().release}); board: ölçülmedi"
    text = json.dumps(res, indent=1, ensure_ascii=False)
    print(text)
    if a.out:
        open(a.out, "w").write(text + "\n")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
