#!/usr/bin/env bash
# Runs the cross-built test suite, `edgeslotd features` and the quick bench
# inside a full-system qemu VM with a real Debian ARM kernel and little RAM:
# the closest thing to a board without one. Timings are emulated (not
# board numbers); memory use and kernel behaviour are those of that kernel.
#
# Also runs the chain and update gates (gate-chain, gate-update) inside the VM.
# With --trial SECONDS it runs only the field trial (field-trial)
# for that long, an event every --every seconds (default 240). With --gate3
# it runs only the install gate (scripts/gate_install.sh on this architecture's
# release files); the full run includes it too.
#
# Usage: bash scripts/vm_run.sh <armv7|aarch64> [--mem 512] [--out file.json]
#                               [--trial SECONDS [--every S] | --gate3]
#   armv7:   Debian 11 armmp kernel 5.10 (what BeagleBone images ship), cortex-a15
#   aarch64: Debian 11 arm64 kernel 5.10, cortex-a53
# Needs: qemu-system-arm / qemu-system-aarch64, cpio, curl, python3.
set -euo pipefail
cd "$(dirname "$0")/.."
arch="${1:?usage: vm_run.sh <armv7|aarch64> [--mem MB] [--out file]}"; shift
mem=512; out=""; trial=""; every=240; gate3=""
while [ $# -gt 0 ]; do
    case "$1" in
        --mem) mem="$2"; shift 2 ;;
        --out) out="$2"; shift 2 ;;
        --trial) trial="$2"; shift 2 ;;
        --every) every="$2"; shift 2 ;;
        --gate3) gate3=1; shift ;;
        *) echo "vm_run: unknown option $1" >&2; exit 2 ;;
    esac
done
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
    *) echo "vm_run: unknown arch $arch" >&2; exit 2 ;;
esac

work="${TMPDIR:-/tmp}/edgeslot-vm-$arch"
mkdir -p "$work"
[ -s "$work/kernel" ] || curl -sSfL -o "$work/kernel" "$kurl"
[ -s "$work/initrd.gz" ] || curl -sSfL -o "$work/initrd.gz" "$iurl"

