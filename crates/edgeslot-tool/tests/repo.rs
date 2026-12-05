//! Repository end to end: packages made and signed here, served by a tiny
//! HTTP server in a thread (byte ranges, a connection cut on purpose,
//! content swapped behind the index), installed into a scratch root.
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;

use edgeslot_tool::fetch::{self, Source};
use edgeslot_tool::repo;
use edgeslotd::sign::{self, Signer, Trust};
use edgeslotd::{install, package};

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("es-tool-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

struct Keys {
    signer: Signer,
    key: PathBuf,
    trust_dir: PathBuf,
}

fn keys(dir: &Path, name: &str) -> Keys {
    let (key, public) = sign::keygen(&dir.join(name), "test").unwrap();
    let trust_dir = dir.join(format!("trust-{name}"));
    fs::create_dir_all(&trust_dir).unwrap();
    fs::copy(&public, trust_dir.join(format!("{name}.pub"))).unwrap();
    Keys {
        signer: Signer::load(&key).unwrap(),
        key,
        trust_dir,
    }
}

fn trust(k: &Keys) -> Trust {
    Trust::from_dir(&k.trust_dir).unwrap()
}

/// A signed package `name version` whose exec is a script (arch "any"),
/// padded so downloads are big enough to cut in the middle.
fn pkg(dir: &Path, name: &str, version: &str, signer: &Signer) -> PathBuf {
    let src = dir.join(format!("src-{name}-{version}"));
    fs::create_dir_all(&src).unwrap();
    fs::write(
        src.join("slot.toml"),
        format!("name = \"{name}\"\nversion = \"{version}\"\nexec = \"run.sh\"\n"),
    )
    .unwrap();
    fs::write(src.join("run.sh"), "#!/bin/sh\nexec sleep 3600\n").unwrap();
    fs::write(src.join("blob.bin"), vec![version.len() as u8; 200_000]).unwrap();
    let out = dir.join(format!("{name}-{version}.slot"));
    package::pack(&src, &[], &out, Some(signer)).unwrap();
    out
}

#[derive(Default)]
struct Served {
    /// (path, bytes) to cut once: send the headers and only that many bytes.
    cut_once: Option<(String, usize)>,
    ranges: usize,
    bytes: u64,
    /// Answer every request with the whole file (a server without ranges).
    no_ranges: bool,
}

/// A static file server for `root` on 127.0.0.1; returns the base URL.
fn serve(root: PathBuf, state: Arc<Mutex<Served>>) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/repo/", l.local_addr().unwrap());
    thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut first = String::new();
            r.read_line(&mut first).unwrap();
            let mut range: Option<(usize, Option<usize>)> = None;
            loop {
                let mut h = String::new();
                r.read_line(&mut h).unwrap();
                if h.trim().is_empty() {
                    break;
                }
                if let Some(v) = h.to_ascii_lowercase().strip_prefix("range: bytes=") {
                    let (a, b) = v.trim().split_once('-').unwrap();
                    range = Some((a.parse().unwrap(), b.parse().ok()));
                }
            }
            let path = first.split(' ').nth(1).unwrap_or("/").to_string();
            let file = root.join(path.trim_start_matches("/repo/"));
            let Ok(data) = fs::read(&file) else {
                let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
                continue;
            };
            let mut st = state.lock().unwrap();
            let (status, body) = match range {
                Some((n, last)) if n < data.len() && !st.no_ranges => {
                    st.ranges += 1;
                    let end = last.map_or(data.len(), |l| (l + 1).min(data.len()));
                    (
                        format!(
                            "206 Partial Content\r\nContent-Range: bytes {n}-{}/{}",
                            end - 1,
                            data.len()
                        ),
                        &data[n..end],
                    )
                }
                _ => ("200 OK".to_string(), &data[..]),
            };
            let _ = write!(
                s,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n",
                body.len()
            );
            let send = match st.cut_once.take() {
                Some((p, n)) if p == path => n.min(body.len()),
                other => {
                    st.cut_once = other;
                    body.len()
                }
            };
            st.bytes += send as u64;
            drop(st);
            let _ = s.write_all(&body[..send]);
        }
    });
    url
}

fn install_from(
    src: &Source,
    name: &str,
    k: &Keys,
    cache: &Path,
    root: &Path,
) -> Result<install::Installed, String> {
    let t = trust(k);
    let idx = fetch::read_index(src, &t, Some(cache))?;
    let e = idx.resolve(name, None, "stable", &package::runnable_arches())?;
    let f = fetch::fetch(src, e, cache, &t)?;
    install::install(&f.path, root, &t)
}

