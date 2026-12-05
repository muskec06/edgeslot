#!/usr/bin/env bash
# One update-agent device in a full-system ARM VM (faz-4/05b), for
# scripts/fleet_sim.py --vm: the Debian 11 netboot kernel with virtio-net
# (virtio modules from the installer initrd), qemu user networking (the host is
# 10.0.2.2), the cross-built edgeslotd and edgeslot. The device installs
# the runtime slot it is given, starts `edgeslotd run` through the runtime's
# `current` link with no plugins, and runs `edgeslot agent` against the
# host's repository, uploading its report with HTTP PUT. It runs until
# killed; the console (lines starting with @@) goes to stdout.
#
# Usage: bash scripts/vm_fleet.sh <armv7|aarch64> --files <dir> --repo <url> --report <url>
#            [--device id] [--channel C] [--every S] [--mem 256]
#   <dir> holds trusted/*.pub and runtime.slot.
# Timings are emulated (not board numbers).
set -euo pipefail
cd "$(dirname "$0")/.."
arch="${1:?usage: vm_fleet.sh <armv7|aarch64> --files DIR --repo URL --report URL}"; shift
files="" repo="" report="" device="vm-$arch" channel="canary" every=2 mem=256
while [ $# -gt 0 ]; do
    case "$1" in
        --files) files="$2"; shift 2 ;;
        --repo) repo="$2"; shift 2 ;;
        --report) report="$2"; shift 2 ;;
        --device) device="$2"; shift 2 ;;
        --channel) channel="$2"; shift 2 ;;
        --every) every="$2"; shift 2 ;;
        --mem) mem="$2"; shift 2 ;;
        *) echo "vm_fleet: unknown option $1" >&2; exit 2 ;;
    esac
done
[ -n "$files" ] && [ -n "$repo" ] && [ -n "$report" ] || { echo "vm_fleet: --files, --repo and --report are required" >&2; exit 2; }
mirror=https://deb.debian.org/debian/dists/bullseye/main
case "$arch" in
    armv7)
        target=armv7-unknown-linux-musleabihf
        kurl=$mirror/installer-armhf/current/images/netboot/vmlinuz
        iurl=$mirror/installer-armhf/current/images/netboot/initrd.gz
        qemu=(qemu-system-arm -M virt,highmem=off -cpu cortex-a15) ;;
    aarch64)
        target=aarch64-unknown-linux-musl
        kurl=$mirror/installer-arm64/current/images/netboot/debian-installer/arm64/linux
        iurl=$mirror/installer-arm64/current/images/netboot/debian-installer/arm64/initrd.gz
        qemu=(qemu-system-aarch64 -M virt -cpu cortex-a53) ;;
    *) echo "vm_fleet: unknown arch $arch" >&2; exit 2 ;;
esac

# Same cache as vm_run.sh (same kernel and initrd).
work="${TMPDIR:-/tmp}/edgeslot-vm-$arch"
mkdir -p "$work"
[ -s "$work/kernel" ] || curl -sSfL -o "$work/kernel" "$kurl"
[ -s "$work/initrd.gz" ] || curl -sSfL -o "$work/initrd.gz" "$iurl"
src="$work/initrd-root"
[ -x "$src/bin/busybox" ] || { mkdir -p "$src"; (cd "$src" && zcat "$work/initrd.gz" | cpio -id --quiet); }
bins="$PWD/target/$target/release"
[ -x "$bins/edgeslotd" ] && [ -x "$bins/edgeslot" ] || { echo "vm_fleet: build $target edgeslotd and edgeslot first" >&2; exit 2; }

root=$(mktemp -d "$work/fleet-root.XXXXXX")
chmod 755 "$root"  # becomes /, which plugins (another user) must traverse
trap 'rm -rf "$root"' EXIT
mkdir -p "$root"/{proc,sys,dev,tmp,lib,mods,bin,files}
(cd "$src" && { echo bin/busybox; find bin sbin usr/bin usr/sbin -type l -lname '*busybox'; } \
    | cpio -pdm --quiet "$root")
