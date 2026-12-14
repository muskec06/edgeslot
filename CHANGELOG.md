# Changelog

## 0.1.0 — unreleased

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
- `install.sh`: one command per device (systemd, OpenRC, busybox).

### Fleet manager (`edgeslot-fleet`)

- One binary with a web panel (light and dark): enrollment by token,
  labels, sites, groups, device pages with live values and history.
- Staged rollouts of packages and of the runtime and agent, with soak,
  automatic halt and rollback; maintenance windows.
- Configuration sets with label variables, staged in waves, revision
  diffs (as written and as one device gets it), two-person approval.
- Alerts with webhooks; remote plugin restarts; bulk label import with
  per-device changes in the audit trail.
- A tamper-evident, signed audit trail (`edgeslot verify-events`) with
  external anchoring; audit reports.
- Monthly per-site availability reports, frozen at month end with their
  SHA-256 in the audit trail; a site's worst devices from 35 days of
  per-device data.
- Users with passwords and TOTP, API tokens with expiry, roles scoped to
  labels, sessions, single sign-on with OpenID Connect.
- Backups from the running server, restore, `history.bin` for field data;
  a data-format marker with a backup before each upgrade and a refusal of
  newer folders.
- `install_fleet.sh`: the server from the signed release, as a service.
- Measured with 10 000 simulated devices on one x86 machine (docs/FLEET.md).

### Not yet

- Measurements on a real board (memory, latency, boot time).
- Single sign-on against a real identity provider (tested against a mock).
- E-mail delivery of reports.
