#!/usr/bin/env python3
"""nginx's log links in the package (faz-9/02).

Imports nginx with --mounts, installs and runs it under edgeslotd as root,
sends two requests and checks that the access log lines (nginx writes them
to /var/log/nginx/access.log, a link to /dev/stdout in the image) are in the
plugin's log, and that the work folder holds no log file.

With --nonroot (faz-9/03) the runtime runs as nobody: the mounts are made
in a user namespace of the plugin's own. Port 80 then needs
net.ipv4.ip_unprivileged_port_start lowered: it is set to 80 for the run
and put back.

Usage: sudo python3 scripts/nginx_log_check.py [--out results/<file>.json] [--bin-dir target/release] [--nonroot]
Needs root and network for the pull. Imports for this machine's architecture; board: not measured.
"""
import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REF = "mirror.gcr.io/library/nginx:1.27-alpine"


def get(url):
    try:
        return urllib.request.urlopen(url, timeout=3).status
    except urllib.error.HTTPError as e:
        return e.code
    except OSError:
        return None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--bin-dir")
    ap.add_argument("--port", type=int, default=80)
    ap.add_argument("--nonroot", action="store_true")
    ap.add_argument("--label", help="what the machine is (default: <arch> container)")
    ap.add_argument("--apparmor", action="store_true",
                    help="load packaging/apparmor/edgeslotd for the copied binary (faz-12/03)")
    a = ap.parse_args()
    if not a.bin_dir:
        subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool"],
                       cwd=ROOT, check=True)
    bins = os.path.abspath(a.bin_dir or os.path.join(ROOT, "target", "release"))
    es, tool = os.path.join(bins, "edgeslotd"), os.path.join(bins, "edgeslot")
    w = tempfile.mkdtemp(prefix="es-ngxlog-")
    os.chmod(w, 0o755)  # plugins run as another user
    d = None
    sysctl = "/proc/sys/net/ipv4/ip_unprivileged_port_start"
    old_port = open(sysctl).read().strip()
    user = {}
    if a.nonroot:
        shutil.copy(es, os.path.join(w, "edgeslotd"))
        es = os.path.join(w, "edgeslotd")
        if a.apparmor:
            subprocess.run(["sh", os.path.join(ROOT, "scripts", "apparmor_load.sh"), es], check=True)

        def drop():
            os.setgroups([])
            os.setgid(65534)
            os.setuid(65534)
        user = {"preexec_fn": drop}
    features = json.loads(subprocess.run([es, "features"], capture_output=True, text=True, **user).stdout)
    try:
        subprocess.run([es, "keygen", "k"], cwd=w, check=True, capture_output=True)
        os.makedirs(os.path.join(w, "trust"))
        shutil.copy(os.path.join(w, "k.pub"), os.path.join(w, "trust"))
        pkg = os.path.join(w, "nginx.slot")
        imp = subprocess.run([tool, "import", REF, "-o", pkg, "--sign", os.path.join(w, "k.key"),
                              "--name", "nginx", "--arch", os.uname().machine, "--mounts"],
                             capture_output=True, text=True, timeout=900)
        if imp.returncode != 0:
            raise SystemExit(imp.stderr)
        links = [l[6:] for l in imp.stderr.splitlines() if l.startswith("note: ") and "link" in l]
        root, state = os.path.join(w, "slots"), os.path.join(w, "state")
        if a.nonroot:
            subprocess.run(["chown", "-R", "65534:65534", w], check=True)
            open(sysctl, "w").write(str(a.port))
        subprocess.run([es, "install", pkg, "--root", root, "--trust", os.path.join(w, "trust")],
                       check=True, capture_output=True, **user)
        d = subprocess.Popen([es, "run", root, "--state-dir", state],
                             stdout=open(os.path.join(w, "daemon.log"), "w"), stderr=subprocess.STDOUT, **user)
        end = time.time() + 15
        while time.time() < end and get(f"http://127.0.0.1:{a.port}/") is None:
            time.sleep(0.2)
        marker = f"/edgeslot-log-check-{os.getpid()}"
        codes = [get(f"http://127.0.0.1:{a.port}/"), get(f"http://127.0.0.1:{a.port}{marker}")]
        time.sleep(1)
        log = open(os.path.join(state, "nginx", "plugin.log"), errors="replace").read()
        run = json.load(open(os.path.join(root, "nginx", "run.json")))
        work = os.path.join(state, "nginx", "work")
        work_logs = [os.path.relpath(os.path.join(dp, f), work)
                     for dp, _, fs in os.walk(work) for f in fs if f.endswith(".log")]
        # Access log format: ... "GET <path> HTTP/1.1" <code> ...; the error
        # log (via /dev/stderr) names the request as request: "GET ...".
        access = [l for l in log.splitlines() if f'"GET {marker} HTTP/1.1" ' in l and "request:" not in l]
        errors = [l for l in log.splitlines() if marker in l and "request:" in l]
    finally:
        if a.apparmor:
            subprocess.run(["sh", os.path.join(ROOT, "scripts", "apparmor_load.sh"), "--remove"])
        if d:
            d.terminate()
            try:
                d.wait(timeout=10)
            except subprocess.TimeoutExpired:
                d.kill()
        if a.nonroot:
            open(sysctl, "w").write(old_port)
        shutil.rmtree(w, ignore_errors=True)
    ok = codes[0] == 200 and bool(access) and bool(errors) and not work_logs and run.get("state") == "running" and run.get("restarts") == 0
    res = {"step": "faz-9/03-kok-olmayan-gorunum" if a.nonroot else "faz-9/02-paket-baglari",
           "runtime_user": "nobody (65534)" if a.nonroot else "root",
           "features": {k: features.get(k) for k in ("root", "landlock_abi", "seccomp",
                                                     "user_namespace_mount", "userns_limits")},
           "machine": f"{a.label or os.uname().machine + ' container'} ({os.uname().release}); board: ölçülmedi",
           "image": REF, "import_notes": links, "http_codes": codes,
           "run": {k: run.get(k) for k in ("state", "restarts")},
           "access_log_in_plugin_log": access[:1],
           "error_log_in_plugin_log": errors[:1], "log_files_in_work_folder": work_logs,
           "passed": ok}
    text = json.dumps(res, indent=1, ensure_ascii=False)
    print(text)
    if a.out:
        open(a.out, "w").write(text + "\n")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
