//! The server binary over a real socket: token from the CLI, keep-alive,
//! 401 without a token, oversized bodies refused.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_edgeslot-fleet");

struct Server {
    child: Child,
    addr: String,
    data: PathBuf,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.data);
    }
}

fn start(name: &str) -> (Server, String) {
    let data = std::env::temp_dir().join(format!("es-fleet-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    let out = Command::new(BIN)
        .args(["admin", "token", "--name", "ops", "--data"])
        .arg(&data)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let token = String::from_utf8(out.stdout).unwrap().trim().to_string();
    assert!(token.starts_with("esf_"), "{token}");
    let mut child = Command::new(BIN)
        .args(["serve", "--quiet", "--listen", "127.0.0.1:0", "--data"])
        .arg(&data)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let addr = line.trim().rsplit("http://").next().unwrap().to_string();
    (Server { child, addr, data }, token)
}

/// Sends raw requests on one connection and returns the raw responses
/// (the last request must close the connection).
fn exchange(addr: &str, raw: &str) -> String {
    let mut s = TcpStream::connect(addr).unwrap();
    s.write_all(raw.as_bytes()).unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out
}

#[test]
fn the_server_answers_with_and_without_a_token() {
    let (srv, token) = start("serve");
    let out = exchange(
        &srv.addr,
        &format!(
            "GET /healthz HTTP/1.1\r\n\r\n\
             GET /api/v1/info HTTP/1.1\r\n\r\n\
             GET /api/v1/info HTTP/1.1\r\nAuthorization: Bearer {token}\r\nConnection: close\r\n\r\n"
        ),
    );
    let statuses: Vec<&str> = out.lines().filter(|l| l.starts_with("HTTP/1.1 ")).collect();
    assert_eq!(
        statuses,
        [
            "HTTP/1.1 200 OK",
            "HTTP/1.1 401 Unauthorized",
            "HTTP/1.1 200 OK"
        ],
        "{out}"
    );
    assert!(out.contains("\"name\":\"edgeslot-fleet\""), "{out}");

    let out = exchange(
        &srv.addr,
        "POST /api/v1/tokens HTTP/1.1\r\nContent-Length: 99999999\r\n\r\n",
    );
    assert!(out.starts_with("HTTP/1.1 413 "), "{out}");

    // A token made by the CLI while the server runs works at once.
    let out = Command::new(BIN)
        .args(["admin", "token", "--name", "late", "--data"])
        .arg(&srv.data)
        .output()
        .unwrap();
    let late = String::from_utf8(out.stdout).unwrap().trim().to_string();
    let out = exchange(
        &srv.addr,
        &format!("GET /api/v1/events HTTP/1.1\r\nAuthorization: Bearer {late}\r\nConnection: close\r\n\r\n"),
    );
    assert!(out.starts_with("HTTP/1.1 200 "), "{out}");
    assert!(
        out.contains("token.create") && out.contains("server.start"),
        "{out}"
    );
}

/// faz-22/05: a backup from the running server (under its lock), restored
/// into a new folder; the folder of a running server is not read directly,
/// nor served twice.
#[test]
fn a_running_server_is_backed_up_and_restored() {
    let (srv, token) = start("backup");
    let dir = std::env::temp_dir().join(format!("es-fleet-bk-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("b.tar");
    let out = Command::new(BIN)
        .args(["admin", "backup", "-o"])
        .arg(&file)
        .args(["--url", &format!("http://{}", srv.addr)])
        .env("EDGESLOT_FLEET_TOKEN", &token)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o077, 0, "{mode:o}");
    // Without the token: refused, no file left.
    let out = Command::new(BIN)
        .args(["admin", "backup", "-o"])
        .arg(dir.join("no.tar"))
        .args(["--url", &format!("http://{}", srv.addr)])
        .env("EDGESLOT_FLEET_TOKEN", "esf_wrong")
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(!dir.join("no.tar").exists() && !dir.join("no.partial").exists());
    // The running server's folder: not read, not served a second time.
    let out = Command::new(BIN)
        .args(["admin", "backup", "-o"])
        .arg(dir.join("direct.tar"))
        .arg("--data")
        .arg(&srv.data)
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("use --url"),
        "{out:?}"
    );
    let out = Command::new(BIN)
        .args(["serve", "--quiet", "--listen", "127.0.0.1:0", "--data"])
        .arg(&srv.data)
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("another edgeslot-fleet"),
        "{out:?}"
    );
    // Restored: the token works on a server started from the copy.
    let out = Command::new(BIN)
        .args(["admin", "restore"])
        .arg(&file)
        .arg("--data")
        .arg(dir.join("data"))
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let mut child = Command::new(BIN)
        .args(["serve", "--quiet", "--listen", "127.0.0.1:0", "--data"])
        .arg(dir.join("data"))
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let addr = line.trim().rsplit("http://").next().unwrap().to_string();
    let r = exchange(
        &addr,
        &format!("GET /api/v1/info HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {token}\r\nConnection: close\r\n\r\n"),
    );
    let _ = child.kill();
    let _ = child.wait();
    assert!(r.starts_with("HTTP/1.1 200"), "{r}");
    // A stopped server's folder is read directly.
    let out = Command::new(BIN)
        .args(["admin", "backup", "-o"])
        .arg(dir.join("offline.tar"))
        .arg("--data")
        .arg(dir.join("data"))
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    // Once restored, the folder is not empty: a second restore is refused.
    let out = Command::new(BIN)
        .args(["admin", "restore"])
        .arg(&file)
        .arg("--data")
        .arg(dir.join("data"))
        .output()
        .unwrap();
    assert!(!out.status.success());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Starts `serve` on `data` with `extra` arguments; returns it and its address.
fn serve_on(data: &std::path::Path, extra: &[&str]) -> (Child, String) {
    let mut child = Command::new(BIN)
        .args(["serve", "--quiet", "--listen", "127.0.0.1:0", "--data"])
        .arg(data)
        .args(extra)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let addr = line.trim().rsplit("http://").next().unwrap().to_string();
    (child, addr)
}

fn get(addr: &str, token: &str, path: &str) -> String {
    exchange(
        addr,
        &format!("GET {path} HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {token}\r\nConnection: close\r\n\r\n"),
    )
}

fn json_body(r: &str) -> serde_json::Value {
    assert!(r.starts_with("HTTP/1.1 200"), "{r}");
    serde_json::from_str(r.split("\r\n\r\n").nth(1).unwrap()).unwrap()
}

#[test]
fn field_data_history_survives_a_restart() {
    let (mut srv, token) = start("history");
    // Only its folder and token are wanted: stopped (SIGKILL, no history).
    let _ = srv.child.kill();
    let _ = srv.child.wait();
    // The demo makes up a day of metrics and field data at start.
    let (mut child, addr) = serve_on(&srv.data, &["--demo", "3"]);
    let list = json_body(&get(&addr, &token, "/api/v1/devices"));
    let dev = list["devices"][0]["id"].as_str().unwrap().to_string();
    let d = json_body(&get(&addr, &token, &format!("/api/v1/devices/{dev}")));
    let keys = d["preview_history"].as_array().unwrap().clone();
    assert!(!keys.is_empty(), "{d}");
    let (plugin, key) = (keys[0][0].as_str().unwrap(), keys[0][1].as_str().unwrap());
    let preview = format!("/api/v1/devices/{dev}/preview?plugin={plugin}&key={key}");
    let before = json_body(&get(&addr, &token, &preview));
    assert!(before["points"].as_array().unwrap().len() > 100, "{before}");
    let metrics = format!("/api/v1/devices/{dev}/metrics?span=24h");
    let before_m = json_body(&get(&addr, &token, &metrics));
    // SIGTERM: the history is written before the process ends.
    let st = Command::new("kill")
        .args(["-TERM", &child.id().to_string()])
        .status()
        .unwrap();
    assert!(st.success());
    let status = child.wait().unwrap();
    assert!(status.success(), "{status:?}");
    let mut log = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut log)
        .unwrap();
    assert!(log.contains("history saved"), "{log}");
    assert!(srv.data.join("history.bin").is_file());

    // Without the demo: what is served comes from the file.
    let (mut child, addr) = serve_on(&srv.data, &[]);
    let after = json_body(&get(&addr, &token, &preview));
    let after_m = json_body(&get(&addr, &token, &metrics));
    let csv = get(&addr, &token, &format!("{preview}&format=csv"));
    let _ = child.kill();
    let _ = child.wait();
    let pts = |v: &serde_json::Value| v["points"].as_array().unwrap().len();
    // The demo's thread may have added a point after the first read.
    assert!(pts(&after) >= pts(&before) && pts(&after) <= pts(&before) + 1);
    assert_eq!(after["points"][0], before["points"][0]);
    assert!(pts(&after_m) >= pts(&before_m) && pts(&after_m) <= pts(&before_m) + 2);
    assert!(csv.starts_with("HTTP/1.1 200"), "{csv}");
    assert!(csv.contains("text/csv"));
    let body = csv.split("\r\n\r\n").nth(1).unwrap();
    assert!(body.starts_with("time,utc,value\n"));
    assert_eq!(body.lines().count(), pts(&after) + 1);

    // A damaged file: the server starts, without history, and says so.
    let p = srv.data.join("history.bin");
    let mut b = std::fs::read(&p).unwrap();
    let n = b.len();
    b[n / 2] ^= 1;
    std::fs::write(&p, &b).unwrap();
    let (mut child, addr) = serve_on(&srv.data, &[]);
    let empty = json_body(&get(&addr, &token, &preview));
    let _ = child.kill();
    let _ = child.wait();
    let mut log = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut log)
        .unwrap();
    assert_eq!(pts(&empty), 0);
    assert!(log.contains("checksum does not match"), "{log}");
}
