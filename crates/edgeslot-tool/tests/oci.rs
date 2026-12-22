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
use edgeslot_tool::keys as key_list;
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
    /// Blob bytes sent.
    served: u64,
    /// Cut the next blob reply after this many bytes (once).
    cut: Option<usize>,
    /// Answer the next this many /v2 requests 429 (Retry-After: 0).
    busy: usize,
    /// Full blob GETs.
    blob_gets: usize,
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
            let (status, out): (u16, Vec<u8>) = if path.starts_with("/v2/") && g.busy > 0 {
                g.busy -= 1;
                extra = "Retry-After: 0\r\n".into();
                (
                    429,
                    b"{\"errors\":[{\"code\":\"TOOMANYREQUESTS\"}]}".to_vec(),
                )
            } else if path == "/token" {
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
                        let range = headers.get("range").and_then(|v| {
                            let (a, b) = v.strip_prefix("bytes=")?.split_once('-')?;
                            Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()))
                        });
                        match g.blobs.get(&r["blobs/".len()..]).cloned() {
                            Some(b) if method == "GET" => match range {
                                Some((a, end)) => {
                                    let end = end.map_or(b.len(), |e| e + 1).min(b.len());
                                    extra = format!(
                                        "Content-Range: bytes {a}-{}/{}\r\n",
                                        end - 1,
                                        b.len()
                                    );
                                    g.served += (end - a) as u64;
                                    (206, b[a..end].to_vec())
                                }
                                None => {
                                    g.blob_gets += 1;
                                    g.served += b.len() as u64;
                                    (200, b)
                                }
                            },
                            Some(_) => (200, Vec::new()),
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
            // Only a blob longer than the cut (not the index's small ones).
            let cut = if path.contains("/blobs/sha256:")
                && method == "GET"
                && g.cut.is_some_and(|c| out.len() > c)
            {
                g.cut.take()
            } else {
                None
            };
            drop(g);
            let len = if method == "HEAD" { 0 } else { out.len() };
            let _ = write!(
                s,
                "HTTP/1.1 {status} X\r\nContent-Length: {len}\r\n{extra}Connection: close\r\n\r\n"
            );
            if method != "HEAD" {
                let _ = s.write_all(&out[..cut.unwrap_or(out.len()).min(out.len())]);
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
    assert_eq!(
        reg.lock().unwrap().uploads,
        3,
        "layer, chunk list and empty config"
    );
    // A second push uploads nothing new (blobs are already there).
    Client::new(r.clone()).push(&file).unwrap();
    assert_eq!(reg.lock().unwrap().uploads, 3);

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
fn a_registry_namespace_carries_the_key_list() {
    let d = scratch("ns-keys");
    let [old, new] = [1, 2].map(|n| Signer::from_seed([n; 32]));
    let both = Signer::from_seed([1; 32]).with(Signer::from_seed([2; 32]));
    let reg = Arc::new(Mutex::new(Registry::default()));
    let ns = format!("oci+{}/edge", serve(reg.clone()));
    let (store, src) = (Store::parse(&ns).unwrap(), Source::parse(&ns).unwrap());
    let (dir, cache) = (d.join("trusted"), d.join("cache"));
    fs::create_dir_all(&dir).unwrap();
    let file = sign::public_file_text(&old.public(), "old");
    fs::write(dir.join("release.pub"), file).unwrap();
    let trusted = || match Trust::from_dir(&dir).unwrap() {
        Trust::Keys(k) => k,
        Trust::AllowUnsigned => vec![],
    };

    // A registry that never had a list changes nothing, index or not.
    repo::add_to(&store, &[&pkg(&d, "1.0.0", Some(&old))], "stable", &old).unwrap();
    assert!(key_list::refresh(&src, &dir, &cache).unwrap().is_empty());

    key_list::publish_to(&store, &[new.public()], &[], "", &both).unwrap();
    let first = reg.lock().unwrap().manifests["edge/edgeslot-index/keys"].clone();
    assert_eq!(key_list::refresh(&src, &dir, &cache).unwrap().len(), 1);
    assert_eq!(trusted().len(), 2);
    // The index next to it is untouched, and is no key list.
    assert_eq!(repo::load_from(&store, &old).unwrap().serial, 1);
    let l = key_list::publish_to(&store, &[], &[old.public()], "", &both).unwrap();
    assert_eq!(l.serial, 2);
    key_list::refresh(&src, &dir, &cache).unwrap();
    assert_eq!(trusted(), vec![new.public()]);

    // Someone else's key does not continue the list; an older list, the
    // index in its place and a list taken away are errors.
    let other = Signer::from_seed([3; 32]);
    assert!(key_list::publish_to(&store, &[other.public()], &[], "", &other).is_err());
    let put = |m| {
        let k = "edge/edgeslot-index/keys".to_string();
        reg.lock().unwrap().manifests.insert(k, m)
    };
    put(first);
    let e = key_list::refresh(&src, &dir, &cache).unwrap_err();
    assert!(e.contains("older"), "{e}");
    let index = reg.lock().unwrap().manifests["edge/edgeslot-index/latest"].clone();
    put(index);
    let e = key_list::refresh(&src, &dir, &cache).unwrap_err();
    assert!(e.contains("not an Edgeslot key list"), "{e}");
    let mut r = reg.lock().unwrap();
    r.manifests.remove("edge/edgeslot-index/keys");
    drop(r);
    let e = key_list::refresh(&src, &dir, &cache).unwrap_err();
    assert!(e.contains("no key list any more"), "{e}");
    assert_eq!(trusted(), vec![new.public()]);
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

fn big_pkg(dir: &Path, version: &str, shared: &[u8], signer: &Signer) -> PathBuf {
    let src = dir.join(format!("src-big-{version}"));
    fs::create_dir_all(&src).unwrap();
    fs::write(
        src.join("slot.toml"),
        format!("name = \"meter\"\nversion = \"{version}\"\nexec = \"run.sh\"\n"),
    )
    .unwrap();
    fs::write(
        src.join("run.sh"),
        format!("#!/bin/sh\n# {version}\nexec sleep 3600\n"),
    )
    .unwrap();
    fs::write(src.join("lib.bin"), shared).unwrap();
    let out = dir.join(format!("big-{version}.slot"));
    package::pack(&src, &[], &out, Some(signer)).unwrap();
    out
}

#[test]
fn registry_downloads_resume_and_fetch_only_changed_chunks() {
    let d = scratch("delta");
    let (signer, trust) = keys(&d);
    let reg = Arc::new(Mutex::new(Registry::default()));
    let base = serve(reg.clone());
    let ns = format!("oci+{base}/edge");
    let (store, src) = (Store::parse(&ns).unwrap(), Source::parse(&ns).unwrap());
    let mut x: u32 = 7;
    let shared: Vec<u8> = (0..3_000_000)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        })
        .collect();
    repo::add_to(
        &store,
        &[&big_pkg(&d, "1.0.0", &shared, &signer)],
        "stable",
        &signer,
    )
    .unwrap();
    let cache = d.join("cache");
    let get = |v: &str| {
        let idx = fetch::read_index(&src, &trust, Some(&cache)).unwrap();
        let e = idx
            .resolve("meter", Some(v), "stable", &package::runnable_arches())
            .unwrap()
            .clone();
        (fetch::fetch(&src, &e, &cache, &trust), e)
    };

    // Cut after 1 MB: the partial file is kept, the next call resumes.
    reg.lock().unwrap().cut = Some(1 << 20);
    let (r, _) = get("1.0.0");
    let err = r.unwrap_err();
    assert!(err.contains("resumed next time"), "{err}");
    let before = reg.lock().unwrap().served;
    let (r, e1) = get("1.0.0");
    let f1 = r.unwrap();
    assert!(f1.resumed && !f1.delta, "{f1:?}");
    assert_eq!(f1.transferred, e1.size - (1 << 20));
    // Plus the index's two small layers.
    let sent = reg.lock().unwrap().served - before;
    assert!(
        sent >= f1.transferred && sent < f1.transferred + 4096,
        "{sent}"
    );

    // The next version: its chunk list is the artifact's second layer.
    repo::add_to(
        &store,
        &[&big_pkg(&d, "1.1.0", &shared, &signer)],
        "stable",
        &signer,
    )
    .unwrap();
    let before = reg.lock().unwrap().served;
    let (r, e2) = get("1.1.0");
    let f2 = r.unwrap();
    assert!(f2.delta, "{f2:?}");
    let blob_bytes = reg.lock().unwrap().served - before;
    assert!(blob_bytes * 10 < e2.size, "{blob_bytes} of {}", e2.size);
    install::install(&f2.path, &d.join("slots"), &trust).unwrap();
    // `edgeslot pull` still reads the two-layer artifact.
    let e = Client::new(Reference::parse(&format!("{base}/edge/meter:stable")).unwrap())
        .resolve()
        .unwrap();
    assert_eq!(e.version, "1.1.0");
}

#[test]
fn pull_resumes_and_fetches_only_changed_chunks() {
    let d = scratch("pull-delta");
    let (signer, trust) = keys(&d);
    let reg = Arc::new(Mutex::new(Registry::default()));
    let base = serve(reg.clone());
    let mut x: u32 = 11;
    let shared: Vec<u8> = (0..3_000_000)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        })
        .collect();
    let at = |tag: &str| Reference::parse(&format!("{base}/edge/meter:{tag}")).unwrap();
    let v1 = big_pkg(&d, "1.0.0", &shared, &signer);
    Client::new(at("1.0.0")).push(&v1).unwrap();
    let cache = d.join("cache");

    // Cut after 1 MB: the `.part` stays, the next pull resumes it.
    reg.lock().unwrap().cut = Some(1 << 20);
    let err = Client::new(at("1.0.0")).pull(&cache, &trust).unwrap_err();
    assert!(err.contains("resumed next time"), "{err}");
    let (e1, f1) = Client::new(at("1.0.0")).pull(&cache, &trust).unwrap();
    assert!(f1.resumed && !f1.delta, "{f1:?}");
    assert_eq!(f1.transferred, e1.size - (1 << 20));
    assert_eq!(fs::read(&f1.path).unwrap(), fs::read(&v1).unwrap());

    // The next version: only the changed chunks cross the network.
    let v2 = big_pkg(&d, "1.1.0", &shared, &signer);
    Client::new(at("1.1.0")).push(&v2).unwrap();
    let before = reg.lock().unwrap().served;
    let (e2, f2) = Client::new(at("1.1.0")).pull(&cache, &trust).unwrap();
    let blob_bytes = reg.lock().unwrap().served - before;
    assert!(f2.delta, "{f2:?}");
    assert!(blob_bytes * 10 < e2.size, "{blob_bytes} of {}", e2.size);
    assert_eq!(fs::read(&f2.path).unwrap(), fs::read(&v2).unwrap());
    let i = install::install(&f2.path, &d.join("slots"), &trust).unwrap();
    assert_eq!(i.version, "1.1.0");
}

