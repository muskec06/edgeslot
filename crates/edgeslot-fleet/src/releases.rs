//! Releases: the server reads the same signed package repository index the
//! devices read (`serve --repo`), and shows each version with how many
//! devices run it or rolled it back. Rollouts (faz-19/02) pick from here.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use edgeslot_tool::fetch::{self, Source};
use edgeslot_tool::index::{version_cmp, Index};
use edgeslotd::sign::Trust;
use serde_json::{json, Value};

use crate::store::Data;

pub struct Repo {
    pub url: String,
    source: Source,
    trust: Trust,
    pub state: Mutex<RepoState>,
}

#[derive(Default, Clone)]
pub struct RepoState {
    pub index: Option<Index>,
    /// Unix time of the last successful read.
    pub fetched: u64,
    pub checked: u64,
    pub error: Option<String>,
}

impl Repo {
    pub fn new(url: &str, trust: Trust) -> Result<Repo, String> {
        Ok(Repo {
            url: url.to_string(),
            source: Source::parse(url)?,
            trust,
            state: Mutex::new(RepoState::default()),
        })
    }

    /// Reads the index again and verifies its signature; a failure keeps
    /// the last good index and records the error.
    pub fn refresh(&self, now: u64) {
        let r = fetch::read_index(&self.source, &self.trust, None);
        let mut s = self.state.lock().unwrap_or_else(|p| p.into_inner());
        s.checked = now;
        match r {
            Ok(idx) => {
                s.index = Some(idx);
                s.fetched = now;
                s.error = None;
            }
            Err(e) => s.error = Some(e),
        }
    }

    pub fn snapshot(&self) -> RepoState {
        self.state.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }
}

/// Channels, architectures and size of one version in the index.
type VersionInfo = (BTreeSet<String>, BTreeSet<String>, u64);

/// Per package and version: devices running it, devices that rolled it
/// back (from the heartbeats).
fn usage(d: &Data) -> BTreeMap<(String, String), (u64, u64)> {
    let mut m: BTreeMap<(String, String), (u64, u64)> = BTreeMap::new();
    for dev in d.devices.values().filter(|x| !x.revoked) {
        for p in dev.status["plugins"].as_array().into_iter().flatten() {
            if let (Some(n), Some(v)) = (p["name"].as_str(), p["version"].as_str()) {
                m.entry((n.into(), v.into())).or_default().0 += 1;
            }
        }
        for name in crate::devices::RUNTIME_PACKAGES {
            if let Some((v, ..)) = crate::devices::installed(&dev.status, name) {
                m.entry((name.into(), v)).or_default().0 += 1;
            }
        }
        for f in dev.status["failed"].as_array().into_iter().flatten() {
            if let (Some(n), Some(v)) = (f[0].as_str(), f[1].as_str()) {
                m.entry((n.into(), v.into())).or_default().1 += 1;
            }
        }
    }
    m
}

