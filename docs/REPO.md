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
with other content: a published version never changes. `repo promote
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
and `--runtime-root` for edgeslotd itself; `--want a,b` adds packages that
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
passed). `scripts/fleet_sim.py` plays this with 20 devices (`--vm armv7`
adds a device in an ARM VM that reports over HTTP).

On a new device, `install.sh --repo <url> --want meter` installs the
runtime and the tool, runs one round and sets up the agent as a service
(`packaging/edgeslot-agent.service` is the systemd unit it writes).
`edgeslotd run` starts with an empty slots folder and picks up what the
agent installs.

## Transport

`http://` is spoken by the tool itself; `https://` is handed to the
system `curl` (D-071), so the runtime stays free of a TLS stack and a
device without curl still works with http or a local folder. The index
signature, the hashes and the package signatures make a download safe
without TLS; TLS adds privacy and passes HTTPS-only proxies.

## OCI registries

Any OCI registry (Docker Hub, GHCR, Harbor, zot, `registry:2`) can hold
packages next to container images:

```sh
edgeslot push meter-1.0.0.slot ghcr.io/acme/meter:1.0.0
edgeslot pull ghcr.io/acme/meter:1.0.0 --install      # or @sha256:<manifest digest>
```

A package is stored as a single-layer OCI artifact: `artifactType`
`application/vnd.edgeslot.slot.v1`, the empty config, one layer of type
`application/vnd.edgeslot.slot.v1.tar` holding the `.slot` file as is,
and `io.edgeslot.name/.version/.arches` annotations. A reference without
a scheme means https; write `http://host:port/...` for a plain-HTTP
registry. Logins use the registry's token flow, anonymously or with
`EDGESLOT_REGISTRY_AUTH=user:password` (a token works as the password).

`push` refuses unsigned packages. `pull` refuses anything that is not an
Edgeslot artifact (a container image, an image index), checks the layer
against the size and digest in the manifest, then checks the package's
own signature against `--trust`, as for repositories. Tags have no serial,
so a registry can still hand out an older tag: pin `@sha256:` digests, or
use a repository index where rollback protection matters.

## Index format

```text
edgeslot-index 1
serial 7
meter 1.2.0 stable aarch64,armv7,x86_64 48128 <sha256> pkgs/meter-1.2.0.slot
```

Fields: name, version, channel, architectures, size, SHA-256, path inside
the repository (relative, no `..`). Versions compare by their `.`/`-`/`+`
parts, numbers numerically.
