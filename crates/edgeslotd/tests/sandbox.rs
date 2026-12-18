//! The sandbox (Landlock, seccomp, network namespace): what a plugin did
//! not declare is refused, what it declared works. Assertions that need a
//! kernel feature are skipped (with a note) where it is missing, e.g. under
//! qemu-user.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use edgeslotd::manifest::{self, Loaded};
use edgeslotd::supervisor::{Config, RunAs, Supervisor};

const TESTEE: &str = env!("CARGO_BIN_EXE_edgeslot-testee");
const EACCES: &str = "err13";
const EPERM: &str = "err1";

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("edgeslot-sbx-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn plugin(dir: &Path, name: &str, args: &[&str], extra: &str) -> Loaded {
    let pdir = dir.join("plugins").join(name);
    fs::create_dir_all(&pdir).unwrap();
    let args: Vec<String> = args.iter().map(|a| format!("{a:?}")).collect();
    let text = format!(
        "name = {name:?}\nversion = \"1\"\nexec = {TESTEE:?}\nargs = [{}]\n{extra}",
        args.join(", ")
    );
    let file = pdir.join("slot.toml");
    fs::write(&file, &text).unwrap();
    Loaded {
        manifest: manifest::parse(&file, &text).unwrap(),
        file,
    }
}

/// Runs the plugins and returns each one's `probe ...` line.
fn probe(dir: &Path, plugins: Vec<Loaded>) -> (Supervisor, Vec<String>) {
    let names: Vec<String> = plugins.iter().map(|p| p.manifest.name.clone()).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    probe_as(dir, plugins, &names, RunAs::Same)
}

/// Runs the plugins as `run_as` and returns the `probe ...` line of each
/// plugin in `names`.
fn probe_as(
    dir: &Path,
    plugins: Vec<Loaded>,
    names: &[&str],
    run_as: RunAs,
) -> (Supervisor, Vec<String>) {
    let cfg = Config {
        state_dir: dir.join("state"),
        stop_grace: Duration::from_millis(200),
        cgroup: false,
        run_as,
        ..Config::default()
    };
    let (mut sup, _) = Supervisor::new(cfg, plugins).unwrap();
    sup.start_all();
    let mut lines = Vec::new();
    for n in names {
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            sup.tick();
            let log = fs::read_to_string(sup.log_path(n)).unwrap_or_default();
            if let Some(l) = log.lines().find(|l| l.starts_with("probe ")) {
                lines.push(l.to_string());
                break;
            }
            assert!(Instant::now() < end, "{n}: {log}\n{:?}", sup.status());
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    (sup, lines)
}

fn field<'a>(line: &'a str, key: &str) -> &'a str {
    line.split_whitespace()
        .find_map(|kv| kv.strip_prefix(key)?.strip_prefix('='))
        .unwrap_or_else(|| panic!("{key} missing in {line}"))
}

#[test]
fn files_outside_declared_paths_are_refused() {
    let d = tmp("fs");
    let secret = d.join("secret.txt");
    fs::write(&secret, "s").unwrap();
    let outside = d.join("outside");
    fs::create_dir_all(&outside).unwrap();
    let (s, o) = (secret.to_str().unwrap(), outside.to_str().unwrap());
    let plugins = vec![
        plugin(&d, "closed", &["fs-probe", s, o], ""),
        plugin(
            &d,
            "granted",
            &["fs-probe", s, o],
            &format!("[needs]\nread = [{s:?}]\nwrite = [{o:?}]\n"),
        ),
    ];
    let (mut sup, lines) = probe(&d, plugins);
    let (closed, granted) = (&lines[0], &lines[1]);
    // Own work dir (and TMPDIR, which points there) always work.
    for l in [closed, granted] {
        assert_eq!(field(l, "work"), "ok", "{l}");
        assert_eq!(field(l, "tmpdir"), "ok", "{l}");
    }
    assert_eq!(field(granted, "read"), "ok", "{granted}");
    assert_eq!(field(granted, "write"), "ok", "{granted}");
    if sup.isolation().sandbox.landlock_abi == 0 {
        eprintln!("SKIP refusal checks: Landlock unavailable");
    } else {
        assert_eq!(field(closed, "read"), EACCES, "{closed}");
        assert_eq!(field(closed, "write"), EACCES, "{closed}");
    }
    sup.shutdown();
}

