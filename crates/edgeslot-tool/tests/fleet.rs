//! `edgeslot agent --fleet` against a fleet server running in this test:
//! three devices enroll, report, follow a channel change and a pinned
//! version, enroll again when forgotten, and stop at a revocation; an
//! unreachable server leaves the last desired state in force.

use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use edgeslot_fleet::api::App;
use edgeslot_fleet::http::{self, Request};
use edgeslot_fleet::store::Store;
use edgeslot_tool::repo;
use edgeslotd::package;
use edgeslotd::sign::{self, Signer};
use serde_json::Value;

const BIN: &str = env!("CARGO_BIN_EXE_edgeslot");

struct Env {
    d: PathBuf,
    app: Arc<App>,
    op: String,
    url: String,
    enroll: String,
    trust: PathBuf,
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.d);
    }
}

fn pkg(dir: &Path, version: &str, signer: &Signer) -> PathBuf {
    let src = dir.join(format!("src-{version}"));
    fs::create_dir_all(&src).unwrap();
    fs::write(
        src.join("slot.toml"),
        format!("name = \"meter\"\nversion = \"{version}\"\nexec = \"run.sh\"\n"),
    )
    .unwrap();
    fs::write(src.join("run.sh"), "#!/bin/sh\nexec sleep 3600\n").unwrap();
    let out = dir.join(format!("meter-{version}.slot"));
    package::pack(&src, &[], &out, Some(signer)).unwrap();
    out
}

