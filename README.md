# Edgeslot

A small plugin runtime for Linux single-board computers and industrial
gateways. Each plugin is an ordinary executable in its own process, gets
only the hardware it declared (serial, I2C, GPIO, TCP peers) and talks to
other plugins over shared memory without copies. The runtime is one static
binary (about 0.9 MB) for aarch64, armv7, x86_64 and i686.

**Status:** pre-release (0.0.x). Tested on x86_64 and i686 machines and in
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
- a cluster scheduler: plugins do not move between machines (the fleet
  manager below installs, configures and watches each device);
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

From a release folder or URL (`scripts/release.sh` output):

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

## Fleet manager

`edgeslot-fleet` is a single binary with a web panel for many devices:
enrollment by token, labels and sites, staged rollouts of packages and
of the runtime itself, configuration sets with label variables, revision
diffs and two-person approval, alerts and webhooks, a signed audit trail,
monthly per-site availability reports, roles scoped to labels and single
sign-on. Each device runs the `edgeslot agent`, which only ever pulls
signed packages and configuration.

![Fleet overview (demo data)](results/panel/2026-12-14-dark-overview.png)

The whole path on one machine: a package repository, the server, a
device that enrolls into the site `izmir`, and a configuration for that
site:

<!-- doc-check expect=^poll_ms = 500$ -->
```sh
# A repository with one signed plugin (docs/REPO.md).
edgeslotd keygen release >/dev/null
mkdir -p meter && printf 'name = "meter"\nversion = "1.0.0"\nexec = "run.sh"\n' > meter/slot.toml
printf '#!/bin/sh\nexec sleep 3600\n' > meter/run.sh
edgeslotd pack meter -o meter-1.0.0.slot --sign release.key >/dev/null
edgeslot repo add repo meter-1.0.0.slot --sign release.key >/dev/null
mkdir -p trusted && cp release.pub trusted/
# The server and its first admin token.
edgeslot-fleet admin token --data fleet --name admin > admin.token
edgeslot-fleet serve --listen 127.0.0.1:8640 --data fleet --repo repo --trust trusted >fleet.log 2>&1 &
until curl -fsS http://127.0.0.1:8640/healthz >/dev/null; do sleep 0.2; done
FLEET=http://127.0.0.1:8640
api() { curl -fsS -H "Authorization: Bearer $(cat admin.token)" -H 'Content-Type: application/json' "$@"; }
# An enrollment token for the devices of one site.
ENROLL=$(api -d '{"name":"izmir gateways","labels":{"site":"izmir"}}' $FLEET/api/v1/enroll-tokens |
  sed -n 's/.*"token":"\(ese_[0-9a-f]*\)".*/\1/p')
# A device: each agent round enrolls it (once), reports and installs what it should.
agent() {
  edgeslot agent --once --repo repo --trust trusted --cache cache --root slots --want meter \
    --fleet $FLEET --enroll-token "$ENROLL" --device gw-izmir-1 --device-key gw.key
}
agent
# A configuration for the site; the next round writes it next to the plugin.
api -d '{"plugin":"meter","file":"meter.toml","name":"Meter polling","content":"poll_ms = 500\n","selector":{"site":"izmir"}}' \
  $FLEET/api/v1/configs >/dev/null
agent
cat slots/meter/.config/meter.toml
```

Open http://127.0.0.1:8640 and sign in with the token to see the device.
`edgeslot-fleet serve --demo 24` fills a server with simulated devices
instead. In production: `install_fleet.sh` from the release files sets up
the server as a service with its own user, and devices install with one
command it serves (`curl <server>/install.sh | sh -s -- --fleet ...`).
Everything else: [docs/FLEET.md](docs/FLEET.md).

## Releases

`bash scripts/release.sh --key release.key` builds everything a release
ships into `dist/`: static `edgeslotd` and `edgeslot` for aarch64, armv7, x86_64 and i686,
the runtime as a signed `edgeslotd-<version>.slot`, the Modbus → MQTT
example plugins as signed `.slot` files, `modbus-sim` for trying them,
the fleet server as a signed `edgeslot-fleet-<version>.slot` with its
installer `install_fleet.sh`, `SHA256SUMS` and `THIRD_PARTY.md`. Builds are reproducible on one machine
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
measured". Method: [docs/OLCUM.md](docs/OLCUM.md).

