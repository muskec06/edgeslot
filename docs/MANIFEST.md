# slot.toml reference

Every plugin folder holds a `slot.toml`. The runtime reads it to know how
to start the plugin and what it may use; nothing outside the manifest is
opened for the plugin. Unknown fields are errors (a typo never silently
widens or narrows access). `edgeslotd check <folder>` validates every
manifest in a folder and the set as a whole.

## A complete example

<!-- doc-check expect=1 manifest\(s\), 0 error\(s\), 0 warning\(s\) -->
```sh
mkdir -p slots/meter
cat > slots/meter/slot.toml <<'EOF'
name = "meter"                  # unique; a-z, 0-9, '-'
version = "1.2.0"
exec = "meter"                  # relative to this folder, or absolute
args = ["--poll-ms", "1000"]
strict = false                  # true: refuse to run without the full sandbox

[limits]
memory_mb = 16                  # cgroup memory.max
cpu_percent = 20                # share of one core

[needs]
serial = [{ path = "/dev/ttyS1", baud = 9600 }]
i2c = [{ bus = 2, addresses = [0x48] }]
gpio = [{ chip = "gpiochip0", lines = [17], direction = "output" }]
connect = ["127.0.0.1:1883"]    # TCP peers the runtime dials for the plugin
read = ["/etc/meter"]           # extra read-only paths
write = ["/var/log/meter"]      # extra writable paths
net = "none"                    # none | local | open

[[publish]]
topic = "meter/values"
record_size = 24                # bytes per record, fixed

[health]
ready_seconds = 5               # Hello within 5 s after start
stable_seconds = 30             # 30 s without a crash after an update
EOF
printf '#!/bin/sh\nexec sleep 3600\n' > slots/meter/meter && chmod +x slots/meter/meter
edgeslotd check slots
```

## Top level

