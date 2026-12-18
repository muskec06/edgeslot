//! A repository's key list: how devices learn a new release key and drop
//! a revoked one without anyone touching them (faz-36/02).
//!
//! ```text
//! edgeslot-keys 1
//! serial 2
//! trust <public key hex> [comment]
//! revoke <public key hex> [comment]
//! ```
//!
//! The list lives next to the index (`keys`, signed in `keys.sig` under its
//! own domain) and is cumulative: every version names every key trusted and
//! every key revoked so far. On each round the agent checks the list
//! against the keys it trusts now, refuses a list older than one it has
//! applied (`serial`), then writes the new keys into its trust folder
//! (`<key id>.pub`) and the revoked ones into the folder's `revoked` file,
//! removing their `.pub` files. A revoked key is never trusted again: not
//! from a later list, not from a `.pub` file someone copies back. A change
//! that would leave no trusted key is refused whole.
//!
//! Handing a release key over: (1) a list that trusts the new key, signed
//! by the old one (and the new); packages and indexes signed by both; (2)
//! once every device reported the new key, a list that revokes the old key,
//! signed by both, so a device that was away for step 1 still accepts it;
//! then packages and indexes signed by the new key only. See
//! docs/SECURITY.md ("Release keys").

use std::fs;
use std::path::Path;

use edgeslotd::sign::{self, PublicKey, Signer, Trust};

use crate::fetch::{write_atomic, Source};

pub const KEYS: &str = "keys";
pub const KEYS_SIG: &str = "keys.sig";
const HEADER: &str = "edgeslot-keys 1";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyList {
    pub serial: u64,
    /// (key, comment)
    pub trust: Vec<(PublicKey, String)>,
    pub revoke: Vec<(PublicKey, String)>,
}

impl KeyList {
    pub fn parse(text: &str) -> Result<KeyList, String> {
        let mut lines = text.lines();
        if lines.next() != Some(HEADER) {
            return Err(format!("key list: first line is not {HEADER:?}"));
        }
        let serial = lines
            .next()
            .and_then(|l| l.strip_prefix("serial "))
            .and_then(|s| s.parse().ok())
            .ok_or("key list: no serial line")?;
        let mut k = KeyList {
            serial,
            ..Default::default()
        };
        for l in lines {
            let (what, rest) = l.split_once(' ').unwrap_or((l, ""));
            let (hex, comment) = rest.split_once(' ').unwrap_or((rest, ""));
            let key = sign::public_from_hex(hex).ok_or(format!("key list: bad key in {l:?}"))?;
            let entry = (key, comment.to_string());
            match what {
                "trust" => k.trust.push(entry),
                "revoke" => k.revoke.push(entry),
                _ => return Err(format!("key list: unknown line {l:?}")),
            }
        }
        if k.trust
            .iter()
            .any(|(t, _)| k.revoke.iter().any(|(r, _)| r == t))
        {
            return Err("key list: a key is both trusted and revoked".into());
        }
        Ok(k)
    }

    pub fn render(&self) -> String {
        let mut s = format!("{HEADER}\nserial {}\n", self.serial);
        for (what, v) in [("trust", &self.trust), ("revoke", &self.revoke)] {
            for (k, c) in v {
                let c = c.replace('\n', " ");
                if c.is_empty() {
                    s += &format!("{what} {}\n", sign::public_hex(k));
                } else {
                    s += &format!("{what} {} {c}\n", sign::public_hex(k));
                }
            }
        }
        s
    }
}

