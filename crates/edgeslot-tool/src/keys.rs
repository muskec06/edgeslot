//! A repository's key list: how devices learn a new release key and drop
//! a revoked one without anyone touching them.
//!
//! ```text
//! edgeslot-keys 1
//! serial 2
//! trust <public key hex> [comment]
//! revoke <public key hex> [comment]
//! ```
//!
//! The list lives next to the index (`keys`, signed in `keys.sig` under its
//! own domain; in a registry both are the artifact
//! `<ns>/edgeslot-index:keys`) and is cumulative: every version names every key trusted and
//! every key revoked so far. On each round the agent checks the list
//! against the keys it trusts now, refuses a list older than one it has
//! applied (`serial`), then writes the new keys into its trust folder
//! (`<key id>.pub`) and the revoked ones into the folder's `revoked` file,
//! removing their `.pub` files. A revoked key is never trusted again: not
//! from a later list, not from a `.pub` file someone copies back. A change
//! that would leave no trusted key is refused whole.
//!
//! Trusting a key does not let its holder take away the others: a trusted
//! key is revoked only by a list signed by that key itself, by one that
//! introduced it, or by one it introduced (the trust folder's `introduced`
//! file records which key vouched for which). So a package repository's own
//! key cannot revoke the release key, while a handover works from both
//! ends.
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

use crate::fetch::{oci_client, write_atomic, Source};
use crate::oci::{INDEX_REPO, KEYS_TAG};
use crate::repo::Store;

pub const KEYS: &str = "keys";
pub const KEYS_SIG: &str = "keys.sig";
const HEADER: &str = "edgeslot-keys 1";
/// Trust folder file: which trusted key's list brought which key
/// (`<new key hex> <signer hex>` a line).
pub const INTRODUCED: &str = "introduced";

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

/// [`publish_to`] for a repository folder.
pub fn publish(
    repo: &Path,
    trust: &[PublicKey],
    revoke: &[PublicKey],
    comment: &str,
    signer: &Signer,
) -> Result<KeyList, String> {
    publish_to(
        &Store::Dir(repo.to_path_buf()),
        trust,
        revoke,
        comment,
        signer,
    )
}

