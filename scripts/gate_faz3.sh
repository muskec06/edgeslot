#!/bin/sh
# Phase 3 gate, one machine (faz-3/06): only the release files, the way a
# user would use them. In a scratch root (--prefix):
#   install.sh --with-examples -> the example chain (meter reads modbus-sim,
#   uplink forwards) -> a good plugin update is kept -> a bad one is rolled
#   back -> a runtime update is applied in place (same pid) and kept -> the
#   chain runs again -> uninstall, purge.
# Update packages are made with the installed edgeslotd and signed with the
# release key, as a vendor would. POSIX sh, so it also runs inside the
# busybox VMs (scripts/vm_run.sh). Prints PASS/FAIL lines and one
# "gate3 ..." summary line.
#
# Usage: sh scripts/gate_faz3.sh <dist folder> <release.key> [install.sh]
set -u
dist="$1"
key="$2"
installer="${3:-$(dirname "$0")/install.sh}"
t=$(mktemp -d)
chmod 755 "$t"  # plugins run as nobody when root runs the daemon
fails=0
failed=""
ok() { echo "PASS $1"; }
bad() { echo "FAIL $1"; fails=$((fails + 1)); failed="$failed $1"; }
check() { if eval "$2"; then ok "$1"; else bad "$1"; fi; }
cleanup() {
    [ -n "${daemon:-}" ] && kill "$daemon" 2>/dev/null
    [ -n "${sim:-}" ] && kill "$sim" 2>/dev/null
    rm -rf "$t"
}
trap cleanup EXIT
# No awk: the busybox VMs do not have it.
now_ms() {
    read -r up _ </proc/uptime
    cs=$(echo "${up#*.}" | sed 's/^0//')
    echo $((${up%.*} * 1000 + ${cs:-0} * 10))
}
rss_of() { sed -n 's/^VmRSS:[^0-9]*\([0-9]*\).*/\1/p' "/proc/$1/status" 2>/dev/null; }
# wait_log <pattern> <seconds>: until the daemon log has a line matching it.
wait_log() {
    n=0
    while [ "$n" -lt "$(($2 * 5))" ]; do
        grep -q "$1" "$t/daemon.log" && return 0
        sleep 0.2 2>/dev/null || sleep 1
        n=$((n + 1))
    done
    return 1
}
# count <pattern>: matching lines in the daemon log so far.
count() { grep -c "$1" "$t/daemon.log"; }
# repack <slot dir> <new version> <out.slot> [sed script]: a new version of
# an installed package, signed with the release key.
repack() {
    rm -rf "$t/src"
    cp -R "$1/current/" "$t/src"
    rm -f "$t/src/.edgeslot-sums"
    sed -i "s/^version = .*/version = \"$2\"/${4:+;$4}" "$t/src/slot.toml"
    if grep -q '^stable_seconds' "$t/src/slot.toml"; then
        sed -i 's/^stable_seconds = .*/stable_seconds = 5/' "$t/src/slot.toml"
    else
        printf '\n[health]\nstable_seconds = 5\n' >>"$t/src/slot.toml"
    fi
    "$es" pack "$t/src" -o "$3" --sign "$key" >/dev/null
}

P="$t/root"
lib="$P/var/lib/edgeslot"
trust="$P/etc/edgeslot/trusted"
es="$P/usr/local/bin/edgeslotd"
rt_link="$lib/runtime/edgeslotd/current/edgeslotd"

t0=$(now_ms)
sh "$installer" --from "$dist" --prefix "$P" --with-examples >"$t/install.log" 2>&1
rc=$?
install_ms=$(($(now_ms) - t0))
check install "[ $rc = 0 ] && [ -x '$rt_link' ] && [ -L '$lib/slots/meter/current' ] && [ -L '$lib/slots/uplink/current' ]"
es="$rt_link"  # the bin link points at /var/lib/... (outside the scratch root)
set -- $("$es" --version)
v0="${2:-}"
check version_known "[ -n '$v0' ]"

"$P/usr/local/bin/modbus-sim" tcp 127.0.0.1:1502 1 >"$t/sim.log" 2>&1 &
sim=$!
t0=$(now_ms)
"$rt_link" run "$lib/slots" --state-dir "$t/state" --runtime-root "$lib/runtime" >"$t/daemon.log" 2>&1 &
daemon=$!
wait_log 'uplink Running' 20 && wait_log 'meter Running' 20
start_ms=$(($(now_ms) - t0))
sleep 5
check chain_runs "kill -0 $daemon && [ \$(count 'meter Running') = 1 ] && ! grep -q 'Backoff' '$t/daemon.log'"
rss_kb=$(rss_of $daemon)

# A good plugin update: the running daemon switches and keeps it.
repack "$lib/slots/meter" "$v0-g2" "$t/meter-g2.slot"
"$es" install "$t/meter-g2.slot" --root "$lib/slots" --trust "$trust" >"$t/i2.log" 2>&1
check plugin_update_kept "wait_log 'meter: $v0-g2 healthy, kept' 30 && [ \"\$(readlink '$lib/slots/meter/current')\" = '$v0-g2' ]"

# A bad one (the binary refuses its arguments): rolled back to the good one.
repack "$lib/slots/meter" "$v0-g3" "$t/meter-g3.slot" 's/"--tcp"/"--bogus", "--tcp"/'
"$es" install "$t/meter-g3.slot" --root "$lib/slots" --trust "$trust" >"$t/i3.log" 2>&1
check plugin_bad_rolled_back "wait_log 'meter: $v0-g3 .*rolled back to $v0-g2' 30 && [ \"\$(readlink '$lib/slots/meter/current')\" = '$v0-g2' ]"

# A runtime update: same pid, plugins restarted, kept after its trial.
running=$(count 'meter Running')
repack "$lib/runtime/edgeslotd" "$v0-g2" "$t/rt-g2.slot"
t0=$(now_ms)
"$es" install "$t/rt-g2.slot" --root "$lib/runtime" --trust "$trust" >"$t/i4.log" 2>&1
wait_log "runtime $v0-g2: healthy, kept" 60
rt_ms=$(($(now_ms) - t0))
check runtime_update_kept "grep -q 'runtime $v0-g2: healthy, kept' '$t/daemon.log' && kill -0 $daemon && [ \"\$(readlink '$lib/runtime/edgeslotd/current')\" = '$v0-g2' ]"
sleep 3
check chain_after_updates "kill -0 $daemon && [ \$(count 'meter Running') -gt $running ] && [ \$(count 'uplink Running') -ge 2 ]"
rss2_kb=$(rss_of $daemon)

kill "$daemon"
wait "$daemon" 2>/dev/null
daemon=""
kill "$sim"
sim=""

sh "$installer" --uninstall --prefix "$P" >"$t/un.log" 2>&1
check uninstall_keeps_plugins "[ ! -e '$lib/runtime' ] && [ -L '$lib/slots/meter/current' ]"
sh "$installer" --uninstall --purge --prefix "$P" >"$t/purge.log" 2>&1
check purge "[ ! -e '$lib' ] && [ ! -e '$P/etc/edgeslot' ]"

if [ "$fails" != 0 ]; then
    for f in install daemon i2 i3 i4; do
        echo "--- $f.log"
        tail -n 20 "$t/$f.log" 2>/dev/null | sed 's/^/log: /'
    done
fi
echo "gate3 fails=$fails version=$v0 install_ms=$install_ms start_ms=$start_ms rss_kb=${rss_kb:-0} runtime_update_ms=$rt_ms rss_after_kb=${rss2_kb:-0} failed=${failed# }"
[ "$fails" = 0 ]
