#!/bin/sh
# Tests scripts/install.sh against release files, in a scratch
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
chmod 755 "$t"  # plugins run as other users when root runs the daemon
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

# --engine-group: the podman.socket drop-in, removed on uninstall.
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
# The agent is its own signed slot next to the runtime.
check tool_is_a_slot "[ -L '$tool' ] && [ -L '$lib/runtime/edgeslot/current' ] && '$tool' --version | grep -q '^edgeslot '"
(cd "$t" && "$rt" keygen repokey >/dev/null 2>&1)
"$tool" repo add "$t/repo" "$dist"/meter-*.slot --sign "$t/repokey.key" >"$t/repo.log" 2>&1
P3="$t/root3"
sh "$installer" --from "$dist" --prefix "$P3" --repo "$t/repo" --want meter --repo-key "$t/repokey.pub" >"$t/agent.log" 2>&1
rc=$?
check repo_agent_first_round "[ $rc = 0 ] && [ -L '$P3/var/lib/edgeslot/slots/meter/current' ] && [ -f '$P3/var/cache/edgeslot/agent-report.json' ] && grep -q 'first round done' '$t/agent.log'"
sh "$installer" --uninstall --purge --prefix "$P3" >"$t/purge3.log" 2>&1
check purge_removes_agent "[ ! -e '$P3/var/cache/edgeslot' ] && [ ! -e '$P3/usr/local/bin/edgeslot' ]"

# --fleet: a fleet server serves install.sh, the release files
# and fleet.env; one command installs, trusts the repository key the
# server names, enrolls the device and writes the units. Needs
# FLEET_BIN (edgeslot-fleet) and curl; skipped otherwise (busybox VMs).
if [ -n "${FLEET_BIN:-}" ] && command -v curl >/dev/null 2>&1; then
    mkdir -p "$t/fleet-trust"
    cp "$t/repokey.pub" "$t/fleet-trust/"
    "$FLEET_BIN" admin token --data "$t/fleet" 2>/dev/null >"$t/op"
    "$FLEET_BIN" serve --listen 127.0.0.1:0 --data "$t/fleet" --quiet --dist "$dist" \
        --repo "$t/repo" --trust "$t/fleet-trust" >"$t/fleet.out" 2>"$t/fleet.log" &
    fleetd=$!
    i=0
    while [ $i -lt 50 ] && ! grep -q listening "$t/fleet.out"; do sleep 0.2; i=$((i + 1)); done
    url=$(sed -n 's/.*listening on \(http[^ ]*\).*/\1/p' "$t/fleet.out")
    tok=$(curl -fsS -H "Authorization: Bearer $(cat "$t/op")" -H 'Content-Type: application/json' \
        -d '{"name":"install test","labels":{"site":"lab"}}' "$url/api/v1/enroll-tokens" | sed -n 's/.*"token":"\(ese_[0-9a-f]*\)".*/\1/p')
    P5="$t/root5"
    curl -fsSL "$url/install.sh" | sh -s -- --fleet "$url" --enroll-token "$tok" --name gw-install \
        --want meter --prefix "$P5" >"$t/fleetinst.log" 2>&1
    rc=$?
    check fleet_install "[ $rc = 0 ] && [ -x '$P5/var/lib/edgeslot/runtime/edgeslotd/current/edgeslotd' ] && [ -L '$P5/var/lib/edgeslot/slots/meter/current' ]"
    check fleet_repo_key "[ -f '$P5/etc/edgeslot/trusted/repokey.pub' ]"
    check fleet_enrolled "grep -q 'enrolled as device' '$t/fleetinst.log' && curl -fsS -H \"Authorization: Bearer \$(cat '$t/op')\" '$url/api/v1/devices' | grep -q '\"name\":\"gw-install\"'"
    check fleet_token_private "[ \"\$(stat -c %a '$P5/etc/edgeslot/agent.env')\" = 600 ] && grep -q '^EDGESLOT_ENROLL_TOKEN=ese_' '$P5/etc/edgeslot/agent.env'"
    check fleet_unit_hardening "grep -qx 'ProtectSystem=strict' '$P5/etc/systemd/system/edgeslot-agent.service' && grep -q '^ReadWritePaths=.*/var/lib/edgeslot' '$P5/etc/systemd/system/edgeslot-agent.service' && grep -q '^CapabilityBoundingSet=~CAP_SYS_MODULE' '$P5/etc/systemd/system/edgeslotd.service'"
    check fleet_units "grep -qx 'Delegate=yes' '$P5/etc/systemd/system/edgeslotd.service' && grep -q -- '--fleet $url --device gw-install' '$P5/etc/systemd/system/edgeslot-agent.service' && grep -qx 'EnvironmentFile=-/etc/edgeslot/agent.env' '$P5/etc/systemd/system/edgeslot-agent.service' && ! grep -q ese_ '$P5/etc/systemd/system/edgeslot-agent.service'"
    sh "$installer" --fleet "$url" --enroll-token nope --prefix "$t/root6" >"$t/fleetbad.log" 2>&1
    rc=$?
    check fleet_bad_token_refused "[ $rc != 0 ] && grep -q 'starts with ese_' '$t/fleetbad.log'"
    sh "$installer" --uninstall --purge --prefix "$P5" >>"$t/fleetinst.log" 2>&1
    check fleet_purge "[ ! -e '$P5/etc/edgeslot' ] && [ ! -e '$P5/etc/systemd/system/edgeslot-agent.service' ]"
    kill "$fleetd" 2>/dev/null
else
    echo "SKIP fleet (FLEET_BIN or curl missing)"
fi

sh "$installer" --uninstall --prefix "$P" >"$t/un.log" 2>&1
check uninstall_keeps_plugins "[ ! -e '$lib/runtime' ] && [ ! -e '$P/usr/local/bin/edgeslotd' ] && [ ! -e '$tool' ] && [ ! -e '$P/etc/apparmor.d/edgeslotd' ] && [ -L '$lib/slots/meter/current' ] && [ -d '$P/etc/edgeslot/trusted' ]"
sh "$installer" --uninstall --purge --prefix "$P" >"$t/purge.log" 2>&1
check purge "[ ! -e '$lib' ] && [ ! -e '$P/etc/edgeslot' ]"

if [ "$fails" != 0 ]; then
    for f in install bad again daemon repo agent engine fleetinst fleet; do
        echo "--- $f.log"
        tail -n 15 "$t/$f.log" 2>/dev/null | sed 's/^/log: /'
    done
fi
echo "test_install_sh: $fails failed"
[ "$fails" = 0 ]
