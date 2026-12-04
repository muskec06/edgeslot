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
(D-068). nanomq and grafana start through a shell script with no
argument, so the survey stops there; the program inside is native (C with
musl, Go), so they convert with a hand-written `exec`. The other four
interpreted images need their runtime (Erlang, JVM, Node.js) and stay on
the podman-plugin path (D-060). The two glibc programs would need the
image's glibc and loader bundled; left out for now.

Architectures: 16 of the 19 images whose registry listing could be read
offer armv7 or armv6 (the other 7 listings failed under Docker Hub's
anonymous rate limit). Ten convertible images were confirmed to have arm
builds; a package gets one binary per architecture, as now.

## What the images expect, and the slot.toml it maps to

| Docker | Seen in | slot.toml / runtime |
| --- | --- | --- |
| `Entrypoint` + `Cmd` | all | `exec` = the program found above, `args` = the rest. Entrypoint scripts are dropped (8 images wrap the program in `docker-entrypoint.sh` for env defaults, `chown` and first-run setup); the importer prints what the script did so the args can be completed by hand. |
| `tini` / `dumb-init` as PID 1 | 2 | dropped: edgeslotd already reaps and restarts the plugin. |
| `Env` | 16 of 26 set more than PATH | **missing**: slot.toml has no `env`. Proposal: `[env]` table, string values, passed as is (PATH/HOME stay the runtime's). |
| `User` | 18 run as root (no USER) | ignored: edgeslotd runs every plugin as its own unprivileged user. |
| `ExposedPorts` | 24 | `net = "open"` (servers listen on their own sockets; `connect` is outbound only). Ports below 1024 (nginx 80, caddy 80/443, traefik 80, coredns 53) need the args changed to a high port; the runtime grants no capabilities. |
| `Volumes`, `WorkingDir` | 7 declare data volumes | the plugin's `$HOME` is writable; the data path goes into the args (`--dir`, `--data-dir`, config file) or into `write = [...]`. Absolute image paths such as `/mosquitto/data` do not exist on the device. |
| image files besides the program (configs, CA bundles, `/usr/share/...`) | most | copied into the package and reached through relative paths or `read`; the importer copies the program's own folder tree only on request. |
| musl shared libraries | 5 | bundled next to the program with the image's `ld-musl-*.so.1`; `exec` runs the loader with `--library-path`. |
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
