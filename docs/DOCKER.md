# Docker images as Edgeslot packages: what converts

Measured with `scripts/docker_survey.py` on 26 images common at the edge
(2026-12-04, linux/amd64; raw data:
`results/2026-12-04-docker-survey.json`). For each image the script
exports the file system and follows the command line past PID-1 helpers
(`tini`) and entrypoint shell scripts that `exec` their argument, to the
program that actually runs, then reads its ELF header.

## Result

| Class | Count | Images |
| --- | --- | --- |
| static | 13 | nats, telegraf, vector, node-exporter, blackbox-exporter, pushgateway, victoria-metrics, influxdb 2, prometheus, loki, caddy, traefik, coredns |
| musl-dynamic | 5 | mosquitto, redis, edgex core-data, postgres, nginx |
| glibc-dynamic | 2 | fluent-bit, promtail |
| interpreted | 6 | rabbitmq (Erlang), hivemq (Java), node-red, zigbee2mqtt (Node.js); nanomq and grafana (see below) |

18 of 26 (69 %) run a native static or musl program: those convert
(D-068; glibc added later, D-080). nanomq and grafana start through a shell script with no
argument, so the survey stops there; the program inside is native (C with
musl, Go), so they convert with a hand-written `exec`. The other four
interpreted images need their runtime (Erlang, JVM, Node.js) and stay on
the podman-plugin path (D-060). The two glibc programs convert with the
image's glibc and loader bundled (faz-5/02, D-080) when the glibc is 2.33
or newer: fluent-bit 3.1 and promtail 3.4.2 do, promtail 3.0.0 does not.

Architectures: 16 of the 19 images whose registry listing could be read
offer armv7 or armv6 (the other 7 listings failed under Docker Hub's
anonymous rate limit). Ten convertible images were confirmed to have arm
builds; a package gets one binary per architecture, as now.

## What the images expect, and the slot.toml it maps to

| Docker | Seen in | slot.toml / runtime |
| --- | --- | --- |
| `Entrypoint` + `Cmd` | all | `exec` = the program found above, `args` = the rest. Entrypoint scripts are dropped (8 images wrap the program in `docker-entrypoint.sh` for env defaults, `chown` and first-run setup); the importer prints what the script did so the args can be completed by hand. |
| `tini` / `dumb-init` as PID 1 | 2 | dropped: edgeslotd already reaps and restarts the plugin. |
| `Env` | 16 of 26 set more than PATH | `[env]` (faz-4/07); a value naming a file of the image is carried into the package (faz-6/05). |
| `User` | 18 run as root (no USER) | ignored: edgeslotd runs every plugin as its own unprivileged user. |
| `ExposedPorts` | 24 | `net = "open"` (servers listen on their own sockets; `connect` is outbound only). Ports below 1024 (nginx 80, caddy 80/443, traefik 80, coredns 53) add `bind_low_ports = true`: the plugin keeps CAP_NET_BIND_SERVICE only (faz-7/03). |
| `Volumes`, `WorkingDir` | 7 declare data volumes | the plugin's `$HOME` is writable; the data path goes into the args (`--dir`, `--data-dir`, config file) or into `write = [...]`. Absolute image paths such as `/mosquitto/data` do not exist on the device. |
| image files besides the program (configs, CA bundles, `/usr/share/...`) | most | copied into the package and reached through relative paths or `read`; the importer copies the program's own folder tree only on request. |
| musl / glibc shared libraries | 5 / 2 | bundled with the image's loader (`ld-musl-*.so.1`, `ld-linux-*.so.*`) under `arch/<arch>/`; the program's interpreter is patched to that loader (faz-7/05a). |
| licenses | all | the image's license files (`/usr/share/licenses`, `LICENSE*` near the program) go into the package; the importer warns. |

## Scope for 07 (`edgeslot import`)

