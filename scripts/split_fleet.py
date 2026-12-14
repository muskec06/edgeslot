#!/usr/bin/env python3
"""Build the standalone (private) fleet-server repository from this one (faz-35/00a).

    python3 scripts/split_fleet.py --out <dir> [--rev <commit>] [--url <public repo URL>]

<dir>/edgeslot-fleet becomes a git repository that keeps the history of
crates/edgeslot-fleet (git subtree split; the files go back under
crates/edgeslot-fleet in one move commit, so `git log --follow` works) plus
one commit that makes it a workspace of its own:

- the runtime crates (edgeslotd, edgeslot-tool) become git dependencies on
  this public repository, pinned to --rev (default: HEAD, which must be
  pushed);
- scripts/install.sh (embedded by the server, src/dist.rs) is copied from
  the same commit into crates/edgeslot-fleet/dist/; scripts/sync_runtime.sh
  moves the pin and the copy together;
- the agent-against-server test (crates/edgeslot-tool/tests/fleet.rs) moves
  to crates/edgeslot-fleet/tests/agent.rs and runs the `edgeslot` binary
  that check.sh builds from the pinned dependency;
- the fleet-only scripts, docs/FLEET.md and the fleet results move;
  the phase 18-34 gates come along as an archive (they drive the old
  monorepo layout: release.sh, runtime builds) and are not run by check.sh.

Nothing in this repository is changed. The public side of the move is
listed in docs/steps/faz-35/00b-filo-depo-tasima.md.
"""
import argparse
import os
import re
import shutil
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CRATE = "crates/edgeslot-fleet"

# Scripts that only exist for the fleet server (moved, not copied).
SCRIPTS = [
    "install_fleet.sh", "test_install_fleet.sh", "scope_scan.py", "upgrade_check.py",
    "panel_xss_check.py", "panel_xss_check.js", "panel_shots.js", "qr_test.js",
    "demo_video.js", "mock_idp.py", "fleet_scale.py", "history_load.py",
    "config_fill.py", "config_waves.py", "bulk_events.py",
] + ["gate_faz%d.py" % n for n in range(18, 35)]

DOCS = ["docs/FLEET.md"]

# Results whose name says they are about the fleet server.
RESULT_RE = re.compile(r"fleet|panel|scope-scan|upgrade|gate-faz(1[89]|2\d|3[0-4])\b|"
                       r"audit|config|backup|history|sites|oidc|sso|bulk")


def git(*args, cwd=ROOT, out=False):
    r = subprocess.run(["git", *args], cwd=cwd, check=True,
                       stdout=subprocess.PIPE if out else subprocess.DEVNULL,
                       stderr=subprocess.PIPE, text=True)
    return r.stdout.strip() if out else None


def show(rev, path):
    return subprocess.run(["git", "show", "%s:%s" % (rev, path)], cwd=ROOT, check=True,
                          stdout=subprocess.PIPE).stdout


def write(path, data):
    os.makedirs(os.path.dirname(path) or ".", exist_ok=True)
    mode = "wb" if isinstance(data, bytes) else "w"
    with open(path, mode) as f:
        f.write(data)


def workspace_toml(rev_toml):
    """The root manifest: workspace.package and profiles as in the monorepo."""
    pkg = re.search(r"\[workspace\.package\]\n(.*?)\n\n", rev_toml, re.S).group(1)
    pkg = "\n".join(line for line in pkg.splitlines()
                    if not line.startswith(("license", "repository", "publish")))
    rest = rev_toml[rev_toml.index("[workspace.lints.rust]"):]
    return ('[workspace]\nresolver = "2"\nmembers = ["crates/edgeslot-fleet"]\n\n'
            "[workspace.package]\n%s\n\n%s" % (pkg, rest))


