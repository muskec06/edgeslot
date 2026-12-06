#!/usr/bin/env python3
"""`edgeslot import --try` on the images that do not run unchanged (faz-8/03).

For each image: `edgeslot import <ref> --arch x86_64 --mounts --try <s>`;
the `suggest:` lines that are import options are then applied (by this
script, as an operator would; the tool itself never applies them) and the
import is tried again, up to 3 rounds. A suggestion counts as right when
applying it makes the next trial healthy (running, no restart, exposed
port open). Suggestions that are not options are kept as text; ADVICE lists the ones translated
by hand into options (marked "advice_applied").

Usage: python3 scripts/import_try.py [--out results/<file>.json] [--bin-dir target/release] [--only a,b] [--secs 10]
Needs root and network for the pulls. x86_64 only; board: not measured.
"""
import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
import shutil

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

# The images import_batch --import-arg=--mounts leaves (faz-8/02).
IMAGES = [
    ("telegraf", "mirror.gcr.io/library/telegraf:1.32-alpine"),
    ("node-exporter", "quay.io/prometheus/node-exporter:v1.8.2"),
    ("influxdb", "mirror.gcr.io/library/influxdb:2.7-alpine"),
    ("edgex-core-data", "edgexfoundry/core-data:3.1.1"),
    ("postgres", "mirror.gcr.io/library/postgres:16-alpine"),
    ("fluent-bit", "fluent/fluent-bit:3.1"),
    ("promtail", "grafana/promtail:3.4.2"),
]


# Advice (not an option) translated by hand, as an operator reading it would:
# (image, words in the suggestion, options).
# Configs an operator gives where a suggestion asks for one (--config):
# (image, file under scripts/configs).
CONFIGS = {"telegraf": "telegraf.conf", "fluent-bit": "fluent-bit.conf"}


# influxdb's data paths come as --env suggestions since faz-11/04 (the
# dropped entrypoint script's defaults); no advice left to translate.
ADVICE = []


def options(suggestion, name=None):
    """Import options a suggestion names, or None when it is advice."""
    if suggestion.startswith("--config <file>"):
        c = CONFIGS.get(name)
        return ["--config", os.path.join("scripts", "configs", c)] if c else None
    m = re.match(r"--net (\w+)", suggestion)
    if m:
        return ["--net", m.group(1)]
    m = re.match(r"--(read|write) (\S+?):", suggestion)
    if m:
        return ["--" + m.group(1), m.group(2)]
    m = re.match(r"--env (\w+=\S+?):", suggestion)
    if m:
        return ["--env", m.group(1)]
    if suggestion.startswith("--mounts"):
        return ["--mounts"]
    m = re.match(r'--init "<command>".*the image has: ([\w.+-]+)', suggestion)
    if m:
        return ["--init", m.group(1)]
    return None


def attempt(tool, key, ref, name, extra, secs, w):
    pkg = os.path.join(w, name + ".slot")
    p = subprocess.run([tool, "import", ref, "-o", pkg, "--sign", key, "--name", name, "--arch", "x86_64",
                        "--mounts", "--try", str(secs), *extra], capture_output=True, text=True, timeout=900,
                       cwd=ROOT)
    if os.path.exists(pkg):
        os.remove(pkg)
    lines = p.stderr.splitlines()
    tried = next((l[5:] for l in lines if l.startswith("try: ") and " for " in l and not l.startswith("try: |")), None)
    sugg = [l[9:] for l in lines if l.startswith("suggest: ")]
    healthy = bool(tried) and ": running, 0 restarts" in tried and "closed" not in tried
    return {"args": list(extra), "try": tried or (lines[-1] if lines else "?"), "healthy": healthy, "suggest": sugg}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--bin-dir")
    ap.add_argument("--only")
    ap.add_argument("--secs", type=int, default=10)
    a = ap.parse_args()
    if not a.bin_dir:
        subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool"],
                       cwd=ROOT, check=True)
    bins = os.path.abspath(a.bin_dir or os.path.join(ROOT, "target", "release"))
    es, tool = os.path.join(bins, "edgeslotd"), os.path.join(bins, "edgeslot")
    w = tempfile.mkdtemp(prefix="es-try-")
    rows = []
    try:
        subprocess.run([es, "keygen", "k"], cwd=w, check=True, capture_output=True)
        key = os.path.join(w, "k.key")
        for name, ref in IMAGES:
            if a.only and name not in a.only.split(","):
                continue
            rounds, extra = [], []
            for _ in range(3):
                r = attempt(tool, key, ref, name, extra, a.secs, w)
                rounds.append(r)
                new = [o for s in r["suggest"] for o in [options(s, name)] if o and not set(o) <= set(extra)]
                new += [o for img, words, o in ADVICE
                        if img == name and any(words in s for s in r["suggest"]) and not set(o) <= set(extra)]
                if r["healthy"] or not new:
                    break
                for o in new:
                    extra = extra + o
            first = rounds[0]
            row = {"name": name, "image": ref, "rounds": rounds,
                   "suggested": bool(first["suggest"]),
                   "fixed_by_suggestion": len(rounds) > 1 and rounds[-1]["healthy"],
                   "options": extra,
                   "advice_applied": any(img == name for img, _, _ in ADVICE) and len(rounds) > 1}
            rows.append(row)
            print(f"{name:16} {'fixed' if row['fixed_by_suggestion'] else ('advice' if row['suggested'] else 'none'):7} "
                  f"{' '.join(extra)}  {first['suggest'][:2]}", file=sys.stderr)
    finally:
        shutil.rmtree(w, ignore_errors=True)
    fixed = sum(r["fixed_by_suggestion"] for r in rows)
    res = {"step": "faz-9/05-config-yardimi" if a.only else "faz-8/03-import-deneme",
           "machine": f"x86_64 container ({os.uname().release}); board: ölçülmedi",
           "note": "import --mounts --try; suggested options applied by this script and tried again "
                   "(the tool only prints them); 'fixed' = the next trial is healthy",
           "secs": a.secs, "fixed_by_suggestion": fixed,
           "with_suggestion": sum(r["suggested"] for r in rows), "images": rows,
           "passed": all(r["fixed_by_suggestion"] for r in rows) if a.only else fixed >= 4}
    text = json.dumps(res, indent=1, ensure_ascii=False)
    print(text)
    if a.out:
        open(a.out, "w").write(text + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
