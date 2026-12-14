#!/usr/bin/env bash
# Full check: fmt, clippy, tests, ARM and x86 static builds, qemu smoke test,
# 32-bit x86 test run.
# Full log goes to /tmp; the screen shows one line per stage plus errors.
# Last line is always "check: OK" or "check: FAIL".
set -uo pipefail
cd "$(dirname "$0")/.."

LOG="${CHECK_LOG:-/tmp/edgeslot-check.log}"
: >"$LOG"
FAILED=0

# Tests make their scratch folders under TMPDIR (std::env::temp_dir) with
# the process id in the name, so each run left new ones behind (faz-16/02,
# D-132): this run gets its own folder, counted and removed at the end
# (kept for a look when a stage failed or with EDGESLOT_KEEP_TMP=1). A short name: tests put Unix sockets
# there (108-byte path limit). 1777 as /tmp: plugins run as other users.
tmp_before=$(find /tmp -maxdepth 1 -name 'edgeslot-*' ! -name 'edgeslot-check.log*' 2>/dev/null | wc -l)
RUN_TMP="$(mktemp -d /tmp/es.XXXX)" && chmod 1777 "$RUN_TMP" || exit 1
export TMPDIR="$RUN_TMP"
touch "$LOG.tmpmark"

stage() { # name, command...
    local name="$1"; shift
    echo "=== $name: $*" >>"$LOG"
    if "$@" >>"$LOG" 2>&1; then
        echo "  ok    $name"
    else
        echo "  FAIL  $name"
        FAILED=1
        # Show only the relevant tail of this stage's output.
        awk -v n="=== $name:" 'index($0,n)==1{p=1;next} p' "$LOG" \
            | grep -E '^(error|warning|thread|test .* FAILED|failures:|Diff in|---- )' \
            | head -n 30
    fi
}

smoke() { # qemu, binary
    local out
    out="$("$1" "$2" --version)" || return 1
    echo "$out"
    [[ "$out" == edgeslotd* ]]
}

stage fmt    cargo fmt --all -- --check
stage clippy cargo clippy --workspace --all-targets -- -D warnings
stage test   cargo test --workspace -q
if command -v shellcheck >/dev/null; then
    stage shellcheck shellcheck -s sh scripts/install.sh scripts/test_install_sh.sh scripts/install_fleet.sh scripts/test_install_fleet.sh
else
    echo "  skip  shellcheck (not installed)"
fi
stage seccomp-tables bash -c 'python3 scripts/gen_seccomp_tables.py >/dev/null && git diff --exit-code crates/edgeslotd/src/sandbox_tables.rs'
for t in aarch64-unknown-linux-musl armv7-unknown-linux-musleabihf x86_64-unknown-linux-musl i686-unknown-linux-musl; do
    stage "build-$t" cargo build -q --release -p edgeslotd -p edgeslot-tool -p container-run -p edgeslot-fleet --target "$t"
done

# One .slot package carrying the four static edgeslotd builds: the ELF
# arch detection must name each, and the signed package must verify
# (docs/PACKAGE.md).
pack4() {
    local d; d="$(mktemp -d)"
    mkdir "$d/p" && printf 'name = "es"\nversion = "1"\nexec = "edgeslotd"\n' >"$d/p/slot.toml"
    local bins=()
    for t in aarch64-unknown-linux-musl armv7-unknown-linux-musleabihf x86_64-unknown-linux-musl i686-unknown-linux-musl; do
        bins+=(--bin "target/$t/release/edgeslotd")
    done
    local es="cargo run -q -p edgeslotd --bin edgeslotd --"
    mkdir "$d/trusted" && $es keygen "$d/trusted/ci" >/dev/null &&
        $es pack "$d/p" -o "$d/es.slot" "${bins[@]}" --sign "$d/trusted/ci.key" >/dev/null &&
        $es inspect "$d/es.slot" | grep -q "arches   aarch64 armv7 x86_64 i686" &&
        $es unpack "$d/es.slot" "$d/u" --trust "$d/trusted" | grep -q "($(uname -m | sed 's/i.86/i686/'), signed: "
    local rc=$?; rm -rf "$d"; return $rc
}
stage package-4arch pack4

# Release build, dry run for one target with a throwaway key: the runtime
# slot it makes must install and verify (scripts/release.sh, faz-3/01), and
# install.sh must install, run and remove it (scripts/test_install_sh.sh);
# install_fleet.sh the fleet server (scripts/test_install_fleet.sh).
release_dry() {
    local d; d="$(mktemp -d)"
    local es=target/x86_64-unknown-linux-musl/release/edgeslotd
    mkdir "$d/trusted" && $es keygen "$d/trusted/ci" >/dev/null &&
        bash scripts/release.sh --key "$d/trusted/ci.key" --out "$d/dist" \
            --targets x86_64-unknown-linux-musl >/dev/null &&
        (cd "$d/dist" && sha256sum -c --quiet SHA256SUMS) &&
        $es install "$d/dist/edgeslotd-"*.slot --root "$d/rt" --trust "$d/trusted" >/dev/null &&
        "$d/rt/edgeslotd/current/edgeslotd" --version | grep -q '^edgeslotd ' &&
        $es inspect "$d/dist/meter-"*.slot | grep -q "signed   [0-9a-f]" &&
        FLEET_BIN=target/x86_64-unknown-linux-musl/release/edgeslot-fleet \
            sh scripts/test_install_sh.sh "$d/dist" >"$d/ish.log" 2>&1 &&
        sh scripts/test_install_fleet.sh "$d/dist" >"$d/ifl.log" 2>&1 ||
        { cat "$d/ish.log" "$d/ifl.log" 2>/dev/null; false; }
    local rc=$?; rm -rf "$d"; return $rc
}
stage release-dry release_dry