def crate_toml(text, url, rev):
    for dep in ("edgeslotd", "edgeslot-tool"):
        text, n = re.subn(r'%s = \{ version = "[^"]*", path = "\.\./%s" \}' % (dep, dep),
                          '%s = { git = "%s", rev = "%s" }' % (dep, url, rev), text)
        if n != 1:
            sys.exit("split_fleet: no path dependency on %s in %s/Cargo.toml" % (dep, CRATE))
    text = text.replace("repository.workspace = true\n", "")
    return text


def agent_test(text):
    old = 'const BIN: &str = env!("CARGO_BIN_EXE_edgeslot");\n'
    if old not in text:
        sys.exit("split_fleet: the agent test no longer names CARGO_BIN_EXE_edgeslot")
    new = ('/// The `edgeslot` binary of the pinned runtime: check.sh builds it\n'
           '/// (`cargo build -p edgeslot-tool`) next to this test\'s target folder;\n'
           '/// EDGESLOT_BIN overrides it.\n'
           'static BIN_PATH: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {\n'
           '    if let Some(p) = std::env::var_os("EDGESLOT_BIN") {\n'
           '        return p.to_string_lossy().into_owned();\n'
           '    }\n'
           '    // CARGO_TARGET_TMPDIR is <target>/tmp; tests build in debug.\n'
           '    let p = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))\n'
           '        .parent()\n'
           '        .expect("target folder")\n'
           '        .join("debug")\n'
           '        .join("edgeslot");\n'
           '    assert!(p.exists(), "{} is missing: cargo build -p edgeslot-tool", p.display());\n'
           '    p.to_string_lossy().into_owned()\n'
           '});\n')
    text = text.replace(old, new)
    # Command::new(BIN) and the '{BIN}' wrapper script.
    text = text.replace("Command::new(BIN)", "Command::new(&*BIN_PATH)")
    text = text.replace("exec '{BIN}'", "exec '{bin}'")
    old = "exec '{bin}' \\\"$@\\\"\\n\"),"
    if old not in text:
        sys.exit("split_fleet: the agent wrapper script changed")
    text = text.replace(old, "exec '{bin}' \\\"$@\\\"\\n\", bin = BIN_PATH.as_str()),")
    if "BIN)" in text or "{BIN}" in text:
        sys.exit("split_fleet: a use of BIN in the agent test was not rewritten")
    return text


CHECK_SH = r'''#!/usr/bin/env bash
# Checks of the fleet server repository: format, lints, tests (the agent
# test drives the pinned runtime's `edgeslot` binary), the static musl build
# and the fleet-only scripts. Full log: /tmp/edgeslot-fleet-check.log.
set -uo pipefail
cd "$(dirname "$0")/.."
log=/tmp/edgeslot-fleet-check.log
: >"$log"
fail=0
stage() {
    local name=$1; shift
    if "$@" >>"$log" 2>&1; then echo "ok   $name"; else echo "FAIL $name"; fail=1; fi
}
stage fmt    cargo fmt --all -- --check
stage clippy cargo clippy --workspace --all-targets -- -D warnings
stage agent-bin cargo build -q -p edgeslot-tool --bin edgeslot
stage test   cargo test --workspace -q
for t in x86_64-unknown-linux-musl aarch64-unknown-linux-musl armv7-unknown-linux-musleabihf; do
    stage "build-$t" cargo build -q --release -p edgeslot-fleet --target "$t"
done
stage install-sh-pin bash scripts/sync_runtime.sh --verify
if command -v shellcheck >/dev/null; then
    stage shellcheck shellcheck -s sh scripts/install_fleet.sh scripts/test_install_fleet.sh
fi
stage scope-scan bash -c 'cargo build -q --release -p edgeslot-fleet -p edgeslot-tool && python3 scripts/scope_scan.py >/dev/null'
if command -v node >/dev/null && node -e 'require("playwright")' 2>/dev/null; then
    stage panel-xss bash -c 'cargo build -q --release -p edgeslot-fleet && python3 scripts/panel_xss_check.py'
    stage panel-qr node scripts/qr_test.js
fi
if [ "$fail" = 0 ]; then echo "check: OK"; else echo "check: FAIL (log: $log)"; exit 1; fi
'''

