# Security

Threat model of the runtime (`edgeslotd`), its plugins and the package
and update chain, and the results of the audits against it. The fleet
server's own audit is faz-22/07 and is added here when done.

## Assets

- **Field equipment** behind serial ports, I2C, GPIO and network peers
  (inverters, PLCs, meters). A write to the wrong register can damage
  equipment or stop a plant: the most valuable asset.
- **Device fds** the runtime opens for a plugin: whoever holds one can
  write to the equipment behind it.
- **Data on the bus**: records one plugin publishes and others act on.
- **The device key** (`/etc/edgeslot/device.key`): signs heartbeats; with
  it a third party can speak for the device to the fleet server.
- **Trust keys** (`/etc/edgeslot/trusted`): decide which packages run.
- **The runtime itself** (root on most boards) and the host.

## Attackers

| Attacker | Can | Must not get |
| --- | --- | --- |
| Hostile or compromised plugin | run any code as its own user inside its sandbox; read and write its work folder; talk to the runtime on its control socket; map rings of the topics it declared | other plugins' devices, rings, files, memory or signals; files outside its declared paths; the runtime's privileges; a stall or crash of the runtime |
| Compromised package repository or mirror | serve any bytes | a package or index not signed by a trusted key; an older index replayed (serial) |
| Compromised fleet server | send any desired state, config or rollout to its devices | an unsigned package installed; the device key |
| Local network | reach the device's open ports | anything: neither the runtime nor the agent listens on a network port (plugins with `net = "open"` may) |

## Trust boundaries

1. Plugin ↔ runtime: the control socket (SOCK_SEQPACKET, ≤4096-byte
   frames, ≤4 fds, versioned handshake) and files the runtime reads or
   writes in the plugin's work folder.
2. Plugin ↔ plugin: shared memory rings (data written by the publisher,
   signal page written by everyone on the topic), /proc, signals,
   files.
3. Device ↔ outside: packages (signed `SHA256SUMS`), repository index
   (signed, serial), fleet server (plain HTTP behind the operator's TLS
   proxy; signed heartbeats, signed configs). The fleet side is audited
   in faz-22/07.

## Out of scope

- Physical attacks on the board (no board in the cloud session, D-049).
- An external penetration test.
- Plugins the operator runs as root (`run_as = same` under a root
  runtime) or with `[[mount]]`s of host folders: the operator gave them
  that access.
- A fleet server operator downgrading a plugin to an older *signed*
  version: rollouts to an older version are a feature (rollback); a key
  that signed a vulnerable version should be removed from the trust
  folder.

## Audit faz-22/06 (2026-12-09, x86_64 cloud container)

| # | Area | Finding | Severity | Status |
| --- | --- | --- | --- | --- |
| R1 | Ring | A subscriber gets the ring read-only, but the memfd's mode is 0777: reopening its fd through `/proc/self/fd/N` gave it a **writable** ring, so it could corrupt what every other subscriber reads. | High | Fixed: the ring memfd is `fchmod 0400` before handing out (bus.rs); test `a_subscriber_cannot_reopen_its_ring_writable` |
| R2 | Isolation | A root runtime ran every plugin as `nobody`. Where Landlock is missing (measured: qemu armv7/aarch64 VMs, ABI 0) one plugin could open another's fds via `/proc/<pid>/fd` (device fds, its writable rings), signal it, and write its files. | High | Fixed: a root runtime gives each plugin a user and group of its own from 262144 (`ROOT_IDS`, kept in `<state>/<name>/subid`); old state folders are handed over without following links; tests `a_plugin_cannot_reach_another_plugins_descriptors`, `a_state_folder_is_handed_over_without_following_links` (D-161) |
| R3 | Work folder | The runtime (root) opened config files in the plugin-writable work folder with `O_WRONLY` and no `O_NONBLOCK`: a FIFO left under a config file's name blocked the runtime for good. | Medium | Fixed: `O_NONBLOCK`, regular files only (`write_work_file`); test `a_config_file_never_blocks_on_or_writes_through_what_the_plugin_left` |
| R4 | Ring signal | The Python SDK updated the shared waiter count non-atomically and C slept up to an hour: one plugin could make another miss records. Any plugin on a topic can still write the signal page. | Medium | Fixed in faz-22/05: atomic updates, ≤1 s sleeps (D-160); a corrupted signal page costs latency, never records |
| R5 | Dependencies | serde_json 1.0.154 had RUSTSEC-2026-0649, -0650, -0659. Not reachable: the first two need the `raw_value` feature (off), the third maps with `bool` keys (none). | Low | Updated to 1.0.157, minimum pinned in Cargo.toml; `results/2026-12-09-dep-audit.json` |
| R6 | Same-user plugins | A runtime that is not root and has no subuid range runs all plugins as its own user: R2 applies where Landlock is missing. | Medium | Accepted: the runtime warns ("plugins run as the runtime's user, not one each"); with Landlock another sandbox's /proc fds and memory cannot be opened (seen before the R2 fix, same user: both refused) |

Checked, nothing found:

- **Undeclared resources:** devices are opened by the runtime from the
  manifest only; `/dev` is a private tmpfs (tests `try-open`,
  `mount-probe`, `fs-probe` in `crates/edgeslotd/tests/sandbox.rs`).
- **Control socket:** frames over 4096 bytes and more than 4 fds are
  refused (truncation flags checked), fds a plugin sends are closed,
  received fds are close-on-exec; `tests/fuzz.rs` feeds random frames.
- **Corrupting publisher:** readers bound every length and sequence they
  read from shared memory (`ring.rs` corruption test); rings are sealed
  against shrink/grow (no SIGBUS).
- **Package extraction:** regular files only, no `..`, absolute or long
  names, `create_new` (no overwrite, no following), links only from the
  signed manifest and created last, executable bits from the signed
  manifest, a second read must match the first (`tests/package.rs`).
- **Signatures and downgrade:** unsigned packages are refused unless
  `--allow-unsigned`; an empty trust folder trusts nothing; the index is
  signed and its serial may not go back.
- **Files the runtime reads from a plugin:** the preview file is opened
  `O_NOFOLLOW|O_NONBLOCK`, regular files only, size-capped; logs are in
  the root-owned state folder, outside the plugin's reach.
- **Self-update:** the runtime installs like a signed package and must
  answer `--version` before it is executed; a crash on trial rolls back.

## Regressions

The tests named above run in `bash scripts/check.sh`. The dependency
audit needs the advisory database and network, so it runs by hand:

```
git clone --depth 1 https://github.com/rustsec/advisory-db /tmp/advisory-db
python3 -I scripts/audit_deps.py Cargo.lock /tmp/advisory-db
```
