//! Live version change: a running edgeslotd follows `install`,
//! restarting only the updated plugin; a version it cannot apply is
//! refused and the running one kept.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use edgeslotd::install;
use edgeslotd::package;
use edgeslotd::sign::Trust;

const EDGESLOTD: &str = env!("CARGO_BIN_EXE_edgeslotd");
const TESTEE: &str = env!("CARGO_BIN_EXE_edgeslot-testee");

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("edgeslot-live-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn package(d: &Path, name: &str, version: &str, extra: &str) -> PathBuf {
    let src = d.join(format!("src-{name}-{version}"));
    fs::create_dir_all(&src).unwrap();
    fs::write(
        src.join("slot.toml"),
        format!(
            "name = \"{name}\"\nversion = \"{version}\"\nexec = \"{name}\"\nargs = [\"sleep\"]\n{extra}"
        ),
    )
    .unwrap();
    let out = d.join(format!("{name}-{version}.slot"));
    package::pack(&src, &[PathBuf::from(TESTEE)], &out, None).unwrap();
    out
}

/// Plugin processes of the daemon: (pid, command line).
fn plugins(daemon: u32) -> Vec<(u32, String)> {
    let mut out = Vec::new();
    for e in fs::read_dir("/proc").unwrap().flatten() {
        let Ok(pid) = e.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) else {
            continue;
        };
        let fields: Vec<&str> = stat
            .rsplit_once(')')
            .unwrap()
            .1
            .split_whitespace()
            .collect();
        if fields[1] != daemon.to_string() || fields[0] == "Z" {
            continue;
        }
        // The command line, not /proc/<pid>/exe: under qemu-user (armv7
        // tests) exe is the emulator.
        if let Ok(cmd) = fs::read(format!("/proc/{pid}/cmdline")) {
            out.push((pid, String::from_utf8_lossy(&cmd).replace('\0', " ")));
        }
    }
    out
}

