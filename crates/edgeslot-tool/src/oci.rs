//! `.slot` packages in OCI registries (Docker Hub, GHCR, Harbor, zot,
//! `registry:2`), as single-layer OCI artifacts:
//!
//! ```text
//! manifest  application/vnd.oci.image.manifest.v1+json
//!   artifactType  application/vnd.edgeslot.slot.v1
//!   config        application/vnd.oci.empty.v1+json ("{}")
//!   layers[0]     application/vnd.edgeslot.slot.v1.tar (the .slot file as is)
//!   annotations   io.edgeslot.name / .version / .arches
//! ```
//!
//! The registry's digests protect the transfer; trust still comes from the
//! package's own signature, checked after the download as for repositories.
//! Authentication: the registry's bearer-token flow, anonymous or with
//! `EDGESLOT_REGISTRY_AUTH=user:password` (or `user:token`).

use std::fs;
use std::io;
use std::path::Path;

use edgeslotd::package;
use edgeslotd::sha256;
use edgeslotd::sign::Trust;
use serde_json::{json, Value};

use crate::fetch::{self, Fetched};
use crate::http::{self, Reply, Url};
use crate::index::Entry;

pub const ARTIFACT_TYPE: &str = "application/vnd.edgeslot.slot.v1";
/// A repository index kept in a registry: two layers, the
/// index text and its signature, switched in one manifest write.
pub const INDEX_TYPE: &str = "application/vnd.edgeslot.index.v1";
/// A repository's key list, stored the same way.
pub const KEYS_TYPE: &str = "application/vnd.edgeslot.keys.v1";

/// A signed text kept as an artifact: its text layer, then the signature.
struct SignedText {
    what: &'static str,
    artifact: &'static str,
    text: &'static str,
    sig: &'static str,
    /// Largest text or signature read.
    limit: usize,
}
const INDEX_ARTIFACT: SignedText = SignedText {
    what: "index",
    artifact: INDEX_TYPE,
    text: "application/vnd.edgeslot.index.v1.text",
    sig: "application/vnd.edgeslot.index.v1.sig",
    limit: 16 << 20,
};
const KEYS_ARTIFACT: SignedText = SignedText {
    what: "key list",
    artifact: KEYS_TYPE,
    text: "application/vnd.edgeslot.keys.v1.text",
    sig: "application/vnd.edgeslot.keys.v1.sig",
    limit: 1 << 20,
};
/// The registry repository (under the namespace) holding the index.
pub const INDEX_REPO: &str = "edgeslot-index";
/// The key list's tag in [`INDEX_REPO`]. Not a registry repository of its
/// own: registries answer "denied" rather than "not found" for one that
/// does not exist or is private, which an agent could not tell from a
/// list it is not shown. Who can read the index can read this tag.
pub const KEYS_TAG: &str = "keys";
pub const LAYER_TYPE: &str = "application/vnd.edgeslot.slot.v1.tar";
/// Second layer of a package artifact: its chunk list (crate::delta), for
/// delta downloads. Not trusted: the assembled file is checked by hash.
pub const CHUNKS_TYPE: &str = "application/vnd.edgeslot.chunks.v1";
/// Largest chunk list read (about 16 k chunks).
const MAX_CHUNKS_LIST: usize = 2 << 20;
const MANIFEST_TYPE: &str = "application/vnd.oci.image.manifest.v1+json";
const EMPTY_TYPE: &str = "application/vnd.oci.empty.v1+json";
const EMPTY: &[u8] = b"{}";

/// `[http://|https://]host[:port]/repo/path[:tag|@sha256:…]`; without a
/// scheme the registry is https (plain http only when written out).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub registry: Url,
    pub repo: String,
    /// A tag, or `sha256:<hex>` for a digest reference.
    pub tag: String,
}

