#!/usr/bin/env bash
# Footprint gate with armv7 binaries under qemu-user (binfmt): functional check
# on ARM without a board. Not a measurement. Needs root and qemu-user.
# Usage: sudo bash scripts/emu_gate.sh [--out results/<date>-qemu-armv7-gate.json]
set -euo pipefail
cd "$(dirname "$0")/.."
T=armv7-unknown-linux-musleabihf
BF=/proc/sys/fs/binfmt_misc
if [ ! -e "$BF/register" ]; then
    mount -t binfmt_misc binfmt_misc "$BF"
fi
if [ ! -e "$BF/qemu-arm" ]; then
    conf=/usr/lib/binfmt.d/qemu-arm.conf
    [ -f "$conf" ] || { echo "emu_gate: install qemu-user (qemu-arm binfmt missing)" >&2; exit 2; }
    grep -v '^#' "$conf" >"$BF/register"
fi
cargo build -q --release --target "$T" -p edgeslotd -p chain-sensor -p chain-filter -p chain-logger
python3 scripts/gate_footprint.py --prebuilt "target/$T/release" --no-memory \
    --machine "qemu-user armv7 on $(uname -m) $(uname -r) (emulator, not a board)" "$@"
