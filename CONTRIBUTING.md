# Contributing

Bug reports and patches are welcome. Vulnerabilities: see
[SECURITY.md](SECURITY.md), not a public issue.

## Working on the code

- Setup: `bash scripts/setup.sh`. Check: `bash scripts/check.sh`; a change
  is ready when it ends with "check: OK" (it takes a while: tests, ARM
  builds, qemu runs, installer and documentation checks).
- Rust stable, MSRV 1.80, `cargo fmt`, `clippy -D warnings`. `unsafe` only
  at the fd/mmap boundary, with a comment saying why.
- Check the standard library before adding a dependency; the runtime stays
  one small static binary.
- No board is needed: every hardware access has a fake backend, and tests
  run against the fakes.
- Everything in the repository is in English.

## Measurements

Never write an x86 or emulated number as a board number; say "not measured"
instead ([docs/MEASURING.md](docs/MEASURING.md)). Results from a real board
are especially welcome: `bash scripts/board_run.sh <name>`.

## License

Contributions are accepted under the [Apache License 2.0](LICENSE), as its
section 5 describes.
