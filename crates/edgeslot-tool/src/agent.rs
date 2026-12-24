//! The pull-update agent: on every round it reads the repository index for
//! its channel, installs newer versions of the packages on the device and
//! writes a report. The running `edgeslotd run` applies the new version and
//! rolls it back if it fails its health check; the agent then remembers the
//! failed version and never installs it again, and the report tells the
//! maintainer (and `repo promote --reports`) what happened.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use edgeslotd::install;
use edgeslotd::package;
use edgeslotd::sign::Trust;
use serde_json::{json, Value};

use crate::fetch::{self, write_atomic, Source};
use crate::http::{self, Url};
use crate::index::{version_cmp, Index};

/// Name of the agent's list of failed versions in its cache folder.
pub const SKIP_FILE: &str = "agent-skip";
/// Slot name of the agent itself under the runtime root.
pub const AGENT_SLOT: &str = "edgeslot";
/// Name of the last report in the cache folder.
pub const REPORT_FILE: &str = "agent-report.json";

pub struct Agent {
    pub device: String,
    pub source: Source,
    pub channel: String,
    pub trust: Trust,
    pub cache: PathBuf,
    /// Package roots: plugins, and optionally the runtime's own root.
    pub roots: Vec<PathBuf>,
    /// Packages to install when they are not on the device yet (into roots[0]).
    pub want: Vec<String>,
    /// Folder or http(s) URL that receives `<device>.json` after each round.
    pub report_to: Option<String>,
    /// Versions pinned by the fleet server (name → version): installed
    /// even when older than the running one.
    pub pins: BTreeMap<String, String>,
    /// Why the repository's key list was not applied in the last round
    /// ([`Agent::refresh_keys`]).
    pub key_error: Option<String>,
}

/// What one round did.
#[derive(Debug, Default)]
pub struct Round {
    pub installed: Vec<(String, String)>,
    pub errors: Vec<String>,
    pub report: Value,
    /// Bytes of cached packages removed (versions no longer installed).
    pub pruned: u64,
}

fn version_of(slot: &Path) -> Option<String> {
    install::current_dir(slot)?
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
}

/// Managed slots under a root: (name, slot folder).
fn slots(root: &Path) -> Vec<(String, PathBuf)> {
    let mut v: Vec<_> = fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            install::current_dir(&p)?;
            Some((e.file_name().to_string_lossy().into_owned(), p))
        })
        .collect();
    v.sort();
    v
}

fn status(slot: &Path) -> Value {
    read_json(&slot.join(install::STATUS_FILE))
}

fn read_json(path: &Path) -> Value {
    fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null)
}

impl Agent {
    fn skip_path(&self) -> PathBuf {
        self.cache.join(SKIP_FILE)
    }

    fn load_skip(&self) -> BTreeSet<(String, String)> {
        fs::read_to_string(self.skip_path())
            .unwrap_or_default()
            .lines()
            .filter_map(|l| {
                let (n, v) = l.split_once(' ')?;
                Some((n.to_string(), v.to_string()))
            })
            .collect()
    }

    /// One round: learn failed versions from the slots' status files,
    /// read the index, install what is newer, report.
    pub fn round(&self) -> Round {
        let mut r = Round::default();
        if let Some(e) = &self.key_error {
            r.errors.push(format!("keys: {e}"));
        }
        if let Err(e) = fs::create_dir_all(&self.cache) {
            r.errors.push(format!("{}: {e}", self.cache.display()));
        }
        let mut skip = self.load_skip();
        let before = skip.len();
        for root in &self.roots {
            for (name, slot) in slots(root) {
                let s = status(&slot);
                if matches!(s["event"].as_str(), Some("rolled_back" | "not_applied")) {
                    if let Some(t) = s["tried"].as_str() {
                        skip.insert((name, t.to_string()));
                    }
                }
            }
        }
        if skip.len() != before {
            let text: String = skip.iter().map(|(n, v)| format!("{n} {v}\n")).collect();
            if let Err(e) = write_atomic(&self.skip_path(), text.as_bytes()) {
                r.errors.push(e);
            }
        }

        match fetch::read_index(&self.source, &self.trust, Some(&self.cache)) {
            Ok(idx) => {
                self.update(&idx, &skip, &mut r);
                r.pruned = self.prune(&idx);
            }
            Err(e) => r.errors.push(format!("index: {e}")),
        }

        r.report = self.report(&skip, &r);
        let text = serde_json::to_vec_pretty(&r.report).unwrap_or_default();
        if let Err(e) = write_atomic(&self.cache.join(REPORT_FILE), &text) {
            r.errors.push(e);
        }
        if let Some(to) = &self.report_to {
            if let Err(e) = self.send_report(to, &text) {
                r.errors.push(format!("report: {e}"));
            }
        }
        r
    }

