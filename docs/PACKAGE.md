# `.slot` packages

One file carries a plugin for every architecture, like a multi-arch
container image but without layers, a registry or a daemon.

```sh
edgeslotd keygen release            # release.key (secret, mode 600) + release.pub
edgeslotd pack meter/ -o meter.slot --sign release.key \
    --bin out/aarch64/meter --bin out/armv7/meter --bin out/x86_64/meter --bin out/i686/meter
edgeslotd inspect meter.slot
# on the device: release.pub in /etc/edgeslot/trusted/
edgeslotd unpack meter.slot /var/lib/edgeslot/plugins/meter   # picks this machine's binary
```

## Layout

An uncompressed ustar archive (readable with `tar -tvf`) with these
members, in this order:

| Member | Content |
| --- | --- |
| `slot.toml` | the manifest; `exec` is a path inside the package, `${ARCH}` standing for the architecture installed (`bin/<arch>/<exec with ${ARCH} = arch>` holds the binary) |
| `bin/<arch>/<exec>` | one per architecture: `aarch64`, `armv7`, `x86_64`, `i686`, or `any` (scripts) |
| `data/<path>` | other files of the plugin folder, unpacked next to `slot.toml` |
| `data/arch/<arch>/<path>` | files for one architecture (e.g. bundled libraries), unpacked only on that architecture |
| `SHA256SUMS` | `<sha256 hex>  <member>` for every other member, sorted by name |
| `SIGNATURE` | optional, last: `ed25519 <public key hex> <signature hex>`, one line per signer |

The architecture of each `--bin` is read from its ELF header (machine and
class, little-endian only); a file without an ELF header is `any`.
Without `--bin`, `pack` uses `<folder>/<exec>`. Packing is reproducible:
member order is fixed, and owner and time fields are zero.

## Unpacking

`unpack` chooses, unless `--arch` is given, the first binary this runtime
can run: its own architecture, then the 32-bit one its kernel usually also
runs (`i686` on `x86_64`, `armv7` on `aarch64`), then `any`. The chosen
binary is written as `<dest>/<exec>` (mode 755), `data/x` as `<dest>/x`.

## What a reader refuses