impl Reference {
    pub fn parse(s: &str) -> Result<Reference, String> {
        let full = if s.contains("://") {
            s.to_string()
        } else {
            format!(
                "https://{}",
                s.trim_start_matches("oci:").trim_start_matches("//")
            )
        };
        let u = Url::parse(&full)?;
        let path = u.path.trim_start_matches('/');
        let (repo, tag) = if let Some((r, d)) = path.split_once('@') {
            (r, d.to_string())
        } else {
            match path.rsplit_once(':') {
                Some((r, t)) if !t.contains('/') => (r, t.to_string()),
                _ => (path, "latest".to_string()),
            }
        };
        let repo_ok = !repo.is_empty()
            && repo.split('/').all(|c| {
                !c.is_empty()
                    && c.bytes().all(|b| {
                        b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b)
                    })
            });
        let tag_ok = !tag.is_empty()
            && tag.len() <= 128
            && tag
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-:".contains(&b));
        if !repo_ok || !tag_ok {
            return Err(format!(
                "{s}: not a registry reference (host/repository:tag)"
            ));
        }
        Ok(Reference {
            registry: Url {
                path: "/".into(),
                ..u
            },
            repo: repo.to_string(),
            tag,
        })
    }
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Percent-encodes a query value.
fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// `key="value"` pairs of a WWW-Authenticate challenge.
fn challenge(h: &str) -> Option<(String, Vec<(String, String)>)> {
    let (scheme, rest) = h.trim().split_once(' ')?;
    let mut params = Vec::new();
    let mut rest = rest.trim();
    while !rest.is_empty() {
        let (k, v) = rest.split_once('=')?;
        let v = v.trim_start();
        let (val, tail) = if let Some(q) = v.strip_prefix('"') {
            let end = q.find('"')?;
            (&q[..end], &q[end + 1..])
        } else {
            let end = v.find(',').unwrap_or(v.len());
            (&v[..end], &v[end..])
        };
        params.push((k.trim().to_ascii_lowercase(), val.to_string()));
        rest = tail.trim_start_matches([',', ' ']);
    }
    Some((scheme.to_ascii_lowercase(), params))
}

/// Retries of a request the registry answers 429 or 503.
const BUSY_RETRIES: u32 = 4;
/// The longest wait for one retry, whatever Retry-After says.
const BUSY_WAIT_MAX: u64 = 60;

pub struct Client {
    pub r: Reference,
    auth: Option<String>,
    basic: Option<String>,
}

impl Client {
    pub fn new(r: Reference) -> Client {
        let basic = std::env::var("EDGESLOT_REGISTRY_AUTH")
            .ok()
            .filter(|s| s.contains(':'))
            .map(|s| base64(s.as_bytes()));
        Client {
            r,
            auth: None,
            basic,
        }
    }

    fn url(&self, path: &str) -> Result<Url, String> {
        self.r.registry.join(path)
    }

    /// One request; on 401, gets a token as the challenge says and retries once.
    /// Sends a request; logs in on 401 (once) and waits out 429/503.
    fn send(
        &mut self,
        method: &str,
        url: &Url,
        headers: &[(String, String)],
        body: Option<&[u8]>,
        sink: &mut dyn io::Write,
    ) -> Result<Reply, String> {
        let (mut logins, mut busy) = (0, 0);
        loop {
            let mut h = headers.to_vec();
            if let Some(a) = &self.auth {
                h.push(("Authorization".into(), a.clone()));
            }
            let r = http::request(method, url, &h, body, sink)
                .map_err(|e| format!("{}: {e}", url.to_url_string()))?;
            match r.status {
                401 if logins == 0 => {
                    logins += 1;
                    let wa = r.header("www-authenticate").unwrap_or("").to_string();
                    self.authenticate(&wa)?;
                }
                // Rate limit (Docker Hub's anonymous pulls) or a busy
                // registry: wait as it asks, else 2, 4, 8, 16 s.
                429 | 503 if busy < BUSY_RETRIES => {
                    let wait = r
                        .header("retry-after")
                        .and_then(|v| v.trim().parse::<u64>().ok())
                        .unwrap_or(2 << busy)
                        .min(BUSY_WAIT_MAX);
                    busy += 1;
                    eprintln!(
                        "edgeslot: {}: http {}, retry {busy}/{BUSY_RETRIES} in {wait} s",
                        url.to_url_string(),
                        r.status
                    );
                    std::thread::sleep(std::time::Duration::from_secs(wait));
                }
                429 => {
                    return Err(format!(
                        "{}: http 429 after {BUSY_RETRIES} retries: the registry's pull limit \
                         (Docker Hub: log in with EDGESLOT_REGISTRY_AUTH=user:token, use a mirror, or wait)",
                        url.to_url_string()
                    ))
                }
                _ => return Ok(r),
            }
        }
    }

