//! Maintaining a repository folder: adding packages and moving versions
//! between channels, always rewriting a signed index with a higher serial.

use std::fs;
use std::path::Path;

use edgeslotd::package;
use edgeslotd::sign::{self, Signer};

use crate::fetch::write_atomic;
use crate::index::{self, Entry, Index};

/// The repository's current index, or an empty one for a new folder.
/// The existing index must carry a valid signature by `signer` (the
/// maintainer never builds on an index someone else changed).
pub fn load(dir: &Path, signer: &Signer) -> Result<Index, String> {
    let ip = dir.join(index::INDEX);
    if !ip.exists() {
        return Ok(Index::default());
    }
    let text = fs::read_to_string(&ip).map_err(|e| format!("{}: {e}", ip.display()))?;
    let sp = dir.join(index::SIGNATURE);
    let sig = fs::read_to_string(&sp).map_err(|e| format!("{}: {e}", sp.display()))?;
    sign::verify_index(&text, &sig, &sign::Trust::Keys(vec![signer.public()]))
        .map_err(|e| format!("{}: {e} (not signed with this key)", ip.display()))?;
    Index::parse(&text)
}

/// Writes the index with the next serial: the signature first, then the
/// index, each atomically. A client reading in between sees a mismatch and
/// fails verification (it retries later); it never accepts a mixed state.
pub fn save(dir: &Path, idx: &mut Index, signer: &Signer) -> Result<(), String> {
    idx.serial += 1;
    let text = idx.render();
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
    let mut idx = load(dir, signer)?;
    let pdir = dir.join("pkgs");
    fs::create_dir_all(&pdir).map_err(|e| format!("{}: {e}", pdir.display()))?;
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
        let path = if same.is_empty() {
            format!("pkgs/{name}-{version}.slot")
        } else {
            format!("pkgs/{name}-{version}-{}.slot", p.arches.join("+"))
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
            write_atomic(&dir.join(&e.path), &data)?;
            // The chunk list agents use for delta downloads (crate::delta).
            let list = crate::delta::render(
                &crate::delta::chunks(&data[..]).map_err(|err| err.to_string())?,
            );
            write_atomic(&dir.join(format!("{}.chunks", e.path)), list.as_bytes())?;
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
    save(dir, &mut idx, signer)?;
    Ok(added)
}

/// Moves `name version` to `channel` (e.g. canary → stable).
pub fn promote(
    dir: &Path,
    name: &str,
    version: &str,
    channel: &str,
    signer: &Signer,
) -> Result<(), String> {
    let mut idx = load(dir, signer)?;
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
    save(dir, &mut idx, signer)
}
