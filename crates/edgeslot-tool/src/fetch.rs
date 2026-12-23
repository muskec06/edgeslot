//! Reading a repository (over HTTP or from a folder) and downloading
//! packages into a cache, verified before anyone uses them.
//!
//! Cache layout (`--cache`, default /var/cache/edgeslot):
//!
//! ```text
//! <sha256>.slot          verified package (the file name is its hash)
//! <sha256>.chunks        its chunk list (delta downloads, crate::delta)
//! <sha256>.part          interrupted download, resumed with a byte range
//! repos/<id>/serial      highest index serial seen for that repository
//! ```

use std::fs;
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};

use edgeslotd::sha256;
use edgeslotd::sign::{self, Trust};

use crate::http::{self, Url};
use crate::index::{self, Entry, Index};

pub const DEFAULT_CACHE: &str = "/var/cache/edgeslot";

/// Where a repository lives.
#[derive(Debug, Clone)]
pub enum Source {
    Http(Url),
    Dir(PathBuf),
    /// A registry namespace (`oci://host/ns`, `oci+http://host:port/ns`):
    /// the index at `<ns>/edgeslot-index:latest`, the key list at its tag
    /// `keys`, packages in `<ns>/<name>`.
    Oci(crate::oci::Reference),
}

/// `oci://host/ns` (https) or `oci+http://host:port/ns` (plain http) as a
/// reference to the namespace (its tag is unused).
pub fn oci_namespace(s: &str) -> Option<Result<crate::oci::Reference, String>> {
    let full = if let Some(rest) = s.strip_prefix("oci+http://") {
        format!("http://{rest}")
    } else {
        format!("https://{}", s.strip_prefix("oci://")?)
    };
    Some(crate::oci::Reference::parse(full.trim_end_matches('/')))
}

/// A client for `<ns>/<repo>:<tag>`.
pub fn oci_client(ns: &crate::oci::Reference, repo: &str, tag: &str) -> crate::oci::Client {
    crate::oci::Client::new(crate::oci::Reference {
        registry: ns.registry.clone(),
        repo: format!("{}/{repo}", ns.repo),
        tag: tag.to_string(),
    })
}

impl Source {
    /// `http://host/path/` or a local folder (`file:///srv/repo` or a path).
    pub fn parse(s: &str) -> Result<Source, String> {
        if let Some(r) = oci_namespace(s) {
            return Ok(Source::Oci(r?));
        }
        if let Some(p) = s.strip_prefix("file://") {
            return Ok(Source::Dir(PathBuf::from(p)));
        }
        if s.contains("://") {
            let mut u = Url::parse(s)?;
            if !u.path.ends_with('/') {
                u.path.push('/');
            }
            return Ok(Source::Http(u));
        }
        Ok(Source::Dir(PathBuf::from(s)))
    }

    /// A stable id for the cache: the hash of the location.
    pub fn id(&self) -> String {
        let loc = match self {
            Source::Http(u) => format!("http://{}:{}{}", u.host, u.port, u.path),
            Source::Dir(p) => format!("file://{}", p.display()),
            Source::Oci(r) => format!("oci://{}:{}/{}", r.registry.host, r.registry.port, r.repo),
        };
        sha256::hex(&sha256::digest(loc.as_bytes()))[..16].to_string()
    }

    fn read_small(&self, rel: &str) -> Result<String, String> {
        let bytes = match self {
            Source::Dir(d) => {
                fs::read(d.join(rel)).map_err(|e| format!("{}: {e}", d.join(rel).display()))?
            }
            Source::Oci(_) => unreachable!("read_index reads OCI indexes itself"),
            Source::Http(u) => {
                let url = u.join(rel)?;
                let mut out = Vec::new();
                http::get(&url, None, &mut LimitedWriter(&mut out, 16 << 20))
                    .map_err(|e| format!("{}{}: {e}", u.host, url.path))?;
                out
            }
        };
        String::from_utf8(bytes).map_err(|_| format!("{rel}: not text"))
    }
}

/// Collects at most `.1` bytes; more is an error.
pub struct Limited<'a>(pub &'a mut Vec<u8>, pub usize);
use Limited as LimitedWriter;

