# Security

Threat model of the runtime (`edgeslotd`), its plugins, the package and
update chain and the fleet server (`edgeslot-fleet`, its API and panel),
and the results of the audits against it.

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
- **The fleet server's data folder** (`/var/lib/edgeslot-fleet`, mode
  700): records, the event chain, `server.key` (devices trust it for
  configuration), frozen monthly reports (`reports/`, their digests are in
  the chain) and the backups taken before an upgrade
  (`upgrade-backups/`, mode 600: they hold `server.key` too).

## Attackers

| Attacker | Can | Must not get |
| --- | --- | --- |
| Hostile or compromised plugin | run any code as its own user inside its sandbox; read and write its work folder; talk to the runtime on its control socket; map rings of the topics it declared | other plugins' devices, rings, files, memory or signals; files outside its declared paths; the runtime's privileges; a stall or crash of the runtime |
| Compromised package repository or mirror | serve any bytes | a package or index not signed by a trusted key; an older index replayed (serial) |
| Compromised fleet server | send any desired state, config or rollout to its devices | an unsigned package installed; the device key |
| Anyone who reaches the fleet server | send any HTTP to it, slowly or in bulk | a stalled server; a session or token by guessing; anything past the API without a token |
| Fleet operator (`operator` role) | change devices, configs, rollouts, alert rules | admin actions (users, tokens, backup); requests from the server to its own machine or to cloud metadata |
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
   proxy; signed heartbeats, signed configs). The device side is audited
   in faz-22/06 and faz-25/01; the fleet side
   in faz-22/07.

## Single sign-on (faz-30/04)

- Threat: a forged or replayed ID token signs someone in. Checks: RS256
  only (`alg` none/HS* refused), PKCS#1 v1.5 verification with our own
  modular arithmetic (`rsa.rs`, 2048–8192-bit keys, checked against
  openssl signatures), keys only from the issuer's discovery document,
  `iss`/`aud`/`azp`/`exp`/`iat`/`nonce`; `state` is single use and lives
  10 minutes (at most 1000 waiting); the code is bound to the browser by
  PKCE S256.
- Threat: a provider account takes over a local admin. An SSO user is
  `issuer|sub`; a name held by a local user or another subject is refused.
- Threat: a person removed from the group keeps access. Role and scope
  are read from the token at every sign-in; a session lasts at most 12 h,
  or `--oidc-session-hours` (faz-31/03: from 1 h), after which the panel
  goes back to the provider. An admin sees and closes a user's sessions
  (one or all); removing the user, or changing role or scope, ends them
  at once. They come back only if the provider still maps them.
- The issuer must be https (http only to the loopback, for tests); the
  client secret is read from a file, not the command line.
- Not done: ES256/EdDSA tokens, SAML, SCIM provisioning, back-channel
  logout; a real provider has not been tried (no account, D-202).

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
- **Self-update:** the runtime and the agent install like signed packages
  and must answer `--version` before they are executed; a crash on trial
  rolls back, and a new agent that cannot reach its fleet server rolls
  back too (it could not be fixed remotely otherwise).

## Audit faz-22/07 (2026-12-10, x86_64 cloud container)

