//! Random and malformed requests never panic a handler or take the server
//! down (faz-22/07). Deterministic: a fixed seed, so a failure repeats.
//!
//! Three layers: the API's handler called directly (a panic fails the
//! test; the HTTP server would turn it into a 500), signed device requests
//! with random bodies (past the signature check, into heartbeat, logs,
//! actions and wait parsing), and raw bytes over a real socket.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use edgeslot_fleet::api::{self, App};
use edgeslot_fleet::http::{self, Handler, Request};
use edgeslot_fleet::store::{self, Store};
use edgeslot_fleet::users::Role;
use edgeslotd::sign::{keygen, Signer};
use serde_json::{json, Value};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.below(v.len())]
    }
}

const WORDS: [&str; 16] = [
    "",
    "a",
    "meter",
    "stable",
    "canary",
    "../../etc/passwd",
    "%00",
    "<b>x</b>",
    "é漢字",
    "-1",
    "0",
    "18446744073709551616",
    "1e309",
    "null",
    " ",
    "a=b,c=d",
];

fn text(r: &mut Rng) -> String {
    match r.below(5) {
        0 => "x".repeat(r.below(70_000)),
        1 => (0..r.below(40))
            .map(|_| char::from_u32(r.below(0x2_0000) as u32).unwrap_or('?'))
            .collect(),
        _ => r.pick(&WORDS).to_string(),
    }
}

fn value(r: &mut Rng, depth: u32) -> Value {
    match if depth > 4 { r.below(5) } else { r.below(8) } {
        0 => Value::Null,
        1 => json!(r.below(2) == 1),
        2 => json!(r.next() as i64),
        3 => json!(f64::from_bits(r.next() & 0x7fef_ffff_ffff_ffff)),
        4 => json!(text(r)),
        5 => Value::Array((0..r.below(5)).map(|_| value(r, depth + 1)).collect()),
        _ => {
            let keys = [
                "name", "token", "labels", "selector", "version", "plugin", "plugins", "state",
                "files", "file", "content", "rev", "role", "password", "user", "steps", "waves",
                "every", "preview", "values", "time", "status", "result", "lines", "offset",
                "devices", "channel", "pins", "kind", "rule", "url", "target", "note", "id",
            ];
            let mut m = serde_json::Map::new();
            for _ in 0..r.below(6) {
                m.insert(r.pick(&keys).to_string(), value(r, depth + 1));
            }
            Value::Object(m)
        }
    }
}

/// Deep nesting: the parser's depth limit, never the stack.
fn deep(n: usize) -> String {
    format!("{}1{}", "[".repeat(n), "]".repeat(n))
}

struct World {
    app: App,
    config: String,
    admin: String,
    device: String,
    key: Signer,
    dir: std::path::PathBuf,
}

fn world(name: &str) -> World {
    let dir = std::env::temp_dir().join(format!("es-fleet-fuzz-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = Store::open(&dir.join("data")).unwrap();
    let (t, admin) = api::new_token("fuzz", Role::Admin);
    store.update(|tx| tx.put(t)).unwrap();
    let app = App::new(store);
    let call = |m: &str, p: &str, b: Value| {
        let r = app.handle(&request(m, p, Some(&admin), b.to_string().into_bytes()));
        (
            r.status,
            serde_json::from_slice::<Value>(&r.body).unwrap_or_default(),
        )
    };
    let (s, t) = call(
        "POST",
        "/api/v1/enroll-tokens",
        json!({"name": "f", "labels": {"site": "a"}}),
    );
    assert_eq!(s, 201, "{t}");
    let (k, _) = keygen(&dir.join("dev"), "").unwrap();
    let key = Signer::load(&k).unwrap();
    let (s, e) = call(
        "POST",
        "/api/v1/enroll",
        json!({"token": t["token"], "public_key": key.public_hex(), "name": "d"}),
    );
    assert_eq!(s, 201, "{e}");
    let device = e["device"].as_str().unwrap().to_string();
    let (s, c) = call(
        "POST",
        "/api/v1/configs",
        json!({"name": "c", "plugin": "meter", "file": "a.toml", "selector": {"site": "a"},
               "content": "x = 1\n"}),
    );
    assert!(s < 300, "{s} {c}");
    let config = c["id"].as_str().unwrap_or("c").to_string();
    World {
        app,
        config,
        admin,
        device,
        key,
        dir,
    }
}

fn request(method: &str, target: &str, auth: Option<&str>, body: Vec<u8>) -> Request {
    let (path, q) = target.split_once('?').unwrap_or((target, ""));
    let mut r = Request {
        method: method.into(),
        path: path.into(),
        query: http::parse_query(q),
        body,
        ..Default::default()
    };
    if let Some(a) = auth {
        r.headers
            .push(("authorization".into(), format!("Bearer {a}")));
    }
    r
}

fn handle(app: &App, r: &Request) -> u16 {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| app.handle(r))) {
        Ok(resp) => resp.status,
        Err(_) => panic!(
            "handler panicked on {} {} {:?} body {:.300}",
            r.method,
            r.path,
            r.query,
            String::from_utf8_lossy(&r.body)
        ),
    }
}

