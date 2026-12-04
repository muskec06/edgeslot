//! Atomic install (faz-2/03): the installer is SIGKILLed at every step and
//! the slot must afterwards be on the old or the new version, complete.

use std::fs;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use edgeslotd::install::{self, CURRENT, PREVIOUS};
use edgeslotd::manifest;
use edgeslotd::package;
use edgeslotd::sign::Trust;

const EDGESLOTD: &str = env!("CARGO_BIN_EXE_edgeslotd");
/// The plugin "binary": a script (arch `any`) keeps the many installs fast.
const SCRIPT: &[u8] = b"#!/bin/sh\nexec sleep 1000\n";
const STEPS: [&str; 5] = ["extracted", "synced", "renamed", "previous", "linked"];

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("edgeslot-inst-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// A package of the testee as plugin "meter" at `version`, with a data
/// file naming the version.
fn package(d: &Path, version: &str) -> PathBuf {
    let src = d.join(format!("src-{version}"));
    let _ = fs::remove_dir_all(&src);
    fs::create_dir_all(&src).unwrap();
    fs::write(
        src.join("slot.toml"),
        format!(
            "name = \"meter\"\nversion = \"{version}\"\nexec = \"meter\"\nargs = [\"sleep\"]\n"
        ),
    )
    .unwrap();
    fs::write(src.join("version.txt"), version).unwrap();
    fs::write(src.join("meter"), SCRIPT).unwrap();
    let out = d.join(format!("meter-{version}.slot"));
    package::pack(&src, &[], &out, None).unwrap();
    out
}

fn cli_install(pkg: &Path, root: &Path, crash: Option<&str>) -> std::process::ExitStatus {
    let mut c = Command::new(EDGESLOTD);
    c.args([
        "install",
        pkg.to_str().unwrap(),
        "--root",
        root.to_str().unwrap(),
        "--allow-unsigned",
    ]);
    if let Some(step) = crash {
        c.env("EDGESLOT_INSTALL_CRASH", step);
    }
    c.output().unwrap().status
}

/// The slot's current version, after checking it is complete and
/// consistent; panics otherwise.
fn current(root: &Path) -> Option<String> {
    let slot = root.join("meter");
    let v = fs::read_link(slot.join(CURRENT)).ok()?;
    let v = v.to_str().unwrap().to_string();
    let dir = slot.join(&v);
    let m = manifest::parse(
        &dir.join("slot.toml"),
        &fs::read_to_string(dir.join("slot.toml")).unwrap(),
    )
    .unwrap();
    assert_eq!(m.version, v, "manifest of another version");
    assert_eq!(fs::read_to_string(dir.join("version.txt")).unwrap(), v);
    assert_eq!(fs::read(dir.join("meter")).unwrap(), SCRIPT);
    Some(v)
}

/// Every entry of the slot folder, sorted.
fn entries(root: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(root.join("meter"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

#[test]
fn crash_at_every_step_leaves_old_or_new() {
    let d = tmp("crash");
    let v1 = package(&d, "1.0");
    let v2 = package(&d, "2.0");
    for step in STEPS {
        // First install crashing: nothing or 1.0 (no "previous" step).
        if step != "previous" {
            let root = d.join(format!("first-{step}"));
            let st = cli_install(&v1, &root, Some(step));
            assert_eq!(st.signal(), Some(9), "{step}: did not crash");
            install::recover(&root).unwrap();
            let want = (step == "linked").then(|| "1.0".to_string());
            assert_eq!(current(&root), want, "first install, crash at {step}");
            if want.is_none() {
                assert_eq!(entries(&root), [".edgeslot-slot"], "{step}");
            }
        }

        // Upgrade crashing: 1.0 or 2.0.
        let root = d.join(format!("upgrade-{step}"));
        assert!(cli_install(&v1, &root, None).success());
        let st = cli_install(&v2, &root, Some(step));
        assert_eq!(st.signal(), Some(9), "{step}: did not crash");
        install::recover(&root).unwrap();
        let got = current(&root).unwrap();
        assert_eq!(
            got,
            if step == "linked" { "2.0" } else { "1.0" },
            "upgrade, crash at {step}"
        );
        let e = entries(&root);
        assert!(
            e.iter()
                .all(|n| !n.starts_with(".tmp-") && !n.ends_with(".new")),
            "{step}: leftovers {e:?}"
        );
        // The daemon finds exactly the current version.
        let found = manifest::discover(&root).unwrap();
        assert_eq!(
            found,
            [fs::canonicalize(root.join("meter").join(&got).join("slot.toml")).unwrap()]
        );
        // And installing again completes the upgrade.
        assert!(cli_install(&v2, &root, None).success());
        assert_eq!(current(&root).unwrap(), "2.0");
        assert_eq!(
            fs::read_link(root.join("meter").join(PREVIOUS)).unwrap(),
            Path::new("1.0")
        );
        assert_eq!(
            entries(&root),
            [".edgeslot-slot", "1.0", "2.0", "current", "previous"]
        );
    }
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn versions_are_kept_bounded_and_clashes_refused() {
    let d = tmp("keep");
    let root = d.join("slots");
    let open = Trust::AllowUnsigned;
    let pk: Vec<PathBuf> = ["1", "2", "3"].iter().map(|v| package(&d, v)).collect();
    for p in &pk {
        install::install(p, &root, &open).unwrap();
    }
    assert_eq!(
        entries(&root),
        [".edgeslot-slot", "2", "3", "current", "previous"]
    );
    // Back to 2 (still on disk): only the links move.
    let i = install::install(&pk[1], &root, &open).unwrap();
    assert_eq!((i.arch, i.previous.as_deref()), (None, Some("3")));
    assert_eq!(current(&root).unwrap(), "2");
    // Same version, other content: refused, nothing changed.
    let src = d.join("src-3");
    fs::write(src.join("version.txt"), "3 but different").unwrap();
    let other = d.join("other-3.slot");
    package::pack(&src, &[], &other, None).unwrap();
    let e = install::install(&other, &root, &open).unwrap_err();
    assert!(e.contains("other content"), "{e}");
    assert_eq!(current(&root).unwrap(), "2");
    // Unsigned package with a trust list: refused before writing.
    let keys = d.join("keys");
    fs::create_dir_all(&keys).unwrap();
    edgeslotd::sign::keygen(&keys.join("k"), "").unwrap();
    let trust = Trust::from_dir(&keys).unwrap();
    let fresh = d.join("fresh");
    assert!(install::install(&pk[0], &fresh, &trust).is_err());
    assert!(!fresh.join("meter").exists());
    // A plain plugin folder of the same name is never touched.
    let plain = d.join("plain");
    fs::create_dir_all(plain.join("meter/lib")).unwrap();
    let e = install::install(&pk[0], &plain, &open).unwrap_err();
    assert!(e.contains("not an installed slot"), "{e}");
    install::recover(&plain).unwrap();
    assert!(plain.join("meter/lib").exists());
    let _ = fs::remove_dir_all(&d);
}