    fn authenticate(&mut self, wa: &str) -> Result<(), String> {
        let (scheme, params) =
            challenge(wa).ok_or(format!("registry asks for login with {wa:?}"))?;
        let get = |k: &str| params.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
        if scheme == "basic" {
            let b = self
                .basic
                .clone()
                .ok_or("registry needs a login: set EDGESLOT_REGISTRY_AUTH=user:password")?;
            self.auth = Some(format!("Basic {b}"));
            return Ok(());
        }
        let realm = get("realm").ok_or("token challenge without realm")?;
        let mut q = Vec::new();
        if let Some(s) = get("service") {
            q.push(format!("service={}", enc(s)));
        }
        if let Some(s) = get("scope") {
            q.push(format!("scope={}", enc(s)));
        }
        let mut token_url = Url::parse(realm)?;
        if !q.is_empty() {
            token_url.path = format!(
                "{}{}{}",
                token_url.path,
                if token_url.path.contains('?') {
                    "&"
                } else {
                    "?"
                },
                q.join("&")
            );
        }
        let mut h = Vec::new();
        if let Some(b) = &self.basic {
            h.push(("Authorization".to_string(), format!("Basic {b}")));
        }
        let mut body = Vec::new();
        let r = http::request("GET", &token_url, &h, None, &mut body)
            .map_err(|e| format!("token: {e}"))?;
        if r.status != 200 {
            return Err(format!(
                "token request refused (http {}){}",
                r.status,
                if self.basic.is_none() {
                    "; set EDGESLOT_REGISTRY_AUTH=user:password"
                } else {
                    ""
                }
            ));
        }
        let v: Value = serde_json::from_slice(&body).map_err(|e| format!("token: {e}"))?;
        let t = v["token"]
            .as_str()
            .or(v["access_token"].as_str())
            .ok_or("token reply without a token")?;
        self.auth = Some(format!("Bearer {t}"));
        Ok(())
    }

    fn ensure_blob(&mut self, data: &[u8]) -> Result<String, String> {
        let digest = format!("sha256:{}", sha256::hex(&sha256::digest(data)));
        let repo = self.r.repo.clone();
        let head = self.url(&format!("/v2/{repo}/blobs/{digest}"))?;
        if self.send("HEAD", &head, &[], None, &mut io::sink())?.status == 200 {
            return Ok(digest);
        }
        let start = self.url(&format!("/v2/{repo}/blobs/uploads/"))?;
        let r = self.send("POST", &start, &[], None, &mut io::sink())?;
        if r.status != 202 {
            return Err(format!("blob upload refused (http {})", r.status));
        }
        let loc = r.header("location").ok_or("upload without Location")?;
        let mut put = self.r.registry.join(loc)?;
        put.path = format!(
            "{}{}digest={}",
            put.path,
            if put.path.contains('?') { "&" } else { "?" },
            enc(&digest)
        );
        let h = [(
            "Content-Type".to_string(),
            "application/octet-stream".to_string(),
        )];
        let r = self.send("PUT", &put, &h, Some(data), &mut io::sink())?;
        if r.status != 201 {
            return Err(format!("blob upload failed (http {})", r.status));
        }
        Ok(digest)
    }

