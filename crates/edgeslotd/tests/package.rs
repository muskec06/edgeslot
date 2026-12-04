//! `.slot` packages end to end: the CLI packs a real plugin, the unpacked
//! plugin runs under the supervisor; hostile and corrupted archives are
//! refused without writing outside the destination.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use edgeslotd::manifest::{self, Loaded};
use edgeslotd::package;
use edgeslotd::sign::Trust;
use edgeslotd::supervisor::{Config, RunAs, State, Supervisor};

const EDGESLOTD: &str = env!("CARGO_BIN_EXE_edgeslotd");
const TESTEE: &str = env!("CARGO_BIN_EXE_edgeslot-testee");

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("edgeslot-pkgt-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// A fake executable of another architecture (only the ELF header matters).
fn fake_elf(path: &Path, class: u8, machine: u16) {
    let mut h = vec![0u8; 128];
    h[..4].copy_from_slice(b"\x7fELF");
    h[4] = class;
    h[5] = 1;
    h[18..20].copy_from_slice(&machine.to_le_bytes());
    fs::write(path, h).unwrap();
}

fn cli(args: &[&str]) -> (bool, String) {
    let o = Command::new(EDGESLOTD).args(args).output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    (o.status.success(), text)
}

#[test]
fn cli_pack_unpack_and_run() {
    let d = tmp("cli");
    let src = d.join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(
        src.join("slot.toml"),
        "name = \"sleeper\"\nversion = \"0.3.0\"\nexec = \"sleeper\"\nargs = [\"sleep\"]\n",
    )
    .unwrap();
    fs::write(src.join("notes.txt"), "hello\n").unwrap();
    let other = if package::native_arch() == "aarch64" {
        (2u8, 0x3Eu16) // x86_64
    } else {
        (2, 0xB7) // aarch64
    };
    fake_elf(&d.join("other"), other.0, other.1);
    let out = d.join("sleeper.slot");
    let trusted = d.join("trusted");
    fs::create_dir_all(&trusted).unwrap();
    let key = trusted.join("dev");
    let (ok, text) = cli(&["keygen", key.to_str().unwrap(), "--comment", "test key"]);
    assert!(ok, "{text}");
    let key_file = trusted.join("dev.key");
    let (ok, text) = cli(&[
        "pack",
        src.to_str().unwrap(),
        "-o",
        out.to_str().unwrap(),
        "--bin",
        TESTEE,
        "--bin",
        d.join("other").to_str().unwrap(),
        "--sign",
        key_file.to_str().unwrap(),
    ]);
    assert!(ok, "{text}");
    let (ok, text) = cli(&["inspect", out.to_str().unwrap()]);
    assert!(ok, "{text}");
    assert!(text.contains("sleeper 0.3.0"), "{text}");
    assert!(text.contains(package::native_arch()), "{text}");
    assert!(text.contains("data/notes.txt"), "{text}");
    assert!(!text.contains("signed   no"), "{text}");

    // Verification is on by default: no trust dir given and none at the
    // default place (or not ours) -> refused. Both flags -> usage error.
    let dest = d.join("plugins/sleeper");
    fs::create_dir_all(dest.parent().unwrap()).unwrap();
    let (ok, _) = cli(&["unpack", out.to_str().unwrap(), dest.to_str().unwrap()]);
    if !std::path::Path::new(edgeslotd::sign::DEFAULT_TRUST_DIR).exists() {
        assert!(!ok && !dest.exists());
    }
    let _ = fs::remove_dir_all(&dest);
    let (ok, _) = cli(&[
        "unpack",
        out.to_str().unwrap(),
        dest.to_str().unwrap(),
        "--allow-unsigned",
        "--trust",
        trusted.to_str().unwrap(),
    ]);
    assert!(!ok && !dest.exists());

    let (ok, text) = cli(&[
        "unpack",
        out.to_str().unwrap(),
        dest.to_str().unwrap(),
        "--trust",
        trusted.to_str().unwrap(),
    ]);
    assert!(ok && text.contains("signed: "), "{text}");
    assert_eq!(
        fs::read(dest.join("sleeper")).unwrap(),
        fs::read(TESTEE).unwrap()
    );
    assert_eq!(
        fs::read_to_string(dest.join("notes.txt")).unwrap(),
        "hello\n"
    );

    // The unpacked plugin runs as is.
    let file = dest.join("slot.toml");
    let text = fs::read_to_string(&file).unwrap();
    let loaded = Loaded {
        manifest: manifest::parse(&file, &text).unwrap(),
        file,
    };
    let cfg = Config {
        state_dir: d.join("state"),
        cgroup: false,
        run_as: RunAs::Same,
        ..Config::default()
    };
    let (mut sup, _) = Supervisor::new(cfg, vec![loaded]).unwrap();
    sup.start_all();
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        sup.tick();
        if matches!(sup.status()[0].state, State::Running { .. }) {
            break;
        }
        assert!(Instant::now() < end, "{:?}", sup.status());
        std::thread::sleep(Duration::from_millis(10));
    }
    sup.shutdown();

    // Asking for an architecture the package lacks fails cleanly.
    let other_name = if package::native_arch() == "aarch64" {
        "x86_64"
    } else {
        "aarch64"
    };
    let missing = ["armv7", "i686", "x86_64", "aarch64"]
        .into_iter()
        .find(|a| *a != package::native_arch() && *a != other_name)
        .unwrap();
    let (ok, text) = cli(&[
        "unpack",
        out.to_str().unwrap(),
        d.join("x").to_str().unwrap(),
        "--arch",
        missing,
        "--trust",
        trusted.to_str().unwrap(),
    ]);
    assert!(
        !ok && text.contains(&format!("no {missing} binary")),
        "{text}"
    );
    assert!(!d.join("x").exists());
    let _ = fs::remove_dir_all(&d);
}

