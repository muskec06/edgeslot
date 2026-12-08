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
