#!/bin/sh
# Installs Edgeslot from release files (scripts/release.sh output).
#
#   sh install.sh --from <dist folder or URL> [--key <release.pub>]
#                 [--prefix <dir>] [--no-service] [--with-examples]
#                 [--repo <url|folder> [--want a,b] [--repo-key <file.pub>] [--channel C] [--every <s>]]
#                 [--engine-group]
#   sh install.sh --fleet <server URL> --enroll-token <ese_...> [--name <device name>] [--server-key <hex>] [...]
#   sh install.sh --uninstall [--purge] [--prefix <dir>]
#
#   curl -fsSL https://fleet.example/install.sh | sudo sh -s -- --fleet https://fleet.example --enroll-token ese_...
#
# --fleet joins a fleet server (docs/FLEET.md, "Installing a device"): the
# release files come from <server>/dist unless --from says otherwise, the
# package repository, channel and its keys from <server>/dist/fleet.env, and
# the update agent reports to the server. The enrollment token goes to
# /etc/edgeslot/agent.env (mode 600), not into the service definition.
#
# Picks this machine's architecture, checks the binary against SHA256SUMS,
# trusts the release key (/etc/edgeslot/trusted), installs the runtime as a
# signed slot under /var/lib/edgeslot/runtime (so it can update itself),
# links /usr/local/bin/edgeslotd and sets up a service: systemd, OpenRC or a
# plain /etc/init.d script. The `edgeslot` repository tool goes to
# /usr/local/bin too; with --repo it also runs one update round (installs
# the --want packages from the channel) and sets up the update agent as a second service.
# Where /etc/apparmor.d exists it installs and loads the edgeslotd AppArmor
# profile (user namespaces for a runtime that is not root).
# --engine-group lets container plugins (container-run) use podman's API
# socket: a group edgeslot-engine and a podman.socket drop-in
# (SocketGroup=edgeslot-engine, SocketMode=0660); the runtime gives a
# plugin that declares the socket (`[needs] engine`) that group.
# --prefix installs under another root and never touches services (tests,
# images). POSIX sh: works with busybox.
set -eu

from="" key="" prefix="" service=1 examples=0 uninstall=0 purge=0
repo="" wanted="" repo_key="" channel="stable" every=300 engine_group=0
fleet="" enroll_token="${EDGESLOT_ENROLL_TOKEN:-}" name="" channel_set=0 server_key=""
while [ $# -gt 0 ]; do
    case "$1" in
        --from) from="$2"; shift 2 ;;
        --key) key="$2"; shift 2 ;;
        --prefix) prefix="$2"; service=0; shift 2 ;;
        --no-service) service=0; shift ;;
        --with-examples) examples=1; shift ;;
        --uninstall) uninstall=1; shift ;;
        --purge) purge=1; shift ;;
        --repo) repo="$2"; shift 2 ;;
        --want) wanted="$2"; shift 2 ;;
        --repo-key) repo_key="$2"; shift 2 ;;
        --channel) channel="$2"; channel_set=1; shift 2 ;;
        --fleet) fleet="${2%/}"; shift 2 ;;
        --enroll-token) enroll_token="$2"; shift 2 ;;
        --server-key) server_key="$2"; shift 2 ;;
        --name) name="$2"; shift 2 ;;
        --every) every="$2"; shift 2 ;;
        --engine-group) engine_group=1; shift ;;
        *) echo "install.sh: unknown option $1" >&2; exit 2 ;;
    esac
done

etc="$prefix/etc/edgeslot"
lib="$prefix/var/lib/edgeslot"
bin="$prefix/usr/local/bin/edgeslotd"
unit="$prefix/etc/systemd/system/edgeslotd.service"
initd="$prefix/etc/init.d/edgeslotd"
tool="$prefix/usr/local/bin/edgeslot"
cache="$prefix/var/cache/edgeslot"
agent_unit="$prefix/etc/systemd/system/edgeslot-agent.service"
agent_initd="$prefix/etc/init.d/edgeslot-agent"
aa_profile="$prefix/etc/apparmor.d/edgeslotd"
agent_env="$prefix/etc/edgeslot/agent.env"
agent_conf="$prefix/etc/conf.d/edgeslot-agent"
engine_dropin="$prefix/etc/systemd/system/podman.socket.d/edgeslot.conf"
say() { echo "install.sh: $*"; }
die() { echo "install.sh: $*" >&2; exit 1; }