- Static programs first (13 images), then musl-dynamic with the bundled
  loader (5); refuse glibc and interpreted images with a clear error that
  names the class.
- Add `[env]` to the manifest (decision D-074, with MANIFEST.md and tests).
- Generate a draft slot.toml: exec, args, env, `net = "open"` when ports
  are exposed, a `# volumes:` comment per declared volume.
- Measure at least three conversions against the same image in Docker:
  nats (static), node-exporter (static), mosquitto (musl).

## `edgeslot import`

```sh
edgeslot import mirror.gcr.io/library/nats:2.10-alpine -o nats.slot --sign release.key
edgeslot import quay.io/prometheus/node-exporter:v1.8.2 -o ne.slot --sign release.key --read /sys --read /proc
docker save my/image:1 -o image.tar && edgeslot import image.tar -o image.slot --sign release.key
```

Registry pulls wait out a rate limit or a busy registry (HTTP 429/503):
up to 4 retries, as long as `Retry-After` says (at most 60 s) or 2, 4, 8,
16 s; then the error names the limit. Docker Hub counts anonymous pulls
per address: log in with `EDGESLOT_REGISTRY_AUTH=user:token` (also used
for the token request) or pull through a mirror (`mirror.gcr.io/library/...`).
`EDGESLOT_BLOB_CACHE=<folder>` keeps downloaded blobs and manifests by
digest, checked by hash on reuse: a second import of the same image asks
the registry only for its tag (D-126). A cache hit marks the entry used;
`edgeslot cache prune [--dir <folder>] [--max-mb N] [--older-than 7d]`
removes the least recently used entries first, those unused for the given
age and then more until the cache fits in N MB. With
`EDGESLOT_BLOB_CACHE_MAX_MB=N` every import prunes to that size on its
own (D-130). The container path's pulls are the engine's (podman
`registries.conf`).

