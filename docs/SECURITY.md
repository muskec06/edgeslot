# Security

Threat model of the runtime (`edgeslotd`), its plugins, the package and
update chain and the device's side of fleet management (the agent), and
the results of the audits against it. The fleet server is a separate
product with its own security document.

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
| Compromised device (its key) | send signed heartbeats, logs and results as itself | another device's records; markup or script in the operators' browsers; a stalled server |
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
   proxy; signed heartbeats, signed configs). The device side has two
   audits below.

## The services

`install.sh` writes two systemd units. The update agent's is closed down:
read-only file system except `/etc/edgeslot`, `/var/lib/edgeslot` and
`/var/cache/edgeslot`, no devices, no new privileges, five file
capabilities. The runtime's drops only capabilities it never uses (kernel
modules, reboot, clock, MAC policy): it opens the devices and paths the
manifests declare, so the limits that count are the sandbox it puts around
each plugin. A slots folder linked to another disk needs a drop-in with its
own `ReadWritePaths=` for the agent. OpenRC services have none of this.

## Out of scope

- Physical attacks on the board (not studied).
- An external penetration test.
- Plugins the operator runs as root (`run_as = same` under a root
  runtime) or with `[[mount]]`s of host folders: the operator gave them
  that access.
- A fleet server operator downgrading a plugin to an older *signed*
  version: rollouts to an older version are a feature (rollback); a key
  that signed a vulnerable version should be revoked (Release keys,
  below).

## Release keys

One Ed25519 key signs the release (`edgeslotd`, the agent, the example
plugins) and usually the package repository's index and packages too.
Devices trust the `*.pub` files of `/etc/edgeslot/trusted`, minus the keys
listed in its `revoked` file: a revoked key is never trusted again, even
when an old installer copies its `.pub` back.

**Keeping it.** The `.key` file never goes onto a device, a fleet server
or into a release folder (`scripts/release_ci.sh` fails if one is there).
Keep it offline (an encrypted disk or a password manager) with one
backup, and in CI only as the secret `EDGESLOT_RELEASE_KEY` of the
repository's Actions settings (its `.pub` as the variable
`EDGESLOT_RELEASE_PUB`). Note its fingerprint (`key_id`: the first 16 hex
digits of the `.pub`) in the release notes, so users can compare it with
the key they downloaded.

**Handing it over** (planned, or because it leaked). The repository's
key list (`keys`, signed `keys.sig`, docs/REPO.md "Key list") tells every
agent which keys to add and which to revoke; agents read it before the
index on every round.

1. `edgeslotd keygen release-2027`. In CI add the secret
   `EDGESLOT_RELEASE_NEXT_KEY` and the variable `EDGESLOT_RELEASE_NEXT_PUB`:
   `release_ci.sh` then signs every slot with both keys and checks each
   one alone (`release.sh --key old.key --key new.key` by hand).
2. `edgeslot repo keys <repo folder or oci://...> --add-key release-2027.pub --sign old.key
   --sign release-2027.key`; publish packages and the index with both
   keys (`--sign` twice). Each agent writes the new key into its trust
   folder; its report and its fleet heartbeat list both key ids
   (`trusted_keys`; the fleet panel counts devices per key, and
   `GET /api/v1/devices?lacks=<key id>` names those without one).
3. When every report lists the new key: `edgeslot repo keys <repo>
   --revoke-key old.pub --sign old.key --sign release-2027.key`. Keep
   signing the key list with both keys, so a device that was offline in
   step 2, or one installed later from an old release folder, still reads
   it. From now on packages and indexes are signed by the new key only;
   the reports list only the new key id.
4. In CI, move the new key into `EDGESLOT_RELEASE_KEY` /
   `EDGESLOT_RELEASE_PUB` and delete the `NEXT` entries; destroy the old
   key's copies once no device reports it.

A list older than one an agent applied is refused (`serial`); a list that
would leave no trusted key is refused whole; a list signed only by a
revoked key is refused; so is one that revokes a trusted key without the
signature of that key, of one that introduced it or of one it introduced.
Each refusal, and a list that disappears, is an error in the device's
report and heartbeat. `scripts/key_handover_check.py` runs the whole
handover with the real binaries and three devices (one away for step 2),
with `--oci` from a `registry:2` namespace instead of an HTTP repository;
`bash scripts/check.sh` runs it.

**If the old key leaked**, whoever holds it can sign packages and key
lists that devices still trusting it accept, until those devices have
applied step 3: do steps 1–3 at once (add and revoke in one list, signed
by both), and treat devices that do not report the new key soon as
exposed. A device that applied the revocation refuses everything signed
by the old key alone (tested: package, index and key list). A hardware
security module for the key is out of scope.

## Audit: plugins and the runtime (2026-12-09, x86_64 cloud container)