| Field | Type | Default | Meaning |
| --- | --- | --- | --- |
| `name` | string | required | 1–64 characters of `a-z`, `0-9`, `-`, starting with a letter. Unique among the plugins of one runtime. Names the log (`<state-dir>/<name>/plugin.log`) and the install slot. |
| `version` | string | required | Free form, not empty. Installs keep versions side by side (`slots/<name>/<version>`). |
| `exec` | string | required | The executable. A relative path is resolved against the manifest's folder. Any language: a binary, or a script with a `#!` line. In a package it is a path inside the package; `${ARCH}` in it is the architecture installed (`edgeslot import` uses `arch/${ARCH}/usr/local/bin/postgres` for a program that finds its install tree next to its folder). |
| `args` | list of strings | `[]` | Command-line arguments. `${SLOT_DIR}` is replaced by the plugin's folder (absolute) and `${ARCH}` by the architecture of its executable, so files the package ships can be named although the plugin starts in its work folder. |
| `env` | table of strings | `{}` | Environment variables (`[env]`, `KEY = "value"`); `${SLOT_DIR}` and `${ARCH}` are replaced as in `args`. Names are letters, digits and `_`; `PATH`, `HOME`, `TMPDIR` and `EDGESLOT_*` are set by the runtime and refused here. Nothing else from the runtime's environment reaches the plugin. |
| `work_dirs` | list of strings | `[]` | Folders created in the plugin's work folder (its `$HOME` and current folder) before each start, owned by the plugin's user: relative paths of letters, digits, `.`, `_`, `-`. `edgeslot import` lists an image's volumes here. |
| `exec_files` | list of strings | `[]` | Package files (paths in the plugin's folder, `${ARCH}` replaced by the installed architecture) installed executable, besides `exec`: data files are otherwise installed read-only (0644), and the tar modes are not signed. `edgeslot import` lists the bundled loader a patched program names as its interpreter. |
| `after` | list of strings | `[]` | Plugins of the same runtime that must be ready before this one starts (state `waiting` until then). Unknown names and cycles are refused. Only the first start waits: a restart after a crash does not, and a crash of a plugin in the list does not restart this one. `edgeslot import --after <name>` writes it. |
| `after_timeout` | integer (seconds) | `60` | How long the first start waits for the plugins in `after`. Then a warning is logged and the plugin starts anyway. `0` waits forever. While waiting, the run file's detail reads `waiting for <names> (N s of T s)`. |
| `ready_port` | integer | none | TCP port on 127.0.0.1 that is open once this plugin is ready, for plugins `after` it (an imported server says no Hello). Needs `net = "local"` or `"open"`. Without it a plugin is ready on Hello when `health.ready_seconds` is set, else once started; `[init]` running does not count. `edgeslot import` writes the image's first exposed TCP port (`--ready-port <port>\|none` overrides it); `import-compose` writes only the healthcheck's port or the first published one. |
| `strict` | bool | `false` | When the kernel cannot enforce part of the sandbox (Landlock, seccomp), `false` starts the plugin with a warning, `true` refuses to start it. |

## `[limits]`

| Field | Type | Default | Meaning |
| --- | --- | --- | --- |
| `memory_mb` | integer > 0 | none | Memory limit (cgroup v2 `memory.max`). Over it, the kernel kills the plugin and the runtime restarts it. |
| `cpu_percent` | 1–100 | none | Share of one CPU core (cgroup v2 `cpu.max`). |

Limits use a cgroup v2 group per plugin. Without cgroup v2 the runtime
warns once and limits memory with `RLIMIT_DATA` only (no CPU limit);
`edgeslotd features` tells what this machine has.

## `[needs]`: devices and access

The runtime opens each device itself and hands the plugin an open file
descriptor (see [PROTOCOL.md](PROTOCOL.md)); the plugin never sees `/dev`.
Two plugins cannot claim the same serial port, I2C address or GPIO line.

| Field | Type | Meaning |
| --- | --- | --- |
| `serial` | list of `{ path, baud, at }` | Serial ports. `path` under `/dev/`, `baud` > 0. The fd arrives configured: raw mode, the given speed, exclusive. With `at` (a path under `/dev/`, at most 8): no fd; the device appears at `at` in the plugin's private `/dev` and the program opens and configures it itself, as in Docker (`baud` may be left out). Needs a private `/dev` (root, or user namespaces that may mount); a root runtime adds the device's group to the plugin's. |
| `i2c` | list of `{ bus, addresses }` | I2C bus number and the 7-bit addresses the plugin may talk to (not empty). |
| `gpio` | list of `{ chip, lines, direction }` | A gpio chip name (`gpiochip0`), line offsets (not empty), `direction` `"input"` (default) or `"output"`. The fd is a line request for exactly those lines. |
| `connect` | list of `"host:port"` | TCP peers. The runtime connects on the plugin's behalf and passes the socket, so the plugin needs no network access of its own. |
| `read` | list of absolute paths | Extra paths the plugin may read (Landlock). System folders are always readable. |
| `write` | list of absolute paths | Extra paths the plugin may write. Its own work folder (`$HOME`) is always writable. |
| `net` | `"none"`, `"local"`, `"open"` | The plugin's own sockets. `none` (default): no IPv4/IPv6 sockets, and as root an empty network namespace. `open`: normal networking. `local` is currently the same as `open`; prefer `connect`. |
| `engine` | absolute path | A container engine's API socket (container-run). With a private `/dev` the runtime binds it at `/dev/engine.sock`, so folder modes on the way (podman keeps `/run/podman` 0700) do not matter; the plugin reads the path from `EDGESLOT_ENGINE_SOCKET`. The socket's own mode still applies: a root runtime adds the socket's group (not root's) to the plugin's, so give the socket a group (podman.socket `SocketGroup=`). Access to the engine is access to the host. |
| `bind_low_ports` | bool | Bind ports below 1024 (`false` by default). The plugin keeps `CAP_NET_BIND_SERVICE` as an ambient capability after the runtime switches to its user, and no other capability. Only with `net = "open"`. `edgeslot import` sets it for an image that exposes such a port. |

## `[[publish]]` and `[[subscribe]]`: topics

