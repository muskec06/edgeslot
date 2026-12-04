# Writing plugins

A plugin is any executable plus a `slot.toml` ([MANIFEST.md](MANIFEST.md))
in one folder. It does not have to use Edgeslot at all: a shell script
that never touches the control socket is supervised and sandboxed like
any other plugin. To use devices, topics or TCP peers it talks to the
runtime over an inherited Unix socket; the SDKs below do that for you, and
[PROTOCOL.md](PROTOCOL.md) describes the wire format for other languages.

## What a plugin gets

- **Start:** a clean environment with `EDGESLOT_CONTROL_FD` (the control
  socket), `EDGESLOT_PLUGIN` (its name), `HOME` and `TMPDIR` (its own
  writable work folder, also the current directory) and `PATH`.
- **Logs:** stdout and stderr go to `<state-dir>/<name>/plugin.log`.
  Flush after each line (Python: `print(..., flush=True)`).
- **Handshake:** the SDK's client constructor says Hello and receives the
  devices listed under `[needs]` as open file descriptors.
- **Topics:** `publish`/`subscribe` return a shared-memory ring. Records
  have a fixed maximum size (`record_size`); a subscriber that falls
  behind skips records and counts them (`lost`), it never blocks the
  publisher.
- **Crash:** a plugin that exits with a non-zero code or dies is
  restarted alone, after 100 ms, doubling up to 30 s while it keeps
  crashing. Exit code 0 means "done": it is not restarted.
- **Stop:** SIGTERM to the plugin's process group, SIGKILL 5 s later.
- **Sandbox:** only system folders (read-only), its work folder and the
  paths in `needs.read`/`needs.write`; no network unless `net = "open"`.
  Do not open `/dev` yourself: ask the SDK for the descriptor.

## Python

`sdk/python/edgeslot.py` is one file, standard library only (Python 3.9+).
Copy it next to your plugin; the sandbox lets a plugin read its own folder.

```python
#!/usr/bin/env python3
import struct
import edgeslot

c = edgeslot.Client()                   # handshake
out = c.publish("room/temp")            # must be in [[publish]]
fd = c.device_fd("i2c", "i2c-1")        # from needs.i2c (bus 1)
print("ready", c.name, flush=True)
while True:
    out.send(struct.pack("<f", read_sensor(fd)))
```

`c.subscribe(topic)` returns a topic whose `recv(timeout=None)` gives the
next record as `bytes` (or `None` after a timeout); `lost` counts skipped
records. `c.connect("host:port")` returns a connected `socket.socket` for
an entry of `needs.connect`. Example: `examples/python/counter.py`.

## C

`sdk/c/edgeslot.h` is a single header (C99, Linux, no dependencies). Define
`EDGESLOT_IMPLEMENTATION` in exactly one file:

```c
#define _GNU_SOURCE
#define EDGESLOT_IMPLEMENTATION
#include "edgeslot.h"

int main(void) {
    es_client c;
    es_topic in;
    if (es_init(&c) != 0 || es_subscribe(&c, "room/temp", &in) != 0) return 1;
    float t;
    while (es_recv(&in, &t, sizeof t, -1) >= 0)   /* -1: wait forever */
        printf("%.1f\n", t);
    return 1;
}
```

Also `es_publish`/`es_send`, `es_device_fd(&c, kind, name)` and
`es_connect(&c, "host:port")`; errors return -1 with `errno` set.
Cross-compile for a board like any C program (static linking makes the
binary independent of the board's libc). Example: `examples/c/counter.c`.

A C publisher and a Python subscriber on the same topic:

<!-- doc-check expect=^summary py n=50 .* gaps=0 lost=0$ -->
```sh
mkdir -p slots/source slots/sink
cc -O2 -I sdk/c -o slots/source/counter examples/c/counter.c
cp sdk/python/edgeslot.py examples/python/counter.py slots/sink/
cat > slots/source/slot.toml <<'EOF'
name = "source"
version = "1"
exec = "counter"
args = ["pub", "nums", "5000"]

[[publish]]
topic = "nums"
record_size = 8
EOF
cat > slots/sink/slot.toml <<'EOF'
name = "sink"
version = "1"
exec = "counter.py"
args = ["sub", "nums", "50"]

[[subscribe]]
topic = "nums"
record_size = 8
EOF
edgeslotd run slots --state-dir state &
sleep 4
cat state/sink/plugin.log
kill %1
```

## Rust

The `edgeslot-sdk` crate (`crates/edgeslot-sdk`, not on crates.io yet):

```toml
[dependencies]
edgeslot-sdk = { git = "https://github.com/muskec06/edgeslot" }
```

```rust
use std::time::Duration;

fn main() -> std::io::Result<()> {
    let mut client = edgeslot_sdk::Client::from_env()?;   // handshake
    let mut serial = client.serial("/dev/ttyS1")?;        // from needs.serial
    let mut out = client.publisher("meter/raw")?;         // from [[publish]]
    let mut sub = client.subscriber("meter/cmd")?;        // from [[subscribe]]
    println!("ready {}", client.name());
    let mut buf = [0u8; 64];
    loop {
        let n = std::io::Read::read(&mut serial, &mut buf)?;
        out.send(&buf[..n])?;
        if let Some(len) = sub.recv_timeout(&mut buf, Duration::from_millis(10)) {
            eprintln!("command of {len} bytes");
        }
    }
}
```

Also `client.i2c(bus)` (`read`, `write`, `write_read` per address),
`client.gpio(chip)` (`get`, `set`), `client.connect("host:port")` (a
`TcpStream`) and `Publisher::send_with` to fill a record in place without
a copy. Build for a board with
`cargo build --release --target armv7-unknown-linux-musleabihf` (static).
Examples: `examples/hello-plugin`, `plugins/modbus-reader`,
`plugins/mqtt-bridge`.

## Testing without hardware

Topics and TCP peers work the same on a laptop as on a board, so most of
a plugin can be tested on any Linux machine. For devices, the runtime has
a fake backend (serial ports as pty pairs, I2C and GPIO as in-memory
doubles) that its own tests use (`crates/edgeslotd/tests`); `modbus-sim`
simulates a Modbus TCP/RTU meter for `examples/modbus-mqtt`.
`scripts/vm_devices.sh` runs the same plugins against real kernel drivers
(UART, GPIO and I2C controllers emulated by qemu) in an ARM virtual machine.

## Shipping

Pack the folder with the binaries for each architecture into a signed
`.slot` and install it on the device; see [PACKAGE.md](PACKAGE.md).
