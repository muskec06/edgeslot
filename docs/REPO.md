# Package repositories

A repository is a folder of signed `.slot` packages with a signed index.
Serve it with any static HTTP server (nginx, `python3 -m http.server`, a
file share) or read it as a local folder. Devices install packages by
name with the `edgeslot` tool; the runtime (`edgeslotd`) itself never
touches the network.

```text
repo/
  index          package list (text, see below)
  index.sig      signature of index by the repository key
  pkgs/meter-1.2.0.slot
```

## Publishing

<!-- doc-check expect=meter 1.0.0 installed -->
```sh
edgeslotd keygen release                          # release.key + release.pub
mkdir -p meter && cat > meter/slot.toml <<'EOF'
name = "meter"
version = "1.0.0"
exec = "run.sh"
EOF
printf '#!/bin/sh\nexec sleep 3600\n' > meter/run.sh
edgeslotd pack meter -o meter-1.0.0.slot --sign release.key
edgeslot repo add repo meter-1.0.0.slot --sign release.key
# On the device: trust the key, then install by name from the server.
mkdir -p trusted && cp release.pub trusted/
python3 -m http.server -d repo 8931 >/dev/null 2>&1 &
sleep 1
edgeslot list --repo http://127.0.0.1:8931/ --trust trusted
edgeslot install meter --repo http://127.0.0.1:8931/ --trust trusted --cache cache --root slots
```

`repo add` refuses unsigned packages and a version that is already listed
with other content: a published version never changes. A version may be
published as several packages with disjoint architectures
(`edgeslot import --split`, or `edgeslotd pack` with one binary each): the
first keeps `pkgs/<name>-<version>.slot`, the others get their
architectures in the file name (`...-aarch64+armv7.slot`), and a device
downloads only the package for its own architecture. `repo promote
<folder> <name> <version> <channel>` moves a version between channels.
Every change rewrites the index with a higher `serial` and signs it.

## Installing

```sh
edgeslot install meter --repo http://repo.example/edge/     # newest for this machine
edgeslot install meter@1.0.0 --repo /mnt/usb/repo            # exact version, local folder
edgeslot fetch meter --repo http://repo.example/edge/        # download only, prints the path
```

Defaults: `--trust /etc/edgeslot/trusted`, `--cache /var/cache/edgeslot`,
`--root /var/lib/edgeslot/slots`, `--channel stable`. A running
`edgeslotd run /var/lib/edgeslot/slots` picks the new version up and
rolls it back if it fails its health check ([PACKAGE.md](PACKAGE.md)).

What is checked, in order:

1. `index.sig` is a valid signature of `index` by a trusted key (under its
   own domain: an index signature is never a package signature).
2. The index `serial` is not lower than one this device has seen from the
   same repository (an old index replayed by a mirror or an attacker would
   hide newer versions).
3. The downloaded file has the size and SHA-256 the index lists.
4. The package's own signature is valid for a trusted key, and its name
   and version are those the index lists.

Nothing reaches the cache under its final name before steps 3 and 4 pass.
An interrupted download stays as `<sha256>.part` and is resumed with an
HTTP range request next time.

## Channels

Each version is in one channel. A device on `stable` sees `stable`
versions; a device on `canary` sees `canary` and `stable` versions and
takes the newest. Publish to `canary`, watch those devices, then
`repo promote ... stable`.

## Pull updates

`edgeslot agent` keeps a device up to date on its own:

```sh
edgeslot agent --repo http://repo.example/edge/ --channel canary --every 300 \
    --runtime-root /var/lib/edgeslot/runtime --report /mnt/reports
```

Every round (every `--every` seconds, plus up to 10 % so devices spread
out) it reads the index, and for each package on the device (`--root`,
and `--runtime-root` for edgeslotd and the agent itself, docs/PACKAGE.md;
`--want a,b` adds packages that
are not there yet) installs the newest version of its channel. The
running `edgeslotd run` applies it and rolls it back if it fails its
health check; the agent reads that from the slot's `update.json`, writes
the version to `agent-skip` in its cache and never installs it again (a
fixed, newer version still comes). `--once` runs one round, e.g. to
provision a device before `edgeslotd run` starts.

After each round the agent writes `agent-report.json` in its cache and,
with `--report`, `<device>.json` to a folder (a shared mount) or with an
HTTP `PUT` to a URL: running version, `previous`, last update event and
failed versions of each package. Staged rollout uses these reports:

```sh
edgeslot repo add repo meter-1.3.0.slot --channel canary --sign release.key
# ... canary devices update and report ...
edgeslot repo promote repo meter 1.3.0 stable --sign release.key --reports /mnt/reports --min-ok 4
```

`promote --reports` refuses when any device rolled the version back, or
when fewer than `--min-ok` devices (default 1) run it healthy (probation
passed). With `--max-restarts N` it also refuses when a device reports
more than N restarts of that version: one that passed probation and then
keeps crashing. `scripts/fleet_sim.py` plays this with 20 devices (`--vm armv7`
adds a device in an ARM VM that reports over HTTP).

### Report format

`<device>.json` (about 1 KB with two slots):

