#!/usr/bin/env bash
# Release build (faz-3/01): static edgeslotd for four architectures, the
# runtime, the agent and the fleet server as signed .slot files, the example plugins as signed .slot files,
# the Modbus simulator for the quick start, SHA256SUMS and a third-party
# license list, all in one folder.
#
# Usage: bash scripts/release.sh --key <name.key> [--out dist] [--targets "t1 t2"] [--repro]
#   The version is the workspace version (Cargo.toml); bump it there.
#   --repro  build everything a second time in another target folder and
#            compare the binaries byte for byte.
# Paths are remapped (--remap-path-prefix) so builds on other machines can
# match; the build uses its own target folder (target/dist-build).
set -euo pipefail
cd "$(dirname "$0")/.."

key="" out="dist" repro=0
targets="aarch64-unknown-linux-musl armv7-unknown-linux-musleabihf x86_64-unknown-linux-musl i686-unknown-linux-musl"
while [ $# -gt 0 ]; do
    case "$1" in
        --key) key="$2"; shift 2 ;;
        --out) out="$2"; shift 2 ;;
        --targets) targets="$2"; shift 2 ;;
        --repro) repro=1; shift ;;
        *) echo "release: unknown option $1" >&2; exit 2 ;;
    esac
done
[ -n "$key" ] || { echo "release: --key <name.key> is required (edgeslotd keygen <name>)" >&2; exit 2; }
version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
[ -n "$version" ] || { echo "release: no workspace version" >&2; exit 2; }

arch_of() {
    case "$1" in
        aarch64-*) echo aarch64 ;; armv7-*) echo armv7 ;; x86_64-*) echo x86_64 ;; i686-*) echo i686 ;;
        *) echo "release: unknown target $1" >&2; exit 2 ;;
    esac
}

# The fleet server names the commit it was built from (--version, /info).
EDGESLOT_COMMIT=$(git rev-parse --short=12 HEAD 2>/dev/null || echo unknown)
export EDGESLOT_COMMIT
export RUSTFLAGS="--remap-path-prefix=$PWD=edgeslot --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo"
build() {  # build <target-dir>
    for t in $targets; do
        CARGO_TARGET_DIR="$1" cargo build -q --release --locked --target "$t" \
            -p edgeslotd -p modbus-reader -p mqtt-bridge -p edgeslot-tool -p container-run \
            -p edgeslot-fleet --bin edgeslotd --bin modbus-reader --bin modbus-sim --bin mqtt-bridge \
            --bin edgeslot --bin container-run --bin edgeslot-fleet
    done
}
tdir=target/dist-build
build "$tdir"

rm -rf "$out"
mkdir -p "$out"
es="$tdir/release/edgeslotd"  # host build, to pack
CARGO_TARGET_DIR="$tdir" cargo build -q --release --locked -p edgeslotd --bin edgeslotd
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# Runtime: plain binaries (edgeslotd, the edgeslot repository tool, the
# simulator, container-run) and the runtime slot (installed with --runtime-root).
mkdir -p "$work/runtime"
printf 'name = "edgeslotd"\nversion = "%s"\nexec = "edgeslotd"\n\n[health]\nstable_seconds = 30\n' \
    "$version" >"$work/runtime/slot.toml"
# The agent's own slot (faz-23/01): installed next to the runtime, it
# updates itself the same way.
mkdir -p "$work/agent"
printf 'name = "edgeslot"\nversion = "%s"\nexec = "edgeslot"\n\n[health]\nstable_seconds = 30\n' \
    "$version" >"$work/agent/slot.toml"