- any member type but a regular file (links, devices, directories, pax);
- names that are absolute, contain `..`, `.`, empty parts or `\`, are not
  UTF-8, are longer than 100 bytes, or use the ustar prefix field;
- duplicate names, members after `SHA256SUMS` other than one `SIGNATURE`,
  members outside the layout;
- a member over 256 MiB, more than 1 GiB in total, more than 4096 members;
- any member whose SHA-256 differs from `SHA256SUMS`, or a missing entry.

Members are streamed and hashed as they are read, never held in memory
whole (`SHA256SUMS` and `SIGNATURE` excepted, at most 1 MiB): installing a
package with a 100 MB program needs no more memory than a small one
(`scripts/agent_memory.py`).

`unpack` creates the destination itself (it must not exist), opens every
file with `O_CREAT|O_EXCL`, reads and verifies the archive again while
writing, and removes the destination on any error.

## Signatures

A signature is Ed25519 over `edgeslot .slot v1\n` followed by the
`SHA256SUMS` text; since every other member is checked against those sums,
it covers the manifest, every binary and every data file. `SIGNATURE`
itself is not in the sums, so signers can be added without repacking.

`unpack` verifies before writing anything and requires a valid signature
by a key in the trust folder: every `*.pub` in `/etc/edgeslot/trusted`, or
`--trust <dir>`, except the keys its `revoked` file lists (one public key
hex per line; a revoked key is never trusted, whatever `.pub` names it). A
malformed key file there is an error, an empty folder (or every key
revoked) too. Only `--allow-unsigned` turns the check off (development); it cannot
be combined with `--trust`. Lines by unknown keys are ignored as long as
one trusted key signed; `inspect` lists every signer and marks invalid ones.

Key files are one line of text: `edgeslot-secret-key-v1 <32-byte seed hex>`
and `edgeslot-public-key-v1 <32-byte key hex> [comment]`. `keygen` never
overwrites a secret key. `pack` takes `--sign` more than once: one
`SIGNATURE` line per key (a release key handover). New keys reach devices,
and revoked ones leave them, through the repository's key list
(docs/REPO.md, "Key list"; docs/SECURITY.md, "Release keys").

## Installing

```sh
edgeslotd install meter.slot                 # into /var/lib/edgeslot/slots (--root to change)
edgeslotd run /var/lib/edgeslot/slots
```

`install` verifies like `unpack`, then keeps versions side by side:

```text
<root>/meter/.edgeslot-slot        marker: managed by install
<root>/meter/1.2.0/                unpacked package (+ .edgeslot-sums)
<root>/meter/current -> 1.2.0
<root>/meter/previous -> 1.1.0
```

The package is unpacked into a temporary folder, every file and folder is
fsynced, the folder is renamed to its version, then `previous` and
`current` are replaced by renaming new links over them. After a crash or
power cut at any point the slot is on the old or the new version; the
leftovers are removed by the next `install` or `run`. A slot whose first
install never got its `current` link is emptied. Only the versions
`current` and `previous` name are kept. Reinstalling a version that is
still there only moves the links; the same version with other content is
refused. A folder without the marker is never touched.

An update that would leave less than 1 MB of free space is not made
(`not enough space: ...`): it must not fill the disk under the running
plugins either. The agent checks before the download and tries again each
round; such a version does not count as failed.

What a full disk does: running plugins go on; output that cannot be
written to `plugin.log` is dropped, and a line in the log says how much
once there is space. A plugin whose files are in place also starts. One
that needs space to start (a new configuration copied to its work folder,
say) is in `backoff` with the detail `the disk is full or read-only` and is tried
again every 5 seconds, without counting as a crash or, on probation, as a
reason to roll back. A disk without free inodes, or read-only after an
error, is treated the same; a plugin that starts then runs without its log.

`run` reads the manifest of `current` with the link resolved, so a running
plugin's files never change under it. Once a second it checks the links:
when `current` names another version, only that plugin is stopped and
started on the new version; a new slot is started. A topic no running
plugin had is created when the version that declares it is applied. A
version that would change an existing topic's `record_size`, or that
conflicts with another plugin, is not applied: the daemon logs
`not applied` once and keeps the running version (a shared ring cannot be
resized under its readers; restart edgeslotd to apply it). Topics are not
removed while running: a ring nobody uses keeps its memory until
edgeslotd restarts.

## Health and rollback

A version that `run` switches to is on probation. Its manifest says when
it counts as healthy:

```toml
[health]
ready_seconds = 10   # must complete Hello on its control socket in time; 0 (default): not required
stable_seconds = 30  # must run this long without a crash (default 30)
```

If it crashes during probation, or does not say Hello in time, `run`
points `current` (and `previous`) back at the version it replaced, starts
that again, and removes the failed version. A failed version is not tried
again until it is installed again. Every outcome is written to the slot's
`update.json`, e.g.

```json
{"event": "rolled_back", "tried": "2.0", "running": "1.0", "reason": "crashed (Some(Code(3)))", "unix_time": 1796342400}
```

`event` is `ok` (probation passed), `rolled_back` or `not_applied` (the
version cannot be applied live, see above; `current` is set back too).
Probation is held in memory: if edgeslotd itself restarts during it, the
new version is kept as is.

## Updating the runtime

edgeslotd is installed like a plugin, into its own root, and the service
starts it through the `current` link (example: `packaging/edgeslotd.service`):

```sh
edgeslotd pack rt/ -o edgeslotd.slot --sign release.key --bin ...   # rt/slot.toml: name = "edgeslotd"
edgeslotd install edgeslotd.slot --root /var/lib/edgeslot/runtime
```

`run ... --runtime-root <dir>` checks that link once a second. For a new
version it first runs `<new> --version`, which must answer `edgeslotd ...`
within 10 s; if not, `current` goes back and the plugins are not touched
(`update.json`: `not_applied`). Otherwise it writes a trial file, stops
the plugins and `execve`s the new binary with the same arguments, so the
pid stays and the service manager sees no exit. The new version counts its
start in the trial file. If it dies during its trial (`health.stable_seconds`
of the runtime's slot.toml), the service manager starts it again, it sees
that it already started once on this trial, points `current` back at
`previous` and execs that (`rolled_back`). After the trial it is kept (`ok`).

The update agent updates itself the same way: its slot is
`edgeslot` under the same runtime root (`/usr/local/bin/edgeslot` links to
`current/edgeslot`), `edgeslot --version` answers `edgeslot ...`, and an
agent running with `--runtime-root` execs a newly installed version after
its round. With `--fleet`, a new agent stays only once a heartbeat reached
the server: one that does not within three rounds plus 10 s of its start
points `current` back at `previous` and execs that (`rolled_back`), as does
one that dies on trial.

Plugins are not handed over to the new process: they are stopped and
started again. The gap measured by `tests/runtime_update.rs` (last plugin
process gone until the new one runs) is printed as `MEASURE`; see the
STATUS handoff notes for numbers.