/// An image (one layer holding /usr/bin/app) put straight into the
/// registry: `edge/app:1`.
fn put_image(reg: &Arc<Mutex<Registry>>, dir: &Path) {
    let root = dir.join("layer");
    fs::create_dir_all(root.join("usr/bin")).unwrap();
    fs::write(root.join("usr/bin/app"), "#!/bin/sh\n").unwrap();
    let tar = dir.join("layer.tar");
    assert!(std::process::Command::new("tar")
        .arg("-cf")
        .arg(&tar)
        .arg("-C")
        .arg(&root)
        .arg("usr")
        .status()
        .unwrap()
        .success());
    let layer = fs::read(&tar).unwrap();
    let config =
        br#"{"architecture":"amd64","os":"linux","config":{"Cmd":["/usr/bin/app"]}}"#.to_vec();
    let man = format!(
        r#"{{"schemaVersion":2,"mediaType":"application/vnd.oci.image.manifest.v1+json","config":{{"mediaType":"application/vnd.oci.image.config.v1+json","digest":"{}","size":{}}},"layers":[{{"mediaType":"application/vnd.oci.image.layer.v1.tar","digest":"{}","size":{}}}]}}"#,
        digest(&config),
        config.len(),
        digest(&layer),
        layer.len()
    )
    .into_bytes();
    let index = format!(
        r#"{{"schemaVersion":2,"mediaType":"application/vnd.oci.image.index.v1+json","manifests":[{{"mediaType":"application/vnd.oci.image.manifest.v1+json","digest":"{}","size":{},"platform":{{"architecture":"amd64","os":"linux"}}}}]}}"#,
        digest(&man),
        man.len()
    )
    .into_bytes();
    let mut g = reg.lock().unwrap();
    g.blobs.insert(digest(&config), config);
    g.blobs.insert(digest(&layer), layer);
    g.manifests
        .insert(format!("edge/app/{}", digest(&man)), man);
    g.manifests.insert("edge/app/1".into(), index);
}