# The fleet server's own slot (faz-34/01): install_fleet.sh checks its
# signature with the plain edgeslotd before it installs the binary.
mkdir -p "$work/fleet"
printf 'name = "edgeslot-fleet"\nversion = "%s"\nexec = "edgeslot-fleet"\n' "$version" >"$work/fleet/slot.toml"
rt_bins=()
agent_bins=()
fleet_bins=()
for t in $targets; do
    a=$(arch_of "$t")
    cp "$tdir/$t/release/edgeslotd" "$out/edgeslotd-$version-$a"
    cp "$tdir/$t/release/modbus-sim" "$out/modbus-sim-$version-$a"
    cp "$tdir/$t/release/edgeslot" "$out/edgeslot-$version-$a"
    # For `edgeslot import --container` (interpreted images run by podman).
    cp "$tdir/$t/release/container-run" "$out/container-run-$version-$a"
    rt_bins+=(--bin "$tdir/$t/release/edgeslotd")
    agent_bins+=(--bin "$tdir/$t/release/edgeslot")
    fleet_bins+=(--bin "$tdir/$t/release/edgeslot-fleet")
done
"$es" pack "$work/runtime" -o "$out/edgeslotd-$version.slot" "${rt_bins[@]}" --sign "$key" >/dev/null
"$es" pack "$work/agent" -o "$out/edgeslot-$version.slot" "${agent_bins[@]}" --sign "$key" >/dev/null
"$es" pack "$work/fleet" -o "$out/edgeslot-fleet-$version.slot" "${fleet_bins[@]}" --sign "$key" >/dev/null

# Example plugins: the modbus-mqtt manifests with exec set to the packaged binary.
for pair in meter:modbus-reader uplink:mqtt-bridge; do
    name="${pair%%:*}" bin="${pair##*:}"
    mkdir -p "$work/$name"
    sed -e "s|^exec = .*|exec = \"$bin\"|" -e "s|^version = .*|version = \"$version\"|" \
        "examples/modbus-mqtt/$name/slot.toml" >"$work/$name/slot.toml"
    bins=()
    for t in $targets; do bins+=(--bin "$tdir/$t/release/$bin"); done
    "$es" pack "$work/$name" -o "$out/$name-$version.slot" "${bins[@]}" --sign "$key" >/dev/null
done

pub="${key%.key}.pub"
[ -f "$pub" ] && cp "$pub" "$out/"
# The AppArmor profile install.sh loads where it exists (faz-12/03).
cp packaging/apparmor/edgeslotd "$out/apparmor-edgeslotd"
# The licenses (D-221): Apache-2.0 for all but the fleet server.
cp LICENSE "$out/LICENSE"
cp NOTICE "$out/NOTICE"
cp crates/edgeslot-fleet/LICENSE "$out/LICENSE-edgeslot-fleet"
# The fleet server's installer (faz-34/01).
cp scripts/install_fleet.sh "$out/install_fleet.sh"

# Third-party licenses, from the lock file (no network).
cargo metadata --format-version 1 --locked --offline --filter-platform x86_64-unknown-linux-musl |
    python3 -c '
import json, sys
d = json.load(sys.stdin)
ours = set(d["workspace_members"])
used = {n["id"] for n in d["resolve"]["nodes"]}
rows = sorted((p["name"], p["version"], p.get("license") or "?") for p in d["packages"]
              if p["id"] in used and p["id"] not in ours)
print("# Third-party crates\n\nCrates compiled into the release binaries or used to build them.\n")
print("| Crate | Version | License |\n| --- | --- | --- |")
for r in rows:
    print("| %s | %s | %s |" % r)
' >"$out/THIRD_PARTY.md"

(cd "$out" && sha256sum -- * >SHA256SUMS)

if [ "$repro" = 1 ]; then
    build target/dist-build-2
    diffs=0
    for t in $targets; do
        for b in edgeslotd modbus-reader modbus-sim mqtt-bridge edgeslot edgeslot-fleet; do
            if ! cmp -s "$tdir/$t/release/$b" "target/dist-build-2/$t/release/$b"; then
                echo "release: $t/$b differs between the two builds" >&2
                diffs=$((diffs + 1))
            fi
        done
    done
    echo "release: reproducibility: $diffs differing binaries"
fi

echo "release: edgeslot $version -> $out/"
(cd "$out" && ls -l | awk 'NR > 1 {printf "  %10d  %s\n", $5, $9}')