has_systemd() { [ -z "$prefix" ] && [ -d /run/systemd/system ]; }
has_openrc() { [ -z "$prefix" ] && command -v openrc-run >/dev/null 2>&1; }
# AppArmor loaded and its parser installed (not under --prefix).
has_apparmor() { [ -z "$prefix" ] && [ -d /sys/kernel/security/apparmor ] && command -v apparmor_parser >/dev/null 2>&1; }

stop_service() {
    [ "$service" = 1 ] || return 0
    if has_systemd; then
        systemctl disable --now edgeslot-agent 2>/dev/null || true
        systemctl disable --now edgeslotd 2>/dev/null || true
    else
        if [ -x "$agent_initd" ]; then "$agent_initd" stop 2>/dev/null || true; fi
        if [ -x "$initd" ]; then "$initd" stop 2>/dev/null || true; fi
    fi
}

if [ "$uninstall" = 1 ]; then
    stop_service
    if [ -f "$aa_profile" ] && has_apparmor; then apparmor_parser -R "$aa_profile" 2>/dev/null || true; fi
    rm -f "$unit" "$initd" "$bin" "$tool" "$agent_unit" "$agent_initd" "$aa_profile" "$agent_env" "$agent_conf"
    if [ -f "$engine_dropin" ]; then
        rm -f "$engine_dropin"
        rmdir "$(dirname "$engine_dropin")" 2>/dev/null || true
        if has_systemd; then systemctl daemon-reload; systemctl try-restart podman.socket 2>/dev/null || true; fi
        say "podman.socket drop-in removed (group edgeslot-engine kept)"
    fi
    rm -rf "$lib/runtime"
    if [ "$purge" = 1 ]; then
        rm -rf "$lib" "$etc" "$cache"
        say "removed runtime, plugins and configuration"
    else
        say "removed the runtime; kept $lib/slots and $etc (--purge removes them)"
    fi
    if has_systemd; then systemctl daemon-reload; fi
    exit 0
fi

if [ -n "$fleet" ]; then
    case "$fleet" in http://* | https://*) ;; *) die "--fleet needs an http(s) URL" ;; esac
    [ -n "$enroll_token" ] || die "--fleet needs --enroll-token (or EDGESLOT_ENROLL_TOKEN)"
    case "$enroll_token" in ese_*) ;; *) die "an enrollment token starts with ese_" ;; esac
    if [ -n "$server_key" ]; then
        case "$server_key" in *[!0-9a-fA-F]*) die "--server-key: 64 hex digits (the server's server.pub)" ;; esac
        [ ${#server_key} -eq 64 ] || die "--server-key: 64 hex digits (the server's server.pub)"
    fi
    [ -n "$from" ] || from="$fleet/dist"
fi
[ -n "$from" ] || die "--from <dist folder or URL> (or --fleet <server URL>) is required"
case "$(uname -m)" in
    aarch64 | arm64) arch=aarch64 ;;
    armv7* | armv8l) arch=armv7 ;;
    x86_64 | amd64) arch=x86_64 ;;
    i386 | i486 | i586 | i686) arch=i686 ;;
    *) die "unsupported architecture $(uname -m)" ;;
esac

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fetch() {  # fetch <file>: from the dist folder or URL into $work
    case "$from" in
        http://* | https://*)
            if command -v curl >/dev/null 2>&1; then
                curl -fsSL -o "$work/$1" "$from/$1"
            else
                wget -q -O "$work/$1" "$from/$1"
            fi ;;
        *) cp "$from/$1" "$work/$1" ;;
    esac
}

fetch_checked() {  # fetch_checked <file>: fetch and compare with SHA256SUMS
    fetch "$1"
    want=$(sed -n "s/^\([0-9a-f]*\)  $1\$/\1/p" "$work/SHA256SUMS")
    got=$(sha256sum "$work/$1" | cut -d' ' -f1)
    if [ -z "$want" ] || [ "$want" != "$got" ]; then die "$1 does not match SHA256SUMS"; fi
}