    /// Pushes a signed package under this reference's tag; returns the
    /// manifest digest.
    pub fn push(&mut self, file: &Path) -> Result<String, String> {
        let p = package::inspect(file)?;
        if p.signature.is_none() {
            return Err(format!("{}: package is not signed", file.display()));
        }
        let data = fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let layer = self.ensure_blob(&data)?;
        let list =
            crate::delta::render(&crate::delta::chunks(&data[..]).map_err(|e| e.to_string())?);
        let chunks = self.ensure_blob(list.as_bytes())?;
        let config = self.ensure_blob(EMPTY)?;
        let title = file
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("package.slot");
        let manifest = json!({
            "schemaVersion": 2,
            "mediaType": MANIFEST_TYPE,
            "artifactType": ARTIFACT_TYPE,
            "config": {"mediaType": EMPTY_TYPE, "digest": config, "size": EMPTY.len()},
            "layers": [{
                "mediaType": LAYER_TYPE, "digest": layer, "size": data.len(),
                "annotations": {"org.opencontainers.image.title": title}
            }, {
                "mediaType": CHUNKS_TYPE, "digest": chunks, "size": list.len()
            }],
            "annotations": {
                "io.edgeslot.name": p.manifest.name,
                "io.edgeslot.version": p.manifest.version,
                "io.edgeslot.arches": p.arches.join(","),
            }
        });
        self.put_manifest(&self.r.tag.clone(), &manifest)
    }

    fn put_manifest(&mut self, tag: &str, manifest: &Value) -> Result<String, String> {
        let body = serde_json::to_vec(manifest).map_err(|e| e.to_string())?;
        self.put_manifest_bytes(tag, &body)
    }

    fn put_manifest_bytes(&mut self, tag: &str, body: &[u8]) -> Result<String, String> {
        let url = self.url(&format!("/v2/{}/manifests/{tag}", self.r.repo))?;
        let h = [("Content-Type".to_string(), MANIFEST_TYPE.to_string())];
        let r = self.send("PUT", &url, &h, Some(body), &mut io::sink())?;
        if r.status != 201 {
            return Err(format!("manifest push failed (http {})", r.status));
        }
        Ok(format!("sha256:{}", sha256::hex(&sha256::digest(body))))
    }

    /// Points tag `to` at the manifest `from` (a tag or digest) names.
    pub fn retag(&mut self, from: &str, to: &str) -> Result<(), String> {
        let url = self.url(&format!("/v2/{}/manifests/{from}", self.r.repo))?;
        let h = [("Accept".to_string(), MANIFEST_TYPE.to_string())];
        let mut body = Vec::new();
        let r = self.send("GET", &url, &h, None, &mut body)?;
        if r.status != 200 {
            return Err(format!(
                "{}:{from}: manifest not found (http {})",
                self.r.repo, r.status
            ));
        }
        self.put_manifest_bytes(to, &body).map(|_| ())
    }

    /// A small blob (at most `limit` bytes), checked against its digest.
    fn blob_bytes(&mut self, digest: &str, limit: usize) -> Result<Vec<u8>, String> {
        let hex = digest
            .strip_prefix("sha256:")
            .ok_or("blob digest is not sha256")?;
        let url = self.url(&format!("/v2/{}/blobs/{digest}", self.r.repo))?;
        let mut body = Vec::new();
        let r = self.send(
            "GET",
            &url,
            &[],
            None,
            &mut fetch::Limited(&mut body, limit),
        )?;
        if r.status != 200 {
            return Err(format!("blob {digest}: http {}", r.status));
        }
        if sha256::hex(&sha256::digest(&body)) != hex {
            return Err(format!("blob {digest}: content does not match its digest"));
        }
        Ok(body)
    }

    /// Stores a repository index and its signature under this reference's
    /// tag (one manifest write: readers see the old or the new pair).
    pub fn push_index(&mut self, text: &str, sig: &str) -> Result<(), String> {
        self.push_signed(&INDEX_ARTIFACT, text, sig)
    }

    /// The index and signature under this reference's tag; None when the
    /// registry has none yet.
    pub fn read_index(&mut self) -> Result<Option<(String, String)>, String> {
        self.read_signed(&INDEX_ARTIFACT)
    }

