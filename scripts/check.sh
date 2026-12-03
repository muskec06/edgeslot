#!/usr/bin/env bash
# Full check: fmt, clippy, tests, ARM cross builds, qemu smoke test.
# Full log goes to /tmp; the screen shows one line per stage plus errors.
# Last line is always "check: OK" or "check: FAIL".
set -uo pipefail
cd "$(dirname "$0")/.."

LOG="${CHECK_LOG:-/tmp/edgeslot-check.log}"
: >"$LOG"
FAILED=0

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
for t in aarch64-unknown-linux-musl armv7-unknown-linux-musleabihf; do
    stage "build-$t" cargo build -q --release -p edgeslotd --target "$t"
done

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

# Footprint/latency regression thresholds (x86; see edgeslot-bench).
stage bench-build cargo build -q --release -p edgeslotd -p hello-plugin -p edgeslot-bench
if [ "$FAILED" = 0 ]; then
    stage bench-quick target/release/edgeslot-bench --quick
    grep -E '^ +[0-9]+ \|' "$LOG" | tail -n 2 | sed 's/^/  bench /'
fi

if [ -x target/aarch64-unknown-linux-musl/release/edgeslotd ]; then
    echo "  info  aarch64 edgeslotd size: $(stat -c %s target/aarch64-unknown-linux-musl/release/edgeslotd) bytes"
fi
echo "  log   $LOG"
if [ "$FAILED" = 0 ]; then echo "check: OK"; else echo "check: FAIL"; exit 1; fi