SYNC_SH = r'''#!/usr/bin/env bash
# Moves the runtime pin: edgeslotd and edgeslot-tool (git dependencies in
# crates/edgeslot-fleet/Cargo.toml) and the device installer the server
# serves (crates/edgeslot-fleet/dist/install.sh) always come from the same
# commit of the public repository.
#   bash scripts/sync_runtime.sh <commit>   pin and copy
#   bash scripts/sync_runtime.sh --verify   the copy matches the pin
set -euo pipefail
cd "$(dirname "$0")/.."
toml=crates/edgeslot-fleet/Cargo.toml
url=$(sed -n 's/^edgeslotd = { git = "\([^"]*\)".*/\1/p' "$toml")
cur=$(sed -n 's/^edgeslotd = { git = "[^"]*", rev = "\([0-9a-f]*\)".*/\1/p' "$toml")
[ -n "$url" ] && [ -n "$cur" ] || { echo "sync_runtime: no git pin in $toml" >&2; exit 1; }
rev=${1:?usage: sync_runtime.sh <commit>|--verify}
want=$cur
[ "$rev" = --verify ] || want=$rev
case "$want" in *[!0-9a-f]*|"") echo "sync_runtime: $want is not a commit id" >&2; exit 1 ;; esac
tmp=$(mktemp -d)
trap 'rm -r -- "$tmp"' EXIT
curl -fsSL "${url%.git}/raw/$want/scripts/install.sh" -o "$tmp/install.sh" 2>/dev/null ||
    curl -fsSL "https://raw.githubusercontent.com/${url#https://github.com/}/$want/scripts/install.sh" -o "$tmp/install.sh"
if [ "$rev" = --verify ]; then
    cmp -s "$tmp/install.sh" crates/edgeslot-fleet/dist/install.sh ||
        { echo "sync_runtime: dist/install.sh differs from $want" >&2; exit 1; }
    exit 0
fi
cp "$tmp/install.sh" crates/edgeslot-fleet/dist/install.sh
sed -i "s/rev = \"$cur\"/rev = \"$want\"/g" "$toml"
cargo update -q -p edgeslotd -p edgeslot-tool
echo "pinned $want"
'''