It takes every architecture of a multi-architecture image that Edgeslot
runs on (`--arch` to choose; armv6 builds stand in for armv7 when there is
no v7), applies the layers with the system `tar`, follows the command line
to the program and writes the package: a static program as the
executable; a musl or glibc program as the executable with its
interpreter (PT_INTERP) rewritten to `.slot/arch/<arch>/ld`, the image's
loader, bundled with the libraries in `arch/<arch>/` (`exec_files` makes
the loader executable, `LD_LIBRARY_PATH` names the libraries). The kernel
resolves a relative interpreter against the current folder, the work
folder, where the runtime keeps the `.slot` link (faz-7/05a): the program
sees itself as `/proc/self/exe` and `argv[0]`, as in the container.
Programs started by it inherit `LD_LIBRARY_PATH`; a packaged program
started after a change of folder would not find the loader. When the new
name does not fit the old interpreter field, the loader runs the program
(`--library-path`, `--argv0`). glibc must be 2.33 or newer. A program at
`<prefix>/bin/<prog>` whose text names `<prefix>/lib/<prog>*` or
`<prefix>/share/<prog>*` folders of the image (postgres finds its modules
and shared files next to its own folder) keeps that layout under
`arch/<arch>/`: `exec = "arch/${ARCH}/usr/local/bin/postgres"` (faz-7/05b;
LLVM bitcode for JIT is left out). With the data folder initialised once
by the image's initdb (the entrypoint's work, Unix socket in the data
folder), the imported postgres 16 serves SQL on 5432
(`results/2026-12-05-postgres-check.json`, x86_64).
Libraries a glibc program opens at run time are not found by the scan:
the NSS modules for files and DNS, libresolv and libgcc_s are bundled
when the image has them, others with `--lib <file.so>` (repeatable; any
dynamic program). Files the arguments or `Env` values name in the image
(a config file, `SSL_CERT_FILE`) are carried into `files/` and named as
`${SLOT_DIR}/files/...`, which the runtime expands in `args` and `[env]`;
license files go into `licenses/`. `--split` writes one package per
architecture ([REPO.md](REPO.md)). It prints notes on what it dropped (entrypoint scripts,
`tini`) and the slot.toml it wrote. `--exec` names the program when the
command line does not reach it, `--arg` replaces the arguments,
`--read`/`--write` add sandbox paths, `--net` sets the network (default
`open` when the image exposes a port). Older glibc and interpreted images
are refused, naming the reason. Package members may be 256 MiB (D-079).
`--init "<command in the image>"` packages that command's program next to
its place in the image (`arch/<arch>/<path>`) and writes `[init]`: the
runtime runs it once before the first start, as the image's entrypoint
did for an empty data folder (faz-7/05c). Its arguments follow the
image's volumes into the work folder like the program's own. When a
bundled library is ICU's data stub (`libicudata`), the image's
`/usr/share/icu/<version>` is carried and named by `ICU_DATA`.
`--mounts` turns the folders the program's text names under `/etc`,
`/var/log`, `/var/cache`, `/var/lib` and `/run` into `[[mount]]`s instead
of rewritten paths ([MANIFEST.md](MANIFEST.md), faz-8/02); folders and
files a carried config names (nginx's `root /usr/share/nginx/html`) are
then mounted at their own paths too, so a relative path read against the
program's prefix is never written (faz-9/05). Image volumes and the data
folders a config names are mounted from the work folder (`vol/<path>`) at
their own paths as well, when they sit below a standard top folder
(`/var/lib/postgresql/data`, `/etc/influxdb2`); a top folder of their own
(`/data`) stays relocated, since a missing one would need a tmpfs over `/`
(faz-10/05, D-110). `--env NAME=value` sets a variable the dropped
entrypoint script used to set (influxdb 2.7: `INFLUXD_BOLT_PATH`,
`INFLUXD_ENGINE_PATH`). The import reads those defaults from the dropped
script itself (`${NAME:-value}`, `${NAME:=value}` and `"NAME | value"`
table rows, constant values only), lists them in a note and, when a
`--try` run fails, suggests each as `--env NAME=value` (faz-11/04, D-114):
with them `import_try.py` fixes influxdb 2.7 with no hand-written advice
(6 of 7, results/2026-12-06-import-try-script-env.json). Measured on the x86 container
(results/2026-12-06-postgres-mounts-data.json,
results/2026-12-06-influxdb-mounts-data.json): postgres and influxdb run
with no rewritten path, influxdb keeps its data across a restart; the 20
images give the same results as before (12 serve, 1 runs).
`--config <file>[:<path in the image>]` puts the operator's config in the
package in place of the image's: at the path given, else at the one config
the arguments carry, else at the program's default (`/etc/<prog>/...`);
when nothing names that path yet it is passed with the program's
`--config` flag (faz-9/05).
`--try <seconds>` installs the new package in a temporary root, runs it
under the runtime for that long (sandbox and plugin user as on a device)
and prints `suggest:` lines: options to try (`--net open`, `--read /sys`,
`--init "<command>"`, `--mounts`, `--config <file>`) or what to change. They are
never applied by themselves (faz-8/03).

The sandbox applies to imported programs as to any plugin: node-exporter
stops with "permission denied" on `/sys` until `--read /sys --read /proc`
is given. A copied config may name other files of the image (mosquitto's
default config points at a dashboard folder); give your own arguments or
config then.

### The 20 convertible images, imported as is

`scripts/import_batch.py` imports each of the 20 with `--arch x86_64` and
no other option, runs it under `edgeslotd` (as root, so plugins ran as
`nobody` in the sandbox; each has a user of its own since faz-22/06) and reads the slot's `run.json` (x86_64
container). **11 of 20 work unchanged** (2026-12-05 after faz-7/03, raw
data `results/2026-12-05-import-batch-lowport.json`; 8 after faz-7/02,
`results/2026-12-05-import-batch-layout.json`; 5 before,
`results/2026-12-05-import-batch.json`): nats, blackbox-exporter,
pushgateway, victoria-metrics, prometheus, loki, caddy, traefik, coredns,
mosquitto and redis serve their port.

