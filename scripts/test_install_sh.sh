#!/bin/sh
# Tests scripts/install.sh against release files (faz-3/02), in a scratch
# root (--prefix): install with the examples, a tampered release is refused,
# reinstall keeps plugins, the example chain runs from the installed files,
# --repo installs packages with the update agent's first round,
# uninstall keeps plugins and --purge removes everything. POSIX sh, so it
# also runs inside the busybox VMs (scripts/vm_run.sh).
#
# Usage: sh scripts/test_install_sh.sh <dist folder> [install.sh]
set -u
dist="$1"
installer="${2:-$(dirname "$0")/install.sh}"
t=$(mktemp -d)
chmod 755 "$t"  # plugins run as nobody when root runs the daemon
fails=0
ok() { echo "PASS $1"; }
bad() { echo "FAIL $1"; fails=$((fails + 1)); }
check() { if eval "$2"; then ok "$1"; else bad "$1"; fi; }
cleanup() {
    [ -n "${daemon:-}" ] && kill "$daemon" 2>/dev/null
    [ -n "${sim:-}" ] && kill "$sim" 2>/dev/null
    [ -n "${KEEP:-}" ] || rm -rf "$t"
}
trap cleanup EXIT

P="$t/root"
lib="$P/var/lib/edgeslot"
rt="$lib/runtime/edgeslotd/current/edgeslotd"
sh "$installer" --from "$dist" --prefix "$P" --with-examples >"$t/install.log" 2>&1
rc=$?
check install "[ $rc = 0 ] && [ -x '$rt' ] && '$rt' --version | grep -q '^edgeslotd '"
check trusted_key "ls '$P/etc/edgeslot/trusted/'*.pub >/dev/null 2>&1"
check examples_installed "[ -L '$lib/slots/meter/current' ] && [ -L '$lib/slots/uplink/current' ] && [ -x '$P/usr/local/bin/modbus-sim' ]"
check bin_link "[ \"\$(readlink '$P/usr/local/bin/edgeslotd')\" = /var/lib/edgeslot/runtime/edgeslotd/current/edgeslotd ]"
check apparmor_profile "grep -q '^profile edgeslotd ' '$P/etc/apparmor.d/edgeslotd'"

# --engine-group: the podman.socket drop-in (D-129), removed on uninstall.
P4="$t/root4"
sh "$installer" --from "$dist" --prefix "$P4" --engine-group >"$t/engine.log" 2>&1
rc=$?
dropin="$P4/etc/systemd/system/podman.socket.d/edgeslot.conf"
check engine_group_dropin "[ $rc = 0 ] && grep -qx 'SocketGroup=edgeslot-engine' '$dropin' && grep -qx 'SocketMode=0660' '$dropin'"
sh "$installer" --uninstall --purge --prefix "$P4" >>"$t/engine.log" 2>&1
check engine_group_removed "[ ! -e '$dropin' ]"

# A release whose binary does not match SHA256SUMS: nothing installed.
mkdir "$t/bad"
cp "$dist"/* "$t/bad/"
for f in "$t/bad"/edgeslotd-*-*; do printf 'x' >>"$f"; done
sh "$installer" --from "$t/bad" --prefix "$t/root2" >"$t/bad.log" 2>&1
rc=$?
check tampered_refused "[ $rc != 0 ] && grep -q 'does not match SHA256SUMS' '$t/bad.log' && [ ! -e '$t/root2/var/lib/edgeslot/runtime/edgeslotd' ]"

# Reinstall over it: succeeds, plugins stay.
sh "$installer" --from "$dist" --prefix "$P" >"$t/again.log" 2>&1
rc=$?
check reinstall_keeps_plugins "[ $rc = 0 ] && [ -L '$lib/slots/meter/current' ] && '$rt' --version >/dev/null"

# The example chain from the installed files: meter reads the simulator.
"$P/usr/local/bin/modbus-sim" tcp 127.0.0.1:1502 1 >"$t/sim.log" 2>&1 &
sim=$!
"$rt" run "$lib/slots" --state-dir "$t/state" --runtime-root "$lib/runtime" >"$t/daemon.log" 2>&1 &
daemon=$!
sleep 8
check chain_runs "kill -0 $daemon && grep -q 'meter Running' '$t/daemon.log' && grep -q 'uplink Running' '$t/daemon.log' && ! grep -q 'meter Backoff' '$t/daemon.log'"
kill "$daemon"
wait "$daemon" 2>/dev/null
daemon=""
kill "$sim"
sim=""

# The repository tool, and --repo: the agent's first round installs the
# channel's packages (index signed by its own key, trusted with --repo-key).
tool="$P/usr/local/bin/edgeslot"
check tool_installed "[ -x '$tool' ] && '$tool' --help >/dev/null"
(cd "$t" && "$rt" keygen repokey >/dev/null 2>&1)
"$tool" repo add "$t/repo" "$dist"/meter-*.slot --sign "$t/repokey.key" >"$t/repo.log" 2>&1
P3="$t/root3"
sh "$installer" --from "$dist" --prefix "$P3" --repo "$t/repo" --want meter --repo-key "$t/repokey.pub" >"$t/agent.log" 2>&1
rc=$?
check repo_agent_first_round "[ $rc = 0 ] && [ -L '$P3/var/lib/edgeslot/slots/meter/current' ] && [ -f '$P3/var/cache/edgeslot/agent-report.json' ] && grep -q 'first round done' '$t/agent.log'"
sh "$installer" --uninstall --purge --prefix "$P3" >"$t/purge3.log" 2>&1
check purge_removes_agent "[ ! -e '$P3/var/cache/edgeslot' ] && [ ! -e '$P3/usr/local/bin/edgeslot' ]"

sh "$installer" --uninstall --prefix "$P" >"$t/un.log" 2>&1
check uninstall_keeps_plugins "[ ! -e '$lib/runtime' ] && [ ! -e '$P/usr/local/bin/edgeslotd' ] && [ ! -e '$tool' ] && [ ! -e '$P/etc/apparmor.d/edgeslotd' ] && [ -L '$lib/slots/meter/current' ] && [ -d '$P/etc/edgeslot/trusted' ]"
sh "$installer" --uninstall --purge --prefix "$P" >"$t/purge.log" 2>&1
check purge "[ ! -e '$lib' ] && [ ! -e '$P/etc/edgeslot' ]"

if [ "$fails" != 0 ]; then
    for f in install bad again daemon repo agent engine; do
        echo "--- $f.log"
        tail -n 15 "$t/$f.log" 2>/dev/null | sed 's/^/log: /'
    done
fi
echo "test_install_sh: $fails failed"
[ "$fails" = 0 ]