/// Writes the repository's next key list: `trust` keys added,
/// `revoke` keys moved to the revoked part; signed by every key of
/// `signer`. An existing list must carry a valid signature by one of them.
pub fn publish_to(
    store: &Store,
    trust: &[PublicKey],
    revoke: &[PublicKey],
    comment: &str,
    signer: &Signer,
) -> Result<KeyList, String> {
    let current = match store {
        Store::Dir(d) => read_dir(d)?,
        Store::Oci(ns) => oci_client(ns, INDEX_REPO, KEYS_TAG).read_keys()?,
    };
    let mut list = match current {
        Some((text, sig)) => {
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
    let sig = signer.sign_keys(&text);
    let repo = match store {
        Store::Dir(d) => d,
        Store::Oci(ns) => {
            oci_client(ns, INDEX_REPO, KEYS_TAG).push_keys(&text, &sig)?;
            return Ok(list);
        }
    };
    fs::create_dir_all(repo).map_err(|e| format!("{}: {e}", repo.display()))?;
    // Signature first, as for the index: a reader in between fails the check.
    write_atomic(&repo.join(KEYS_SIG), sig.as_bytes())?;
    write_atomic(&repo.join(KEYS), text.as_bytes())?;
    Ok(list)
}

/// The key list and its signature from a repository folder, if it has one.
fn read_dir(d: &Path) -> Result<Option<(String, String)>, String> {
    let Some(text) = read_opt(&d.join(KEYS))? else {
        return Ok(None);
    };
    let p = d.join(KEYS_SIG);
    let sig = fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(Some((text, sig)))
}

/// The key list and its signature from a repository, if it has one.
fn read(src: &Source) -> Result<Option<(String, String)>, String> {
    match src {
        Source::Dir(d) => read_dir(d),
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
        Source::Oci(ns) => oci_client(ns, INDEX_REPO, KEYS_TAG).read_keys(),
    }
}

/// Reads the repository's key list and applies it to the trust folder
/// `trust_dir`; returns what changed (empty: nothing). The serial last
/// applied is kept in `<cache>/repos/<id>/keys-serial`.
pub fn refresh(src: &Source, trust_dir: &Path, cache: &Path) -> Result<Vec<String>, String> {
    let state = cache.join("repos").join(src.id());
    let serial_file = state.join("keys-serial");
    let seen: u64 = fs::read_to_string(&serial_file)
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0);
    let Some((text, sig)) = read(src)? else {
        // Withholding the list would hide a revocation.
        return match seen {
            0 => Ok(Vec::new()),
            n => Err(format!(
                "the repository has no key list any more (serial {n} applied before)"
            )),
        };
    };
    let trust = Trust::from_dir(trust_dir)?;
    let by = sign::verify_keys(&text, &sig, &trust)?;
    let list = KeyList::parse(&text)?;
    if list.serial < seen {
        return Err(format!(
            "key list serial {} is older than {seen} applied before (replayed or stale mirror)",
            list.serial
        ));
    }
    let changed = apply(&list, &by, trust_dir)?;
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

/// The (key, signer that introduced it) pairs of a trust folder.
fn introduced_in(dir: &Path) -> Result<Vec<(PublicKey, PublicKey)>, String> {
    let p = dir.join(INTRODUCED);
    read_opt(&p)?
        .unwrap_or_default()
        .lines()
        .map(|l| {
            l.split_once(' ')
                .and_then(|(k, s)| Some((sign::public_from_hex(k)?, sign::public_from_hex(s)?)))
                .ok_or(format!("{}: bad line {l:?}", p.display()))
        })
        .collect()
}

/// Applies a key list signed by the trusted keys `by` to a trust folder
/// (idempotent).
pub fn apply(list: &KeyList, by: &[PublicKey], dir: &Path) -> Result<Vec<String>, String> {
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
    // Who may take a trusted key away: itself, or a direct relative.
    let mut introduced = introduced_in(dir)?;
    for k in &new_revoked {
        let may = |s: &PublicKey| {
            s == *k || introduced.contains(&(**k, *s)) || introduced.contains(&(*s, **k))
        };
        if files.iter().any(|(_, f)| f == *k) && !by.iter().any(may) {
            return Err(format!(
                "the key list revokes {}, but neither that key nor one related to it signed: not applied",
                sign::key_id(k)
            ));
        }
    }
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
    if !new_trusted.is_empty() {
        for (k, _) in &new_trusted {
            for s in by {
                if !introduced.contains(&(*k, *s)) {
                    introduced.push((*k, *s));
                }
            }
        }
        let text: String = introduced
            .iter()
            .map(|(k, s)| format!("{} {}\n", sign::public_hex(k), sign::public_hex(s)))
            .collect();
        // On disk before the keys: without it they could not be revoked.
        write_atomic(&dir.join(INTRODUCED), text.as_bytes())?;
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
        assert!(apply(&only, &[a], &d).is_err());
        assert!(d.join("release.pub").exists() && !d.join(sign::REVOKED_FILE).exists());
        // Trust b and revoke a in one list: done, and again: no change.
        let l = KeyList {
            serial: 2,
            trust: vec![(b, "new".into())],
            revoke: vec![(a, String::new())],
        };
        assert_eq!(apply(&l, &[a], &d).unwrap().len(), 2);
        assert!(apply(&l, &[b], &d).unwrap().is_empty());
        assert!(!d.join("release.pub").exists());
        assert!(matches!(Trust::from_dir(&d).unwrap(), Trust::Keys(k) if k == vec![b]));
        // A list trusting a revoked key again changes nothing.
        let back = KeyList {
            serial: 3,
            trust: vec![(a, String::new()), (b, String::new())],
            revoke: vec![],
        };
        assert!(apply(&back, &[b], &d).unwrap().is_empty());
        assert!(matches!(Trust::from_dir(&d).unwrap(), Trust::Keys(k) if k == vec![b]));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn only_a_key_or_its_relatives_revoke_it() {
        let d = std::env::temp_dir().join(format!("es-keys-rel-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let [release, repo, next] = [1, 2, 3].map(|n| Signer::from_seed([n; 32]).public());
        fs::write(
            d.join("release.pub"),
            sign::public_file_text(&release, "release"),
        )
        .unwrap();
        fs::write(d.join("repo.pub"), sign::public_file_text(&repo, "repo")).unwrap();
        let list = |trust: &[PublicKey], revoke: &[PublicKey]| KeyList {
            serial: 1,
            trust: trust.iter().map(|k| (*k, String::new())).collect(),
            revoke: revoke.iter().map(|k| (*k, String::new())).collect(),
        };
        let trusted = || match Trust::from_dir(&d).unwrap() {
            Trust::Keys(k) => k.len(),
            Trust::AllowUnsigned => 0,
        };
        // Two keys installed by hand: neither takes the other away.
        let e = apply(&list(&[repo], &[release]), &[repo], &d).unwrap_err();
        assert!(e.contains("related"), "{e}");
        assert!(apply(&list(&[release], &[repo]), &[release], &d).is_err());
        assert_eq!(trusted(), 2);
        // The release key hands over: its successor may retire it alone.
        apply(&list(&[next], &[]), &[release], &d).unwrap();
        assert!(apply(&list(&[repo], &[next]), &[repo], &d).is_err());
        assert_eq!(trusted(), 3);
        apply(&list(&[next], &[release]), &[next], &d).unwrap();
        assert_eq!(trusted(), 2);
        // A key not trusted here may be listed as revoked by any signer:
        // a cumulative list names keys this device never had.
        let other = Signer::from_seed([4; 32]).public();
        assert_eq!(apply(&list(&[], &[other]), &[repo], &d).unwrap().len(), 1);
        let _ = fs::remove_dir_all(&d);
    }
}