#[test]
fn add_list_install_over_http_and_upgrade() {
    let d = scratch("http");
    let k = keys(&d, "rel");
    let repo_dir = d.join("repo");
    repo::add(
        &repo_dir,
        &[&pkg(&d, "meter", "1.0.0", &k.signer)],
        "stable",
        &k.signer,
    )
    .unwrap();
    let url = serve(repo_dir.clone(), Arc::default());
    let src = Source::parse(&url).unwrap();
    let (cache, root) = (d.join("cache"), d.join("slots"));
    let i = install_from(&src, "meter", &k, &cache, &root).unwrap();
    assert_eq!((i.name.as_str(), i.version.as_str()), ("meter", "1.0.0"));
    assert_eq!(
        fs::read_link(root.join("meter/current")).unwrap(),
        Path::new("1.0.0")
    );

    repo::add(
        &repo_dir,
        &[&pkg(&d, "meter", "1.1.0", &k.signer)],
        "stable",
        &k.signer,
    )
    .unwrap();
    let i = install_from(&src, "meter", &k, &cache, &root).unwrap();
    assert_eq!(
        (i.version.as_str(), i.previous.as_deref()),
        ("1.1.0", Some("1.0.0"))
    );
    let idx = fetch::read_index(&src, &trust(&k), None).unwrap();
    assert_eq!((idx.serial, idx.entries.len()), (2, 2));
}

#[test]
fn interrupted_download_resumes_with_a_range() {
    let d = scratch("resume");
    let k = keys(&d, "rel");
    let repo_dir = d.join("repo");
    let p = pkg(&d, "meter", "1.0.0", &k.signer);
    let size = fs::metadata(&p).unwrap().len();
    repo::add(&repo_dir, &[&p], "stable", &k.signer).unwrap();
    let state = Arc::new(Mutex::new(Served {
        cut_once: Some(("/repo/pkgs/meter-1.0.0.slot".into(), 100_000)),
        ..Default::default()
    }));
    let src = Source::parse(&serve(repo_dir, state.clone())).unwrap();
    let cache = d.join("cache");
    let t = trust(&k);
    let idx = fetch::read_index(&src, &t, Some(&cache)).unwrap();
    let e = idx
        .resolve("meter", None, "stable", &["any"])
        .unwrap()
        .clone();
    let err = fetch::fetch(&src, &e, &cache, &t).unwrap_err();
    assert!(err.contains("kept and resumed"), "{err}");
    let f = fetch::fetch(&src, &e, &cache, &t).unwrap();
    assert!(f.resumed);
    assert_eq!(f.transferred, size - 100_000);
    assert_eq!(state.lock().unwrap().ranges, 1);
    // Third time: from the cache, nothing transferred.
    assert_eq!(fetch::fetch(&src, &e, &cache, &t).unwrap().transferred, 0);
}

#[test]
fn swapped_package_is_refused_and_not_cached() {
    let d = scratch("swap");
    let k = keys(&d, "rel");
    let repo_dir = d.join("repo");
    repo::add(
        &repo_dir,
        &[&pkg(&d, "meter", "1.0.0", &k.signer)],
        "stable",
        &k.signer,
    )
    .unwrap();
    // Same name and version, other content, behind the signed index.
    let other = pkg(&scratch("swap-other"), "meter", "1.0.0", &k.signer);
    let mut data = fs::read(&other).unwrap();
    data[600] ^= 1;
    fs::write(repo_dir.join("pkgs/meter-1.0.0.slot"), data).unwrap();
    let src = Source::parse(&serve(repo_dir, Arc::default())).unwrap();
    let cache = d.join("cache");
    let err = install_from(&src, "meter", &k, &cache, &d.join("slots")).unwrap_err();
    assert!(err.contains("does not match the index"), "{err}");
    assert!(fs::read_dir(&cache).unwrap().all(|e| !e
        .unwrap()
        .file_name()
        .to_string_lossy()
        .ends_with(".slot")));
}