impl Write for Limited<'_> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        if self.0.len() + b.len() > self.1 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "index too large",
            ));
        }
        self.0.extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Reads the index, checks its signature against `trust` and refuses an
/// index older than one already seen from this repository (recorded in
/// the cache when `cache` is given).
pub fn read_index(src: &Source, trust: &Trust, cache: Option<&Path>) -> Result<Index, String> {
    let (text, sig) = match src {
        Source::Oci(ns) => oci_client(ns, crate::oci::INDEX_REPO, "latest")
            .read_index()?
            .ok_or(format!(
                "{}: no Edgeslot index in this registry namespace",
                ns.repo
            ))?,
        _ => (
            src.read_small(index::INDEX)?,
            src.read_small(index::SIGNATURE)?,
        ),
    };
    sign::verify_index(&text, &sig, trust)?;
    let idx = Index::parse(&text)?;
    if let Some(c) = cache {
        let dir = c.join("repos").join(src.id());
        let file = dir.join("serial");
        let seen: u64 = fs::read_to_string(&file)
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0);
        if idx.serial < seen {
            return Err(format!(
                "repository index serial {} is older than {seen} seen before (replayed or stale mirror)",
                idx.serial
            ));
        }
        if idx.serial > seen {
            fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            write_atomic(&file, format!("{}\n", idx.serial).as_bytes())?;
        }
    }
    Ok(idx)
}

/// Replaces a file whole; on return it survives a power cut, name and all.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    let r = fs::File::create(&tmp)
        .and_then(|mut f| f.write_all(data).and_then(|()| f.sync_all()))
        .and_then(|()| fs::rename(&tmp, path));
    if r.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    r.map_err(|e| format!("{}: {e}", path.display()))?;
    edgeslotd::install::sync_dir(path.parent().unwrap_or(Path::new("")))
}

pub fn file_sha(path: &Path) -> io::Result<(String, u64)> {
    let mut f = fs::File::open(path)?;
    let mut h = sha256::Sha256::default();
    let mut buf = vec![0u8; 64 * 1024];
    let mut n = 0;
    loop {
        let k = f.read(&mut buf)?;
        if k == 0 {
            return Ok((sha256::hex(&h.finish()), n));
        }
        h.update(&buf[..k]);
        n += k as u64;
    }
}

/// What a download did.
#[derive(Debug)]
pub struct Fetched {
    pub path: PathBuf,
    /// Bytes transferred by this call (0: it was in the cache).
    pub transferred: u64,
    pub resumed: bool,
    /// Assembled from cached chunks plus byte ranges.
    pub delta: bool,
}

/// Downloads `e` into `cache` (or reuses it), checks size and hash against
/// the index entry, then the package's own signature against `trust`.
pub fn fetch(src: &Source, e: &Entry, cache: &Path, trust: &Trust) -> Result<Fetched, String> {
    let dir = match src {
        Source::Dir(d) => Some(d.as_path()),
        _ => None,
    };
    fetch_via(dir, Remote::open(src, e), e, cache, trust, "the index")
}

/// [`fetch`] for one registry reference (`edgeslot pull`): `e` is what the
/// manifest named, the blob comes with the same delta and resume.
pub fn fetch_oci(
    c: crate::oci::Client,
    e: &Entry,
    cache: &Path,
    trust: &Trust,
) -> Result<Fetched, String> {
    let rm = Remote::Oci(c, e.sha256.clone());
    fetch_via(None, Some(rm), e, cache, trust, "the registry manifest")
}