| # | Area | Finding | Severity | Status |
| --- | --- | --- | --- | --- |
| F1 | HTTP | Each connection held a worker thread while it sent its request, and the timeout was per read: 8 clients sending a byte every few seconds stopped the server for everyone (measured: 4 such clients against 2 workers held a normal request 29 s). No token needed. | High | Fixed: one thread reads all connections without blocking and hands only whole requests to workers; 30 s per request, 15 s idle, 10 000 connections, 64 MiB buffered (http.rs); with 50 slow clients a request is answered at once; tests `slow_clients_do_not_hold_the_workers`, `keep_alive_pipelining_and_split_bodies`, `oversized_and_chunked_requests_are_refused`. 10 000 devices: heartbeat p99 2.0 ms (x86) |
| F2 | Tokens | An unknown `esf_` token read the tokens folder from disk again on every request, without a token or a limit; the read ran outside the store lock, so a reload racing a revoke could bring the revoked token back. | Medium | Fixed: reload under the lock, at most once a second per kind (store.rs); test `reloads_are_throttled_and_never_undo_a_revoke` |
| F3 | Webhooks | An operator could point an alert webhook at the server's own machine or at 169.254.169.254 (cloud metadata) and probe them with "test" (SSRF). | Medium | Fixed: loopback, link-local, unspecified, multicast and broadcast targets refused on save and before each post; private networks allowed; `serve --allow-local-webhooks` for a receiver on the same machine; test `webhooks_to_this_machine_or_link_local_are_refused`. faz-25/02: the name is resolved once per message and the connection goes to the address that was checked (http directly, https through curl `--resolve`, so SNI and the certificate name stay the name; no redirect followed), which closes DNS rebinding between check and connect; tests `a_webhook_goes_to_the_address_that_was_checked`, https `request_to`. Residual: a server's outgoing HTTPS proxy (curl's `https_proxy`) resolves the name itself |
| F4 | Handlers | A panic in a handler ended its worker thread for good; enough of them would empty the pool. No panic was found. | Low | Fixed: a panic answers 500 and keeps the worker; test `a_panicking_handler_answers_500_and_keeps_its_worker` |
| F5 | Long-poll | One device could take all 50 000 `/wait` places with signed requests. | Low | Fixed: at most 4 per device |
| F6 | Logins | Failed logins are limited per address (10 a minute), not per account: many addresses can still guess slowly; each try costs a PBKDF2. | Low | Fixed in faz-23/03: also 10 a minute per user name (password and two-factor code), and two-factor sign-in (`--require-2fa`). faz-24/01: wrong passwords count per user name and address (10) and per user name from all addresses (100), so one address cannot lock a user out; wrong codes (the password was right) stay at 10 per user name. Many addresses together can still lock a name for a minute at a time |

Checked, nothing found:

- **Roles:** every route needs `viewer` (GET), `operator` (changes) or
  `admin` (users, tokens, backup); `each_role_can_do_exactly_its_share`.
- **Tokens and sessions:** 256-bit random tokens, stored as SHA-256;
  passwords PBKDF2-SHA256, compared in constant time, the same work for an
  unknown user; session cookie `HttpOnly; SameSite=Strict` (`Secure`
  behind https); a change through the cookie needs `X-Edgeslot-Panel: 1`
  (CSRF); `X-Forwarded-For` is trusted only from loopback.
- **Device channel:** the signature covers method, path, time, nonce and
  body; ±300 s clock window; a nonce is accepted once; the device id is
  derived from its key, so one device cannot write as another; a revoked
  device is refused, also when it enrolls again.
- **Input limits:** header 16 KiB, body 1 MiB, JSON depth (serde's 128),
  config file 64 KiB, log lines 4 KiB and chunks 64 KiB, preview 32
  plugins × 16 values × 64 characters, 8 webhooks per rule.
- **Panel:** every text from devices and operators goes through `h()`;
  CSP `default-src 'none'; script-src 'self'` (no inline script or event
  attributes), `frame-ancestors 'none'`, `nosniff`.
  `scripts/panel_xss_check.py` enrolls a real device whose name, version,
  plugins and preview values are HTML and visits every page: shown as
  text on 6, markup on none (`results/2026-12-10-panel-xss.json`).
- **Fuzzing:** `crates/edgeslot-fleet/tests/fuzz.rs`: 6000 random
  operator requests on 40 routes, 3000 signed device requests with random
  bodies, 400 broken byte streams on a real socket: no panic, the server
  answers afterwards.

## Audit faz-25/01 (2026-12-10, x86_64 cloud container)

The device side again, for what came after faz-22/06: the agent as a
self-updating slot (faz-23/01), remote configuration, actions and log
streaming as the agent carries them out, and its local files.

| # | Area | Finding | Severity | Status |
| --- | --- | --- | --- | --- |
| U1 | Configuration | Remote configuration files (often a plugin's passwords) were written 0644 to `<slot>/.config/`, and the whole heartbeat answer with their content to `<cache>/fleet-desired.json` 0644: any local user could read them, and so could another plugin's user where Landlock is missing (R2's case). | Medium | Fixed: `.config` 0750 and its files 0640 with the slot's owner and group, written through a fresh temporary file (`create_new`, `O_NOFOLLOW`), a link in place of the folder refused; `fleet-desired.json` and `fleet-configs.json` 0600; test `configuration_content_is_kept_from_other_users` |
| U2 | Server answers | The agent read fleet answers into memory without a limit: a hostile server, or anyone on a plain-http path, could make it allocate until the board runs out of memory. | Medium | Fixed: at most 16 MiB (`MAX_ANSWER`); test `a_huge_answer_is_cut_off` |
| U3 | Server key | The server key is trusted on first use: whoever answers the first contact over plain http chooses the key that signs configuration. | Medium | Fixed: `--server-key <hex>` (and `install.sh --server-key`) pins it before the first contact, a different kept key is an error; the agent warns at start when its fleet URL is plain http to another machine; test `a_pinned_server_key_is_not_replaced_by_the_first_answer`, `plain_http_to_another_machine_is_warned_about`. Since faz-26/02 the panel's install line carries the key (test `the_install_line_pins_the_server_key_and_a_wrong_one_refuses_configuration`). Residual: a device installed by hand without the pin and without https still lets the first contact decide; the pin protects signed configuration, not the enrollment token itself (use https) |
| U4 | Log streaming | The agent (root) opened `<state>/<plugin>/plugin.log` following links: with a runtime that is not root (R6), a plugin could replace it with a link to any file root can read and have it shown in the panel, or with a FIFO that blocks the agent. | Low | Fixed: `O_NOFOLLOW` + `O_NONBLOCK`, regular files only; test `a_plugin_log_that_is_a_link_or_a_fifo_is_not_read` |
| U5 | Agent | Two agents on one cache (a manual `--once` next to the service) installed into the same slots at the same time. | Low | Fixed: `<cache>/agent.lock` (a POSIX record lock since faz-29/02: a `flock` one was shared by every child forked while it was open, until its exec); tests `a_second_agent_on_the_same_cache_refuses_to_start`, `a_released_lock_is_free_while_other_threads_start_processes` |

Checked, nothing found:

- **Self-update slot:** `/var/lib/edgeslot/runtime` and its versions are
  root's, 0755, files 0644 or 0755 from the signed manifest; a plugin user
  cannot write there. A new agent stays on trial until it reaches its
  server, the old one comes back otherwise (faz-23/01 tests); the lock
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

## Tamper-evident audit trail (faz-26/04)

Each line of the server's event log carries `prev`, the SHA-256 of the
line before it as written (the first line of a new log: 64 zeros; lines
from before faz-26/04 have none and may only come first). `GET
/api/v1/events/export` (admin) gives every kept file as written and ends
with a line signed by the server key: the number of lines, the last
line's digest and the time. `edgeslot verify-events FILE --server-key
<hex>` finds a changed, removed or inserted line (the chain breaks) and a
cut end (no longer the signed count and digest); tests
`a_changed_removed_or_cut_event_is_caught`,
`the_event_export_is_chained_across_rotation_and_restart`.

Someone with the data folder and the server key can rewrite the whole
log and sign it again. Against that, the server sends signed heads out
itself (faz-27/04, `serve --audit-anchor-every <s> --audit-anchor-url
<webhook>`, also on stdout); `verify-events --anchor <file>` checks that
the export still holds each anchored line at or before its place (test
`an_anchor_sent_earlier_catches_a_log_rewritten_and_signed_again`,
`a_rewritten_log_signed_again_is_caught_by_an_earlier_anchor`). An
anchor older than every kept line cannot be checked: a rewrite that also
moves the times of all kept lines past the newest anchor looks rotated
out, so keep anchors frequent and check the newest. What it does not do:
a rewrite of lines logged after the newest anchor, files rotated out
(gone; the oldest kept line starts the chain), outside time stamping
(out of scope).

## Audit faz-34/03 (2026-12-14, x86_64 cloud container)

Before a release: the surfaces added since faz-25 (scoped roles and
reports, OIDC, sessions, the revision diff, frozen reports, the site's
worst devices, webhooks of kind `sites.report`, the server installer and
the data-format marker).

| Check | Result |
| --- | --- |
| scripts/scope_scan.py: every GET route (38) asked by an operator and a viewer scoped to `site=izmir`, with ankara's and izmir's ids | 100 answers (58 × 200, 16 × 403, 24 × 404, 2 × 409 for a token on `users/me/sessions`); none names a device, set, action or rollout outside izmir; the admin's answers do (39 names: the detector works) |
| The same routes without a token | 401, except the probes, `install.sh`, `sso` and `info` (public by design) |
| A scoped viewer's writes (configs, actions, rollouts, alert rules, windows, enroll tokens, device label and delete, config delete) | 403 each |
| scripts/panel_xss_check.py, now with a config set whose name, notes and text are markup (the changes card) and a device in a site's worst devices (`--history-by site`) | the probe shows as text on 11 pages, becomes markup on none |
| Dependency audit (scripts/audit_deps.py, advisory-db of 2026-12-14) | 26 registry crates, 0 advisories apply |
| `unsafe` | edgeslotd 21, SDK 12 (fd/mmap boundary), fleet 1 (`sched_setscheduler`, D-180); none added |
| install_fleet.sh | only a slot signed by the release key installs (forged slot, wrong key, changed file refused before anything is written); an option value with characters other than URL ones is refused (it would add lines to the unit) — found and fixed in this audit |
| Upgrade backups | written 600 inside the 700 folder; a newer folder is refused before any write (scripts/upgrade_check.py) |

Known and accepted: the plain `edgeslotd` that checks the signature is
itself checked only against `SHA256SUMS` (as install.sh does): give
`--key` from a second source. OIDC is tested against a mock identity
provider only.

## Regressions

The tests named above run in `bash scripts/check.sh`, the scope scan
(scripts/scope_scan.py) and the installer test with them, the panel check
too where Node and Playwright are installed. The dependency
audit needs the advisory database and network, so it runs by hand:

```
git clone --depth 1 https://github.com/rustsec/advisory-db /tmp/advisory-db
python3 -I scripts/audit_deps.py Cargo.lock /tmp/advisory-db
```
