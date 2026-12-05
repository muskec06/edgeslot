//! OCI registry end to end against a minimal registry in a thread
//! (distribution API subset: blob HEAD/GET, monolithic upload, manifest
//! PUT/GET, optional bearer-token login), as `registry:2` speaks it.
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;

use edgeslot_tool::fetch::{self, Source};
use edgeslot_tool::oci::{Client, Reference};
use edgeslot_tool::repo::{self, Store};
use edgeslotd::sha256;
use edgeslotd::sign::{self, Signer, Trust};
use edgeslotd::{install, package};

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("es-oci-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn keys(dir: &Path) -> (Signer, Trust) {
    let (key, public) = sign::keygen(&dir.join("release"), "test").unwrap();
    let t = dir.join("trusted");
    fs::create_dir_all(&t).unwrap();
    fs::copy(&public, t.join("release.pub")).unwrap();
    (Signer::load(&key).unwrap(), Trust::from_dir(&t).unwrap())
}

fn pkg(dir: &Path, version: &str, signer: Option<&Signer>) -> PathBuf {
    let src = dir.join(format!("src-{version}"));
    fs::create_dir_all(&src).unwrap();
    fs::write(
        src.join("slot.toml"),
        format!("name = \"meter\"\nversion = \"{version}\"\nexec = \"run.sh\"\n"),
    )
    .unwrap();
    fs::write(src.join("run.sh"), "#!/bin/sh\nexec sleep 3600\n").unwrap();
    let out = dir.join(format!("meter-{version}.slot"));
    package::pack(&src, &[], &out, signer).unwrap();
    out
}

#[derive(Default)]
struct Registry {
    blobs: HashMap<String, Vec<u8>>,
    manifests: HashMap<String, Vec<u8>>,
    /// When set, every /v2 request needs `Bearer <token>`, handed out by
    /// /token only to `Basic <login>`.
    login: Option<(String, String)>,
    uploads: usize,
    tokens: usize,
}

fn digest(b: &[u8]) -> String {
    format!("sha256:{}", sha256::hex(&sha256::digest(b)))
}

fn serve(reg: Arc<Mutex<Registry>>) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let realm = format!("{base}/token");
    thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut first = String::new();
            if r.read_line(&mut first).unwrap() == 0 {
                continue;
            }
            let mut headers = HashMap::new();
            loop {
                let mut h = String::new();
                r.read_line(&mut h).unwrap();
                if h.trim().is_empty() {
                    break;
                }
                let (k, v) = h.split_once(':').unwrap();
                headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
            }
            let n: usize = headers
                .get("content-length")
                .map(|v| v.parse().unwrap())
                .unwrap_or(0);
            let mut body = vec![0; n];
            r.read_exact(&mut body).unwrap();
            let mut it = first.split_whitespace();
            let (method, target) = (it.next().unwrap(), it.next().unwrap());
            let (path, query) = target.split_once('?').unwrap_or((target, ""));
            let auth = headers.get("authorization").cloned().unwrap_or_default();
            let mut g = reg.lock().unwrap();
            let mut extra = String::new();
            let (status, out): (u16, Vec<u8>) = if path == "/token" {
                let (login, token) = g.login.clone().unwrap();
                if auth == format!("Basic {login}")
                    && query.contains("scope=repository%3Aedge%2Fmeter")
                {
                    g.tokens += 1;
                    (200, format!("{{\"token\":\"{token}\"}}").into_bytes())
                } else {
                    (401, Vec::new())
                }
            } else if g
                .login
                .as_ref()
                .is_some_and(|(_, t)| auth != format!("Bearer {t}"))
            {
                extra = format!(
                    "WWW-Authenticate: Bearer realm=\"{realm}\",service=\"test\",scope=\"repository:edge/meter:pull,push\"\r\n"
                );
                (401, Vec::new())
            } else if let Some((repo, rest)) = path.strip_prefix("/v2/").and_then(|p| {
                ["/blobs/", "/manifests/"]
                    .iter()
                    .find_map(|k| p.find(k).map(|i| (p[..i].to_string(), &p[i + 1..])))
            }) {
                match (method, rest) {
                    ("HEAD" | "GET", r) if r.starts_with("blobs/sha256:") => {
                        match g.blobs.get(&r["blobs/".len()..]) {
                            Some(b) => (
                                200,
                                if method == "GET" {
                                    b.clone()
                                } else {
                                    Vec::new()
                                },
                            ),
                            None => (404, Vec::new()),
                        }
                    }
                    ("POST", "blobs/uploads/") => {
                        extra = format!("Location: /v2/{repo}/blobs/uploads/u1?state=x\r\n");
                        (202, Vec::new())
                    }
                    ("PUT", r) if r.starts_with("blobs/uploads/") => {
                        let d = query
                            .split('&')
                            .find_map(|p| p.strip_prefix("digest="))
                            .unwrap()
                            .replace("%3A", ":");
                        if digest(&body) == d {
                            g.uploads += 1;
                            g.blobs.insert(d, body);
                            (201, Vec::new())
                        } else {
                            (400, Vec::new())
                        }
                    }
                    ("PUT", r) if r.starts_with("manifests/") => {
                        g.manifests
                            .insert(format!("{repo}/{}", &r["manifests/".len()..]), body.clone());
                        g.manifests
                            .insert(format!("{repo}/{}", digest(&body)), body);
                        (201, Vec::new())
                    }
                    ("GET", r) if r.starts_with("manifests/") => {
                        match g
                            .manifests
                            .get(&format!("{repo}/{}", &r["manifests/".len()..]))
                        {
                            Some(m) => (200, m.clone()),
                            None => (404, Vec::new()),
                        }
                    }
                    _ => (404, Vec::new()),
                }
            } else {
                (404, Vec::new())
            };
            drop(g);
            let len = if method == "HEAD" { 0 } else { out.len() };
            let _ = write!(
                s,
                "HTTP/1.1 {status} X\r\nContent-Length: {len}\r\n{extra}Connection: close\r\n\r\n"
            );
            if method != "HEAD" {
                let _ = s.write_all(&out);
            }
        }
    });
    base
}

