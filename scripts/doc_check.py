#!/usr/bin/env python3
"""Runs the shell blocks of the docs that are marked as checkable.

A block is checked when the line before its ```sh fence is

    <!-- doc-check -->                 the block must exit 0
    <!-- doc-check expect=REGEX -->    ... and its output must match REGEX

Each block runs with `bash -e` in a fresh scratch folder that holds links to
the repository's sdk/, examples/ and scripts/, with target/release first on
PATH (edgeslotd is built first). Background jobs a block leaves behind are
killed. Usage: python3 scripts/doc_check.py [--bin-dir DIR | --refs-only] [files...]
  --bin-dir DIR  use the edgeslotd in DIR (e.g. an installed release) instead
                 of building target/release
  --refs-only    only the reference check, of the files named or of all
                 top-level docs: scripts/ paths, and the API table of
                 docs/FLEET.md where the fleet server's source is present
                 (its own repository, D-223)
"""

import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DOCS = ["README.md", "docs/MANIFEST.md", "docs/PLUGINS.md", "docs/PACKAGE.md", "docs/REPO.md"]
MARK = re.compile(r"^<!-- doc-check(?: expect=(.*?))? -->$")
LINKS = ["sdk", "examples", "scripts"]
TIMEOUT = 120
# References checked in every top-level doc (faz-34/04): each scripts/ path
# exists, and each route in an API table of FLEET.md is one the server has
# (where crates/edgeslot-fleet exists: the fleet server's repository).
REF_DOCS = ["README.md"] + [os.path.join("docs", f) for f in sorted(os.listdir(os.path.join(ROOT, "docs")))
                            if f.endswith(".md")]
# `edgeslot:scripts/...` names a file of the public repository from the fleet
# server's repository (D-223): not checked here.
SCRIPT_REF = re.compile(r"(?<!edgeslot:)\bscripts/[A-Za-z0-9_./-]*[A-Za-z0-9_]")
API_ROW = re.compile(r"^\| `(GET|POST|PUT|PATCH|DELETE) (/[^` ]*)`")
CODE_ROUTE = re.compile(r'\("(GET|POST|PUT|PATCH|DELETE)"(?: \| "[A-Z]+")*, \[([^\]]*)\]\)')


def server_routes():
    """(method, segments) of each match arm of the fleet server; a segment is
    a set of literals, None (any one) or "..." (the rest)."""
    out = []
    src = os.path.join(ROOT, "crates", "edgeslot-fleet", "src")
    if not os.path.isdir(src):
        return None
    for f in sorted(os.listdir(src)):
        text = open(os.path.join(src, f), encoding="utf-8").read()
        for m in re.finditer(r'\(((?:"[A-Z]+"(?: \| )?)+|_), \[([^\]]*)\]\)', text):
            methods = set(re.findall(r'"([A-Z]+)"', m.group(1))) or {"*"}
            segs = []
            for part in [x.strip() for x in m.group(2).split(",") if x.strip()]:
                if ".." in part:
                    segs.append("...")
                elif '"' in part:
                    segs.append(set(re.findall(r'"([^"]*)"', part)))
                else:
                    segs.append(None)
            out.append((methods, segs))
    return out


def route_known(routes, method, path):
    parts = [p for p in path.split("?")[0].strip("/").split("/") if p]
    if parts[:2] == ["api", "v1"]:
        rest = parts[2:]
    else:
        rest = parts
    for methods, segs in routes:
        # Arms for any method mostly dispatch to the handlers below them;
        # those naming three literal segments are handlers themselves.
        if "*" in methods:
            if sum(1 for x in segs if isinstance(x, set)) < 3:
                continue
        elif method not in methods:
            continue
        for cand in (rest, parts):
            ok, i = True, 0
            for i, seg in enumerate(segs):
                if seg == "...":
                    break
                if i >= len(cand):
                    ok = False
                    break
                word = cand[i]
                if seg is not None and word not in seg and not (word.startswith("<") or word.startswith("{")):
                    ok = False
                    break
            else:
                ok = ok and len(cand) == len(segs)
            if ok:
                return True
    return False