Machines: *x86 dev* = 4 vCPU cloud VM, Xeon 2.1 GHz, Linux 6.18;
*armv7 VM* / *aarch64 VM* = qemu-system virt machine, 1 CPU, Linux 5.10,
emulated.

| Measurement | Machine | Value | Source |
| --- | --- | --- | --- |
| Runtime RSS, Faz 2 gate (static musl) | x86 dev, x86_64 | 1044 KB | `2026-12-04-gate-faz2.json` |
| | x86 dev, i686 | 1064 KB | `2026-12-04-gate-faz2.json` |
| | armv7 VM, 512 MB | 960 KB | `2026-12-04-gate-faz2.json` |
| | aarch64 VM, 512 MB | 924 KB | `2026-12-04-gate-faz2.json` |
| | BeagleBone | not measured | – |
| Plugin outage during runtime self-update | x86 dev, x86_64 / i686 | 26 / 30 ms | `2026-12-04-gate-faz2.json` |
| | armv7 VM, 512 / 128 MB | 226 / 200 ms | `2026-12-04-gate-faz2.json` |
| | aarch64 VM | 175 ms | `2026-12-04-gate-faz2.json` |
| | BeagleBone | not measured | – |
| Modbus → MQTT chain, start to first record | x86 dev | 124 ms | `2026-12-04-gate-faz1.json` |
| | armv7 VM | 344 ms | `2026-12-04-qemu-system-armv7-vm.json` |
| | aarch64 VM | 209 ms | `2026-12-04-qemu-system-aarch64-vm.json` |
| | BeagleBone | not measured | – |
| Bus latency, 1 KB records, p50 / p99 | x86 dev | 36 / 121 µs | `2026-12-04-x86-bench.json` |
| | armv7 VM | 94 / 592 µs | `2026-12-04-qemu-system-armv7-vm.json` |
| | aarch64 VM | 115 / 679 µs | `2026-12-04-qemu-system-aarch64-vm.json` |
| | BeagleBone | not measured | – |
| `edgeslotd` binary size (release, stripped) | x86_64 / aarch64 build | 915 536 / 908 104 bytes | `2026-12-04-x86-bench.json` |

Footprint with N idle plugins (x86 dev, glibc build of the runtime, which
is larger than the static musl build above; `2026-12-04-x86-bench.json`):

| Idle plugins | Runtime RSS | Runtime PSS | Plugin RSS (avg) | Start until all connected |
| --- | --- | --- | --- | --- |
| 1 | 2.8 MB | 1.3 MB | 2.0 MB | 7 ms |
| 10 | 3.3 MB | 1.5 MB | 2.0 MB | 22 ms |
| 50 | 4.5 MB | 2.7 MB | 2.0 MB | 130 ms |

The runtime grows by about 34 KB RSS per plugin; idle CPU stays at 0 %.

### Edgeslot vs Docker

Same three-stage workload (source → filter → sink, 16-byte records at
1 kHz), same static binary; Docker 29 with three alpine containers on Unix
sockets, which is Docker's cheapest path (D-044). x86 dev only; BeagleBone:
not measured. `python3 scripts/docker_compare.py` (as root);
`results/2026-12-04-x86-docker-compare.json`.

| | Edgeslot | Docker |
| --- | ---: | ---: |
| Memory, everything running (RSS) | 2.5 MB | 190 MB (daemons alone 152 MB) |
| Start to first record | 13 ms | 740 ms |
| Latency p50 / p99 | 111 / 726 µs | 141 / 1189 µs |
| Disk (runtime + workload) | 1.5 MB | 235 MB (engine 222 MB + image 13 MB) |
| Update of one stage | 0.45 MB | 0.45 MB layer (base cached) |

Latency is close: both paths are a few context switches. The gap is in
memory, start-up and disk, which is what matters on a 512 MB board.

## License

Open core. The runtime (`edgeslotd`), the SDKs, the `edgeslot` tool, the
plugins, examples, scripts and documentation are licensed under the
[Apache License 2.0](LICENSE) (see [NOTICE](NOTICE)). The fleet server
(`crates/edgeslot-fleet`: `edgeslot-fleet` and its web panel) is
proprietary, no license is granted: see
[crates/edgeslot-fleet/LICENSE](crates/edgeslot-fleet/LICENSE).
