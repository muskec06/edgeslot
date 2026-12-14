#!/bin/sh
# Tests scripts/install_fleet.sh against release files (faz-34/01), in a
# scratch root (--prefix): install prints the first admin token once, the
# installed server serves the panel, its release files and /info with the
# commit; a second run upgrades and keeps the data; a slot not signed by the
# release key, a wrong key and a file that does not match SHA256SUMS are
# refused before anything is installed; uninstall keeps the data and
# --purge removes it. Needs curl.
#
# Usage: sh scripts/test_install_fleet.sh <dist folder> [install_fleet.sh]
set -u
dist="$1"
installer="${2:-$(dirname "$0")/install_fleet.sh}"
t=$(mktemp -d)
fails=0
ok() { echo "PASS $1"; }
bad() { echo "FAIL $1"; fails=$((fails + 1)); }
check() { if eval "$2"; then ok "$1"; else bad "$1"; fi; }
cleanup() {
    [ -n "${srv:-}" ] && kill "$srv" 2>/dev/null
    [ -n "${KEEP:-}" ] || rm -rf "$t"
}
trap cleanup EXIT

P="$t/root"
bin="$P/usr/local/bin/edgeslot-fleet"
lib="$P/var/lib/edgeslot-fleet"
unit="$P/etc/systemd/system/edgeslot-fleet.service"
sh "$installer" --from "$dist" --prefix "$P" --public-url https://fleet.example >"$t/install.log" 2>&1
rc=$?
check install "[ $rc = 0 ] && [ -x '$bin' ] && '$bin' --version | grep -q '^edgeslot-fleet .* (commit '"
check first_token "[ \"\$(grep -c '^first admin token (shown once; keep it): esf_' '$t/install.log')\" = 1 ]"
tok=$(sed -n 's/^first admin token (shown once; keep it): //p' "$t/install.log")
check data_private "[ \"\$(stat -c %a '$lib')\" = 700 ]"
check dist_copied "(cd '$lib/dist' && sha256sum -c --quiet SHA256SUMS) && [ -f '$lib/dist/install_fleet.sh' ]"
check unit "grep -q '^ExecStart=/usr/local/bin/edgeslot-fleet serve --listen 127.0.0.1:8640 --data /var/lib/edgeslot-fleet --dist /var/lib/edgeslot-fleet/dist --public-url https://fleet.example\$' '$unit' && grep -qx 'User=edgeslot-fleet' '$unit'"
check release_key "[ -f '$P/etc/edgeslot-fleet/trusted/release.pub' ]"

start() {
    "$bin" serve --listen 127.0.0.1:0 --data "$lib" --dist "$lib/dist" --quiet >"$t/srv.out" 2>"$t/srv.log" &
    srv=$!
    i=0
    while [ $i -lt 100 ] && ! grep -q listening "$t/srv.out"; do sleep 0.1; i=$((i + 1)); done
    url=$(sed -n 's/.*listening on \(http[^ ]*\).*/\1/p' "$t/srv.out")
}
stop() { kill "$srv" 2>/dev/null; wait "$srv" 2>/dev/null; srv=""; }
start
commit=$("$bin" --version | sed -n 's/.*(commit \(.*\))$/\1/p')
check serves "curl -fsS '$url/healthz' >/dev/null && curl -fsS '$url/' | grep -qi '<html'"
check info_commit "curl -fsS -H 'Authorization: Bearer $tok' '$url/api/v1/info' | grep -q '\"commit\":\"$commit\"'"
check serves_release "curl -fsS '$url/dist/SHA256SUMS' | grep -q 'edgeslotd-.*\\.slot\$' && curl -fsS '$url/install.sh' | head -n 1 | grep -q '^#!/bin/sh'"
stop

# Again: an upgrade in place keeps the data and the token, prints none.
sh "$installer" --from "$dist" --prefix "$P" >"$t/again.log" 2>&1
rc=$?
check again "[ $rc = 0 ] && grep -q 'upgraded: edgeslot-fleet' '$t/again.log' && ! grep -q 'first admin token' '$t/again.log'"
check unit_kept "grep -q -- '--public-url https://fleet.example' '$unit'"
start
check token_kept "curl -fsS -H 'Authorization: Bearer $tok' '$url/api/v1/info' >/dev/null"
stop

# Refusals: nothing is installed.
refused() {  # refused <name> <dist> <pattern> [installer options]
    name="$1" d="$2" pat="$3"
    shift 3
    sh "$installer" --from "$d" --prefix "$t/r-$name" "$@" >"$t/$name.log" 2>&1
    rc=$?
    check "$name" "[ $rc != 0 ] && grep -q '$pat' '$t/$name.log' && [ ! -e '$t/r-$name/usr/local/bin/edgeslot-fleet' ] && [ ! -e '$t/r-$name/var/lib/edgeslot-fleet' ]"
}
# A slot signed by another key, its SHA256SUMS line fixed: the signature decides.
es=$(find "$dist" -name 'edgeslotd-*-x86_64' | head -n 1)
slot=$(cd "$dist" && ls edgeslot-fleet-*.slot)
mkdir -p "$t/other" "$t/forged/p"
cp "$dist"/* "$t/forged/"
"$es" keygen "$t/other/o" >/dev/null
printf 'name = "edgeslot-fleet"\nversion = "9"\nexec = "edgeslot-fleet"\n' >"$t/forged/p/slot.toml"
"$es" pack "$t/forged/p" -o "$t/forged/$slot" --bin "$bin" --sign "$t/other/o.key" >/dev/null
rm -r "$t/forged/p"
sed -n 's/^[0-9a-f]*  //p' "$t/forged/SHA256SUMS" >"$t/names"
(cd "$t/forged" && while read -r f; do sha256sum -- "$f"; done <"$t/names" >"$t/sums" && mv "$t/sums" SHA256SUMS)
refused forged_slot "$t/forged" 'no valid signature by the release key'
refused wrong_key "$dist" 'no valid signature by the release key' --key "$t/other/o.pub"
mkdir -p "$t/changed"
cp "$dist"/* "$t/changed/"
printf 'x' >>"$t/changed/$slot"
refused changed_file "$t/changed" 'does not match SHA256SUMS'
# An option value cannot add lines or words to the unit.
refused unit_injection "$dist" 'an option value with other than' --public-url 'https://x
ExecStartPre=/bin/sh -c id'

sh "$installer" --uninstall --prefix "$P" >"$t/un.log" 2>&1
check uninstall_keeps_data "[ ! -e '$bin' ] && [ ! -e '$unit' ] && [ -d '$lib' ]"
sh "$installer" --uninstall --purge --prefix "$P" >"$t/purge.log" 2>&1
check purge "[ ! -e '$lib' ] && [ ! -e '$P/etc/edgeslot-fleet' ]"

if [ "$fails" != 0 ]; then
    for f in install again srv forged_slot wrong_key changed_file unit_injection; do
        echo "--- $f.log"
        tail -n 15 "$t/$f.log" 2>/dev/null | sed 's/^/log: /'
    done
fi
echo "test_install_fleet: $fails failed"
[ "$fails" = 0 ]
