//! Supervisor behaviour with real processes (the `edgeslot-testee` plugin).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use edgeslotd::manifest::{self, Loaded};
use edgeslotd::supervisor::{Config, Exit, RunAs, State, Status, Supervisor};

const TESTEE: &str = env!("CARGO_BIN_EXE_edgeslot-testee");

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("edgeslot-sup-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// Writes `<dir>/plugins/<name>/slot.toml` running the testee with `args`.
fn plugin(dir: &Path, name: &str, args: &[&str], extra: &str) -> Loaded {
    let pdir = dir.join("plugins").join(name);
    fs::create_dir_all(&pdir).unwrap();
    let args: Vec<String> = args.iter().map(|a| format!("{a:?}")).collect();
    let text = format!(
        "name = {name:?}\nversion = \"1\"\nexec = {TESTEE:?}\nargs = [{}]\n{extra}",
        args.join(", ")
    );
    // Test plugins write their reports into the test folder.
    let text = with_write(text, dir);
    let file = pdir.join("slot.toml");
    fs::write(&file, &text).unwrap();
    Loaded {
        manifest: manifest::parse(&file, &text).unwrap(),
        file,
    }
}

fn cfg(dir: &Path) -> Config {
    Config {
        state_dir: dir.join("state"),
        backoff_initial: Duration::from_millis(20),
        backoff_max: Duration::from_millis(100),
        max_failures: 100,
        stop_grace: Duration::from_millis(300),
        cgroup: false,
        run_as: RunAs::Same,
        ..Config::default()
    }
}

fn run_for(sup: &mut Supervisor, d: Duration) {
    let end = Instant::now() + d;
    while Instant::now() < end {
        sup.tick();
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn wait_until(sup: &mut Supervisor, mut f: impl FnMut(&[Status]) -> bool) -> Vec<Status> {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        sup.tick();
        let st = sup.status();
        if f(&st) {
            return st;
        }
        assert!(Instant::now() < end, "timed out; status: {st:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn get<'a>(st: &'a [Status], name: &str) -> &'a Status {
    st.iter().find(|s| s.name == name).unwrap()
}

/// True if `pid` exists and is not a zombie.
fn alive(pid: u32) -> bool {
    match fs::read_to_string(format!("/proc/{pid}/stat")) {
        Ok(s) => s.rsplit(')').next().unwrap().split_whitespace().next() != Some("Z"),
        Err(_) => false,
    }
}

fn read_pid(file: &Path) -> u32 {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        if let Ok(s) = fs::read_to_string(file) {
            if let Ok(p) = s.trim().parse() {
                return p;
            }
        }
        assert!(Instant::now() < end, "no pid in {}", file.display());
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn wait_dead(pid: u32) {
    let end = Instant::now() + Duration::from_secs(5);
    while alive(pid) {
        assert!(Instant::now() < end, "pid {pid} still alive");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Set by check.sh when the armv7 tests run under qemu-user, which ignores
/// RLIMIT_DATA/AS and hides its own fds from /proc/self/fd.
fn under_qemu(test: &str) -> bool {
    let q = std::env::var_os("EDGESLOT_UNDER_QEMU").is_some();
    if q {
        eprintln!("SKIP {test}: not meaningful under qemu-user");
    }
    q
}

#[test]
fn crash_restarts_only_that_plugin() {
    let d = tmp("crash");
    let a = plugin(&d, "steady", &["sleep"], "");
    let b = plugin(&d, "flaky", &["crash", "30"], "");
    let (mut sup, _) = Supervisor::new(cfg(&d), vec![a, b]).unwrap();
    sup.start_all();
    let State::Running { pid: steady_pid } = get(&sup.status(), "steady").state else {
        panic!("steady not running");
    };
    let st = wait_until(&mut sup, |st| get(st, "flaky").restarts >= 3);
    let steady = get(&st, "steady");
    assert_eq!(steady.state, State::Running { pid: steady_pid });
    assert_eq!(steady.restarts, 0);
    assert_eq!(get(&st, "flaky").last_exit, Some(Exit::Code(3)));
    assert!(alive(steady_pid));
    sup.shutdown();
    assert!(!alive(steady_pid));
}

#[test]
fn consecutive_failures_stop_restarting() {
    let d = tmp("maxfail");
    let p = plugin(&d, "bad", &["crash", "0"], "");
    let mut c = cfg(&d);
    c.max_failures = 3;
    let (mut sup, _) = Supervisor::new(c, vec![p]).unwrap();
    sup.start_all();
    let st = wait_until(&mut sup, |st| matches!(st[0].state, State::Failed(_)));
    assert_eq!(st[0].restarts, 2);
    run_for(&mut sup, Duration::from_millis(200));
    assert_eq!(sup.status()[0].restarts, 2);
}

#[test]
fn clean_exit_is_not_restarted() {
    let d = tmp("exit0");
    let p = plugin(&d, "once", &["exit0"], "");
    let (mut sup, _) = Supervisor::new(cfg(&d), vec![p]).unwrap();
    sup.start_all();
    let st = wait_until(&mut sup, |st| st[0].state == State::Done);
    assert_eq!(st[0].restarts, 0);
    assert_eq!(st[0].last_exit, Some(Exit::Code(0)));
}

/// System-wide memory exhaustion (no cgroup limit): the kernel must kill the
/// hog plugin, not the runtime (this test process) or a small plugin; the
/// hog is restarted. Exhausts the machine's memory, so it runs only where
/// asked to (scripts/vm_run.sh sets EDGESLOT_OOM_TEST).
#[test]
fn system_oom_kills_plugin_not_runtime() {
    if std::env::var_os("EDGESLOT_OOM_TEST").is_none() {
        eprintln!("SKIP system_oom_kills_plugin_not_runtime: set EDGESLOT_OOM_TEST=1 (VM only)");
        return;
    }
    let d = tmp("sysoom");
    let hog = plugin(&d, "hog", &["alloc", "1000000"], "");
    let small = plugin(&d, "small", &["alloc", "4"], "");
    let (mut sup, _) = Supervisor::new(cfg(&d), vec![hog, small]).unwrap();
    sup.start_all();
    // Filling RAM takes a while in an emulated VM.
    let end = Instant::now() + Duration::from_secs(120);
    let st = loop {
        sup.tick();
        let st = sup.status();
        if get(&st, "hog").restarts >= 1 {
            break st;
        }
        assert!(Instant::now() < end, "hog never killed: {st:?}");
        std::thread::sleep(Duration::from_millis(5));
    };
    let hog = get(&st, "hog");
    assert_eq!(hog.last_exit, Some(Exit::Signal(9)), "{hog:?}");
    let State::Running { pid } = get(&st, "small").state else {
        unreachable!()
    };
    run_for(&mut sup, Duration::from_millis(500));
    // The small plugin was never killed.
    let small = get(&sup.status(), "small").clone();
    assert_eq!(small.restarts, 0, "{small:?}");
    assert!(alive(pid));
    sup.shutdown();
}

#[test]
fn memory_limit_stops_plugin_and_spares_others() {
    if under_qemu("memory_limit_stops_plugin_and_spares_others") {
        return;
    }
    let d = tmp("mem");
    let hog = plugin(&d, "hog", &["alloc", "64"], "[limits]\nmemory_mb = 16\n");
    let small = plugin(&d, "small", &["alloc", "4"], "[limits]\nmemory_mb = 16\n");
    let mut c = cfg(&d);
    c.max_failures = 1;
    let (mut sup, warnings) = Supervisor::new(c, vec![hog, small]).unwrap();
    assert!(
        warnings.iter().any(|w| w.contains("RLIMIT_DATA")),
        "{warnings:?}"
    );
    sup.start_all();
    let st = wait_until(&mut sup, |st| {
        matches!(get(st, "hog").state, State::Failed(_))
    });
    assert!(get(&st, "hog").last_exit.unwrap().is_failure());
    let log = fs::read_to_string(sup.log_path("hog")).unwrap();
    assert!(!log.contains("allocated 64 MB"), "{log}");
    run_for(&mut sup, Duration::from_millis(200));
    assert!(matches!(
        get(&sup.status(), "small").state,
        State::Running { .. }
    ));
    let small_log = fs::read_to_string(sup.log_path("small")).unwrap();
    assert!(small_log.contains("allocated 4 MB"), "{small_log}");
    sup.shutdown();
}

#[test]
fn clean_environment_own_workdir_and_log() {
    // Only the runtime's variables and the manifest's [env] reach a plugin.
    if under_qemu("clean_environment_own_workdir_and_log") {
        return;
    }
    let d = tmp("env");
    // An fd the runtime inherited without close-on-exec must not reach plugins.
    let (leak_r, _leak_w) = rustix::pipe::pipe().unwrap();
    let p = plugin(
        &d,
        "envy",
        &["env", "${SLOT_DIR}", "${ARCH}"],
        "[env]\nMQTT_HOST = \"broker=1\"\nCA_FILE = \"${SLOT_DIR}/files/ca.crt\"\n",
    );
    let (mut sup, _) = Supervisor::new(cfg(&d), vec![p]).unwrap();
    sup.start_all();
    let log_path = sup.log_path("envy");
    let end = Instant::now() + Duration::from_secs(5);
    let log = loop {
        let s = fs::read_to_string(&log_path).unwrap_or_default();
        if s.contains("\nfds ") || Instant::now() > end {
            break s;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    sup.shutdown();
    let vars: Vec<&str> = log
        .lines()
        .filter_map(|l| l.strip_prefix("env "))
        .map(|l| l.split('=').next().unwrap())
        .collect();
    let mut sorted = vars.clone();
    sorted.sort();
    assert_eq!(
        sorted,
        [
            "CA_FILE",
            "EDGESLOT_CONTROL_FD",
            "EDGESLOT_PLUGIN",
            "HOME",
            "MQTT_HOST",
            "PATH",
            "TMPDIR"
        ],
        "{log}"
    );
    // ${SLOT_DIR} and ${ARCH} in args.
    let want = format!(
        "\nargs {} {}\n",
        std::path::absolute(d.join("plugins/envy"))
            .unwrap()
            .display(),
        edgeslotd::package::native_arch()
    );
    assert!(log.contains(&want), "{log}");
    // The manifest's [env], value passed as is, ${SLOT_DIR} expanded.
    assert!(log.contains("\nenv MQTT_HOST=broker=1\n"), "{log}");
    let ca = format!(
        "\nenv CA_FILE={}/files/ca.crt\n",
        std::path::absolute(d.join("plugins/envy"))
            .unwrap()
            .display()
    );
    assert!(log.contains(&ca), "{log}");
    // Only stdio and the control socket are inherited.
    let ctl = log
        .lines()
        .find_map(|l| l.strip_prefix("env EDGESLOT_CONTROL_FD="))
        .unwrap();
    assert!(log.contains(&format!("fds 0 1 2 {ctl}\n")), "{log}");
    drop(leak_r);
    assert!(log.contains("env EDGESLOT_PLUGIN=envy"), "{log}");
    // The kernel's OOM killer picks plugins before the runtime.
    assert!(log.contains("\noom 500\n"), "{log}");
    let work = d.join("state/envy/work");
    assert!(log.contains(&format!("cwd {}", work.display())), "{log}");
}

#[test]
fn shutdown_leaves_no_processes() {
    let d = tmp("shutdown");
    let pidfile = d.join("orphan.pid");
    let a = plugin(&d, "parent", &["orphan", pidfile.to_str().unwrap()], "");
    let b = plugin(&d, "stubborn", &["ignore-term"], "");
    let (mut sup, _) = Supervisor::new(cfg(&d), vec![a, b]).unwrap();
    sup.start_all();
    let grandchild = read_pid(&pidfile);
    let State::Running { pid: stubborn } = get(&sup.status(), "stubborn").state else {
        panic!()
    };
    // Give the stubborn plugin time to install its SIGTERM handler.
    let log = sup.log_path("stubborn");
    let end = Instant::now() + Duration::from_secs(5);
    while !fs::read_to_string(&log)
        .unwrap_or_default()
        .contains("ignoring")
    {
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(alive(grandchild) && alive(stubborn));
    let t = Instant::now();
    sup.shutdown();
    assert!(
        t.elapsed() >= Duration::from_millis(250),
        "SIGKILL came before grace"
    );
    assert!(!alive(grandchild));
    assert!(!alive(stubborn));
    assert!(sup.status().iter().all(|s| s.state == State::Stopped));
}

#[test]
fn crashed_plugin_leftovers_are_killed() {
    let d = tmp("leftover");
    let pidfile = d.join("orphan.pid");
    let p = plugin(
        &d,
        "leaky",
        &["orphan-crash", pidfile.to_str().unwrap()],
        "",
    );
    let mut c = cfg(&d);
    c.max_failures = 1;
    let (mut sup, _) = Supervisor::new(c, vec![p]).unwrap();
    sup.start_all();
    let grandchild = read_pid(&pidfile);
    wait_until(&mut sup, |st| matches!(st[0].state, State::Failed(_)));
    run_for(&mut sup, Duration::from_millis(50));
    wait_dead(grandchild);
}

#[test]
fn daemon_stops_plugins_on_sigterm() {
    let d = tmp("daemon");
    // The daemon runs plugins as nobody when root: let them write the pid.
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&d, fs::Permissions::from_mode(0o777)).unwrap();
    let pidfile = d.join("orphan.pid");
    plugin(&d, "parent", &["orphan", pidfile.to_str().unwrap()], "");
    let mut daemon = Command::new(env!("CARGO_BIN_EXE_edgeslotd"))
        .arg("run")
        .arg(d.join("plugins"))
        .arg("--state-dir")
        .arg(d.join("state"))
        .spawn()
        .unwrap();
    let grandchild = read_pid(&pidfile);
    assert!(alive(grandchild));
    rustix::process::kill_process(
        rustix::process::Pid::from_raw(daemon.id() as i32).unwrap(),
        rustix::process::Signal::TERM,
    )
    .unwrap();
    assert!(daemon.wait().unwrap().success());
    wait_dead(grandchild);
}

#[test]
fn relative_exec_from_relative_manifest_dir() {
    // `edgeslotd run examples/x` gives relative manifest paths; the plugin
    // still starts although it runs in its own work dir.
    let rel = PathBuf::from(format!("target/edgeslot-rel-{}", std::process::id()));
    let _ = fs::remove_dir_all(&rel);
    let pdir = rel.join("plugins/relp");
    fs::create_dir_all(pdir.join("bin")).unwrap();
    std::os::unix::fs::symlink(TESTEE, pdir.join("bin/testee")).unwrap();
    let text = "name = \"relp\"\nversion = \"1\"\nexec = \"bin/testee\"\nargs = [\"sleep\"]\n";
    let file = pdir.join("slot.toml");
    fs::write(&file, text).unwrap();
    let p = Loaded {
        manifest: manifest::parse(&file, text).unwrap(),
        file,
    };
    let state = std::env::temp_dir().join(format!("edgeslot-rel-{}", std::process::id()));
    let (mut sup, _) = Supervisor::new(cfg(&state), vec![p]).unwrap();
    sup.start_all();
    let st = wait_until(&mut sup, |st| {
        matches!(get(st, "relp").state, State::Running { .. })
    });
    assert!(matches!(get(&st, "relp").state, State::Running { .. }));
    run_for(&mut sup, Duration::from_millis(200));
    assert!(
        matches!(get(&sup.status(), "relp").state, State::Running { .. }),
        "{:?}",
        sup.status()
    );
    sup.shutdown();
    let _ = fs::remove_dir_all(&rel);
}

/// Adds `dir` to the manifest's `needs.write` (the sandbox allows only the
/// work dir otherwise).
fn with_write(text: String, dir: &Path) -> String {
    let line = format!("write = [{:?}]\n", dir.display().to_string());
    if text.contains("[needs]\n") {
        text.replacen("[needs]\n", &format!("[needs]\n{line}"), 1)
    } else {
        format!("{text}\n[needs]\n{line}")
    }
}

#[test]
fn a_plugin_waits_for_the_ones_in_its_after() {
    let d = tmp("after");
    let port = (20_000 + std::process::id() % 20_000) as u16;
    let p = port.to_string();
    let db = plugin(
        &d,
        "db",
        &["listen", &p, "600"],
        &format!("ready_port = {port}\n[needs]\nnet = \"local\"\n"),
    );
    let app = plugin(
        &d,
        "app",
        &["connect-probe", &p],
        "after = [\"db\"]\n[needs]\nnet = \"local\"\n",
    );
    // `app` comes first: the order of the set does not matter.
    let (mut sup, _) = Supervisor::new(cfg(&d), vec![app, db]).unwrap();
    sup.start_all();
    let st = sup.status();
    assert_eq!(get(&st, "app").state, State::Waiting, "{st:?}");
    let log = sup.log_path("app");
    let end = Instant::now() + Duration::from_secs(10);
    let line = loop {
        sup.tick();
        let text = fs::read_to_string(&log).unwrap_or_default();
        if let Some(l) = text.lines().find(|l| l.starts_with("probe ")) {
            break l.to_string();
        }
        assert!(Instant::now() < end, "{:?}", sup.status());
        std::thread::sleep(Duration::from_millis(5));
    };
    // Started once the port was open: the first attempt connects.
    assert_eq!(line, "probe connect=ok");
    let st = sup.status();
    let State::Running { pid: app_pid } = get(&st, "app").state else {
        panic!("{st:?}");
    };
    assert_eq!(get(&st, "app").restarts, 0);
    // A crash of `db` restarts `db` only.
    let State::Running { pid: db_pid } = get(&st, "db").state else {
        panic!("{st:?}");
    };
    rustix::process::kill_process_group(
        rustix::process::Pid::from_raw(db_pid as i32).unwrap(),
        rustix::process::Signal::KILL,
    )
    .unwrap();
    let st = wait_until(&mut sup, |st| get(st, "db").restarts >= 1);
    assert_eq!(
        get(&st, "app").state,
        State::Running { pid: app_pid },
        "{st:?}"
    );
    sup.shutdown();
}

#[test]
fn a_dependency_that_never_gets_ready_holds_only_until_after_timeout() {
    let d = tmp("after-timeout");
    // `db`'s ready_port is never opened (an image port the program leaves
    // off). Held bound but not listening: no other test or outgoing
    // connection can take it, and a connect to it is refused.
    use rustix::net::{bind, getsockname, socket, AddressFamily, SocketType};
    let hold = socket(AddressFamily::INET, SocketType::STREAM, None).unwrap();
    bind(
        &hold,
        &std::net::SocketAddrV4::new(std::net::Ipv4Addr::LOCALHOST, 0),
    )
    .unwrap();
    let port = match std::net::SocketAddr::try_from(getsockname(&hold).unwrap()) {
        Ok(a) => a.port(),
        Err(_) => unreachable!("an INET socket"),
    };
    let db = plugin(
        &d,
        "db",
        &["sleep"],
        &format!("ready_port = {port}\n[needs]\nnet = \"local\"\n"),
    );
    let quick = plugin(
        &d,
        "quick",
        &["sleep"],
        "after = [\"db\"]\nafter_timeout = 1\n",
    );
    let patient = plugin(
        &d,
        "patient",
        &["sleep"],
        "after = [\"db\"]\nafter_timeout = 0\n",
    );
    let (mut sup, _) = Supervisor::new(cfg(&d), vec![quick, patient, db]).unwrap();
    // The timeout starts inside start_all: measure from before it (under
    // qemu-user start_all itself takes a noticeable part of the second).
    let t0 = Instant::now();
    sup.start_all();
    assert_eq!(get(&sup.status(), "quick").state, State::Waiting);
    let st = wait_until(&mut sup, |st| {
        matches!(get(st, "quick").state, State::Running { .. })
    });
    let waited = t0.elapsed();
    assert!(waited >= Duration::from_millis(900), "{waited:?}");
    assert!(waited < Duration::from_secs(4), "{waited:?}");
    assert_eq!(get(&st, "patient").state, State::Waiting, "{st:?}");
    sup.shutdown();
}

#[test]
fn after_names_and_cycles_are_checked() {
    let d = tmp("after-bad");
    let set = |list: &[(&str, &str)]| -> Vec<String> {
        let loaded: Vec<Loaded> = list
            .iter()
            .map(|(n, extra)| plugin(&d, n, &["sleep"], extra))
            .collect();
        manifest::validate_set(&loaded)
            .0
            .iter()
            .map(ToString::to_string)
            .collect()
    };
    let e = set(&[("a", "after = [\"ghost\"]\n")]);
    assert!(
        e.iter().any(|x| x.contains("no plugin named 'ghost'")),
        "{e:?}"
    );
    let e = set(&[
        ("a", "after = [\"b\"]\n"),
        ("b", "after = [\"c\"]\n"),
        ("c", "after = [\"a\"]\n"),
    ]);
    assert!(e.iter().any(|x| x.contains("a -> b -> c -> a")), "{e:?}");
    let e = set(&[("a", ""), ("b", "after = [\"a\"]\n")]);
    assert!(e.is_empty(), "{e:?}");
    // Single-manifest checks.
    let l = plugin(&d, "x", &["sleep"], "after = [\"x\"]\nready_port = 80\n");
    let f: Vec<String> = manifest::validate(&l.file, &l.manifest)
        .into_iter()
        .map(|d| d.field)
        .collect();
    assert!(
        f.contains(&"after[0]".to_string()) && f.contains(&"ready_port".to_string()),
        "{f:?}"
    );
}
