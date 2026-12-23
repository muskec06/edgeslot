//! Package signatures (Ed25519).
//!
//! A signature covers a package's SHA256SUMS text, prefixed with a domain
//! string so it can never be confused with a signature over anything else.
//! It is stored as the package member `SIGNATURE`, one line per signer:
//! `ed25519 <public key hex> <signature hex>`.
//!
//! Key files are text: `edgeslot-secret-key-v1 <seed hex>` (mode 600) and
//! `edgeslot-public-key-v1 <public key hex> [comment]`. Trusted public keys
//! are the `*.pub` files of a folder (default /etc/edgeslot/trusted),
//! minus the keys listed in its `revoked` file (one public key hex per line):
//! a revoked key is never trusted again, whatever `.pub` file names it.
//!
//! A [`Signer`] can hold several keys: it then writes one signature line per
//! key (packages, indexes and key lists signed by the old and the new key
//! while a release key is handed over).
//!
//! The same keys sign package repository indexes (the `edgeslot` tool),
//! under their own domain string, so an index signature is never a valid
//! package signature and the other way round.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub use ed25519_compact::PublicKey;
use ed25519_compact::{KeyPair, Seed, Signature};

pub const SIGNATURE: &str = "SIGNATURE";
pub const DEFAULT_TRUST_DIR: &str = "/etc/edgeslot/trusted";
const DOMAIN: &[u8] = b"edgeslot .slot v1\n";
const INDEX_DOMAIN: &[u8] = b"edgeslot index v1\n";
const REQUEST_DOMAIN: &[u8] = b"edgeslot fleet request v1\n";
const TIME_DOMAIN: &[u8] = b"edgeslot fleet time v1\n";
const CONFIG_DOMAIN: &[u8] = b"edgeslot fleet config v1\n";
const EVENTS_DOMAIN: &[u8] = b"edgeslot fleet events v1\n";
const KEYS_DOMAIN: &[u8] = b"edgeslot keys v1\n";
/// File of a trust folder listing revoked public keys (hex, one per line).
pub const REVOKED_FILE: &str = "revoked";
const SECRET_TAG: &str = "edgeslot-secret-key-v1";
const PUBLIC_TAG: &str = "edgeslot-public-key-v1";

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

/// Short id of a public key for messages: its first 16 hex digits.
pub fn key_id(pk: &PublicKey) -> String {
    hex(&pk[..8])
}

fn message(sums: &str) -> Vec<u8> {
    message_in(DOMAIN, sums)
}

fn message_in(domain: &[u8], text: &str) -> Vec<u8> {
    let mut m = domain.to_vec();
    m.extend_from_slice(text.as_bytes());
    m
}

/// What a device signs for one fleet server request (docs/FLEET.md):
/// method, path, Unix time, a nonce (unique per request) and the body's
/// SHA-256, one per line.
pub fn request_text(method: &str, path: &str, time: u64, nonce: &str, body: &[u8]) -> String {
    let digest = crate::sha256::hex(&crate::sha256::digest(body));
    format!("{method}\n{path}\n{time}\n{nonce}\n{digest}")
}

/// Checks a fleet request signature (hex) by a public key (hex).
pub fn verify_request(
    public_hex: &str,
    signature_hex: &str,
    method: &str,
    path: &str,
    time: u64,
    nonce: &str,
    body: &[u8],
) -> bool {
    let (Some(pk), Some(sig)) = (unhex(public_hex), unhex(signature_hex)) else {
        return false;
    };
    let (Ok(pk), Ok(sig)) = (PublicKey::from_slice(&pk), Signature::from_slice(&sig)) else {
        return false;
    };
    let text = request_text(method, path, time, nonce, body);
    pk.verify(message_in(REQUEST_DOMAIN, &text), &sig).is_ok()
}

/// What a fleet server signs when it refuses a request for its time: the
/// device's id, the nonce of that request (so an old answer proves
/// nothing) and the server's Unix time, one per line.
pub fn time_text(device: &str, nonce: &str, time: u64) -> String {
    format!("{device}\n{nonce}\n{time}")
}

