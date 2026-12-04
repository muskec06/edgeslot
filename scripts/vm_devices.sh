#!/usr/bin/env bash
# Virtual board v2 (faz-4/02): device access through real kernel drivers in
# qemu-system VMs, instead of the in-memory fakes of the test suite.
#
#   serial  a 16550 UART on PCI (8250 driver) on `virt`, a second PL011 on
#           `vexpress-a15`; the host end is a pty where modbus-sim answers
#           Modbus RTU; the meter plugin (modbus-reader) polls it through the
#           descriptor the runtime opened (termios, raw, exclusive)
#   gpio    the PL061 controller of `virt` (gpio-pl061, character device)
#   i2c     the Versatile I2C controller of `vexpress-a15` (i2c-versatile +
#           i2c-dev modules) with qemu's SiI9022 at 0x39 (device id 0xb0);
#           an empty address on the other bus must not acknowledge
#
# The kernel and modules come from the Debian 11 kernel package (same build
# as the other VMs: 5.10.0-32). Timings are emulated; this checks driver
# paths, not board numbers.
#
# Usage: bash scripts/vm_devices.sh <armv7|aarch64> [--out file.json]
set -euo pipefail
cd "$(dirname "$0")/.."
arch="${1:?usage: vm_devices.sh <armv7|aarch64> [--out file]}"; shift
out=""
while [ $# -gt 0 ]; do
    case "$1" in
        --out) out="$2"; shift 2 ;;
        *) echo "vm_devices: unknown option $1" >&2; exit 2 ;;
    esac
done
deb=https://deb.debian.org/debian
case "$arch" in
    armv7)
        target=armv7-unknown-linux-musleabihf
        kpkg=$deb/pool/main/l/linux/linux-image-5.10.0-32-armmp_5.10.223-1_armhf.deb
        iurl=$deb/dists/bullseye/main/installer-armhf/current/images/netboot/initrd.gz
        machines="virt vexpress" ;;
    aarch64)
        target=aarch64-unknown-linux-musl
        kpkg=$deb/pool/main/l/linux-signed-arm64/linux-image-5.10.0-32-arm64_5.10.223-1_arm64.deb
        iurl=$deb/dists/bullseye/main/installer-arm64/current/images/netboot/debian-installer/arm64/initrd.gz
        machines="virt" ;;
    *) echo "vm_devices: unknown arch $arch" >&2; exit 2 ;;
esac

work="${TMPDIR:-/tmp}/edgeslot-vmdev-$arch"
mkdir -p "$work"
if [ ! -d "$work/kpkg/lib/modules" ]; then
    curl -sSfL -o "$work/kernel.deb" "$kpkg"
    rm -rf "$work/kpkg"; mkdir -p "$work/kpkg"
    dpkg-deb -x "$work/kernel.deb" "$work/kpkg"
    rm -f "$work/kernel.deb"
fi
kernel=$(ls "$work"/kpkg/boot/vmlinuz-*)
kver=$(basename "$kernel" | sed 's/^vmlinuz-//')
mods="$work/kpkg/lib/modules/$kver/kernel/drivers/i2c"
[ -s "$work/initrd.gz" ] || curl -sSfL -o "$work/initrd.gz" "$iurl"

echo "vm_devices: building $target and the host simulator" >&2
cargo build -q --release --target "$target" -p edgeslotd -p modbus-reader -p edgeslot-bench --bins
cargo build -q --release -p modbus-reader --bin modbus-sim
bins="$PWD/target/$target/release"
sim="$PWD/target/release/modbus-sim"

# Root file system: busybox and its libc from the installer initrd.
src="$work/initrd-root"
[ -x "$src/bin/busybox" ] || { mkdir -p "$src"; (cd "$src" && zcat "$work/initrd.gz" | cpio -id --quiet); }

