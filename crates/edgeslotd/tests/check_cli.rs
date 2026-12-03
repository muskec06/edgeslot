//! End-to-end tests of `edgeslotd check <folder>`.

use std::path::PathBuf;
use std::process::{Command, Output};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn run_check(dir: PathBuf) -> Output {
    Command::new(env!("CARGO_BIN_EXE_edgeslotd"))
        .arg("check")
        .arg(dir)
        .output()
        .unwrap()
}

#[test]
fn example_slots_are_valid() {
    let out = run_check(root().join("../../examples/slots"));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{stdout}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout.contains("3 manifest(s), 0 error(s)"), "{stdout}");
    assert!(stdout.contains("counter 0.1.0"), "{stdout}");
}

#[test]
fn conflicting_serial_port_fails() {
    let out = run_check(root().join("tests/fixtures/conflict"));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stderr.contains("b/slot.toml: needs.serial[0].path"),
        "{stderr}"
    );
    assert!(stderr.contains("/dev/ttyS0 already claimed"), "{stderr}");
}

#[test]
fn unknown_field_fails_with_file_and_field() {
    let out = run_check(root().join("tests/fixtures/unknown-field"));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr.contains("x/slot.toml: line 6"), "{stderr}");
    assert!(stderr.contains("swap_mb"), "{stderr}");
}

#[test]
fn empty_folder_fails() {
    let out = run_check(root().join("src"));
    assert_eq!(out.status.code(), Some(1));
}