README = '''# edgeslot-fleet

The fleet server of [Edgeslot](%(url)s): device enrollment, health,
staged rollouts, configuration, audit and the web panel, in one static binary.

Proprietary: see LICENSE. The device side (runtime, `edgeslot agent`,
`install.sh`) is open source (Apache-2.0) in the public repository; this
server is built against a pinned commit of it (`scripts/sync_runtime.sh`).

- Build: `cargo build --release -p edgeslot-fleet`
- Check: `bash scripts/check.sh`
- Docs: docs/FLEET.md
'''


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--rev", default="HEAD")
    ap.add_argument("--url", default="https://github.com/muskec06/edgeslot")
    a = ap.parse_args()
    rev = git("rev-parse", a.rev, out=True)
    if git("status", "--porcelain", "--", CRATE, out=True):
        sys.exit("split_fleet: %s has uncommitted changes" % CRATE)
    out = os.path.abspath(a.out)
    dest = os.path.join(out, "edgeslot-fleet")
    if os.path.exists(dest):
        sys.exit("split_fleet: %s exists" % dest)
    os.makedirs(out, exist_ok=True)

    # History of the crate only, rewritten to the crate's root.
    work = os.path.join(out, "work")
    git("clone", "-q", "--no-local", ROOT, work)
    split = git("subtree", "split", "-q", "-P", CRATE, rev, cwd=work, out=True).split()[-1]
    git("init", "-q", "-b", "main", dest)
    git("fetch", "-q", work, split, cwd=dest)
    git("reset", "-q", "--hard", "FETCH_HEAD", cwd=dest)
    shutil.rmtree(work)  # our own fresh clone, a fixed name under --out

    env = dict(os.environ, GIT_AUTHOR_NAME="edgeslot split", GIT_COMMITTER_NAME="edgeslot split",
               GIT_AUTHOR_EMAIL="split@edgeslot.invalid", GIT_COMMITTER_EMAIL="split@edgeslot.invalid")

    def commit(msg):
        subprocess.run(["git", "add", "-A"], cwd=dest, check=True)
        subprocess.run(["git", "commit", "-qm", msg], cwd=dest, check=True, env=env)

    os.makedirs(os.path.join(dest, CRATE))
    for name in os.listdir(dest):
        if name not in (".git", "crates"):
            git("mv", name, os.path.join(CRATE, name), cwd=dest)
    commit("Move the fleet server under %s\n\nSplit from %s at %s." % (CRATE, a.url, rev))

    root_toml = show(rev, "Cargo.toml").decode()
    write(os.path.join(dest, "Cargo.toml"), workspace_toml(root_toml))
    p = os.path.join(dest, CRATE, "Cargo.toml")
    write(p, crate_toml(open(p).read(), a.url, rev))
    write(os.path.join(dest, "Cargo.lock"), show(rev, "Cargo.lock"))
    write(os.path.join(dest, "rust-toolchain.toml"), show(rev, "rust-toolchain.toml"))
    write(os.path.join(dest, ".cargo", "config.toml"), show(rev, ".cargo/config.toml"))
    write(os.path.join(dest, "LICENSE"), show(rev, CRATE + "/LICENSE"))
    write(os.path.join(dest, "README.md"), README % {"url": a.url})
    write(os.path.join(dest, ".gitignore"), "/target\n__pycache__/\n")
    # The installer the server serves (src/dist.rs) from the pinned commit.
    write(os.path.join(dest, CRATE, "dist", "install.sh"), show(rev, "scripts/install.sh"))
    p = os.path.join(dest, CRATE, "src", "dist.rs")
    src = open(p).read()
    if '"../../../scripts/install.sh"' not in src:
        sys.exit("split_fleet: src/dist.rs no longer embeds ../../../scripts/install.sh")
    write(p, src.replace('"../../../scripts/install.sh"', '"../dist/install.sh"'))
    write(os.path.join(dest, CRATE, "tests", "agent.rs"),
          agent_test(show(rev, "crates/edgeslot-tool/tests/fleet.rs").decode()))
    for s in SCRIPTS:
        write(os.path.join(dest, "scripts", s), show(rev, "scripts/" + s))
    for s in ("install_fleet.sh", "test_install_fleet.sh"):
        os.chmod(os.path.join(dest, "scripts", s), 0o755)
    write(os.path.join(dest, "scripts", "check.sh"), CHECK_SH)
    write(os.path.join(dest, "scripts", "sync_runtime.sh"), SYNC_SH)
    for d in DOCS:
        write(os.path.join(dest, d), show(rev, d))
    results = git("ls-tree", "-r", "--name-only", rev, "results", out=True).splitlines()
    moved = [r for r in results if RESULT_RE.search(os.path.basename(r))]
    for r in moved:
        write(os.path.join(dest, r), show(rev, r))
    write(os.path.join(dest, "scripts", "ARCHIVE.md"),
          "gate_faz18.py .. gate_faz34.py are the phase gates as they ran in the\n"
          "monorepo (release.sh, runtime builds from source); kept as a record\n"
          "with their results in results/, not run by check.sh.\n")
    subprocess.run(["cargo", "fmt", "--all"], cwd=dest, check=True)
    commit("Standalone workspace: runtime pinned at %s\n\nThe runtime crates are git "
           "dependencies; check.sh, sync_runtime.sh, the agent test, the fleet scripts, "
           "docs and results come from the monorepo at the same commit." % rev[:12])
    print("%s: %d commits, %d scripts, %d results; runtime pinned at %s"
          % (dest, int(git("rev-list", "--count", "HEAD", cwd=dest, out=True)),
             len(SCRIPTS), len(moved), rev[:12]))


if __name__ == "__main__":
    main()