# What the fleet server says about its repository (fleet.env: plain
# key=value lines, read without evaluating them).
fleet_keys=""
if [ -n "$fleet" ]; then
    from_was="$from"; from="$fleet/dist"
    fetch fleet.env || die "$fleet/dist/fleet.env: the server was not started with --dist"
    from="$from_was"
    val() { sed -n "s/^$1=//p" "$work/fleet.env"; }
    [ -n "$repo" ] || repo=$(val repo | head -n 1)
    [ "$channel_set" = 1 ] || channel=$(val channel | head -n 1)
    [ -n "$channel" ] || channel=stable
    fleet_keys=$(val key)
    [ -n "$repo" ] || die "the fleet server names no package repository: give --repo"
fi

fetch SHA256SUMS
version=$(sed -n 's/^[0-9a-f]*  edgeslotd-\(.*\)\.slot$/\1/p' "$work/SHA256SUMS" | head -n 1)
[ -n "$version" ] || die "SHA256SUMS lists no edgeslotd-<version>.slot"
plain="edgeslotd-$version-$arch"
for f in "$plain" "edgeslotd-$version.slot"; do
    fetch_checked "$f"
done
chmod 755 "$work/$plain"
toolfile="edgeslot-$version-$arch"
if grep -q "^[0-9a-f]*  $toolfile\$" "$work/SHA256SUMS"; then
    fetch_checked "$toolfile"
elif [ -n "$repo" ]; then
    die "--repo needs the edgeslot tool, but the release has no $toolfile"
fi

# The release key: given, or the single .pub next to the release files.
if [ -z "$key" ]; then
    pubs=$(sed -n 's/^[0-9a-f]*  \(.*\.pub\)$/\1/p' "$work/SHA256SUMS")
    [ "$(echo "$pubs" | grep -c .)" = 1 ] || die "give the release key with --key <file.pub>"
    fetch "$pubs"
    key="$work/$pubs"
    say "trusting $pubs from the release files; check its fingerprint against a second source"
