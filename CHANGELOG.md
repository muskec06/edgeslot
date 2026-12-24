# Changelog

## Unreleased

## 0.1.1 — not released yet

Corrections to 0.1.0; the package format, the plugin protocol and the
fleet protocol are the same. A device goes from 0.1.0 to this version with
`install.sh` run again or with its update agent. Tested as 0.1.0 was: x86
and emulated ARM, not on a real board yet.

- The agent works with a wrong system clock (a board without a battery
  clock or NTP): it takes the fleet server's signed time for its requests.
- A disk that went read-only after an error, or has no inodes left, is
  treated like a full one: plugins start all the same (without their log),
  no version is given up for it, the agent keeps reporting and says so in
  the heartbeat (`disk_read_only`, `disk_files_free`).
- An agent that cannot reach its server or repository says each error once
  and then once an hour, and says when it works again (before: about 9000
  lines a day in the journal with a round every 30 s).

## 0.1.0 — 2026-12-23

The first release. Everything below was tested on x86_64 and i686 and in
emulated ARM (aarch64, armv7) virtual machines; it has not run on a real
board yet (see README, Measurements).

### Runtime (`edgeslotd`)

- One static binary for aarch64, armv7, x86_64 and i686; plugins are any
  executables, each in its own process, restarted alone when it crashes.
- Permissions by manifest: the runtime opens the serial ports, I2C, GPIO
  and TCP peers a plugin's `slot.toml` declares and hands over file
  descriptors; the plugin never sees `/dev`. Namespaces, seccomp, cgroup v2
  limits, an AppArmor profile where available.
- Zero-copy publish/subscribe between plugins over memfd rings.
- A full disk stops no running plugin and rolls back no good version.
- Signed `.slot` packages with crash-safe install, health checks,
  automatic rollback and runtime self-update; start order, readiness and
  plugin dependencies.
- C and Python SDKs (a convenience; the protocol is a Unix socket).
- Modbus reader and MQTT bridge plugins, a Modbus simulator.

### Packages and updates (`edgeslot`)

- Signed package repositories (folders, HTTP, OCI registries), channels,
  delta updates, a pull update agent.
- `edgeslot import` and `import-compose`: Docker images and compose files
  as signed packages (native where possible, podman for the rest).
- Release key handover: packages, indexes and key lists signed by several
  keys (`--sign` more than once); the repository's key list (`edgeslot repo
  keys`, in a folder or a registry) adds and revokes keys on every device
  through the agent; a revoked
  key (`revoked` in the trust folder) is never trusted again. Only the key
  itself or one related to it by a handover can revoke a trusted key.
  Trusted keys and key list errors are in the agent's report and heartbeat.
- `install.sh`: one command per device (systemd, OpenRC, busybox); it is
  in the release folder next to the files it installs. The systemd unit of
  the update agent is sandboxed (read-only system, no devices, five
  capabilities); the runtime's drops the capabilities it never uses.

### Fleet management (device side)

- `edgeslot agent --fleet`: enrollment by token, signed heartbeats,
  signed configuration with a pinned server key, staged rollouts of
  packages, the runtime and the agent itself (docs/FLEET.md).
- `install.sh --fleet`: a device joins a fleet server in one command.

### Release build

- `scripts/release_ci.sh` and the `release` workflow: the release folder
  built twice and compared for every architecture, each slot's signature
  checked with the public key alone; uploaded as an artifact, never
  published by CI. Steps in README, Releases.

### Not yet

- Measurements on a real board (memory, latency, boot time).