/// Checks a server's time ([`time_text`]) by its public key (hex).
pub fn verify_time(
    public_hex: &str,
    signature_hex: &str,
    device: &str,
    nonce: &str,
    time: u64,
) -> bool {
    let (Some(pk), Some(sig)) = (unhex(public_hex), unhex(signature_hex)) else {
        return false;
    };
    let (Ok(pk), Ok(sig)) = (PublicKey::from_slice(&pk), Signature::from_slice(&sig)) else {
        return false;
    };
    let text = time_text(device, nonce, time);
    pk.verify(message_in(TIME_DOMAIN, &text), &sig).is_ok()
}

/// What a fleet server signs for one configuration file it sends a
/// device (docs/FLEET.md): the set's id, plugin, file name, revision and
/// the content's SHA-256, one per line.
pub fn config_text(id: &str, plugin: &str, file: &str, rev: u64, content: &[u8]) -> String {
    let digest = crate::sha256::hex(&crate::sha256::digest(content));
    format!("{id}\n{plugin}\n{file}\n{rev}\n{digest}")
}

/// Checks a configuration signature (hex) by the server's public key (hex).
pub fn verify_config(
    public_hex: &str,
    signature_hex: &str,
    id: &str,
    plugin: &str,
    file: &str,
    rev: u64,
    content: &[u8],
) -> bool {
    let (Some(pk), Some(sig)) = (unhex(public_hex), unhex(signature_hex)) else {
        return false;
    };
    let (Ok(pk), Ok(sig)) = (PublicKey::from_slice(&pk), Signature::from_slice(&sig)) else {
        return false;
    };
    let text = config_text(id, plugin, file, rev, content);
    pk.verify(message_in(CONFIG_DOMAIN, &text), &sig).is_ok()
}

/// What a fleet server signs at the end of an event log export:
/// the number of event lines, the SHA-256 of the last one and
/// the export's Unix time, one per line.
pub fn events_text(count: u64, last: &str, time: u64) -> String {
    format!("{count}\n{last}\n{time}")
}

/// Checks an event export's signature (hex) by the server's public key (hex).
pub fn verify_events(
    public_hex: &str,
    signature_hex: &str,
    count: u64,
    last: &str,
    time: u64,
) -> bool {
    let (Some(pk), Some(sig)) = (unhex(public_hex), unhex(signature_hex)) else {
        return false;
    };
    let (Ok(pk), Ok(sig)) = (PublicKey::from_slice(&pk), Signature::from_slice(&sig)) else {
        return false;
    };
    pk.verify(
        message_in(EVENTS_DOMAIN, &events_text(count, last, time)),
        &sig,
    )
    .is_ok()
}

/// A secret key loaded from its file, or several (see [`Signer::with`]).
pub struct Signer {
    kp: KeyPair,
    /// Further keys that sign packages, indexes and key lists too.
    more: Vec<KeyPair>,
}