summary="$work/summary.txt"
: >"$summary"
for m in $machines; do
    root="$work/root-$m"
    rm -rf "$root"; mkdir -p "$root"/{proc,sys,dev,tmp,lib,mods}
    (cd "$src" && { echo bin/busybox; find bin sbin usr/bin usr/sbin -type l -lname '*busybox'; } \
        | cpio -pdm --quiet "$root")
    cp -L "$src"/lib/ld-linux* "$root/lib/"
    libc=$(cd "$src" && find lib -name libc.so.6 | head -n 1)
    mkdir -p "$root/$(dirname "$libc")"; cp -L "$src/$libc" "$root/$libc"
    # kmod (insmod) is not a busybox applet in the installer initrd.
    cp "$src/bin/kmod" "$root/bin/"; ln -s /bin/kmod "$root/sbin/insmod"
    mkdir -p "$root$bins"
    cp "$bins/edgeslotd" "$bins/modbus-reader" "$bins/devcheck" "$root$bins/"
    case "$m" in
        virt)
            uart_find='dmesg | sed -n "s/.*\(ttyS[0-9]*\) at .* is a 16550.*/\1/p" | head -n 1'
            if [ "$arch" = armv7 ]; then
                qm=(qemu-system-arm -M virt,highmem=off -cpu cortex-a15)
            else
                qm=(qemu-system-aarch64 -M virt -cpu cortex-a53)
            fi
            qm+=(-chardev pty,id=s1 -device pci-serial,chardev=s1) ;;
        vexpress)
            cp "$mods/busses/i2c-versatile.ko" "$mods/i2c-dev.ko" "$root/mods/"
            uart_find='echo ttyAMA1'
            qm=(qemu-system-arm -M vexpress-a15 -dtb "$work/kpkg/usr/lib/linux-image-$kver/vexpress-v2p-ca15-tc1.dtb"
                -serial mon:stdio -chardev pty,id=s1 -serial chardev:s1) ;;
    esac
    # The plugins: meter polls the UART; devcheck instances check the
    # stats topic and the gpio / i2c devices of this machine.
    cat > "$root/edgeslot-init" <<INIT
#!/bin/sh
export PATH=/bin:/sbin:/usr/bin:/usr/sbin
mount -t proc proc /proc; mount -t sysfs sys /sys
mount -t devtmpfs dev /dev 2>/dev/null; mkdir -p /dev/pts /dev/shm
mount -t devpts devpts /dev/pts; mount -t tmpfs shm /dev/shm; mount -t tmpfs tmp /tmp
ip link set lo up 2>/dev/null || ifconfig lo 127.0.0.1 up
echo "@@ machine $m kernel \$(uname -r) \$(uname -m)"
for k in /mods/*.ko; do [ -e "\$k" ] && { insmod "\$k" && echo "@@ insmod \$(basename \$k) ok" || echo "@@ insmod \$(basename \$k) FAIL"; }; done
tty=\$($uart_find)
echo "@@ uart /dev/\$tty"
mkdir -p /tmp/slots/meter /tmp/slots/stats
cat > /tmp/slots/meter/slot.toml <<EOF
name = "meter"
version = "1"
exec = "$bins/modbus-reader"
args = ["--rtu", "/dev/\$tty", "--unit", "1", "--poll-ms", "200", "--topic", "meter/values",
        "--point", "voltage:input:4:u16:0.1"]
[needs]
serial = [{ path = "/dev/\$tty", baud = 9600 }]
[[publish]]
topic = "meter/values"
record_size = 24
[[publish]]
topic = "meter/values/stats"
record_size = 32
EOF
cat > /tmp/slots/stats/slot.toml <<EOF
name = "stats"
version = "1"
exec = "$bins/devcheck"
args = ["stats", "meter/values/stats", "20"]
[[subscribe]]
topic = "meter/values/stats"
record_size = 32
EOF
if [ $m = virt ] && [ -e /dev/gpiochip0 ]; then  # vexpress: gpiochip0 is not a free controller
    echo "@@ gpiochip0 \$(cat /sys/bus/gpio/devices/gpiochip0/../*/label 2>/dev/null | head -n 1) \$(ls /sys/class/gpio 2>/dev/null | tr '\n' ' ')"
    mkdir -p /tmp/slots/gpio
    cat > /tmp/slots/gpio/slot.toml <<EOF
name = "gpio"
version = "1"
exec = "$bins/devcheck"
args = ["gpio", "gpiochip0", "0"]
[needs]
gpio = [{ chip = "gpiochip0", lines = [0], direction = "output" }]
EOF
fi
for d in /sys/bus/i2c/devices/i2c-*; do
    [ -e "\$d" ] || continue
    n=\${d##*/i2c-}
    # The DVI bus of the motherboard (iofpga 0x1c160000) carries qemu's SiI9022.
    case "\$(readlink \$d)" in *1c160000.i2c*) want=0xb0 ;; *) want=nack ;; esac
    echo "@@ i2c-\$n \$(cat \$d/name) \$(readlink \$d | sed 's,.*/devices/,,') expect \$want"
    mkdir -p /tmp/slots/i2c\$n
    cat > /tmp/slots/i2c\$n/slot.toml <<EOF
