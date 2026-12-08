//! The update agent against a repository folder, with rollbacks played the
//! way `edgeslotd run` does them (status file + links back); the full
//! scenario with real daemons is scripts/fleet_sim.py.
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::thread;

use edgeslot_tool::agent::{check_reports, check_reports_with, Agent};
use edgeslot_tool::fetch::Source;
use edgeslot_tool::repo;
use edgeslotd::install;
use edgeslotd::package;
use edgeslotd::sign::{self, Signer, Trust};

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("es-agent-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn keys(dir: &Path) -> (Signer, PathBuf) {
    let (key, public) = sign::keygen(&dir.join("release"), "test").unwrap();
    let t = dir.join("trusted");
    fs::create_dir_all(&t).unwrap();
    fs::copy(&public, t.join("release.pub")).unwrap();
    (Signer::load(&key).unwrap(), t)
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

fn device(d: &Path, trust: &Path, id: &str, channel: &str, report: &str) -> Agent {
    Agent {
        device: id.into(),
        source: Source::parse(d.join("repo").to_str().unwrap()).unwrap(),
        channel: channel.into(),
        trust: Trust::from_dir(trust).unwrap(),
        cache: d.join(id).join("cache"),
        roots: vec![d.join(id).join("slots")],
        want: vec!["meter".into()],
        report_to: Some(report.into()),
        pins: Default::default(),
    }
}

fn running(a: &Agent) -> String {
    let link = a.roots[0].join("meter/current");
    fs::read_link(link).unwrap().to_string_lossy().into_owned()
}

/// What `edgeslotd run` does after probation.
fn probation(a: &Agent, passed: bool) {
    let slot = a.roots[0].join("meter");
    let tried = running(a);
    if passed {
        install::write_status(&slot, "ok", &tried, &tried, "").unwrap();
    } else {
        let prev = fs::read_link(slot.join("previous")).unwrap();
        let prev = prev.to_string_lossy();
        install::rollback(&slot, &prev).unwrap();
        install::write_status(&slot, "rolled_back", &tried, &prev, "crashed").unwrap();
    }
}

#[test]
fn canary_first_bad_versions_stop_there_and_are_not_retried() {
    let d = scratch("canary");
    let (signer, trust) = keys(&d);
    let reports = d.join("reports");
    let r = reports.to_str().unwrap();
    let repo_dir = d.join("repo");
    repo::add(&repo_dir, &[&pkg(&d, "1.0.0", &signer)], "stable", &signer).unwrap();

    let canary = device(&d, &trust, "c1", "canary", r);
    let stable = device(&d, &trust, "s1", "stable", r);
    for a in [&canary, &stable] {
        let round = a.round();
        assert!(round.errors.is_empty(), "{:?}", round.errors);
        assert_eq!(
            round.installed,
            [("meter".to_string(), "1.0.0".to_string())]
        );
        assert!(a.round().installed.is_empty(), "nothing new: no install");
    }
    // A first install with no update event counts as healthy.
    assert_eq!(check_reports(&reports, "meter", "1.0.0", 2), Ok(2));

    // Good version: canary takes it, stable does not until promoted.
    repo::add(&repo_dir, &[&pkg(&d, "1.1.0", &signer)], "canary", &signer).unwrap();
    canary.round();
    stable.round();
    assert_eq!(
        (running(&canary), running(&stable)),
        ("1.1.0".into(), "1.0.0".into())
    );
    assert!(
        check_reports(&reports, "meter", "1.1.0", 1).is_err(),
        "still on probation"
    );
    probation(&canary, true);
    canary.round();
    assert_eq!(check_reports(&reports, "meter", "1.1.0", 1), Ok(1));
    repo::promote(&repo_dir, "meter", "1.1.0", "stable", &signer).unwrap();
    stable.round();
    assert_eq!(running(&stable), "1.1.0");

    // Bad version: rolled back on canary, never installed again, and the
    // reports refuse the promotion.
    repo::add(&repo_dir, &[&pkg(&d, "1.2.0", &signer)], "canary", &signer).unwrap();
    assert_eq!(canary.round().installed.len(), 1);
    probation(&canary, false);
    for _ in 0..3 {
        assert!(canary.round().installed.is_empty());
    }
    assert_eq!(running(&canary), "1.1.0");
    let err = check_reports(&reports, "meter", "1.2.0", 1).unwrap_err();
    assert!(err.contains("rolled back on 1 device(s): c1"), "{err}");
    // A fixed version still reaches it.
    repo::add(&repo_dir, &[&pkg(&d, "1.2.1", &signer)], "canary", &signer).unwrap();
    assert_eq!(canary.round().installed.len(), 1);
    assert_eq!(running(&canary), "1.2.1");
    // The cache keeps the running and the previous version only (1.2.1 and
    // 1.1.0), each with its chunk list; 1.0.0 and the bad 1.2.0 are gone.
    let r = canary.round();
    let cached: Vec<_> = fs::read_dir(&canary.cache)
        .unwrap()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "slot"))
        .collect();
    assert_eq!(cached.len(), 2, "{cached:?} (pruned {} bytes)", r.pruned);
}

#[test]
fn reports_can_be_uploaded_with_http_put() {
    let d = scratch("put");
    let (signer, trust) = keys(&d);
    repo::add(
        &d.join("repo"),
        &[&pkg(&d, "1.0.0", &signer)],
        "stable",
        &signer,
    )
    .unwrap();
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/reports", l.local_addr().unwrap());
    let server = thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let mut r = BufReader::new(s.try_clone().unwrap());
        let mut first = String::new();
        r.read_line(&mut first).unwrap();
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
        let mut body = vec![0; len];
        r.read_exact(&mut body).unwrap();
        s.write_all(b"HTTP/1.1 201 Created\r\nContent-Length: 0\r\n\r\n")
            .unwrap();
        (first, body)
    });
    let a = device(&d, &trust, "dev-7", "stable", &url);
    let round = a.round();
    assert!(round.errors.is_empty(), "{:?}", round.errors);
    let (first, body) = server.join().unwrap();
    assert!(first.starts_with("PUT /reports/dev-7.json "), "{first}");
    let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(v["device"], "dev-7");
    assert_eq!(v["slots"][0]["running"], "1.0.0");
}

#[test]
fn promotion_is_refused_when_a_version_keeps_restarting() {
    let d = scratch("restarts");
    let report = |dev: &str, version: &str, restarts: u64| {
        let v = serde_json::json!({
            "device": dev,
            "slots": [{
                "name": "meter", "running": version, "previous": "1.0.0",
                "status": {"event": "ok", "tried": version},
                "run": {"version": version, "state": "running", "restarts": restarts},
            }],
            "failed": [],
        });
        fs::write(d.join(format!("{dev}.json")), v.to_string()).unwrap();
    };
    report("a", "1.3.0", 0);
    report("b", "1.3.0", 4);
    assert_eq!(check_reports(&d, "meter", "1.3.0", 2), Ok(2));
    let err = check_reports_with(&d, "meter", "1.3.0", 1, Some(3)).unwrap_err();
    assert!(err.contains("b (4)"), "{err}");
    assert_eq!(check_reports_with(&d, "meter", "1.3.0", 2, Some(4)), Ok(2));
    // Restarts of another version do not count.
    report("b", "1.2.0", 9);
    assert_eq!(check_reports_with(&d, "meter", "1.3.0", 1, Some(0)), Ok(1));
}
