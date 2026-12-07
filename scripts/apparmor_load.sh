#!/bin/sh
# Loads packaging/apparmor/edgeslotd for a binary outside the installed
# paths (a build folder), as profile `edgeslotd-local` (faz-12/03).
#
#   sudo sh scripts/apparmor_load.sh <path to edgeslotd>
#   sudo sh scripts/apparmor_load.sh --remove
set -eu
src="$(dirname "$0")/../packaging/apparmor/edgeslotd"
dst=/etc/apparmor.d/edgeslotd-local
if [ "${1:-}" = "--remove" ]; then
    [ -f "$dst" ] && apparmor_parser -R "$dst" 2>/dev/null || true
    rm -f "$dst"
    exit 0
fi
[ $# = 1 ] || { echo "usage: $0 <path to edgeslotd> | --remove" >&2; exit 2; }
bin=$(readlink -f "$1")
sed -e "s|^profile edgeslotd /[^ ]*|profile edgeslotd-local $bin|" \
    -e "s|<local/edgeslotd>|<local/edgeslotd-local>|" "$src" >"$dst"
apparmor_parser -r "$dst"
echo "apparmor_load.sh: profile edgeslotd-local loaded for $bin"