name = "i2c\$n"
version = "1"
exec = "$bins/devcheck"
args = ["i2c", "\$n", "0x39", "0x1b", "\$want"]
[needs]
i2c = [{ bus = \$n, addresses = [0x39] }]
EOF
done
$bins/edgeslotd check /tmp/slots 2>&1 | tail -n 1 | sed 's/^/@@ check /'
$bins/edgeslotd run /tmp/slots --state-dir /tmp/st > /tmp/daemon.log 2>&1 &
d=\$!
n=0
while [ \$n -lt 120 ]; do
    want=0; got=0
    for s in /tmp/slots/*; do
        p=\${s##*/}; [ "\$p" = meter ] && continue
        want=\$((want + 1))
        grep -q '^devcheck ' /tmp/st/\$p/plugin.log 2>/dev/null && got=\$((got + 1))
    done
    [ \$got = \$want ] && break
    sleep 1; n=\$((n + 1))
done
for s in /tmp/slots/*; do
    p=\${s##*/}; [ "\$p" = meter ] && continue
    l=\$(grep '^devcheck ' /tmp/st/\$p/plugin.log 2>/dev/null | head -n 1)
    echo "@@ result \$p \${l:-devcheck none FAIL no result}"
done
kill \$d; sleep 1
grep -E 'Backoff|warning|error' /tmp/daemon.log | head -n 8 | sed 's/^/@@   /'
tail -n 5 /tmp/st/meter/plugin.log 2>/dev/null | sed 's/^/@@   meter: /'
echo "@@ done"
poweroff -f
INIT
    chmod +x "$root/edgeslot-init"
    (cd "$root" && find . | cpio -o -H newc --quiet | xz -T0 --check=crc32 > "$work/root-$m.cpio.xz")

    echo "vm_devices: booting $arch $m (emulated, slow)" >&2
    log="$work/console-$m.log"; qerr="$work/qemu-$m.err"
    timeout 1800 "${qm[@]}" -smp 1 -m 256 -nographic -no-reboot \
        -kernel "$kernel" -initrd "$work/root-$m.cpio.xz" \
        -append "console=ttyAMA0 rdinit=/edgeslot-init panic=-1 quiet" >"$log" 2>"$qerr" &
    q=$!
    pty=""
    for _ in $(seq 100); do
        pty=$(cat "$qerr" "$log" 2>/dev/null | sed -n 's/.*char device redirected to \(\/dev\/pts\/[0-9]*\) (label s1).*/\1/p' | head -n 1)
        [ -n "$pty" ] && break
        sleep 0.1
    done
    simpid=""
    if [ -n "$pty" ]; then
        stty -F "$pty" raw -echo 9600 2>"$work/stty-$m.err" || echo "vm_devices: stty: $(cat "$work/stty-$m.err")" >&2
        "$sim" rtu "$pty" 1 >"$work/sim-$m.log" 2>&1 &
        simpid=$!
    else
        echo "vm_devices: no pty from qemu ($qerr)" >&2
    fi
    wait "$q" || true
    [ -z "$simpid" ] || kill "$simpid" 2>/dev/null || true
    grep -a '^@@' "$log" | sed 's/^@@ //' | tr -d '\r' | tee -a "$summary"
done

if [ -n "$out" ]; then
    python3 - "$summary" "$out" "$arch" <<'PY'
import json, sys
lines = open(sys.argv[1]).read().splitlines()
res = {"bench": "vm-devices", "arch": sys.argv[3],
       "machine": "qemu-system (emulated, not a board); kernel Debian 11 5.10.0-32", "machines": {}}
cur = None
for l in lines:
    if l.startswith("machine "):
        cur = res["machines"].setdefault(l.split()[1], {"results": {}, "notes": [], "kernel": l})
    elif cur is None:
        continue
    elif l.startswith("result "):
        _, plugin, rest = l.split(" ", 2)
        cur["results"][plugin] = rest
    elif l.startswith("done"):
        cur["finished"] = True
    else:
        cur["notes"].append(l.strip())
res["passed"] = bool(res["machines"]) and all(
    m.get("finished") and m["results"] and all(" PASS " in r for r in m["results"].values())
    for m in res["machines"].values())
open(sys.argv[2], "w").write(json.dumps(res, indent=1) + "\n")
print("vm_devices:", "PASS" if res["passed"] else "FAIL")
PY
fi