#[test]
fn bad_or_replayed_indexes_are_refused() {
    let d = scratch("index");
    let k = keys(&d, "rel");
    let other = keys(&d, "other");
    let repo_dir = d.join("repo");
    repo::add(
        &repo_dir,
        &[&pkg(&d, "meter", "1.0.0", &k.signer)],
        "stable",
        &k.signer,
    )
    .unwrap();
    let old = (
        fs::read(repo_dir.join("index")).unwrap(),
        fs::read(repo_dir.join("index.sig")).unwrap(),
    );
    let src = Source::Dir(repo_dir.clone());
    let cache = d.join("cache");

    // Untrusted signer.
    assert!(fetch::read_index(&src, &trust(&other), None)
        .unwrap_err()
        .contains("not valid"));
    // Edited index.
    let text = String::from_utf8(old.0.clone()).unwrap();
    fs::write(repo_dir.join("index"), text.replace("serial 1", "serial 9")).unwrap();
    assert!(fetch::read_index(&src, &trust(&k), None).is_err());
    fs::write(repo_dir.join("index"), &old.0).unwrap();

    // Seen serial 2, then the old serial 1 is served again: refused.
    repo::add(
        &repo_dir,
        &[&pkg(&d, "meter", "1.1.0", &k.signer)],
        "stable",
        &k.signer,
    )
    .unwrap();
    assert_eq!(
        fetch::read_index(&src, &trust(&k), Some(&cache))
            .unwrap()
            .serial,
        2
    );
    fs::write(repo_dir.join("index"), &old.0).unwrap();
    fs::write(repo_dir.join("index.sig"), &old.1).unwrap();
    let err = fetch::read_index(&src, &trust(&k), Some(&cache)).unwrap_err();
    assert!(err.contains("older than 2"), "{err}");

    // The maintainer refuses to build on an index it did not sign.
    assert!(repo::add(
        &repo_dir,
        &[&pkg(&d, "meter", "1.2.0", &other.signer)],
        "stable",
        &other.signer
    )
    .is_err());
}

#[test]
fn published_versions_never_change_and_unsigned_packages_stay_out() {
    let d = scratch("immutable");
    let k = keys(&d, "rel");
    let repo_dir = d.join("repo");
    repo::add(
        &repo_dir,
        &[&pkg(&d, "meter", "1.0.0", &k.signer)],
        "stable",
        &k.signer,
    )
    .unwrap();
    // A valid, signed package with the same name and version but other content.
    let src2 = d.join("src-meter-1.0.0");
    fs::write(src2.join("run.sh"), "#!/bin/sh\nexec sleep 1\n").unwrap();
    let again = d.join("meter-1.0.0-other.slot");
    package::pack(&src2, &[], &again, Some(&k.signer)).unwrap();
    let err = repo::add(&repo_dir, &[&again], "stable", &k.signer).unwrap_err();
    assert!(err.contains("other content"), "{err}");
    // The same file again only (re)sets the channel.
    let same = d.join("meter-1.0.0.slot");
    repo::add(&repo_dir, &[&same], "canary", &k.signer).unwrap();

    let src = d.join("src-unsigned");
    fs::create_dir_all(&src).unwrap();
    fs::write(
        src.join("slot.toml"),
        "name = \"x\"\nversion = \"1\"\nexec = \"run.sh\"\n",
    )
    .unwrap();
    fs::write(src.join("run.sh"), "#!/bin/sh\n").unwrap();
    let unsigned = d.join("x-1.slot");
    package::pack(&src, &[], &unsigned, None).unwrap();
    assert!(repo::add(&repo_dir, &[&unsigned], "stable", &k.signer)
        .unwrap_err()
        .contains("not signed"));
}

#[test]
fn package_signed_by_an_untrusted_key_is_refused_even_if_listed() {
    let d = scratch("pkgkey");
    let k = keys(&d, "rel");
    let rogue = keys(&d, "rogue");
    let repo_dir = d.join("repo");
    // The index is signed by the trusted key, the package by another one.
    repo::add(
        &repo_dir,
        &[&pkg(&d, "meter", "1.0.0", &rogue.signer)],
        "stable",
        &k.signer,
    )
    .unwrap();
    let err = install_from(
        &Source::Dir(repo_dir),
        "meter",
        &k,
        &d.join("cache"),
        &d.join("slots"),
    )
    .unwrap_err();
    assert!(err.contains("meter 1.0.0"), "{err}");
}

