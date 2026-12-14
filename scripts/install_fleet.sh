#!/bin/sh
# Installs the Edgeslot fleet server from release files (scripts/release.sh
# output), faz-34/01.
#
#   sh install_fleet.sh --from <dist folder or URL> [--key <release.pub>]
#                       [--listen 127.0.0.1:8640] [--public-url <https://...>]
#                       [--repo <url|folder> [--repo-key <file.pub>]]
#                       [--prefix <dir>] [--no-service]
#   sh install_fleet.sh --uninstall [--purge] [--prefix <dir>]
#
# Picks this machine's architecture, checks edgeslotd and the fleet server's
# slot against SHA256SUMS, then has edgeslotd check the slot's signature
# against the release key (given, or the single .pub of the release:
# compare its fingerprint with a second source). Only a signed binary is
# installed, as /usr/local/bin/edgeslot-fleet. The release files go to
# /var/lib/edgeslot-fleet/dist so devices install from the server
# (`curl <server>/install.sh | sh -s -- --fleet ...`).
#
# A system user edgeslot-fleet owns /var/lib/edgeslot-fleet (mode 700);
# the systemd unit /etc/systemd/system/edgeslot-fleet.service runs the
# server on --listen (put a TLS reverse proxy in front:
# packaging/Caddyfile.example). On a new data folder it prints the first
# admin token once. Running it again upgrades the binary and keeps the
# data, the token and the settings of the unit unless given again.
# --prefix installs under another root and never touches users or
# services (tests, images). POSIX sh: works with busybox.
set -eu

from="" key="" listen="127.0.0.1:8640" public_url="" repo="" repo_key="" prefix=""
service=1 uninstall=0 purge=0

die() { echo "install_fleet: $*" >&2; exit 1; }
say() { echo "install_fleet: $*" >&2; }

while [ $# -gt 0 ]; do
    case "$1" in
        --from) from="${2:-}"; shift 2 ;;
        --key) key="${2:-}"; shift 2 ;;
        --listen) listen="${2:-}"; shift 2 ;;
        --public-url) public_url="${2:-}"; shift 2 ;;
        --repo) repo="${2:-}"; shift 2 ;;
        --repo-key) repo_key="${2:-}"; shift 2 ;;
        --prefix) prefix="${2:-}"; shift 2 ;;
        --no-service) service=0; shift ;;
        --uninstall) uninstall=1; shift ;;
        --purge) purge=1; shift ;;
        -h | --help) sed -n '2,26p' "$0"; exit 0 ;;
        *) die "unknown option $1" ;;
    esac
done
[ -z "$prefix" ] || service=0

bin="$prefix/usr/local/bin/edgeslot-fleet"
lib="$prefix/var/lib/edgeslot-fleet"
etc="$prefix/etc/edgeslot-fleet"
unit="$prefix/etc/systemd/system/edgeslot-fleet.service"
has_systemd() { [ "$service" = 1 ] && command -v systemctl >/dev/null && [ -d /run/systemd/system ]; }

if [ "$uninstall" = 1 ]; then
    if has_systemd; then
        systemctl disable --now edgeslot-fleet.service 2>/dev/null || true
    fi
    rm -f "$bin" "$unit"
    if has_systemd; then systemctl daemon-reload; fi
    if [ "$purge" = 1 ]; then
        rm -rf "$lib" "$etc"
        if [ -z "$prefix" ] && id edgeslot-fleet >/dev/null 2>&1; then
            userdel edgeslot-fleet 2>/dev/null || true
        fi
        say "removed the fleet server and its data"
    else
        say "removed the fleet server; its data stays in $lib (--purge removes it)"
    fi
    exit 0
fi

[ -n "$from" ] || die "give the release files with --from <folder or URL>"
case "$listen" in *:*) ;; *) die "--listen: host:port" ;; esac
# They go into the unit's ExecStart line: plain URL characters only.
for v in "$listen" "$public_url" "$repo"; do
    case "$v" in *[!A-Za-z0-9:/._~%=+@-]*) die "an option value with other than A-Z a-z 0-9 : / . _ ~ % = + @ -: $v" ;; esac
done

case "$(uname -m)" in
    x86_64 | amd64) arch=x86_64 ;;
    aarch64 | arm64) arch=aarch64 ;;
    armv7l | armv7*) arch=armv7 ;;
    i686 | i386) arch=i686 ;;
    *) die "unsupported architecture $(uname -m)" ;;
esac

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT INT TERM

fetch() {  # fetch <file>: from the release folder or URL into $work
    case "$from" in
        http://* | https://*)
            if command -v curl >/dev/null; then
                curl -fsSL -o "$work/$1" "$from/$1"
            else
                wget -q -O "$work/$1" "$from/$1"
            fi ;;
        *) cp "$from/$1" "$work/$1" ;;
    esac
}

fetch_checked() {  # fetch_checked <file>: fetch and compare with SHA256SUMS
    fetch "$1" || die "$1: not in the release files"
    want=$(sed -n "s/^\([0-9a-f]*\)  $1\$/\1/p" "$work/SHA256SUMS")
    got=$(sha256sum "$work/$1" | cut -d' ' -f1)
    if [ -z "$want" ] || [ "$want" != "$got" ]; then die "$1 does not match SHA256SUMS"; fi
}