    /// Removes cached packages (and their chunk lists) of versions that are
    /// neither running nor kept as `previous`: the cache holds what a
    /// rollback or the next delta download needs, not every download.
    /// Returns the bytes freed.
    fn prune(&self, idx: &Index) -> u64 {
        let mut keep = BTreeSet::new();
        for root in &self.roots {
            for (name, slot) in slots(root) {
                let prev = fs::read_link(slot.join("previous"))
                    .ok()
                    .map(|p| p.to_string_lossy().into_owned());
                for v in [version_of(&slot), prev].into_iter().flatten() {
                    keep.extend(
                        idx.entries
                            .iter()
                            .filter(|e| e.name == name && e.version == v)
                            .map(|e| e.sha256.clone()),
                    );
                }
            }
        }
        let mut freed = 0;
        let Ok(rd) = fs::read_dir(&self.cache) else {
            return 0;
        };
        for ent in rd.flatten() {
            let p = ent.path();
            let (Some(stem), Some(ext)) = (
                p.file_stem().and_then(|s| s.to_str()),
                p.extension().and_then(|s| s.to_str()),
            ) else {
                continue;
            };
            let is_hash = stem.len() == 64 && stem.bytes().all(|b| b.is_ascii_hexdigit());
            if is_hash && matches!(ext, "slot" | "chunks") && !keep.contains(stem) {
                freed += ent.metadata().map_or(0, |m| m.len());
                let _ = fs::remove_file(&p);
            }
        }
        freed
    }

    fn update(&self, idx: &Index, skip: &BTreeSet<(String, String)>, r: &mut Round) {
        let arches = package::runnable_arches();
        let mut todo: Vec<(String, Option<String>, PathBuf)> = Vec::new();
        for root in &self.roots {
            for (name, slot) in slots(root) {
                todo.push((name, version_of(&slot), root.clone()));
            }
        }
        for w in &self.want {
            if !todo.iter().any(|(n, _, _)| n == w) {
                todo.push((w.clone(), None, self.roots[0].clone()));
            }
        }
        for (name, running, root) in todo {
            // A pinned version, else the newest in the channel; never one
            // that has failed here before.
            let pin = self.pins.get(&name).map(String::as_str);
            let Ok(e) = idx.resolve(&name, pin, &self.channel, &arches) else {
                continue;
            };
            if skip.contains(&(name.clone(), e.version.clone())) {
                continue;
            }
            let current = match pin {
                Some(_) => running.as_deref() == Some(e.version.as_str()),
                None => running
                    .as_deref()
                    .is_some_and(|v| version_cmp(&e.version, v).is_le()),
            };
            if current {
                continue;
            }
            let res = fetch::fetch(&self.source, e, &self.cache, &self.trust)
                .and_then(|f| install::install(&f.path, &root, &self.trust));
            match res {
                Ok(_) => r.installed.push((name, e.version.clone())),
                Err(err) => r.errors.push(format!("{name} {}: {err}", e.version)),
            }
        }
    }