fn read_opt(path: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(path) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// Writes the repository folder's next key list: `trust` keys added,
/// `revoke` keys moved to the revoked part; signed by every key of
/// `signer`. An existing list must carry a valid signature by one of them.
pub fn publish(
    repo: &Path,
    trust: &[PublicKey],
    revoke: &[PublicKey],
    comment: &str,
    signer: &Signer,
) -> Result<KeyList, String> {
    let mut list = match read_opt(&repo.join(KEYS))? {
        Some(text) => {
            let sig = fs::read_to_string(repo.join(KEYS_SIG))
                .map_err(|e| format!("{}: {e}", repo.join(KEYS_SIG).display()))?;
            sign::verify_keys(&text, &sig, &Trust::Keys(signer.publics()))
                .map_err(|e| format!("{}: {e} (not signed with these keys)", KEYS))?;
            KeyList::parse(&text)?
        }
        None => KeyList::default(),
    };
    for k in revoke {
        list.trust.retain(|(t, _)| t != k);
        if !list.revoke.iter().any(|(r, _)| r == k) {
            list.revoke.push((*k, comment.to_string()));
        }
    }
    for k in trust {
        if list.revoke.iter().any(|(r, _)| r == k) {
            return Err(format!(
                "{}: revoked, cannot be trusted again",
                sign::key_id(k)
            ));
        }
        if !list.trust.iter().any(|(t, _)| t == k) {
            list.trust.push((*k, comment.to_string()));
        }
    }
    if list.trust.is_empty() {
        return Err("the key list would trust no key".into());
    }
    list.serial += 1;
    let text = list.render();
    fs::create_dir_all(repo).map_err(|e| format!("{}: {e}", repo.display()))?;
    // Signature first, as for the index: a reader in between fails the check.
    write_atomic(&repo.join(KEYS_SIG), signer.sign_keys(&text).as_bytes())?;
    write_atomic(&repo.join(KEYS), text.as_bytes())?;
    Ok(list)
}

/// The key list and its signature from a repository, if it has one.
fn read(src: &Source) -> Result<Option<(String, String)>, String> {
    match src {
        Source::Dir(d) => match read_opt(&d.join(KEYS))? {
            None => Ok(None),
            Some(t) => Ok(Some((
                t,
                fs::read_to_string(d.join(KEYS_SIG))
                    .map_err(|e| format!("{}: {e}", d.join(KEYS_SIG).display()))?,
            ))),
        },
        Source::Http(u) => {
            let get = |rel: &str| -> Result<Option<String>, String> {
                let url = u.join(rel)?;
                let mut out = Vec::new();
                match crate::http::get(&url, None, &mut crate::fetch::Limited(&mut out, 1 << 20)) {
                    Ok(_) => String::from_utf8(out)
                        .map(Some)
                        .map_err(|_| format!("{rel}: not text")),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                    Err(e) => Err(format!("{}{}: {e}", u.host, url.path)),
                }
            };
            match get(KEYS)? {
                None => Ok(None),
                Some(t) => Ok(Some((t, get(KEYS_SIG)?.ok_or("keys without keys.sig")?))),
            }
        }
        // Registries carry no key list (yet): nothing to apply.
        Source::Oci(_) => Ok(None),
    }
}

/// Reads the repository's key list and applies it to the trust folder
/// `trust_dir`; returns what changed (empty: nothing). The serial last
/// applied is kept in `<cache>/repos/<id>/keys-serial`.
pub fn refresh(src: &Source, trust_dir: &Path, cache: &Path) -> Result<Vec<String>, String> {
    let Some((text, sig)) = read(src)? else {
        return Ok(Vec::new());
    };
    let trust = Trust::from_dir(trust_dir)?;
    sign::verify_keys(&text, &sig, &trust)?;
    let list = KeyList::parse(&text)?;
    let state = cache.join("repos").join(src.id());
    let serial_file = state.join("keys-serial");
    let seen: u64 = fs::read_to_string(&serial_file)
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0);
    if list.serial < seen {
        return Err(format!(
            "key list serial {} is older than {seen} applied before (replayed or stale mirror)",
            list.serial
        ));
    }
    let changed = apply(&list, trust_dir)?;
    if list.serial > seen {
        fs::create_dir_all(&state).map_err(|e| format!("{}: {e}", state.display()))?;
        write_atomic(&serial_file, format!("{}\n", list.serial).as_bytes())?;
    }
    Ok(changed)
}

/// The `.pub` files of a trust folder with their keys.
fn pub_files(dir: &Path) -> Result<Vec<(std::path::PathBuf, PublicKey)>, String> {
    let mut v = Vec::new();
    for e in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let p = e.map_err(|e| e.to_string())?.path();
        if p.extension().is_some_and(|x| x == "pub") {
            v.push((p.clone(), sign::load_public(&p)?));
        }
    }
    Ok(v)
}