echo "vm_run: building $target (release, tests)" >&2
cargo build -q --release --target "$target" --workspace --bins
tests=""
[ -n "$trial$gate3" ] || tests=$(cargo test -q --release --no-run --workspace --target "$target" --message-format json 2>/dev/null \
    | python3 -c 'import sys, json
for l in sys.stdin:
    m = json.loads(l)
    if m.get("reason") == "compiler-artifact" and m.get("executable") and m["profile"]["test"]:
        print(m["executable"])')

# Root file system: busybox and its libc from the installer initrd, nothing
# else (the initramfs lives in RAM; low-memory VMs must be able to hold it).
src="$work/initrd-root"
[ -x "$src/bin/busybox" ] || { mkdir -p "$src"; (cd "$src" && zcat "$work/initrd.gz" | cpio -id --quiet); }
root="$work/root"
rm -rf "$root"; mkdir -p "$root"/{proc,sys,dev,tmp,lib,run,etc,var/log}
# The [[mount]] tests put paths under /etc, /run and /var/log.
printf 'root:x:0:0::/:/bin/sh\nnobody:x:65534:65534::/:/bin/false\n' >"$root/etc/passwd"
(cd "$src" && { echo bin/busybox; find bin sbin usr/bin usr/sbin -type l -lname '*busybox'; } \
    | cpio -pdm --quiet "$root")
cp -L "$src"/lib/ld-linux* "$root/lib/"
libc=$(cd "$src" && find lib -name libc.so.6 | head -n 1)
mkdir -p "$root/$(dirname "$libc")"; cp -L "$src/$libc" "$root/$libc"
bins="$PWD/target/$target/release"
# Tests find helper binaries by their absolute build path.
mkdir -p "$root$bins" "$root/tests"
# ... and fixtures by their source path.
for d in crates/edgeslotd/tests/fixtures examples/slots examples/modbus-mqtt; do
    mkdir -p "$root$PWD/$d"; cp -r "$d/." "$root$PWD/$d/"
done
find "$bins" -maxdepth 1 -type f -perm -u+x -exec cp {} "$root$bins/" \;
for t in $tests; do cp "$t" "$root/tests/"; done
if [ -z "$trial" ]; then
# A .slot package with every edgeslotd build at hand: the VM's runtime
# must pick its own architecture when unpacking it.
mkdir -p "$root/pkg" "$work/pkgsrc"
printf 'name = "es"\nversion = "1"\nexec = "edgeslotd"\n' > "$work/pkgsrc/slot.toml"
pbins=()
for t in aarch64-unknown-linux-musl armv7-unknown-linux-musleabihf x86_64-unknown-linux-musl i686-unknown-linux-musl; do
    [ -x "target/$t/release/edgeslotd" ] && pbins+=(--bin "target/$t/release/edgeslotd")
done
cargo run -q -p edgeslotd --bin edgeslotd -- pack "$work/pkgsrc" -o "$root/pkg/es.slot" "${pbins[@]}" >/dev/null
# Release files for this architecture and the installer, tested in the VM
# from a scratch root.
rm -rf "$work/relkey"; mkdir -p "$work/relkey" "$root/scripts"
cargo run -q -p edgeslotd --bin edgeslotd -- keygen "$work/relkey/vm" >/dev/null
bash scripts/release.sh --key "$work/relkey/vm.key" --out "$root/dist" --targets "$target" >/dev/null
cp scripts/install.sh scripts/test_install_sh.sh scripts/gate_install.sh "$root/scripts/"
mkdir -p "$root/relkey"; cp "$work/relkey/vm.key" "$root/relkey/"
fi
if [ -n "$gate3" ]; then
cat > "$root/edgeslot-init" <<INIT
#!/bin/sh
export PATH=/bin:/sbin:/usr/bin:/usr/sbin
mount -t proc proc /proc; mount -t sysfs sys /sys
mount -t devtmpfs dev /dev 2>/dev/null; mkdir -p /dev/pts /dev/shm
mount -t devpts devpts /dev/pts; mount -t tmpfs shm /dev/shm; mount -t tmpfs tmp /tmp
ip link set lo up 2>/dev/null || ifconfig lo 127.0.0.1 up
mount -t cgroup2 none /sys/fs/cgroup 2>/dev/null && echo "+memory +cpu" > /sys/fs/cgroup/cgroup.subtree_control 2>/dev/null
echo "@@ kernel \$(uname -r) \$(uname -m)"
grep -E "MemTotal|MemAvailable" /proc/meminfo | sed 's/^/@@ /'
sh /scripts/gate_install.sh /dist /relkey/vm.key /scripts/install.sh > /tmp/g3 2>&1; echo "@@ gate3 exit=\$?"
grep '^gate3 ' /tmp/g3 | sed 's/^/@@ gate3sum /'
grep -E '^(PASS|FAIL|log: )' /tmp/g3 | sed 's/^/@@   /'
echo "@@ done"
poweroff -f
INIT
elif [ -n "$trial" ]; then
cat > "$root/edgeslot-init" <<INIT
#!/bin/sh
export PATH=/bin:/sbin:/usr/bin:/usr/sbin
mount -t proc proc /proc; mount -t sysfs sys /sys
mount -t devtmpfs dev /dev 2>/dev/null; mkdir -p /dev/pts /dev/shm
mount -t devpts devpts /dev/pts; mount -t tmpfs shm /dev/shm; mount -t tmpfs tmp /tmp
ip link set lo up 2>/dev/null || ifconfig lo 127.0.0.1 up
mount -t cgroup2 none /sys/fs/cgroup 2>/dev/null && echo "+memory +cpu" > /sys/fs/cgroup/cgroup.subtree_control 2>/dev/null
echo "@@ kernel \$(uname -r) \$(uname -m)"
grep -E "MemTotal|MemAvailable" /proc/meminfo | sed 's/^/@@ /'
cd /tmp && $bins/field-trial --seconds $trial --every $every --bin-dir $bins > /tmp/trial; echo "@@ trial exit=\$?"
grep '^{' /tmp/trial | sed 's/^/@@ trialjson /'
dmesg | grep -E 'Killed process' | sed 's/.*Killed process/@@ oomkill/' | cut -c1-80
echo "@@ done"
poweroff -f
INIT
else
cat > "$root/edgeslot-init" <<INIT
#!/bin/sh
export PATH=/bin:/sbin:/usr/bin:/usr/sbin
# Tests that exhaust the machine's memory run only here.
export EDGESLOT_OOM_TEST=1
mount -t proc proc /proc; mount -t sysfs sys /sys
mount -t devtmpfs dev /dev 2>/dev/null; mkdir -p /dev/pts /dev/shm
mount -t devpts devpts /dev/pts; mount -t tmpfs shm /dev/shm; mount -t tmpfs tmp /tmp
ip link set lo up 2>/dev/null || ifconfig lo 127.0.0.1 up
mount -t cgroup2 none /sys/fs/cgroup 2>/dev/null && echo "+memory +cpu" > /sys/fs/cgroup/cgroup.subtree_control 2>/dev/null
echo "@@ kernel \$(uname -r) \$(uname -m)"
echo "@@ features \$($bins/edgeslotd features)"
grep -E "MemTotal|MemAvailable" /proc/meminfo | sed 's/^/@@ /'
echo "@@ unpack \$($bins/edgeslotd unpack /pkg/es.slot /tmp/unpacked --allow-unsigned 2>&1)"
sh /scripts/test_install_sh.sh /dist /scripts/install.sh > /tmp/ish 2>&1; echo "@@ installsh exit=\$?"
grep -E '^(PASS|FAIL|log: )' /tmp/ish | sed 's/^/@@   /'
sh /scripts/gate_install.sh /dist /relkey/vm.key /scripts/install.sh > /tmp/g3 2>&1; echo "@@ gate3 exit=\$?"
grep '^gate3 ' /tmp/g3 | sed 's/^/@@ gate3sum /'
grep -E '^(PASS|FAIL|log: )' /tmp/g3 | sed 's/^/@@   /'
for t in /tests/*; do
    # Needs GNU tar or python3, which this root file system does not have;
    # check.sh runs them for armv7 under qemu-user.
    skip=""
    case "\$(basename \$t)" in
        import-*) echo "@@ notrun \$(basename \$t) (needs GNU tar)"; rm -f \$t; continue ;;
        oci-*) skip="--skip image_pulls_wait_out_429_and_reuse_cached_blobs" ;;
        devices-*) skip="--skip an_engine_socket_in_a_closed_folder_is_reachable" ;;
    esac
    [ -z "\$skip" ] || echo "@@ notrun \$(basename \$t) \$skip"
    \$t -q --test-threads=1 \$skip > /tmp/out 2>&1; rc=\$?
    echo "@@ test \$(basename \$t) exit=\$rc \$(grep -E '^test result' /tmp/out | tail -n 1)"
    [ \$rc = 0 ] || sed -n '/panicked/,+8p' /tmp/out | head -n 24 | sed 's/^/@@   /'
    grep -h SKIP /tmp/out | sort -u | sed 's/^/@@   /'
    grep -h MEASURE /tmp/out | sed 's/^/@@   /'
    rm -f \$t  # the initramfs lives in RAM
done
dmesg | grep -E 'Killed process' | sed 's/.*Killed process/@@ oomkill/' | cut -c1-80
cd /tmp && $bins/gate-chain > /tmp/gate 2>/tmp/gate.log; echo "@@ gate exit=\$?"
grep '^{' /tmp/gate | sed 's/^/@@ gatejson /'
grep -E '^(PASS|FAIL)' /tmp/gate.log | sed 's/^/@@   /'
cd /tmp && $bins/gate-update --rounds 20 > /tmp/gate2 2>/tmp/gate2.log; echo "@@ gate2 exit=\$?"
grep '^{' /tmp/gate2 | sed 's/^/@@ gate2json /'
grep -E '^(PASS|FAIL)' /tmp/gate2.log | sed 's/^/@@   /'
cd /tmp && $bins/edgeslot-bench --quick > /tmp/bench 2>&1; echo "@@ bench exit=\$?"
grep '^{' /tmp/bench | sed 's/^/@@ benchjson /'
echo "@@ done"
poweroff -f
INIT
fi
chmod +x "$root/edgeslot-init"
(cd "$root" && find . | cpio -o -H newc --quiet | xz -T0 --check=crc32 > "$work/edgeslot.cpio.gz")  # xz: smaller, so low-RAM VMs can unpack it

echo "vm_run: booting $arch VM with $mem MB (emulated, slow)" >&2
log="$work/console.log"
timeout $((3600 + ${trial:-0})) "${qemu[@]}" -smp 1 -m "$mem" -nographic -no-reboot \
    -kernel "$work/kernel" -initrd "$work/edgeslot.cpio.gz" \
    -append "console=ttyAMA0 rdinit=/edgeslot-init panic=-1 quiet" > "$log" 2>&1 || true
grep -a '^@@' "$log" | sed 's/^@@ //' | tr -d '\r' > "$work/summary.txt"
cat "$work/summary.txt"
grep -q '^done' "$work/summary.txt" || { echo "vm_run: VM did not finish (see $log)" >&2; exit 1; }
if [ -n "$out" ]; then
    python3 - "$work/summary.txt" "$out" "$arch" "$mem" <<'PY'
import json, sys
lines = open(sys.argv[1]).read().splitlines()
res = {"bench": "vm", "machine": f"qemu-system ({sys.argv[3]}, {sys.argv[4]} MB, emulated, not a board)",
       "tests": [], "notes": []}
for l in lines:
    if l.startswith("kernel "): res["kernel"] = l.split(" ", 1)[1]
    elif l.startswith("features "): res["features"] = json.loads(l.split(" ", 1)[1])
    elif l.startswith("benchjson "): res["quick_bench"] = json.loads(l.split(" ", 1)[1])
    elif l.startswith("gatejson "): res["gate"] = json.loads(l.split(" ", 1)[1])
    elif l.startswith("gate exit="): res["gate_exit"] = int(l.split("=")[1])
    elif l.startswith("gate2json "): res["gate2"] = json.loads(l.split(" ", 1)[1])
    elif l.startswith("gate2 exit="): res["gate2_exit"] = int(l.split("=")[1])
    elif l.startswith("trialjson "): res["trial"] = json.loads(l.split(" ", 1)[1])
    elif l.startswith("trial exit="): res["trial_exit"] = int(l.split("=")[1])
    elif l.startswith("ev ") or l.startswith("hour "): res.setdefault("trial_log", []).append(l)
    elif l.startswith("unpack "): res["unpack"] = l[7:]
    elif l.startswith("gate3 exit="): res["gate3_exit"] = int(l.split("=")[1])
    elif l.startswith("gate3sum "): res["gate3"] = dict(kv.split("=", 1) for kv in l.split()[1:] if "=" in kv)
    elif l.startswith("installsh exit="): res["installsh_exit"] = int(l.split("=")[1])
    elif l.startswith("test "): res["tests"].append(l[5:])
    elif l.startswith("notrun "): res.setdefault("not_run", []).append(l[7:])
    elif l.startswith("bench exit="): res["bench_exit"] = int(l.split("=")[1])
    elif l.startswith("  "): res["notes"].append(l.strip())
    elif l.startswith("oomkill"): res.setdefault("oom_kills", []).append(l[8:])
    elif l.startswith("MemTotal"): res["mem_total_kb"] = int(l.split()[1])
open(sys.argv[2], "w").write(json.dumps(res) + "\n")
PY
fi
# "exit=N" lines: tests, gates, install.sh, bench, trial.
if grep -E 'exit=[1-9]' "$work/summary.txt" >&2; then
    echo "vm_run: FAILED on $arch" >&2
    exit 1
fi