Each entry is `{ topic, record_size }`. A topic name is up to 128
characters of `a-z`, `0-9`, `-`, `_`, `/`; `record_size` is 1–65536 bytes
and must match between the publisher and every subscriber. Each topic has
exactly one publisher. A subscriber whose topic no plugin publishes is a
warning (the publisher may be installed later), a size mismatch an error.
A plugin may only open the topics listed here.

## `[health]`: updates and rollback

Used when a new version is installed under a running runtime (see
[PACKAGE.md](PACKAGE.md)).

| Field | Type | Default | Meaning |
| --- | --- | --- | --- |
| `ready_seconds` | 0–3600 | `0` | The new version must say Hello on its control socket within this time. `0`: not required (plugins that do not use the protocol). |
| `stable_seconds` | 0–3600 | `30` | The new version must run this long without exiting. |

A version that fails either check is replaced by the previous one, and
the reason is written to `slots/<name>/update.json`.

## `[fleet]`: values for the fleet panel

| Field | Type | Default | Meaning |
| --- | --- | --- | --- |
| `preview` | list of strings | `[]` | Keys (1-32 of letters, digits, `_`, `-`, `.`; at most 16) of the plugin's latest values the fleet agent may send with its heartbeat, shown on the device page as "Live data". |

With `preview` set the runtime puts `EDGESLOT_PREVIEW` in the plugin's
environment: a file in its work folder (`.edgeslot-preview.json`) where
the plugin keeps a JSON object of its latest values, rewritten now and
then (write a temporary file and rename it; every few seconds is plenty,
the heartbeat comes every few minutes). The agent reads it without
following links, at most 8 KiB, and sends only the declared keys whose
values are numbers, booleans or strings (cut to 64 characters). Nothing
goes the other way: the panel cannot write to the field. A key ending in
a unit suffix (`_kwh`, `_kw`, `_w`, `_v`, `_a`, `_hz`, `_c`, `_pct`, ...)
is shown with that unit. `modbus-reader` writes its points' last good
values (`--point energy_kwh:holding:256:f32`). An older runtime refuses
a manifest with `[fleet]`.

## `[init]`: once, before the first start

What an image's entrypoint did for an empty data folder (`initdb`):

```toml
[init]
exec = "arch/${ARCH}/usr/local/bin/initdb"   # as `exec`: a path in the plugin's folder
args = ["-U", "postgres"]                      # `${SLOT_DIR}`/`${ARCH}` replaced as in `args`
```

The runtime runs it in the plugin's sandbox, as its user, in its work
folder and with its `[env]`, before the plugin's first start. When it
exits 0 the runtime writes `<state-dir>/<name>/init.done` and starts the
plugin; when it fails it is retried with the plugin's restart backoff and
the plugin does not start. Later starts and new versions skip it while
`init.done` exists (delete it, with the data, to start over). In a
package, `exec` must be listed in `exec_files`. `edgeslot import --init
"<command in the image>"` writes this table.

## `[[mount]]`: image paths in the plugin's view

A program built with absolute paths (nginx: `/etc/nginx/nginx.conf`,
`/var/log/nginx`, `/run/nginx.pid`; postgres: `/run/postgresql`) can see
package files and work folders at those paths, in its private mount
namespace. Nothing changes on the host.

```toml
[[mount]]
target = "/etc/nginx"          # absolute; not /, not under /proc, /sys, /dev
source = "files/etc/nginx"     # a package path: read-only

[[mount]]
target = "/var/log/nginx"
work = "img/var/log/nginx"     # a folder in the work folder (created): writable

[[mount]]
target = "/run"
tmpfs = true                   # a private tmpfs the plugin's user may write
```

Each entry has exactly one of `source`, `work` or `tmpfs = true`. A target
that does not exist is created inside a small tmpfs laid over its deepest
existing ancestor; every entry of that ancestor is mounted back, so the
plugin still sees `/etc/passwd` next to a new `/etc/nginx`. A target that
needs a tmpfs over `/` itself is refused. `tmpfs = true` over an existing
folder keeps its entries visible, read-only. Landlock rules follow the
mounts: read for `source`, read and write for `work` and `tmpfs`.

