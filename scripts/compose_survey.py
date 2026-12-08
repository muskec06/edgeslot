#!/usr/bin/env python3
"""Field-style compose files as plugins (faz-12/04).

For each stack in scripts/compose/survey/: `edgeslot import-compose --mounts`,
install the packages that were made into one root, `edgeslotd run` it as
root for a while, then per service: imported or why not, run state and
restarts, which published ports accept, and the import notes. The notes and
errors are counted by cause.

With --container (faz-13/02) the services whose image does not convert run
in podman through container-run (`import-compose --container`): needs the
podman API service on /run/podman/podman.sock (given group edgeslot-engine,
mode 0660, as `install.sh --engine-group` does; D-129); their images are pulled before
the run, and the engine volumes they made are removed after it.

Usage: sudo python3 scripts/compose_survey.py [--out results/<file>.json] [--bin-dir target/release] [--secs 45] [--container]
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

import engine_sock  # scripts/engine_sock.py

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SURVEY = os.path.join(ROOT, "scripts", "compose", "survey")
CAUSES = [
    ("interpreted entrypoint", "an interpreted image"),
    ("bound folder not carried", "a bound folder is not carried"),
    ("bound folder carried as config", "a bound folder with one file"),
    ("devices not mapped", "`devices` is not mapped"),
    ("entrypoint script dropped", "dropped the entrypoint script"),
    ("user not applied", "`user`"),
    ("networks ignored", "networks"),
    ("run in the container engine", "run by the container engine"),
    ("not in the image", "not in the image"),
]


def port_open(p):
    try:
        with socket.create_connection(("127.0.0.1", p), timeout=0.3):
            return True
    except OSError:
        return False


def mirrored(text, mirror):
    """`image: x` lines with Docker Hub references through the mirror."""
    out = []
    for line in text.splitlines():
        k, sep, v = line.partition("image:")
        ref = v.strip().strip("\"'")
        if sep and not k.strip() and ref:
            first = ref.split("/")[0]
            if "/" not in ref:
                ref = f"{mirror}/library/{ref}"
            elif "." not in first and ":" not in first and first != "localhost":
                ref = f"{mirror}/{ref}"
            line = f"{k}image: {ref}"
        out.append(line)
    return "\n".join(out) + "\n"


def published(compose_text):
    """service -> published container ports, from the compose file (rough)."""
    out, svc, in_ports = {}, None, False
    for line in compose_text.splitlines():
        if line.startswith("  ") and not line.startswith("    ") and line.strip().endswith(":"):
            svc, in_ports = line.strip()[:-1], False
        elif line.strip() == "ports:":
            in_ports = True
        elif in_ports and line.strip().startswith("- "):
            p = line.strip()[2:].strip("\"'").split(":")[-1].split("/")[0]
            if p.isdigit():
                out.setdefault(svc, []).append(int(p))
        elif in_ports and not line.strip().startswith("- "):
            in_ports = False
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--bin-dir")
    ap.add_argument("--secs", type=int, default=45)
    ap.add_argument("--label", default="container")
    ap.add_argument("--only", help="comma-separated stack names")
    ap.add_argument("--container", action="store_true", help="interpreted images in podman (faz-13/02)")
    ap.add_argument("--mirror", help="pull Docker Hub images through this mirror (e.g. mirror.gcr.io), "
                    "for Docker Hub's anonymous pull limit; the compose files are copied, not changed")
    a = ap.parse_args()
    # Stacks share images (mosquitto): fetch each blob once (faz-14/04).
    os.environ.setdefault("EDGESLOT_BLOB_CACHE", os.path.join(tempfile.gettempdir(), "edgeslot-blob-cache"))
    if not a.bin_dir:
        subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool",
                        "-p", "container-run"],
                       cwd=ROOT, check=True)
    bins = os.path.abspath(a.bin_dir or os.path.join(ROOT, "target", "release"))
    es, tool = os.path.join(bins, "edgeslotd"), os.path.join(bins, "edgeslot")
    stacks = sorted(d for d in os.listdir(SURVEY) if os.path.isdir(os.path.join(SURVEY, d)))
    if a.only:
        stacks = [s for s in stacks if s in a.only.split(",")]
    extra, sock = [], "/run/podman/podman.sock"
    if a.container:
        if not os.path.exists(sock):
            sys.exit(f"compose_survey: {sock} missing: start `podman system service --time=0`")
        engine_sock.group_socket(sock)
        extra = ["--container", os.path.join(bins, "container-run")]
    engine_volumes = []
    w = tempfile.mkdtemp(prefix="es-survey-")
    os.chmod(w, 0o755)
    report = {}
    try:
        subprocess.run([es, "keygen", "k"], cwd=w, check=True, capture_output=True)
        os.makedirs(os.path.join(w, "trust"))
        shutil.copy(os.path.join(w, "k.pub"), os.path.join(w, "trust"))
        for st in stacks:
            if a.container:
                engine_sock.group_socket(sock)  # the engine may have made it anew
            compose = os.path.join(SURVEY, st, "docker-compose.yml")
            if a.mirror:
                copy = os.path.join(w, f"{st}-compose")
                shutil.copytree(os.path.join(SURVEY, st), copy)
                compose = os.path.join(copy, "docker-compose.yml")
                text = open(compose).read()
                open(compose, "w").write(mirrored(text, a.mirror))
            ports = published(open(compose).read())
            out = os.path.join(w, st)
            t0 = time.monotonic()
            imp = subprocess.run([tool, "import-compose", compose, "-o", out, "--sign", os.path.join(w, "k.key"),
                                  "--arch", os.uname().machine, "--mounts", *extra],
                                 capture_output=True, text=True, timeout=2400)
            import_s = round(time.monotonic() - t0, 1)
            services = {}
            for l in imp.stderr.splitlines():
                if l.startswith("note: ") and "license" not in l:
                    name, _, n = l[6:].partition(": ")
                    services.setdefault(name, {"notes": []})["notes"].append(n)
                elif l.startswith("edgeslot: service "):
                    name, _, e = l[len("edgeslot: service "):].partition(": ")
                    services.setdefault(name, {"notes": []})["error"] = e
            pkgs = sorted(p for p in os.listdir(out) if p.endswith(".slot")) if os.path.isdir(out) else []
            root, state = os.path.join(w, f"{st}-slots"), os.path.join(w, f"{st}-state")
            kinds, limits = {}, {}
            for p in pkgs:
                m = tomllib.loads(subprocess.run(["tar", "-xOf", os.path.join(out, p), "slot.toml"],
                                                 capture_output=True, text=True).stdout)
                kinds[p[:-5]] = "container" if m.get("exec") == "container-run" else "native"
                # Compose resource limits (faz-16/04): [limits] natively, engine args on the container path.
                margs = m.get("args", [])
                lim = dict(m.get("limits", {}))
                lim.update({k[2:]: margs[i + 1] for i, k in enumerate(margs[:-1]) if k in ("--memory", "--cpus")})
                if lim:
                    limits[p[:-5]] = lim
                if kinds[p[:-5]] == "container":
                    args = m.get("args", [])
                    img = args[args.index("--image") + 1]
                    subprocess.run(["podman", "pull", "-q", img], capture_output=True, timeout=1800)
                    engine_volumes += [args[i + 1].split(":")[0] for i, x in enumerate(args) if x == "--volume"]
            for p in pkgs:
                subprocess.run([es, "install", os.path.join(out, p), "--root", root,
                                "--trust", os.path.join(w, "trust")], check=True, capture_output=True)
            if pkgs:
                dlog = open(os.path.join(w, f"{st}-daemon.log"), "w")
                d = subprocess.Popen([es, "run", root, "--state-dir", state],
                                     stdout=subprocess.DEVNULL, stderr=dlog)
                time.sleep(a.secs)
                for p in pkgs:
                    n = p[:-5]
                    sv = services.setdefault(n, {"notes": []})
                    try:
                        run = json.load(open(os.path.join(root, n, "run.json")))
                    except (OSError, ValueError):
                        run = {"state": None}
                        sv["daemon_tail"] = open(os.path.join(w, f"{st}-daemon.log")).read().splitlines()[-6:]
                    if n in limits:
                        sv["limits"] = limits[n]
                    sv.update({"kind": kinds.get(n), "state": run.get("state"), "restarts": run.get("restarts"),
                               "rss_kb": run.get("rss_kb"), "detail": run.get("detail"),
                               "ports": {str(x): port_open(x) for x in ports.get(n, [])}})
                    try:
                        log = open(os.path.join(state, n, "plugin.log"), errors="replace").read().splitlines()
                    except OSError:
                        log = []
                    sv["log_tail"] = [l[:200] for l in log[-4:]]
                d.terminate()
                try:
                    d.wait(timeout=20)
                except subprocess.TimeoutExpired:
                    d.kill()
            for n, sv in services.items():
                sv["serves"] = bool(sv.get("ports")) and all(sv["ports"].values()) and sv.get("restarts") == 0
                sv["imported"] = "error" not in sv
            report[st] = {"import_seconds": import_s, "import_rc": imp.returncode, "services": services}
            if not services:
                report[st]["import_error"] = imp.stderr.strip()[-400:]
            print(st, {n: (s.get("imported"), s.get("state"), s.get("restarts"), s.get("ports")) for n, s in services.items()},
                  file=sys.stderr)
    finally:
        shutil.rmtree(w, ignore_errors=True)
        for v in engine_volumes:
            subprocess.run(["podman", "volume", "rm", "-f", v], capture_output=True)
    causes = {}
    for st in report.values():
        for sv in st["services"].values():
            for c, needle in CAUSES:
                if any(needle in t for t in sv["notes"] + [sv.get("error", "")]):
                    causes[c] = causes.get(c, 0) + 1
    allsv = [sv for st in report.values() for sv in st["services"].values()]
    res = {"step": "faz-12/04-gercek-compose",
           "machine": f"{os.uname().machine} {a.label} ({os.uname().release}); board: ölçülmedi",
           "runtime": "root", "container_fallback": a.container, "mirror": a.mirror, "secs": a.secs, "stacks": report,
           "services": len(allsv), "imported": sum(s["imported"] for s in allsv),
           "running_no_restart": sum(s.get("state") == "running" and s.get("restarts") == 0 for s in allsv),
           "serving_all_ports": sum(s["serves"] for s in allsv), "causes": causes}
    text = json.dumps(res, indent=1, ensure_ascii=False)
    print(text)
    if a.out:
        open(a.out, "w").write(text + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