/// Waits until a plugin runs from `<slot>/<version>/`; returns its pid.
fn wait_for(daemon: &mut Child, slot: &str, version: &str) -> u32 {
    let want = format!("/{slot}/{version}/{slot}");
    let end = Instant::now() + Duration::from_secs(15);
    loop {
        assert!(daemon.try_wait().unwrap().is_none(), "daemon exited");
        if let Some((pid, _)) = plugins(daemon.id())
            .into_iter()
            .find(|(_, e)| e.contains(&want))
        {
            return pid;
        }
        assert!(
            Instant::now() < end,
            "{want} not running: {:?}",
            plugins(daemon.id())
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn running_daemon_follows_install() {
    let d = tmp("follow");
    let root = d.join("slots");
    let open = Trust::AllowUnsigned;
    let topic = "[[publish]]\ntopic = \"m/v\"\nrecord_size = 16\n";
    install::install(&package(&d, "meter", "1.0", topic), &root, &open).unwrap();
    install::install(&package(&d, "other", "1.0", ""), &root, &open).unwrap();
    let log = d.join("daemon.log");
    let mut daemon = Command::new(EDGESLOTD)
        .args([
            "run",
            root.to_str().unwrap(),
            "--state-dir",
            d.join("state").to_str().unwrap(),
        ])
        .stdout(Stdio::null())
        .stderr(fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let meter1 = wait_for(&mut daemon, "meter", "1.0");
    let other = wait_for(&mut daemon, "other", "1.0");

    // Upgrade: meter restarts on 2.0, other keeps its process.
    install::install(&package(&d, "meter", "2.0", topic), &root, &open).unwrap();
    let meter2 = wait_for(&mut daemon, "meter", "2.0");
    assert_ne!(meter1, meter2);
    assert!(plugins(daemon.id())
        .iter()
        .all(|(p, e)| *p == meter2 || *p == other && e.contains("/other/1.0/")));

    // A version with a new topic is applied live: its ring is
    // made then.
    let more = format!("{topic}[[publish]]\ntopic = \"m/new\"\nrecord_size = 16\n");
    install::install(&package(&d, "meter", "3.0", &more), &root, &open).unwrap();
    let meter3 = wait_for(&mut daemon, "meter", "3.0");

    // A version that resizes a topic cannot be: 3.0 keeps running.
    let bad = "[[publish]]\ntopic = \"m/v\"\nrecord_size = 32\n";
    install::install(&package(&d, "meter", "4.0", bad), &root, &open).unwrap();
    let end = Instant::now() + Duration::from_secs(10);
    while !fs::read_to_string(&log).unwrap().contains("not applied") {
        assert!(Instant::now() < end, "no refusal logged");
        std::thread::sleep(Duration::from_millis(50));
    }
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(wait_for(&mut daemon, "meter", "3.0"), meter3);

    // A new slot is started while running.
    install::install(&package(&d, "third", "0.1", ""), &root, &open).unwrap();
    wait_for(&mut daemon, "third", "0.1");
    assert_eq!(wait_for(&mut daemon, "other", "1.0"), other);

    rustix::process::kill_process(
        rustix::process::Pid::from_raw(daemon.id() as i32).unwrap(),
        rustix::process::Signal::TERM,
    )
    .unwrap();
    assert!(daemon.wait().unwrap().success());
    let text = fs::read_to_string(&log).unwrap();
    assert!(text.contains("meter: 1.0 -> 2.0"), "{text}");
    assert!(text.contains("meter: 2.0 -> 3.0"), "{text}");
    assert!(text.contains("third: started 0.1"), "{text}");
    let _ = fs::remove_dir_all(&d);
}

/// Remote configuration: the slot's `.config/` is copied to the
/// plugin's work folder when it starts, and a new `config.stamp` restarts
/// the plugin (same version) with the new files.
#[test]
fn a_new_config_stamp_restarts_the_plugin_with_the_new_files() {
    let d = tmp("config");
    let root = d.join("slots");
    let open = Trust::AllowUnsigned;
    install::install(&package(&d, "meter", "1.0", ""), &root, &open).unwrap();
    install::install(&package(&d, "other", "1.0", ""), &root, &open).unwrap();
    let cfg = root.join("meter").join(".config");
    fs::create_dir_all(&cfg).unwrap();
    fs::write(cfg.join("meter.toml"), "rate = 1\n").unwrap();
    fs::write(root.join("meter").join("config.stamp"), "c1 meter.toml 1\n").unwrap();
    let state = d.join("state");
    let log = d.join("daemon.log");
    let mut daemon = Command::new(EDGESLOTD)
        .args([
            "run",
            root.to_str().unwrap(),
            "--state-dir",
            state.to_str().unwrap(),
        ])
        .stdout(Stdio::null())
        .stderr(fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let first = wait_for(&mut daemon, "meter", "1.0");
    let other = wait_for(&mut daemon, "other", "1.0");
    let copy = state
        .join("meter")
        .join("work")
        .join("config")
        .join("meter.toml");
    let listing = || {
        let out = Command::new("find").arg(&d).output().unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned() + &fs::read_to_string(&log).unwrap()
    };
    assert_eq!(
        fs::read_to_string(&copy).ok().as_deref(),
        Some("rate = 1\n"),
        "{}",
        listing()
    );

    fs::write(cfg.join("meter.toml"), "rate = 2\n").unwrap();
    fs::write(root.join("meter").join("config.stamp"), "c1 meter.toml 2\n").unwrap();
    let end = Instant::now() + Duration::from_secs(10);
    let second = loop {
        let pid = wait_for(&mut daemon, "meter", "1.0");
        if pid != first {
            break pid;
        }
        assert!(Instant::now() < end, "not restarted");
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_ne!(first, second);
    assert_eq!(fs::read_to_string(&copy).unwrap(), "rate = 2\n");
    // Only that plugin restarted.
    assert_eq!(wait_for(&mut daemon, "other", "1.0"), other);

    rustix::process::kill_process(
        rustix::process::Pid::from_raw(daemon.id() as i32).unwrap(),
        rustix::process::Signal::TERM,
    )
    .unwrap();
    assert!(daemon.wait().unwrap().success());
    let text = fs::read_to_string(&log).unwrap();
    assert!(
        text.contains("meter: configuration changed, restarted"),
        "{text}"
    );
    let _ = fs::remove_dir_all(&d);
}

/// A restart asked for while a new version is on probation is not its crash.
#[test]
fn a_config_change_during_probation_keeps_the_new_version() {
    let d = tmp("config-trial");
    let root = d.join("slots");
    let open = Trust::AllowUnsigned;
    install::install(&package(&d, "meter", "1.0", ""), &root, &open).unwrap();
    let log = d.join("daemon.log");
    let mut daemon = Command::new(EDGESLOTD)
        .arg("run")
        .arg(&root)
        .arg("--state-dir")
        .arg(d.join("state"))
        .stdout(Stdio::null())
        .stderr(fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    wait_for(&mut daemon, "meter", "1.0");
    let health = "[health]\nstable_seconds = 2\n";
    install::install(&package(&d, "meter", "2.0", health), &root, &open).unwrap();
    let first = wait_for(&mut daemon, "meter", "2.0");
    fs::write(root.join("meter").join("config.stamp"), "c1 meter.toml 1\n").unwrap();
    let text = || fs::read_to_string(&log).unwrap();
    let end = Instant::now() + Duration::from_secs(15);
    while !text().contains("2.0 healthy, kept") {
        assert!(!text().contains("rolled back"), "{}", text());
        assert!(Instant::now() < end, "{}", text());
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(text().contains("meter: configuration changed, restarted"));
    assert_ne!(wait_for(&mut daemon, "meter", "2.0"), first);
    let _ = daemon.kill();
    let _ = daemon.wait();
    let _ = fs::remove_dir_all(&d);
}

/// A configuration rolled back: a plugin that gave up after
/// crashing on its configuration starts again when the stamp changes.
#[test]
fn a_new_config_stamp_starts_a_plugin_that_gave_up() {
    let d = tmp("config-failed");
    let root = d.join("slots");
    let src = d.join("src-meter");
    fs::create_dir_all(&src).unwrap();
    fs::write(
        src.join("slot.toml"),
        "name = \"meter\"\nversion = \"1.0\"\nexec = \"meter\"\nargs = [\"config-crash\", \"meter.toml\", \"0\"]\n",
    )
    .unwrap();
    let pkg = d.join("meter-1.0.slot");
    package::pack(&src, &[PathBuf::from(TESTEE)], &pkg, None).unwrap();
    install::install(&pkg, &root, &Trust::AllowUnsigned).unwrap();
    let cfg = root.join("meter").join(".config");
    fs::create_dir_all(&cfg).unwrap();
    fs::write(cfg.join("meter.toml"), "crash = true\n").unwrap();
    fs::write(root.join("meter").join("config.stamp"), "c1 meter.toml 1\n").unwrap();
    let log = d.join("daemon.log");
    let mut daemon = Command::new(EDGESLOTD)
        .args(["run", root.to_str().unwrap(), "--state-dir"])
        .arg(d.join("state"))
        .stdout(Stdio::null())
        .stderr(fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let run = root.join("meter").join("run.json");
    let state = || {
        fs::read_to_string(&run)
            .unwrap_or_default()
            .contains("\"state\": \"failed\"")
    };
    let end = Instant::now() + Duration::from_secs(20);
    while !state() {
        assert!(Instant::now() < end, "did not give up");
        std::thread::sleep(Duration::from_millis(100));
    }
    fs::write(cfg.join("meter.toml"), "crash = false\n").unwrap();
    fs::write(root.join("meter").join("config.stamp"), "c1 meter.toml 2\n").unwrap();
    wait_for(&mut daemon, "meter", "1.0");
    rustix::process::kill_process(
        rustix::process::Pid::from_raw(daemon.id() as i32).unwrap(),
        rustix::process::Signal::TERM,
    )
    .unwrap();
    assert!(daemon.wait().unwrap().success());
    let text = fs::read_to_string(&log).unwrap();
    assert!(
        text.contains("meter: configuration changed, restarted"),
        "{text}"
    );
    let _ = fs::remove_dir_all(&d);
}

/// Remote restart: a new `restart.stamp` restarts that plugin
/// only; the same stamp again does nothing.
#[test]
fn a_new_restart_stamp_restarts_only_that_plugin() {
    let d = tmp("restart");
    let root = d.join("slots");
    let open = Trust::AllowUnsigned;
    install::install(&package(&d, "meter", "1.0", ""), &root, &open).unwrap();
    install::install(&package(&d, "other", "1.0", ""), &root, &open).unwrap();
    let state = d.join("state");
    let log = d.join("daemon.log");
    let mut daemon = Command::new(EDGESLOTD)
        .args([
            "run",
            root.to_str().unwrap(),
            "--state-dir",
            state.to_str().unwrap(),
        ])
        .stdout(Stdio::null())
        .stderr(fs::File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let first = wait_for(&mut daemon, "meter", "1.0");
    let other = wait_for(&mut daemon, "other", "1.0");
    let restarted = |daemon: &mut Child, before: u32| {
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            let pid = wait_for(daemon, "meter", "1.0");
            if pid != before {
                return pid;
            }
            assert!(Instant::now() < end, "not restarted");
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    fs::write(root.join("meter").join("restart.stamp"), "a1\n").unwrap();
    let second = restarted(&mut daemon, first);
    // The same stamp: nothing; another one: restarted again.
    std::thread::sleep(Duration::from_millis(2500));
    assert_eq!(wait_for(&mut daemon, "meter", "1.0"), second);
    fs::write(root.join("meter").join("restart.stamp"), "a2\n").unwrap();
    restarted(&mut daemon, second);
    assert_eq!(wait_for(&mut daemon, "other", "1.0"), other);

    rustix::process::kill_process(
        rustix::process::Pid::from_raw(daemon.id() as i32).unwrap(),
        rustix::process::Signal::TERM,
    )
    .unwrap();
    assert!(daemon.wait().unwrap().success());
    let text = fs::read_to_string(&log).unwrap();
    assert_eq!(
        text.matches("meter: restart requested, restarted").count(),
        2,
        "{text}"
    );
    let _ = fs::remove_dir_all(&d);
}