impl Signer {
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let seed = text
            .trim()
            .strip_prefix(SECRET_TAG)
            .map(str::trim)
            .and_then(unhex)
            .filter(|s| s.len() == Seed::BYTES)
            .ok_or(format!("{}: not an edgeslot secret key", path.display()))?;
        let seed = Seed::from_slice(&seed).map_err(|e| e.to_string())?;
        Ok(Self {
            kp: KeyPair::from_seed(seed),
            more: Vec::new(),
        })
    }

    /// Every key file in `paths`, the first one primary.
    pub fn load_all(paths: &[PathBuf]) -> Result<Self, String> {
        let (first, rest) = paths.split_first().ok_or("no key file")?;
        let mut s = Self::load(first)?;
        for p in rest {
            s = s.with(Self::load(p)?);
        }
        Ok(s)
    }

    /// Adds `other`'s keys: package, index and key-list signatures then
    /// carry one line per key. Requests, configurations and events stay
    /// signed by the first key only.
    pub fn with(mut self, other: Signer) -> Self {
        for kp in std::iter::once(other.kp).chain(other.more) {
            if kp.pk != self.kp.pk && !self.more.iter().any(|k| k.pk == kp.pk) {
                self.more.push(kp);
            }
        }
        self
    }

    /// Every public key, the first one primary.
    pub fn publics(&self) -> Vec<PublicKey> {
        std::iter::once(&self.kp)
            .chain(&self.more)
            .map(|k| k.pk)
            .collect()
    }

    fn lines(&self, msg: &[u8]) -> String {
        std::iter::once(&self.kp)
            .chain(&self.more)
            .map(|k| {
                let sig = k.sk.sign(msg, None);
                format!("ed25519 {} {}\n", hex(&k.pk[..]), hex(&sig[..]))
            })
            .collect()
    }

    /// A key from its 32-byte seed (simulated devices, load tests).
    pub fn from_seed(seed: [u8; 32]) -> Self {
        Self {
            kp: KeyPair::from_seed(Seed::new(seed)),
            more: Vec::new(),
        }
    }

    pub fn public(&self) -> PublicKey {
        self.kp.pk
    }

    /// The public key in hex, as a fleet server stores it.
    pub fn public_hex(&self) -> String {
        hex(&self.kp.pk[..])
    }

    /// The signature (hex) of one fleet server request.
    pub fn sign_request(
        &self,
        method: &str,
        path: &str,
        time: u64,
        nonce: &str,
        body: &[u8],
    ) -> String {
        let text = request_text(method, path, time, nonce, body);
        hex(&self.kp.sk.sign(message_in(REQUEST_DOMAIN, &text), None)[..])
    }

    /// The signature (hex) of the server's time ([`time_text`]).
    pub fn sign_time(&self, device: &str, nonce: &str, time: u64) -> String {
        let text = time_text(device, nonce, time);
        hex(&self.kp.sk.sign(message_in(TIME_DOMAIN, &text), None)[..])
    }

    /// The signature (hex) of one configuration file ([`config_text`]).
    pub fn sign_config(
        &self,
        id: &str,
        plugin: &str,
        file: &str,
        rev: u64,
        content: &[u8],
    ) -> String {
        let text = config_text(id, plugin, file, rev, content);
        hex(&self.kp.sk.sign(message_in(CONFIG_DOMAIN, &text), None)[..])
    }

    /// The signature (hex) of an event export's end ([`events_text`]).
    pub fn sign_events(&self, count: u64, last: &str, time: u64) -> String {
        let text = events_text(count, last, time);
        hex(&self.kp.sk.sign(message_in(EVENTS_DOMAIN, &text), None)[..])
    }

    /// The SIGNATURE lines (one per key) for a package with this SHA256SUMS text.
    pub fn sign(&self, sums: &str) -> String {
        self.lines(&message(sums))
    }

    /// The signature lines for a repository index with this text.
    pub fn sign_index(&self, text: &str) -> String {
        self.lines(&message_in(INDEX_DOMAIN, text))
    }

    /// The signature lines for a repository's key list (`keys`).
    pub fn sign_keys(&self, text: &str) -> String {
        self.lines(&message_in(KEYS_DOMAIN, text))
    }
}

/// Writes `<base>.key` (mode 600, never overwritten) and `<base>.pub`.
pub fn keygen(base: &Path, comment: &str) -> Result<(PathBuf, PathBuf), String> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut seed = [0u8; Seed::BYTES];
    fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut seed))
        .map_err(|e| format!("/dev/urandom: {e}"))?;
    let kp = KeyPair::from_seed(Seed::new(seed));
    let key = base.with_extension("key");
    let public = base.with_extension("pub");
    if fs::symlink_metadata(&key).is_ok() {
        return Err(format!("{}: File exists", key.display()));
    }
    let comment = comment.replace('\n', " ");
    // Whole or not at all, the key last: a half key left by a power cut
    // would be refused on every later start and never replaced.
    for (path, mode, text) in [
        (
            &public,
            0o666, // less the umask, as any new file
            format!("{PUBLIC_TAG} {} {comment}\n", hex(&kp.pk[..])),
        ),
        (&key, 0o600, format!("{SECRET_TAG} {}\n", hex(&seed))),
    ] {
        let mut tmp = path.clone().into_os_string();
        tmp.push(".tmp");
        let _ = fs::remove_file(&tmp);
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(&tmp)
            .and_then(|mut f| f.write_all(text.as_bytes()).and_then(|()| f.sync_all()))
            .and_then(|()| fs::rename(&tmp, path))
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    crate::install::sync_dir(key.parent().unwrap_or(Path::new("")))?;
    Ok((key, public))
}

