#!/usr/bin/env bash
# The release build as CI runs it (faz-35/03): scripts/release.sh for every
# architecture, built twice and compared (--repro), then each slot's
# signature checked against the public key alone and SHA256SUMS checked.
# .github/workflows/release.yml runs this; it runs the same way here.
# Nothing is published: the folder is the result.
#
# Usage: bash scripts/release_ci.sh [--out dist] [--targets "t1 t2"] [--no-repro]
#            [--key <name.key>] [--next-key <name.key>] [--tag <vX.Y.Z>]
#   The signing key, first found:
#     --key <name.key>        with <name>.pub next to it
#     EDGESLOT_RELEASE_KEY    the text of a .key file (a CI secret), with
#     EDGESLOT_RELEASE_PUB    the text of its .pub file
#     otherwise a throwaway key: the folder gets UNSIGNED.txt and its slots
#     are for trying, not for devices.
#   During a release key handover (docs/SECURITY.md, faz-36/02) a second key
#   signs too: --next-key <name.key>, or EDGESLOT_RELEASE_NEXT_KEY with
#   EDGESLOT_RELEASE_NEXT_PUB; every slot must then open with each .pub alone.
#   --tag: the git tag that started the run; it must be v<workspace version>.
set -euo pipefail
cd "$(dirname "$0")/.."

out="dist" targets="" repro=1 key="" next="" tag=""
while [ $# -gt 0 ]; do
    case "$1" in
        --out) out="$2"; shift 2 ;;
        --targets) targets="$2"; shift 2 ;;
        --no-repro) repro=0; shift ;;
        --key) key="$2"; shift 2 ;;
        --next-key) next="$2"; shift 2 ;;
        --tag) tag="$2"; shift 2 ;;
        *) echo "release_ci: unknown option $1" >&2; exit 2 ;;
    esac
done
case "$out" in "" | / | . | ..) echo "release_ci: bad --out $out" >&2; exit 2 ;; esac
version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
if [ -n "$tag" ] && [ "$tag" != "v$version" ]; then
    echo "release_ci: tag $tag is not v$version (Cargo.toml)" >&2
    exit 1
fi

cargo build -q --release --locked -p edgeslotd --bin edgeslotd
es=$PWD/target/release/edgeslotd
work=$(mktemp -d)
trap 'rm -r -- "$work"' EXIT
mkdir -m 700 "$work/key" "$work/trust"
signed=1
if [ -n "$key" ]; then
    if [ ! -f "$key" ] || [ ! -f "${key%.key}.pub" ]; then
        echo "release_ci: $key and ${key%.key}.pub are needed" >&2
        exit 2
    fi
elif [ -n "${EDGESLOT_RELEASE_KEY:-}" ]; then
    [ -n "${EDGESLOT_RELEASE_PUB:-}" ] ||
        { echo "release_ci: EDGESLOT_RELEASE_KEY without EDGESLOT_RELEASE_PUB" >&2; exit 2; }
    key=$work/key/edgeslot-release.key
    (umask 077 && printf '%s\n' "$EDGESLOT_RELEASE_KEY" >"$key")
    printf '%s\n' "$EDGESLOT_RELEASE_PUB" >"$work/key/edgeslot-release.pub"
else
    signed=0
    echo "release_ci: no EDGESLOT_RELEASE_KEY: signing with a throwaway key (not for devices)"
    "$es" keygen "$work/key/edgeslot-ci-throwaway" --comment "throwaway CI key, not for devices" >/dev/null
    key=$work/key/edgeslot-ci-throwaway.key
fi
cp "${key%.key}.pub" "$work/trust/"
trusts=("$work/trust")
if [ -z "$next" ] && [ -n "${EDGESLOT_RELEASE_NEXT_KEY:-}" ]; then
    [ -n "${EDGESLOT_RELEASE_NEXT_PUB:-}" ] ||
        { echo "release_ci: EDGESLOT_RELEASE_NEXT_KEY without EDGESLOT_RELEASE_NEXT_PUB" >&2; exit 2; }
    next=$work/key/edgeslot-release-next.key
    (umask 077 && printf '%s\n' "$EDGESLOT_RELEASE_NEXT_KEY" >"$next")
    printf '%s\n' "$EDGESLOT_RELEASE_NEXT_PUB" >"$work/key/edgeslot-release-next.pub"
fi
if [ -n "$next" ]; then
    [ "$signed" = 1 ] || { echo "release_ci: a next key without a release key" >&2; exit 2; }
    if [ ! -f "$next" ] || [ ! -f "${next%.key}.pub" ]; then
        echo "release_ci: $next and ${next%.key}.pub are needed" >&2
        exit 2
    fi
    mkdir -m 700 "$work/trust-next"
    cp "${next%.key}.pub" "$work/trust-next/"
    trusts+=("$work/trust-next")
fi

args=(--key "$key" --out "$out")
[ -z "$next" ] || args+=(--key "$next")
[ -z "$targets" ] || args+=(--targets "$targets")
[ "$repro" = 0 ] || args+=(--repro)
bash scripts/release.sh "${args[@]}"

# The secret key never lands in the folder.
if find "$out" -name '*.key' | grep -q .; then
    echo "release_ci: a .key file in $out" >&2
    exit 1
fi
# Each slot opens with each public key alone (signature and checksums).
n=0
for s in "$out"/*.slot; do
    i=0
    for t in "${trusts[@]}"; do
        "$es" unpack "$s" "$work/u$n-$i-x" --arch x86_64 --trust "$t" >/dev/null 2>"$work/err" ||
            "$es" unpack "$s" "$work/u$n-$i-any" --trust "$t" >/dev/null 2>"$work/err" ||
            { echo "release_ci: $s (key $((i + 1))): $(cat "$work/err")" >&2; exit 1; }
        i=$((i + 1))
    done
    n=$((n + 1))
done
if [ "$signed" = 0 ]; then
    printf '%s\n' "Signed with a throwaway CI key (no EDGESLOT_RELEASE_KEY secret):" \
        "for trying the files, not for devices." >"$out/UNSIGNED.txt"
    (cd "$out" && rm -f SHA256SUMS && sha256sum -- * >SHA256SUMS)
fi
(cd "$out" && sha256sum -c --quiet SHA256SUMS)
echo "release_ci: $n slots verified, $(if [ "$signed" = 1 ]; then echo signed; else echo UNSIGNED; fi), $out/"