#[test]
fn canary_versions_reach_stable_only_when_promoted() {
    let d = scratch("channel");
    let k = keys(&d, "rel");
    let repo_dir = d.join("repo");
    repo::add(
        &repo_dir,
        &[&pkg(&d, "meter", "1.0.0", &k.signer)],
        "stable",
        &k.signer,
    )
    .unwrap();
    repo::add(
        &repo_dir,
        &[&pkg(&d, "meter", "1.1.0", &k.signer)],
        "canary",
        &k.signer,
    )
    .unwrap();
    let src = Source::Dir(repo_dir.clone());
    let idx = fetch::read_index(&src, &trust(&k), None).unwrap();
    assert_eq!(
        idx.resolve("meter", None, "stable", &["any"])
            .unwrap()
            .version,
        "1.0.0"
    );
    assert_eq!(
        idx.resolve("meter", None, "canary", &["any"])
            .unwrap()
            .version,
        "1.1.0"
    );
    repo::promote(&repo_dir, "meter", "1.1.0", "stable", &k.signer).unwrap();
    let idx = fetch::read_index(&src, &trust(&k), None).unwrap();
    assert_eq!(
        idx.resolve("meter", None, "stable", &["any"])
            .unwrap()
            .version,
        "1.1.0"
    );
}

#[test]
fn command_line_round_trip() {
    let d = scratch("cli");
    let k = keys(&d, "rel");
    let p = pkg(&d, "meter", "2.0.0", &k.signer);
    let repo_dir = d.join("repo");
    let bin = env!("CARGO_BIN_EXE_edgeslot");
    let run = |args: &[&str]| {
        let o = Command::new(bin).args(args).output().unwrap();
        (
            o.status.success(),
            String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr),
        )
    };
    let (ok, out) = run(&[
        "repo",
        "add",
        repo_dir.to_str().unwrap(),
        p.to_str().unwrap(),
        "--sign",
        k.key.to_str().unwrap(),
    ]);
    assert!(ok, "{out}");
    let url = serve(repo_dir, Arc::default());
    let t = k.trust_dir.to_str().unwrap();
    let (ok, out) = run(&["list", "--repo", &url, "--trust", t]);
    assert!(ok && out.contains("meter 2.0.0 stable any"), "{out}");
    let (cache, root) = (d.join("cache"), d.join("slots"));
    let (ok, out) = run(&[
        "install",
        "meter",
        "--repo",
        &url,
        "--trust",
        t,
        "--cache",
        cache.to_str().unwrap(),
        "--root",
        root.to_str().unwrap(),
    ]);
    assert!(ok && out.contains("meter 2.0.0 installed"), "{out}");
    let (ok, out) = run(&[
        "install",
        "nope",
        "--repo",
        &url,
        "--trust",
        t,
        "--cache",
        cache.to_str().unwrap(),
    ]);
    assert!(!ok && out.contains("not in the repository"), "{out}");
    let (ok, out) = run(&["list", "--repo", "https://example.invalid/", "--trust", t]);
    assert!(!ok && out.contains("curl"), "{out}"); // https goes through curl (D-071)
    let mut buf = String::new();
    fs::File::open(root.join("meter/current/slot.toml"))
        .unwrap()
        .read_to_string(&mut buf)
        .unwrap();
    assert!(buf.contains("2.0.0"));
}

/// A package whose large file is the same in every version (an imported
/// program's libraries, say); only slot.toml and a small file change.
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
fn a_new_version_downloads_only_its_changed_chunks() {
    let d = scratch("delta");
    let k = keys(&d, "rel");
    let repo_dir = d.join("repo");
    let mut x: u32 = 7;
    let shared: Vec<u8> = (0..3_000_000)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        })
        .collect();
    let v1 = big_pkg(&d, "1.0.0", &shared, &k.signer);
    repo::add(&repo_dir, &[&v1], "stable", &k.signer).unwrap();
    assert!(repo_dir.join("pkgs/meter-1.0.0.slot.chunks").exists());
    let state: Arc<Mutex<Served>> = Arc::default();
    let src = Source::parse(&serve(repo_dir.clone(), Arc::clone(&state))).unwrap();
    let t = trust(&k);
    let cache = d.join("cache");
    let get = |v: &str| {
        let idx = fetch::read_index(&src, &t, Some(&cache)).unwrap();
        let e = idx
            .resolve("meter", Some(v), "stable", &package::runnable_arches())
            .unwrap()
            .clone();
        (fetch::fetch(&src, &e, &cache, &t).unwrap(), e)
    };
    let (f1, e1) = get("1.0.0");
    assert!(!f1.delta && f1.transferred == e1.size);
    assert!(cache.join(format!("{}.chunks", e1.sha256)).exists());

    repo::add(
        &repo_dir,
        &[&big_pkg(&d, "1.1.0", &shared, &k.signer)],
        "stable",
        &k.signer,
    )
    .unwrap();
    let (f2, e2) = get("1.1.0");
    assert!(f2.delta, "{f2:?}");
    assert!(
        f2.transferred * 10 < e2.size,
        "{} of {}",
        f2.transferred,
        e2.size
    );
    install::install(&f2.path, &d.join("slots"), &t).unwrap();

    // A server that ignores ranges: the whole file, still verified.
    state.lock().unwrap().no_ranges = true;
    repo::add(
        &repo_dir,
        &[&big_pkg(&d, "1.2.0", &shared, &k.signer)],
        "stable",
        &k.signer,
    )
    .unwrap();
    let (f3, e3) = get("1.2.0");
    assert!(!f3.delta && f3.transferred == e3.size, "{f3:?}");
}

