#!/usr/bin/env python3
"""Runs the shell blocks of the docs that are marked as checkable.

A block is checked when the line before its ```sh fence is

    <!-- doc-check -->                 the block must exit 0
    <!-- doc-check expect=REGEX -->    ... and its output must match REGEX

Each block runs with `bash -e` in a fresh scratch folder that holds links to
the repository's sdk/, examples/ and scripts/, with target/release first on
PATH (edgeslotd is built first). Background jobs a block leaves behind are
killed. Usage: python3 scripts/doc_check.py [--bin-dir DIR] [files...]
  --bin-dir DIR  use the edgeslotd in DIR (e.g. an installed release) instead
                 of building target/release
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
    print(f"doc_check: {total} blocks, {failed} failed")
    sys.exit(1 if failed or total == 0 else 0)


if __name__ == "__main__":
    main()