```json
{
  "device": "dev03", "channel": "canary", "unix_time": 1764950000,
  "slots": [{
    "name": "meter", "running": "1.3.0", "previous": "1.1.0",
    "status": {"event": "ok", "tried": "1.3.0", "running": "1.3.0", "reason": "", "unix_time": 1764949990},
    "run": {"version": "1.3.0", "state": "running", "detail": "", "pid": 4242,
            "restarts": 2, "restarts_total": 5, "last_exit": "code 3",
            "rss_kb": 1180, "started_unix": 1764949998, "unix_time": 1764950000}
  }],
  "failed": [["meter", "1.2.0"]], "installed": [], "errors": [],
  "trusted_keys": ["08506dc07e49eb64"]
}
```

`status` is the slot's last update event (`update.json`, written by
`edgeslotd run` when it keeps or rolls back a version). `run` is
`run.json`, which `edgeslotd run` writes into each installed slot:
`state` (running, backoff, done, failed, stopped; `detail` says why it
failed), `restarts` of the running version since it was loaded,
`restarts_total` since edgeslotd started, `last_exit` (`code N`,
`signal N`, `oom`), the main process's resident memory and start time.
It is rewritten when any of these but memory changes, otherwise once a
minute, without fsync (flash wear). Either is `null` when absent.

