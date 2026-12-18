# Edgeslot — rules for Claude Code

Edgeslot is a light plugin runtime for Raspberry Pi / BeagleBone class Linux
boards and industrial gateways. Each plugin runs as its own native process,
reaches hardware (serial, I2C, GPIO) only as far as its manifest declares,
and plugins talk over shared memory without copies. Not a Docker
replacement: for small boards where Docker is too heavy.

Planning, status and decisions are not kept in this repository. When a
session works from the fleet server's repository (private), its CLAUDE.md
and docs/STATUS.md lead; this file holds the rules for code here.

## Hardware
- There is no board in a cloud session. Every hardware access sits behind
  an interface with a fake backend (pty for serial, in-memory devices for
  I2C/GPIO); tests run on x86-64 Linux against the fakes.
- ARM: cross builds (aarch64, armv7) in every check; qemu-user smoke tests
  of the ARM binaries where possible.
- Board numbers (memory, latency, start time) are never made up, and an
  x86 number is never written as a board number: "not measured" instead.
  Board results go in as `results/<date>-<name>.json`.
- Writing to real field equipment (inverter, PLC, meter) needs the user's
  explicit approval in that session.

## Core rules
- A plugin is any executable. It talks to the runtime over a Unix socket;
  language independent (the SDKs are a convenience).
- Capability = file descriptor. The runtime opens the device and passes the
  fd; the plugin cannot see /dev. Nothing outside the manifest is opened.
- No copies between plugins: memfd shared ring buffers, fds passed with
  SCM_RIGHTS.
- The runtime is one static binary; idle memory target ≤5 MB (measured on
  a board).
- A crashed plugin restarts alone; that is tested.
- No dependency on a specific product in the core; protocol plugins are
  separate crates.
- Rust stable, cargo workspace, MSRV 1.80; `cargo fmt`, `clippy -D
  warnings`, `cargo test`. `unsafe` only at the fd/mmap boundary, with a
  comment saying why.
- The fleet agent (`edgeslot agent`) and `install.sh --fleet` speak the
  fleet protocol (docs/FLEET.md); the server is in its own repository and
  pins a commit of this one. Push an agent or protocol change here first.

## Commands
- Setup: `bash scripts/setup.sh` · Check: `bash scripts/check.sh` (full log
  in /tmp, the screen shows a summary and errors)
- Measure (x86, quick): `cargo run -p edgeslot-bench --release -- --quick`
- Measure (board, by the user): `bash scripts/board_run.sh <name>`

## Rules of work
- main is always green: push to main only when `bash scripts/check.sh`
  ends with "check: OK". No pull requests unless asked.
- Everything in this repository is English: code, comments, commits, docs.
  No business plans, prices or investor material here.
- Read files narrowly (grep, line ranges); send long output to a file.
- Check the standard library before adding a dependency.