// ---- hostile archives ---------------------------------------------------

/// A ustar header like a hostile packer would write (any name/type).
fn header(name: &[u8], size: u64, kind: u8) -> [u8; 512] {
    let mut h = [0u8; 512];
    h[..name.len()].copy_from_slice(name);
    let size_s = format!("{size:011o}\0");
    h[124..136].copy_from_slice(size_s.as_bytes());
    h[100..108].copy_from_slice(b"0000644\0");
    h[156] = kind;
    h[257..263].copy_from_slice(b"ustar\0");
    h[263..265].copy_from_slice(b"00");
    h[148..156].copy_from_slice(b"        ");
    let sum: u32 = h.iter().map(|&b| u32::from(b)).sum();
    h[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    h
}

fn archive(members: &[(&[u8], &[u8], u8)]) -> Vec<u8> {
    let mut v = Vec::new();
    for (name, data, kind) in members {
        v.extend_from_slice(&header(name, data.len() as u64, *kind));
        v.extend_from_slice(data);
        v.resize(v.len().div_ceil(512) * 512, 0);
    }
    v.extend_from_slice(&[0u8; 1024]);
    v
}

/// A self-consistent archive (sums included) with the given members.
fn with_sums(members: &[(&[u8], &[u8], u8)]) -> Vec<u8> {
    let mut sums = String::new();
    for (name, data, _) in members {
        let h = edgeslotd::sha256::hex(&edgeslotd::sha256::digest(data));
        sums += &format!("{h}  {}\n", String::from_utf8_lossy(name));
    }
    let mut all = members.to_vec();
    all.push((b"SHA256SUMS", sums.as_bytes(), b'0'));
    archive(&all)
}

const MANIFEST: &[u8] = b"name = \"x\"\nversion = \"1\"\nexec = \"x\"\n";

#[test]
fn hostile_archives_are_refused() {
    let d = tmp("hostile");
    let script: &[u8] = b"#!/bin/sh\n";
    let cases: Vec<(&str, Vec<u8>)> = vec![
        (
            "valid control",
            with_sums(&[(b"slot.toml", MANIFEST, b'0'), (b"bin/any/x", script, b'0')]),
        ),
        (
            "parent dir",
            with_sums(&[
                (b"slot.toml", MANIFEST, b'0'),
                (b"bin/any/x", script, b'0'),
                (b"data/../../evil", b"x", b'0'),
            ]),
        ),
        (
            "absolute",
            with_sums(&[
                (b"slot.toml", MANIFEST, b'0'),
                (b"bin/any/x", script, b'0'),
                (b"/tmp/evil", b"x", b'0'),
            ]),
        ),
        (
            "dot part",
            with_sums(&[
                (b"slot.toml", MANIFEST, b'0'),
                (b"bin/any/x", script, b'0'),
                (b"data/./x", b"x", b'0'),
            ]),
        ),
        (
            "symlink",
            with_sums(&[
                (b"slot.toml", MANIFEST, b'0'),
                (b"bin/any/x", script, b'0'),
                (b"data/link", b"", b'2'),
            ]),
        ),
        (
            "hard link",
            with_sums(&[
                (b"slot.toml", MANIFEST, b'0'),
                (b"bin/any/x", script, b'0'),
                (b"data/hl", b"", b'1'),
            ]),
        ),
        (
            "device",
            with_sums(&[
                (b"slot.toml", MANIFEST, b'0'),
                (b"bin/any/x", script, b'0'),
                (b"data/dev", b"", b'3'),
            ]),
        ),
        (
            "duplicate",
            with_sums(&[
                (b"slot.toml", MANIFEST, b'0'),
                (b"bin/any/x", script, b'0'),
                (b"bin/any/x", script, b'0'),
            ]),
        ),
        (
            "no sums",
            archive(&[(b"slot.toml", MANIFEST, b'0'), (b"bin/any/x", script, b'0')]),
        ),
        (
            "unexpected member",
            with_sums(&[
                (b"slot.toml", MANIFEST, b'0'),
                (b"bin/any/x", script, b'0'),
                (b"etc/x", b"x", b'0'),
            ]),
        ),
        ("no binary", with_sums(&[(b"slot.toml", MANIFEST, b'0')])),
        (
            "exec with slash",
            with_sums(&[
                (
                    b"slot.toml",
                    b"name = \"x\"\nversion = \"1\"\nexec = \"../x\"\n",
                    b'0',
                ),
                (b"bin/any/x", script, b'0'),
            ]),
        ),
    ];
    for (what, bytes) in &cases {
        let f = d.join("p.slot");
        fs::write(&f, bytes).unwrap();
        let dest = d.join("out");
        let r = package::extract(&f, &dest, None, &Trust::AllowUnsigned);
        if *what == "valid control" {
            r.unwrap();
            fs::remove_dir_all(&dest).unwrap();
        } else {
            assert!(r.is_err(), "{what}: accepted");
            assert!(!dest.exists(), "{what}: left a destination");
        }
    }
    // Member after SHA256SUMS, and a size field claiming 8 GiB.
    let mut tail = with_sums(&[(b"slot.toml", MANIFEST, b'0'), (b"bin/any/x", script, b'0')]);
    tail.truncate(tail.len() - 1024);
    tail.extend_from_slice(&archive(&[(b"data/late", b"x", b'0')]));
    let mut huge = archive(&[(b"slot.toml", MANIFEST, b'0')]);
    huge[..512].copy_from_slice(&header(b"slot.toml", 0o777_7777_7777, b'0'));
    for (what, bytes) in [("after sums", tail), ("huge", huge)] {
        let f = d.join("p.slot");
        fs::write(&f, bytes).unwrap();
        assert!(package::inspect(&f).is_err(), "{what}: accepted");
    }
    assert!(!d.join("evil").exists() && !Path::new("/tmp/evil").exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn fuzz_corrupted_packages() {
    let d = tmp("fuzz");
    let script: &[u8] = b"#!/bin/sh\necho hi\n";
    let good = with_sums(&[
        (b"slot.toml", MANIFEST, b'0'),
        (b"bin/any/x", script, b'0'),
        (b"data/a/b.txt", b"payload", b'0'),
    ]);
    let iters: usize = std::env::var("EDGESLOT_FUZZ_ITERS")
        .ok()
        .and_then(|s| s.parse().ok())
        .map_or(400, |n: usize| n / 50);
    let mut x: u64 = 0x5eed_0009;
    let f = d.join("p.slot");
    let dest = d.join("out");
    let mut accepted = 0;
    for _ in 0..iters {
        let mut b = good.clone();
        for _ in 0..1 + (x % 4) {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let i = (x as usize >> 3) % b.len();
            match x % 3 {
                0 => b[i] ^= 1 << (x % 8),
                1 => b[i] = (x >> 40) as u8,
                _ => b.truncate(i),
            }
        }
        fs::write(&f, &b).unwrap();
        match package::extract(&f, &dest, None, &Trust::AllowUnsigned) {
            Ok(_) => {
                accepted += 1;
                fs::remove_dir_all(&dest).unwrap();
            }
            Err(_) => assert!(!dest.exists()),
        }
        // Nothing but the package and (transiently) dest in the folder.
        for e in fs::read_dir(&d).unwrap() {
            let n = e.unwrap().file_name();
            assert!(n == "p.slot", "stray file {n:?}");
        }
    }
    // Only harmless flips (padding, unused header bytes) may pass.
    assert!(
        accepted < iters,
        "{accepted}/{iters} corrupted packages accepted"
    );
    let _ = fs::remove_dir_all(&d);
}