/// From a local folder (`dir`) or over the network (`rm`); `what` names
/// where `e` came from in messages.
fn fetch_via(
    dir: Option<&Path>,
    mut rm: Option<Remote>,
    e: &Entry,
    cache: &Path,
    trust: &Trust,
    what: &str,
) -> Result<Fetched, String> {
    fs::create_dir_all(cache).map_err(|err| format!("{}: {err}", cache.display()))?;
    let done = cache.join(format!("{}.slot", e.sha256));
    let mut res = Fetched {
        path: done.clone(),
        transferred: 0,
        resumed: false,
        delta: false,
    };
    let ok = |p: &Path| file_sha(p).is_ok_and(|(h, n)| h == e.sha256 && n == e.size);
    let part = cache.join(format!("{}.part", e.sha256));
    if !ok(&done) && !ok(&part) {
        let have = fs::metadata(&part).map_or(0, |m| m.len());
        edgeslotd::install::check_space(cache, e.size.saturating_sub(have))?;
        match (dir, rm.as_mut()) {
            (Some(d), _) => {
                let from = d.join(&e.path);
                if let Err(err) = fs::copy(&from, &part) {
                    // Half a copy is of no use and may hold the last space.
                    let _ = fs::remove_file(&part);
                    return Err(format!("{}: {err}", from.display()));
                }
                res.transferred = e.size;
            }
            (None, Some(rm)) => {
                // A fresh download: try the delta first (an interrupted one resumes).
                if !part.exists() {
                    if let Some(n) = try_delta(rm, e, cache, &part) {
                        res.transferred = n;
                        res.delta = true;
                    }
                }
                if !res.delta {
                    let (n, resumed) = download(rm, e, &part)?;
                    res.transferred = n;
                    res.resumed = resumed;
                }
            }
            (None, None) => return Err("no source".into()),
        }
    }
    if let Err(err) = commit(&part, &done, e, trust, what) {
        let Some(rm) = rm.as_mut().filter(|_| res.delta) else {
            return Err(err);
        };
        // A wrong chunk list or a changed cache: download the whole file.
        let _ = fs::remove_file(&part);
        let _ = fs::remove_file(done.with_extension("chunks"));
        return fetch_whole(rm, e, cache, trust, what);
    }
    // Keep the chunk list of every cached package for the next delta.
    let list = done.with_extension("chunks");
    if !list.exists() {
        let _ = crate::delta::write_list_for(&done, &list);
    }
    Ok(res)
}

/// Where a package file is fetched from over the network: an http(s)
/// repository or a registry blob (the package's layer, `<name>/<tag>`).
enum Remote {
    Http(Url),
    Oci(crate::oci::Client, String),
}

impl Remote {
    fn open(src: &Source, e: &Entry) -> Option<Remote> {
        match src {
            Source::Dir(_) => None,
            Source::Http(u) => Some(Remote::Http(u.clone())),
            Source::Oci(ns) => {
                let (repo, tag) = e.path.split_once('/').unwrap_or((&e.name, "latest"));
                Some(Remote::Oci(oci_client(ns, repo, tag), e.sha256.clone()))
            }
        }
    }

    /// The whole file, or from byte `from` on (see [`http::get`]).
    fn get(
        &mut self,
        e: &Entry,
        from: Option<u64>,
        w: &mut dyn Write,
    ) -> Result<http::Response, String> {
        match self {
            Remote::Http(u) => {
                let url = u.join(&e.path)?;
                http::get(&url, from, w).map_err(|err| format!("{}{}: {err}", u.host, url.path))
            }
            Remote::Oci(c, sha) => c.blob_get(sha, from, w),
        }
    }

    fn range(&mut self, e: &Entry, start: u64, end: u64, w: &mut dyn Write) -> io::Result<u64> {
        match self {
            Remote::Http(u) => {
                http::get_range(&u.join(&e.path).map_err(io::Error::other)?, start, end, w)
            }
            Remote::Oci(c, sha) => c.blob_range(sha, start, end, w),
        }
    }

    /// The repository's chunk list for `e`, if it has one.
    fn chunk_list(&mut self, e: &Entry) -> Option<Vec<u8>> {
        match self {
            Remote::Http(u) => {
                let mut text = Vec::new();
                let url = u.join(&format!("{}.chunks", e.path)).ok()?;
                http::get(&url, None, &mut Limited(&mut text, 2 << 20)).ok()?;
                Some(text)
            }
            Remote::Oci(c, _) => c.chunk_list().ok().flatten(),
        }
    }
}