On a new device, `install.sh --repo <url> --want meter` installs the
runtime and the tool, runs one round and sets up the agent as a service
(`packaging/edgeslot-agent.service` is the systemd unit it writes, closed
down as [SECURITY.md](SECURITY.md#the-services) says).
`edgeslotd run` starts with an empty slots folder and picks up what the
agent installs.

## Delta downloads

`repo add` also writes `pkgs/<file>.chunks`: the package cut into
content-defined chunks (a rolling hash, about 64 KiB each, so a change
moves only the chunks around it), one SHA-256 and length per line. The
cache keeps a list for each package it holds. A new version is assembled
from the chunks the cache already has plus HTTP byte ranges for the rest,
then checked like any download (size and SHA-256 from the signed index,
the package signature); the lists themselves are not signed, a wrong one
only costs a whole download. When more than 70 % of the bytes are missing,
when the server ignores ranges or when the result does not verify, the
agent downloads the whole file. After each round the agent removes cached
packages of versions that are neither running nor `previous`.

Measured with `scripts/delta_measure.py` (raw data:
`results/2026-12-05-delta-download.json`; packages carry three
architectures):

| Pair | New package | Sent | Saved |
| --- | --- | --- | --- |
| nats 2.10.21 → 2.10.22 (Go, static) | 42.8 MB | 42.8 MB | 0 % (+28 KB list) |
| node-exporter 1.8.1 → 1.8.2 (Go, static) | 59.5 MB | 59.5 MB | 0 % |
| mosquitto 2.0.18 → 2.0.20 (musl) | 18.1 MB | 18.1 MB | 0 % |
| fluent-bit 3.1.9 → 3.1.10 (glibc) | 199.1 MB | 126.0 MB | 37 % |
| nats 2.10.22, new version number only | 42.8 MB | 0.19 MB | 99.6 % |

A recompiled Go program differs almost everywhere (addresses shift), so
its chunks do not match; shared libraries, data files and manifest-only
changes do.

With one package per architecture (`--split`, measured with
`delta_measure.py --split`, raw data `results/2026-12-05-delta-split.json`)
an x86_64 device downloads:

| Pair | Three architectures, delta | Own architecture, delta |
| --- | --- | --- |
| nats 2.10.21 → 2.10.22 | 42.8 MB | 14.8 MB |
| node-exporter 1.8.1 → 1.8.2 | 59.5 MB | 20.5 MB |
| mosquitto 2.0.18 → 2.0.20 | 18.1 MB | 6.4 MB |
| fluent-bit 3.1.9 → 3.1.10 | 126.0 MB | 42.6 MB |
| nats 2.10.22, new version number only | 0.19 MB | 0.15 MB |

## Transport

`http://` is spoken by the tool itself; `https://` is handed to the
system `curl`, so the runtime stays free of a TLS stack and a
device without curl still works with http or a local folder. The index
signature, the hashes and the package signatures make a download safe
without TLS; TLS adds privacy and passes HTTPS-only proxies. curl's reply is streamed from its stdout into the download (or the
range being assembled), never staged in a temporary file.

## OCI registries

Any OCI registry (Docker Hub, GHCR, Harbor, zot, `registry:2`) can hold
packages next to container images:

```sh
edgeslot push meter-1.0.0.slot ghcr.io/acme/meter:1.0.0
edgeslot pull ghcr.io/acme/meter:1.0.0 --install      # or @sha256:<manifest digest>
```

A package is stored as an OCI artifact: `artifactType`
`application/vnd.edgeslot.slot.v1`, the empty config, a layer of type
`application/vnd.edgeslot.slot.v1.tar` holding the `.slot` file as is, a
second layer of type `application/vnd.edgeslot.chunks.v1` holding its
chunk list (for delta downloads; artifacts without it still pull), and
`io.edgeslot.name/.version/.arches` annotations. A reference without
a scheme means https; write `http://host:port/...` for a plain-HTTP
registry. Logins use the registry's token flow, anonymously or with
`EDGESLOT_REGISTRY_AUTH=user:password` (a token works as the password).

`push` refuses unsigned packages. `pull` refuses anything that is not an
Edgeslot artifact (a container image, an image index), checks the layer
against the size and digest in the manifest, then checks the package's
own signature against `--trust`, as for repositories. Tags have no serial,
so a registry can still hand out an older tag: pin `@sha256:` digests, or
use a repository index where rollback protection matters. `pull` downloads
like a repository fetch: into `--cache`, from cached chunks plus
byte ranges of the blob when the manifest has a chunk list layer, and an
interrupted download resumes from its `.part`; the output says `(delta)`
or `(resumed)`.

### A registry namespace as a repository

A registry namespace can hold a whole repository, signed index included,
so devices and the agent need no separate HTTP server:

```sh
edgeslot repo add oci://ghcr.io/acme/edge meter-1.3.0.slot --channel canary --sign release.key
edgeslot repo promote oci://ghcr.io/acme/edge meter 1.3.0 stable --sign release.key --reports /mnt/reports
edgeslot agent --repo oci://ghcr.io/acme/edge --channel canary --want meter
```

`oci://` means https; write `oci+http://host:port/ns` for a plain-HTTP
registry. The index and its signature are the two layers of the artifact
`<ns>/edgeslot-index:latest` (type `application/vnd.edgeslot.index.v1`),
replaced in one manifest write, so a reader sees the old pair or the new
one. Each package is `<ns>/<name>:<version>` (a split version:
`<version>-<arches>`), and `repo add`/`promote` move the tag
`<name>:<channel>` along, so `edgeslot pull <ns>/meter:stable` follows the
channel. Devices still go by the signed index: its serial protects them
against an older index put back, which a tag alone cannot. Downloads from
a registry work as from an HTTP repository: a delta reads the
package's chunk list layer and fetches the missing chunks as byte ranges
of the package blob, and an interrupted download resumes with a range.
Measured against `registry:2` (`delta_measure.py --oci --split`, raw data
`results/2026-12-05-delta-oci.json`, bytes on the wire with HTTP heads):
the same savings as over HTTP, about 2 KB more per version (fluent-bit
3.1.9 → 3.1.10: 42.6 of 70.6 MB, 39.7 % saved; a manifest-only change:
157 KB of 14.8 MB, 98.9 % saved).
`scripts/fleet_sim.py --oci` runs the staged rollout against `registry:2`.

## Key list

A repository folder can carry a signed list of the keys its devices should
trust (`keys`, signature `keys.sig` under its own domain):

```text
edgeslot-keys 1
serial 2
trust <public key hex> [comment]
revoke <public key hex> [comment]
```

`edgeslot repo keys <repo> [--add-key new.pub]... [--revoke-key old.pub]...
--sign <key>...` writes the next list (cumulative: every key trusted and
every key revoked so far, `serial` one higher), signed by every `--sign`
key; an existing list must be signed by one of them, and a revoked key is
never trusted again. The agent reads the list before the index on every
round, checks it against the keys it trusts now, refuses one older than it
applied (`<cache>/repos/<id>/keys-serial`), writes new keys into its
`--trust` folder as `<key id>.pub`, lists revoked keys in the folder's
`revoked` file and removes their `.pub` files; a list that would leave no
trusted key is not applied. A trusted key is revoked only by a list that
the key itself signed, or one that introduced it by such a list, or one it
introduced (the trust folder's `introduced` file): another trusted key,
say a package repository's own, cannot take the release key away. The
report and the fleet heartbeat carry `trusted_keys` (key ids); a list that
was refused, or is gone after one was applied, is an error of the round
and of the report (`key_error` in the heartbeat). A repository that never
had `keys` changes nothing.

In a registry namespace (`edgeslot repo keys oci://ghcr.io/acme/edge ...`)
the list and its signature are the two layers of
`<ns>/edgeslot-index:keys` (type `application/vnd.edgeslot.keys.v1`),
replaced in one manifest write. It is a tag next to the index, not a
registry repository of its own, so whoever can read the index can read
the list: a separate one could be private or missing, and registries
answer both with the same "denied". A registry cleanup rule must keep the
tags `latest` and `keys` of `edgeslot-index`. Agents older than this ignore
the list in a registry: update them before a handover there
(`trusted_keys` in the report shows who applied it).

`--sign` may be given several times to `repo add` and `repo
promote` too: the index then carries one signature line per key. The
handover steps are in docs/SECURITY.md ("Release keys").

## Index format

```text
edgeslot-index 1
serial 7
meter 1.2.0 stable aarch64,armv7,x86_64 48128 <sha256> pkgs/meter-1.2.0.slot
```

Fields: name, version, channel, architectures, size, SHA-256, path inside
the repository (relative, no `..`). An index where a version is listed
more than once (disjoint architectures, one channel) starts
`edgeslot-index 2`; tools older than that refuse it instead of picking a
package at random, and every other index stays `edgeslot-index 1`. Versions compare by their `.`/`-`/`+`
parts, numbers numerically.
