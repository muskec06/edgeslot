//! The runtime's own update (faz-2/05): a runtime that does not answer
//! `--version` is refused without stopping plugins; a good one is exec'd
//! (same pid) and kept after its trial; one that dies during its trial is
//! rolled back when the service manager restarts it. The plugin outage of
//! an update is measured.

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
    let d = std::env::temp_dir().join(format!("edgeslot-rt-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// A runtime package: a script (arch `any`) standing in for an edgeslotd
/// build; `body` runs before it execs the real binary.
fn runtime(d: &Path, version: &str, body: &str, stable: u32) -> PathBuf {
    let src = d.join(format!("rt-{version}"));
    fs::create_dir_all(&src).unwrap();
    fs::write(
        src.join("slot.toml"),
        format!("name = \"edgeslotd\"\nversion = \"{version}\"\nexec = \"edgeslotd\"\n[health]\nstable_seconds = {stable}\n"),
    )
    .unwrap();
    fs::write(
        src.join("edgeslotd"),
        format!(
            "#!/bin/sh\nunset EDGESLOT_TEST_ABORT_AFTER_MS\n{body}\nexec \"{EDGESLOTD}\" \"$@\"\n"
        ),
    )
    .unwrap();
    let out = d.join(format!("rt-{version}.slot"));
    package::pack(&src, &[], &out, None).unwrap();
    out
}

/// Stands in for systemd (`Restart=always`): restarts
/// `<root>/edgeslotd/current/edgeslotd run ...` when it exits.
struct Service {
    cmd: Vec<String>,
    log: PathBuf,
    child: Child,
    restarts: u32,
}

impl Service {
    fn start(cmd: Vec<String>, log: PathBuf) -> Self {
        let child = Self::spawn(&cmd, &log);
        Self {
            cmd,
            log,
            child,
            restarts: 0,
        }
    }

    fn spawn(cmd: &[String], log: &Path) -> Child {
        Command::new(&cmd[0])
            .args(&cmd[1..])
            .stdout(Stdio::null())
            .stderr(
                fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(log)
                    .unwrap(),
            )
            .spawn()
            .unwrap()
    }

    fn keep_running(&mut self) {
        if self.child.try_wait().unwrap().is_some() {
            std::thread::sleep(Duration::from_millis(100));
            self.child = Self::spawn(&self.cmd, &self.log);
            self.restarts += 1;
        }
    }

    /// The daemon's plugin process (testee), if running.
    fn plugin(&self) -> Option<u32> {
        let me = self.child.id().to_string();
        fs::read_dir("/proc").unwrap().flatten().find_map(|e| {
            let pid: u32 = e.file_name().to_string_lossy().parse().ok()?;
            let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
            let f: Vec<&str> = stat.rsplit_once(')')?.1.split_whitespace().collect();
            // Only the testee: the daemon also runs `--version` probes.
            let cmd = fs::read(format!("/proc/{pid}/cmdline")).ok()?;
            let testee = String::from_utf8_lossy(&cmd).contains("edgeslot-testee");
            (f[1] == me && f[0] != "Z" && testee).then_some(pid)
        })
    }

    fn wait_log(&mut self, text: &str, secs: u64) -> String {
        let end = Instant::now() + Duration::from_secs(secs);
        loop {
            self.keep_running();
            let log = fs::read_to_string(&self.log).unwrap_or_default();
            if log.contains(text) {
                return log;
            }
            assert!(Instant::now() < end, "no {text:?} in log:\n{log}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn wait_plugin(&mut self, secs: u64) -> u32 {
        let end = Instant::now() + Duration::from_secs(secs);
        loop {
            self.keep_running();
            if let Some(p) = self.plugin() {
                return p;
            }
            assert!(Instant::now() < end, "plugin not running");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn runtime_updates_and_rolls_back() {
    let d = tmp("all");
    let root = d.join("runtime");
    let slot = root.join("edgeslotd");
    let open = Trust::AllowUnsigned;
    let plugins = d.join("plugins/p");
    fs::create_dir_all(&plugins).unwrap();
    fs::write(
        plugins.join("slot.toml"),
        format!("name = \"p\"\nversion = \"1\"\nexec = \"{TESTEE}\"\nargs = [\"sleep\"]\n"),
    )
    .unwrap();
    install::install(&runtime(&d, "1.0", "", 1), &root, &open).unwrap();
    let cmd = vec![
        slot.join(CURRENT)
            .join("edgeslotd")
            .to_string_lossy()
            .into_owned(),
        "run".into(),
        d.join("plugins").to_string_lossy().into_owned(),
        "--state-dir".into(),
        d.join("state").to_string_lossy().into_owned(),
        "--runtime-root".into(),
        root.to_string_lossy().into_owned(),
    ];
    let mut svc = Service::start(cmd, d.join("daemon.log"));
    let p1 = svc.wait_plugin(15);
    let pid = svc.child.id();
    let current = || {
        fs::read_link(slot.join(CURRENT))
            .unwrap()
            .to_string_lossy()
            .into_owned()
    };
    let status = || fs::read_to_string(slot.join(STATUS_FILE)).unwrap();

    // 2.0 does not answer --version: refused, plugin untouched.
    install::install(&runtime(&d, "2.0", "echo broken; exit 1", 1), &root, &open).unwrap();
    svc.wait_log("runtime 2.0: not applied", 15);
    assert_eq!(current(), "1.0");
    assert!(status().contains("\"not_applied\""));
    assert_eq!(svc.plugin(), Some(p1));

    // 3.0 is good: same pid, plugin restarted; measure the outage.
    install::install(&runtime(&d, "3.0", "", 2), &root, &open).unwrap();
    let end = Instant::now() + Duration::from_secs(15);
    while svc.plugin() == Some(p1) {
        assert!(Instant::now() < end, "old plugin never stopped");
        std::thread::sleep(Duration::from_millis(2));
    }
    let gone = Instant::now();
    let p3 = svc.wait_plugin(15);
    let outage = gone.elapsed();
    assert_ne!(p3, p1);
    assert_eq!(svc.child.id(), pid, "not exec'd in place");
    svc.wait_log("runtime 3.0: healthy, kept", 20);
    assert_eq!(current(), "3.0");
    assert!(status().contains("\"ok\""));
    assert_eq!(svc.restarts, 0);
    // Straight to stderr (not captured by the test harness), so
    // vm_run.sh can collect it.
    use std::io::Write;
    let _ = writeln!(
        std::io::stderr(),
        "MEASURE runtime_update_plugin_outage_ms {}",
        outage.as_millis()
    );

    // 4.0 answers --version but dies 1.5 s after starting: the restart
    // finds it on trial and goes back to 3.0.
    install::install(
        &runtime(&d, "4.0", "export EDGESLOT_TEST_ABORT_AFTER_MS=1500", 10),
        &root,
        &open,
    )
    .unwrap();
    svc.wait_log("runtime 3.0 -> 4.0", 15);
    let log = svc.wait_log("rolling back to 3.0", 20);
    assert!(log.contains("test abort"), "{log}");
    assert!(svc.restarts >= 1);
    svc.wait_plugin(15);
    assert_eq!(current(), "3.0");
    assert!(status().contains("\"rolled_back\""));
    assert!(!slot.join("4.0").exists());
    // And it stays up (no abort inherited by 3.0).
    std::thread::sleep(Duration::from_secs(3));
    svc.keep_running();
    assert_eq!(svc.restarts, 1, "{}", fs::read_to_string(&svc.log).unwrap());
    let _ = fs::remove_dir_all(&d);
}