    fn report(&self, skip: &BTreeSet<(String, String)>, r: &Round) -> Value {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let slots: Vec<Value> = self
            .roots
            .iter()
            .flat_map(|root| slots(root))
            .map(|(name, slot)| {
                json!({
                    "name": name,
                    "running": version_of(&slot),
                    "previous": fs::read_link(slot.join("previous")).ok().map(|p| p.to_string_lossy().into_owned()),
                    "status": status(&slot),
                    // edgeslotd's view: state, restarts of this version, last exit, RSS.
                    "run": read_json(&slot.join(install::RUN_FILE)),
                })
            })
            .collect();
        json!({
            "device": self.device,
            "channel": self.channel,
            "unix_time": now,
            "slots": slots,
            "failed": skip.iter().map(|(n, v)| json!([n, v])).collect::<Vec<_>>(),
            "installed": r.installed.iter().map(|(n, v)| json!([n, v])).collect::<Vec<_>>(),
            "errors": r.errors,
            // Key ids the device trusts (a release key handover is done
            // when every report names the new key).
            "trusted_keys": self.trusted_keys(),
        })
    }

    /// Applies the repository's key list to the trust folder and takes the
    /// keys trusted from there on; returns what changed. An error stays in
    /// `key_error` for the report and the heartbeat until a later list goes
    /// through.
    pub fn refresh_keys(&mut self, trust_dir: &Path) -> Vec<String> {
        let r = crate::keys::refresh(&self.source, trust_dir, &self.cache).and_then(|changed| {
            if !changed.is_empty() {
                self.trust = Trust::from_dir(trust_dir)?;
            }
            Ok(changed)
        });
        match r {
            Ok(changed) => {
                self.key_error = None;
                changed
            }
            Err(e) => {
                self.key_error = Some(e);
                Vec::new()
            }
        }
    }

    /// Ids of the keys this agent trusts now.
    pub fn trusted_keys(&self) -> Vec<String> {
        match &self.trust {
            Trust::Keys(k) => k.iter().map(edgeslotd::sign::key_id).collect(),
            Trust::AllowUnsigned => Vec::new(),
        }
    }

    /// The fleet heartbeat body (docs/FLEET.md): runtime version (the
    /// runtime slot's, else this tool's), the agent's version (its slot's,
    /// else this binary's), machine, memory, and each plugin slot with
    /// edgeslotd's view of it.
    pub fn heartbeat_body(&self, every: u64) -> Value {
        let mut runtime = None;
        let mut agent = None;
        // The runtime's and the agent's own slots, with their last update.
        let mut own = serde_json::Map::new();
        let plugins: Vec<Value> = self
            .roots
            .iter()
            .flat_map(|root| slots(root))
            .filter_map(|(name, slot)| {
                let version = version_of(&slot);
                if name == "edgeslotd" || name == AGENT_SLOT {
                    let st = status(&slot);
                    own.insert(
                        name.clone(),
                        json!({"version": version, "update": st["event"],
                               "tried": st["tried"], "reason": st["reason"]}),
                    );
                    if name == AGENT_SLOT {
                        agent = version;
                    } else {
                        runtime = version;
                    }
                    return None;
                }
                let run = read_json(&slot.join(install::RUN_FILE));
                let st = status(&slot);
                Some(json!({
                    "name": name,
                    "version": version,
                    "state": run["state"].as_str().unwrap_or("unknown"),
                    "restarts": run["restarts"],
                    "last_exit": run["last_exit"],
                    "rss_kb": run["rss_kb"],
                    "update": st["event"],
                }))
            })
            .collect();
        let (total, avail) = crate::fleet::memory();
        // The disk the slots are on (none installed yet: the agent's cache).
        let disk = self
            .roots
            .iter()
            .chain([&self.cache])
            .find_map(|p| install::disk_state(p));
        let failed: Vec<Value> = self
            .load_skip()
            .iter()
            .map(|(n, v)| json!([n, v]))
            .collect();
        json!({
            "version": runtime.unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string()),
            "agent": agent.unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string()),
            "runtime": own,
            "arch": package::native_arch(),
            "every": every,
            "uptime": crate::fleet::uptime(),
            "mem_kb": total.saturating_sub(avail),
            "mem_total_kb": total,
            "disk_free_kb": disk.map(|d| d.free / 1024),
            "disk_total_kb": disk.map(|d| d.total / 1024),
            // Null when the file system has no fixed number of them.
            "disk_files_free": disk.filter(|d| d.files_total > 0).map(|d| d.files_free),
            "disk_files_total": disk.filter(|d| d.files_total > 0).map(|d| d.files_total),
            "disk_read_only": disk.is_some_and(|d| d.read_only),
            "channel": self.channel,
            "plugins": plugins,
            "failed": failed,
            "configs": crate::fleet::config_states(&self.cache),
            "trusted_keys": self.trusted_keys(),
            "key_error": self.key_error,
        })
    }

    fn send_report(&self, to: &str, text: &[u8]) -> Result<(), String> {
        let file = format!("{}.json", self.device);
        if to.starts_with("http://") || to.starts_with("https://") {
            let base = Url::parse(&if to.ends_with('/') {
                to.to_string()
            } else {
                format!("{to}/")
            })?;
            let url = base.join(&file)?;
            let h = [("Content-Type".to_string(), "application/json".to_string())];
            let reply = http::request("PUT", &url, &h, Some(text), &mut std::io::sink())
                .map_err(|e| format!("{}: {e}", url.to_url_string()))?;
            if !(200..300).contains(&reply.status) {
                return Err(format!("{}: http {}", url.to_url_string(), reply.status));
            }
            Ok(())
        } else {
            let dir = Path::new(to);
            fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            write_atomic(&dir.join(file), text)
        }
    }
}

