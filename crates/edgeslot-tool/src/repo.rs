//! Maintaining a repository: adding packages and moving versions between
//! channels, always rewriting a signed index with a higher serial. A
//! repository is a folder or a registry namespace (`oci://host/ns`):
//! there the index is the artifact `<ns>/edgeslot-index:latest` (the key
//! list, [`crate::keys`], its tag `keys`),
//! each package is `<ns>/<name>:<version>` and the tag `<name>:<channel>`
//! follows the channel (for `edgeslot pull` and people; devices go by the
//! signed index).

use std::fs;
use std::path::{Path, PathBuf};

use edgeslotd::package;
use edgeslotd::sign::{self, Signer};

use crate::fetch::write_atomic;
use crate::index::{self, Entry, Index};

/// Where a repository is maintained.
pub enum Store {
    Dir(PathBuf),
    Oci(crate::oci::Reference),
}

impl Store {
    /// `oci://host/ns`, `oci+http://host:port/ns` or a folder.
    pub fn parse(s: &str) -> Result<Store, String> {
        match crate::fetch::oci_namespace(s) {
            Some(r) => Ok(Store::Oci(r?)),
            None => Ok(Store::Dir(PathBuf::from(s))),
        }
    }
}

/// A registry tag for a version (`+` is not allowed in tags).
fn tag_of(s: &str) -> String {
    s.replace('+', "_")
}

/// The repository's current index, or an empty one for a new folder.
/// The existing index must carry a valid signature by one of `signer`'s
/// keys (the maintainer never builds on an index someone else changed).
pub fn load(dir: &Path, signer: &Signer) -> Result<Index, String> {
    load_from(&Store::Dir(dir.to_path_buf()), signer)
}

pub fn load_from(store: &Store, signer: &Signer) -> Result<Index, String> {
    let dir = match store {
        Store::Dir(d) => d,
        Store::Oci(ns) => {
            let Some((text, sig)) =
                crate::fetch::oci_client(ns, crate::oci::INDEX_REPO, "latest").read_index()?
            else {
                return Ok(Index::default());
            };
            sign::verify_index(&text, &sig, &sign::Trust::Keys(signer.publics()))
                .map_err(|e| format!("{}: {e} (not signed with this key)", ns.repo))?;
            return Index::parse(&text);
        }
    };
    let ip = dir.join(index::INDEX);
    if !ip.exists() {
        return Ok(Index::default());
    }
    let text = fs::read_to_string(&ip).map_err(|e| format!("{}: {e}", ip.display()))?;
    let sp = dir.join(index::SIGNATURE);
    let sig = fs::read_to_string(&sp).map_err(|e| format!("{}: {e}", sp.display()))?;
    sign::verify_index(&text, &sig, &sign::Trust::Keys(signer.publics()))
        .map_err(|e| format!("{}: {e} (not signed with this key)", ip.display()))?;
    Index::parse(&text)
}

/// Writes the index with the next serial: the signature first, then the
/// index, each atomically. A client reading in between sees a mismatch and
/// fails verification (it retries later); it never accepts a mixed state.
pub fn save(dir: &Path, idx: &mut Index, signer: &Signer) -> Result<(), String> {
    save_to(&Store::Dir(dir.to_path_buf()), idx, signer)
}

pub fn save_to(store: &Store, idx: &mut Index, signer: &Signer) -> Result<(), String> {
    idx.serial += 1;
    let text = idx.render();
    let dir = match store {
        Store::Dir(d) => d,
        Store::Oci(ns) => {
            return crate::fetch::oci_client(ns, crate::oci::INDEX_REPO, "latest")
                .push_index(&text, &signer.sign_index(&text));
        }
    };
    write_atomic(
        &dir.join(index::SIGNATURE),
        signer.sign_index(&text).as_bytes(),
    )?;
    write_atomic(&dir.join(index::INDEX), text.as_bytes())
}

/// Adds signed packages to the repository in `channel`. A version already
/// listed with the same content only changes channel; with other content
/// it is refused (a version, once published, never changes).
pub fn add(
    dir: &Path,
    pkgs: &[&Path],
    channel: &str,
    signer: &Signer,
) -> Result<Vec<Entry>, String> {
    add_to(&Store::Dir(dir.to_path_buf()), pkgs, channel, signer)
}

