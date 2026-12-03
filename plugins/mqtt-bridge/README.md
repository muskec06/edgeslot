# mqtt-bridge

Forwards local Edgeslot topics to an MQTT 3.1.1 broker at QoS 1.

- The broker socket is opened by the runtime: list the address under
  `[needs] connect`; the plugin itself needs no network access.
- While the broker is unreachable, records wait in memory (`--mem-records`)
  and then in a bounded disk spool (`--spool-dir`, `--spool-max-kb`) in the
  plugin's work dir. After reconnecting they are sent in their original
  order. Delivery is at least once: unacked messages are resent (DUP).
  When the spool is full the oldest segment is dropped and logged.
- Payload is the raw record, or JSON with `--json <local>=name:type,...`.
- No TLS yet: put a TLS-terminating proxy next to the broker or wait for a
  later release.

```
--broker <host:port> --map <local>=<mqtt-topic> [--json <local>=<fields>]
[--client-id <id>] [--username <u> --password-file <path>] [--keepalive <s>]
[--mem-records <n>] [--spool-dir <dir>] [--spool-max-kb <n>] [--window <n>]
```

Example: `examples/modbus-mqtt` (Modbus meter → MQTT as JSON).