/// The `GET /api/v1/releases` answer.
pub fn view(repo: Option<&Repo>, d: &Data) -> Value {
    let Some(repo) = repo else {
        return json!({"repo": null, "packages": []});
    };
    let s = repo.snapshot();
    let used = usage(d);
    let mut packages: BTreeMap<String, BTreeMap<String, VersionInfo>> = BTreeMap::new();
    for e in s.index.iter().flat_map(|i| &i.entries) {
        let v = packages
            .entry(e.name.clone())
            .or_default()
            .entry(e.version.clone())
            .or_default();
        v.0.insert(e.channel.clone());
        v.1.extend(e.arches.iter().cloned());
        v.2 = v.2.max(e.size);
    }
    let list: Vec<Value> = packages
        .into_iter()
        .map(|(name, versions)| {
            let mut vs: Vec<_> = versions.into_iter().collect();
            vs.sort_by(|a, b| version_cmp(&b.0, &a.0));
            let versions: Vec<Value> = vs
                .into_iter()
                .map(|(v, (channels, arches, size))| {
                    let (running, failed) = used
                        .get(&(name.clone(), v.clone()))
                        .copied()
                        .unwrap_or_default();
                    json!({"version": v, "channels": channels, "arches": arches, "size": size,
                           "running": running, "rolled_back": failed})
                })
                .collect();
            json!({"name": name, "versions": versions})
        })
        .collect();
    json!({
        "repo": repo.url,
        "serial": s.index.as_ref().map(|i| i.serial),
        "fetched": s.fetched,
        "checked": s.checked,
        "error": s.error,
        "packages": list,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use edgeslotd::package;
    use edgeslotd::sign::{keygen, Signer};
    use std::fs;
    use std::path::Path;

    fn pkg(dir: &Path, version: &str, signer: &Signer) -> std::path::PathBuf {
        let src = dir.join(format!("src-{version}"));
        fs::create_dir_all(&src).unwrap();
        fs::write(
            src.join("slot.toml"),
            format!("name = \"meter\"\nversion = \"{version}\"\nexec = \"run.sh\"\n"),
        )
        .unwrap();
        fs::write(src.join("run.sh"), "#!/bin/sh\n").unwrap();
        let out = dir.join(format!("meter-{version}.slot"));
        package::pack(&src, &[], &out, Some(signer)).unwrap();
        out
    }

    #[test]
    fn the_index_is_read_verified_and_counted() {
        let d = std::env::temp_dir().join(format!("es-fleet-rel-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("trusted")).unwrap();
        let (key, public) = keygen(&d.join("release"), "").unwrap();
        fs::copy(&public, d.join("trusted/release.pub")).unwrap();
        let signer = Signer::load(&key).unwrap();
        let repo_dir = d.join("repo");
        edgeslot_tool::repo::add(&repo_dir, &[&pkg(&d, "1.0.0", &signer)], "stable", &signer)
            .unwrap();
        edgeslot_tool::repo::add(&repo_dir, &[&pkg(&d, "1.1.0", &signer)], "canary", &signer)
            .unwrap();

        let repo = Repo::new(
            repo_dir.to_str().unwrap(),
            Trust::from_dir(&d.join("trusted")).unwrap(),
        )
        .unwrap();
        repo.refresh(10);
        let mut data = Data::default();
        let mut dev: crate::store::Device = serde_json::from_value(json!({
            "id": "d1", "name": "a", "public_key": "", "enrolled": 0,
            "status": {"plugins": [{"name": "meter", "version": "1.0.0"}], "failed": [["meter", "1.1.0"]]}
        }))
        .unwrap();
        data.devices.insert("d1".into(), dev.clone());
        dev.id = "d2".into();
        data.devices.insert("d2".into(), dev);
        let v = view(Some(&repo), &data);
        assert_eq!(v["error"], Value::Null, "{v}");
        assert_eq!(v["fetched"], 10);
        let vs = &v["packages"][0]["versions"];
        assert_eq!(vs[0]["version"], "1.1.0");
        assert_eq!(vs[0]["channels"][0], "canary");
        assert_eq!(vs[0]["rolled_back"], 2);
        assert_eq!(vs[1]["running"], 2);

        // An index signed by a key the server does not trust: refused, the
        // last good one stays.
        let (other, _) = keygen(&d.join("other"), "").unwrap();
        let other = Signer::load(&other).unwrap();
        let bad_dir = d.join("bad");
        edgeslot_tool::repo::add(&bad_dir, &[&pkg(&d, "2.0.0", &other)], "stable", &other).unwrap();
        let bad = Repo::new(
            bad_dir.to_str().unwrap(),
            Trust::from_dir(&d.join("trusted")).unwrap(),
        )
        .unwrap();
        bad.refresh(20);
        let v = view(Some(&bad), &data);
        assert!(v["error"].is_string(), "{v}");
        assert_eq!(v["packages"].as_array().unwrap().len(), 0);
        fs::remove_dir_all(&d).unwrap();
    }
}