/// Applies a verified key list to a trust folder (idempotent).
pub fn apply(list: &KeyList, dir: &Path) -> Result<Vec<String>, String> {
    let mut revoked = sign::revoked_in(dir)?;
    let files = pub_files(dir)?;
    let mut changed = Vec::new();
    let new_revoked: Vec<&PublicKey> = list
        .revoke
        .iter()
        .map(|(k, _)| k)
        .filter(|k| !revoked.contains(k))
        .collect();
    let new_trusted: Vec<&(PublicKey, String)> = list
        .trust
        .iter()
        .filter(|(k, _)| !files.iter().any(|(_, f)| f == k))
        .filter(|(k, _)| !revoked.contains(k) && !new_revoked.contains(&k))
        .collect();
    // What would be trusted afterwards: never nothing.
    let left = files
        .iter()
        .map(|(_, k)| k)
        .chain(new_trusted.iter().map(|(k, _)| k))
        .filter(|k| !revoked.contains(k) && !new_revoked.contains(k))
        .count();
    if left == 0 {
        return Err("the key list would leave no trusted key: not applied".into());
    }
    for (k, c) in new_trusted {
        let id = sign::key_id(k);
        write_atomic(
            &dir.join(format!("{id}.pub")),
            sign::public_file_text(k, c).as_bytes(),
        )?;
        changed.push(format!("trusts key {id}"));
    }
    if !new_revoked.is_empty() {
        revoked.extend(new_revoked.iter().copied());
        let text: String = revoked
            .iter()
            .map(|k| format!("{}\n", sign::public_hex(k)))
            .collect();
        // The revocation is on disk before any .pub file goes.
        write_atomic(&dir.join(sign::REVOKED_FILE), text.as_bytes())?;
        for k in new_revoked {
            changed.push(format!("revoked key {}", sign::key_id(k)));
        }
    }
    for (p, k) in &files {
        if revoked.contains(k) {
            fs::remove_file(p).map_err(|e| format!("{}: {e}", p.display()))?;
        }
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_render_and_refuse() {
        let a = Signer::from_seed([1; 32]).public();
        let b = Signer::from_seed([2; 32]).public();
        let l = KeyList {
            serial: 3,
            trust: vec![(b, "new 2027".into())],
            revoke: vec![(a, String::new())],
        };
        assert_eq!(KeyList::parse(&l.render()).unwrap(), l);
        let both = format!(
            "{HEADER}\nserial 1\ntrust {0}\nrevoke {0}\n",
            sign::public_hex(&a)
        );
        assert!(KeyList::parse(&both).is_err());
        assert!(KeyList::parse("edgeslot-keys 2\nserial 1\n").is_err());
        assert!(KeyList::parse(&format!("{HEADER}\nserial 1\nadd x\n")).is_err());
    }

    #[test]
    fn apply_is_idempotent_and_never_leaves_no_key() {
        let d = std::env::temp_dir().join(format!("es-keys-apply-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let a = Signer::from_seed([1; 32]).public();
        let b = Signer::from_seed([2; 32]).public();
        fs::write(d.join("release.pub"), sign::public_file_text(&a, "old")).unwrap();
        // Revoking the only key, with nothing new: refused, nothing written.
        let only = KeyList {
            serial: 1,
            trust: vec![],
            revoke: vec![(a, String::new())],
        };
        assert!(apply(&only, &d).is_err());
        assert!(d.join("release.pub").exists() && !d.join(sign::REVOKED_FILE).exists());
        // Trust b and revoke a in one list: done, and again: no change.
        let l = KeyList {
            serial: 2,
            trust: vec![(b, "new".into())],
            revoke: vec![(a, String::new())],
        };
        assert_eq!(apply(&l, &d).unwrap().len(), 2);
        assert!(apply(&l, &d).unwrap().is_empty());
        assert!(!d.join("release.pub").exists());
        assert!(matches!(Trust::from_dir(&d).unwrap(), Trust::Keys(k) if k == vec![b]));
        // A list trusting a revoked key again changes nothing.
        let back = KeyList {
            serial: 3,
            trust: vec![(a, String::new()), (b, String::new())],
            revoke: vec![],
        };
        assert!(apply(&back, &d).unwrap().is_empty());
        assert!(matches!(Trust::from_dir(&d).unwrap(), Trust::Keys(k) if k == vec![b]));
        let _ = fs::remove_dir_all(&d);
    }
}