    /// As [`Client::push_index`], for a key list ([`crate::keys`]).
    pub fn push_keys(&mut self, text: &str, sig: &str) -> Result<(), String> {
        self.push_signed(&KEYS_ARTIFACT, text, sig)
    }

    /// As [`Client::read_index`], for a key list.
    pub fn read_keys(&mut self) -> Result<Option<(String, String)>, String> {
        self.read_signed(&KEYS_ARTIFACT)
    }

    fn push_signed(&mut self, kind: &SignedText, text: &str, sig: &str) -> Result<(), String> {
        let a = self.ensure_blob(text.as_bytes())?;
        let b = self.ensure_blob(sig.as_bytes())?;
        let config = self.ensure_blob(EMPTY)?;
        let manifest = json!({
            "schemaVersion": 2,
            "mediaType": MANIFEST_TYPE,
            "artifactType": kind.artifact,
            "config": {"mediaType": EMPTY_TYPE, "digest": config, "size": EMPTY.len()},
            "layers": [
                {"mediaType": kind.text, "digest": a, "size": text.len()},
                {"mediaType": kind.sig, "digest": b, "size": sig.len()},
            ],
        });
        self.put_manifest(&self.r.tag.clone(), &manifest)
            .map(|_| ())
    }

    fn read_signed(&mut self, kind: &SignedText) -> Result<Option<(String, String)>, String> {
        let url = self.url(&format!("/v2/{}/manifests/{}", self.r.repo, self.r.tag))?;
        let h = [("Accept".to_string(), MANIFEST_TYPE.to_string())];
        let mut body = Vec::new();
        let r = self.send(
            "GET",
            &url,
            &h,
            None,
            &mut fetch::Limited(&mut body, 1 << 20),
        )?;
        if r.status == 404 {
            return Ok(None);
        }
        let at = format!("{}:{}", self.r.repo, self.r.tag);
        if r.status != 200 {
            return Err(format!("{at}: http {}", r.status));
        }
        let what = kind.what;
        let m: Value = serde_json::from_slice(&body).map_err(|e| format!("{at}: {e}"))?;
        let layers = m["layers"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let ([a, b], true) = (layers, m["artifactType"].as_str() == Some(kind.artifact)) else {
            return Err(format!("{at}: not an Edgeslot {what}"));
        };
        let mut text = |l: &Value, layer: &str| -> Result<String, String> {
            if l["mediaType"].as_str() != Some(layer) {
                return Err(format!("{at}: unexpected layer in the {what} manifest"));
            }
            let d = l["digest"].as_str().unwrap_or("").to_string();
            String::from_utf8(self.blob_bytes(&d, kind.limit)?)
                .map_err(|_| format!("{at}: {what}: not text"))
        };
        Ok(Some((text(a, kind.text)?, text(b, kind.sig)?)))
    }

    /// GETs the blob with SHA-256 `sha` into `sink`, from byte `from` on
    /// when given (no digest check: the caller checks against its own
    /// record). The status says whether the range was honoured, as
    /// [`http::get`].
    pub fn blob_get(
        &mut self,
        sha: &str,
        from: Option<u64>,
        sink: &mut dyn io::Write,
    ) -> Result<http::Response, String> {
        let url = self.url(&format!("/v2/{}/blobs/sha256:{sha}", self.r.repo))?;
        let r = self.send("GET", &url, &http::from_header(from), None, sink)?;
        http::check_get(&r, from, &format!("{} blob sha256:{sha}", self.r.repo))
            .map_err(|e| e.to_string())
    }

    /// Bytes `start..end` of blob `sha` (only a 206 reply for that range).
    pub fn blob_range(
        &mut self,
        sha: &str,
        start: u64,
        end: u64,
        sink: &mut dyn io::Write,
    ) -> io::Result<u64> {
        let url = self
            .url(&format!("/v2/{}/blobs/sha256:{sha}", self.r.repo))
            .map_err(io::Error::other)?;
        let what = format!("{} blob", self.r.repo);
        http::get_range_with(&what, start, end, sink, &mut |h, w| {
            self.send("GET", &url, h, None, w).map_err(io::Error::other)
        })
    }

    /// The chunk list stored with the package under this reference's tag,
    /// or None for a package pushed without one.
    pub fn chunk_list(&mut self) -> Result<Option<Vec<u8>>, String> {
        let url = self.url(&format!("/v2/{}/manifests/{}", self.r.repo, self.r.tag))?;
        let h = [("Accept".to_string(), MANIFEST_TYPE.to_string())];
        let mut body = Vec::new();
        let r = self.send(
            "GET",
            &url,
            &h,
            None,
            &mut fetch::Limited(&mut body, 64 << 10),
        )?;
        if r.status != 200 {
            return Err(format!("{}:{}: http {}", self.r.repo, self.r.tag, r.status));
        }
        let m: Value = serde_json::from_slice(&body).map_err(|e| format!("manifest: {e}"))?;
        let Some(d) = m["layers"]
            .as_array()
            .and_then(|ls| {
                ls.iter()
                    .find(|l| l["mediaType"].as_str() == Some(CHUNKS_TYPE))
            })
            .and_then(|l| l["digest"].as_str())
        else {
            return Ok(None);
        };
        self.blob_bytes(d, MAX_CHUNKS_LIST).map(Some)
    }

    /// Any manifest or image index under `reference` (a tag or digest):
    /// its media type and bytes. Used by `edgeslot import` for images.
    pub fn manifest_any(&mut self, reference: &str) -> Result<(String, Vec<u8>), String> {
        let url = self.url(&format!("/v2/{}/manifests/{reference}", self.r.repo))?;
        let accept = [
            "application/vnd.oci.image.index.v1+json",
            "application/vnd.docker.distribution.manifest.list.v2+json",
            MANIFEST_TYPE,
            "application/vnd.docker.distribution.manifest.v2+json",
        ]
        .join(", ");
        let h = [("Accept".to_string(), accept)];
        let mut body = Vec::new();
        let r = self.send("GET", &url, &h, None, &mut body)?;
        if r.status != 200 {
            return Err(format!(
                "{}:{reference}: manifest not found (http {})",
                self.r.repo, r.status
            ));
        }
        if let Some(d) = reference.strip_prefix("sha256:") {
            if sha256::hex(&sha256::digest(&body)) != d {
                return Err("manifest does not match its digest".into());
            }
        }
        let v: Value = serde_json::from_slice(&body).map_err(|e| format!("manifest: {e}"))?;
        let kind = v["mediaType"]
            .as_str()
            .or(r.header("content-type"))
            .unwrap_or("")
            .to_string();
        Ok((kind, body))
    }

    /// Downloads blob `digest` (sha256:...) into `path`, checking the digest.
    pub fn blob_to(&mut self, digest: &str, path: &Path) -> Result<(), String> {
        let hex = digest
            .strip_prefix("sha256:")
            .ok_or("blob digest is not sha256")?;
        let url = self.url(&format!("/v2/{}/blobs/{digest}", self.r.repo))?;
        let mut f = fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let r = self.send("GET", &url, &[], None, &mut f)?;
        if r.status != 200 {
            return Err(format!("blob {digest}: http {}", r.status));
        }
        let (sha, _) = fetch::file_sha(path).map_err(|e| format!("{}: {e}", path.display()))?;
        if sha != hex {
            return Err(format!("blob {digest}: content does not match its digest"));
        }
        Ok(())
    }

    /// Reads the manifest and checks it is an Edgeslot package: returns
    /// the layer as an index-like entry (name, version, size, hash).
    pub fn resolve(&mut self) -> Result<Entry, String> {
        let url = self.url(&format!("/v2/{}/manifests/{}", self.r.repo, self.r.tag))?;
        let h = [("Accept".to_string(), MANIFEST_TYPE.to_string())];
        let mut body = Vec::new();
        let r = self.send("GET", &url, &h, None, &mut body)?;
        if r.status != 200 {
            return Err(format!(
                "{}:{}: manifest not found (http {})",
                self.r.repo, self.r.tag, r.status
            ));
        }
        if let Some(d) = self.r.tag.strip_prefix("sha256:") {
            if sha256::hex(&sha256::digest(&body)) != d {
                return Err("manifest does not match the digest asked for".into());
            }
        }
        let m: Value = serde_json::from_slice(&body).map_err(|e| format!("manifest: {e}"))?;
        let kind = m["artifactType"]
            .as_str()
            .or(m["config"]["mediaType"].as_str())
            .or(m["mediaType"].as_str())
            .unwrap_or("?");
        let layers = m["layers"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        // The package, optionally followed by its chunk list.
        let ok_layers = match layers {
            [l] => l["mediaType"].as_str() == Some(LAYER_TYPE),
            [l, c] => {
                l["mediaType"].as_str() == Some(LAYER_TYPE)
                    && c["mediaType"].as_str() == Some(CHUNKS_TYPE)
            }
            _ => false,
        };
        if kind != ARTIFACT_TYPE || !ok_layers {
            return Err(format!(
                "not an Edgeslot package ({kind}, {} layers)",
                layers.len()
            ));
        }
        let layer = &layers[0];
        let digest = layer["digest"].as_str().unwrap_or("");
        let sha = digest
            .strip_prefix("sha256:")
            .filter(|h| h.len() == 64)
            .ok_or("layer digest is not sha256")?;
        let a = &m["annotations"];
        Ok(Entry {
            name: a["io.edgeslot.name"].as_str().unwrap_or("").to_string(),
            version: a["io.edgeslot.version"].as_str().unwrap_or("").to_string(),
            channel: "oci".into(),
            arches: a["io.edgeslot.arches"]
                .as_str()
                .unwrap_or("")
                .split(',')
                .map(String::from)
                .collect(),
            size: layer["size"].as_u64().ok_or("layer without size")?,
            sha256: sha.to_string(),
            path: digest.to_string(),
        })
    }

    /// Downloads the package into `cache` and verifies it like a
    /// repository download (size and hash, then the package signature).
    pub fn pull(&mut self, cache: &Path, trust: &Trust) -> Result<(Entry, Fetched), String> {
        let e = self.resolve()?;
        // The same download as a repository's: delta from cached chunks
        // (the manifest's chunk layer), resume of a `.part`.
        let c = Client {
            r: self.r.clone(),
            auth: self.auth.clone(),
            basic: self.basic.clone(),
        };
        let f = fetch::fetch_oci(c, &e, cache, trust)?;
        Ok((e, f))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references() {
        let r = Reference::parse("http://127.0.0.1:5000/edge/meter:1.0.0").unwrap();
        assert_eq!(
            (r.registry.port, r.repo.as_str(), r.tag.as_str()),
            (5000, "edge/meter", "1.0.0")
        );
        assert!(!r.registry.https);
        let r = Reference::parse("ghcr.io/acme/meter").unwrap();
        assert!(r.registry.https && r.registry.host == "ghcr.io" && r.tag == "latest");
        let d = format!("registry.local/meter@sha256:{}", "a".repeat(64));
        assert!(Reference::parse(&d).unwrap().tag.starts_with("sha256:"));
        assert!(Reference::parse("host/Meter:1").is_err());
        assert!(Reference::parse("host/:1").is_err());
    }

    #[test]
    fn helpers() {
        assert_eq!(base64(b"user:pass"), "dXNlcjpwYXNz");
        assert_eq!(base64(b"ab"), "YWI=");
        assert_eq!(enc("repository:a/b:pull"), "repository%3Aa%2Fb%3Apull");
        let (s, p) = challenge(
            r#"Bearer realm="https://auth.example/token",service="reg",scope="repository:x:pull""#,
        )
        .unwrap();
        assert_eq!(s, "bearer");
        assert_eq!(p[0], ("realm".into(), "https://auth.example/token".into()));
        assert_eq!(p[2].1, "repository:x:pull");
    }
}
