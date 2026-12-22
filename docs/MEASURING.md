# How the numbers are measured

Tool: `edgeslot-bench` (crates/edgeslot-bench). It measures the real
`edgeslotd run` binary and real plugin processes; nothing is simulated in
process.

## What is measured

| Metric | How |
| --- | --- |
| Idle memory of the runtime | `edgeslotd run` + N idle plugins (`hello-plugin --idle`); RSS and PSS from `/proc/<pid>/smaps_rollup` 300 ms after all of them completed the handshake |
| Extra memory per plugin | slope of the runtime's RSS between N=1 and the largest N (KB per plugin), plus the average RSS/PSS of the plugin processes |
| Start time | from starting the daemon until every plugin's log says `ready` (handshake done) |
| Idle CPU | the daemon's utime+stime over a 2 s window |
| Binary size | `target/release/edgeslotd` (x86_64, glibc) and `target/aarch64-unknown-linux-musl/release/edgeslotd`; effect of the build settings: `scripts/size_matrix.sh` |
| Message latency | 1 KB records, publisher and subscriber in separate processes, 200 µs apart; the send time is in the record (CLOCK_MONOTONIC), the subscriber takes the difference; p50/p99/max |
| Throughput | the same pair without pauses; MB/s received and records lost |

Modes: `--quick` (N=1, 10; 2 000 / 200 000 messages; limits checked, part of
`scripts/check.sh`) and full (N=1, 10, 50; 20 000 / 2 000 000 messages).
`--out results/<date>-<name>.json` writes JSON.

Limits of `--quick` on x86: idle runtime RSS ≤ 5 MB, p99 ≤ 20 ms (cloud
machines are noisy), start with 10 plugins ≤ 2 s.

## Caveats

- x86 numbers belong to the development machine and are never given as
  board numbers.
- The x86 `target/release` binary links glibc dynamically, the binaries for
  boards are static musl: their RSS is not directly comparable.
- On a cloud VM the tail (max) of the latency is noisy; even p99 moves by
  ±30 % between runs.

## Gates

Two end-to-end checks also report numbers, on x86 and inside the ARM VMs:

- `gate-chain`: the Modbus → MQTT chain under the real daemon (values in
  order, broker and device faults, a killed reader), start to first record.
- `gate-update`: package → signature → install → rollback → runtime update;
  the runtime's RSS and the plugin outage during a runtime update.

`bash scripts/vm_run.sh <armv7|aarch64>` runs the test suite, both gates and
the quick bench in a qemu-system VM with a Debian 5.10 kernel. Its memory
use and kernel behaviour are that kernel's; its timings are emulated.

## On a board

`bash scripts/board_run.sh <name>` on the board itself, in a checkout:
`footprint`, `sandbox`, `docker-compare` or `soak` (see the script). No
board has been measured yet.

## Comparison with Docker

`scripts/docker_compare.py` runs the same three-stage workload (source →
filter → sink, the same static binary) as Edgeslot plugins and as three
alpine containers on Unix sockets, and compares memory (the runtime against
dockerd + containerd + shims, plus the workload), start to first record,
end-to-end latency p50/p99, disk, and the size of an update of one stage.
The result file records the machine, kernel and Docker version.

## Virtual field trial (`field-trial`)

Runs the Modbus → MQTT chain for hours with random faults and updates.

1. In process: a Modbus TCP device whose counter goes up every 100 ms and a
   test broker. Under the daemon, as signed slots: `meter` and `uplink`;
   the runtime is a slot too (`--runtime-root`), restarted when it exits.
2. Every `--every` seconds one random event: kill meter or uplink, a broker
   or device outage (20 s), a plugin update (good, or crashing: rolled
   back), a runtime update (good, broken: refused, or dying during its
   trial: rolled back). The expected outcome of each event is checked.
3. Data: a gap over 1 s between good counter records must fall into the
   window of an event that can lose data (a broker outage and a refused
   runtime cannot). Leaks: the daemon's median RSS and fd count in the last
   fifth of the samples against the first (RSS ≤ +256 KB, fds ≤ +2).
4. `bash scripts/vm_run.sh armv7 --mem 128 --trial 21600 --out results/<date>-<name>-trial.json`
   (emulated).

## Virtual board: real kernel drivers (`vm_devices.sh`)

`bash scripts/vm_devices.sh <armv7|aarch64> [--out f.json]` takes the device
path through real Debian 5.10 drivers in a qemu-system VM instead of the
in-memory fakes:

| Device | Machine | Driver | Check (plugin `devcheck`) |
| --- | --- | --- | --- |
| Serial | virt | 8250 (PCI 16550) | `modbus-sim rtu` on a host pty; the meter plugin makes 20 good reads, no bad frame |
| Serial | vexpress-a15 (armv7) | PL011 (second UART) | the same |
| GPIO | virt | gpio-pl061 (character device) | an output line is set 1/0/1 and read back |
| I2C | vexpress-a15 (armv7) | i2c-versatile + i2c-dev | the SiI9022 at 0x39 answers its id 0xb0; an empty address on the other bus answers NACK |

Results: `results/2026-12-04-qemu-system-armv7-vm-devices.json` and
`results/2026-12-04-qemu-system-aarch64-vm-devices.json` (emulated; board:
not measured). This tests the driver path, not timing. Landlock came with
5.13, so the 5.10 kernel lacks it and plugins run with a warning.