#[test]
fn network_needs_to_be_declared() {
    let d = tmp("net");
    let plugins = vec![
        plugin(&d, "offline", &["net-probe"], ""),
        plugin(&d, "online", &["net-probe"], "[needs]\nnet = \"open\"\n"),
    ];
    let (mut sup, lines) = probe(&d, plugins);
    let (off, on) = (&lines[0], &lines[1]);
    assert_eq!(field(on, "tcp"), "ok", "{on}");
    assert_eq!(field(on, "udp"), "ok", "{on}");
    // Local IPC stays available either way.
    assert_eq!(field(off, "unix"), "ok", "{off}");
    if !sup.isolation().sandbox.seccomp {
        eprintln!("SKIP refusal checks: seccomp unavailable");
    } else {
        assert_eq!(field(off, "tcp"), EPERM, "{off}");
        assert_eq!(field(off, "udp"), EPERM, "{off}");
    }
    sup.shutdown();
}

#[test]
fn dangerous_syscalls_are_refused_ordinary_ones_work() {
    let d = tmp("sys");
    let (mut sup, lines) = probe(&d, vec![plugin(&d, "sys", &["sys-probe"], "")]);
    let l = &lines[0];
    assert_eq!(field(l, "thread"), "ok", "{l}");
    assert_eq!(field(l, "spawn"), "ok", "{l}");
    // Without the filter chroot works for root and fails for others.
    if sup.isolation().sandbox.seccomp {
        assert_eq!(field(l, "chroot"), EPERM, "{l}");
    } else {
        eprintln!("SKIP refusal check: seccomp unavailable");
    }
    sup.shutdown();
}

