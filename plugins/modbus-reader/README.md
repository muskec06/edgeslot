# modbus-reader

Read-only Modbus RTU/TCP poller for Edgeslot. RTU uses the serial port the
runtime opens for it (declared under `[needs] serial`); TCP goes through a
socket the runtime connects for it (the address must be listed under
`[needs] connect`). Only function codes 3 and 4 are ever sent.

```
--rtu <serial-path> | --tcp <host:port>
--unit <id> --poll-ms <ms> --timeout-ms <ms> --retries <n> --topic <name>
--point <name>:<holding|input>:<addr>:<u16|i16|u32|i32|f32>[:<scale>]
```

Records on `<topic>` (24 bytes, little-endian): `u64 unix_ms, u32 point,
u16 status (0 ok, 1 timeout, 2 exception, 3 bad frame, 4 i/o), u16 exception
code, f64 value` (NaN unless ok). `<topic>/stats` (32 bytes): running totals
of ok, timeouts, exceptions, bad frames. See `slot.example.toml`.

`modbus-sim tcp <addr> [unit]` / `modbus-sim rtu <tty> [unit]` is a small
deterministic slave for trials (`holding[i] = 10*i`, `input[i] = 1000+i`).
