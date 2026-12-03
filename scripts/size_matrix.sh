#!/usr/bin/env bash
# Size of the aarch64 edgeslotd binary under different release settings.
# Uses a separate target dir so normal builds are not disturbed.
# Prints a markdown table.
set -euo pipefail
cd "$(dirname "$0")/.."
T=aarch64-unknown-linux-musl
export CARGO_TARGET_DIR=target/size-matrix
build() { # label, env assignments...
    local label="$1"; shift
    env "$@" cargo build -q --release -p edgeslotd --target "$T" >/dev/null 2>&1
    printf '| %s | %s |\n' "$label" "$(stat -c %s "$CARGO_TARGET_DIR/$T/release/edgeslotd")"
}
echo "| Release settings (aarch64, musl) | Bytes |"
echo "| --- | --- |"
build "workspace profile (opt-level=s, lto, codegen-units=1, panic=abort, strip)" X=1
build "without strip" CARGO_PROFILE_RELEASE_STRIP=false
build "without LTO" CARGO_PROFILE_RELEASE_LTO=false
build "panic=unwind" CARGO_PROFILE_RELEASE_PANIC=unwind
build "opt-level=3" CARGO_PROFILE_RELEASE_OPT_LEVEL=3
build "cargo defaults (opt 3, no lto, 16 cgu, unwind, no strip)" CARGO_PROFILE_RELEASE_OPT_LEVEL=3 CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_PANIC=unwind CARGO_PROFILE_RELEASE_STRIP=false