pub fn add_to(
    store: &Store,
    pkgs: &[&Path],
    channel: &str,
    signer: &Signer,
) -> Result<Vec<Entry>, String> {
    let mut idx = load_from(store, signer)?;
    if let Store::Dir(dir) = store {
        let pdir = dir.join("pkgs");
        fs::create_dir_all(&pdir).map_err(|e| format!("{}: {e}", pdir.display()))?;
    }
    let mut added = Vec::new();
    for pkg in pkgs {
        let p = package::inspect(pkg)?;
        if p.signature.is_none() {
            return Err(format!("{}: package is not signed", pkg.display()));
        }
        let data = fs::read(pkg).map_err(|e| format!("{}: {e}", pkg.display()))?;
        let sha = edgeslotd::sha256::hex(&edgeslotd::sha256::digest(&data));
        let (name, version) = (p.manifest.name.clone(), p.manifest.version.clone());
        let same: Vec<&Entry> = idx
            .entries
            .iter()
            .filter(|x| x.name == name && x.version == version)
            .collect();
        // A second package of a version (other architectures) gets their
        // names in its file name.
        let path = match (store, same.is_empty()) {
            (Store::Dir(_), true) => format!("pkgs/{name}-{version}.slot"),
            (Store::Dir(_), false) => {
                format!("pkgs/{name}-{version}-{}.slot", p.arches.join("+"))
            }
            (Store::Oci(_), true) => format!("{name}/{}", tag_of(&version)),
            (Store::Oci(_), false) => {
                format!("{name}/{}-{}", tag_of(&version), p.arches.join("-"))
            }
        };
        let e = Entry {
            path,
            name,
            version,
            channel: channel.to_string(),
            arches: p.arches.clone(),
            size: data.len() as u64,
            sha256: sha,
        };
        if let Some(x) = same
            .iter()
            .find(|x| x.arches.iter().any(|a| e.arches.contains(a)))
        {
            if x.sha256 != e.sha256 {
                return Err(format!(
                    "{} {} is already in the repository with other content for {}; publish a new version",
                    e.name,
                    e.version,
                    x.arches.join(",")
                ));
            }
        }
        if same.iter().any(|x| x.sha256 == e.sha256) {
            for x in idx.entries.iter_mut() {
                if x.name == e.name && x.version == e.version {
                    x.channel = e.channel.clone();
                }
            }
        } else {
            match store {
                Store::Dir(dir) => {
                    write_atomic(&dir.join(&e.path), &data)?;
                    // The chunk list agents use for delta downloads (crate::delta).
                    let list = crate::delta::render(
                        &crate::delta::chunks(&data[..]).map_err(|err| err.to_string())?,
                    );
                    write_atomic(&dir.join(format!("{}.chunks", e.path)), list.as_bytes())?;
                }
                Store::Oci(ns) => {
                    let (repo, tag) = e.path.split_once('/').expect("oci path");
                    crate::fetch::oci_client(ns, repo, tag).push(pkg)?;
                }
            }
            for x in idx.entries.iter_mut() {
                if x.name == e.name && x.version == e.version {
                    x.channel = e.channel.clone(); // one channel per version
                }
            }
            idx.entries.push(e.clone());
        }
        added.push(e);
    }
    // Validate the result as a client would before signing it.
    Index::parse(&idx.render())?;
    save_to(store, &mut idx, signer)?;
    for e in &added {
        tag_channel(store, &idx, &e.name, &e.version)?;
    }
    Ok(added)
}

/// In a registry: points `<name>:<channel>` at each package of the version
/// (a split version: `<channel>-<arches>`).
fn tag_channel(store: &Store, idx: &Index, name: &str, version: &str) -> Result<(), String> {
    let Store::Oci(ns) = store else {
        return Ok(());
    };
    for e in idx
        .entries
        .iter()
        .filter(|x| x.name == name && x.version == version)
    {
        let (repo, tag) = e.path.split_once('/').expect("oci path");
        let suffix = tag.strip_prefix(&tag_of(version)).unwrap_or("");
        crate::fetch::oci_client(ns, repo, tag).retag(tag, &format!("{}{suffix}", e.channel))?;
    }
    Ok(())
}

/// Moves `name version` to `channel` (e.g. canary → stable).
pub fn promote(
    dir: &Path,
    name: &str,
    version: &str,
    channel: &str,
    signer: &Signer,
) -> Result<(), String> {
    promote_in(
        &Store::Dir(dir.to_path_buf()),
        name,
        version,
        channel,
        signer,
    )
}

pub fn promote_in(
    store: &Store,
    name: &str,
    version: &str,
    channel: &str,
    signer: &Signer,
) -> Result<(), String> {
    let mut idx = load_from(store, signer)?;
    let mut found = false;
    for e in idx
        .entries
        .iter_mut()
        .filter(|x| x.name == name && x.version == version)
    {
        e.channel = channel.to_string();
        found = true;
    }
    if !found {
        return Err(format!("{name} {version}: not in the repository"));
    }
    Index::parse(&idx.render())?;
    save_to(store, &mut idx, signer)?;
    tag_channel(store, &idx, name, version)
}