for pair in aarch64-unknown-linux-musl:qemu-aarch64 armv7-unknown-linux-musleabihf:qemu-arm; do
    t="${pair%%:*}"; q="${pair##*:}"
    bin="target/$t/release/edgeslotd"
    if ! command -v "$q" >/dev/null; then
        echo "  skip  smoke-$t ($q not installed)"
    elif [ -x "$bin" ]; then
        stage "smoke-$t" smoke "$q" "$bin"
    fi
done

# Whole test suite as armv7 binaries under qemu-user (catches 32-bit/ARM
# bugs; timings and limits are not meaningful there).
if [ -e /proc/sys/fs/binfmt_misc/qemu-arm ]; then
    stage test-armv7-qemu env EDGESLOT_UNDER_QEMU=1 \
        cargo test -q --workspace --target armv7-unknown-linux-musleabihf
else
    echo "  skip  test-armv7-qemu (no qemu-arm binfmt; sudo bash scripts/emu_gate.sh registers it)"
fi

# Whole test suite as i686 binaries, natively on the x86_64 kernel: 32-bit
# x86 code paths, and x86_64 plugins (C/Python SDK tests) under an i386
# runtime, i.e. the seccomp filter's cross-ABI sections.
stage test-i686 cargo test -q --workspace --target i686-unknown-linux-musl

# Footprint/latency regression thresholds (x86; see edgeslot-bench).
stage bench-build cargo build -q --release -p edgeslotd -p hello-plugin -p edgeslot-bench
if [ "$FAILED" = 0 ]; then
    stage bench-quick target/release/edgeslot-bench --quick
    grep -E '^ +[0-9]+ \|' "$LOG" | tail -n 2 | sed 's/^/  bench /'
fi

# Pull updates with real daemons and agents, small fleet (faz-4/05; the
# 20-device run is `python3 scripts/fleet_sim.py --out ...`).
stage fleet-sim python3 scripts/fleet_sim.py --devices 5 --canary 2

# The shell blocks of README.md and docs/ marked <!-- doc-check --> (faz-3/03).
stage doc-check python3 scripts/doc_check.py

# A caller scoped to one site sees nothing of another on any GET route;
# viewers write nothing; anonymous callers get 401 (faz-34/03).
stage scope-scan bash -c 'cargo build -q --release -p edgeslot-fleet -p edgeslot-tool && python3 scripts/scope_scan.py >/dev/null'

# Hostile device and operator text never becomes panel markup (faz-22/07);
# needs Node and Playwright, as the panel screenshots do.
if node -e 'require("playwright")' 2>/dev/null; then
    stage panel-xss bash -c 'cargo build -q --release -p edgeslot-fleet && python3 scripts/panel_xss_check.py'
fi

# The panel's QR encoder (faz-24/02): recorded symbols; zbarimg, when
# installed, reads each one back.
if command -v node >/dev/null; then
    stage panel-qr node scripts/qr_test.js
fi

for b in edgeslotd edgeslot container-run edgeslot-fleet; do
    if [ -x "target/aarch64-unknown-linux-musl/release/$b" ]; then
        echo "  info  aarch64 $b size: $(stat -c %s "target/aarch64-unknown-linux-musl/release/$b") bytes"
    fi
done
echo "  log   $LOG"
left=$(find "$RUN_TMP" -mindepth 1 -maxdepth 1 2>/dev/null | wc -l)
outside=$(( $(find /tmp -maxdepth 1 -name 'edgeslot-*' ! -name 'edgeslot-check.log*' 2>/dev/null | wc -l) - tmp_before ))
echo "info  tmp: $left entries left in TMPDIR by this run, $outside new /tmp/edgeslot-* outside it"
if [ "$outside" -gt 0 ]; then
    echo "warn  new /tmp/edgeslot-* outside TMPDIR:"
    find /tmp -maxdepth 1 -name 'edgeslot-*' ! -name 'edgeslot-check.log*' -newer "$LOG.tmpmark" 2>/dev/null | head -n 5
fi
# Folders kept by earlier failed runs go once nothing touched them for two
# hours (a run takes ~16 min): they added up to gigabytes (faz-27/02).
find /tmp -maxdepth 1 -type d -name 'es.????' -mmin +120 ! -path "$RUN_TMP" 2>/dev/null |
    while read -r old; do
        case "$old" in /tmp/es.????) rm -rf "$old" && echo "info  removed a kept tmp of an earlier run: $old" ;; esac
    done
if [ "${EDGESLOT_KEEP_TMP:-0}" = 1 ] || [ "$FAILED" = 1 ]; then
    echo "info  tmp kept: $RUN_TMP ($(du -sh "$RUN_TMP" 2>/dev/null | cut -f1))"
else
    case "$RUN_TMP" in /tmp/es.?*) rm -rf "$RUN_TMP" ;; esac
fi
rm -f "$LOG.tmpmark"

if [ "$FAILED" = 0 ]; then echo "check: OK"; else echo "check: FAIL"; exit 1; fi