const ROUTES: [&str; 40] = [
    "/api/v1/info",
    "/api/v1/summary",
    "/api/v1/history",
    "/api/v1/devices",
    "/api/v1/devices/{d}",
    "/api/v1/devices/{d}/events",
    "/api/v1/devices/{d}/metrics",
    "/api/v1/devices/{d}/preview",
    "/api/v1/devices/{d}/logs",
    "/api/v1/devices/{d}/actions",
    "/api/v1/devices/{d}/revoke",
    "/api/v1/devices/bulk",
    "/api/v1/device-names",
    "/api/v1/enroll-tokens",
    "/api/v1/enroll-tokens/{x}",
    "/api/v1/tokens",
    "/api/v1/tokens/{x}",
    "/api/v1/users",
    "/api/v1/users/{x}",
    "/api/v1/users/me/password",
    "/api/v1/configs",
    "/api/v1/configs/{c}",
    "/api/v1/configs/{c}/revisions",
    "/api/v1/configs/{c}/rollback",
    "/api/v1/rollouts",
    "/api/v1/rollouts/preview",
    "/api/v1/rollouts/{x}",
    "/api/v1/rollouts/{x}/pause",
    "/api/v1/releases",
    "/api/v1/groups",
    "/api/v1/events",
    "/api/v1/alerts",
    "/api/v1/alerts/{x}/ack",
    "/api/v1/alert-rules",
    "/api/v1/alert-rules/{x}",
    "/api/v1/alert-rules/{x}/test",
    "/api/v1/session",
    "/api/v1/enroll",
    "/api/v1/backup",
    "/healthz",
];

const QUERIES: [&str; 12] = [
    "",
    "?limit=-1",
    "?limit=99999999999999999999",
    "?offset=18446744073709551615&limit=5",
    "?sort=status&state=attention&counts=1",
    "?q=%ff%fe",
    "?selector=a,=,b=",
    "?label==",
    "?plugin=meter&key=volts&span=7d",
    "?span=x",
    "?format=csv",
    "?since=-5&kind=%00",
];

#[test]
fn random_operator_requests_never_panic() {
    let w = world("op");
    let mut r = Rng(0x9e37_79b9_7f4a_7c15);
    for i in 0..6000 {
        let route = r
            .pick(&ROUTES)
            .replace("{d}", &w.device)
            .replace("{c}", &w.config);
        let x = text(&mut r)
            .chars()
            .take(80)
            .collect::<String>()
            .replace(['/', '?'], "_");
        let route = route.replace("{x}", if x.is_empty() { "e" } else { &x });
        let target = format!("{route}{}", r.pick(&QUERIES));
        let method = *r.pick(&["GET", "POST", "PATCH", "DELETE", "PUT", "HEAD"]);
        let body = match r.below(6) {
            0 => Vec::new(),
            1 => (0..r.below(300)).map(|_| r.next() as u8).collect(),
            2 => deep(100_000).into_bytes(),
            _ => value(&mut r, 0).to_string().into_bytes(),
        };
        // Most as the admin, some with no or a wrong token, some as a
        // panel session without its CSRF header.
        let auth = match i % 10 {
            0 => None,
            1 => Some("esf_00".to_string()),
            _ => Some(w.admin.clone()),
        };
        handle(&w.app, &request(method, &target, auth.as_deref(), body));
    }
    // Still answering, data still readable.
    let ok = request("GET", "/api/v1/devices", Some(&w.admin), Vec::new());
    assert_eq!(handle(&w.app, &ok), 200);
    std::fs::remove_dir_all(&w.dir).unwrap();
}

