//! Device capabilities: declared devices arrive as fds, nothing else is
//! reachable. Uses the fake device provider (pty serial, in-memory I2C/GPIO).

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use edgeslotd::devices::FakeDevices;
use edgeslotd::manifest::{self, Loaded};
use edgeslotd::supervisor::{Config, RunAs, Supervisor};

const TESTEE: &str = env!("CARGO_BIN_EXE_edgeslot-testee");

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("edgeslot-dev-{}-{name}", std::process::id()));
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
        stop_grace: Duration::from_millis(200),
        cgroup: false,
        run_as: RunAs::Same,
        ..Config::default()
    }
}

fn wait_log(sup: &mut Supervisor, name: &str, needle: &str) -> String {
    let path = sup.log_path(name);
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        sup.tick();
        let s = fs::read_to_string(&path).unwrap_or_default();
        if s.contains(needle) {
            return s;
        }
        assert!(
            Instant::now() < end,
            "{name} log lacks {needle:?}: {s}\n{:?}",
            sup.status()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

const SERIAL: &str = "[needs]\nserial = [{ path = \"/dev/ttyFAKE0\", baud = 9600 }]\n";

#[test]
fn declared_serial_port_works_through_its_fd_only() {
    let d = tmp("serial");
    let fake = FakeDevices::new();
    let master = fake.add_serial("/dev/ttyFAKE0").unwrap();
    let slave = fake.serial_slave_path("/dev/ttyFAKE0").unwrap();
    let p = plugin(
        &d,
        "modem",
        &["serial-echo", "/dev/ttyFAKE0", slave.to_str().unwrap()],
        SERIAL,
    );
    let (mut sup, _) = Supervisor::with_devices(cfg(&d), vec![p], Arc::new(fake)).unwrap();
    sup.start_all();
    let log = wait_log(&mut sup, "modem", "direct open:");
    if sup.isolation().dev_hidden {
        assert!(log.contains("direct open: Err(NotFound)"), "{log}");
    }
    let mut m = fs::File::from(master);
    m.write_all(b"hello\n").unwrap();
    let mut got = [0u8; 6];
    m.read_exact(&mut got).unwrap();
    assert_eq!(&got, b"HELLO\n");
    sup.shutdown();
}

#[test]
fn undeclared_device_is_unreachable() {
    let d = tmp("deny");
    let fake = FakeDevices::new();
    fake.add_serial("/dev/ttyFAKE0").unwrap();
    let slave = fake.serial_slave_path("/dev/ttyFAKE0").unwrap();
    let p = plugin(
        &d,
        "nosy",
        &["try-open", slave.to_str().unwrap(), "/dev/null", "/dev/tty"],
        "",
    );
    let (mut sup, _) = Supervisor::with_devices(cfg(&d), vec![p], Arc::new(fake)).unwrap();
    if !sup.isolation().dev_hidden {
        // CI runs this file again as root (see .github/workflows/check.yml).
        eprintln!("SKIP: no mount namespaces without root");
        return;
    }
    sup.start_all();
    let log = wait_log(&mut sup, "nosy", "done");
    assert!(
        log.contains(&format!("open {}: Err(NotFound)", slave.display())),
        "{log}"
    );
    assert!(log.contains("open /dev/tty: Err(NotFound)"), "{log}");
    assert!(log.contains("open /dev/null: Ok(())"), "{log}");
    assert!(log.contains("take serial: Err(PermissionDenied)"), "{log}");
    sup.shutdown();
}

#[test]
fn two_plugins_claiming_one_port_do_not_start() {
    let d = tmp("conflict");
    let fake = FakeDevices::new();
    fake.add_serial("/dev/ttyFAKE0").unwrap();
    let a = plugin(&d, "a", &["sleep"], SERIAL);
    let b = plugin(&d, "b", &["sleep"], SERIAL);
    let err = Supervisor::with_devices(cfg(&d), vec![a, b], Arc::new(fake))
        .err()
        .expect("conflict must be refused");
    assert!(
        err.to_string()
            .contains("serial port /dev/ttyFAKE0 already claimed"),
        "{err}"
    );
}

#[test]
fn missing_device_fails_the_plugin_only() {
    let d = tmp("missing");
    let a = plugin(&d, "a", &["sleep"], SERIAL);
    let b = plugin(&d, "b", &["sleep"], "");
    let (mut sup, _) =
        Supervisor::with_devices(cfg(&d), vec![a, b], Arc::new(FakeDevices::new())).unwrap();
    sup.start_all();
    let st = sup.status();
    assert!(
        matches!(&st[0].state, edgeslotd::supervisor::State::Failed(r) if r.contains("serial /dev/ttyFAKE0")),
        "{st:?}"
    );
    assert!(matches!(
        st[1].state,
        edgeslotd::supervisor::State::Running { .. }
    ));
    sup.shutdown();
}

#[test]
fn fake_i2c_only_declared_addresses() {
    let d = tmp("i2c");
    let fake = FakeDevices::new();
    fake.add_i2c_chip(1, 0x48);
    fake.add_i2c_chip(1, 0x49);
    let p = plugin(
        &d,
        "sensor",
        &["i2c", "1", "72"],
        "[needs]\ni2c = [{ bus = 1, addresses = [0x48] }]\n",
    );
    let (mut sup, _) = Supervisor::with_devices(cfg(&d), vec![p], Arc::new(fake.clone())).unwrap();
    sup.start_all();
    let log = wait_log(&mut sup, "sensor", "i2c other");
    assert!(log.contains("i2c read 0xab"), "{log}");
    assert!(log.contains("i2c other: Err(PermissionDenied)"), "{log}");
    assert_eq!(fake.i2c_reg(1, 0x48, 0x10), Some(0xab));
    assert_eq!(fake.i2c_reg(1, 0x49, 0x10), Some(0));
    sup.shutdown();
}

#[test]
fn fake_gpio_lines() {
    let d = tmp("gpio");
    let fake = FakeDevices::new();
    fake.set_gpio("gpiochip0", 5, true);
    let p = plugin(
        &d,
        "blinker",
        &["gpio", "gpiochip0", "17", "17"],
        "[needs]\ngpio = [{ chip = \"gpiochip0\", lines = [17], direction = \"output\" }]\n",
    );
    let (mut sup, _) = Supervisor::with_devices(cfg(&d), vec![p], Arc::new(fake.clone())).unwrap();
    sup.start_all();
    let log = wait_log(&mut sup, "blinker", "gpio set undeclared");
    assert!(log.contains("gpio in=true"), "{log}");
    assert!(
        log.contains("gpio set undeclared: Err(PermissionDenied)"),
        "{log}"
    );
    assert!(fake.gpio("gpiochip0", 17));
    sup.shutdown();
}

#[test]
fn plugins_run_as_nobody_with_private_dev() {
    let d = tmp("nobody");
    // nobody must be able to reach the executable (CI homes are 0750).
    use std::os::unix::fs::PermissionsExt;
    let exe = d.join("testee");
    fs::copy(TESTEE, &exe).unwrap();
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
    let mut p = plugin(&d, "envy", &["env"], "");
    p.manifest.exec = exe.to_str().unwrap().into();
    let mut c = cfg(&d);
    c.run_as = RunAs::Auto;
    let (mut sup, _) = Supervisor::with_devices(c, vec![p], Arc::new(FakeDevices::new())).unwrap();
    let iso = sup.isolation();
    sup.start_all();
    let log = wait_log(&mut sup, "envy", "devs ");
    if let Some(uid) = iso.uid {
        assert!(log.contains(&format!("uid {uid}\n")), "{log}");
    }
    if iso.dev_hidden {
        assert!(
            log.contains("devs fd full null random shm stderr stdin stdout urandom zero\n"),
            "{log}"
        );
    }
    sup.shutdown();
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

/// A port a program opens by name (`serial.at`, faz-13/04): a pty's slave
/// appears at /dev/ttyACM0 in the plugin's private /dev, and only there;
/// what the plugin writes reaches the master. Run as root, the plugin
/// (nobody) gets the node's group (tty) for it.
#[test]
fn a_serial_port_at_a_path_is_opened_by_name() {
    use rustix::pty::{grantpt, openpt, ptsname, unlockpt, OpenptFlags};
    let d = tmp("serial-at");
    let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
    grantpt(&master).unwrap();
    unlockpt(&master).unwrap();
    let slave = ptsname(&master, Vec::new()).unwrap();
    let slave = slave.to_str().unwrap().to_string();
    // As a real port is: root:dialout 0660 (this container's devpts makes
    // root:root 0600 nodes).
    if rustix::process::geteuid().is_root() {
        use std::os::unix::fs::PermissionsExt;
        std::os::unix::fs::chown(&slave, Some(0), Some(20)).unwrap();
        fs::set_permissions(&slave, fs::Permissions::from_mode(0o660)).unwrap();
    }
    // Raw on the slave side, so the bytes pass unchanged.
    let s = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&slave)
        .unwrap();
    edgeslotd::devices::configure_tty(&s, 9600).unwrap();
    let mut p = plugin(
        &d,
        "z2m",
        &[],
        &format!(
            "[needs]\nserial = [{{ path = {slave:?}, at = \"/dev/serial/by-id/usb-dongle\" }}]\n"
        ),
    );
    p.manifest.exec = "/bin/sh".into();
    p.manifest.args = vec![
        "-c".into(),
        "echo hello > /dev/serial/by-id/usb-dongle && echo wrote; \
         ls /dev | tr '\\n' ' '; echo; \
         if [ -e /dev/ptmx ]; then echo ptmx-visible; fi; echo listed; sleep 5"
            .into(),
    ];
    let mut c = cfg(&d);
    c.run_as = RunAs::Auto;
    let (mut sup, _) = Supervisor::with_devices(c, vec![p], Arc::new(FakeDevices::new())).unwrap();
    let iso = sup.isolation();
    sup.start_all();
    if !iso.dev_hidden {
        // No private /dev here: the plugin is refused, not given /dev.
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end {
            sup.tick();
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(
            !fs::read_to_string(sup.log_path("z2m"))
                .unwrap_or_default()
                .contains("wrote"),
            "{:?}",
            sup.status()
        );
        sup.shutdown();
        return;
    }
    // The last line: every line before it is in the log.
    let log = wait_log(&mut sup, "z2m", "listed");
    assert!(
        log.contains("wrote") && log.contains("serial "),
        "only the port's folder is new: {log}"
    );
    assert!(!log.contains("ptmx-visible"), "{log}");
    let mut m = fs::File::from(master);
    let mut buf = [0u8; 16];
    let n = m.read(&mut buf).unwrap();
    assert_eq!(&buf[..n], b"hello\n");
    sup.shutdown();
}

#[test]
fn an_engine_socket_in_a_closed_folder_is_reachable() {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixListener;
    let d = tmp("engine");
    // Like podman's /run/podman: a folder only its owner may search.
    let closed = d.join("run-engine");
    fs::create_dir_all(&closed).unwrap();
    let sock = closed.join("engine.sock");
    let l = UnixListener::bind(&sock).unwrap();
    fs::set_permissions(&sock, fs::Permissions::from_mode(0o666)).unwrap();
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o700)).unwrap();
    let mut p = plugin(
        &d,
        "engine-user",
        &[],
        &format!("[needs]\nengine = {:?}\n", sock.to_str().unwrap()),
    );
    p.manifest.exec = "/usr/bin/python3".into();
    p.manifest.args = vec![
        "-c".into(),
        "import os, socket\n\
         p = os.environ['EDGESLOT_ENGINE_SOCKET']\n\
         s = socket.socket(socket.AF_UNIX)\n\
         s.connect(p)\n\
         s.sendall(b'ping')\n\
         print('connected', p, flush=True)\n"
            .into(),
    ];
    let mut c = cfg(&d);
    c.run_as = RunAs::Auto;
    let (mut sup, _) = Supervisor::with_devices(c, vec![p], Arc::new(FakeDevices::new())).unwrap();
    let iso = sup.isolation();
    sup.start_all();
    let log = wait_log(&mut sup, "engine-user", "connected");
    let at = if iso.dev_hidden {
        edgeslotd::manifest::ENGINE_AT.to_string()
    } else {
        sock.display().to_string()
    };
    assert!(log.contains(&format!("connected {at}")), "{log}");
    let (mut conn, _) = l.accept().unwrap();
    let mut buf = [0u8; 4];
    conn.read_exact(&mut buf).unwrap();
    assert_eq!(&buf, b"ping");
    sup.shutdown();
}
