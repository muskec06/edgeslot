# Edgeslot

A small plugin runtime for Linux single-board computers and industrial gateways.
Each plugin runs natively in its own process, gets only the hardware it declared
(serial, I2C, GPIO) and talks to other plugins over shared memory.

Status: early proof of concept, nothing usable yet. See `docs/PROJECT.md`
(Turkish) for the plan.

## Build

```sh
bash scripts/setup.sh   # Rust targets for ARM, qemu-user if possible
bash scripts/check.sh   # fmt, clippy, tests, aarch64/armv7 builds, qemu smoke test
```

ARM binaries are static (musl) and linked with `rust-lld`, so no C cross
toolchain is required:

```sh
cargo build --release -p edgeslotd --target aarch64-unknown-linux-musl
```

## Layout

- `crates/edgeslotd` – runtime daemon (single static binary)
- `crates/edgeslot-proto` – wire protocol types
- `crates/edgeslot-sdk` – optional Rust SDK for plugins
- `crates/edgeslot-bench` – footprint and latency benchmarks
- `examples/` – example plugins

## License

Apache-2.0
