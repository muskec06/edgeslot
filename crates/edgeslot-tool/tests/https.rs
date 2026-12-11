//! https through the system's curl against a local TLS server: replies
//! stream to the sink, ranges, redirects, request bodies. Skipped where
//! curl, openssl or python3 is missing.

use std::io::{self, BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

use edgeslot_tool::http::{self, Url};

const SERVER: &str = r#"
import http.server, ssl, sys
DATA = bytes((i * 7 + i // 251) & 255 for i in range(2_000_000))
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self):
        if self.path == "/old":
            self.send_response(302); self.send_header("Location", "/file")
            self.send_header("Content-Length", "0"); self.end_headers(); return
        if self.path != "/file":
            self.send_response(404); self.send_header("Content-Length", "0"); self.end_headers(); return
        r = self.headers.get("Range")
        if r:
            a, b = r[len("bytes="):].split("-")
            a = int(a); b = int(b) + 1 if b else len(DATA)
            self.send_response(206)
            self.send_header("Content-Range", f"bytes {a}-{b-1}/{len(DATA)}")
            body = DATA[a:b]
        else:
            self.send_response(200); body = DATA
        self.send_header("Content-Length", str(len(body))); self.end_headers()
        try: self.wfile.write(body)
        except (BrokenPipeError, ConnectionResetError): pass
    def do_PUT(self):
        n = int(self.headers.get("Content-Length", "0"))
        got = self.rfile.read(n)
        out = str(len(got)).encode()
        self.send_response(201); self.send_header("Content-Length", str(len(out))); self.end_headers()
        self.wfile.write(out)
s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H)
c = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER); c.load_cert_chain(sys.argv[1], sys.argv[2])
s.socket = c.wrap_socket(s.socket, server_side=True)
print(s.server_address[1], flush=True)
s.serve_forever()
"#;

fn data() -> Vec<u8> {
    (0..2_000_000u64)
        .map(|i| ((i * 7 + i / 251) & 255) as u8)
        .collect()
}

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn have(prog: &str) -> bool {
    Command::new(prog)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok()
        || Command::new(prog)
            .arg("version")
            .stdout(Stdio::null())
            .status()
            .is_ok()
}

fn start() -> Option<(Server, String)> {
    if !(have("curl") && have("openssl") && have("python3")) {
        eprintln!("note: curl, openssl or python3 missing; skipped");
        return None;
    }
    let d = std::env::temp_dir().join(format!("es-https-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let (key, cert): (PathBuf, PathBuf) = (d.join("key.pem"), d.join("cert.pem"));
    let ok = Command::new("openssl")
        .args([
            "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
        ])
        .args([
            "-subj",
            "/CN=localhost",
            "-addext",
            "subjectAltName=IP:127.0.0.1,DNS:pinned.invalid",
        ])
        .arg("-keyout")
        .arg(&key)
        .arg("-out")
        .arg(&cert)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap()
        .success();
    assert!(ok, "openssl req");
    let script = d.join("server.py");
    std::fs::write(&script, SERVER).unwrap();
    let mut child = Command::new("python3")
        .arg(&script)
        .arg(&cert)
        .arg(&key)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    // curl trusts the test certificate and goes direct, not through a proxy.
    std::env::set_var("CURL_CA_BUNDLE", &cert);
    std::env::set_var("NO_PROXY", "127.0.0.1,pinned.invalid");
    std::env::set_var("no_proxy", "127.0.0.1,pinned.invalid");
    Some((Server(child), format!("https://127.0.0.1:{}", line.trim())))
}

/// Takes at most `.1` bytes, then refuses.
struct Upto(Vec<u8>, usize);
impl Write for Upto {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        if self.0.len() + b.len() > self.1 {
            return Err(io::Error::other("sink full"));
        }
        self.0.extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn curl_streams_replies_ranges_redirects_and_bodies() {
    let Some((_server, base)) = start() else {
        return;
    };
    let all = data();
    let url = |p: &str| Url::parse(&format!("{base}{p}")).unwrap();

    let mut body = Vec::new();
    let r = http::get(&url("/file"), None, &mut body).unwrap();
    assert_eq!((r.status, r.written), (200, all.len() as u64));
    assert!(body == all);

    // Redirects are followed by curl; only the final body reaches the sink.
    let mut body = Vec::new();
    http::get(&url("/old"), None, &mut body).unwrap();
    assert!(body == all);

    // Resuming from an offset, and an exact range.
    let mut body = Vec::new();
    let r = http::get(&url("/file"), Some(1_500_000), &mut body).unwrap();
    assert_eq!(r.status, 206);
    assert!(body == all[1_500_000..]);
    let mut body = Vec::new();
    http::get_range(&url("/file"), 1000, 70_000, &mut body).unwrap();
    assert!(body == all[1000..70_000]);

    // A sink that refuses more stops the transfer with its own error.
    let mut small = Upto(Vec::new(), 64 << 10);
    let err = http::get(&url("/file"), None, &mut small).unwrap_err();
    assert!(err.to_string().contains("sink full"), "{err}");
    assert!(small.0 == all[..small.0.len()]);

    // A request body goes to curl's stdin.
    let mut out = Vec::new();
    let r = http::request("PUT", &url("/up"), &[], Some(&all[..300_000]), &mut out).unwrap();
    assert_eq!((r.status, out.as_slice()), (201, &b"300000"[..]));

    let r = http::get(&url("/missing"), None, &mut Vec::new()).unwrap_err();
    assert_eq!(r.kind(), io::ErrorKind::NotFound);

    // Pinned (faz-25/02): a name that resolves nowhere reaches the given
    // address, and the certificate is checked against the name.
    let port: u16 = base.rsplit(':').next().unwrap().parse().unwrap();
    let pinned = Url::parse(&format!("https://pinned.invalid:{port}/up")).unwrap();
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let mut out = Vec::new();
    let r = http::request_to("PUT", &pinned, addr, &[], Some(b"abc"), &mut out).unwrap();
    assert_eq!((r.status, out.as_slice()), (201, &b"3"[..]));
    // A name the certificate does not carry is refused, even pinned.
    let other = Url::parse(&format!("https://other.invalid:{port}/up")).unwrap();
    assert!(http::request_to("PUT", &other, addr, &[], Some(b"abc"), &mut Vec::new()).is_err());
}