/// A public key from its hex.
pub fn public_from_hex(s: &str) -> Option<PublicKey> {
    unhex(s).and_then(|b| PublicKey::from_slice(&b).ok())
}

/// A public key in hex.
pub fn public_hex(pk: &PublicKey) -> String {
    hex(&pk[..])
}

/// The text of a public key file.
pub fn public_file_text(pk: &PublicKey, comment: &str) -> String {
    format!(
        "{PUBLIC_TAG} {} {}\n",
        hex(&pk[..]),
        comment.replace('\n', " ")
    )
}

/// The keys revoked in a trust folder (its `revoked` file; none if absent).
/// A malformed line is an error: a revocation is never silently dropped.
pub fn revoked_in(dir: &Path) -> Result<Vec<PublicKey>, String> {
    let p = dir.join(REVOKED_FILE);
    let text = match fs::read_to_string(&p) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{}: {e}", p.display())),
    };
    text.lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
        .map(|l| public_from_hex(l).ok_or(format!("{}: bad key {l:?}", p.display())))
        .collect()
}

/// Parses one public key file.
pub fn load_public(path: &Path) -> Result<PublicKey, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut parts = text.split_whitespace();
    let ok = parts.next() == Some(PUBLIC_TAG);
    parts
        .next()
        .filter(|_| ok)
        .and_then(unhex)
        .and_then(|b| PublicKey::from_slice(&b).ok())
        .ok_or(format!("{}: not an edgeslot public key", path.display()))
}

/// Which signatures an unpack accepts.
pub enum Trust {
    /// A valid signature by one of these keys is required.
    Keys(Vec<PublicKey>),
    /// Signatures are not checked (explicit opt-out, e.g. development).
    AllowUnsigned,
}

impl Trust {
    /// Every `*.pub` in `dir` that its `revoked` file does not list; a
    /// malformed key file is an error, not skipped.
    pub fn from_dir(dir: &Path) -> Result<Self, String> {
        let revoked = revoked_in(dir)?;
        let mut keys = Vec::new();
        let entries =
            fs::read_dir(dir).map_err(|e| format!("trusted keys {}: {e}", dir.display()))?;
        for e in entries {
            let p = e.map_err(|e| e.to_string())?.path();
            if p.extension().is_some_and(|x| x == "pub") {
                let k = load_public(&p)?;
                if !revoked.contains(&k) && !keys.contains(&k) {
                    keys.push(k);
                }
            }
        }
        if keys.is_empty() {
            return Err(format!("no trusted keys (*.pub) in {}", dir.display()));
        }
        Ok(Trust::Keys(keys))
    }
}

/// One parsed SIGNATURE line.
pub struct Line {
    pub key: PublicKey,
    pub valid: bool,
}

/// Parses SIGNATURE text and checks every line against `sums`.
pub fn check_lines(sums: &str, text: &str) -> Result<Vec<Line>, String> {
    check_lines_in(&message(sums), text)
}

fn check_lines_in(msg: &[u8], text: &str) -> Result<Vec<Line>, String> {
    let mut out = Vec::new();
    for l in text.lines() {
        let f: Vec<&str> = l.split(' ').collect();
        let [alg, pk, sig] = f[..] else {
            return Err(format!("bad {SIGNATURE} line: {l:?}"));
        };
        if alg != "ed25519" {
            return Err(format!("{SIGNATURE}: unknown algorithm {alg:?}"));
        }
        let key = unhex(pk)
            .and_then(|b| PublicKey::from_slice(&b).ok())
            .ok_or(format!("{SIGNATURE}: bad public key"))?;
        let sig = unhex(sig)
            .and_then(|b| Signature::from_slice(&b).ok())
            .ok_or(format!("{SIGNATURE}: bad signature encoding"))?;
        out.push(Line {
            valid: key.verify(msg, &sig).is_ok(),
            key,
        });
    }
    if out.is_empty() {
        return Err(format!("{SIGNATURE} is empty"));
    }
    Ok(out)
}

