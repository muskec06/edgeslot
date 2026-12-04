# `.slot` packages

One file carries a plugin for every architecture, like a multi-arch
container image but without layers, a registry or a daemon.

```sh
edgeslotd pack meter/ -o meter.slot --bin out/aarch64/meter --bin out/armv7/meter \
    --bin out/x86_64/meter --bin out/i686/meter
edgeslotd inspect meter.slot
edgeslotd unpack meter.slot /var/lib/edgeslot/plugins/meter   # picks this machine's binary
```

## Layout

An uncompressed ustar archive (readable with `tar -tvf`) with these
members, in this order:

| Member | Content |
| --- | --- |
| `slot.toml` | the manifest; `exec` must be a plain file name |
| `bin/<arch>/<exec>` | one per architecture: `aarch64`, `armv7`, `x86_64`, `i686`, or `any` (scripts) |
| `data/<path>` | other files of the plugin folder, unpacked next to `slot.toml` |
| `SHA256SUMS` | last: `<sha256 hex>  <member>` for every other member, sorted by name |

The architecture of each `--bin` is read from its ELF header (machine and
class, little-endian only); a file without an ELF header is `any`.
Without `--bin`, `pack` uses `<folder>/<exec>`. Packing is reproducible:
member order is fixed, and owner and time fields are zero.

## Unpacking

`unpack` chooses, unless `--arch` is given, the first binary this runtime
can run: its own architecture, then the 32-bit one its kernel usually also
runs (`i686` on `x86_64`, `armv7` on `aarch64`), then `any`. The chosen
binary is written as `<dest>/<exec>` (mode 755), `data/x` as `<dest>/x`.

## What a reader refuses

- any member type but a regular file (links, devices, directories, pax);
- names that are absolute, contain `..`, `.`, empty parts or `\`, are not
  UTF-8, are longer than 100 bytes, or use the ustar prefix field;
- duplicate names, members after `SHA256SUMS`, members outside the layout;
- a member over 64 MiB, more than 256 MiB in total, more than 4096 members;
- any member whose SHA-256 differs from `SHA256SUMS`, or a missing entry.

`unpack` creates the destination itself (it must not exist), opens every
file with `O_CREAT|O_EXCL`, reads and verifies the archive again while
writing, and removes the destination on any error. `SHA256SUMS` is what a
signature covers (faz-2/02).