/// A package whose binary is a bare ELF header for `machine`
/// (0x3E x86_64, 183 aarch64, 40 armv7).
fn arch_pkg(dir: &Path, tag: &str, machines: &[u16], signer: &Signer) -> PathBuf {
    let src = dir.join(format!("src-{tag}"));
    fs::create_dir_all(&src).unwrap();
    fs::write(
        src.join("slot.toml"),
        "name = \"meter\"\nversion = \"2.0.0\"\nexec = \"meter\"\n",
    )
    .unwrap();
    let mut bins = Vec::new();
    for m in machines {
        let mut h = vec![0u8; 128];
        h[..4].copy_from_slice(b"\x7fELF");
        h[4] = if *m == 40 { 1 } else { 2 };
        h[5] = 1;
        h[6] = 1;
        h[16] = 2;
        h[18..20].copy_from_slice(&m.to_le_bytes());
        h[100] = tag.len() as u8; // different content per tag
        let b = src.join(format!("bin-{m}"));
        fs::write(&b, h).unwrap();
        bins.push(b);
    }
    let out = dir.join(format!("{tag}.slot"));
    package::pack(&src, &bins, &out, Some(signer)).unwrap();
    out
}

#[test]
fn a_version_split_by_architecture_serves_each_machine_its_own() {
    let d = scratch("split");
    let k = keys(&d, "rel");
    let repo_dir = d.join("repo");
    let x86 = arch_pkg(&d, "x", &[0x3E], &k.signer);
    let arm = arch_pkg(&d, "arm", &[183, 40], &k.signer);
    repo::add(&repo_dir, &[&x86, &arm], "canary", &k.signer).unwrap();
    let index = fs::read_to_string(repo_dir.join("index")).unwrap();
    assert!(index.starts_with("edgeslot-index 2\n"), "{index}");
    assert!(repo_dir.join("pkgs/meter-2.0.0.slot").exists());
    assert!(repo_dir
        .join("pkgs/meter-2.0.0-aarch64+armv7.slot")
        .exists());
    assert!(repo_dir
        .join("pkgs/meter-2.0.0-aarch64+armv7.slot.chunks")
        .exists());

    let src = Source::Dir(repo_dir.clone());
    let t = trust(&k);
    let idx = fetch::read_index(&src, &t, None).unwrap();
    let e = idx
        .resolve("meter", None, "canary", &["armv7", "any"])
        .unwrap();
    assert_eq!(e.arches, ["aarch64", "armv7"]);
    let e = idx
        .resolve("meter", None, "canary", &["x86_64", "i686", "any"])
        .unwrap();
    assert_eq!(e.arches, ["x86_64"]);
    let f = fetch::fetch(&src, e, &d.join("cache"), &t).unwrap();
    assert_eq!(package::inspect(&f.path).unwrap().arches, ["x86_64"]);

    // The same file again changes nothing; other content for an
    // architecture already listed is refused.
    repo::add(&repo_dir, &[&x86], "canary", &k.signer).unwrap();
    let other = arch_pkg(&d, "other", &[183], &k.signer);
    let err = repo::add(&repo_dir, &[&other], "canary", &k.signer).unwrap_err();
    assert!(err.contains("other content"), "{err}");
    // Promotion moves every package of the version.
    repo::promote(&repo_dir, "meter", "2.0.0", "stable", &k.signer).unwrap();
    let idx = fetch::read_index(&src, &t, None).unwrap();
    assert_eq!(idx.entries.len(), 2);
    assert!(idx.entries.iter().all(|e| e.channel == "stable"));
}
