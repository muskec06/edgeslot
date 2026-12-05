#!/usr/bin/env python3
"""Delta downloads between real versions of imported images (faz-6/02).

For each pair: `edgeslot import` both versions (x86_64, aarch64, armv7, as
a published package would carry), `edgeslot repo add` them to a repository
served here with byte ranges, then `edgeslot fetch` the old and the new
version into one cache, as a device's agent does. Measured: bytes the
server sent for the new version (chunk list + ranges) against its size.
The `config-only` pair is one image imported twice with another version
number (a manifest change: the best case).

With --split each version is imported as one package per architecture
(`edgeslot import --split`, faz-6/02b) and the device (x86_64) downloads
only its own; new_size is then the size of the x86_64 package.

Usage: python3 scripts/delta_measure.py [--split] [--out results/<file>.json] [--bin-dir target/release]
Needs: network to the registries. x86 numbers; the bytes do not depend on the machine.
"""
import argparse
import functools
import http.server
import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

PAIRS = [
    ("nats", "mirror.gcr.io/library/nats:2.10.21-alpine", "mirror.gcr.io/library/nats:2.10.22-alpine", []),
    ("node-exporter", "quay.io/prometheus/node-exporter:v1.8.1", "quay.io/prometheus/node-exporter:v1.8.2", []),
    ("fluent-bit", "fluent/fluent-bit:3.1.9", "fluent/fluent-bit:3.1.10", []),
    ("mosquitto", "mirror.gcr.io/library/eclipse-mosquitto:2.0.18", "mirror.gcr.io/library/eclipse-mosquitto:2.0.20", []),
    ("config-only", "mirror.gcr.io/library/nats:2.10.22-alpine", "mirror.gcr.io/library/nats:2.10.22-alpine",
     ["--version", "{v}"]),
]


class RangeHandler(http.server.SimpleHTTPRequestHandler):
    """Static files with single byte ranges; counts the bytes sent."""
    sent = 0

    def log_message(self, *a):
        pass

    def do_GET(self):
        path = self.translate_path(self.path)
        if not os.path.isfile(path):
            self.send_error(404)
            return
        size = os.path.getsize(path)
        start, end = 0, size
        rng = self.headers.get("Range")
        if rng and rng.startswith("bytes="):
            a, _, b = rng[6:].partition("-")
            start, end = int(a), (int(b) + 1 if b else size)
            self.send_response(206)
            self.send_header("Content-Range", f"bytes {start}-{end - 1}/{size}")
        else:
            self.send_response(200)
        self.send_header("Content-Length", str(end - start))
        self.end_headers()
        with open(path, "rb") as f:
            f.seek(start)
            data = f.read(end - start)
        self.wfile.write(data)
        type(self).sent += len(data)


def sh(cmd, **kw):
    return subprocess.run(cmd, capture_output=True, text=True, **kw)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out")
    ap.add_argument("--bin-dir")
    ap.add_argument("--split", action="store_true")
    a = ap.parse_args()
    if not a.bin_dir:
        sh(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool"], cwd=ROOT, check=True)
    bins = os.path.abspath(a.bin_dir or os.path.join(ROOT, "target/release"))
    es, tool = os.path.join(bins, "edgeslotd"), os.path.join(bins, "edgeslot")
    w = tempfile.mkdtemp(prefix="es-delta-")
    rows = []
    try:
        sh([es, "keygen", "k"], cwd=w, check=True)
        os.makedirs(os.path.join(w, "trust"))
        shutil.copy(os.path.join(w, "k.pub"), os.path.join(w, "trust"))
        for name, old, new, extra in PAIRS:
            row = {"name": name, "old": old, "new": new}
            repo = os.path.join(w, "repo-" + name)
            versions = []
            for i, ref in enumerate((old, new)):
                pkg = os.path.join(w, f"{name}-{i}.slot")
                args = [x.replace("{v}", f"1.0.{i}") for x in extra]
                p = sh([tool, "import", ref, "-o", pkg, "--sign", os.path.join(w, "k.key"), "--name", name,
                        "--arch", "x86_64,aarch64,armv7", *args] + (["--split"] if a.split else []))
                if p.returncode != 0:
                    row["error"] = p.stderr.strip().splitlines()[-1]
                    break
                versions.append(p.stdout.strip().splitlines()[-1].split()[1])
                files = p.stdout.strip().splitlines()[-1].split(" -> ")[1].split()
                sh([tool, "repo", "add", repo, *files, "--sign", os.path.join(w, "k.key")], check=True)
                if a.split:
                    row.setdefault("all_arch_size", []).append(sum(os.path.getsize(f) for f in files))
                    size_new = os.path.getsize(os.path.join(w, f"{name}-{i}-x86_64.slot"))
            if "error" in row:
                print(f"{name}: {row['error']}", file=sys.stderr)
                rows.append(row)
                continue
            srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(RangeHandler, directory=repo))
            threading.Thread(target=srv.serve_forever, daemon=True).start()
            url = f"http://127.0.0.1:{srv.server_address[1]}/"
            cache = os.path.join(w, "cache-" + name)
            sent = []
            for v in versions:
                RangeHandler.sent = 0
                sh([tool, "fetch", f"{name}@{v}", "--repo", url, "--trust", os.path.join(w, "trust"),
                    "--cache", cache], check=True)
                sent.append(RangeHandler.sent)
            srv.shutdown()
            if a.split:
                size = size_new
            else:
                size = os.path.getsize(os.path.join(repo, "pkgs", f"{name}-{versions[1]}.slot"))
            index_bytes = sum(os.path.getsize(os.path.join(repo, f)) for f in ("index", "index.sig"))
            row.update({"versions": versions, "new_size": size,
                        "new_sent": sent[1] - index_bytes, "first_sent": sent[0] - index_bytes,
                        "saved_percent": round(100 * (1 - (sent[1] - index_bytes) / size), 1)})
            print(f"{name}: {row['new_sent']} of {size} bytes ({row['saved_percent']} % saved)", file=sys.stderr)
            rows.append(row)
    finally:
        shutil.rmtree(w, ignore_errors=True)
    res = {"step": "faz-6/02b-mimari-basina-paket" if a.split else "faz-6/02-delta-guncelleme",
           "machine": f"x86_64 container ({os.uname().release}); bytes do not depend on the machine",
           "note": "new_sent: bytes served for the new version (chunk list + ranges; index excluded), "
                   + ("one package per architecture; new_size: the x86_64 package; "
                      "all_arch_size: the three packages of each version together" if a.split
                      else "packages carry x86_64, aarch64 and armv7"),
           "pairs": rows,
           "criterion": "every pair imports; no pair costs more than 1 % over a whole download; "
                        "the config-only pair saves at least 90 %",
           "passed": all("error" not in r and r["new_sent"] <= r["new_size"] * 1.01 for r in rows)
           and all(r.get("saved_percent", 0) >= 90 for r in rows if r["name"] == "config-only")}
    text = json.dumps(res, indent=2, ensure_ascii=False)
    print(text)
    if a.out:
        open(a.out, "w").write(text + "\n")
    return 0 if res["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