/// Downloads `e` into `part`, resuming what is there. (bytes, resumed)
fn download(rm: &mut Remote, e: &Entry, part: &Path) -> Result<(u64, bool), String> {
    let mut have = fs::metadata(part).map(|m| m.len()).unwrap_or(0);
    let mut f = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(part)
        .map_err(|err| format!("{}: {err}", part.display()))?;
    if have >= e.size {
        // Full length but wrong content: start over.
        f.set_len(0).map_err(|err| err.to_string())?;
        have = 0;
    }
    let from = (have > 0).then_some(have);
    let r = rm
        .get(e, from, &mut f)
        .map_err(|err| format!("{err} (the partial download is kept and resumed next time)"))?;
    if from.is_some() && r.status == 200 {
        // The server ignored the range: the body is the whole file.
        drop(f);
        let mut all = fs::File::open(part).map_err(|err| err.to_string())?;
        all.seek(io::SeekFrom::Start(have))
            .map_err(|err| err.to_string())?;
        let tmp = part.with_extension("whole");
        let mut out = fs::File::create(&tmp).map_err(|err| err.to_string())?;
        io::copy(&mut all, &mut out).map_err(|err| err.to_string())?;
        fs::rename(&tmp, part).map_err(|err| err.to_string())?;
        return Ok((r.written, false));
    }
    Ok((r.written, from.is_some() && r.status == 206))
}

/// [`fetch`] without the delta path (its fallback).
fn fetch_whole(
    rm: &mut Remote,
    e: &Entry,
    cache: &Path,
    trust: &Trust,
    what: &str,
) -> Result<Fetched, String> {
    let part = cache.join(format!("{}.part", e.sha256));
    let (n, _) = download(rm, e, &part)?;
    let done = cache.join(format!("{}.slot", e.sha256));
    commit(&part, &done, e, trust, what)?;
    let _ = crate::delta::write_list_for(&done, &done.with_extension("chunks"));
    Ok(Fetched {
        path: done,
        transferred: n,
        resumed: false,
        delta: false,
    })
}

/// Assembles `e` into `part` from cached chunks plus byte ranges, if the
/// repository has a chunk list and enough of it is cached. The bytes
/// fetched, or None (then the caller downloads the whole file).
fn try_delta(rm: &mut Remote, e: &Entry, cache: &Path, part: &Path) -> Option<u64> {
    let have = crate::delta::local_chunks(cache);
    if have.is_empty() {
        return None;
    }
    let text = rm.chunk_list(e)?;
    let list = crate::delta::parse(std::str::from_utf8(&text).ok()?, e.size).ok()?;
    let (pieces, _) = crate::delta::plan(&list, &have)?;
    let mut out = fs::File::create(part).ok()?;
    let res = crate::delta::assemble(&pieces, &mut out, &mut |s, end, w| rm.range(e, s, end, w));
    match res {
        Ok(n) => Some(n + text.len() as u64),
        Err(_) => {
            let _ = fs::remove_file(part);
            None
        }
    }
}

/// Moves a finished download (`part`) to its cache name (`done`) once its
/// size and hash are those `e` lists (`what` names the source of `e` in
/// messages), then checks the package itself: its name and version, and
/// its signature against `trust`. A file already at `done` is re-checked.
pub fn commit(
    part: &Path,
    done: &Path,
    e: &Entry,
    trust: &Trust,
    what: &str,
) -> Result<(), String> {
    let ok = |p: &Path| file_sha(p).is_ok_and(|(h, n)| h == e.sha256 && n == e.size);
    if !ok(done) {
        let (h, n) = file_sha(part).map_err(|err| format!("{}: {err}", part.display()))?;
        if n != e.size || h != e.sha256 {
            let _ = fs::remove_file(part);
            return Err(format!(
                "{} {}: downloaded file does not match {what} ({n} bytes, sha256 {h})",
                e.name, e.version
            ));
        }
        fs::rename(part, done).map_err(|err| err.to_string())?;
    }
    let p = edgeslotd::package::inspect(done)?;
    if (p.manifest.name.as_str(), p.manifest.version.as_str())
        != (e.name.as_str(), e.version.as_str())
    {
        return Err(format!(
            "{}: the package is {} {}, {what} says {} {}",
            done.display(),
            p.manifest.name,
            p.manifest.version,
            e.name,
            e.version
        ));
    }
    sign::verify(&p.sums, p.signature.as_deref(), trust)
        .map_err(|err| format!("{} {}: {err}", e.name, e.version))?;
    Ok(())
}