fetch SHA256SUMS || die "$from/SHA256SUMS: not found"
version=$(sed -n 's/^[0-9a-f]*  edgeslot-fleet-\(.*\)\.slot$/\1/p' "$work/SHA256SUMS" | head -n 1)
[ -n "$version" ] || die "SHA256SUMS lists no edgeslot-fleet-<version>.slot"
es="edgeslotd-$version-$arch"
slot="edgeslot-fleet-$version.slot"
fetch_checked "$es"
fetch_checked "$slot"
chmod 755 "$work/$es"

if [ -z "$key" ]; then
    pubs=$(sed -n 's/^[0-9a-f]*  \(.*\.pub\)$/\1/p' "$work/SHA256SUMS")
    [ "$(echo "$pubs" | grep -c .)" = 1 ] || die "give the release key with --key <file.pub>"
    fetch_checked "$pubs"
    key="$work/$pubs"
    say "trusting $pubs from the release files; check its fingerprint against a second source"
fi
[ -f "$key" ] || die "--key $key: no such file"
mkdir -p "$work/trust"
cp "$key" "$work/trust/release.pub"
"$work/$es" unpack "$work/$slot" "$work/fleet" --arch "$arch" --trust "$work/trust" >/dev/null ||
    die "$slot: no valid signature by the release key"
new="$work/fleet/edgeslot-fleet"
[ -x "$new" ] || die "$slot: no edgeslot-fleet for $arch"
"$new" --version >/dev/null || die "the fleet server for $arch does not run on this machine"

# The release files, for the devices (verified one by one).
mkdir -p "$work/dist"
sed -n 's/^[0-9a-f]*  \(.*\)$/\1/p' "$work/SHA256SUMS" >"$work/names"
while read -r f; do
    case "$f" in */* | .* | *" "*) die "SHA256SUMS: bad name $f" ;; esac
    [ -f "$work/$f" ] || fetch_checked "$f"
    cp "$work/$f" "$work/dist/$f"
done <"$work/names"
cp "$work/SHA256SUMS" "$work/dist/SHA256SUMS"

if [ -z "$prefix" ] && ! id edgeslot-fleet >/dev/null 2>&1; then
    if command -v useradd >/dev/null; then
        useradd --system --home-dir /var/lib/edgeslot-fleet --no-create-home --shell /usr/sbin/nologin edgeslot-fleet
    else
        adduser -S -D -H -h /var/lib/edgeslot-fleet -s /sbin/nologin edgeslot-fleet
    fi
fi

fresh=0
[ -d "$lib" ] || fresh=1
mkdir -p "$lib" "$etc/trusted" "$(dirname "$bin")"
chmod 700 "$lib"
rm -rf "$lib/dist.new"
cp -R "$work/dist" "$lib/dist.new"
rm -rf "$lib/dist"
mv "$lib/dist.new" "$lib/dist"
cp "$key" "$etc/trusted/release.pub"
[ -z "$repo_key" ] || cp "$repo_key" "$etc/trusted/$(basename "$repo_key")"

if has_systemd; then systemctl stop edgeslot-fleet.service 2>/dev/null || true; fi
was=""
[ ! -x "$bin" ] || was=$("$bin" --version 2>/dev/null || true)
cp "$new" "$bin.new"
chmod 755 "$bin.new"
mv "$bin.new" "$bin"

if [ "$fresh" = 1 ]; then
    if [ -z "$prefix" ]; then
        chown -R edgeslot-fleet: "$lib"
        tok=$(su -s /bin/sh edgeslot-fleet -c "$bin admin token --data $lib --name admin" 2>/dev/null)
    else
        tok=$("$bin" admin token --data "$lib" --name admin 2>/dev/null)
    fi
    echo "first admin token (shown once; keep it): $tok"
elif [ -z "$prefix" ]; then
    chown -R edgeslot-fleet: "$lib"
fi

# The unit: written on the first install or when a setting is given again.
if [ ! -f "$unit" ] || [ "$listen" != "127.0.0.1:8640" ] || [ -n "$public_url" ] || [ -n "$repo" ]; then
    args="serve --listen $listen --data /var/lib/edgeslot-fleet --dist /var/lib/edgeslot-fleet/dist"
    [ -z "$public_url" ] || args="$args --public-url $public_url"
    [ -z "$repo" ] || args="$args --repo $repo --trust /etc/edgeslot-fleet/trusted"
    mkdir -p "$(dirname "$unit")"
    cat >"$unit" <<EOF
# Written by install_fleet.sh (Edgeslot $version); see packaging/edgeslot-fleet.service.
[Unit]
Description=Edgeslot fleet server
After=network-online.target
Wants=network-online.target

[Service]
User=edgeslot-fleet
ExecStart=/usr/local/bin/edgeslot-fleet $args
StateDirectory=edgeslot-fleet
StateDirectoryMode=0700
Restart=always
RestartSec=2
LimitNOFILE=65536
NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=yes
PrivateTmp=yes
PrivateDevices=yes
ProtectKernelTunables=yes
ProtectKernelModules=yes
ProtectControlGroups=yes
RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX
RestrictNamespaces=yes
LockPersonality=yes
MemoryDenyWriteExecute=yes
SystemCallArchitectures=native

[Install]
WantedBy=multi-user.target
EOF
fi

if has_systemd; then
    systemctl daemon-reload
    systemctl enable --now edgeslot-fleet.service
    say "edgeslot-fleet.service running on $listen"
elif [ -z "$prefix" ]; then
    say "no systemd: start it with  $bin $(sed -n 's/^ExecStart=[^ ]* //p' "$unit")"
fi
if [ -n "$was" ]; then
    say "upgraded: $was -> $("$bin" --version)"
else
    say "installed $("$bin" --version) ($arch)"
fi
