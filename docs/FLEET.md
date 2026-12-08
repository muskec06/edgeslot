# Edgeslot Fleet

`edgeslot-fleet` is the fleet server: devices enroll with it, report their
health, and take their desired state (channel, pinned versions, and later
rollouts and configuration) from it. Operators use its API and web panel.
It is one static binary with its state in a folder (D-138).

Status: server core and operator API (faz-18/02). Device enrollment and
signed heartbeats (faz-18/03), the agent side (faz-18/04) and the panel
(faz-18/05) follow; the sections for them describe the planned protocol.

## Running

```
edgeslot-fleet admin token --data /var/lib/edgeslot-fleet --name admin   # prints a token once
edgeslot-fleet serve --listen 127.0.0.1:8640 --data /var/lib/edgeslot-fleet
```

The server speaks plain HTTP/1.1. In production put it behind a TLS
reverse proxy (Caddy, nginx) and expose only that. The first line it
prints on stdout names the address it listens on (`--listen 127.0.0.1:0`
picks a free port).

Limits: request header 16 KiB, body 1 MiB, bodies only with
`Content-Length` (no chunked uploads), keep-alive with a 15 s idle timeout.

## Concepts

| Name | Meaning |
| --- | --- |
| operator | a person or script with an API token (`esf_` + 64 hex digits; only its SHA-256 is stored) |
| device | one board running `edgeslotd` and `edgeslot agent`, known by its Ed25519 public key |
| enrollment token | made by an operator; lets devices join, with an expiry, a use count and labels |
| label | `key=value` on a device; groups for rollouts and configuration are label selectors |
| release | a package version in a repository channel (the existing pull model) |
| rollout | a release moving through device groups in waves, halted automatically on failures (Faz 19) |
| config | a versioned, signed set of plugin settings for a group (Faz 19) |
| event | an append-only record: who did what, to which device, when |

## State

`--data DIR` holds one JSON file per record (`tokens/`, later `devices/`,
`enroll/`, ...) written atomically (temporary file, fsync, rename), and
`events.jsonl`, append-only; the newest 5000 events stay in memory. Back
it up by copying the folder.

## Operator API

Every `/api/v1/*` request needs `Authorization: Bearer <token>` (the
panel sends the same token as the `esf_session` cookie). Answers are JSON;
errors are `{"error": {"code": "...", "message": "..."}}` with a matching
status. API answers carry `Cache-Control: no-store`.

| Method and path | Answer |
| --- | --- |
| `GET /healthz` | `ok` (no token) |
| `GET /api/v1/info` | name, version, `api` (1), time, started, uptime |
| `GET /api/v1/events?limit=N` | newest first, default 100 |
| `GET /api/v1/tokens` | id, name, created, last_used (never the token) |
| `POST /api/v1/tokens` `{"name"}` | 201 `{"id","name","token"}`: the token is shown once |
| `DELETE /api/v1/tokens/<id>` | 204; a token cannot delete itself (409) |

## Device identity (faz-18/03, planned)

- On its first run the agent makes an Ed25519 key pair
  (`/etc/edgeslot/device.key`, mode 600; the same key file format as
  package signing keys) and enrolls: `POST /api/v1/enroll` with the
  enrollment token, its public key, name, architecture and runtime
  version. The answer is its device id.
- Every later request is signed: headers `X-Edgeslot-Device` (id),
  `X-Edgeslot-Time` (Unix seconds) and `X-Edgeslot-Signature` (hex), an
  Ed25519 signature over a domain string, the method, the path, the time
  and the SHA-256 of the body. The server refuses times outside a window
  and a signature it has already seen.
- A revoked device gets 403 and stays listed.
- Devices only make outgoing requests (pull): they work behind NAT and
  firewalls and need no open port.

## Heartbeat (faz-18/03, planned)

`POST /api/v1/devices/<id>/heartbeat`, signed: runtime version,
architecture, uptime, memory, and per plugin its name, version, state,
restarts and last exit. The answer is the desired state: channel, pinned
versions, configuration version. A device is offline after three missed
heartbeat intervals; going offline and coming back are events.
