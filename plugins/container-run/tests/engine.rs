//! container-run against a mock engine on a Unix socket (the subset of the
//! Docker-compatible API podman serves): request order, output relay from
//! a chunked multiplexed log stream, exit code, stop on SIGTERM, cleanup.
//! scripts/container_compare.py runs it against real podman.
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

struct Engine {
    socket: PathBuf,
    log: Arc<Mutex<Vec<String>>>,
}

fn frame(stream: u8, data: &[u8]) -> Vec<u8> {
    let mut f = vec![stream, 0, 0, 0];
    f.extend((data.len() as u32).to_be_bytes());
    f.extend(data);
    f
}

fn chunked(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for c in body.chunks(5) {
        out.extend(format!("{:x}\r\n", c.len()).as_bytes());
        out.extend(c);
        out.extend(b"\r\n");
    }
    out.extend(b"0\r\n\r\n");
    out
}

/// `exit`: the container's exit code; None: it runs until stopped (then 137).
fn engine(name: &str, exit: Option<i32>) -> Engine {
    let dir = std::env::temp_dir().join(format!("cr-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let socket = dir.join("engine.sock");
    let l = UnixListener::bind(&socket).unwrap();
    let log = Arc::new(Mutex::new(Vec::new()));
    let stopped = Arc::new(Mutex::new(false));
    let lg = Arc::clone(&log);
    thread::spawn(move || {
        for s in l.incoming() {
            let (lg, stopped) = (Arc::clone(&lg), Arc::clone(&stopped));
            thread::spawn(move || serve(s.unwrap(), lg, stopped, exit));
        }
    });
    Engine { socket, log }
}

fn serve(
    s: UnixStream,
    log: Arc<Mutex<Vec<String>>>,
    stopped: Arc<Mutex<bool>>,
    exit: Option<i32>,
) {
    let mut r = BufReader::new(s.try_clone().unwrap());
    let mut line = String::new();
    r.read_line(&mut line).unwrap();
    let mut len = 0;
    loop {
        let mut h = String::new();
        r.read_line(&mut h).unwrap();
        if h.trim().is_empty() {
            break;
        }
        if let Some(v) = h.to_ascii_lowercase().strip_prefix("content-length:") {
            len = v.trim().parse().unwrap();
        }
    }
    let mut body = vec![0u8; len];
    r.read_exact(&mut body).unwrap();
    let mut parts = line.split_whitespace();
    let (method, path) = (parts.next().unwrap(), parts.next().unwrap().to_string());
    let path = path.strip_prefix("/v1.41").unwrap().to_string();
    let entry = if body.is_empty() {
        format!("{method} {path}")
    } else {
        format!("{method} {path} {}", String::from_utf8_lossy(&body))
    };
    log.lock().unwrap().push(entry);
    let mut w = s;
    let reply = |w: &mut UnixStream, status: &str, body: &str| {
        let _ = write!(
            w,
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
    };
    match (method, path.as_str()) {
        ("GET", p) if p.starts_with("/images/") => reply(&mut w, "200 OK", "{}"),
        ("DELETE", p) if p.starts_with("/containers/edgeslot-") => reply(
            &mut w,
            "404 Not Found",
            r#"{"message":"no such container"}"#,
        ),
        ("POST", p) if p.starts_with("/containers/create") => reply(
            &mut w,
            "201 Created",
            r#"{"Id":"c0ffee1234567890","Warnings":[]}"#,
        ),
        ("POST", "/containers/c0ffee1234567890/start") => reply(&mut w, "204 No Content", ""),
        ("GET", p) if p.starts_with("/containers/c0ffee1234567890/logs") => {
            let mut b = frame(1, b"hello from node\n");
            b.extend(frame(2, b"a warning\n"));
            let _ = w.write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n");
            let _ = w.write_all(&chunked(&b));
        }
        ("POST", "/containers/c0ffee1234567890/wait") => {
            let code = match exit {
                Some(c) => c,
                None => {
                    while !*stopped.lock().unwrap() {
                        thread::sleep(Duration::from_millis(20));
                    }
                    137
                }
            };
            reply(&mut w, "200 OK", &format!(r#"{{"StatusCode":{code}}}"#));
        }
        ("POST", p) if p.starts_with("/containers/c0ffee1234567890/stop") => {
            *stopped.lock().unwrap() = true;
            reply(&mut w, "204 No Content", "");
        }
        ("DELETE", p) if p.starts_with("/containers/c0ffee1234567890") => {
            reply(&mut w, "204 No Content", "")
        }
        _ => reply(&mut w, "500 Internal Server Error", "unexpected"),
    }
}

fn plugin(e: &Engine) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_container-run"));
    c.env("EDGESLOT_PLUGIN", "flows")
        .args(["--socket", e.socket.to_str().unwrap()])
        .args(["--image", "nodered/node-red:4", "--env", "TZ=UTC"])
        .args(["--", "npm", "start"]);
    c
}

#[test]
fn runs_relays_output_and_returns_the_exit_code() {
    let e = engine("run", Some(7));
    let out = plugin(&e).output().unwrap();
    assert_eq!(out.status.code(), Some(7));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "hello from node\n");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("a warning\n") && err.contains("exited with 7"),
        "{err}"
    );
    let log = e.log.lock().unwrap().clone();
    let has = |p: &str| log.iter().position(|l| l.starts_with(p));
    let order = [
        "GET /images/nodered%2Fnode-red%3A4/json",
        "DELETE /containers/edgeslot-flows?force=true",
        "POST /containers/create?name=edgeslot-flows",
        "POST /containers/c0ffee1234567890/start",
        "POST /containers/c0ffee1234567890/wait",
        "DELETE /containers/c0ffee1234567890?force=true",
    ]
    .map(|p| has(p).unwrap_or_else(|| panic!("{p} missing: {log:?}")));
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{log:?}");
    let create = &log[order[2]];
    assert!(
        create.contains(r#""Image":"nodered/node-red:4""#)
            && create.contains(r#""Env":["TZ=UTC"]"#)
            && create.contains(r#""NetworkMode":"host""#)
            && create.contains(r#""Cmd":["npm","start"]"#),
        "{create}"
    );
}

#[test]
fn sigterm_stops_and_removes_the_container() {
    let e = engine("term", None);
    let mut child = plugin(&e)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let t0 = Instant::now();
    while !e.log.lock().unwrap().iter().any(|l| l.contains("/wait")) {
        assert!(t0.elapsed() < Duration::from_secs(10), "never waited");
        thread::sleep(Duration::from_millis(20));
    }
    // SIGTERM, as edgeslotd sends it on stop.
    let pid = child.id().to_string();
    assert!(Command::new("kill")
        .args(["-TERM", &pid])
        .status()
        .unwrap()
        .success());
    let status = child.wait().unwrap();
    assert_eq!(status.code(), Some(143));
    let log = e.log.lock().unwrap().clone();
    assert!(
        log.iter()
            .any(|l| l.starts_with("POST /containers/c0ffee1234567890/stop")),
        "{log:?}"
    );
    assert!(
        log.last()
            .unwrap()
            .starts_with("DELETE /containers/c0ffee1234567890"),
        "{log:?}"
    );
}

#[test]
fn an_unreachable_engine_is_an_error() {
    let mut c = Command::new(env!("CARGO_BIN_EXE_container-run"));
    let out = c
        .args(["--socket", "/nonexistent/engine.sock", "--image", "x"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("/nonexistent/engine.sock"));
}

#[test]
fn a_denied_engine_socket_names_the_folder() {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::process::CommandExt;
    let dir = std::env::temp_dir().join(format!("cr-denied-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let inner = dir.join("engine");
    std::fs::create_dir_all(&inner).unwrap();
    let sock = inner.join("engine.sock");
    let _l = UnixListener::bind(&sock).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    // A copy anyone may run: the build folder may not be searchable by nobody.
    let bin = dir.join("container-run");
    std::fs::copy(env!("CARGO_BIN_EXE_container-run"), &bin).unwrap();
    let mut c = Command::new(&bin);
    c.args(["--socket", sock.to_str().unwrap(), "--image", "x"]);
    let root = std::fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .any(|l| l.starts_with("Uid:") && l.split_whitespace().nth(2) == Some("0"));
    if root {
        // Root passes any mode: run as nobody against a root-only folder.
        std::fs::set_permissions(&inner, std::fs::Permissions::from_mode(0o700)).unwrap();
        c.uid(65534).gid(65534);
    } else {
        std::fs::set_permissions(&inner, std::fs::Permissions::from_mode(0o000)).unwrap();
    }
    // A test forking meanwhile may hold the fresh copy open for writing a
    // moment (ETXTBSY).
    let out = (0..50)
        .find_map(|_| match c.output() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                thread::sleep(Duration::from_millis(20));
                None
            }
            r => Some(r.unwrap()),
        })
        .expect("the copy stays busy");
    std::fs::set_permissions(&inner, std::fs::Permissions::from_mode(0o755)).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(
        err.contains("cannot search") && err.contains("/engine ("),
        "{err}"
    );
}

#[test]
fn seeds_are_copied_once_into_the_work_folder_and_bound() {
    let e = engine("seed", Some(0));
    let base = e.socket.parent().unwrap().to_path_buf();
    let (pdir, home) = (base.join("plugin"), base.join("home"));
    std::fs::create_dir_all(pdir.join("binds/0/sub")).unwrap();
    std::fs::write(pdir.join("binds/0/sub/flows.json"), "[]").unwrap();
    std::fs::create_dir_all(pdir.join("binds/1")).unwrap();
    std::fs::write(pdir.join("binds/1/app.conf"), "a=1\n").unwrap();
    std::fs::create_dir_all(&home).unwrap();
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_container-run"))
            .env("EDGESLOT_PLUGIN", "flows")
            .env("HOME", &home)
            .args([
                "--socket",
                e.socket.to_str().unwrap(),
                "--image",
                "nodered/node-red:4",
            ])
            .arg("--seed")
            .arg(format!("{}:/data", pdir.join("binds/0").display()))
            .arg("--seed")
            .arg(format!(
                "{}:/etc/app.conf:ro",
                pdir.join("binds/1/app.conf").display()
            ))
            // Not in the package (an empty folder): made empty.
            .arg("--seed")
            .arg(format!("{}:/cache", pdir.join("binds/2").display()))
            .output()
            .unwrap()
    };
    let out = run();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let seed = home.join("seed");
    assert_eq!(
        std::fs::read_to_string(seed.join("0/sub/flows.json")).unwrap(),
        "[]"
    );
    assert!(seed.join("2").is_dir(), "a missing seed is an empty folder");
    let log = e.log.lock().unwrap().clone();
    let create = log
        .iter()
        .find(|l| l.starts_with("POST /containers/create"))
        .unwrap();
    for b in [
        format!("{}:/data", seed.join("0").display()),
        format!("{}:/etc/app.conf:ro", seed.join("1/app.conf").display()),
        format!("{}:/cache", seed.join("2").display()),
    ] {
        assert!(create.contains(&b), "{b} in {create}");
    }
    // The container's change survives a restart: the seed is not copied again.
    std::fs::write(seed.join("0/sub/flows.json"), "[1]").unwrap();
    assert_eq!(run().status.code(), Some(0));
    assert_eq!(
        std::fs::read_to_string(seed.join("0/sub/flows.json")).unwrap(),
        "[1]"
    );
}

#[test]
fn a_granted_device_is_handed_to_the_engine_and_others_refused() {
    let e = engine("device", Some(0));
    let run = |dev: &str| {
        Command::new(env!("CARGO_BIN_EXE_container-run"))
            .env("EDGESLOT_PLUGIN", "z2m")
            .args([
                "--socket",
                e.socket.to_str().unwrap(),
                "--image",
                "koenkk/zigbee2mqtt",
            ])
            .args(["--device", dev])
            .output()
            .unwrap()
    };
    // /dev/zero is in every /dev: here it stands for a granted port.
    let out = run("/dev/ttyUSB0:/dev/zero");
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let log = e.log.lock().unwrap().clone();
    let create = log
        .iter()
        .find(|l| l.starts_with("POST /containers/create"))
        .unwrap();
    assert!(
        create.contains(r#""Devices":[{"PathOnHost":"/dev/ttyUSB0","PathInContainer":"/dev/zero","CgroupPermissions":"rwm"}]}"#),
        "{create}"
    );
    // Not in the plugin's /dev: the manifest did not grant it.
    let out = run("/dev/ttyUSB0:/dev/ttyACM9-not-granted");
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("[needs] serial"));
    assert!(run("ttyUSB0:/dev/x").status.code() == Some(2));
}

#[test]
fn the_user_goes_to_the_container_config() {
    let e = engine("user", Some(0));
    let out = Command::new(env!("CARGO_BIN_EXE_container-run"))
        .env("EDGESLOT_PLUGIN", "nr")
        .args(["--socket", e.socket.to_str().unwrap(), "--image", "x"])
        .args([
            "--user",
            "1000:1000",
            "--memory",
            "268435456",
            "--cpus",
            "0.5",
        ])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let log = e.log.lock().unwrap().clone();
    let create = log
        .iter()
        .find(|l| l.starts_with("POST /containers/create"))
        .unwrap();
    assert!(create.contains(r#","User":"1000:1000""#), "{create}");
    assert!(
        create.contains(r#","Memory":268435456,"NanoCpus":500000000}"#),
        "{create}"
    );
}