/// Promotion check over device reports in `dir` (one `<device>.json`
/// each): refuses when any device failed `name version`, and needs at
/// least `min_ok` devices that run it healthy (probation passed, or a
/// first install: no update event and no other `previous`).
pub fn check_reports(
    dir: &Path,
    name: &str,
    version: &str,
    min_ok: usize,
) -> Result<usize, String> {
    check_reports_with(dir, name, version, min_ok, None)
}

/// [`check_reports`], and with `max_restarts` also refuses when a device
/// reports more restarts of the version than that (a version that passed
/// probation but keeps crashing).
pub fn check_reports_with(
    dir: &Path,
    name: &str,
    version: &str,
    min_ok: usize,
    max_restarts: Option<u64>,
) -> Result<usize, String> {
    let mut ok = 0;
    let mut failed = Vec::new();
    let mut crashing = Vec::new();
    let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for e in entries.flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        let Some(v) = fs::read(&p)
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        else {
            continue;
        };
        let device = v["device"].as_str().unwrap_or("?").to_string();
        let bad = v["failed"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|f| f[0] == name && f[1] == version);
        if bad {
            failed.push(device);
            continue;
        }
        let healthy = v["slots"].as_array().into_iter().flatten().any(|s| {
            s["name"] == name
                && s["running"] == version
                && match &s["status"] {
                    // No update event yet: healthy only as a first install
                    // (an update still on probation has another `previous`).
                    Value::Null => s["previous"].is_null() || s["previous"] == version,
                    st => st["event"] == "ok" && st["tried"] == version,
                }
        });
        let restarts = v["slots"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|s| s["name"] == name && s["run"]["version"] == version)
            .filter_map(|s| s["run"]["restarts"].as_u64())
            .max();
        if let (Some(n), Some(max)) = (restarts, max_restarts) {
            if n > max {
                crashing.push(format!("{device} ({n})"));
                continue;
            }
        }
        if healthy {
            ok += 1;
        }
    }
    if !crashing.is_empty() {
        crashing.sort();
        return Err(format!(
            "{name} {version} restarted more than {} times on {} device(s): {}",
            max_restarts.unwrap_or(0),
            crashing.len(),
            crashing.join(", ")
        ));
    }
    if !failed.is_empty() {
        failed.sort();
        return Err(format!(
            "{name} {version} was rolled back on {} device(s): {}",
            failed.len(),
            failed.join(", ")
        ));
    }
    if ok < min_ok {
        return Err(format!(
            "{name} {version} runs healthy on {ok} device(s), {min_ok} needed"
        ));
    }
    Ok(ok)
}