What import does with the image's file layout (faz-7/02):

- Image volumes, and top folders a carried config names that the image
  lacks or holds only empty folders in (loki's `/loki`), become folders in
  the plugin's work folder: `work_dirs = ["vol/<path>"]` in slot.toml, and
  references in args, env and carried configs are rewritten to the
  relative `vol/<path>` (the plugin starts in its work folder).
- Other folders or files a carried config names that the image has
  (mosquitto's dashboard) are carried into `files/` and named
  `.slot/files/<path>`: the runtime keeps a `.slot` link to the plugin's
  folder in the work folder, for files where `${SLOT_DIR}` is not expanded.
  Standard folders the image lacks (`/var/log`) and /dev, /proc, /sys,
  /tmp, /run stay the host's.
- A default config at `/etc/<program>/<program>.{conf,yaml,yml,toml}` (or
  `config.*`) when no argument names one: carried, and passed with
  `--config` when the program's text shows that flag.

The other 9, by cause:

| Cause | Images | Fix today |
| --- | --- | --- |
| Default config not taken | vector (flag not seen), nginx (`-c`), telegraf (image config has no output) | `--arg` to the carried config |
| Home from the user database (`/nonexistent` for nobody) | influxdb | `[env]` or `--arg` for its data path |
| Sandbox: reads /sys, /proc | node-exporter | `--read /sys --read /proc` |
| Port the image does not declare | promtail | `--net open` |
| First-start init in the entrypoint (initdb) | postgres | `--init "initdb -U postgres -c unix_socket_directories=."` (faz-7/05c: serves SQL from an empty data folder, `results/2026-12-05-postgres-init.json`) |
| Waits for another service (secret store) | edgex-core-data | run its dependencies |
| Default config leaves the port closed (runs) | fluent-bit | a config with the HTTP server on |

`edgeslot import --mounts --try 10` on these 7 (faz-8/03,
`python3 scripts/import_try.py`, `results/2026-12-05-import-try.json`):
every one gets a suggestion. `--net open` (promtail), `--read /sys`
(node-exporter) and `--init initdb` (postgres) are options; applied, the
next trial serves. influxdb's is advice (data path out of `/nonexistent`);
turned into `--arg --bolt-path=… --arg --engine-path=…` it serves too.
telegraf (config), fluent-bit (port off in its config) and edgex (waits
for the secret store's file) get advice only. nginx and vector need no
suggestion with `--mounts`.

### Against Docker (x86_64 container, not a board)

`python3 scripts/import_compare.py` (raw data:
`results/2026-12-05-x86-import-vs-docker.json`). Start: process start to
an open TCP port (`edgeslotd run` / `docker run --network host`).
Memory after 3 s, MB: service + edgeslotd / service + containerd-shim.
Disk, MB: installed version folder / image size.

| Image | Kind | Start ms (edgeslot / docker) | Memory MB | Disk MB |
| --- | --- | --- | --- | --- |
| nats | static | 13 / 232 | 16.0 + 2.9 / 13.7 + 11.0 | 16.2 / 38.7 |
| node-exporter | static | 11 / 196 | 15.4 + 2.9 / 13.4 + 11.1 | 20.5 / 38.2 |
| mosquitto | musl | 22 / 232 | 7.5 + 2.9 / 7.4 + 10.9 | 15.7 / 41.7 |
| fluent-bit | glibc | 22 / 329 | 17.1 + 2.9 / 13.6 + 11.2 | 70.3 / 131.6 |
| promtail | glibc | 53 / 477 | 113.1 + 2.9 / 74.3 + 11.0 | 111.8 / 276.5 |

Not counted on the Docker side: dockerd (126 MB) and containerd
(54 MB) here. promtail scrapes `/var/log/*log`: empty in its container,
the machine's logs under edgeslotd here (Landlock is not available in this
container), which likely explains its larger memory. The service itself uses about the same memory
either way (Go programs a little more under edgeslotd); the difference is
the per-container shim and the daemons, and disk: the package carries the
program and its libraries, not the base image. Board: not measured.

## `edgeslot import-compose`: a compose file as a plugin set

```sh
edgeslot import-compose docker-compose.yml -o slots/ --sign release.key [--arch aarch64] [--mounts]
```

One package per service (`<out>/<name>.slot`, the service name in lower
case with `_` and `.` as `-`), each through `edgeslot import`. Mapped keys:

| compose | package |
| --- | --- |
| `image` | the image imported (`build` alone is refused: build it first) |
| `command`, `entrypoint` | replace the image's Cmd / Entrypoint, as in Docker |
| `environment` | `[env]` (list or mapping) |
| `${VAR}` in values | expanded before mapping: the compose folder's `.env`, the environment over it; `$VAR`, `${VAR:-x}`, `${VAR-x}`, `${VAR:+x}`, `${VAR+x}`, `${VAR:?msg}` (stops the import), `$$` for `$`; an unset name is empty and a note (D-135) |
| `env_file` | its `KEY=value` lines (path, list, or `{path, required}`; relative to the compose folder) go into `[env]` before `environment`, which wins (values expanded as above, single-quoted ones kept as written); a bare `KEY` (taken from the host by Compose) is a note |
| `mem_limit`, `cpus`, `deploy.resources.limits` | native path: `[limits] memory_mb` (rounded up to MB) and `cpu_percent` (one core at most: more is a note); container path: the engine's `Memory` / `NanoCpus` (`--memory`, `--cpus` to container-run). `reservations` are notes |
| `user` | container path: `--user` to container-run (the container's `User`); native path: a note, the runtime runs every plugin as its own user |
| `ports` | the container port; a different published port is a note (no port mapping) |
| `volumes` named / anonymous | a folder in the work folder |
| `volumes` bound file | the service's `--config` at its target path (one per service) |
| `volumes` bound folder with one file | that file as the `--config`, at its place under the target (`./mosquitto/config:/mosquitto/config`) |
| `secrets`, `configs` (top-level `file:`) | a read-only bound file at `/run/secrets/<name>` (secrets; a relative `target` goes there) or `/<name>` / its `target` (configs): carried on the container path, the config file on the native path (one per service); `external`, `environment` sources and `uid`/`gid`/`mode` are notes (D-136) |
| `depends_on` | `after` (list or mapping) |
| `devices` serial port (`tty*`, `/dev/serial/...`) | `[needs] serial = [{ path, at }]`: the host device at the container path (D-122); other devices (i2c, gpio) are notes; on the container path also `--device <host>:<path>` to the engine, only when the runtime bound the node in the plugin's /dev (D-128) |
| `healthcheck` | the port its test probes (`localhost:8086`, `nc -z host 1883`) as `ready_port`; without one, the first published port; with neither, no `ready_port` (an exposed port the program may never open is not used) |

Everything else (`networks`, `deploy`, `user`, ...)
and a bound folder with more files are printed as notes. A service that
cannot be imported does not stop the others: their packages are made, the
errors are printed and the command exits non-zero. An image whose program
is a language runtime running a script of the image (`node index.js`,
the node-red, zigbee2mqtt and similar images) is refused as interpreted
(D-080): its script tree is not carried; for an entrypoint shell script
the error suggests naming the program with `entrypoint:` in the compose
file. Field-style stacks (`scripts/compose/survey/`, faz-12/04, x86
container): 3 of 6 services imported, 2 running (both mosquitto);
`results/2026-12-07-compose-survey.json` lists the causes.

With `--container <container-run>` (and `--engine-socket`), a service whose
image does not convert becomes a container-run package instead (faz-13/02,
D-120): its `environment`, named volumes (engine volumes
`edgeslot-<service>-<path>`, kept across restarts), `entrypoint`/`command`,
`depends_on` and first published port (`ready_port`) go along, and the
service names resolve to 127.0.0.1 in the container (`--add-host`). Bound
files and folders of the compose folder (`./data:/data[:ro]`; a missing one
is an empty folder) are carried in the package (`binds/<n>`); container-run
(`--seed ${SLOT_DIR}/binds/<n>:<path>`) copies each into the work folder (`$HOME/seed/<n>`) at the first
start, made writable for the container's user, and binds it from there, so
what the container writes stays across restarts and updates (D-125). Host
paths (`/run/udev:/run/udev`) are not carried. Check:
`sudo python3 scripts/container_binds_check.py` (node-red serves a flow of
the bound folder; `results/2026-12-07-container-binds.json`, x86). The survey with podman 4.9.3
(x86 container): 6 of 6 services imported, 4 running; node-red and
grafana serve from podman, zigbee2mqtt stops for want of its adapter,
influxdb 2.7 for its dropped entrypoint script
(`results/2026-12-07-compose-survey-container.json`).

import-compose also applies the dropped entrypoint script's defaults that
are paths in one of the service's volumes (influxdb 2.7:
`INFLUXD_BOLT_PATH=/var/lib/influxdb2/influxd.bolt`, faz-13/03, D-121);
other defaults stay suggestions (D-114). Variables only that script reads
(`DOCKER_INFLUXDB_INIT_*`, a first-run setup) are named in a note: do
that setup once by hand (influxdb: `influx setup`). With both, the survey
(x86 container, podman, images through mirror.gcr.io) runs 5 of 6
services: influxdb 2.7 answers `/health` and grafana starts after it
(`results/2026-12-07-compose-survey-script-paths.json`; zigbee2mqtt was
not pulled there, HTTP 429). Services share the host network. With
`--mounts` every package gets an `/etc/hosts` of its own, mounted at its
path, where the service names (and `container_name`, `hostname`) resolve
to 127.0.0.1, so `tcp://broker:1883` works unchanged (faz-11/02, D-112);
without it a service name does not resolve: use 127.0.0.1 (the note says
so). The YAML reader is a subset with no new
dependency: anchors, multi-line scalars, flow mappings and several
documents are refused with their line (D-108).

`scripts/compose_check.py` runs scripts/compose/edge-stack (mosquitto,
influxdb 1.11, telegraf, whose config names the services) with `--mounts`:
on the x86 container all three run without a restart and an MQTT message
reaches InfluxDB through telegraf (results/2026-12-06-compose-service-names.json;
board: not measured).

## Interpreted images: `--container` (podman)

Images that need their runtime (Node.js, JVM, Erlang) or an old glibc do
not convert. `edgeslot import <image> --container <container-run binary>`
packages them as a plugin that asks the container engine to run the image
(D-060, D-081): `plugins/container-run` speaks the Docker-compatible API
that podman (`podman system service`) and Docker both serve on a Unix
socket, relays the container's output, exits with its exit code, stops and
removes the container on SIGTERM, and replaces a container a killed plugin
left behind. edgeslotd supervises it like any plugin; the package holds
only the 0.4 MB plugin, the engine pulls the image.

```sh
edgeslot import nodered/node-red:4.0.5 -o node-red.slot --sign release.key \
    --container dist/container-run-0.0.1-x86_64 [--engine-socket /run/podman/podman.sock] [--arg ...]
```

container-run also takes `--volume <name or path>:<path>[:ro]`,
`--entrypoint <word>` and `--add-host <name>:<ip>` (faz-13/02).

Access to the engine's socket is access to the engine (it can start any
container, as root for a rootful engine): give the plugin's user that
socket (a group) only for slots you trust. The container runs with the
host network.

The package declares the socket as `[needs] engine` (D-124): with a
private `/dev` the runtime binds it at `/dev/engine.sock`, so a folder
only root may search (podman keeps `/run/podman` 0700) does not stop
the plugin, and a root runtime adds the socket's group to the plugin's.
The socket's own mode is the operator's: `install.sh --engine-group`
adds a group `edgeslot-engine` and a podman.socket drop-in
(`SocketGroup=edgeslot-engine`, `SocketMode=0660`; D-129), so only the
plugins that declare the socket reach the engine. When the engine still
refuses, container-run says which folder or socket mode is in the way.

`python3 scripts/container_plugin.py` (raw data:
`results/2026-12-05-x86-container-plugin.json`, x86_64 container, podman
4.9.3, image already pulled): node-red next to nats (imported) in one
slots folder answers on 1880 1.1 s after `edgeslotd run`; after
`podman kill` only node-red restarts (nats keeps its pid) and answers
again in 1.5 s; stopping edgeslotd removes the container. Memory:
container-run 2.3 MB + edgeslotd 3.0 MB; on the engine side conmon 2.4 MB
per container and the podman API service 59 MB; the container itself
60 MB. Board: not measured.

### ARM under emulation (qemu-user, not a board)

`python3 scripts/import_batch.py --arch armv7 --import-arg=--mounts`
imports each image's ARM variant and runs it under the ARM build of
edgeslotd, both through qemu-user via binfmt_misc (faz-8/05,
`results/2026-12-05-import-batch-armv7-emu.json`): 15 of 20 work
unchanged, 3 have no armv7 image (telegraf, influxdb, edgex-core-data),
postgres needs `--init` (with it: `postgres_check.py --arch armv7 --mounts`
serves SQL, `results/2026-12-05-postgres-armv7-emu.json`), fluent-bit keeps
its port closed as on x86. The patched PT_INTERP, `exec_files`, `${ARCH}`
exec, `[init]` and `[[mount]]` work there as on x86. qemu-user implements
neither Landlock nor seccomp, so the sandbox is reduced under emulation:
node-exporter (/sys) and promtail (sockets) pass only for that reason.
aarch64 (nats, mosquitto, nginx serve) fails redis: its ARM64 copy-on-write
kernel check misfires under qemu. Memory under emulation is qemu's, not
the program's. A native aarch64 run is `.github/workflows/arm-native.yml`
(started by hand; GitHub's free arm64 runners serve public repositories).
On that runner (cloud VM, not a board; `results/2026-12-05-*-aarch64-native.json`)
the whole test suite passes, the root sandbox and mount tests included;
nats, mosquitto, redis and nginx serve (redis's check passes natively) and
postgres with `--init` and `--mounts` answers SQL in 1.0 s.

The same runner against Docker 28.0.4 (faz-9/04,
`results/2026-12-06-import-compare-aarch64-native.json`; cloud VM aarch64,
not a board): the five imported services reach their port in 11–42 ms
under edgeslotd and 77–111 ms under `docker run`; the service's memory is
the same on both sides (±3 %), edgeslotd adds 2.5 MB against a 10–11 MB
containerd-shim per container (plus dockerd 86 MB and containerd 46 MB);
installed packages take 13–50 % less disk than the images. The quick bench
there (`results/2026-12-06-bench-aarch64-native.json`): idle edgeslotd
2.5 MB RSS with one plugin, start 4.7 ms; 1 KB messages p99 12.9 µs. On
that runner a runtime that is not root cannot mount (Ubuntu's
`apparmor_restrict_unprivileged_userns=1`): `edgeslotd features` reports
`user_namespace_mount: false` and the plugin is refused, as designed. With the AppArmor profile `scripts/install.sh` loads (D-117), the same runner mounts and serves nginx (`results/2026-12-07-nginx-nonroot-apparmor-aarch64-native.json`).