impl Env {
    fn new() -> Env {
        let d = std::env::temp_dir().join(format!("es-agent-fleet-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let (key, public) = sign::keygen(&d.join("release"), "test").unwrap();
        let trust = d.join("trusted");
        fs::create_dir_all(&trust).unwrap();
        fs::copy(&public, trust.join("release.pub")).unwrap();
        let signer = Signer::load(&key).unwrap();
        let repo_dir = d.join("repo");
        repo::add(&repo_dir, &[&pkg(&d, "1.0.0", &signer)], "stable", &signer).unwrap();
        repo::add(&repo_dir, &[&pkg(&d, "1.1.0", &signer)], "canary", &signer).unwrap();

        let store = Store::open(&d.join("fleet")).unwrap();
        let (t, op) = edgeslot_fleet::api::new_token("ops");
        store.update(|tx| tx.put(t)).unwrap();
        let app = Arc::new(App::new(store));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let a = Arc::clone(&app);
        let handler: Arc<http::Handler> = Arc::new(move |r: &Request| a.handle(r));
        std::thread::spawn(move || {
            http::serve(listener, 4, handler, Arc::new(AtomicBool::new(false)), true)
        });
        let mut e = Env {
            d,
            app,
            op,
            url,
            enroll: String::new(),
            trust,
        };
        let (s, v) = e.call(
            "POST",
            "/api/v1/enroll-tokens",
            r#"{"name":"test line","labels":{"site":"lab"}}"#,
        );
        assert_eq!(s, 201, "{v}");
        e.enroll = v["token"].as_str().unwrap().to_string();
        e
    }

    fn call(&self, method: &str, path: &str, body: &str) -> (u16, Value) {
        let (path, q) = path.split_once('?').unwrap_or((path, ""));
        let r = Request {
            method: method.into(),
            path: path.into(),
            query: http::parse_query(q),
            headers: vec![("authorization".into(), format!("Bearer {}", self.op))],
            body: body.as_bytes().to_vec(),
            ..Default::default()
        };
        let resp = self.app.handle(&r);
        (
            resp.status,
            serde_json::from_slice(&resp.body).unwrap_or(Value::Null),
        )
    }

    /// One `edgeslot agent --once` round of device `n`; returns stderr.
    fn round(&self, n: u32, url: &str) -> String {
        let dev = self.d.join(format!("gw-{n}"));
        let out = Command::new(BIN)
            .args(["agent", "--once", "--every", "5", "--want", "meter"])
            .args(["--device", &format!("gw-{n}"), "--fleet", url])
            .args(["--enroll-token", &self.enroll])
            .arg("--repo")
            .arg(self.d.join("repo"))
            .arg("--trust")
            .arg(&self.trust)
            .arg("--cache")
            .arg(dev.join("cache"))
            .arg("--root")
            .arg(dev.join("slots"))
            .arg("--device-key")
            .arg(dev.join("key").join("device.key"))
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stderr).into_owned()
    }

    fn running(&self, n: u32) -> String {
        let link = self.d.join(format!("gw-{n}/slots/meter/current"));
        fs::read_link(link)
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned()
    }

    fn id(&self, n: u32) -> String {
        fs::read_to_string(self.d.join(format!("gw-{n}/cache/fleet-device")))
            .unwrap()
            .trim()
            .to_string()
    }
}

#[test]
fn agents_enroll_report_and_follow_the_fleet_server() {
    let e = Env::new();
    for n in 1..=3 {
        let err = e.round(n, &e.url);
        assert!(err.contains("installed meter 1.0.0"), "{err}");
        assert!(!err.contains("fleet:"), "{err}");
    }
    let key = e.d.join("gw-1/key/device.key");
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(
        fs::metadata(&key).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let (_, sum) = e.call("GET", "/api/v1/summary", "");
    assert_eq!(sum["devices"], 3, "{sum}");
    assert_eq!(sum["online"], 3, "{sum}");
    let (_, list) = e.call("GET", "/api/v1/devices?label=site=lab", "");
    assert_eq!(list["devices"].as_array().unwrap().len(), 3);

    // The next heartbeat carries what the first round installed.
    e.round(1, &e.url);
    let (_, d1) = e.call("GET", &format!("/api/v1/devices/{}", e.id(1)), "");
    assert_eq!(d1["name"], "gw-1");
    assert_eq!(d1["status"]["plugins"][0]["name"], "meter");
    assert_eq!(d1["status"]["plugins"][0]["version"], "1.0.0");
    assert_eq!(d1["status"]["every"], 5);
    assert!(d1["status"]["mem_total_kb"].as_u64().unwrap() > 0);

    // Channel from the server: device 1 and 2 move to canary.
    for n in [1, 2] {
        let (s, _) = e.call(
            "PATCH",
            &format!("/api/v1/devices/{}", e.id(n)),
            r#"{"channel":"canary"}"#,
        );
        assert_eq!(s, 200);
        let err = e.round(n, &e.url);
        assert!(err.contains("installed meter 1.1.0"), "{err}");
    }
    assert_eq!(
        (e.running(1), e.running(2), e.running(3)),
        ("1.1.0".into(), "1.1.0".into(), "1.0.0".into())
    );
    // A pin takes device 2 back to the older version.
    e.call(
        "PATCH",
        &format!("/api/v1/devices/{}", e.id(2)),
        r#"{"pins":{"meter":"1.0.0"}}"#,
    );
    let err = e.round(2, &e.url);
    assert!(err.contains("installed meter 1.0.0"), "{err}");
    assert_eq!(e.running(2), "1.0.0");

    // Server unreachable: device 1 keeps its last desired state (canary).
    let closed = TcpListener::bind("127.0.0.1:0").unwrap();
    let dead = format!("http://{}", closed.local_addr().unwrap());
    drop(closed);
    let err = e.round(1, &dead);
    assert!(err.contains("agent: fleet:"), "{err}");
    assert_eq!(e.running(1), "1.1.0");

    // Forgotten by the server: enrolls again (same key, same id).
    let id3 = e.id(3);
    assert_eq!(
        e.call("DELETE", &format!("/api/v1/devices/{id3}"), "").0,
        204
    );
    let err = e.round(3, &e.url);
    assert!(!err.contains("fleet:"), "{err}");
    assert_eq!(e.id(3), id3);
    // Revoked: refused, and the device stays as it was.
    e.call("POST", &format!("/api/v1/devices/{id3}/revoke"), "");
    let err = e.round(3, &e.url);
    assert!(err.contains("http 403"), "{err}");
    assert_eq!(e.running(3), "1.0.0");

    let (_, ev) = e.call("GET", "/api/v1/events?limit=100", "");
    let kinds: Vec<&str> = ev["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds.iter().filter(|k| **k == "device.enroll").count(), 4);
    assert!(kinds.contains(&"device.revoke"));
}