/// Verifies a package's signature against `trust`; returns who signed it
/// (key id), or a note that nothing was checked.
pub fn verify(sums: &str, signature: Option<&str>, trust: &Trust) -> Result<String, String> {
    let keys = match trust {
        Trust::AllowUnsigned => return Ok("not checked (unsigned allowed)".into()),
        Trust::Keys(k) => k,
    };
    let text = signature.ok_or("package is not signed")?;
    let lines = check_lines(sums, text)?;
    lines
        .iter()
        .find(|l| l.valid && keys.contains(&l.key))
        .map(|l| key_id(&l.key))
        .ok_or_else(|| {
            let seen: Vec<String> = lines
                .iter()
                .map(|l| {
                    format!(
                        "{}{}",
                        key_id(&l.key),
                        if l.valid { "" } else { " (invalid)" }
                    )
                })
                .collect();
            format!(
                "no valid signature by a trusted key (signed by: {})",
                seen.join(", ")
            )
        })
}

/// Verifies a repository key list's signature (`keys.sig`) against `trust`;
/// returns every trusted key that signed it.
pub fn verify_keys(text: &str, signature: &str, trust: &Trust) -> Result<Vec<PublicKey>, String> {
    let Trust::Keys(keys) = trust else {
        return Err("a key list needs trusted keys".into());
    };
    let lines = check_lines_in(&message_in(KEYS_DOMAIN, text), signature)?;
    let by: Vec<PublicKey> = lines
        .iter()
        .filter(|l| l.valid && keys.contains(&l.key))
        .map(|l| l.key)
        .collect();
    if by.is_empty() {
        return Err("key list signature is not valid for any trusted key".into());
    }
    Ok(by)
}

