#!/usr/bin/env bash
# Runs a measurement on a real board and writes results/<date>-<name>*.json.
# Usage (on the board, in the repo): bash scripts/board_run.sh <name>
#   <name> = faz0     footprint/latency bench + phase 0 gate on the board
#            sandbox  kernel isolation features (Landlock, seccomp, namespaces)
# EDGESLOT_BIN=<dir> uses prebuilt binaries instead of building.
# Needs: Rust toolchain on the board (rustup), python3, sudo.
set -euo pipefail
cd "$(dirname "$0")/.."
name="${1:?usage: board_run.sh <name>}"
day="$(date +%F)"
model="$(tr -d '\0' </proc/device-tree/model 2>/dev/null || echo unknown)"
echo "board_run: $name on '$model' ($(uname -m), $(uname -r))"
case "$name" in
    faz0)
        cargo build -q --release -p edgeslotd -p hello-plugin -p edgeslot-bench
        sudo target/release/edgeslot-bench --out "results/$day-$name-bench.json" | tail -n 6
        sudo python3 scripts/gate_faz0.py --out "results/$day-$name-gate.json"
        sudo chown "$(id -u):$(id -g)" results/"$day-$name"-*.json
        ;;
    sandbox)
        # Which isolation features this board's kernel offers (faz-1/04).
        bin="${EDGESLOT_BIN:-target/release}"
        [ -x "$bin/edgeslotd" ] || cargo build -q --release -p edgeslotd
        sudo "$bin/edgeslotd" features | tee "results/$day-$name.json"
        sudo chown "$(id -u):$(id -g)" "results/$day-$name.json"
        ;;
    *)
        echo "board_run: unknown measurement '$name'" >&2
        exit 2
        ;;
esac
echo "board_run: results in results/$day-$name-*.json — commit and push them"