def variants(path):
    """A documented path's spellings: `[/<id>]` with and without, `a|b` each."""
    opt = re.search(r"\[([^\]]*)\]", path)
    if opt:
        return variants(path[:opt.start()] + path[opt.end():]) + \
            variants(path[:opt.start()] + opt.group(1) + path[opt.end():])
    out = [""]
    for seg in path.split("/"):
        out = [o + ("/" if o or seg == "" else "") + alt for o in out for alt in seg.split("|")]
    return [o.replace("//", "/") for o in out]


def check_refs(docs=None):
    """Missing scripts and unknown API routes the docs name."""
    bad = []
    routes = server_routes()
    for d in docs or REF_DOCS:
        for n, line in enumerate(open(os.path.join(ROOT, d), encoding="utf-8").read().splitlines(), 1):
            for ref in SCRIPT_REF.findall(line):
                if not os.path.exists(os.path.join(ROOT, ref.rstrip("."))):
                    bad.append(f"{d}:{n}: {ref} does not exist")
            m = API_ROW.match(line)
            if m and d == "docs/FLEET.md" and routes is not None:
                for path in variants(m.group(2).replace("\\|", "|").split("?")[0]):
                    if not route_known(routes, m.group(1), path):
                        bad.append(f"{d}:{n}: {m.group(1)} {path} is not a server route")
    return bad


def blocks(path):
    lines = open(path, encoding="utf-8").read().splitlines()
    for i, line in enumerate(lines):
        m = MARK.match(line.strip())
        if not m or i + 1 >= len(lines) or not lines[i + 1].startswith("```sh"):
            continue
        end = next(j for j in range(i + 2, len(lines)) if lines[j].startswith("```"))
        yield i + 1, m.group(1), "\n".join(lines[i + 2:end]) + "\n"


def run(code, bin_dir):
    work = tempfile.mkdtemp(prefix="doc-check-")
    os.chmod(work, 0o755)  # plugins run as their own users when root runs the daemon
    for name in LINKS:
        os.symlink(os.path.join(ROOT, name), os.path.join(work, name))
    env = dict(os.environ, PATH=bin_dir + ":" + os.environ["PATH"])
    p = subprocess.Popen(["bash", "-e", "-c", code], cwd=work, env=env, text=True,
                         stdout=subprocess.PIPE, stderr=subprocess.STDOUT, start_new_session=True)
    try:
        out, _ = p.communicate(timeout=TIMEOUT)
    except subprocess.TimeoutExpired:
        out, rc = "", "timeout"
    else:
        rc = p.returncode
    try:
        os.killpg(p.pid, signal.SIGKILL)  # leftover background jobs
    except ProcessLookupError:
        pass
    shutil.rmtree(work, ignore_errors=True)
    return rc, out or ""


def main():
    args = sys.argv[1:]
    bin_dir = os.path.join(ROOT, "target/release")
    if args[:1] == ["--refs-only"]:
        bad = check_refs(args[1:])
        for b in bad:
            print("FAIL " + b)
        print(f"doc_check: {len(bad)} broken references")
        sys.exit(1 if bad else 0)
    if args[:1] == ["--bin-dir"]:
        bin_dir, args = os.path.abspath(args[1]), args[2:]
    else:
        build = subprocess.run(["cargo", "build", "-q", "--release", "-p", "edgeslotd", "-p", "edgeslot-tool"],
                               cwd=ROOT)
        if build.returncode != 0:
            sys.exit("doc_check: build failed")
    files = args or DOCS
    total = failed = 0
    for f in files:
        for line, expect, code in blocks(os.path.join(ROOT, f)):
            total += 1
            rc, out = run(code, bin_dir)
            ok = rc == 0 and (expect is None or re.search(expect, out, re.M))
            print(f"{'PASS' if ok else 'FAIL'} {f}:{line}")
            if not ok:
                failed += 1
                print(f"  exit {rc}" + (f", output does not match {expect!r}" if rc == 0 else ""))
                for l in out.splitlines()[-15:]:
                    print("  | " + l)
    bad = check_refs()
    for b in bad:
        print("FAIL " + b)
    print(f"doc_check: {total} blocks, {failed} failed; {len(bad)} broken references")
    sys.exit(1 if failed or total == 0 or bad else 0)


if __name__ == "__main__":
    main()
