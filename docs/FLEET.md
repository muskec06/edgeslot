# Edgeslot fleet: the device side

A device can be managed by a fleet server: it enrolls once with a token,
reports its health in signed heartbeats and takes its desired state
(channel, pinned versions, rollouts, configuration) from the server's
answers. This document describes the device side, which is open source:
the `edgeslot agent`, `install.sh --fleet` and the protocol between them
and a server. The fleet server (`edgeslot-fleet`, with its operator API and
web panel) is a separate commercial product; its own documentation ships
with it.

The device never trusts the server with code: it installs only packages
signed by its own trust keys (`/etc/edgeslot/trusted`) and applies only
configuration signed by the server key it pinned.

## Installing a device

A fleet server serves, without sign-in, `GET /install.sh` (scripts/install.sh),
`GET /dist/<file>`, `GET /dist/keys/<name>.pub` (the repository keys) and
`GET /dist/fleet.env` (`repo=`, `channel=`, `key=` lines). For each
enrollment token the device installs with one command:

```
curl -fsSL https://fleet.example/install.sh | sudo sh -s -- \
  --fleet https://fleet.example --enroll-token ese_... \
  --server-key <hex of server.pub> [--name gw-01]
```

install.sh picks the architecture, checks every file against SHA256SUMS
and the runtime slot against the release signature, trusts the
repository keys the server names, installs the runtime and the agent
(each as a signed slot under `/var/lib/edgeslot/runtime`, so both update
themselves),
runs a first round (which enrolls the device) and sets up both services:
systemd with `Delegate=yes` for edgeslotd (cgroup v2 plugin limits),
OpenRC, or a printed command. The enrollment token is written to
`/etc/edgeslot/agent.env` (mode 600; systemd `EnvironmentFile`, OpenRC
`/etc/conf.d/edgeslot-agent`), never into the unit. `--prefix DIR`
installs into a folder (for images): the units are written, not enabled.
The release key comes with the release files (trust on first use); check
its fingerprint against a second source.

## Device identity

- On its first run the agent makes an Ed25519 key pair
  (`/etc/edgeslot/device.key`, mode 600; the same key file format as
  package signing keys) and enrolls with an enrollment token:
  `POST /api/v1/enroll` `{"token","public_key","name","arch","version"}`
  answers 201 `{"device","channel"}`. The device id is `d` and the first
  12 hex digits of the SHA-256 of the public key's hex text. The same key
  enrolling again (a reinstall) gets 200 and the same id without spending
  a use; an unknown, expired or used-up token gets 401 `enroll_token`.
- Every later request is signed: headers `X-Edgeslot-Device` (id),
  `X-Edgeslot-Time` (Unix seconds), `X-Edgeslot-Nonce` (8–64 letters and
  digits, new for every request) and `X-Edgeslot-Signature` (hex), an
  Ed25519 signature over `edgeslot fleet request v1\n` followed by
  `<method>\n<path>\n<time>\n<nonce>\n<sha256 hex of the body>`
  (`edgeslotd::sign::request_text`; a package or index signature can never
  pass as one). The server refuses a time more than 300 s from its own
  (401 `clock`), a bad signature or nonce (401 `signature`), an unknown
  device (404 `unknown_device`: enroll again) and a nonce that device used
  in the last 600 s (409 `replay`).
- The 401 `clock` answer carries the server's time for a board whose clock
  is wrong (no battery clock, no NTP): `X-Edgeslot-Time` and
  `X-Edgeslot-Time-Signature` (hex), an Ed25519 signature by the server key
  over `edgeslot fleet time v1\n` followed by `<device>\n<nonce>\n<time>`,
  the nonce being the refused request's. The agent checks it with the
  server key it keeps and sends its requests with that time from then on;
  it does not set the system clock. Over https the clock must still be
  right enough for the certificate to be valid.
- A revoked device gets 403 and stays listed.
- Devices only make outgoing requests (pull): they work behind NAT and
  firewalls and need no open port.

## Heartbeat

`POST /api/v1/devices/<id>/heartbeat`, signed, a JSON object:

```json
{"version": "0.1.0", "arch": "aarch64", "every": 10, "uptime": 3600, "mem_kb": 900,
 "plugins": [{"name": "meter", "version": "1.0.0", "state": "running", "restarts": 0, "last_exit": null}]}
```

`every` is the device's heartbeat interval in seconds. The answer is the
desired state: `{"device","channel","pins","labels","time"}`. A device is
offline after three missed intervals (at least 2 s each); a plugin whose
state is `failed` or `backoff` (edgeslotd's run.json) is a problem. Events: `device.online`,
`device.offline`, `device.version`, `plugin.problem`, `plugin.recovered`.
The device record is written to disk when something changes and at most
every 5 minutes otherwise.

`preview` (optional): `{plugin: {"values": {key: value}, "time"}}`, the
latest values of plugins that declare `[fleet] preview` (docs/MANIFEST.md),
`time` when the plugin wrote them. The server keeps the last one (32
plugins, 16 values each, numbers, booleans or strings up to 64
characters) and shows it as `preview` in `GET /api/v1/devices/<id>`; the
panel's device page has a "Live data" card (values older than three
heartbeat intervals are marked stale). The server keeps a short history of these values.