| # | Area | Finding | Severity | Status |
| --- | --- | --- | --- | --- |
| R1 | Ring | A subscriber gets the ring read-only, but the memfd's mode is 0777: reopening its fd through `/proc/self/fd/N` gave it a **writable** ring, so it could corrupt what every other subscriber reads. | High | Fixed: the ring memfd is `fchmod 0400` before handing out (bus.rs); test `a_subscriber_cannot_reopen_its_ring_writable` |
| R2 | Isolation | A root runtime ran every plugin as `nobody`. Where Landlock is missing (measured: qemu armv7/aarch64 VMs, ABI 0) one plugin could open another's fds via `/proc/<pid>/fd` (device fds, its writable rings), signal it, and write its files. | High | Fixed: a root runtime gives each plugin a user and group of its own from 262144 (`ROOT_IDS`, kept in `<state>/<name>/subid`); old state folders are handed over without following links; tests `a_plugin_cannot_reach_another_plugins_descriptors`, `a_state_folder_is_handed_over_without_following_links` |
| R3 | Work folder | The runtime (root) opened config files in the plugin-writable work folder with `O_WRONLY` and no `O_NONBLOCK`: a FIFO left under a config file's name blocked the runtime for good. | Medium | Fixed: `O_NONBLOCK`, regular files only (`write_work_file`); test `a_config_file_never_blocks_on_or_writes_through_what_the_plugin_left` |
| R4 | Ring signal | The Python SDK updated the shared waiter count non-atomically and C slept up to an hour: one plugin could make another miss records. Any plugin on a topic can still write the signal page. | Medium | Fixed: atomic updates, ≤1 s sleeps; a corrupted signal page costs latency, never records |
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
- **Self-update:** the runtime and the agent install like signed packages
  and must answer `--version` before they are executed; a crash on trial
  rolls back, and a new agent that cannot reach its fleet server rolls
  back too (it could not be fixed remotely otherwise).

## Audit: the update agent (2026-12-10, x86_64 cloud container)

The device side again, for what came after the first audit: the agent as a
self-updating slot, remote configuration, actions and log
streaming as the agent carries them out, and its local files.

| # | Area | Finding | Severity | Status |
| --- | --- | --- | --- | --- |
| U1 | Configuration | Remote configuration files (often a plugin's passwords) were written 0644 to `<slot>/.config/`, and the whole heartbeat answer with their content to `<cache>/fleet-desired.json` 0644: any local user could read them, and so could another plugin's user where Landlock is missing (R2's case). | Medium | Fixed: `.config` 0750 and its files 0640 with the slot's owner and group, written through a fresh temporary file (`create_new`, `O_NOFOLLOW`), a link in place of the folder refused; `fleet-desired.json` and `fleet-configs.json` 0600; test `configuration_content_is_kept_from_other_users` |
| U2 | Server answers | The agent read fleet answers into memory without a limit: a hostile server, or anyone on a plain-http path, could make it allocate until the board runs out of memory. | Medium | Fixed: at most 16 MiB (`MAX_ANSWER`); test `a_huge_answer_is_cut_off` |
| U3 | Server key | The server key is trusted on first use: whoever answers the first contact over plain http chooses the key that signs configuration. | Medium | Fixed: `--server-key <hex>` (and `install.sh --server-key`) pins it before the first contact, a different kept key is an error; the agent warns at start when its fleet URL is plain http to another machine; test `a_pinned_server_key_is_not_replaced_by_the_first_answer`, `plain_http_to_another_machine_is_warned_about`. The panel's install line carries the key (test `the_install_line_pins_the_server_key_and_a_wrong_one_refuses_configuration`). Residual: a device installed by hand without the pin and without https still lets the first contact decide; the pin protects signed configuration, not the enrollment token itself (use https) |
| U4 | Log streaming | The agent (root) opened `<state>/<plugin>/plugin.log` following links: with a runtime that is not root (R6), a plugin could replace it with a link to any file root can read and have it shown in the panel, or with a FIFO that blocks the agent. | Low | Fixed: `O_NOFOLLOW` + `O_NONBLOCK`, regular files only; test `a_plugin_log_that_is_a_link_or_a_fifo_is_not_read` |
| U5 | Agent | Two agents on one cache (a manual `--once` next to the service) installed into the same slots at the same time. | Low | Fixed: `<cache>/agent.lock` (a POSIX record lock: a `flock` one was shared by every child forked while it was open, until its exec); tests `a_second_agent_on_the_same_cache_refuses_to_start`, `a_released_lock_is_free_while_other_threads_start_processes` |

Checked, nothing found:

- **Self-update slot:** `/var/lib/edgeslot/runtime` and its versions are
  root's, 0755, files 0644 or 0755 from the signed manifest; a plugin user
  cannot write there. A new agent stays on trial until it reaches its
  server, the old one comes back otherwise (tested); the lock
  file is close-on-exec, so the agent's own exec does not lock itself out.
- **Restart and config stamps:** written in the slot (root's), not in the
  plugin's work folder; edgeslotd copies `.config` into the work folder
  with `O_NOFOLLOW`, regular files only (R3).
- **Hostile answers:** `hostile_answers_do_no_harm` feeds 3000 random
  answers (pins, configs, logs, actions with `..`, `/`, NUL, repeated
  names) and 2000 configuration files signed by the trusted key with
  such names: no panic, nothing written outside the slot's `.config`,
  only names of `A-Z a-z 0-9 . _ -` there, no action but
  `restart-plugin`, at most 8 log and 16 action requests per answer.
- **Pins and channels from an answer:** only versions in the signed index
  install (an older signed one is a rollback, out of scope as before).

## Regressions

The tests named above run in `bash scripts/check.sh`. The dependency
audit needs the advisory database and network, so it runs by hand:

```
git clone --depth 1 https://github.com/rustsec/advisory-db /tmp/advisory-db
python3 -I scripts/audit_deps.py Cargo.lock /tmp/advisory-db
```
