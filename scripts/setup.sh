#!/usr/bin/env bash
# One-time setup: Rust targets for ARM cross builds and (optionally) qemu-user
# for ARM smoke tests. Linking uses rust-lld, so no C cross toolchain is needed.
set -euo pipefail
cd "$(dirname "$0")/.."

if ! command -v rustup >/dev/null; then
    echo "setup: rustup not found; install it from https://rustup.rs" >&2
    exit 1
fi
rustup component add rustfmt clippy >/dev/null 2>&1
rustup target add aarch64-unknown-linux-musl armv7-unknown-linux-musleabihf >/dev/null 2>&1

if ! command -v qemu-aarch64 >/dev/null; then
    if command -v apt-get >/dev/null && [ "$(id -u)" = 0 ]; then
        apt-get install -y -qq qemu-user mosquitto mosquitto-clients shellcheck >/dev/null 2>&1 \
            || { apt-get update -qq >/dev/null 2>&1 && apt-get install -y -qq qemu-user mosquitto mosquitto-clients shellcheck >/dev/null 2>&1; } \
            || echo "setup: qemu-user not installed; ARM smoke test will be skipped"
    elif command -v apt-get >/dev/null && command -v sudo >/dev/null; then
        sudo apt-get install -y -qq qemu-user mosquitto mosquitto-clients shellcheck >/dev/null 2>&1 \
            || echo "setup: qemu-user not installed; ARM smoke test will be skipped"
    else
        echo "setup: qemu-user not installed; ARM smoke test will be skipped"
    fi
fi
echo "setup: OK"