#[test]
fn push_pull_install_round_trip() {
    let d = scratch("round");
    let (signer, trust) = keys(&d);
    let reg = Arc::new(Mutex::new(Registry::default()));
    let base = serve(reg.clone());
    let file = pkg(&d, "1.0.0", Some(&signer));

    let r = Reference::parse(&format!("{base}/edge/meter:1.0.0")).unwrap();
    let manifest_digest = Client::new(r.clone()).push(&file).unwrap();
    assert_eq!(reg.lock().unwrap().uploads, 2, "layer and empty config");
    // A second push uploads nothing new (blobs are already there).
    Client::new(r.clone()).push(&file).unwrap();
    assert_eq!(reg.lock().unwrap().uploads, 2);

    let cache = d.join("cache");
    let (e, f) = Client::new(r.clone()).pull(&cache, &trust).unwrap();
    assert_eq!((e.name.as_str(), e.version.as_str()), ("meter", "1.0.0"));
    assert_eq!(fs::read(&f.path).unwrap(), fs::read(&file).unwrap());
    assert!(f.transferred > 0);
    let (_, again) = Client::new(r).pull(&cache, &trust).unwrap();
    assert_eq!(again.transferred, 0, "second pull comes from the cache");

    // By digest as well.
    let by_digest = Reference::parse(&format!("{base}/edge/meter@{manifest_digest}")).unwrap();
    let (_, f2) = Client::new(by_digest).pull(&cache, &trust).unwrap();
    let i = install::install(&f2.path, &d.join("slots"), &trust).unwrap();
    assert_eq!(i.version, "1.0.0");
}

#[test]
fn token_login_is_used_when_the_registry_asks() {
    let d = scratch("auth");
    let (signer, trust) = keys(&d);
    let reg = Arc::new(Mutex::new(Registry {
        login: Some(("dXNlcjpwYXNz".into(), "t0k3n".into())),
        ..Default::default()
    }));
    let base = serve(reg.clone());
    let file = pkg(&d, "1.0.0", Some(&signer));
    let r = Reference::parse(&format!("{base}/edge/meter:1.0.0")).unwrap();
    // The process environment is shared between tests: only this test
    // touches the variable, and it sets it before any client is made.
    std::env::set_var("EDGESLOT_REGISTRY_AUTH", "user:pass");
    Client::new(r.clone()).push(&file).unwrap();
    Client::new(r.clone())
        .pull(&d.join("cache"), &trust)
        .unwrap();
    std::env::set_var("EDGESLOT_REGISTRY_AUTH", "user:wrong");
    let err = Client::new(r).resolve().unwrap_err();
    std::env::remove_var("EDGESLOT_REGISTRY_AUTH");
    assert!(err.contains("token request refused"), "{err}");
    assert_eq!(reg.lock().unwrap().tokens, 2, "one token per client");
}

