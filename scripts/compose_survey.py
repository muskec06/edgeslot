#!/usr/bin/env python3
"""Field-style compose files as plugins (faz-12/04).

For each stack in scripts/compose/survey/: `edgeslot import-compose --mounts`,
install the packages that were made into one root, `edgeslotd run` it as
root for a while, then per service: imported or why not, run state and
restarts, which published ports accept, and the import notes. The notes and
errors are counted by cause.

Usage: sudo python3 scripts/compose_survey.py [--out results/<file>.json] [--bin-dir target/release] [--secs 45]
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
    ("not in the image", "not in the image"),
]


def port_open(p):
    try:
        with socket.create_connection(("127.0.0.1", p), timeout=0.3):
            return True
    except OSError:
        return False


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
    a = ap.parse_args()
    if not a.bin_dir:
        subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool"],
                       cwd=ROOT, check=True)
    bins = os.path.abspath(a.bin_dir or os.path.join(ROOT, "target", "release"))
    es, tool = os.path.join(bins, "edgeslotd"), os.path.join(bins, "edgeslot")
    stacks = sorted(d for d in os.listdir(SURVEY) if os.path.isdir(os.path.join(SURVEY, d)))
    if a.only:
        stacks = [s for s in stacks if s in a.only.split(",")]
    w = tempfile.mkdtemp(prefix="es-survey-")
    os.chmod(w, 0o755)
    report = {}
    try:
        subprocess.run([es, "keygen", "k"], cwd=w, check=True, capture_output=True)
        os.makedirs(os.path.join(w, "trust"))
        shutil.copy(os.path.join(w, "k.pub"), os.path.join(w, "trust"))
        for st in stacks:
            compose = os.path.join(SURVEY, st, "docker-compose.yml")
            ports = published(open(compose).read())
            out = os.path.join(w, st)
            t0 = time.monotonic()
            imp = subprocess.run([tool, "import-compose", compose, "-o", out, "--sign", os.path.join(w, "k.key"),
                                  "--arch", os.uname().machine, "--mounts"],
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
            for p in pkgs:
                subprocess.run([es, "install", os.path.join(out, p), "--root", root,
                                "--trust", os.path.join(w, "trust")], check=True, capture_output=True)
            if pkgs:
                d = subprocess.Popen([es, "run", root, "--state-dir", state],
                                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                time.sleep(a.secs)
                for p in pkgs:
                    n = p[:-5]
                    sv = services.setdefault(n, {"notes": []})
                    run = json.load(open(os.path.join(root, n, "run.json")))
                    sv.update({"state": run.get("state"), "restarts": run.get("restarts"),
                               "rss_kb": run.get("rss_kb"),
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
            print(st, {n: (s.get("imported"), s.get("state"), s.get("restarts"), s.get("ports")) for n, s in services.items()},
                  file=sys.stderr)
    finally:
        shutil.rmtree(w, ignore_errors=True)
    causes = {}
    for st in report.values():
        for sv in st["services"].values():
            for c, needle in CAUSES:
                if any(needle in t for t in sv["notes"] + [sv.get("error", "")]):
                    causes[c] = causes.get(c, 0) + 1
    allsv = [sv for st in report.values() for sv in st["services"].values()]
    res = {"step": "faz-12/04-gercek-compose",
           "machine": f"{os.uname().machine} {a.label} ({os.uname().release}); board: ölçülmedi",
           "runtime": "root", "secs": a.secs, "stacks": report,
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