cp -L "$src"/lib/ld-linux* "$root/lib/"
libc=$(cd "$src" && find lib -name libc.so.6 | head -n 1)
mkdir -p "$root/$(dirname "$libc")"; cp -L "$src/$libc" "$root/$libc"
cp "$src/bin/kmod" "$root/bin/"; ln -sf /bin/kmod "$root/sbin/insmod"
kmods=$(ls -d "$src"/lib/modules/*/kernel)
# armmp builds virtio and virtio_ring in; arm64 has them as modules.
mods=""
for m in drivers/virtio/virtio.ko drivers/virtio/virtio_ring.ko drivers/virtio/virtio_pci.ko \
         net/core/failover.ko drivers/net/net_failover.ko drivers/net/virtio_net.ko; do
    [ -f "$kmods/$m" ] || continue
    cp "$kmods/$m" "$root/mods/"; mods="$mods $(basename "$m" .ko)"
done
cp "$bins/edgeslotd" "$bins/edgeslot" "$root/bin/"
cp -r "$files/." "$root/files/"

cat > "$root/edgeslot-init" <<INIT
#!/bin/sh
export PATH=/bin:/sbin:/usr/bin:/usr/sbin
mount -t proc proc /proc; mount -t sysfs sys /sys
mount -t devtmpfs dev /dev 2>/dev/null; mkdir -p /dev/pts /dev/shm
mount -t devpts devpts /dev/pts; mount -t tmpfs shm /dev/shm; mount -t tmpfs tmp /tmp
ip link set lo up
for k in$mods; do insmod /mods/\$k.ko || echo "@@ insmod \$k FAIL"; done
i=0; while [ ! -e /sys/class/net/eth0 ] && [ \$i -lt 20 ]; do sleep 0.5; i=\$((i + 1)); done
ip link set eth0 up && ip addr add 10.0.2.15/24 dev eth0 && ip route add default via 10.0.2.2
echo "@@ kernel \$(uname -r) \$(uname -m) net \$(ip -o -4 addr show eth0 | sed 's/.*inet \([^ ]*\).*/\1/')"
chmod 755 /tmp
L=/tmp/lib; mkdir -p \$L/slots \$L/runtime /tmp/cache /tmp/state
edgeslotd install /files/runtime.slot --root \$L/runtime --trust /files/trusted >/dev/null || echo "@@ runtime install FAIL"
\$L/runtime/edgeslotd/current/edgeslotd run \$L/slots --state-dir /tmp/state --runtime-root \$L/runtime > /tmp/daemon.log 2>&1 &
d=\$!
edgeslot agent --repo $repo --channel $channel --every $every --want meter --report $report --device $device \
    --trust /files/trusted --cache /tmp/cache --root \$L/slots --runtime-root \$L/runtime > /tmp/agent.log 2>&1 &
a=\$!
echo "@@ started daemon=\$d agent=\$a"
tail -f /tmp/daemon.log | sed 's/^/@@ daemon: /' &
tail -f /tmp/agent.log | sed 's/^/@@ agent: /' &
while true; do
    sleep 5
    set -- \$(grep VmRSS /proc/\$a/status 2>/dev/null); r1=\$2
    set -- \$(grep VmRSS /proc/\$d/status 2>/dev/null); r2=\$2
    echo "@@ rss agent=\${r1:-0} edgeslotd=\${r2:-0}"
done
INIT
chmod +x "$root/edgeslot-init"
(cd "$root" && find . | cpio -o -H newc --quiet | xz -T0 --check=crc32 > "$root.cpio.xz")
trap 'rm -rf "$root" "$root.cpio.xz"' EXIT
"${qemu[@]}" -smp 1 -m "$mem" -nographic -no-reboot \
    -netdev user,id=n0 -device virtio-net-pci,netdev=n0 \
    -kernel "$work/kernel" -initrd "$root.cpio.xz" \
    -append "console=ttyAMA0 rdinit=/edgeslot-init panic=-1 quiet"