### Waiting for work

Between heartbeats an agent waits at the server:
`POST /api/v1/devices/<id>/wait` `{"timeout"?}`, signed like a heartbeat,
held up to 25 s and answered `{"wake":true}` as soon as there is
something for the device (a queued remote action, a log watch opened,
its record changed: pins, channel, labels, a rollout wave; any
configuration changed), else `{"wake":false}`. Woken, the agent runs a
round at once (at most one every 2 s); an agent that installed something
reports it at once too. So a restart asked in the panel reaches a device
with a 300 s heartbeat in about a second (0.55 s on x86 with edgeslotd).
A reverse proxy in front of the server must keep its read timeout above
25 s (nginx's default 60 s is fine).
An older server answers 404 and the agent sleeps as before.

## Agent

```
edgeslot agent --repo https://repo.example/edgeslot --fleet https://fleet.example \
    --enroll-token ese_... --every 60 --want meter
```

- `--fleet <url>`: the server (a path prefix of a reverse proxy is kept and
  signed). `--enroll-token` (or `EDGESLOT_ENROLL_TOKEN`) is needed only
  until the device is enrolled, and again if the server forgets it.
  `--device-key` defaults to `/etc/edgeslot/device.key`, made on the first
  run (mode 600). The device id is kept in the cache folder
  (`fleet-device`); the device name is `--device` or the host name.
- Every round: heartbeat first, then the update round with the answer:
  the server's channel (else `--channel`) and its pins (a pinned version
  is installed even when older than the running one; a version that
  failed on the device is still never installed again).
- When the server cannot be reached the agent keeps the last desired
  state (`fleet-desired.json` in the cache) and goes on updating from the
  repository; a revoked device gets 403 and changes nothing.
- The heartbeat body carries `trusted_keys` (ids of the release keys the
  device trusts) and `key_error` (why the repository's key list was not
  applied, or null; docs/REPO.md "Key list").
- The heartbeat body adds `disk_free_kb` and `disk_total_kb`: the disk
  the slots are on, or null; and `disk_files_free` and `disk_files_total`
  (inodes, null when the file system has no fixed number of them) and
  `disk_read_only` (true also when ext4 stopped writing after an error).
- The heartbeat body adds `mem_total_kb`, `channel`, `failed` (versions
  rolled back here) and per plugin `rss_kb` and `update` (the slot's last
  update event) to the fields above. The runtime version is the
  `edgeslotd` slot's under `--runtime-root`, else the agent's own;
  `agent` is the agent's version (its `edgeslot` slot's, else the
  binary's). Neither slot is listed among the plugins; `runtime` has one
  entry per slot, `{"edgeslotd"|"edgeslot": {version, update, tried,
  reason}}` from its `update.json` (kept to these fields, short strings).
- The runtime and the agent update like packages (`--runtime-root`, a
  pin or rollout of `edgeslotd` or `edgeslot`); a new agent stays only once
  it reached this server (docs/PACKAGE.md).

## Configuration

A config set is one file for one plugin (`plugin`, `file`), sent to the
devices a label selector picks. Each change is a new revision; a
rollback is a new revision with an older one's content, so a device never
goes to a lower revision. Where several sets name the same plugin and
file for a device, the one with the most selector labels (then the
newest) is in effect.

Revisions are signed with the server's own Ed25519 key
(`<data>/server.key`, made on the first start), over
`edgeslot fleet config v1\n` + `id\nplugin\nfile\nrev\nsha256(content)`.
The enrollment answer and every heartbeat answer carry its public key as
`server_key`; the agent keeps the first one it sees
(`<cache>/fleet-server.pub`, trust on first use) and refuses files signed
by any other. To leave nothing to the first answer, pin it before the
first contact: `edgeslot agent --server-key <hex>` (`install.sh
--server-key`), the hex of the server's `server.pub`; a different key kept
already is an error. The Enrollment page puts it in every install line
(`POST /api/v1/enroll-tokens` answers `server_key` with the token),
so a device installed from the panel trusts no other key from
its first contact on. An agent pointed at plain `http://` on another
machine warns at start: answers are not signed, so use https (a TLS proxy
in front of the server).

The heartbeat answer lists `configs`: `{id, plugin, file, rev, sha256,
signature}` for each set in effect, plus `content` while the device does
not report that revision yet. The agent checks the signature and digest,
writes `<root>/<plugin>/.config/<file>` atomically (folder 0750, file
0640, owned like the slot: no other plugin user can read it; the cached
heartbeat answer, which holds the content, is 0600) and rewrites the slot's
`config.stamp`; `edgeslotd run` sees the new stamp and restarts the
plugin, copying the slot's `.config/` files to `config/` in its work
folder (where it starts) each time it starts. The next heartbeat reports
`configs: {"<id>": {"plugin", "file", "rev", "state", "error"}}` with
state `applied`, `failed` (bad signature, changed server key, write
error) or `waiting` (the plugin is not installed yet). Files are text, at
most 64 KiB; the last 50 revisions are kept. A deleted set's file stays
on the devices.
