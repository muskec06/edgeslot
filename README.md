# Edgeslot

A small plugin runtime for Linux single-board computers and industrial gateways.
Each plugin runs natively in its own process, gets only the hardware it declared
(serial, I2C, GPIO) and talks to other plugins over shared memory.

Status: early proof of concept, nothing usable yet. See `docs/PROJECT.md`
(Turkish) for the plan.

## Build

```sh
bash scripts/setup.sh   # Rust targets for ARM, qemu-user if possible
bash scripts/check.sh   # fmt, clippy, tests, 4-arch builds, qemu and i686 test runs
```

Edgeslot is not tied to small boards: the runtime is one static (musl)
binary for aarch64, armv7, x86_64 and i686, linked with `rust-lld`, so no C
cross toolchain is required. A plugin may use another ABI than the runtime
(an i386 plugin under an x86_64 runtime, arm under aarch64); the seccomp
filter has a section per ABI.

```sh
cargo build --release -p edgeslotd --target aarch64-unknown-linux-musl
bash scripts/vm_run.sh armv7   # tests + bench in a qemu-system VM (5.10 kernel, 512 MB)
```

## Layout

- `crates/edgeslotd` – runtime daemon (single static binary)
- `crates/edgeslot-proto` – wire protocol types
- `crates/edgeslot-sdk` – optional Rust SDK for plugins
- `crates/edgeslot-bench` – footprint and latency benchmarks
- `plugins/modbus-reader` – read-only Modbus RTU/TCP poller
- `plugins/mqtt-bridge` – forwards topics to MQTT, spools to disk while offline
- `examples/` – example plugins (`examples/modbus-mqtt`: meter → MQTT)

## Packages

A `.slot` file carries one plugin for every architecture (a plain tar with
`SHA256SUMS` and an Ed25519 signature, see [docs/PACKAGE.md](docs/PACKAGE.md)):

```sh
edgeslotd keygen release                       # release.key + release.pub
edgeslotd pack meter/ -o meter.slot --sign release.key --bin arm/meter --bin x86/meter
edgeslotd unpack meter.slot plugins/meter      # needs release.pub in /etc/edgeslot/trusted
edgeslotd install meter.slot                   # versioned, crash-safe: slots/meter/current -> 1.2.0
```

## Install

From a release folder or URL (`scripts/release.sh` output):

```sh
sh install.sh --from <dist folder or URL> --key release.pub [--with-examples]
sh install.sh --uninstall [--purge]
```

It picks the machine's architecture, checks the binary against
`SHA256SUMS`, trusts the release key, installs the runtime as a signed slot
under `/var/lib/edgeslot/runtime` (so it can update itself) and sets up a
systemd or OpenRC service (otherwise it prints the command to run).
Plugins go to `/var/lib/edgeslot/slots`. `--prefix <dir>` installs into
another root without touching services. POSIX sh, works with busybox.

## Releases

`bash scripts/release.sh --key release.key` builds everything a release
ships into `dist/`: static `edgeslotd` for aarch64, armv7, x86_64 and i686,
the runtime as a signed `edgeslotd-<version>.slot`, the Modbus → MQTT
example plugins as signed `.slot` files, `modbus-sim` for trying them,
`SHA256SUMS` and `THIRD_PARTY.md`. Builds are reproducible on one machine
(`--repro` builds twice and compares); paths are remapped so other machines
can match.

## Isolation

Every plugin gets, where the kernel allows it (`edgeslotd features` shows
what yours does):

- only the devices, topics and TCP peers its `slot.toml` declares, handed
  over as file descriptors;
- Landlock: system directories read-only, its work dir writable, extra
  paths only via `needs.read` / `needs.write`;
- seccomp: mounts, namespaces, module loading, ptrace, bpf, io_uring and
  clock changes refused; no IPv4/IPv6 sockets unless `net = "open"`;
- as root: its own user (`nobody`), a private `/dev` and an empty network
  namespace;
- `oom_score_adj` 500 (the runtime asks for -500): when the whole machine
  runs out of memory the kernel kills a plugin, which is restarted, not the
  runtime.

Missing kernel features are reported as warnings; `strict = true` in a
manifest refuses to start the plugin instead.

## Measurements (x86 development machine, not a board)

`cargo run -p edgeslot-bench --release` on a 4 vCPU cloud VM (Xeon 2.1 GHz, Linux 6.18),
2026-12-03. Raw data: `results/2026-12-03-x86-faz0.json`; method: `docs/OLCUM.md`.
Board numbers are not measured yet; these must not be read as board numbers.

| Idle plugins | Daemon RSS | Daemon PSS | Plugin RSS (avg) | Boot until all connected |
| --- | --- | --- | --- | --- |
| 1 | 2.6 MB | 1.1 MB | 1.9 MB | 5 ms |
| 10 | 3.0 MB | 1.3 MB | 2.0 MB | 12 ms |
| 50 | 4.1 MB | 2.4 MB | 2.0 MB | 116 ms |

- The daemon grows by about 32 KB RSS per plugin; idle CPU stays below 1 %.
- Bus, 1 KB records between processes: p50 38 µs, p99 143 µs; about 1.7 GB/s when the
  publisher runs flat out (a slow subscriber skips records and counts them).
- The x86 binary is dynamically linked against glibc; the ARM binaries are static (musl).

Binary size of `edgeslotd` for aarch64 under different release settings:

| Release settings (aarch64, musl) | Bytes |
| --- | --- |
| workspace profile (opt-level=s, lto, codegen-units=1, panic=abort, strip) | 699600 |
| without strip | 3484208 |
| without LTO | 826272 |
| panic=unwind | 751848 |
| opt-level=3 | 777360 |
| cargo defaults (opt 3, no lto, 16 cgu, unwind, no strip) | 5656616 |

## Edgeslot vs Docker (x86 development machine, not a board)

Same three-stage workload (source → filter → sink, 16-byte records at
1 kHz), same static binary; Docker 29 with three alpine containers on Unix
sockets. `sudo python3 scripts/docker_compare.py`; board: not measured yet.

| | Edgeslot | Docker |
| --- | ---: | ---: |
| Memory, everything running (RSS) | 2.3 MB | 200 MB (daemons alone 168 MB) |
| Start to first record | 8 ms | 473 ms |
| Latency p50 / p99 | 110 / 357 µs | 129 / 430 µs |
| Disk (runtime + workload) | 1.3 MB | 235 MB (engine 222 MB + image 13 MB) |
| Update of one stage | 0.45 MB | 0.45 MB layer (base cached) |

Latency is close: both paths are a few context switches. The gap is in
memory, start-up and disk, which is what matters on a 512 MB board.

## License

Apache-2.0
