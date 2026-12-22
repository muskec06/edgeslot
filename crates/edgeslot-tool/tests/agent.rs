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
        key_error: None,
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

/// What the agent's loop does each round: the key list, then the index.
fn keyed_round(a: &mut Agent, trust: &Path) -> edgeslot_tool::agent::Round {
    a.refresh_keys(trust);
    a.round()
}

#[test]
fn a_release_key_is_handed_over_to_three_devices_and_the_old_one_revoked() {
    use edgeslot_tool::keys;
    let d = scratch("handover");
    let (old, _) = keys(&d);
    let (new_key, new_pub) = sign::keygen(&d.join("release-2027"), "release 2027").unwrap();
    let old_pub = sign::load_public(&d.join("release.pub")).unwrap();
    let new_pk = sign::load_public(&new_pub).unwrap();
    let both = || {
        Signer::load(&d.join("release.key"))
            .unwrap()
            .with(Signer::load(&new_key).unwrap())
    };
    let new = Signer::load(&new_key).unwrap();
    let reports = d.join("reports");
    let r = reports.to_str().unwrap();
    let repo_dir = d.join("repo");
    repo::add(&repo_dir, &[&pkg(&d, "1.0.0", &old)], "stable", &old).unwrap();

    // Three devices, each with its own trust folder holding the old key.
    let mut devs: Vec<(Agent, PathBuf)> = ["d1", "d2", "d3"]
        .iter()
        .map(|id| {
            let t = d.join(id).join("trusted");
            fs::create_dir_all(&t).unwrap();
            fs::copy(d.join("release.pub"), t.join("release.pub")).unwrap();
            (device(&d, &t, id, "stable", r), t)
        })
        .collect();
    for (a, t) in devs.iter_mut() {
        let round = keyed_round(a, t);
        assert!(round.errors.is_empty(), "{:?}", round.errors);
        assert_eq!(round.installed.len(), 1);
    }

    // Step 1: the old key vouches for the new one; packages and the index
    // carry both signatures. d3 is away.
    keys::publish(&repo_dir, &[new_pk], &[], "release 2027", &both()).unwrap();
    repo::add(&repo_dir, &[&pkg(&d, "1.1.0", &both())], "stable", &both()).unwrap();
    for (a, t) in devs.iter_mut().take(2) {
        let round = keyed_round(a, t);
        assert!(round.errors.is_empty(), "{:?}", round.errors);
        assert_eq!(
            round.installed,
            [("meter".to_string(), "1.1.0".to_string())]
        );
        let ids = round.report["trusted_keys"].clone();
        assert_eq!(ids.as_array().unwrap().len(), 2, "{ids}");
        assert!(t.join(format!("{}.pub", sign::key_id(&new_pk))).exists());
    }

    // Step 2: the old key is revoked (list signed by both, so d3 can still
    // read it); from now on only the new key signs.
    keys::publish(&repo_dir, &[], &[old_pub], "handed over", &both()).unwrap();
    repo::add(&repo_dir, &[&pkg(&d, "1.2.0", &new)], "stable", &new).unwrap();
    for (a, t) in devs.iter_mut() {
        let round = keyed_round(a, t);
        assert!(round.errors.is_empty(), "{}: {:?}", a.device, round.errors);
        assert_eq!(
            round.installed,
            [("meter".to_string(), "1.2.0".to_string())]
        );
        assert_eq!(
            round.report["trusted_keys"],
            serde_json::json!([sign::key_id(&new_pk)]),
            "{}",
            a.device
        );
        assert!(
            !t.join("release.pub").exists(),
            "old .pub left in {}",
            t.display()
        );
        assert!(fs::read_to_string(t.join("revoked"))
            .unwrap()
            .contains(&sign::public_hex(&old_pub)));
    }
    // Every report names the new key only: the handover is done.
    let names = |dev: &str| {
        let v: serde_json::Value =
            serde_json::from_slice(&fs::read(reports.join(format!("{dev}.json"))).unwrap())
                .unwrap();
        v["trusted_keys"].clone()
    };
    for dev in ["d1", "d2", "d3"] {
        assert_eq!(names(dev), serde_json::json!([sign::key_id(&new_pk)]));
    }

    // Revocation: whoever still holds the old key gets nothing in.
    let bad = pkg(&d, "9.0.0", &old);
    for (a, t) in devs.iter_mut() {
        // The package alone, and the .pub copied back (an old installer run).
        fs::copy(d.join("release.pub"), t.join("release.pub")).unwrap();
        let trust = Trust::from_dir(t).unwrap();
        let e = install::install(&bad, &a.roots[0], &trust).unwrap_err();
        assert!(e.contains("trusted"), "{e}");
        a.trust = trust;
    }
    // A repository taken over with the old key: an index and a key list
    // signed by it alone (the list trying to revoke the new key).
    let evil = d.join("evil");
    fs::create_dir_all(&evil).unwrap();
    let (_, evil_pub) = sign::keygen(&evil.join("x"), "").unwrap();
    for f in ["index", "index.sig", "keys", "keys.sig"] {
        fs::copy(repo_dir.join(f), evil.join(format!("{f}.good"))).unwrap();
    }
    repo::add(&repo_dir, &[&bad], "stable", &both()).unwrap_or_default();
    let text = fs::read_to_string(repo_dir.join("index")).unwrap();
    fs::write(repo_dir.join("index.sig"), old.sign_index(&text)).unwrap();
    let list = keys::KeyList {
        serial: 99,
        trust: vec![(sign::load_public(&evil_pub).unwrap(), String::new())],
        revoke: vec![(new_pk, String::new())],
    };
    fs::write(repo_dir.join("keys"), list.render()).unwrap();
    fs::write(repo_dir.join("keys.sig"), old.sign_keys(&list.render())).unwrap();
    for (a, t) in devs.iter_mut() {
        let e = keys::refresh(&a.source, t, &a.cache).unwrap_err();
        assert!(e.contains("trusted"), "{e}");
        let round = a.round();
        assert!(round.installed.is_empty());
        assert!(
            round.errors.iter().any(|e| e.contains("index")),
            "{:?}",
            round.errors
        );
        assert_eq!(running(a), "1.2.0");
        assert_eq!(a.trusted_keys(), [sign::key_id(&new_pk)]);
    }
    // An older key list, replayed with valid signatures, is refused too.
    for f in ["index", "index.sig"] {
        fs::copy(evil.join(format!("{f}.good")), repo_dir.join(f)).unwrap();
    }
    let first = d.join("first-list");
    fs::create_dir_all(&first).unwrap();
    keys::publish(&first, &[new_pk], &[], "", &both()).unwrap();
    for f in ["keys", "keys.sig"] {
        fs::copy(first.join(f), repo_dir.join(f)).unwrap();
    }
    let (a, t) = &mut devs[0];
    let told = |a: &mut Agent, what: &str| {
        let round = keyed_round(a, t);
        let e = round.errors.join("; ");
        assert!(e.contains(what), "{e}");
        assert!(round.report["errors"][0].as_str().unwrap().contains(what));
        let beat = a.heartbeat_body(30);
        assert!(beat["key_error"].as_str().unwrap().contains(what), "{beat}");
        assert_eq!(
            beat["trusted_keys"],
            serde_json::json!([sign::key_id(&new_pk)])
        );
    };
    told(a, "older");
    // A list held back is told too: it might hide a revocation.
    fs::remove_file(repo_dir.join("keys")).unwrap();
    told(a, "no key list any more");
    for f in ["keys", "keys.sig"] {
        fs::copy(evil.join(format!("{f}.good")), repo_dir.join(f)).unwrap();
    }
    assert!(keyed_round(a, t).errors.is_empty());
    assert!(a.heartbeat_body(30)["key_error"].is_null());
    let _ = fs::remove_dir_all(&d);
}