A runtime running as root mounts in the plugin's mount namespace. A
runtime that is not root gives each plugin with mounts a user namespace of
its own, where only the runtime's user is mapped: the child mounts there
before it execs the plugin, which then runs as that user without any
capability (Landlock and seccomp as usual). Sources are opened in the
child and must be the inode the runtime resolved; shadows are owned by the
runtime's user and made read-only once filled. Where user namespaces may
not mount (`edgeslotd features`: `user_namespace_mount` false; see
`userns_limits`, e.g. Ubuntu's `apparmor_restrict_unprivileged_userns=1`),
the plugin does not start and the error says so.

When the runtime's user has a range in `/etc/subuid` and `/etc/subgid`
and `newuidmap`/`newgidmap` are installed (package `uidmap`), a runtime
that is not root gives every plugin an id of that range (kept in
`<state>/<name>/subid`), with or without mounts: the child enters a user
namespace of its own, the helpers map the plugin's id and the runtime's
own, the child hands the work folder, its `work_dirs` and its output pipe
to the plugin's id (folders: owner the plugin, group the runtime, 0770, so
the runtime can still prepare and delete them) and switches to that id
before exec. Without a range, plugins run as the runtime's user as before;
`edgeslotd features` (`subuid`) and the start warning say which applies
(D-109). Where user namespaces may mount, a runtime that is not root also
gives every plugin a private `/dev` there (only null, zero, full, random,
urandom, a private `/dev/shm` and the fd links), with or without a subuid
range: the child maps the runtime's own user in a namespace of its own
(about 0.4–0.6 ms more per start on the x86 container; faz-11/03, D-113).
`edgeslotd features` reports it as `private_dev`. On Ubuntu 24.04 with
`apparmor_restrict_unprivileged_userns=1` (GitHub's arm64 runner, measured
in faz-11/05) the helpers write the maps but the child may not switch ids
there: the runtime falls back to plugins running as its own user with
`/dev` visible, says so in two start warnings and in `features.subuid`,
and plugins with `[[mount]]` do not start. `scripts/install.sh` installs and loads the AppArmor profile `packaging/apparmor/edgeslotd` where `/etc/apparmor.d` exists: it allows `userns` for the installed `edgeslotd` and confines nothing else (Ubuntu's own form for crun or chrome; D-117). For a binary elsewhere, `sudo sh scripts/apparmor_load.sh <path>` loads it as `edgeslotd-local`. Measured on GitHub's arm64 runner (faz-12/03, a cloud VM, not a board): without the profile the fallback above; with it plugins get ids of the range, a private `/dev` and `[[mount]]`s, and nginx runs under a runtime that is `nobody`. Files a plugin wrote as the runtime's user before it got an id
stay the runtime's: give them over with `chown` once. Ports below 1024 still
need root (`bind_low_ports`) or a lowered
`net.ipv4.ip_unprivileged_port_start`. `edgeslot import --mounts` writes these tables
for the folders the program's text names under `/etc`, `/var/log`,
`/var/cache`, `/var/lib` and `/run`, instead of rewriting paths.

## `[[link]]`: symbolic links made at install

A package's tar never carries links (they would not be covered by the
signature). Links are listed in the manifest instead, so they are signed,
and made after the package's files when it is installed:

```toml
[[link]]
path = "files/var/log/nginx/access.log"   # in the plugin's folder
target = "/dev/stdout"                    # the line goes to plugin.log
```

`target` is either relative and stays inside the plugin's folder (resolved
from the link's own folder, `..` included), or one of `/dev/stdout`,
`/dev/stderr`, `/dev/null`, `/proc/self/fd/<n>`. Anything else, a link
inside another link, or a link with the name of one of the package's files
is refused by `pack`, `inspect` and `install`. The plugin's user owns its
output pipe, so it may open `/dev/stdout` again by name.

`edgeslot import --mounts` keeps the links of a mounted image folder when
every link in it can be carried: nginx's `/var/log/nginx` then becomes a
read-only `source` mount with its two log links, and its logs reach the
plugin's log instead of growing in the work folder. A link out of the
mounted folder (nginx's `/etc/nginx/modules -> ../../usr/lib/...`) is left
out, with a note.
