# Edgeslot

A small plugin runtime for Linux single-board computers and industrial
gateways. Each plugin is an ordinary executable in its own process, gets
only the hardware it declared (serial, I2C, GPIO, TCP peers) and talks to
other plugins over shared memory without copies. The runtime is one static
binary (1.0 to 1.2 MB) for aarch64, armv7, x86_64 and i686.

**Status:** 0.1.0 prepared, not yet published. Tested on x86_64 and i686 machines and in
emulated ARM virtual machines (qemu). It has not run on a real board yet;
see [Measurements](#measurements).

## What it is, and what it is not

It is:

- a supervisor for native plugins on small Linux machines: start, restart
  the one that crashed, limit memory and CPU, stop cleanly;
- a permission model where a plugin's `slot.toml` lists the devices, topics
  and hosts it may use, and the runtime hands over only those, as open file
  descriptors;
- a zero-copy publish/subscribe bus between plugins (shared-memory rings);
- signed `.slot` packages with crash-safe install, health checks, automatic
  rollback and runtime self-update.

It is not:

- a container engine: no images, layers or registries; plugins share the
  host's libraries and kernel (they are sandboxed, not virtualised);
- a cluster scheduler: plugins do not move between machines (each device
  pulls its own packages and configuration);
- tied to a vendor: protocol support (Modbus, MQTT) lives in separate
  plugins, not in the runtime.

## Quick start

Needs Linux, Rust (stable) and Python 3.9 or newer. Build the runtime:

```sh
git clone https://github.com/muskec06/edgeslot && cd edgeslot
cargo build --release -p edgeslotd
export PATH="$PWD/target/release:$PATH"
```

Two plugins, written in Python with the one-file SDK: `counter` publishes
the numbers 0, 1, 2, ... on topic `nums`; `total` reads 100 of them and
prints a summary. A plugin is a folder with an executable and a `slot.toml`:

<!-- doc-check expect=^summary py n=100 .* gaps=0 lost=0$ -->
```sh
mkdir -p demo/counter demo/total
for p in counter total; do cp sdk/python/edgeslot.py examples/python/counter.py demo/$p/; done
cat > demo/counter/slot.toml <<'EOF'
name = "counter"
version = "0.1.0"
exec = "counter.py"
args = ["pub", "nums", "10000"]   # publish every 10 ms

[[publish]]
topic = "nums"
record_size = 8
EOF
cat > demo/total/slot.toml <<'EOF'
name = "total"
version = "0.1.0"
exec = "counter.py"
args = ["sub", "nums", "100"]     # read 100 numbers, print a summary

[[subscribe]]
topic = "nums"
record_size = 8
EOF
edgeslotd check demo              # validates both manifests
edgeslotd run demo --state-dir state &
sleep 5
cat state/total/plugin.log        # summary py n=100 first=... gaps=0 lost=0
kill %1                           # stops the runtime and both plugins
```

Next: [docs/PLUGINS.md](docs/PLUGINS.md) (plugins in Rust, C and Python),
[docs/MANIFEST.md](docs/MANIFEST.md) (every `slot.toml` field),
[docs/PACKAGE.md](docs/PACKAGE.md) (packages, install, update) and
[docs/PROTOCOL.md](docs/PROTOCOL.md) (the wire protocol, for other
languages). A real-world example: `examples/modbus-mqtt` (Modbus meter →
MQTT broker, with `modbus-sim` as the meter).

## How it works

```
             slot.toml (what each plugin may use)
                        │
                ┌───────▼────────┐  opens /dev/ttyS1, /dev/i2c-2, gpiochip0,
                │   edgeslotd    │  TCP peers; starts, watches, restarts,
                │ (one process)  │  installs, rolls back
                └─┬──────┬─────┬─┘
     Unix socket  │      │     │  fds passed with SCM_RIGHTS
   (control, fds) │      │     │
          ┌───────▼┐ ┌───▼────┐ ┌▼───────┐
          │ meter  │ │ filter │ │ uplink │   each: own process, own user,
          │ (Rust) │ │  (C)   │ │(Python)│   Landlock + seccomp, cgroup
          └───┬────┘ └─▲───┬──┘ └▲───────┘
              │ ring   │   │ ring│          shared-memory rings (memfd):
              └────────┘   └─────┘          no copies between plugins
```

The runtime opens every device and socket itself and passes the file
descriptor to the plugin; a plugin cannot see `/dev` or open what its
manifest does not list. A crash restarts only that plugin.

## Build and test

```sh
bash scripts/setup.sh   # Rust targets for ARM, qemu-user if possible
bash scripts/check.sh   # fmt, clippy, tests, 4-arch builds, ARM and i686 runs, docs
bash scripts/vm_run.sh armv7   # tests + benchmarks in a qemu-system ARM VM
```

The runtime is linked with `rust-lld` against musl, so no C cross
toolchain is needed. A plugin may use another ABI than the runtime (an
i386 plugin under an x86_64 runtime, arm under aarch64).

Layout: `crates/edgeslotd` (runtime), `crates/edgeslot-proto` (wire
types), `crates/edgeslot-sdk` (Rust SDK), `sdk/c`, `sdk/python`,
`crates/edgeslot-bench` (benchmarks and phase gates),
`plugins/modbus-reader`, `plugins/mqtt-bridge`, `examples/`.

## Packages

A `.slot` file carries one plugin for every architecture (a plain tar with
`SHA256SUMS` and an Ed25519 signature, see [docs/PACKAGE.md](docs/PACKAGE.md)):

```sh
edgeslotd keygen release                       # release.key + release.pub
edgeslotd pack meter/ -o meter.slot --sign release.key --bin arm/meter --bin x86/meter
edgeslotd unpack meter.slot plugins/meter      # needs release.pub in /etc/edgeslot/trusted
edgeslotd install meter.slot                   # versioned, crash-safe: slots/meter/current -> 1.2.0
```

Packages can be published to a repository (a folder with a signed index,
served by any HTTP server) and installed by name with the separate
`edgeslot` tool, which does all network work so the runtime stays
network-free; see [docs/REPO.md](docs/REPO.md):

```sh
edgeslot repo add repo/ meter.slot --sign release.key
edgeslot install meter --repo http://repo.example/edge/
```

Which Docker images could become packages is measured in
[docs/DOCKER.md](docs/DOCKER.md): 20 of 26 common edge images run a static,
musl or glibc program, and `edgeslot import <image> -o x.slot --sign k.key`
turns such an image into a signed package; 11 of those 20 then run with
no further option, the rest need a port, config or data path given
(the causes are listed there). Images that need their runtime
(Node.js, JVM) run in podman under a small supervising plugin
(`--container`).

## Install

**No release is published yet, so the address below answers 404 until the
first one.** Until then build a release folder with your own key
([Releases](#releases)) and pass it to `install.sh --from`.

On a fresh Debian or Raspberry Pi OS machine, from a published release
(the installer and the release key come from the same folder; compare the
key's fingerprint with the one in the release notes):

<!-- vm-check install -->
```sh
RELEASE=https://github.com/muskec06/edgeslot/releases/download/v0.1.0
curl -fsSLO "$RELEASE/install.sh"
curl -fsSLO "$RELEASE/edgeslot-release.pub"
sudo sh install.sh --from "$RELEASE" --key edgeslot-release.pub --with-examples
```

`--with-examples` adds the two plugins of the quick start (`meter` polls a
Modbus TCP meter at 127.0.0.1:1502, `uplink` forwards its readings to an
MQTT broker at 127.0.0.1:1883) and the `modbus-sim` meter simulator. To
see readings arrive:

<!-- vm-check example -->
```sh
sudo apt-get install -y mosquitto mosquitto-clients
modbus-sim tcp 127.0.0.1:1502 &
mosquitto_sub -t edgeslot/meter -C 3
```

All options, from a release folder or URL (`scripts/release.sh` output):

```sh
sh install.sh --from <dist folder or URL> --key release.pub [--with-examples]
sh install.sh --from <dist> --repo http://repo.example/edge/ --want meter [--channel canary]
sh install.sh --from <dist> --engine-group   # podman socket for container plugins (group edgeslot-engine)
sh install.sh --uninstall [--purge]
```

It picks the machine's architecture, checks the binary against
`SHA256SUMS`, trusts the release key, installs the runtime as a signed slot
under `/var/lib/edgeslot/runtime` (so it can update itself) and sets up a
systemd or OpenRC service (otherwise it prints the command to run).
Plugins go to `/var/lib/edgeslot/slots`. `--prefix <dir>` installs into
another root without touching services. POSIX sh, works with busybox.
The `edgeslot` repository tool goes to `/usr/local/bin`; with `--repo` the
installer runs one update round (installs the `--want` packages) and sets
up the update agent as a second service (`edgeslot-agent`), which keeps
the packages and the runtime on the newest version of the channel
([docs/REPO.md](docs/REPO.md#pull-updates)). Both services were checked
under a real init in VMs (Debian 12 with systemd, Alpine 3.20 with OpenRC):
running after a reboot, restarted after a crash, removed by `--uninstall
--purge` (`scripts/vm_init.py`).

## Fleet management

A device joins a fleet server with the `edgeslot agent`: it enrolls once
with a token, reports health in signed heartbeats and only ever pulls
signed packages and signed configuration; the server cannot make it run
anything the device's trust keys did not sign. `install.sh --fleet` sets a
device up in one command. The device side (agent, installer, protocol) is
open source and documented in [docs/FLEET.md](docs/FLEET.md).

The fleet server itself (`edgeslot-fleet`: web panel, staged rollouts,
sites, configuration sets, alerts, audit trail, reports, single sign-on)
is a separate commercial product and is not part of this repository.

## Releases

`bash scripts/release.sh --key release.key` builds everything a release
ships into `dist/`: static `edgeslotd` and `edgeslot` for aarch64, armv7, x86_64 and i686,
the runtime as a signed `edgeslotd-<version>.slot`, the Modbus → MQTT
example plugins as signed `.slot` files, `modbus-sim` for trying them,
`SHA256SUMS` and `THIRD_PARTY.md`. Builds are reproducible on one machine
(`--repro` builds twice and compares, and fails on a difference); paths are
remapped so other machines can match.

CI builds the same files: the `release` workflow (started by hand or by a
`v*` tag) runs `bash scripts/release_ci.sh`, which runs `release.sh --repro`
for the four architectures, opens every slot with the public key alone,
checks `SHA256SUMS` and uploads the folder as the `edgeslot-dist` artifact.
It creates no GitHub Release; publishing is a separate, manual step. The
signing key comes from the `EDGESLOT_RELEASE_KEY` secret (the `.key` file's
text) and the `EDGESLOT_RELEASE_PUB` variable (the `.pub` file's text);
without them the run signs with a throwaway key and the folder carries
`UNSIGNED.txt`. A tag must equal `v` + the workspace version. To hand the
release key over to a new one, both keys sign for a while and the
repository's key list moves the devices to the new key
([docs/SECURITY.md](docs/SECURITY.md#release-keys)).

Release steps:

1. Set `version` in `Cargo.toml` (`[workspace.package]`) and the heading in
   `CHANGELOG.md`; `bash scripts/check.sh` ends with "check: OK".
2. `bash scripts/release_ci.sh --key release.key` by hand, or push the
   `v<version>` tag and take the workflow's artifact.
3. Publish `dist/` (a GitHub Release or your own server) and the `.pub`
   devices trust.

## Isolation

Every plugin gets, where the kernel allows it (`edgeslotd features` shows
what yours does):

- only the devices, topics and TCP peers its `slot.toml` declares, handed
  over as file descriptors;
- Landlock: system directories read-only, its work dir writable, extra
  paths only via `needs.read` / `needs.write`;
- seccomp: mounts, namespaces, module loading, ptrace, bpf, io_uring and
  clock changes refused; no IPv4/IPv6 sockets unless `net = "open"`;
- as root: a user and group of its own (one per plugin, from 262144 up),
  a private `/dev` and an empty network namespace;
- `oom_score_adj` 500 (the runtime asks for -500): when the whole machine
  runs out of memory the kernel kills a plugin, which is restarted, not the
  runtime.

Missing kernel features are reported as warnings; `strict = true` in a
manifest refuses to start the plugin instead.

Threat model and audit results: [docs/SECURITY.md](docs/SECURITY.md).

## Measurements

Every number below (1 MB = 1024 KB) comes from a file in [`results/`](results/) and names
the machine it was taken on. **No board numbers exist yet**: "emulated VM"
rows ran in qemu-system on the x86 machine, so their timings say nothing
about a real ARM board. The target board (BeagleBone, armv7) is "not
measured". Method: [docs/MEASURING.md](docs/MEASURING.md).

Machines: *x86 dev* = 4 vCPU cloud VM, Xeon 2.1 GHz, Linux 6.18;
*armv7 VM* / *aarch64 VM* = qemu-system virt machine, 1 CPU, Linux 5.10,
emulated.

| Measurement | Machine | Value | Source |
| --- | --- | --- | --- |
| Runtime RSS with one plugin (static musl) | x86 dev, x86_64 | 1264 KB | `2026-12-22-x86-gate-update.json` |
| | x86 dev, i686 | 1240 KB | `2026-12-22-i686-gate-update.json` |
| | armv7 VM, 512 MB | 1076 KB | `2026-12-22-qemu-system-armv7-vm.json` |
| | aarch64 VM, 512 MB | 1076 KB | `2026-12-22-qemu-system-aarch64-vm.json` |
| | BeagleBone | not measured | – |
| Plugin outage during runtime self-update | x86 dev, x86_64 / i686 | 28 / 28 ms | the same files |
| | armv7 VM / aarch64 VM | 199 / 311 ms | the same files |
| | BeagleBone | not measured | – |
| Modbus → MQTT chain, start to first record | x86 dev | 123 ms | `2026-12-22-x86-gate-chain.json` |
| | armv7 VM / aarch64 VM | 328 / 251 ms | the VM files above |
| | BeagleBone | not measured | – |
| Bus latency, 1 KB records, p50 / p99 | x86 dev | 51 / 385 µs | `2026-12-22-x86-bench.json` |
| | armv7 VM | 121 / 792 µs | the VM files above |
| | aarch64 VM | 192 / 1070 µs | the VM files above |
| | BeagleBone | not measured | – |

The latencies move between runs on this shared cloud machine: earlier runs
gave 36 / 121 µs (`2026-12-04-x86-bench.json`) on x86.

Size of the static `edgeslotd` (release, stripped; read from the build of
2026-12-22, bytes): x86_64 1 249 800, i686 1 223 944, armv7 1 089 844,
aarch64 1 083 896.

Footprint with N idle plugins (x86 dev, glibc build of the runtime, whose
RSS is larger than the static musl build's above; `2026-12-22-x86-bench.json`):

| Idle plugins | Runtime RSS | Runtime PSS | Plugin RSS (avg) | Start until all connected |
| --- | --- | --- | --- | --- |
| 1 | 3.0 MB | 1.3 MB | 2.0 MB | 10 ms |
| 10 | 3.4 MB | 1.6 MB | 2.0 MB | 34 ms |
| 50 | 4.7 MB | 2.8 MB | 2.0 MB | 160 ms |

The runtime grows by about 35 KB RSS per plugin; idle CPU was 0 % with 1
and 10 plugins and 0.5 % with 50.

### Edgeslot vs Docker

Same three-stage workload (source → filter → sink, 16-byte records at
1 kHz), same static binary; Docker 29 with three alpine containers on Unix
sockets, which is Docker's cheapest path. x86 dev only; BeagleBone:
not measured. `python3 scripts/docker_compare.py` (as root);
`results/2026-12-22-x86-docker-compare.json`.

| | Edgeslot | Docker |
| --- | ---: | ---: |
| Memory, everything running (RSS) | 2.9 MB | 192 MB (daemons alone 157 MB) |
| Start to first record | 12 ms | 1072 ms |
| Latency p50 / p99 | 133 / 1166 µs | 139 / 725 µs |
| Disk (runtime + workload) | 1.6 MB | 224 MB (engine 212 MB + image 12 MB) |
| Update of one stage | 0.43 MB | 0.43 MB layer (base cached) |

There is no latency advantage: both paths are a few context switches, and
which side has the better p99 changes from run to run (111 / 726 against
141 / 1189 µs on 2026-12-04). The gap is in memory, start-up and disk,
which is what matters on a 512 MB board.

## Contributing and security

[CONTRIBUTING.md](CONTRIBUTING.md) says how to build and check a change,
[SECURITY.md](SECURITY.md) how to report a vulnerability in private.

## License

The runtime (`edgeslotd`), the SDKs, the `edgeslot` tool and agent, the
plugins, examples, scripts and documentation in this repository are
licensed under the [Apache License 2.0](LICENSE) (see [NOTICE](NOTICE)).
The fleet server is a separate, proprietary product.