/// Verifies a repository index signature (`index.sig`) against `trust`;
/// returns the signer's key id. Unsigned indexes are refused even with
/// [`Trust::AllowUnsigned`]: the index is what makes plain HTTP safe.
pub fn verify_index(text: &str, signature: &str, trust: &Trust) -> Result<String, String> {
    let Trust::Keys(keys) = trust else {
        return Err("a repository index needs trusted keys".into());
    };
    let lines = check_lines_in(&message_in(INDEX_DOMAIN, text), signature)?;
    lines
        .iter()
        .find(|l| l.valid && keys.contains(&l.key))
        .map(|l| key_id(&l.key))
        .ok_or_else(|| "index signature is not valid for any trusted key".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("edgeslot-sign-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn sign_and_verify() {
        let d = tmp("sv");
        let (key, public) = keygen(&d.join("dev"), "dev key").unwrap();
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&key).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert!(keygen(&d.join("dev"), "again").is_err(), "overwrote a key");
        // What a power cut left of an earlier try is no obstacle.
        fs::write(d.join("cut.key.tmp"), "edgeslot-sec").unwrap();
        let (cut, _) = keygen(&d.join("cut"), "").unwrap();
        assert!(Signer::load(&cut).is_ok());
        assert_eq!(
            fs::metadata(&cut).unwrap().permissions().mode() & 0o777,
            0o600
        );
        fs::remove_file(&cut).unwrap();
        fs::remove_file(d.join("cut.pub")).unwrap();
        assert!(!d.join("cut.key.tmp").exists() && !d.join("cut.pub.tmp").exists());
        let s = Signer::load(&key).unwrap();
        assert_eq!(load_public(&public).unwrap(), s.public());
        let sums = "abc  slot.toml\n";
        let sig = s.sign(sums);
        let trust = Trust::from_dir(&d).unwrap();
        assert_eq!(
            verify(sums, Some(&sig), &trust).unwrap(),
            key_id(&s.public())
        );
        // Other content, unsigned, untrusted signer, garbage.
        assert!(verify("abd  slot.toml\n", Some(&sig), &trust).is_err());
        assert!(verify(sums, None, &trust).is_err());
        fs::create_dir_all(d.join("other")).unwrap();
        let (k2, _) = keygen(&d.join("other").join("x"), "").unwrap();
        let other = Signer::load(&k2).unwrap().sign(sums);
        let e = verify(sums, Some(&other), &trust).unwrap_err();
        assert!(e.contains("trusted"), "{e}");
        // Two signers: one trusted is enough.
        assert!(verify(sums, Some(&format!("{other}{sig}")), &trust).is_ok());
        assert!(verify(sums, Some("ed25519 zz zz\n"), &trust).is_err());
        assert!(verify(sums, Some(""), &trust).is_err());
        assert!(verify(sums, None, &Trust::AllowUnsigned).is_ok());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn several_keys_sign_and_a_revoked_key_is_never_trusted() {
        let d = tmp("multi");
        let (old_k, old_p) = keygen(&d.join("old"), "old").unwrap();
        let (new_k, new_p) = keygen(&d.join("new"), "new").unwrap();
        let both = Signer::load_all(&[old_k.clone(), new_k.clone()]).unwrap();
        assert_eq!(both.publics().len(), 2);
        let sums = "abc  slot.toml\n";
        let sig = both.sign(sums);
        assert_eq!(sig.lines().count(), 2);
        let t = tmp("multi-trust");
        fs::copy(&old_p, t.join("release.pub")).unwrap();
        assert!(verify(sums, Some(&sig), &Trust::from_dir(&t).unwrap()).is_ok());
        fs::copy(&new_p, t.join("next.pub")).unwrap();
        // Revoke the old key: its own signature no longer counts, the
        // double one still does, and its .pub file is ignored.
        let old = load_public(&old_p).unwrap();
        fs::write(
            t.join(REVOKED_FILE),
            format!("# handed over\n{}\n", public_hex(&old)),
        )
        .unwrap();
        let trust = Trust::from_dir(&t).unwrap();
        let only_old = Signer::load(&old_k).unwrap().sign(sums);
        let e = verify(sums, Some(&only_old), &trust).unwrap_err();
        assert!(e.contains("trusted"), "{e}");
        assert!(verify(sums, Some(&sig), &trust).is_ok());
        // Every key revoked: nothing is trusted (an error, not "allow all").
        let new = load_public(&new_p).unwrap();
        fs::write(
            t.join(REVOKED_FILE),
            format!("{}\n{}\n", public_hex(&old), public_hex(&new)),
        )
        .unwrap();
        assert!(Trust::from_dir(&t).is_err());
        fs::write(t.join(REVOKED_FILE), "zz\n").unwrap();
        assert!(
            Trust::from_dir(&t).is_err(),
            "a bad revocation line was skipped"
        );
        // Key lists have their own domain.
        let text = "edgeslot-keys 1\nserial 1\n";
        let ks = both.sign_keys(text);
        let tr = Trust::Keys(vec![new]);
        assert_eq!(verify_keys(text, &ks, &tr).unwrap().len(), 1);
        assert!(verify_keys(text, &both.sign_index(text), &tr).is_err());
        assert!(verify_index(text, &ks, &tr).is_err());
        let _ = fs::remove_dir_all(&d);
        let _ = fs::remove_dir_all(&t);
    }

    #[test]
    fn bad_key_files() {
        let d = tmp("bad");
        fs::write(d.join("a.pub"), "edgeslot-public-key-v1 1234\n").unwrap();
        assert!(Trust::from_dir(&d).is_err());
        fs::write(d.join("a.pub"), "ssh-ed25519 AAAA\n").unwrap();
        assert!(Trust::from_dir(&d).is_err());
        fs::remove_file(d.join("a.pub")).unwrap();
        assert!(Trust::from_dir(&d).is_err(), "empty trust dir accepted");
        fs::write(d.join("x.key"), "edgeslot-secret-key-v1 00\n").unwrap();
        assert!(Signer::load(&d.join("x.key")).is_err());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn index_and_package_signatures_are_not_interchangeable() {
        let dir = std::env::temp_dir().join(format!("es-sign-idx-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let (key, public) = keygen(&dir.join("k"), "t").unwrap();
        let signer = Signer::load(&key).unwrap();
        let trust = Trust::Keys(vec![load_public(&public).unwrap()]);
        let text = "edgeslot-index 1\nserial 1\n";
        let isig = signer.sign_index(text);
        assert!(verify_index(text, &isig, &trust).is_ok());
        assert!(verify_index("edgeslot-index 1\nserial 2\n", &isig, &trust).is_err());
        // A package signature over the same text is not an index signature,
        // and an index signature is not a package signature.
        assert!(verify_index(text, &signer.sign(text), &trust).is_err());
        assert!(verify(text, Some(&isig), &trust).is_err());
        assert!(verify_index(text, &isig, &Trust::AllowUnsigned).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_servers_time_is_signed_for_one_device_and_request() {
        let d = std::env::temp_dir().join(format!("es-sign-time-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let s = Signer::load(&keygen(&d.join("server"), "").unwrap().0).unwrap();
        let other = Signer::load(&keygen(&d.join("other"), "").unwrap().0).unwrap();
        let pk = s.public_hex();
        let sig = s.sign_time("d1", "nonce-1", 100);
        assert!(verify_time(&pk, &sig, "d1", "nonce-1", 100));
        assert!(!verify_time(&pk, &sig, "d2", "nonce-1", 100));
        assert!(!verify_time(&pk, &sig, "d1", "nonce-2", 100));
        assert!(!verify_time(&pk, &sig, "d1", "nonce-1", 101));
        assert!(!verify_time(
            &other.public_hex(),
            &sig,
            "d1",
            "nonce-1",
            100
        ));
        assert!(!verify_time(&pk, "", "d1", "nonce-1", 100));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn fleet_requests_are_signed_apart_from_packages() {
        let d = std::env::temp_dir().join(format!("es-sign-req-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let (key, _) = keygen(&d.join("dev"), "").unwrap();
        let s = Signer::load(&key).unwrap();
        let pk = s.public_hex();
        let sig = s.sign_request("POST", "/api/v1/devices/d1/heartbeat", 100, "n1", b"{}");
        assert!(verify_request(
            &pk,
            &sig,
            "POST",
            "/api/v1/devices/d1/heartbeat",
            100,
            "n1",
            b"{}"
        ));
        assert!(!verify_request(
            &pk,
            &sig,
            "POST",
            "/api/v1/devices/d2/heartbeat",
            100,
            "n1",
            b"{}"
        ));
        assert!(!verify_request(
            &pk,
            &sig,
            "POST",
            "/api/v1/devices/d1/heartbeat",
            101,
            "n1",
            b"{}"
        ));
        assert!(!verify_request(
            &pk,
            &sig,
            "POST",
            "/api/v1/devices/d1/heartbeat",
            100,
            "n1",
            b"{ }"
        ));
        assert!(!verify_request(
            &pk,
            &sig,
            "POST",
            "/api/v1/devices/d1/heartbeat",
            100,
            "n2",
            b"{}"
        ));
        assert!(!verify_request(&pk, "zz", "POST", "/", 100, "n1", b""));
        // A package signature over the same text never passes as a request.
        let text = request_text("POST", "/x", 1, "n1", b"");
        let line = s.sign(&text);
        let pkg_sig = line.split_whitespace().nth(2).unwrap();
        assert!(!verify_request(&pk, pkg_sig, "POST", "/x", 1, "n1", b""));
        // Configuration signatures: every field counts, and neither kind
        // passes as the other.
        let c = s.sign_config("c1", "meter", "meter.toml", 3, b"rate = 5\n");
        assert!(verify_config(
            &pk,
            &c,
            "c1",
            "meter",
            "meter.toml",
            3,
            b"rate = 5\n"
        ));
        assert!(!verify_config(
            &pk,
            &c,
            "c1",
            "meter",
            "meter.toml",
            2,
            b"rate = 5\n"
        ));
        assert!(!verify_config(
            &pk,
            &c,
            "c2",
            "meter",
            "meter.toml",
            3,
            b"rate = 5\n"
        ));
        assert!(!verify_config(
            &pk,
            &c,
            "c1",
            "meter",
            "other.toml",
            3,
            b"rate = 5\n"
        ));
        assert!(!verify_config(
            &pk,
            &c,
            "c1",
            "meter",
            "meter.toml",
            3,
            b"rate = 6\n"
        ));
        assert!(!verify_config(
            &pk,
            &sig,
            "c1",
            "meter",
            "meter.toml",
            3,
            b""
        ));
        fs::remove_dir_all(&d).unwrap();
    }
}
