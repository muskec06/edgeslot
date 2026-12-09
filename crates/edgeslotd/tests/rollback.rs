//! Automatic rollback (faz-2/04): a new version that crashes at start,
//! never says Hello, or crashes later is replaced by the previous one, on
//! disk too; a healthy version is kept.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use edgeslotd::install::{self, CURRENT, STATUS_FILE};
use edgeslotd::package;
use edgeslotd::sign::Trust;

const EDGESLOTD: &str = env!("CARGO_BIN_EXE_edgeslotd");
const TESTEE: &str = env!("CARGO_BIN_EXE_edgeslot-testee");

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("edgeslot-rb-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn package(d: &Path, version: &str, args: &str, health: &str) -> PathBuf {
    let src = d.join(format!("src-{version}"));
    fs::create_dir_all(&src).unwrap();
    fs::write(
        src.join("slot.toml"),
        format!(
            "name = \"meter\"\nversion = \"{version}\"\nexec = \"meter\"\nargs = {args}\n[health]\n{health}\n"
        ),
    )
    .unwrap();
    let out = d.join(format!("meter-{version}.slot"));
    package::pack(&src, &[PathBuf::from(TESTEE)], &out, None).unwrap();
    out
}

struct Daemon {
    child: Child,
    log: PathBuf,
}

