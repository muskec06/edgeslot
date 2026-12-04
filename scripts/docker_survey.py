#!/usr/bin/env python3
"""Which Docker images could become .slot packages? Measured, not guessed
(faz-4/06, D-068).

For each image: pull (linux/amd64), read its config (entrypoint, cmd,
user, env, ports, volumes), export its file system and look at the binary
that would run: static ELF, musl-dynamic, glibc-dynamic, a script for an
interpreter, or an init/supervisor for several processes. Also the base
(os-release), the architectures the registry offers, the absolute paths
the image declares (volumes, workdir) and the size. The image is removed
again afterwards.

Usage: python3 scripts/docker_survey.py [--out results/<file>.json] [image ...]
Needs: docker, readelf.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile

IMAGES = [
    # MQTT / messaging
    "eclipse-mosquitto:2", "emqx/nanomq:latest", "nats:latest", "redis:7-alpine",
    "rabbitmq:3-alpine", "hivemq/hivemq-ce:latest",
    # industrial / IoT bridges and flows
    "nodered/node-red:latest", "koenkk/zigbee2mqtt:latest", "edgexfoundry/core-data:3.1.1",
    # telemetry
    "telegraf:latest", "fluent/fluent-bit:latest", "timberio/vector:latest-alpine", "grafana/promtail:latest",
    "prom/node-exporter:latest", "prom/blackbox-exporter:latest", "prom/pushgateway:latest",
    # storage / TSDB
    "victoriametrics/victoria-metrics:latest", "influxdb:2-alpine", "prom/prometheus:latest", "grafana/loki:latest",
    "postgres:16-alpine",
    # proxies / network
    "caddy:2-alpine", "traefik:latest", "nginx:alpine", "coredns/coredns:latest",
    # dashboards
    "grafana/grafana:latest",
]

INTERPRETERS = re.compile(r"^(python[0-9.]*|node|nodejs|java|ruby|perl|php[0-9.]*|bash|sh|dash|ash|erl|beam\.smp|pwsh)$")


def sh(cmd, **kw):
    return subprocess.run(cmd, capture_output=True, text=True, **kw)


def arches(image):
    r = sh(["docker", "manifest", "inspect", image])
    if r.returncode != 0:
        return None
    try:
        m = json.loads(r.stdout)
    except ValueError:
        return None
    out = set()
    for e in m.get("manifests", []):
        p = e.get("platform", {})
        if p.get("os") != "linux" or p.get("architecture") in (None, "unknown"):
            continue
        a = p["architecture"] + (p.get("variant") or "")
        out.add({"amd64": "x86_64", "arm64v8": "aarch64", "arm64": "aarch64", "armv7": "armv7",
                 "386": "i686"}.get(a, a))
    return sorted(out) or None


def resolve(root, name, path_env):
    """The file `name` names inside the image, following symlinks within it."""
    cands = [name] if "/" in name else [os.path.join(d, name) for d in path_env.split(":") if d]
    for c in cands:
        p = c
        for _ in range(20):
            full = os.path.join(root, p.lstrip("/"))
            if os.path.islink(full):
                t = os.readlink(full)
                p = t if t.startswith("/") else os.path.normpath(os.path.join(os.path.dirname(p), t))
                continue
            if os.path.isfile(full):
                return p, full
            break
    return None, None


def elf_info(full):
    with open(full, "rb") as f:
        head = f.read(256)
    if head.startswith(b"#!"):
        line = head.split(b"\n", 1)[0][2:].decode(errors="replace").strip()
        return {"kind": "script", "shebang": line}
    if not head.startswith(b"\x7fELF"):
        return {"kind": "other"}
    hdr = sh(["readelf", "-lW", full]).stdout
    dyn = sh(["readelf", "-dW", full]).stdout
    interp = re.search(r"Requesting program interpreter: ([^\]]+)\]", hdr)
    needed = re.findall(r"\(NEEDED\)\s+Shared library: \[([^\]]+)\]", dyn)
    if not interp:
        return {"kind": "static-pie" if "DYN" in sh(["readelf", "-hW", full]).stdout else "static",
                "needed": needed}
    i = interp.group(1)
    return {"kind": "musl" if "musl" in i else "glibc" if "ld-linux" in i else "dynamic-other",
            "interpreter": i, "needed": needed}


def classify(entry, info, user):
    """static / musl-dynamic / glibc-dynamic / interpreted / not convertible."""
    reasons = []
    k = info.get("kind")
    if k == "script":
        prog = os.path.basename(info["shebang"].split()[0])
        if prog == "env" and len(info["shebang"].split()) > 1:
            prog = info["shebang"].split()[1]
        cls = "interpreted"
        reasons.append(f"program is a {prog} script")
    elif k in ("static", "static-pie"):
        cls = "static"
    elif k == "musl":
        cls = "musl-dynamic"
    elif k == "glibc":
        cls = "glibc-dynamic"
    else:
        cls = "not-convertible"
        reasons.append(f"program is {k}")
    if entry and INTERPRETERS.match(os.path.basename(entry)) and cls != "interpreted":
        cls = "interpreted"
        reasons.append(f"runs the {os.path.basename(entry)} interpreter")
    if not user or user in ("0", "root", "0:0"):
        reasons.append("runs as root (no USER)")
    return cls, reasons


def survey(image):
    rec = {"image": image}
    p = sh(["docker", "pull", "-q", "--platform", "linux/amd64", image])
    if p.returncode != 0:
        rec["error"] = p.stderr.strip().splitlines()[-1] if p.stderr.strip() else "pull failed"
        return rec
    try:
        cfg = json.loads(sh(["docker", "image", "inspect", image]).stdout)[0]
        c = cfg.get("Config") or {}
        env = dict(e.split("=", 1) for e in (c.get("Env") or []) if "=" in e)
        run = (c.get("Entrypoint") or []) + (c.get("Cmd") or [])
        rec.update({
            "size_mb": round(cfg.get("Size", 0) / 1e6, 1),
            "entrypoint": c.get("Entrypoint"), "cmd": c.get("Cmd"), "user": c.get("User") or "",
            "workdir": c.get("WorkingDir") or "", "ports": sorted((c.get("ExposedPorts") or {}).keys()),
            "volumes": sorted((c.get("Volumes") or {}).keys()), "env": sorted(env.keys()),
            "arches": arches(image),
        })
        cid = sh(["docker", "create", "--platform", "linux/amd64", image]).stdout.strip()
        tmp = tempfile.mkdtemp(prefix="es-survey-")
        try:
            exp = subprocess.Popen(["docker", "export", cid], stdout=subprocess.PIPE)
            with tarfile.open(fileobj=exp.stdout, mode="r|") as t:
                for m in t:
                    if m.isdev() or m.name.startswith(("dev/", "proc/", "sys/")):
                        continue
                    try:
                        t.extract(m, tmp, set_attrs=False, filter="fully_trusted")
                    except (OSError, tarfile.TarError):
                        pass
            exp.wait()
            osr = os.path.join(tmp, "etc/os-release")
            base = "scratch/distroless"
            if os.path.isfile(osr):
                d = dict(ln.split("=", 1) for ln in open(osr).read().splitlines() if "=" in ln)
                base = (d.get("ID", "?").strip('"') + " " + d.get("VERSION_ID", "").strip('"')).strip()
                if "PRETTY_NAME" in d and "distroless" in d["PRETTY_NAME"].lower():
                    base = "distroless (" + base + ")"
            rec["base"] = base
            rec["has_shell"] = os.path.exists(os.path.join(tmp, "bin/sh"))
            # The program that runs: walk the command line past a PID-1 helper
            # (tini, dumb-init) and an entrypoint shell script that execs its
            # first argument, to the program itself.
            path_env = env.get("PATH", "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin")
            notes, chain, info, entry = [], [], {"kind": "missing"}, None
            words = [w for w in run if w != "--"]
            i = 0
            while i < len(words) and i < 5:
                w = words[i]
                if "/" in w and not w.startswith("/"):
                    w = os.path.normpath(os.path.join(rec["workdir"] or "/", w))
                e, full = resolve(tmp, w, path_env)
                if not full:
                    if i == 0:
                        entry, info = words[0], {"kind": "missing"}
                    break
                entry, info = e, elf_info(full)
                chain.append(e)
                base = os.path.basename(e)
                if base in ("tini", "dumb-init", "docker-init"):
                    notes.append(f"{base} as PID 1 (not needed under edgeslotd)")
                    i += 1
                    while i < len(words) and words[i].startswith("-"):
                        i += 1
                    continue
                if base in ("s6-svscan", "s6-overlay-suexec", "supervisord", "runsvdir") or e == "/init":
                    notes.append(f"{base}: several supervised processes")
                    info = {"kind": "supervisor"}
                    break
                if info.get("kind") == "script" and i + 1 < len(words):
                    sb = info["shebang"].split()
                    shell = os.path.basename(sb[1] if os.path.basename(sb[0]) == "env" and len(sb) > 1 else sb[0])
                    if shell in ("sh", "bash", "ash", "dash"):
                        notes.append(f"{base}: {shell} wrapper (env setup, then exec)")
                        i += 1
                        continue
                break
            rec["chain"] = chain
            rec["runs"] = entry
            rec["elf"] = info
            cls, reasons = classify(entry, info, rec["user"])
            rec["class"] = cls
            rec["notes"] = notes + reasons
        finally:
            sh(["docker", "rm", "-f", cid])
            shutil.rmtree(tmp, ignore_errors=True)
    finally:
        sh(["docker", "rmi", "-f", image])
    return rec


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("images", nargs="*")
    a = ap.parse_args()
    rows = []
    for img in a.images or IMAGES:
        r = survey(img)
        rows.append(r)
        print(f"{img:45} {r.get('class', 'ERROR'):16} {r.get('base', ''):22} {r.get('size_mb', '')}MB "
              f"{','.join(r.get('arches') or [])} {'; '.join(r.get('notes', [])) or r.get('error', '')}",
              file=sys.stderr, flush=True)
    counts = {}
    for r in rows:
        counts[r.get("class", "error")] = counts.get(r.get("class", "error"), 0) + 1
    res = {"step": "faz-4/06-docker-arastirma", "machine": "x86_64 container, docker, linux/amd64 images",
           "counts": counts, "images": rows}
    text = json.dumps(res, indent=1, ensure_ascii=False)
    if a.out:
        open(a.out, "w").write(text + "\n")
    else:
        print(text)


if __name__ == "__main__":
    main()