#[test]
fn image_pulls_wait_out_429_and_reuse_cached_blobs() {
    let d = scratch("img-cache");
    let reg = Arc::new(Mutex::new(Registry::default()));
    let base = serve(reg.clone());
    put_image(&reg, &d);
    let src = format!("{base}/edge/app:1");
    let want = vec!["x86_64".to_string()];
    // Busy: the first requests are 429; the import waits and gets on.
    reg.lock().unwrap().busy = 3;
    let w = d.join("w1");
    fs::create_dir_all(&w).unwrap();
    let imgs = edgeslot_tool::import::load(&src, &w, &want).unwrap();
    assert!(imgs[0].root.join("usr/bin/app").is_file());
    assert_eq!(reg.lock().unwrap().busy, 0);
    // A registry that stays busy is an error naming the limit.
    reg.lock().unwrap().busy = 100;
    let w = d.join("w2");
    fs::create_dir_all(&w).unwrap();
    let e = edgeslot_tool::import::load(&src, &w, &want).err().unwrap();
    assert!(
        e.contains("429") && e.contains("EDGESLOT_REGISTRY_AUTH"),
        "{e}"
    );
    reg.lock().unwrap().busy = 0;
    // With a cache, a second import asks only for the tag.
    let cache = d.join("cache");
    std::env::set_var("EDGESLOT_BLOB_CACHE", &cache);
    for (i, gets) in [(3, 2), (4, 0)] {
        let before = reg.lock().unwrap().blob_gets;
        let w = d.join(format!("w{i}"));
        fs::create_dir_all(&w).unwrap();
        let imgs = edgeslot_tool::import::load(&src, &w, &want).unwrap();
        assert!(imgs[0].root.join("usr/bin/app").is_file());
        assert_eq!(reg.lock().unwrap().blob_gets - before, gets, "import {i}");
    }
    // Pruning: entries the import used stay, the least
    // recently used go first.
    let blobs = cache.join("blobs/sha256");
    let ago = |s: u64| std::time::SystemTime::now() - std::time::Duration::from_secs(s);
    let age_all = |t| {
        for e in fs::read_dir(&blobs).unwrap().flatten() {
            let f = fs::File::options().write(true).open(e.path()).unwrap();
            f.set_modified(t).unwrap();
        }
    };
    age_all(ago(2 * 86400));
    let used: u64 = fs::read_dir(&blobs)
        .unwrap()
        .flatten()
        .map(|e| e.metadata().unwrap().len())
        .sum();
    let stale = blobs.join("f".repeat(64));
    fs::write(&stale, vec![0u8; 4096]).unwrap();
    fs::File::options()
        .write(true)
        .open(&stale)
        .unwrap()
        .set_modified(ago(3600))
        .unwrap();
    let w = d.join("w5");
    fs::create_dir_all(&w).unwrap();
    edgeslot_tool::import::load(&src, &w, &want).unwrap();
    let kept: Vec<_> = fs::read_dir(&blobs)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    let (n, b) = edgeslot_tool::import::prune_cache(&cache, Some(used), None).unwrap();
    assert_eq!((n, b), (1, 4096));
    assert!(!stale.exists());
    assert!(kept.iter().filter(|p| **p != stale).all(|p| p.exists()));
    // Nothing unused for a minute: an age limit keeps everything.
    let (n, _) =
        edgeslot_tool::import::prune_cache(&cache, None, Some(std::time::Duration::from_secs(60)))
            .unwrap();
    assert_eq!(n, 0);
    // EDGESLOT_BLOB_CACHE_MAX_MB prunes after an import.
    std::env::set_var("EDGESLOT_BLOB_CACHE_MAX_MB", "0");
    let w = d.join("w6");
    fs::create_dir_all(&w).unwrap();
    edgeslot_tool::import::load(&src, &w, &want).unwrap();
    std::env::remove_var("EDGESLOT_BLOB_CACHE_MAX_MB");
    assert_eq!(fs::read_dir(&blobs).unwrap().count(), 0);
    std::env::remove_var("EDGESLOT_BLOB_CACHE");
}