impl Daemon {
    /// Waits until the daemon log contains `text`.
    fn wait_log(&mut self, text: &str, secs: u64) -> String {
        let end = Instant::now() + Duration::from_secs(secs);
        loop {
            assert!(self.child.try_wait().unwrap().is_none(), "daemon exited");
            let log = fs::read_to_string(&self.log).unwrap();
            if log.contains(text) {
                return log;
            }
            assert!(Instant::now() < end, "no {text:?} in log:\n{log}");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn current(slot: &Path) -> String {
    fs::read_link(slot.join(CURRENT))
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn status(slot: &Path) -> String {
    fs::read_to_string(slot.join(STATUS_FILE)).unwrap()
}

#[test]
fn bad_versions_roll_back_good_one_stays() {
    let d = tmp("all");
    let root = d.join("slots");
    let slot = root.join("meter");
    let open = Trust::AllowUnsigned;
    let ok_health = "stable_seconds = 1";
    install::install(&package(&d, "1.0", "[\"sleep\"]", ok_health), &root, &open).unwrap();
    let log = d.join("daemon.log");
    let mut daemon = Daemon {
        child: Command::new(EDGESLOTD)
            .args([
                "run",
                root.to_str().unwrap(),
                "--state-dir",
                d.join("state").to_str().unwrap(),
            ])
            .stdout(Stdio::null())
            .stderr(fs::File::create(&log).unwrap())
            .spawn()
            .unwrap(),
        log,
    };
    daemon.wait_log("meter Running", 15);

    let cases = [
        ("2.0", "[\"crash\", \"0\"]", "stable_seconds = 5", "crashed"),
        (
            "3.0",
            "[\"sleep\"]",
            "ready_seconds = 2\nstable_seconds = 3",
            "no Hello within 2 s",
        ),
        (
            "4.0",
            "[\"crash\", \"2500\"]",
            "stable_seconds = 8",
            "crashed",
        ),
    ];
    for (version, args, health, why) in cases {
        let p = package(&d, version, args, health);
        install::install(&p, &root, &open).unwrap();
        assert_eq!(current(&slot), version);
        daemon.wait_log(&format!("meter: 1.0 -> {version} (on probation)"), 15);
        let log = daemon.wait_log(&format!("meter: {version} {why}"), 20);
        assert!(log.contains("rolled back to 1.0"), "{log}");
        assert_eq!(current(&slot), "1.0", "{version}");
        assert!(!slot.join(version).exists(), "{version} left on disk");
        let st = status(&slot);
        assert!(
            st.contains("\"rolled_back\"") && st.contains(&format!("\"tried\": \"{version}\"")),
            "{st}"
        );
    }

    // A healthy version (says Hello, runs past stable_seconds) stays.
    let p = package(
        &d,
        "5.0",
        "[\"ready\"]",
        "ready_seconds = 10\nstable_seconds = 2",
    );
    install::install(&p, &root, &open).unwrap();
    daemon.wait_log("meter: 5.0 healthy, kept", 30);
    assert_eq!(current(&slot), "5.0");
    assert!(status(&slot).contains("\"ok\""));

    // A version with a new topic is applied live (faz-22/02).
    let p = package(
        &d,
        "6.0",
        "[\"ready\"]\n[[publish]]\ntopic = \"m/new\"\nrecord_size = 16",
        "stable_seconds = 1",
    );
    install::install(&p, &root, &open).unwrap();
    daemon.wait_log("meter: 6.0 healthy, kept", 30);

    // One that cannot be (the topic resized): current points back at the
    // running one, recorded as not_applied.
    let p = package(
        &d,
        "7.0",
        "[\"ready\"]\n[[publish]]\ntopic = \"m/new\"\nrecord_size = 32",
        "stable_seconds = 1",
    );
    install::install(&p, &root, &open).unwrap();
    daemon.wait_log("not_applied", 15);
    assert_eq!(current(&slot), "6.0");
    assert!(status(&slot).contains("\"not_applied\""));
    let _ = fs::remove_dir_all(&d);
}

/// The run file (faz-6/04): restarts of the running version, its last
/// exit and memory, rewritten as they change; counted afresh per version.
#[test]
fn run_file_counts_restarts_of_the_running_version() {
    let d = tmp("run");
    let root = d.join("slots");
    let slot = root.join("meter");
    let open = Trust::AllowUnsigned;
    // Passes its health check, then crashes every 1.5 s.
    install::install(
        &package(&d, "1.0", "[\"crash\", \"1500\"]", "stable_seconds = 1"),
        &root,
        &open,
    )
    .unwrap();
    let log = d.join("daemon.log");
    let mut daemon = Daemon {
        child: Command::new(EDGESLOTD)
            .args([
                "run",
                root.to_str().unwrap(),
                "--state-dir",
                d.join("state").to_str().unwrap(),
            ])
            .stdout(Stdio::null())
            .stderr(fs::File::create(&log).unwrap())
            .spawn()
            .unwrap(),
        log,
    };
    let run = |slot: &Path| -> String {
        fs::read_to_string(slot.join(install::RUN_FILE)).unwrap_or_default()
    };
    let end = Instant::now() + Duration::from_secs(20);
    while !run(&slot).contains("\"restarts\": 2,") {
        assert!(Instant::now() < end, "{}", run(&slot));
        std::thread::sleep(Duration::from_millis(100));
    }
    let r = run(&slot);
    assert!(r.contains("\"version\": \"1.0\""), "{r}");
    assert!(!r.contains("\"last_exit\": null"), "{r}");
    // While running: a pid, its memory and start time.
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        let r = run(&slot);
        if r.contains("\"state\": \"running\"") {
            assert!(
                !r.contains("\"rss_kb\": null") && !r.contains("\"started_unix\": null"),
                "{r}"
            );
            break;
        }
        assert!(Instant::now() < end, "{r}");
        std::thread::sleep(Duration::from_millis(100));
    }
    // A new version starts from zero restarts.
    install::install(
        &package(
            &d,
            "2.0",
            "[\"ready\"]",
            "ready_seconds = 10\nstable_seconds = 1",
        ),
        &root,
        &open,
    )
    .unwrap();
    daemon.wait_log("meter: 2.0 healthy, kept", 30);
    let end = Instant::now() + Duration::from_secs(5);
    while !run(&slot).contains("\"version\": \"2.0\"") {
        assert!(Instant::now() < end, "{}", run(&slot));
        std::thread::sleep(Duration::from_millis(100));
    }
    let r = run(&slot);
    assert!(
        r.contains("\"restarts\": 0,") && r.contains("\"state\": \"running\""),
        "{r}"
    );
    let _ = fs::remove_dir_all(&d);
}