fi
mkdir -p "$etc/trusted" "$lib/slots" "$lib/runtime" "$(dirname "$bin")"
cp "$key" "$etc/trusted/$(basename "$key")"
[ -z "$repo_key" ] || cp "$repo_key" "$etc/trusted/$(basename "$repo_key")"
for k in $fleet_keys; do
    case "$k" in *.pub) ;; *) continue ;; esac
    case "$k" in */* | .*) continue ;; esac
    from_was="$from"; from="$fleet/dist/keys"
    fetch "$k" || die "$fleet/dist/keys/$k: not served"
    from="$from_was"
    cp "$work/$k" "$etc/trusted/$k"
    say "trusting the repository key $k from the fleet server"
done

stop_service
# The plain binary verifies the signed runtime slot and installs it.
"$work/$plain" install "$work/edgeslotd-$version.slot" --root "$lib/runtime" --trust "$etc/trusted"
current="$lib/runtime/edgeslotd/current/edgeslotd"
ln -sf "${current#"$prefix"}" "$bin"
# The agent: its signed slot where the release has one (it then updates
# itself), else the plain binary.
if grep -q "^[0-9a-f]*  edgeslot-$version\.slot\$" "$work/SHA256SUMS"; then
    fetch_checked "edgeslot-$version.slot"
    "$work/$plain" install "$work/edgeslot-$version.slot" --root "$lib/runtime" --trust "$etc/trusted"
    # Relative, so that it resolves under --prefix too.
    rm -f "$tool"
    ln -s ../../../var/lib/edgeslot/runtime/edgeslot/current/edgeslot "$tool"
elif [ -f "$work/$toolfile" ]; then
    cp "$work/$toolfile" "$tool.new" && chmod 755 "$tool.new" && mv "$tool.new" "$tool"
fi

# The AppArmor profile that lets a runtime that is not root use user
# namespaces where Ubuntu restricts them: installed where
# /etc/apparmor.d exists (always under --prefix), loaded where AppArmor runs.
if grep -q "^[0-9a-f]*  apparmor-edgeslotd\$" "$work/SHA256SUMS" && { [ -n "$prefix" ] || [ -d /etc/apparmor.d ]; }; then
    fetch_checked apparmor-edgeslotd
    mkdir -p "$(dirname "$aa_profile")"
    cp "$work/apparmor-edgeslotd" "$aa_profile"
    if has_apparmor; then
        if apparmor_parser -r "$aa_profile"; then
            say "AppArmor profile edgeslotd loaded (user namespaces allowed)"
        else
            say "AppArmor profile $aa_profile did not load; a runtime that is not root may lack plugin ids"
        fi
    fi
fi

# Container plugins and podman's socket: a group for the socket,
# which the runtime gives the plugins that declare it.
if [ "$engine_group" = 1 ]; then
    if [ -z "$prefix" ] && ! grep -q '^edgeslot-engine:' /etc/group; then
        if command -v groupadd >/dev/null 2>&1; then groupadd -r edgeslot-engine
        else addgroup -S edgeslot-engine; fi
    fi
    mkdir -p "$(dirname "$engine_dropin")"
    printf '[Socket]\nSocketGroup=edgeslot-engine\nSocketMode=0660\n' >"$engine_dropin"
    if has_systemd; then
        systemctl daemon-reload
        systemctl try-restart podman.socket 2>/dev/null || true
    fi
    say "podman.socket: group edgeslot-engine, mode 0660 (container plugins)"
fi

if [ "$examples" = 1 ]; then
    for p in meter uplink; do
        fetch "$p-$version.slot"
        "$current" install "$work/$p-$version.slot" --root "$lib/slots" --trust "$etc/trusted"
    done
    fetch "modbus-sim-$version-$arch"
    cp "$work/modbus-sim-$version-$arch" "$prefix/usr/local/bin/modbus-sim"
    chmod 755 "$prefix/usr/local/bin/modbus-sim"
fi

# The update agent: one round now (installs the --want packages before the
# runtime starts), then as a service; it keeps every installed package and
# the runtime on the newest version of the channel.
agent_args="--repo $repo --channel $channel${wanted:+ --want $wanted} --root ${lib#"$prefix"}/slots --runtime-root ${lib#"$prefix"}/runtime"
[ -z "$fleet" ] || agent_args="$agent_args --fleet $fleet${name:+ --device $name}"
if [ -n "$fleet" ]; then
    # The token is a secret: readable by root only, handed to the agent
    # through its environment (systemd EnvironmentFile, OpenRC conf.d).
    umask 077
    printf 'EDGESLOT_ENROLL_TOKEN=%s\n' "$enroll_token" >"$agent_env"
    mkdir -p "$(dirname "$agent_conf")"
    printf 'export EDGESLOT_ENROLL_TOKEN=%s\n' "$enroll_token" >"$agent_conf"
    umask 022
fi
if [ -n "$repo" ]; then
    mkdir -p "$cache"
    if EDGESLOT_ENROLL_TOKEN="$enroll_token" "$tool" agent --once --repo "$repo" --channel "$channel" ${wanted:+--want "$wanted"} \
        --trust "$etc/trusted" --cache "$cache" --root "$lib/slots" --runtime-root "$lib/runtime" \
        ${fleet:+--fleet "$fleet" --device-key "$etc/device.key" --state-dir "$lib"} ${name:+--device "$name"} \
        ${server_key:+--server-key "$server_key"}; then
        say "update agent: first round done ($repo, channel $channel)"
    else
        say "update agent: first round failed; the service retries every ${every}s"
    fi
    if [ -n "$fleet" ]; then
        id=$(cat "$cache/fleet-device" 2>/dev/null || true)
        if [ -n "$id" ]; then say "fleet: enrolled as device $id at $fleet"
        else say "fleet: not enrolled yet; the agent keeps trying"; fi
    fi
fi

run="${current#"$prefix"} run ${lib#"$prefix"}/slots --runtime-root ${lib#"$prefix"}/runtime"
# systemd units; under --prefix they are written too (for images) but not
# enabled. Delegate=yes hands edgeslotd its cgroup v2 subtree, where it
# sets each plugin's memory and CPU limits.
write_units() {
    mkdir -p "$(dirname "$unit")"
    cat >"$unit" <<EOF
[Unit]
Description=Edgeslot plugin runtime
After=network.target

[Service]
ExecStart=$run
Restart=always
RestartSec=1
KillMode=mixed
Delegate=yes
# No ProtectSystem= or PrivateDevices= here: edgeslotd opens the devices and
# paths each slot.toml declares and gives every plugin a sandbox of its own.
CapabilityBoundingSet=~CAP_SYS_MODULE CAP_SYS_BOOT CAP_SYS_TIME CAP_MAC_ADMIN CAP_MAC_OVERRIDE
LockPersonality=yes

[Install]
WantedBy=multi-user.target
EOF
    [ -n "$repo" ] || return 0
    cat >"$agent_unit" <<EOF
[Unit]
Description=Edgeslot update agent
After=network-online.target edgeslotd.service
Wants=network-online.target

[Service]
EnvironmentFile=-/etc/edgeslot/agent.env
ExecStart=/usr/local/bin/edgeslot agent $agent_args --every $every
Restart=always
RestartSec=30
# The agent writes in its three folders only and needs no device.
NoNewPrivileges=yes
CapabilityBoundingSet=CAP_CHOWN CAP_DAC_OVERRIDE CAP_DAC_READ_SEARCH CAP_FOWNER CAP_FSETID
ProtectSystem=strict
ReadWritePaths=-/etc/edgeslot -/var/lib/edgeslot -/var/cache/edgeslot
ProtectHome=read-only
PrivateTmp=yes
PrivateDevices=yes
ProtectKernelTunables=yes
ProtectKernelModules=yes
ProtectKernelLogs=yes
ProtectControlGroups=yes
ProtectClock=yes
RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6 AF_NETLINK
RestrictNamespaces=yes
RestrictRealtime=yes
RestrictSUIDSGID=yes
LockPersonality=yes

[Install]
WantedBy=multi-user.target
EOF
}
[ -z "$prefix" ] || write_units
if [ "$service" = 1 ]; then
    if has_systemd; then
        write_units
        systemctl daemon-reload
        systemctl enable --now edgeslotd
        say "service: systemd (systemctl status edgeslotd)"
        if [ -n "$repo" ]; then
            systemctl enable --now edgeslot-agent
            say "update agent: systemd (systemctl status edgeslot-agent)"
        fi
    elif has_openrc; then
        cat >"$initd" <<EOF
#!/sbin/openrc-run
description="Edgeslot plugin runtime"
command="${current#"$prefix"}"
command_args="run ${lib#"$prefix"}/slots --runtime-root ${lib#"$prefix"}/runtime"
command_background=true
pidfile="/run/edgeslotd.pid"
supervisor=supervise-daemon
respawn_delay=1
EOF
        chmod 755 "$initd"
        rc-update add edgeslotd default >/dev/null
        rc-service edgeslotd start
        say "service: OpenRC (rc-service edgeslotd status)"
        if [ -n "$repo" ]; then
            cat >"$agent_initd" <<EOF
#!/sbin/openrc-run
description="Edgeslot update agent"
command="/usr/local/bin/edgeslot"
command_args="agent $agent_args --every $every"
command_background=true
pidfile="/run/edgeslot-agent.pid"
supervisor=supervise-daemon
respawn_delay=30
EOF
            chmod 755 "$agent_initd"
            rc-update add edgeslot-agent default >/dev/null
            rc-service edgeslot-agent start
            say "update agent: OpenRC (rc-service edgeslot-agent status)"
        fi
    else
        say "no systemd or OpenRC: start it with: $run"
        say "(a runtime that dies during an update is only rolled back if something restarts it)"
        [ -z "$repo" ] || say "update agent: start it with: /usr/local/bin/edgeslot agent $agent_args --every $every"
    fi
fi
say "edgeslot $version ($arch) installed: $bin"
