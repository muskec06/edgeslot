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
    /// The server key the enrollment token came with (faz-26/02).
    server_key: String,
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
    fn new(name: &str) -> Env {
        let d = std::env::temp_dir().join(format!("es-agent-fleet-{name}-{}", std::process::id()));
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
        let (t, op) = edgeslot_fleet::api::new_token("ops", edgeslot_fleet::users::Role::Admin);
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
            server_key: String::new(),
            trust,
        };
        let (s, v) = e.call(
            "POST",
            "/api/v1/enroll-tokens",
            r#"{"name":"test line","labels":{"site":"lab"}}"#,
        );
        assert_eq!(s, 201, "{v}");
        e.enroll = v["token"].as_str().unwrap().to_string();
        e.server_key = v["server_key"].as_str().unwrap().to_string();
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
        self.round_with(n, url, &[])
    }

    /// A round with more agent arguments.
    fn round_with(&self, n: u32, url: &str, more: &[&str]) -> String {
        let dev = self.d.join(format!("gw-{n}"));
        let out = Command::new(BIN)
            .args(["agent", "--once", "--every", "5", "--want", "meter"])
            .args(more)
            .arg("--state-dir")
            .arg(dev.join("state"))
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
    let e = Env::new("follow");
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

/// Remote configuration (faz-19/04): a signed file reaches the devices a
/// selector picks, a new revision and a rollback follow, a bad signature
/// or a changed server key is refused, and the server shows each
/// device's state.
#[test]
fn agents_apply_signed_configuration_and_refuse_bad_signatures() {
    let e = Env::new("config");
    for n in 1..=2 {
        let err = e.round(n, &e.url);
        assert!(err.contains("installed meter 1.0.0"), "{err}");
    }
    let (s, c) = e.call(
        "POST",
        "/api/v1/configs",
        r#"{"plugin":"meter","file":"meter.toml","selector":{"site":"lab"},"content":"rate = 5\n","note":"first"}"#,
    );
    assert_eq!(s, 201, "{c}");
    let id = c["id"].as_str().unwrap().to_string();
    assert_eq!(c["rev"], 1);
    let file =
        |n: u32| fs::read_to_string(e.d.join(format!("gw-{n}/slots/meter/.config/meter.toml")));
    let stamp =
        |n: u32| fs::read_to_string(e.d.join(format!("gw-{n}/slots/meter/config.stamp"))).unwrap();

    let err = e.round(1, &e.url);
    assert!(
        err.contains("config meter/meter.toml rev 1 applied"),
        "{err}"
    );
    assert_eq!(file(1).unwrap(), "rate = 5\n");
    assert_eq!(stamp(1), format!("{id} meter.toml 1\n"));
    // The device keeps the server key it was first given.
    let server = e.app.key.as_ref().unwrap().public_hex();
    let kept = fs::read_to_string(e.d.join("gw-1/cache/fleet-server.pub")).unwrap();
    assert_eq!(kept.trim(), server);
    // The next heartbeat reports it; the answer no longer carries the content.
    let err = e.round(1, &e.url);
    assert!(!err.contains("config"), "{err}");
    let state = |dev: &str| {
        let (_, v) = e.call("GET", &format!("/api/v1/configs/{id}"), "");
        let d = v["devices"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["name"] == dev)
            .cloned();
        d.map(|d| (d["state"].as_str().unwrap().to_string(), d["rev"].as_u64()))
    };
    assert_eq!(state("gw-1"), Some(("applied".into(), Some(1))));
    assert_eq!(state("gw-2"), Some(("pending".into(), None)));

    // A new revision, then a rollback (a new revision with rev 1's content).
    let (s, v) = e.call(
        "POST",
        &format!("/api/v1/configs/{id}/revisions"),
        r#"{"content":"rate = 7\n"}"#,
    );
    assert_eq!((s, v["rev"].as_u64()), (200, Some(2)), "{v}");
    let err = e.round(1, &e.url);
    assert!(err.contains("rev 2 applied"), "{err}");
    assert_eq!(file(1).unwrap(), "rate = 7\n");
    let (s, v) = e.call(
        "POST",
        &format!("/api/v1/configs/{id}/rollback"),
        r#"{"rev":1}"#,
    );
    assert_eq!((s, v["rev"].as_u64()), (200, Some(3)), "{v}");
    assert_eq!(v["revisions"][0]["note"], "rollback to rev 1");
    let err = e.round(1, &e.url);
    assert!(err.contains("rev 3 applied"), "{err}");
    assert_eq!(file(1).unwrap(), "rate = 5\n");
    assert_eq!(stamp(1), format!("{id} meter.toml 3\n"));

    // A revision whose signature does not match is refused.
    let (s, _) = e.call(
        "POST",
        &format!("/api/v1/configs/{id}/revisions"),
        r#"{"content":"rate = 9\n"}"#,
    );
    assert_eq!(s, 200);
    e.app.store.update(|tx| {
        let mut c = tx.data.configs[&id].clone();
        let last = c.revisions.last_mut().unwrap();
        last.content = "rate = 99\n".into();
        last.sha256 = edgeslotd::sha256::hex(&edgeslotd::sha256::digest(b"rate = 99\n"));
        tx.put(c).unwrap();
    });
    let err = e.round(1, &e.url);
    assert!(err.contains("rev 4: refused, bad signature"), "{err}");
    assert_eq!(file(1).unwrap(), "rate = 5\n");
    e.round(1, &e.url);
    assert_eq!(state("gw-1"), Some(("failed".into(), Some(4))));

    // A device that trusts another server key refuses everything.
    fs::write(
        e.d.join("gw-2/cache/fleet-server.pub"),
        format!("{}\n", "ab".repeat(32)),
    )
    .unwrap();
    let err = e.round(2, &e.url);
    assert!(err.contains("refused, the server key changed"), "{err}");
    assert!(file(2).is_err());

    // The operator API refuses bad names and unknown sets.
    let (s, _) = e.call(
        "POST",
        "/api/v1/configs",
        r#"{"plugin":"meter","file":"../x","content":""}"#,
    );
    assert_eq!(s, 400);
    let (s, _) = e.call("POST", "/api/v1/configs/cnone/rollback", r#"{"rev":1}"#);
    assert_eq!(s, 404);
    let (_, ev) = e.call("GET", "/api/v1/events?limit=50", "");
    let kinds: Vec<&str> = ev["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["kind"].as_str().unwrap())
        .collect();
    assert!(
        kinds.contains(&"config.create") && kinds.contains(&"config.rollback"),
        "{kinds:?}"
    );
}

/// Maintenance windows (faz-24/04): outside its window a device gets
/// neither a rollout's pin nor a new configuration revision; once the
/// window is gone (or open) both arrive.
#[test]
fn a_closed_maintenance_window_holds_updates_back() {
    let e = Env::new("window");
    let err = e.round(1, &e.url);
    assert!(err.contains("installed meter 1.0.0"), "{err}");
    e.round(1, &e.url);
    // Closed now: open only three days from today, 00:00-01:00 UTC.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let day = (now / 86_400 + 3 + 3) % 7;
    let (s, w) = e.call(
        "POST",
        "/api/v1/windows",
        &format!(
            r#"{{"name":"night","selector":{{"site":"lab"}},"offset":"+00:00","slots":[{{"days":[{day}],"start":"00:00","end":"01:00"}}]}}"#
        ),
    );
    assert_eq!(s, 201, "{w}");
    assert_eq!(
        (w["open"].as_bool(), w["devices"].as_u64()),
        (Some(false), Some(1))
    );
    let (s, r) = e.call(
        "POST",
        "/api/v1/rollouts",
        r#"{"package":"meter","version":"1.1.0","soak":0}"#,
    );
    assert_eq!(s, 201, "{r}");
    let rid = r["id"].as_str().unwrap().to_string();
    let (s, c) = e.call(
        "POST",
        "/api/v1/configs",
        r#"{"plugin":"meter","file":"meter.toml","content":"rate = 5\n"}"#,
    );
    assert_eq!(s, 201, "{c}");
    let file = || fs::read_to_string(e.d.join("gw-1/slots/meter/.config/meter.toml"));

    let err = e.round(1, &e.url);
    assert!(
        !err.contains("installed") && !err.contains("config"),
        "{err}"
    );
    assert_eq!(e.running(1), "1.0.0");
    assert!(file().is_err());
    let (_, v) = e.call("GET", &format!("/api/v1/rollouts/{rid}"), "");
    assert_eq!(v["counts"]["waiting_window"], 1, "{v}");
    assert_eq!(v["state"], "running");
    // The device and the configuration show the wait (faz-25/04).
    let (_, d) = e.call("GET", &format!("/api/v1/devices/{}", e.id(1)), "");
    assert_eq!(d["window_open"], false, "{d}");
    assert_eq!(d["windows"][0]["name"], "night");
    assert!(d["windows"][0]["opens_in"].as_u64().unwrap() > 0);
    let cid = c["id"].as_str().unwrap();
    let (_, cv) = e.call("GET", &format!("/api/v1/configs/{cid}"), "");
    assert_eq!(cv["counts"]["waiting_window"], 1, "{cv}");

    // The window goes: the next tick pins, the next round installs both.
    let wid = w["id"].as_str().unwrap();
    assert_eq!(
        e.call("DELETE", &format!("/api/v1/windows/{wid}"), "").0,
        204
    );
    e.app.rollouts_tick();
    let err = e.round(1, &e.url);
    assert!(err.contains("installed meter 1.1.0"), "{err}");
    assert!(
        err.contains("config meter/meter.toml rev 1 applied"),
        "{err}"
    );
    assert_eq!(file().unwrap(), "rate = 5\n");
    e.round(1, &e.url);
    e.app.rollouts_tick();
    let (_, v) = e.call("GET", &format!("/api/v1/rollouts/{rid}"), "");
    assert_eq!(v["state"], "done", "{v}");
}

/// Two agents on one cache (faz-25/01): the second one refuses to start
/// instead of installing into the same slots at the same time.
#[test]
fn the_install_line_pins_the_server_key_and_a_wrong_one_refuses_configuration() {
    let e = Env::new("pin");
    assert_eq!(e.server_key, e.app.key.as_ref().unwrap().public_hex());
    // Device 1 is installed with the key from the panel's line, device 2
    // with another server's key: it enrolls, but trusts nothing signed.
    let other = sign::keygen(&e.d.join("other"), "other").unwrap().0;
    let other = Signer::load(&other).unwrap().public_hex();
    assert_ne!(other, e.server_key);
    let err = e.round_with(1, &e.url, &["--server-key", &e.server_key]);
    assert!(err.contains("installed meter 1.0.0"), "{err}");
    let err = e.round_with(2, &e.url, &["--server-key", &other]);
    assert!(err.contains("installed meter 1.0.0"), "{err}");
    let (s, c) = e.call(
        "POST",
        "/api/v1/configs",
        r#"{"plugin":"meter","file":"meter.toml","selector":{"site":"lab"},"content":"rate = 7\n"}"#,
    );
    assert_eq!(s, 201, "{c}");
    let err = e.round(1, &e.url);
    assert!(
        err.contains("config meter/meter.toml rev 1 applied"),
        "{err}"
    );
    let err = e.round(2, &e.url);
    assert!(err.contains("refused, the server key changed"), "{err}");
    assert!(!e.d.join("gw-2/slots/meter/.config/meter.toml").exists());
    let kept =
        |n: u32| fs::read_to_string(e.d.join(format!("gw-{n}/cache/fleet-server.pub"))).unwrap();
    assert_eq!(kept(1).trim(), e.server_key);
    assert_eq!(kept(2).trim(), other);
}

#[test]
fn a_second_agent_on_the_same_cache_refuses_to_start() {
    let e = Env::new("lock");
    let err = e.round(1, &e.url);
    assert!(err.contains("installed meter 1.0.0"), "{err}");
    let held = edgeslotd::lockfile::try_lock(&e.d.join("gw-1/cache/agent.lock"))
        .unwrap()
        .expect("free after the first round");
    let err = e.round(1, &e.url);
    assert!(err.contains("another agent is running"), "{err}");
    drop(held);
    // Other tests in this process spawn children: one forked while `held`
    // was open shares its lock until it execs (close-on-exec), which a
    // loaded machine can stretch. The lock must come free, not at once.
    let mut err = String::new();
    for _ in 0..20 {
        err = e.round(1, &e.url);
        if !err.contains("another agent") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    assert!(!err.contains("another agent"), "{err}");
}

#[test]
fn a_watched_plugin_log_streams_to_the_panel() {
    let e = Env::new("logs");
    e.round(1, &e.url);
    let id = e.id(1);
    let log = e.d.join("gw-1/state/meter/plugin.log");
    fs::create_dir_all(log.parent().unwrap()).unwrap();
    let text: String = (0..300).map(|i| format!("line {i}\n")).collect();
    fs::write(&log, text).unwrap();
    let watch = |after: Option<u64>| {
        let body = match after {
            Some(a) => format!(r#"{{"plugin":"meter","after":{a}}}"#),
            None => r#"{"plugin":"meter"}"#.to_string(),
        };
        let (s, v) = e.call("POST", &format!("/api/v1/devices/{id}/logs"), &body);
        assert_eq!(s, 200, "{v}");
        v
    };
    assert_eq!(watch(None)["state"], "waiting");
    // While the agent follows, two more lines arrive (one rotated away).
    let late = log.clone();
    let writer = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(1500));
        let mut f = fs::OpenOptions::new().append(true).open(&late).unwrap();
        std::io::Write::write_all(&mut f, b"late line\n").unwrap();
    });
    let err = e.round(1, &e.url);
    writer.join().unwrap();
    let v = watch(None);
    let lines: Vec<&str> = v["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l[1].as_str().unwrap())
        .collect();
    assert_eq!(lines.first(), Some(&"line 100"), "{err}");
    assert_eq!(lines.last(), Some(&"late line"), "{err}");
    assert_eq!(lines.len(), 201);
    // The cursor returns only what is new.
    let next = v["next"].as_u64().unwrap();
    assert!(watch(Some(next))["lines"].as_array().unwrap().is_empty());
    // A missing log is reported, not fatal.
    let (s, _) = e.call(
        "POST",
        &format!("/api/v1/devices/{id}/logs"),
        r#"{"plugin":"ghost"}"#,
    );
    assert_eq!(s, 200);
    e.round(1, &e.url);
    let (_, v) = e.call(
        "POST",
        &format!("/api/v1/devices/{id}/logs"),
        r#"{"plugin":"ghost"}"#,
    );
    assert_eq!(v["state"], "error");
    assert!(v["error"].as_str().unwrap().contains("plugin.log"));
    let (s, _) = e.call(
        "POST",
        &format!("/api/v1/devices/{id}/logs"),
        r#"{"plugin":"../etc"}"#,
    );
    assert_eq!(s, 400);
}

/// Remote restart (faz-21/02): the operator's request rides on the
/// heartbeat answer; the agent writes the slot's restart stamp, sees a new
/// process in the run file (here a thread plays edgeslotd) and reports it.
#[test]
fn a_remote_restart_reaches_the_plugin_and_reports_back() {
    let e = Env::new("restart");
    e.round(1, &e.url);
    let id = e.id(1);
    let slot = e.d.join("gw-1/slots/meter");
    fs::write(slot.join("run.json"), r#"{"pid": 100, "state": "running"}"#).unwrap();
    e.round(1, &e.url);
    let ask = |plugin: &str| {
        e.call(
            "POST",
            &format!("/api/v1/devices/{id}/actions"),
            &format!(r#"{{"action":"restart-plugin","plugin":"{plugin}"}}"#),
        )
    };
    let (s, v) = ask("meter");
    assert_eq!(s, 201, "{v}");
    assert_eq!(v["state"], "queued");
    assert_eq!(ask("meter").0, 409, "one at a time");
    assert_eq!(ask("ghost").0, 404);
    let (s, _) = e.call(
        "POST",
        &format!("/api/v1/devices/{id}/actions"),
        r#"{"action":"reboot","plugin":"meter"}"#,
    );
    assert_eq!(s, 400);

    let stamp = slot.join("restart.stamp");
    let run = slot.join("run.json");
    let fake = std::thread::spawn(move || {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while !stamp.exists() && std::time::Instant::now() < end {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        fs::write(&run, r#"{"pid": 101, "state": "running"}"#).unwrap();
        fs::read_to_string(&stamp).unwrap_or_default()
    });
    let err = e.round(1, &e.url);
    let stamped = fake.join().unwrap();
    assert_eq!(stamped.trim(), v["id"].as_str().unwrap());
    assert!(err.contains("restarted (pid 100 → 101"), "{err}");
    let (_, list) = e.call("GET", &format!("/api/v1/devices/{id}/actions"), "");
    let a = &list["actions"][0];
    assert_eq!(a["state"], "done", "{list}");
    assert!(a["result"].as_str().unwrap().contains("pid 100 → 101"));
    // Done is done: the next round neither restarts nor reports again.
    let err = e.round(1, &e.url);
    assert!(!err.contains("action "), "{err}");
    let (_, ev) = e.call("GET", "/api/v1/events?limit=50", "");
    let kinds: Vec<&str> = ev["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["kind"].as_str().unwrap())
        .collect();
    assert!(
        kinds.contains(&"action.request") && kinds.contains(&"action.done"),
        "{kinds:?}"
    );
}

/// A plugin declaring `[fleet] preview` has its latest values (the file the
/// runtime names in `$EDGESLOT_PREVIEW`) carried by the heartbeat: only the
/// declared keys, and never through a link the plugin planted.
#[test]
fn declared_preview_values_reach_the_server() {
    let e = Env::new("preview");
    e.round(1, &e.url);
    let id = e.id(1);
    let cur = e.d.join(format!("gw-1/slots/meter/{}", e.running(1)));
    let manifest = cur.join("slot.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    fs::write(
        &manifest,
        format!("{text}[fleet]\npreview = [\"voltage\", \"energy\"]\n"),
    )
    .unwrap();
    let work = e.d.join("gw-1/state/meter/work");
    fs::create_dir_all(&work).unwrap();
    let file = work.join(".edgeslot-preview.json");
    fs::write(
        &file,
        r#"{"voltage": 231.4, "energy": 1520.25, "secret": "no"}"#,
    )
    .unwrap();
    e.round(1, &e.url);
    let (_, d) = e.call("GET", &format!("/api/v1/devices/{id}"), "");
    let p = &d["preview"]["meter"];
    assert_eq!(
        p["values"],
        serde_json::json!({"voltage": 231.4, "energy": 1520.25}),
        "{d}"
    );
    assert!(p["time"].as_u64().unwrap() > 1_700_000_000);

    // A link instead of the file: nothing is read through it.
    fs::remove_file(&file).unwrap();
    let outside = e.d.join("outside.json");
    fs::write(&outside, r#"{"voltage": 1}"#).unwrap();
    std::os::unix::fs::symlink(&outside, &file).unwrap();
    e.round(1, &e.url);
    let (_, d) = e.call("GET", &format!("/api/v1/devices/{id}"), "");
    assert_eq!(d["preview"], serde_json::json!({}), "{d}");
}

/// With a 300 s heartbeat the agent waits at the server between rounds: a
/// restart asked for reaches it in seconds, not at the next heartbeat.
#[test]
fn a_waiting_agent_gets_a_restart_in_seconds() {
    let e = Env::new("wait");
    e.round(1, &e.url);
    let id = e.id(1);
    let slot = e.d.join("gw-1/slots/meter");
    fs::write(slot.join("run.json"), r#"{"pid": 200, "state": "running"}"#).unwrap();
    let dev = e.d.join("gw-1");
    let mut agent = Command::new(BIN)
        .args(["agent", "--every", "300", "--want", "meter"])
        .arg("--state-dir")
        .arg(dev.join("state"))
        .args(["--device", "gw-1", "--fleet", &e.url])
        .arg("--repo")
        .arg(e.d.join("repo"))
        .arg("--trust")
        .arg(&e.trust)
        .arg("--cache")
        .arg(dev.join("cache"))
        .arg("--root")
        .arg(dev.join("slots"))
        .arg("--device-key")
        .arg(dev.join("key").join("device.key"))
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let until = |what: &str, secs: u64, f: &dyn Fn() -> bool| {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(secs);
        while !f() {
            assert!(std::time::Instant::now() < end, "{what}");
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    };
    until("the agent waits at the server", 20, &|| {
        e.app.parker.len() == 1
    });

    let stamp = slot.join("restart.stamp");
    let run = slot.join("run.json");
    std::thread::spawn(move || {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while !stamp.exists() && std::time::Instant::now() < end {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        fs::write(&run, r#"{"pid": 201, "state": "running"}"#).unwrap();
    });
    let t0 = std::time::Instant::now();
    let (s, a) = e.call(
        "POST",
        &format!("/api/v1/devices/{id}/actions"),
        r#"{"action":"restart-plugin","plugin":"meter"}"#,
    );
    assert_eq!(s, 201, "{a}");
    until("the restart is done", 15, &|| {
        let (_, l) = e.call("GET", &format!("/api/v1/devices/{id}/actions"), "");
        l["actions"][0]["state"] == "done"
    });
    let took = t0.elapsed();
    let _ = agent.kill();
    let _ = agent.wait();
    assert!(took < std::time::Duration::from_secs(5), "{took:?}");
}

/// faz-22/05: a backup of the running server, restored into a new folder
/// and served there; the device's agent reports to it with its own key and
/// id, without enrolling again, and trusts its signed configuration.
#[test]
fn an_agent_reports_to_a_server_restored_from_a_backup() {
    let e = Env::new("restore");
    e.round(1, &e.url);
    let id = e.id(1);
    let (s, c) = e.call(
        "POST",
        "/api/v1/configs",
        r#"{"plugin":"meter","file":"meter.toml","selector":{"site":"lab"},"content":"rate = 5\n"}"#,
    );
    assert_eq!(s, 201, "{c}");

    // The backup, as the API gives it to an admin.
    let r = e.app.handle(&Request {
        method: "GET".into(),
        path: "/api/v1/backup".into(),
        headers: vec![("authorization".into(), format!("Bearer {}", e.op))],
        ..Default::default()
    });
    assert_eq!(r.status, 200);
    let file = e.d.join("backup.tar");
    fs::write(&file, r.body_bytes()).unwrap();
    let info = edgeslot_fleet::backup::restore(&file, &e.d.join("fleet2")).unwrap();
    assert_eq!(info["records"]["devices"], 1);

    let app2 = Arc::new(App::new(Store::open(&e.d.join("fleet2")).unwrap()));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url2 = format!("http://{}", listener.local_addr().unwrap());
    let a = Arc::clone(&app2);
    let handler: Arc<http::Handler> = Arc::new(move |r: &Request| a.handle(r));
    std::thread::spawn(move || {
        http::serve(listener, 2, handler, Arc::new(AtomicBool::new(false)), true)
    });
    let before = app2.store.read(|d| d.devices[&id].last_seen);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let err = e.round(1, &url2);
    assert_eq!(e.id(1), id, "{err}");
    let after = app2
        .store
        .read(|d| (d.devices.len(), d.devices[&id].last_seen));
    assert_eq!(after.0, 1, "enrolled again: {err}");
    assert!(
        after.1 > before,
        "no signed heartbeat reached the restored server: {err}"
    );
    // The restored server signs with the same key: the config is applied.
    assert!(!err.contains("signature"), "{err}");
    let cfg = e.d.join("gw-1/slots/meter/.config/meter.toml");
    assert_eq!(
        fs::read_to_string(&cfg).unwrap_or_default(),
        "rate = 5\n",
        "{err}"
    );
}

/// The agent's own package (faz-23/01): `edgeslot` runs this test's agent
/// binary (packing that whole debug binary is slow) and marks its version
/// in the environment, which `/proc/<pid>/environ` shows.
fn agent_pkg(dir: &Path, version: &str, signer: &Signer) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let src = dir.join(format!("agent-src-{version}"));
    fs::create_dir_all(&src).unwrap();
    fs::write(
        src.join("slot.toml"),
        format!(
            "name = \"edgeslot\"\nversion = \"{version}\"\nexec = \"edgeslot\"\n[health]\nstable_seconds = 1\n"
        ),
    )
    .unwrap();
    let exe = src.join("edgeslot");
    fs::write(
        &exe,
        format!("#!/bin/sh\nexport ES_TEST_AGENT={version}\nexec '{BIN}' \"$@\"\n"),
    )
    .unwrap();
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
    let out = dir.join(format!("edgeslot-{version}.slot"));
    package::pack(&src, &[], &out, Some(signer)).unwrap();
    out
}

fn wait_for(secs: u64, mut f: impl FnMut() -> bool) -> bool {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(secs);
    while std::time::Instant::now() < end {
        if f() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    false
}

impl Env {
    /// Device `n` with its agent installed as the slot `edgeslot` 1.0.0
    /// under its runtime root, running every second against this server;
    /// stderr in `gw-<n>/agent.log`. Agent 3.0.0 never counts as having
    /// reached the server (test hook).
    fn self_updating_agent(&self, n: u32, repo_dir: &Path) -> std::process::Child {
        let dev = self.d.join(format!("gw-{n}"));
        let rt = dev.join("runtime");
        let out = Command::new(BIN)
            .args(["install", "edgeslot@1.0.0", "--repo"])
            .arg(repo_dir)
            .arg("--trust")
            .arg(&self.trust)
            .arg("--cache")
            .arg(dev.join("cache"))
            .arg("--root")
            .arg(&rt)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        Command::new(rt.join("edgeslot/current/edgeslot"))
            .env("EDGESLOT_TEST_BROKEN_AGENT", "3.0.0")
            .args(["agent", "--every", "1", "--want", "meter", "--device"])
            .arg(format!("gw-{n}"))
            .args(["--fleet", &self.url, "--enroll-token", &self.enroll])
            .arg("--state-dir")
            .arg(dev.join("state"))
            .arg("--repo")
            .arg(repo_dir)
            .arg("--trust")
            .arg(&self.trust)
            .arg("--cache")
            .arg(dev.join("cache"))
            .arg("--root")
            .arg(dev.join("slots"))
            .arg("--runtime-root")
            .arg(&rt)
            .arg("--device-key")
            .arg(dev.join("key/device.key"))
            .stderr(fs::File::create(dev.with_extension("log")).unwrap())
            .spawn()
            .unwrap()
    }
}

/// Kills the agent when the test ends, passed or not.
struct Kill(std::process::Child);

impl Drop for Kill {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn an_agent_updates_itself_and_rolls_back_one_that_cannot_reach_its_server() {
    let e = Env::new("self");
    let signer = Signer::load(&e.d.join("release.key")).unwrap();
    let repo_dir = e.d.join("repo");
    let add = |p: PathBuf| repo::add(&repo_dir, &[&p], "stable", &signer).unwrap();
    add(agent_pkg(&e.d, "1.0.0", &signer));
    let dev = e.d.join("gw-1");
    let rt = dev.join("runtime");
    let slot = rt.join("edgeslot");
    let log = e.d.join("gw-1.log");
    let child = e.self_updating_agent(1, &repo_dir);
    let mut child = Kill(child);
    let pid = child.0.id();
    // The version this process runs now (same pid throughout).
    let runs = || {
        let env = fs::read(format!("/proc/{pid}/environ")).unwrap_or_default();
        env.split(|b| *b == 0)
            .find_map(|v| {
                v.strip_prefix(b"ES_TEST_AGENT=")
                    .map(|v| String::from_utf8_lossy(v).into_owned())
            })
            .unwrap_or_default()
    };
    let status = || {
        serde_json::from_slice::<Value>(&fs::read(slot.join("update.json")).unwrap_or_default())
            .unwrap_or(Value::Null)
    };
    let current = || {
        fs::read_link(slot.join("current"))
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    let text = || fs::read_to_string(&log).unwrap_or_default();

    let enrolled = wait_for(20, || {
        dev.join("cache/fleet-device").exists() && dev.join("slots/meter/current").exists()
    });
    assert!(enrolled, "{}", text());

    let id = e.id(1);

    // A new version: installed, exec'd in place (same pid) and kept once it
    // reached the server.
    add(agent_pkg(&e.d, "2.0.0", &signer));
    let kept = wait_for(30, || {
        current() == "2.0.0" && status()["event"] == "ok" && runs() == "2.0.0"
    });
    assert!(kept, "{} {} {:?}", status(), text(), runs());
    assert!(child.0.try_wait().unwrap().is_none(), "{}", text());

    // One that cannot reach the server rolls back to 2.0.0 by itself and
    // is not installed again.
    add(agent_pkg(&e.d, "3.0.0", &signer));
    let back = wait_for(60, || {
        status()["event"] == "rolled_back"
            && status()["tried"] == "3.0.0"
            && current() == "2.0.0"
            && runs() == "2.0.0"
    });
    assert!(back, "{} {}", status(), text());
    assert!(text().contains("did not reach its server"), "{}", text());
    std::thread::sleep(std::time::Duration::from_secs(3));
    assert_eq!(current(), "2.0.0", "{}", text());
    let skip = fs::read_to_string(dev.join("cache/agent-skip")).unwrap_or_default();
    assert!(skip.contains("edgeslot 3.0.0"), "{skip}");
    // Back on 2.0.0 the agent reports again.
    let seen = e.app.store.read(|d| d.devices[&id].last_seen);
    assert!(
        wait_for(10, || e.app.store.read(|d| d.devices[&id].last_seen) > seen),
        "{}",
        text()
    );
}

#[test]
fn an_agent_rollout_goes_through_and_a_bad_one_halts_at_the_canary() {
    let e = Env::new("agent-rollout");
    let signer = Signer::load(&e.d.join("release.key")).unwrap();
    let repo_dir = e.d.join("repo");
    repo::add(
        &repo_dir,
        &[&agent_pkg(&e.d, "1.0.0", &signer)],
        "stable",
        &signer,
    )
    .unwrap();
    // Newer agents only in a channel the devices do not follow: they
    // move when the rollout pins them.
    for v in ["2.0.0", "3.0.0"] {
        repo::add(&repo_dir, &[&agent_pkg(&e.d, v, &signer)], "next", &signer).unwrap();
    }
    let _a = Kill(e.self_updating_agent(1, &repo_dir));
    let _b = Kill(e.self_updating_agent(2, &repo_dir));
    let logs = || {
        [1, 2]
            .map(|n| fs::read_to_string(e.d.join(format!("gw-{n}.log"))).unwrap_or_default())
            .join("\n---\n")
    };
    let agents = || {
        let (_, l) = e.call("GET", "/api/v1/devices?sort=name", "");
        l["devices"]
            .as_array()
            .map(|d| {
                d.iter()
                    .map(|x| x["agent"].as_str().unwrap_or("").to_string())
                    .collect()
            })
            .unwrap_or_else(Vec::new)
    };
    assert!(
        wait_for(30, || agents() == ["1.0.0", "1.0.0"]),
        "{:?} {}",
        agents(),
        logs()
    );
    let rollout = |version: &str| {
        let (s, r) = e.call(
            "POST",
            "/api/v1/rollouts",
            &format!(r#"{{"package":"edgeslot","version":"{version}","soak":2,"steps":[100],"timeout":60}}"#),
        );
        assert_eq!(s, 201, "{r}");
        r["id"].as_str().unwrap().to_string()
    };
    let state = |id: &str| {
        e.app.rollouts_tick();
        let (_, r) = e.call("GET", &format!("/api/v1/rollouts/{id}"), "");
        r
    };

    let id = rollout("2.0.0");
    let done = wait_for(60, || state(&id)["state"] == "done");
    assert!(done, "{} {}", state(&id), logs());
    assert!(
        wait_for(10, || agents() == ["2.0.0", "2.0.0"]),
        "{:?}",
        agents()
    );

    // 3.0.0 cannot reach the server: the canary rolls back by itself, the
    // rollout halts, the other device never gets it.
    let id = rollout("3.0.0");
    let halted = wait_for(60, || state(&id)["state"] == "rolled_back");
    let r = state(&id);
    assert!(halted, "{r} {}", logs());
    let failed: Vec<&Value> = r["targets"]
        .as_object()
        .unwrap()
        .values()
        .filter(|t| t["state"] == "rolled_back")
        .collect();
    assert_eq!(failed.len(), 1, "{r}");
    assert!(
        logs().matches("rolling back to 2.0.0").count() == 1,
        "{}",
        logs()
    );
    assert!(
        wait_for(10, || agents() == ["2.0.0", "2.0.0"]),
        "{:?}",
        agents()
    );
}