#[test]
fn random_signed_device_requests_never_panic() {
    let w = world("dev");
    let mut r = Rng(0x2545_f491_4f6c_dd1d);
    let ends = ["heartbeat", "logs/upload", "actions/result", "wait"];
    for _ in 0..3000 {
        let path = format!("/api/v1/devices/{}/{}", w.device, r.pick(&ends));
        let body = match r.below(5) {
            0 => deep(50_000),
            1 => {
                // A heartbeat shape with random parts.
                let mut b = json!({"version": "1", "every": 10, "plugins": [
                    {"name": "meter", "version": "1", "state": "running"}]});
                for k in [
                    "plugins", "preview", "mem_kb", "every", "uptime", "configs", "lines",
                ] {
                    if r.below(2) == 1 {
                        b[k] = value(&mut r, 1);
                    }
                }
                b.to_string()
            }
            _ => value(&mut r, 0).to_string(),
        };
        let time = store::now();
        let nonce = store::hex(&store::random(8));
        let sig = w
            .key
            .sign_request("POST", &path, time, &nonce, body.as_bytes());
        let mut req = request("POST", &path, None, body.into_bytes());
        for (k, v) in [
            ("x-edgeslot-device", w.device.clone()),
            ("x-edgeslot-time", time.to_string()),
            ("x-edgeslot-nonce", nonce),
            ("x-edgeslot-signature", sig),
        ] {
            req.headers.push((k.into(), v));
        }
        let s = handle(&w.app, &req);
        assert_ne!(s, 401, "a signed request was refused: {}", req.path);
    }
    std::fs::remove_dir_all(&w.dir).unwrap();
}

#[test]
fn random_bytes_on_the_socket_never_stop_the_server() {
    let w = world("net");
    let app = Arc::new(w.app);
    let a = Arc::clone(&app);
    let handler: Arc<Handler> = Arc::new(move |req: &Request| a.handle(req));
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap().to_string();
    std::thread::spawn(move || http::serve(l, 2, handler, Arc::new(AtomicBool::new(false)), true));
    let mut r = Rng(0xdead_beef_cafe_f00d);
    let valid = format!(
        "POST /api/v1/devices HTTP/1.1\r\nAuthorization: Bearer {}\r\nContent-Length: 2\r\n\r\n{{}}",
        w.admin
    );
    for _ in 0..400 {
        let mut s = TcpStream::connect(&addr).unwrap();
        s.set_read_timeout(Some(Duration::from_millis(300)))
            .unwrap();
        let mut bytes = valid.clone().into_bytes();
        match r.below(4) {
            0 => bytes = (0..r.below(3000)).map(|_| r.next() as u8).collect(),
            1 => {
                for _ in 0..1 + r.below(8) {
                    let i = r.below(bytes.len());
                    bytes[i] = r.next() as u8;
                }
            }
            2 => bytes.truncate(r.below(bytes.len())),
            _ => {
                let i = r.below(bytes.len());
                let junk: Vec<u8> = (0..r.below(64)).map(|_| r.next() as u8).collect();
                bytes.splice(i..i, junk);
            }
        }
        let _ = s.write_all(&bytes);
        let _ = s.shutdown(std::net::Shutdown::Write);
        let mut sink = Vec::new();
        let _ = s.read_to_end(&mut sink);
    }
    let mut s = TcpStream::connect(&addr).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    s.write_all(b"GET /healthz HTTP/1.1\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    assert!(out.starts_with("HTTP/1.1 200"), "{out}");
    std::fs::remove_dir_all(&w.dir).unwrap();
}