#[test]
fn foreign_images_corrupt_blobs_and_unsigned_packages_are_refused() {
    let d = scratch("refuse");
    let (signer, trust) = keys(&d);
    let reg = Arc::new(Mutex::new(Registry::default()));
    let base = serve(reg.clone());
    let at = |tag: &str| Reference::parse(&format!("{base}/edge/meter:{tag}")).unwrap();

    // Unsigned packages are never pushed.
    let unsigned = pkg(&d, "0.9.0", None);
    let err = Client::new(at("0.9.0")).push(&unsigned).unwrap_err();
    assert!(err.contains("not signed"), "{err}");

    // A container image manifest is not a package.
    let image = br#"{"schemaVersion":2,"mediaType":"application/vnd.oci.image.manifest.v1+json","config":{"mediaType":"application/vnd.oci.image.config.v1+json","digest":"sha256:00","size":1},"layers":[{"mediaType":"application/vnd.oci.image.layer.v1.tar+gzip","digest":"sha256:11","size":1}]}"#;
    reg.lock()
        .unwrap()
        .manifests
        .insert("edge/meter/img".into(), image.to_vec());
    let err = Client::new(at("img")).resolve().unwrap_err();
    assert!(err.contains("not an Edgeslot package"), "{err}");

    // A layer swapped in the registry fails the hash check and is not cached.
    let file = pkg(&d, "1.0.0", Some(&signer));
    Client::new(at("1.0.0")).push(&file).unwrap();
    let layer = digest(&fs::read(&file).unwrap());
    reg.lock()
        .unwrap()
        .blobs
        .insert(layer.clone(), b"evil".to_vec());
    let cache = d.join("cache");
    let err = Client::new(at("1.0.0")).pull(&cache, &trust).unwrap_err();
    assert!(err.contains("size") || err.contains("sha"), "{err}");
    assert!(!cache.join(format!("{}.slot", &layer[7..])).exists());

    // Signed by a key the device does not trust: refused after download.
    reg.lock()
        .unwrap()
        .blobs
        .insert(layer, fs::read(&file).unwrap());
    let other = scratch("refuse-other");
    let (_, stranger) = keys(&other);
    assert!(Client::new(at("1.0.0")).pull(&cache, &stranger).is_err());
    assert!(Client::new(at("1.0.0")).pull(&cache, &trust).is_ok());
}

#[test]
fn a_registry_namespace_is_a_repository_with_a_signed_index() {
    let d = scratch("ns");
    let (signer, trust) = keys(&d);
    let reg = Arc::new(Mutex::new(Registry::default()));
    let base = serve(reg.clone());
    let ns = format!("oci+{base}/edge");
    let store = Store::parse(&ns).unwrap();
    let src = Source::parse(&ns).unwrap();
    // No index yet.
    assert!(fetch::read_index(&src, &trust, None).is_err());

    repo::add_to(
        &store,
        &[&pkg(&d, "1.0.0", Some(&signer))],
        "stable",
        &signer,
    )
    .unwrap();
    repo::add_to(
        &store,
        &[&pkg(&d, "1.1.0", Some(&signer))],
        "canary",
        &signer,
    )
    .unwrap();
    let cache = d.join("cache");
    let idx = fetch::read_index(&src, &trust, Some(&cache)).unwrap();
    assert_eq!(idx.serial, 2);
    let e = idx.resolve("meter", None, "stable", &["any"]).unwrap();
    assert_eq!(
        (e.version.as_str(), e.path.as_str()),
        ("1.0.0", "meter/1.0.0")
    );
    let f = fetch::fetch(&src, e, &cache, &trust).unwrap();
    assert!(f.transferred > 0);
    let i = install::install(&f.path, &d.join("slots"), &trust).unwrap();
    assert_eq!(i.version, "1.0.0");
    // Channel tags follow the index: `edgeslot pull <ns>/meter:canary`.
    let tag = |t: &str| {
        Client::new(Reference::parse(&format!("{base}/edge/meter:{t}")).unwrap())
            .resolve()
            .unwrap()
            .version
    };
    assert_eq!(
        (tag("stable"), tag("canary")),
        ("1.0.0".into(), "1.1.0".into())
    );

    repo::promote_in(&store, "meter", "1.1.0", "stable", &signer).unwrap();
    assert_eq!(tag("stable"), "1.1.0");
    let idx = fetch::read_index(&src, &trust, Some(&cache)).unwrap();
    assert_eq!(
        idx.resolve("meter", None, "stable", &["any"])
            .unwrap()
            .version,
        "1.1.0"
    );

    // An older index put back in the registry is refused (serial), and an
    // index signed by another key is refused.
    let old = reg.lock().unwrap().manifests["edge/edgeslot-index/latest"].clone();
    repo::add_to(
        &store,
        &[&pkg(&d, "1.2.0", Some(&signer))],
        "canary",
        &signer,
    )
    .unwrap();
    fetch::read_index(&src, &trust, Some(&cache)).unwrap();
    reg.lock()
        .unwrap()
        .manifests
        .insert("edge/edgeslot-index/latest".into(), old);
    let err = fetch::read_index(&src, &trust, Some(&cache)).unwrap_err();
    assert!(err.contains("older"), "{err}");
    fs::create_dir_all(d.join("other")).unwrap();
    let (other, _) = keys(&d.join("other"));
    assert!(repo::add_to(&store, &[&pkg(&d, "1.3.0", Some(&other))], "canary", &other).is_err());
}