#[test]
fn sandbox_can_be_switched_off() {
    let d = tmp("off");
    let secret = d.join("secret.txt");
    fs::write(&secret, "s").unwrap();
    let p = plugin(
        &d,
        "free",
        &["fs-probe", secret.to_str().unwrap(), "/nonexistent"],
        "",
    );
    let cfg = Config {
        state_dir: d.join("state"),
        cgroup: false,
        run_as: RunAs::Same,
        sandbox: false,
        ..Config::default()
    };
    let (mut sup, _) = Supervisor::new(cfg, vec![p]).unwrap();
    assert_eq!(sup.isolation().sandbox, Default::default());
    sup.start_all();
    let end = Instant::now() + Duration::from_secs(10);
    let log = loop {
        sup.tick();
        let log = fs::read_to_string(sup.log_path("free")).unwrap_or_default();
        if log.contains("\nprobe ") || Instant::now() > end {
            break log;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(log.contains("read=ok"), "{log}");
    sup.shutdown();
}

/// faz-7/02: `work_dirs` are created in the work folder and `.slot` names
/// the plugin's folder; a symlink the plugin left in its work folder is
/// not followed (nothing is created outside it).
#[test]
fn work_dirs_and_slot_link_stay_inside_the_work_folder() {
    let d = tmp("workdirs");
    let p = plugin(
        &d,
        "files",
        &["fs-probe", ".slot/slot.toml", "vol/data"],
        "work_dirs = [\"vol/data\"]\n",
    );
    let (mut sup, lines) = probe(&d, vec![p]);
    assert_eq!(field(&lines[0], "read"), "ok", "{}", lines[0]);
    assert_eq!(field(&lines[0], "write"), "ok", "{}", lines[0]);
    sup.shutdown();
    assert!(d.join("state/files/work/vol/data/probe.txt").exists());

    // A plugin that replaced `vol` with a link to elsewhere is not started.
    let outside = d.join("outside");
    fs::create_dir_all(&outside).unwrap();
    let work = d.join("state/files/work");
    fs::remove_dir_all(work.join("vol")).unwrap();
    std::os::unix::fs::symlink(&outside, work.join("vol")).unwrap();
    let p = plugin(
        &d,
        "files",
        &["fs-probe", ".slot/slot.toml", "vol/data"],
        "work_dirs = [\"vol/data\"]\n",
    );
    let cfg = Config {
        state_dir: d.join("state"),
        cgroup: false,
        run_as: RunAs::Same,
        ..Config::default()
    };
    let (mut sup, _) = Supervisor::new(cfg, vec![p]).unwrap();
    sup.start_all();
    let st = format!("{:?}", sup.status());
    assert!(st.contains("cannot start"), "{st}");
    assert!(!outside.join("data").exists());
    sup.shutdown();
}

#[test]
fn low_ports_only_when_declared_and_no_other_capability() {
    if !rustix::process::geteuid().is_root() {
        eprintln!("note: not root, plugins keep the runtime's user; skipped");
        return;
    }
    let d = tmp("lowport");
    fs::set_permissions(&d, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let port = (900 + std::process::id() % 100).to_string();
    let plain = plugin(
        &d,
        "plain",
        &["low-port-probe", &port],
        "[needs]\nnet = \"open\"\n",
    );
    let port2 = (800 + std::process::id() % 100).to_string();
    let low = plugin(
        &d,
        "low",
        &["low-port-probe", &port2],
        "[needs]\nnet = \"open\"\nbind_low_ports = true\n",
    );
    // The plugins run as nobody, which may not reach the build folder (a
    // home folder with mode 0750 on CI runners): run a copy from `d`.
    let exe = d.join("edgeslot-testee");
    fs::copy(TESTEE, &exe).unwrap();
    let (mut plain, mut low) = (plain, low);
    for p in [&mut plain, &mut low] {
        p.manifest.exec = exe.display().to_string();
    }
    let names = ["plain", "low"];
    let cfg = Config {
        state_dir: d.join("state"),
        stop_grace: Duration::from_millis(200),
        cgroup: false,
        run_as: RunAs::User {
            uid: 65534,
            gid: 65534,
        },
        ..Config::default()
    };
    let (mut sup, _) = Supervisor::new(cfg, vec![plain, low]).unwrap();
    sup.start_all();
    let mut lines = Vec::new();
    for n in names {
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            sup.tick();
            let log = fs::read_to_string(sup.log_path(n)).unwrap_or_default();
            if let Some(l) = log.lines().find(|l| l.starts_with("probe ")) {
                lines.push(l.to_string());
                break;
            }
            assert!(Instant::now() < end, "{n}: {log}\n{:?}", sup.status());
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    sup.shutdown();
    assert_eq!(field(&lines[0], "euid"), "65534", "{}", lines[0]);
    assert_eq!(field(&lines[0], "low"), EACCES, "{}", lines[0]);
    assert_eq!(
        field(&lines[0], "capeff"),
        "0000000000000000",
        "{}",
        lines[0]
    );
    assert_eq!(field(&lines[1], "euid"), "65534", "{}", lines[1]);
    // EADDRINUSE (98) also proves the permission check passed.
    let l = field(&lines[1], "low");
    assert!(l == "ok" || l == "err98", "{}", lines[1]);
    // CAP_NET_BIND_SERVICE is bit 10, nothing else.
    assert_eq!(
        field(&lines[1], "capeff"),
        "0000000000000400",
        "{}",
        lines[1]
    );
}

#[test]
fn plugin_user_can_open_its_stdout_again() {
    if !rustix::process::geteuid().is_root() {
        eprintln!("note: not root, plugins keep the runtime's user; skipped");
        return;
    }
    let d = tmp("reopen");
    fs::set_permissions(&d, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let mut p = plugin(&d, "reopen", &["stdout-reopen"], "");
    let exe = d.join("edgeslot-testee");
    fs::copy(TESTEE, &exe).unwrap();
    p.manifest.exec = exe.display().to_string();
    let cfg = Config {
        state_dir: d.join("state"),
        stop_grace: Duration::from_millis(200),
        cgroup: false,
        run_as: RunAs::User {
            uid: 65534,
            gid: 65534,
        },
        ..Config::default()
    };
    let (mut sup, _) = Supervisor::new(cfg, vec![p]).unwrap();
    sup.start_all();
    let end = Instant::now() + Duration::from_secs(10);
    let line = loop {
        sup.tick();
        let log = fs::read_to_string(sup.log_path("reopen")).unwrap_or_default();
        if let Some(l) = log.lines().find(|l| l.starts_with("probe ")) {
            break l.to_string();
        }
        assert!(Instant::now() < end, "{log}\n{:?}", sup.status());
        std::thread::sleep(Duration::from_millis(5));
    };
    sup.shutdown();
    // The output pipe belongs to the plugin's user (a pipe is mode 0600).
    assert_eq!(field(&line, "out"), "ok", "{line}");
    assert_eq!(field(&line, "err"), "ok", "{line}");
}

#[test]
fn low_ports_need_an_open_network() {
    let d = tmp("lowport-net");
    let p = plugin(&d, "x", &["sleep"], "[needs]\nbind_low_ports = true\n");
    let diags = manifest::validate(&p.file, &p.manifest);
    assert!(
        diags
            .iter()
            .any(|x| format!("{x:?}").contains("bind_low_ports")),
        "{diags:?}"
    );
}

#[test]
fn exec_files_stay_inside_the_package() {
    let d = tmp("exec-files");
    let ok = plugin(&d, "a", &["sleep"], "exec_files = [\"arch/${ARCH}/ld\"]\n");
    assert!(manifest::validate(&ok.file, &ok.manifest).is_empty());
    for bad in ["/lib/ld", "../ld", "arch/../../x", ""] {
        let p = plugin(&d, "b", &["sleep"], &format!("exec_files = [{bad:?}]\n"));
        let diags = manifest::validate(&p.file, &p.manifest);
        assert!(
            diags
                .iter()
                .any(|x| format!("{x:?}").contains("exec_files")),
            "{bad}: {diags:?}"
        );
    }
}

#[test]
fn init_runs_once_before_the_first_start() {
    let d = tmp("init");
    let p = plugin(
        &d,
        "db",
        &["fs-probe", "vol/data/initialised", "vol/data"],
        &format!(
            "work_dirs = [\"vol/data\"]\n[init]\nexec = {TESTEE:?}\nargs = [\"init-write\", \"vol/data/initialised\"]\n"
        ),
    );
    let (mut sup, lines) = probe(&d, vec![p.clone()]);
    // The plugin found what init wrote.
    assert_eq!(field(&lines[0], "read"), "ok", "{}", lines[0]);
    sup.shutdown();
    let marker = d.join("state/db/work/vol/data/initialised");
    assert_eq!(fs::read_to_string(&marker).unwrap(), "init\n");
    assert!(d.join("state/db/init.done").exists());
    // A second start does not run it again.
    let (mut sup, _) = probe(&d, vec![p]);
    sup.shutdown();
    assert_eq!(fs::read_to_string(&marker).unwrap(), "init\n");

    // A failing init is retried with backoff; the plugin never starts.
    let d = tmp("init-fail");
    let p = plugin(
        &d,
        "db",
        &["sleep"],
        &format!("[init]\nexec = {TESTEE:?}\nargs = [\"init-write\", \"runs\", \"fail\"]\n"),
    );
    let cfg = Config {
        state_dir: d.join("state"),
        cgroup: false,
        run_as: RunAs::Same,
        backoff_initial: Duration::from_millis(10),
        max_failures: 3,
        ..Config::default()
    };
    let (mut sup, _) = Supervisor::new(cfg, vec![p]).unwrap();
    sup.start_all();
    let end = Instant::now() + Duration::from_secs(10);
    while !format!("{:?}", sup.status()).contains("consecutive failures") {
        assert!(Instant::now() < end, "{:?}", sup.status());
        sup.tick();
        std::thread::sleep(Duration::from_millis(5));
    }
    sup.shutdown();
    let runs = fs::read_to_string(d.join("state/db/work/runs")).unwrap();
    assert_eq!(runs.lines().count(), 3);
    assert!(!d.join("state/db/init.done").exists());
}

#[test]
fn mounts_show_package_and_work_paths_at_image_paths() {
    if !rustix::process::geteuid().is_root() {
        eprintln!("note: not root, no mount namespace; skipped");
        return;
    }
    let d = tmp("mount");
    let t = format!("edgeslot-mnt-{}", std::process::id());
    let _ = fs::remove_file("/run/probe.txt");
    let pdir = d.join("plugins/web");
    fs::create_dir_all(pdir.join("conf")).unwrap();
    fs::write(pdir.join("conf/app.conf"), "hello\n").unwrap();
    let probes = [
        format!("r:/etc/{t}/conf/app.conf"), // p0: package file, missing target
        "r:/etc/passwd".to_string(),         // p1: /etc entries stay visible
        format!("w:/etc/{t}/conf"),          // p2: package mount is read-only
        format!("w:/var/log/{t}"),           // p3: work folder, writable
        "w:/run".to_string(),                // p4: tmpfs over an existing folder
        "l:/run".to_string(),                // p5: its entries are still listed
    ];
    let args: Vec<&str> = std::iter::once("mount-probe")
        .chain(probes.iter().map(String::as_str))
        .collect();
    let p = plugin(
        &d,
        "web",
        &args,
        &format!(
            "[[mount]]\ntarget = \"/etc/{t}/conf\"\nsource = \"conf\"\n\
             [[mount]]\ntarget = \"/var/log/{t}\"\nwork = \"log\"\n\
             [[mount]]\ntarget = \"/run\"\ntmpfs = true\n"
        ),
    );
    let (mut sup, lines) = probe(&d, vec![p]);
    sup.shutdown();
    let l = &lines[0];
    assert_eq!(field(l, "p0"), "ok", "{l}");
    assert_eq!(field(l, "p1"), "ok", "{l}");
    assert_ne!(field(l, "p2"), "ok", "{l}");
    assert_eq!(field(l, "p3"), "ok", "{l}");
    assert_eq!(field(l, "p4"), "ok", "{l}");
    assert_eq!(field(l, "p5"), "ok", "{l}");
    // Writes landed in the work folder; the host saw none of it.
    assert!(d.join("state/web/work/log/probe.txt").exists());
    assert!(!Path::new(&format!("/etc/{t}")).exists());
    assert!(!Path::new(&format!("/var/log/{t}")).exists());
    assert!(!Path::new("/run/probe.txt").exists());
}

#[test]
fn mounts_work_in_a_runtime_that_is_not_root() {
    // The runtime itself runs as nobody (started from this root test).
    if !rustix::process::geteuid().is_root() {
        eprintln!("note: not root, cannot start a runtime as another user; skipped");
        return;
    }
    use std::os::unix::process::CommandExt;
    let d = tmp("mount-userns");
    let es = d.join("edgeslotd");
    fs::copy(env!("CARGO_BIN_EXE_edgeslotd"), &es).unwrap();
    let exe = d.join("edgeslot-testee");
    fs::copy(TESTEE, &exe).unwrap();
    let nobody = |c: &mut std::process::Command| {
        // std clears supplementary groups when root sets a uid.
        c.uid(65534).gid(65534);
    };
    let mut f = std::process::Command::new(&es);
    f.arg("features");
    nobody(&mut f);
    let features = String::from_utf8_lossy(&busy_retry(|| f.output()).stdout).into_owned();
    if !features.contains("\"user_namespace_mount\": true") {
        eprintln!("SKIP: user namespaces may not mount here: {features}");
        return;
    }
    let t = format!("edgeslot-umnt-{}", std::process::id());
    let pdir = d.join("plugins/web");
    fs::create_dir_all(pdir.join("conf")).unwrap();
    fs::write(pdir.join("conf/app.conf"), "hello\n").unwrap();
    let probes = [
        format!("r:/etc/{t}/conf/app.conf"), // p0: package file, missing target
        "r:/etc/passwd".to_string(),         // p1: /etc entries stay visible
        format!("w:/etc/{t}/conf"),          // p2: package mount is read-only
        format!("w:/var/log/{t}"),           // p3: work folder, writable
        "w:/run".to_string(),                // p4: tmpfs over an existing folder
        "w:/etc".to_string(),                // p5: the shadow is sealed
    ];
    let args: Vec<String> = std::iter::once("mount-probe".to_string())
        .chain(probes)
        .map(|a| format!("{a:?}"))
        .collect();
    fs::write(
        pdir.join("slot.toml"),
        format!(
            "name = \"web\"\nversion = \"1\"\nexec = {:?}\nargs = [{}]\n\
             [[mount]]\ntarget = \"/etc/{t}/conf\"\nsource = \"conf\"\n\
             [[mount]]\ntarget = \"/var/log/{t}\"\nwork = \"log\"\n\
             [[mount]]\ntarget = \"/run\"\ntmpfs = true\n",
            exe.display(),
            args.join(", ")
        ),
    )
    .unwrap();
    std::process::Command::new("chown")
        .args(["-R", "65534:65534"])
        .arg(&d)
        .status()
        .unwrap();
    let mut run = std::process::Command::new(&es);
    run.arg("run")
        .arg(d.join("plugins"))
        .arg("--state-dir")
        .arg(d.join("state"))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    nobody(&mut run);
    let mut child = busy_retry(|| run.spawn());
    let log = d.join("state/web/plugin.log");
    let end = Instant::now() + Duration::from_secs(10);
    let line = loop {
        let text = fs::read_to_string(&log).unwrap_or_default();
        if let Some(l) = text.lines().find(|l| l.starts_with("probe ")) {
            break l.to_string();
        }
        if Instant::now() > end {
            let _ = child.kill();
            panic!("no probe line: {text}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(field(&line, "p0"), "ok", "{line}");
    assert_eq!(field(&line, "p1"), "ok", "{line}");
    assert_ne!(field(&line, "p2"), "ok", "{line}");
    assert_eq!(field(&line, "p3"), "ok", "{line}");
    assert_eq!(field(&line, "p4"), "ok", "{line}");
    assert_ne!(field(&line, "p5"), "ok", "{line}");
    assert!(d.join("state/web/work/log/probe.txt").exists());
    assert!(!Path::new(&format!("/etc/{t}")).exists());
    assert!(!Path::new("/etc/probe.txt").exists());
}

#[test]
fn dev_is_private_in_a_runtime_that_is_not_root() {
    // The runtime runs as nobody; the plugin gets a /dev of its own in its
    // user namespace (faz-11/03).
    if !rustix::process::geteuid().is_root() {
        eprintln!("note: not root, cannot start a runtime as another user; skipped");
        return;
    }
    if !Path::new("/dev/ptmx").exists() {
        eprintln!("SKIP: no /dev/ptmx on this host to see hidden");
        return;
    }
    use std::os::unix::process::CommandExt;
    let d = tmp("dev-userns");
    let es = d.join("edgeslotd");
    fs::copy(env!("CARGO_BIN_EXE_edgeslotd"), &es).unwrap();
    let exe = d.join("edgeslot-testee");
    fs::copy(TESTEE, &exe).unwrap();
    let nobody = |c: &mut std::process::Command| {
        c.uid(65534).gid(65534);
    };
    let mut f = std::process::Command::new(&es);
    f.arg("features");
    nobody(&mut f);
    let features = String::from_utf8_lossy(&busy_retry(|| f.output()).stdout).into_owned();
    if !features.contains("\"user_namespace_mount\": true") {
        eprintln!("SKIP: user namespaces may not mount here: {features}");
        return;
    }
    assert!(features.contains("\"private_dev\": true"), "{features}");
    let pdir = d.join("plugins/p");
    fs::create_dir_all(&pdir).unwrap();
    fs::write(
        pdir.join("slot.toml"),
        format!(
            "name = \"p\"\nversion = \"1\"\nexec = {:?}\nargs = [\"mount-probe\", \"r:/dev/null\", \"r:/dev/ptmx\", \"w:/dev/shm\", \"l:/dev\"]\n",
            exe.display()
        ),
    )
    .unwrap();
    std::process::Command::new("chown")
        .args(["-R", "65534:65534"])
        .arg(&d)
        .status()
        .unwrap();
    let mut run = std::process::Command::new(&es);
    run.arg("run")
        .arg(d.join("plugins"))
        .arg("--state-dir")
        .arg(d.join("state"))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    nobody(&mut run);
    let mut child = busy_retry(|| run.spawn());
    let log = d.join("state/p/plugin.log");
    let end = Instant::now() + Duration::from_secs(10);
    let line = loop {
        let text = fs::read_to_string(&log).unwrap_or_default();
        if let Some(l) = text.lines().find(|l| l.starts_with("probe ")) {
            break l.to_string();
        }
        if Instant::now() > end {
            let _ = child.kill();
            panic!("no probe line: {text}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(field(&line, "p0"), "ok", "{line}"); // kept device node
    assert_eq!(field(&line, "p1"), "err2", "{line}"); // hidden: not there at all
    assert_eq!(field(&line, "p2"), "ok", "{line}"); // private /dev/shm
    assert_eq!(field(&line, "p3"), "ok", "{line}");
}

#[test]
fn mount_targets_are_checked() {
    let d = tmp("mount-bad");
    for (extra, want) in [
        ("[[mount]]\ntarget = \"/proc/x\"\ntmpfs = true\n", "under /proc"),
        ("[[mount]]\ntarget = \"etc/x\"\ntmpfs = true\n", "absolute"),
        ("[[mount]]\ntarget = \"/etc/x\"\n", "exactly one"),
        ("[[mount]]\ntarget = \"/etc/x\"\nsource = \"../y\"\n", "relative path"),
        (
            "[[mount]]\ntarget = \"/etc/x\"\ntmpfs = true\n[[mount]]\ntarget = \"/etc/x\"\nwork = \"a\"\n",
            "twice",
        ),
    ] {
        let pdir = d.join("plugins/bad");
        fs::create_dir_all(&pdir).unwrap();
        let text = format!("name = \"bad\"\nversion = \"1\"\nexec = {TESTEE:?}\n{extra}");
        let file = pdir.join("slot.toml");
        let m = manifest::parse(&file, &text).unwrap();
        let diags: Vec<String> = manifest::validate(&file, &m).iter().map(ToString::to_string).collect();
        assert!(diags.iter().any(|x| x.contains(want)), "{extra}: {diags:?}");
    }
}

/// A binary copied in this multi-threaded test can be "busy" for a moment:
/// a child forked by another test still holds the copy's write descriptor
/// until it execs. Retry on ETXTBSY.
fn busy_retry<T>(mut f: impl FnMut() -> std::io::Result<T>) -> T {
    for _ in 0..100 {
        match f() {
            Err(e) if e.raw_os_error() == Some(26) => {
                std::thread::sleep(std::time::Duration::from_millis(20))
            }
            r => return r.unwrap(),
        }
    }
    panic!("binary stayed busy")
}

/// A subscriber gets the ring read-only; reopening that descriptor by its
/// /proc path must not hand it a writable one (it could then corrupt what
/// every other subscriber of the topic reads).
#[test]
fn a_subscriber_cannot_reopen_its_ring_writable() {
    let d = tmp("ring-reopen");
    fs::set_permissions(&d, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let publ = plugin(
        &d,
        "rpub",
        &["pub", "t", "100000"],
        "[[publish]]\ntopic = \"t\"\nrecord_size = 64\n",
    );
    let mut sub = plugin(
        &d,
        "rsub",
        &["ring-reopen", "t"],
        "[[subscribe]]\ntopic = \"t\"\nrecord_size = 64\n",
    );
    let exe = d.join("edgeslot-testee");
    fs::copy(TESTEE, &exe).unwrap();
    sub.manifest.exec = exe.display().to_string();
    let run_as = if rustix::process::geteuid().is_root() {
        RunAs::User {
            uid: 65534,
            gid: 65534,
        }
    } else {
        RunAs::Same
    };
    let cfg = Config {
        state_dir: d.join("state"),
        stop_grace: Duration::from_millis(200),
        cgroup: false,
        run_as,
        ..Config::default()
    };
    let (mut sup, _) = Supervisor::new(cfg, vec![publ, sub]).unwrap();
    sup.start_all();
    let end = Instant::now() + Duration::from_secs(10);
    let line = loop {
        sup.tick();
        let log = fs::read_to_string(sup.log_path("rsub")).unwrap_or_default();
        if let Some(l) = log.lines().find(|l| l.starts_with("probe ")) {
            break l.to_string();
        }
        assert!(Instant::now() < end, "{log}\n{:?}", sup.status());
        std::thread::sleep(Duration::from_millis(5));
    };
    sup.shutdown();
    assert_eq!(field(&line, "tried"), "1", "{line}");
    assert_ne!(field(&line, "rw"), "ok", "{line}");
}

/// Plugins may share a user (every plugin is `nobody` under a root runtime
/// without subordinate ids): one must still not reach another's descriptors
/// or memory through /proc.
#[test]
fn a_plugin_cannot_reach_another_plugins_descriptors() {
    let d = tmp("proc-peek");
    let victim = plugin(
        &d,
        "victim",
        &["pub", "secret-topic", "100000"],
        "[[publish]]\ntopic = \"secret-topic\"\nrecord_size = 64\n",
    );
    let peek = plugin(&d, "peek", &["proc-peek", "secret-topic"], "");
    let (mut sup, lines) = probe_as(&d, vec![victim, peek], &["peek"], RunAs::Auto);
    sup.shutdown();
    let line = &lines[0];
    if field(line, "seen") == "no" {
        // A pid namespace already hides the other plugin: nothing to reach.
        return;
    }
    if std::env::var_os("EDGESLOT_UNDER_QEMU").is_some()
        && field(line, "euid") == field(line, "other")
    {
        // qemu-user applies neither Landlock nor seccomp nor user namespaces
        // (`edgeslotd features` under it: landlock_abi 0, seccomp false), so
        // without root both plugins are the same unconfined user. Natively the
        // same run has all three; as root under qemu each plugin still gets a
        // user of its own and the checks below hold.
        eprintln!("SKIP a_plugin_cannot_reach_another_plugins_descriptors: one user, no confinement under qemu-user");
        return;
    }
    assert_ne!(field(line, "fd"), "ok", "{line}");
    assert_ne!(field(line, "mem"), "ok", "{line}");
    if rustix::process::geteuid().is_root() {
        // A root runtime gives each plugin a user of its own (faz-22/06):
        // the kernel's same-user checks keep them apart even without
        // Landlock.
        assert_ne!(field(line, "euid"), field(line, "other"), "{line}");
        let first = edgeslotd::supervisor::ROOT_IDS.uid.0;
        assert!(
            field(line, "euid").parse::<u32>().unwrap() >= first,
            "{line}"
        );
    }
}
