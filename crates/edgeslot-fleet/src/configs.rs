//! Remote configuration (faz-19/04): a config set is one file for one
//! plugin, sent to the devices a label selector picks. Every change is a
//! new revision, signed with the server's own key; a rollback is a new
//! revision with an older one's content, so a device never has to accept
//! a lower revision than it has. The heartbeat answer lists the sets in
//! effect for the device and carries the content only of those it does
//! not have yet; the agent verifies, writes and reports back.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::api::{App, Caller};
use crate::http::{Request, Response};
use crate::store::{self, Data, Device};

/// Largest configuration file.
pub const MAX_CONTENT: usize = 64 * 1024;
/// Revisions kept per set.
pub const MAX_REVISIONS: usize = 50;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Revision {
    pub rev: u64,
    pub content: String,
    pub sha256: String,
    /// The server key's signature (edgeslotd::sign::config_text).
    pub signature: String,
    pub created: u64,
    pub created_by: String,
    #[serde(default)]
    pub note: String,
    /// Rolled out in waves (faz-32/01); none: every device at once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<Plan>,
}

/// Most waves a staged rollout has.
pub const MAX_WAVES: usize = 10;
/// Longest soak of a wave.
pub const MAX_SOAK: u64 = 7 * 24 * 3600;

/// How a revision reaches the devices in waves (faz-32/01).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Plan {
    /// Cumulative percentages of the set's devices, rising; the last is 100.
    pub waves: Vec<u32>,
    /// Seconds a wave must run the revision before the next one gets it.
    pub soak: u64,
    /// Crash restarts of the plugin allowed per device after the change.
    #[serde(default)]
    pub max_restarts: u64,
}

impl Plan {
    /// The plan in a revision request (`waves`, `soak`, `max_restarts`);
    /// none without `waves`.
    pub fn of(b: &Value) -> Result<Option<Plan>, Response> {
        let bad = |m: &str| Err(Response::error(400, "bad_waves", m));
        let w = match &b["waves"] {
            Value::Null => return Ok(None),
            Value::Array(w) if !w.is_empty() => w,
            _ => return bad("waves: rising percentages, e.g. [1, 10, 100]"),
        };
        let mut waves = Vec::new();
        for v in w {
            match v.as_u64() {
                Some(p)
                    if (1..=100).contains(&p)
                        && waves.last().map_or(true, |&l: &u32| u64::from(l) < p) =>
                {
                    waves.push(p as u32)
                }
                _ => return bad("waves: rising percentages from 1 to 100"),
            }
        }
        if waves.last() != Some(&100) {
            waves.push(100);
        }
        if waves.len() > MAX_WAVES {
            return bad(&format!("waves: at most {MAX_WAVES}"));
        }
        let soak = b["soak"].as_u64().unwrap_or(0);
        if soak > MAX_SOAK {
            return bad(&format!("soak: at most {MAX_SOAK} seconds"));
        }
        Ok(Some(Plan {
            waves,
            soak,
            max_restarts: b["max_restarts"].as_u64().unwrap_or(0).min(100),
        }))
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    Running,
    Paused,
    Halted,
    Done,
}

/// The staged rollout of a set's current revision (faz-32/01). A device
/// the waves have not reached keeps the revision before (`prev`); one that
/// starts to match the set later waits for the end.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Staged {
    pub rev: u64,
    /// What a device outside the reached waves gets (none: nothing).
    pub prev: Option<u64>,
    pub plan: Plan,
    /// The wave in progress (an index into `plan.waves`).
    pub wave: usize,
    pub state: Stage,
    #[serde(default)]
    pub reason: String,
    pub started: u64,
    pub updated: u64,
    /// Since when every reached device online has applied it (0: not yet).
    #[serde(default)]
    pub ok_since: u64,
    /// When each wave started.
    #[serde(default)]
    pub waves_at: Vec<u64>,
    /// The order the matching devices get it in, fixed at the start.
    pub rank: BTreeMap<String, u32>,
    /// Devices an unfinished earlier rollout had reached: they stay reached.
    #[serde(default)]
    pub floor: u32,
    /// Plugin restarts of each reached device when its wave started
    /// (before it had the revision).
    #[serde(default)]
    pub base: BTreeMap<String, u64>,
    /// Reached devices whose plugin was already down (failed, backoff)
    /// then: that alone does not halt the rollout, a further crash does.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub down: std::collections::BTreeSet<String>,
}

impl Staged {
    /// How many devices (by rank) have been reached.
    pub fn reach(&self) -> u32 {
        let n = self.rank.len() as u64;
        let pct = u64::from(
            self.plan
                .waves
                .get(self.wave)
                .copied()
                .unwrap_or(100)
                .min(100),
        );
        let r = (pct * n).div_ceil(100).max(1).min(n) as u32;
        r.max(self.floor)
    }

    pub fn reaches(&self, id: &str) -> bool {
        self.rank.get(id).is_some_and(|&i| i < self.reach())
    }

    fn open(&self) -> bool {
        self.state != Stage::Done
    }

    /// Notes the plugin of each newly reached device as it is now.
    fn note(&mut self, data: &Data, plugin: &str) {
        let new: Vec<String> = self
            .rank
            .keys()
            .filter(|id| self.reaches(id) && !self.base.contains_key(*id))
            .cloned()
            .collect();
        for id in new {
            let run = data
                .devices
                .get(&id)
                .and_then(|d| plugin_run(&d.status, plugin));
            let (state, n) = run.unwrap_or_default();
            if matches!(state.as_str(), "failed" | "backoff") {
                self.down.insert(id.clone());
            }
            self.base.insert(id, n);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ConfigSet {
    pub id: String,
    pub name: String,
    pub plugin: String,
    /// File name in the plugin's config folder.
    pub file: String,
    #[serde(default)]
    pub selector: BTreeMap<String, String>,
    /// Oldest first; the last one is in effect.
    pub revisions: Vec<Revision>,
    /// A revision waiting for a second admin (`serve --require-approval`,
    /// faz-27/03): no device gets it until it is approved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending: Option<Revision>,
    /// The current revision's staged rollout (faz-32/01).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rollout: Option<Staged>,
    pub created: u64,
    pub created_by: String,
    pub updated: u64,
}

impl ConfigSet {
    pub fn current(&self) -> Option<&Revision> {
        self.revisions.last()
    }

    /// The rollout of the current revision, unless it is done.
    pub fn staged(&self) -> Option<&Staged> {
        let cur = self.current()?.rev;
        self.rollout.as_ref().filter(|r| r.open() && r.rev == cur)
    }

    /// The revision device `id` gets (faz-32/01): the current one, unless
    /// its staged rollout has not reached the device: then the one before
    /// (none if there was none).
    pub fn target(&self, id: &str) -> Option<&Revision> {
        match self.staged() {
            Some(r) if !r.reaches(id) => r
                .prev
                .and_then(|p| self.revisions.iter().find(|x| x.rev == p)),
            _ => self.current(),
        }
    }
}

/// Starts (with a plan) or ends the staged rollout after a revision has
/// become current: the devices the set picks get it in the order of a
/// hash of set and device, after those an unfinished earlier rollout
/// had already reached; those keep it and the earlier one's `prev`
/// stays what the others have.
pub(crate) fn stage(data: &Data, s: &mut ConfigSet, plan: Option<Plan>, now: u64) {
    let old = s.rollout.take().filter(|r| r.open());
    let (Some(plan), Some(cur)) = (plan, s.current()) else {
        return;
    };
    let rev = cur.rev;
    let prev = match &old {
        Some(o) => o.prev,
        None => s.revisions.iter().rev().nth(1).map(|r| r.rev),
    };
    let mut first: Vec<(u32, String)> = old
        .as_ref()
        .map(|o| {
            o.rank
                .iter()
                .filter(|(id, _)| o.reaches(id))
                .map(|(id, &i)| (i, id.clone()))
                .collect()
        })
        .unwrap_or_default();
    first.sort();
    let mut order: Vec<String> = first.into_iter().map(|(_, id)| id).collect();
    let floor = order.len() as u32;
    let had: std::collections::BTreeSet<String> = order.iter().cloned().collect();
    let mut rest: Vec<(String, String)> = data
        .devices
        .values()
        .filter(|d| !d.revoked && matches(s, d) && !had.contains(&d.id))
        .map(|d| {
            let h = edgeslotd::sha256::digest(format!("{}:{}", s.id, d.id).as_bytes());
            (edgeslotd::sha256::hex(&h), d.id.clone())
        })
        .collect();
    rest.sort();
    order.extend(rest.into_iter().map(|(_, id)| id));
    s.rollout = Some(Staged {
        rev,
        prev,
        plan,
        wave: 0,
        state: Stage::Running,
        reason: String::new(),
        started: now,
        updated: now,
        ok_since: 0,
        waves_at: vec![now],
        rank: order
            .into_iter()
            .enumerate()
            .map(|(i, id)| (id, i as u32))
            .collect(),
        floor,
        base: BTreeMap::new(),
        down: Default::default(),
    });
    if let Some(r) = s.rollout.as_mut() {
        r.note(data, &s.plugin);
    }
}

/// A plugin's state and crash restarts in a heartbeat.
fn plugin_run(status: &Value, name: &str) -> Option<(String, u64)> {
    status["plugins"].as_array()?.iter().find_map(|p| {
        (p["name"] == name).then(|| {
            (
                p["state"].as_str().unwrap_or("").to_string(),
                p["restarts"].as_u64().unwrap_or(0),
            )
        })
    })
}

/// One step of a running staged rollout: halts it when a reached device
/// refused the revision or its plugin crashed after it; once every
/// reached device online has applied it and `soak` has passed, the next
/// wave starts (or the rollout is done). Returns the events.
pub(crate) fn advance(data: &Data, s: &mut ConfigSet, now: u64) -> Vec<(&'static str, String)> {
    let mut ev = Vec::new();
    let Some(mut r) = s.staged().filter(|r| r.state == Stage::Running).cloned() else {
        return ev;
    };
    let keys = label_keys(s);
    let what = format!("{} {}/{} rev {}", s.id, s.plugin, s.file, r.rev);
    let waves = r.plan.waves.len();
    let mut halt = None;
    let mut blocked = false;
    let mut applied = 0;
    let reached: Vec<String> = r.rank.keys().filter(|id| r.reaches(id)).cloned().collect();
    for id in &reached {
        let Some(d) = data.devices.get(id).filter(|d| !d.revoked) else {
            continue;
        };
        let online = data.live.get(id).is_some_and(|l| l.online);
        match device_state(data, s, &keys, d) {
            ("failed", _, err) => {
                halt.get_or_insert(format!("{} refused it: {err}", d.name));
            }
            ("applied", ..) => {
                applied += 1;
                if let Some((state, n)) = plugin_run(&d.status, &s.plugin) {
                    let b = *r.base.entry(id.clone()).or_insert(n);
                    let crashed = n.saturating_sub(b);
                    let down = matches!(state.as_str(), "failed" | "backoff");
                    if (down && !r.down.contains(id)) || crashed > r.plan.max_restarts {
                        halt.get_or_insert(format!(
                            "{} on {} crashed after the change ({state}, {crashed} restart(s))",
                            s.plugin, d.name
                        ));
                    }
                }
            }
            // The plugin is not installed there: nothing to wait for.
            ("pending", ..) if reported(d, &s.id).is_some_and(|x| x.1 == "waiting") => {}
            ("pending", ..) if online => blocked = true,
            _ => {}
        }
    }
    r.updated = now;
    if let Some(why) = halt {
        r.state = Stage::Halted;
        ev.push((
            "config.halted",
            format!("{what}: halted in wave {}/{waves}: {why}", r.wave + 1),
        ));
        r.reason = why;
    } else if blocked || applied == 0 {
        r.ok_since = 0;
    } else {
        if r.ok_since == 0 {
            r.ok_since = now;
        }
        if now.saturating_sub(r.ok_since) >= r.plan.soak {
            if r.wave + 1 >= waves || r.reach() as usize >= r.rank.len() {
                r.state = Stage::Done;
                ev.push((
                    "config.staged",
                    format!("{what}: every wave applied ({} device(s))", r.rank.len()),
                ));
            } else {
                r.wave += 1;
                r.ok_since = 0;
                r.waves_at.push(now);
                r.note(data, &s.plugin);
                ev.push((
                    "config.wave",
                    format!(
                        "{what}: wave {}/{waves}, {} of {} device(s)",
                        r.wave + 1,
                        r.reach(),
                        r.rank.len()
                    ),
                ));
            }
        }
    }
    // Only a change of substance moves `updated`.
    let was = s.rollout.as_ref().map(|o| Staged {
        updated: now,
        ..o.clone()
    });
    if was.as_ref() != Some(&r) {
        s.rollout = Some(r);
    }
    ev
}

/// A plugin-side file name: 1–64 of `A-Z a-z 0-9 . _ -`, not starting
/// with a dot.
pub fn valid_file(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && !s.starts_with('.')
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
}

fn matches(set: &ConfigSet, d: &Device) -> bool {
    set.selector.iter().all(|(k, v)| d.labels.get(k) == Some(v))
}

/// The sets in effect for a device: for each plugin and file, the
/// matching set with the most specific selector (then the newest).
pub fn effective<'a>(data: &'a Data, d: &Device) -> Vec<&'a ConfigSet> {
    let mut best: BTreeMap<(&str, &str), &ConfigSet> = BTreeMap::new();
    // A set whose first revision waits for approval does not count yet.
    for s in data
        .configs
        .values()
        .filter(|s| s.current().is_some() && matches(s, d))
    {
        let k = (s.plugin.as_str(), s.file.as_str());
        let better = match best.get(&k) {
            None => true,
            Some(b) => (s.selector.len(), s.created, &s.id) > (b.selector.len(), b.created, &b.id),
        };
        if better {
            best.insert(k, s);
        }
    }
    best.into_values().collect()
}

/// What a device last reported for a set: (revision, state, error).
fn reported(d: &Device, id: &str) -> Option<(u64, String, String)> {
    let c = d.status.get("configs")?.get(id)?;
    Some((
        c["rev"].as_u64()?,
        c["state"].as_str().unwrap_or("").to_string(),
        c["error"].as_str().unwrap_or("").to_string(),
    ))
}

/// The label keys a set's current revision uses (faz-31/02), for
/// [`device_state`].
pub(crate) fn label_keys(s: &ConfigSet) -> Vec<String> {
    s.current()
        .and_then(|r| crate::fill::Template::parse(&r.content).ok())
        .map(|t| t.keys)
        .unwrap_or_default()
}

/// A device's state for a set: applied, failed, pending (has not got the
/// current revision yet, or not its refill after a label change),
/// missing_label (the error names the key; it gets nothing) or
/// overridden (a more specific set wins). The revision is the set's, the
/// device's refills taken off. `keys`: [`label_keys`] of the set.
pub(crate) fn device_state(
    data: &Data,
    s: &ConfigSet,
    keys: &[String],
    d: &Device,
) -> (&'static str, Option<u64>, String) {
    let wins = effective(data, d).iter().any(|x| x.id == s.id);
    let rep = reported(d, &s.id);
    let fill = d.fills.get(&s.id);
    let bump = fill.map_or(0, |f| f.bump);
    let rev = rep.as_ref().map(|r| r.0.saturating_sub(bump));
    if !wins {
        return ("overridden", rev, String::new());
    }
    if s.current().is_none() {
        return ("pending", rev, String::new());
    }
    // Not reached by the waves of a staged rollout (faz-32/01).
    let Some(target) = s.target(&d.id) else {
        return ("waiting_wave", rev, String::new());
    };
    let cur = target.rev;
    let held = s.current().is_some_and(|c| c.rev != cur);
    if !keys.is_empty() && !held {
        match crate::fill::values(keys, &d.labels) {
            Err(k) => return ("missing_label", rev, format!("the device has no label {k}")),
            // Labels changed since its last heartbeat: a refill is due.
            Ok(v) if fill.is_some_and(|f| f.rev == cur && f.vals != v) => {
                return ("pending", rev, String::new())
            }
            Ok(_) => {}
        }
    }
    let want = cur + bump;
    match rep {
        Some((r, st, _)) if r == want && st == "applied" && held => {
            ("waiting_wave", rev, String::new())
        }
        Some((r, st, _)) if r == want && st == "applied" => ("applied", rev, String::new()),
        Some((r, st, e)) if r == want && st == "failed" => ("failed", rev, e),
        _ => ("pending", rev, String::new()),
    }
}

impl App {
    /// The `configs` part of a heartbeat answer: every set in effect, with
    /// the content only when the device does not report that revision yet
    /// and `open` (its maintenance window allows it; faz-24/04): without
    /// the content the agent keeps what it has. A set with label variables
    /// (faz-31/02) is filled and signed for the device, under the revision
    /// `set revision + refills`; a device missing one of its labels does
    /// not get it. Returns the items, an event message per refill (a label
    /// the file uses changed) and whether `d.fills` changed.
    pub fn configs_for(
        &self,
        data: &Data,
        d: &mut Device,
        open: bool,
    ) -> (Vec<Value>, Vec<String>, bool) {
        let mut items = Vec::new();
        let mut refills = Vec::new();
        let mut changed = false;
        let before = d.fills.len();
        d.fills.retain(|id, _| data.configs.contains_key(id));
        changed |= d.fills.len() != before;
        for s in effective(data, d) {
            let Some(r) = s.target(&d.id) else { continue };
            let t = self.fills.template(&r.sha256, &r.content);
            let bump = d.fills.get(&s.id).map_or(0, |f| f.bump);
            if t.plain(&r.content) && bump == 0 {
                let mut v = json!({"id": s.id, "plugin": s.plugin, "file": s.file, "rev": r.rev,
                                   "sha256": r.sha256, "signature": r.signature});
                if open && reported(d, &s.id).map(|x| x.0) != Some(r.rev) {
                    v["content"] = json!(r.content);
                }
                items.push(v);
                continue;
            }
            let Ok(vals) = t.values(&d.labels) else {
                continue;
            };
            let f = d.fills.entry(s.id.clone()).or_default();
            if f.rev == r.rev && f.vals != vals {
                f.bump += 1;
                refills.push(format!(
                    "{} {}/{} refilled for {}: {}",
                    s.id,
                    s.plugin,
                    s.file,
                    d.name,
                    vals.trim_end().replace('\n', ", ")
                ));
            }
            if f.rev != r.rev || f.vals != vals {
                f.rev = r.rev;
                f.vals = vals.clone();
                changed = true;
            }
            let rev = r.rev + f.bump;
            let Some(key) = self.key.as_ref() else {
                continue;
            };
            let (sha256, signature) = self.fills.signed((s.id.clone(), rev, vals), || {
                let text = t.fill(&d.labels).unwrap_or_default();
                (
                    edgeslotd::sha256::hex(&edgeslotd::sha256::digest(text.as_bytes())),
                    key.sign_config(&s.id, &s.plugin, &s.file, rev, text.as_bytes()),
                )
            });
            let mut v = json!({"id": s.id, "plugin": s.plugin, "file": s.file, "rev": rev,
                               "sha256": sha256, "signature": signature});
            if open && reported(d, &s.id).map(|x| x.0) != Some(rev) {
                v["content"] = json!(t.fill(&d.labels).unwrap_or_default());
            }
            items.push(v);
        }
        (items, refills, changed)
    }

    /// What a device would get for a set: `content` (default the current
    /// revision's) filled with its labels (faz-31/02).
    fn config_preview(&self, s: &ConfigSet, b: &Value) -> Response {
        let device = b["device"].as_str().unwrap_or("");
        let content = match b["content"].as_str() {
            Some(c) => c.to_string(),
            None => match s.pending.as_ref().or(s.current()) {
                Some(r) => r.content.clone(),
                None => String::new(),
            },
        };
        let t = match crate::fill::Template::parse(&content) {
            Ok(t) => t,
            Err(e) => return Response::error(400, "bad_template", &e),
        };
        let Some(d) = self.store.read(|data| data.devices.get(device).cloned()) else {
            return Response::error(404, "not_found", "no such device");
        };
        if !matches(s, &d) {
            return Response::error(
                409,
                "not_selected",
                "the set's selector does not pick this device",
            );
        }
        match t.fill(&d.labels) {
            Ok(text) => Response::json(
                200,
                &json!({"device": d.id, "name": d.name, "keys": t.keys, "content": text,
                        "missing": null}),
            ),
            Err(k) => Response::json(
                200,
                &json!({"device": d.id, "name": d.name, "keys": t.keys, "content": null,
                        "missing": k}),
            ),
        }
    }

    /// `GET configs/<id>/diff?from=N&to=M[&device=ID]` (faz-33/01): the
    /// line diff of two kept revisions (the pending one included); by
    /// default the revision waiting for approval, or else the current one,
    /// against the one before it. With `device`, both texts as filled with
    /// that device's labels. Revision 0 is the empty text.
    fn config_diff(&self, s: &ConfigSet, req: &Request) -> Result<Response, Response> {
        let num = |k: &str| -> Result<Option<u64>, Response> {
            match req.query(k) {
                None | Some("") => Ok(None),
                Some(v) => v.parse().map(Some).map_err(|_| {
                    Response::error(400, "bad_rev", &format!("{k}: a revision number"))
                }),
            }
        };
        let to = match num("to")? {
            Some(n) => n,
            None => s.pending.as_ref().or(s.current()).map_or(0, |r| r.rev),
        };
        let from = match num("from")? {
            Some(n) => n,
            None => s
                .revisions
                .iter()
                .map(|r| r.rev)
                .filter(|&r| r < to)
                .max()
                .unwrap_or(0),
        };
        let side = |n: u64| -> Result<(Value, String), Response> {
            if n == 0 {
                return Ok((json!({"rev": 0}), String::new()));
            }
            let r = s
                .revisions
                .iter()
                .chain(s.pending.as_ref())
                .find(|r| r.rev == n)
                .ok_or_else(|| {
                    Response::error(
                        404,
                        "not_found",
                        &format!("no revision {n} (or no longer kept)"),
                    )
                })?;
            let pending = s.pending.as_ref().is_some_and(|p| p.rev == n);
            Ok((
                json!({"rev": r.rev, "sha256": r.sha256, "created": r.created,
                       "created_by": r.created_by, "note": r.note, "pending": pending}),
                r.content.clone(),
            ))
        };
        let (fv, mut old) = side(from)?;
        let (tv, mut new) = side(to)?;
        let mut dev = Value::Null;
        if let Some(id) = req.query("device").filter(|v| !v.is_empty()) {
            let d = self
                .store
                .read(|data| data.devices.get(id).cloned())
                .ok_or_else(|| Response::error(404, "not_found", "no such device"))?;
            if !matches(s, &d) {
                return Err(Response::error(
                    409,
                    "not_selected",
                    "the set's selector does not pick this device",
                ));
            }
            for (n, text) in [(from, &mut old), (to, &mut new)] {
                let t = crate::fill::Template::parse(text)
                    .map_err(|e| Response::error(400, "bad_template", &e))?;
                *text = t.fill(&d.labels).map_err(|k| {
                    Response::error(
                        409,
                        "missing_label",
                        &format!(
                            "{} has no label {k}: revision {n} is not sent to it",
                            d.name
                        ),
                    )
                })?;
            }
            dev = json!({"id": d.id, "name": d.name});
        }
        let on = if dev.is_null() {
            String::new()
        } else {
            format!(" for {}", dev["name"].as_str().unwrap_or(""))
        };
        let label = |n: u64| format!("{}/{} rev {n}{on}", s.plugin, s.file);
        let Some(mut v) = crate::diff::view(&old, &new, &label(from), &label(to)) else {
            return Err(Response::error(
                413,
                "too_large",
                "the revisions differ in too many lines to compare here",
            ));
        };
        v["set"] = json!(s.id);
        v["from"] = fv;
        v["to"] = tv;
        v["device"] = dev;
        Ok(Response::json(200, &v))
    }

    fn sign_revision(&self, s: &ConfigSet, rev: u64, content: &str) -> Result<String, Response> {
        let key = self
            .key
            .as_ref()
            .ok_or_else(|| Response::error(503, "no_key", "the server has no signing key"))?;
        Ok(key.sign_config(&s.id, &s.plugin, &s.file, rev, content.as_bytes()))
    }

    fn revision(
        &self,
        s: &ConfigSet,
        content: &str,
        note: &str,
        who: &str,
    ) -> Result<Revision, Response> {
        if content.len() > MAX_CONTENT {
            return Err(Response::error(
                413,
                "too_large",
                &format!("a configuration file is at most {MAX_CONTENT} bytes"),
            ));
        }
        if let Err(e) = crate::fill::Template::parse(content) {
            return Err(Response::error(400, "bad_template", &e));
        }
        let rev = s.current().map_or(1, |r| r.rev + 1);
        if s.pending.is_some() {
            return Err(Response::error(
                409,
                "pending",
                "a revision of this set waits for approval: approve or reject it first",
            ));
        }
        Ok(Revision {
            rev,
            content: content.to_string(),
            sha256: edgeslotd::sha256::hex(&edgeslotd::sha256::digest(content.as_bytes())),
            signature: self.sign_revision(s, rev, content)?,
            created: self.now(),
            created_by: who.to_string(),
            note: note.chars().take(200).collect(),
            plan: None,
        })
    }

    /// A set for the panel and the API: with `full`, every revision and
    /// each matching device's state; otherwise counts.
    pub fn config_view(&self, s: &ConfigSet, full: bool) -> Value {
        let now = self.now();
        let keys = label_keys(s);
        let (counts, devices) = self.store.read(|data| {
            let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
            let mut devices = Vec::new();
            for d in data
                .devices
                .values()
                .filter(|d| !d.revoked && matches(s, d))
            {
                // A set with no approved revision yet is in effect nowhere.
                if s.current().is_none() {
                    break;
                }
                let (mut st, rev, err) = device_state(data, s, &keys, d);
                // Not sent while its maintenance window is closed (faz-24/04).
                if st == "pending" && !crate::windows::allowed(data, d, now) {
                    st = "waiting_window";
                }
                *counts.entry(st).or_default() += 1;
                if full {
                    devices.push(json!({"id": d.id, "name": d.name, "state": st, "rev": rev,
                                        "error": err, "last_seen": d.last_seen}));
                }
            }
            (json!(counts), devices)
        });
        let cur = s.current();
        let mut v = json!({
            "id": s.id, "name": s.name, "plugin": s.plugin, "file": s.file,
            "selector": s.selector, "rev": cur.map(|r| r.rev), "sha256": cur.map(|r| &r.sha256),
            "created": s.created, "created_by": s.created_by, "updated": s.updated,
            "counts": counts, "keys": keys,
        });
        if let Some(p) = &s.pending {
            v["pending"] = if full {
                json!(p)
            } else {
                json!({"rev": p.rev, "created": p.created, "created_by": p.created_by, "note": p.note})
            };
        }
        if let Some(r) = s
            .rollout
            .as_ref()
            .filter(|r| cur.is_some_and(|c| c.rev == r.rev))
        {
            v["rollout"] = json!({
                "rev": r.rev, "prev": r.prev, "waves": r.plan.waves, "soak": r.plan.soak,
                "max_restarts": r.plan.max_restarts, "wave": r.wave, "state": r.state,
                "reason": r.reason, "started": r.started, "updated": r.updated,
                "ok_since": r.ok_since, "waves_at": r.waves_at, "reach": r.reach(),
                "total": r.rank.len(),
            });
        }
        if full {
            v["revisions"] = json!(s.revisions.iter().rev().collect::<Vec<_>>());
            v["devices"] = json!(devices);
        }
        v
    }

    pub fn config_api(
        &self,
        m: &str,
        rest: &[&str],
        req: &Request,
        caller: &Caller,
    ) -> Option<Response> {
        let who = caller.name().to_string();
        let body = || serde_json::from_slice::<Value>(&req.body).unwrap_or(Value::Null);
        let bad = |c: &str, msg: &str| Response::error(400, c, msg);
        let get = |id: &str| self.store.read(|d| d.configs.get(id).cloned());
        let not_found = || Response::error(404, "not_found", "no such config set");
        Some(match (m, rest) {
            ("GET", ["configs"]) => {
                let mut list: Vec<ConfigSet> =
                    self.store.read(|d| d.configs.values().cloned().collect());
                list.sort_by(|a, b| {
                    (&a.plugin, &a.file, &a.name).cmp(&(&b.plugin, &b.file, &b.name))
                });
                let list: Vec<Value> = list.iter().map(|s| self.config_view(s, false)).collect();
                Response::json(200, &json!({ "configs": list }))
            }
            ("POST", ["configs"]) => {
                let b = body();
                let plugin = b["plugin"].as_str().unwrap_or("");
                let file = b["file"].as_str().unwrap_or("");
                if !store::valid_id(plugin) {
                    return Some(bad("bad_plugin", "plugin: a plugin name"));
                }
                if !valid_file(file) {
                    return Some(bad(
                        "bad_file",
                        "file: 1-64 of A-Z a-z 0-9 . _ -, not starting with a dot",
                    ));
                }
                let selector: BTreeMap<String, String> = match b.get("selector") {
                    None | Some(Value::Null) => BTreeMap::new(),
                    Some(v) => match serde_json::from_value(v.clone()) {
                        Ok(s) => s,
                        Err(_) => return Some(bad("bad_selector", "selector: {label: value}")),
                    },
                };
                if !selector
                    .iter()
                    .all(|(k, v)| crate::devices::valid_label(k) && crate::devices::valid_label(v))
                {
                    return Some(bad("bad_selector", "selector: label keys and values"));
                }
                let Some(content) = b["content"].as_str() else {
                    return Some(bad("bad_content", "content: the file's text"));
                };
                let now = self.now();
                let mut s = ConfigSet {
                    id: format!("c{}", store::hex(&store::random(5))),
                    name: b["name"]
                        .as_str()
                        .filter(|n| !n.trim().is_empty())
                        .map_or_else(
                            || format!("{plugin}/{file}"),
                            |n| n.trim().chars().take(80).collect(),
                        ),
                    plugin: plugin.to_string(),
                    file: file.to_string(),
                    selector,
                    revisions: Vec::new(),
                    pending: None,
                    rollout: None,
                    created: now,
                    created_by: who.clone(),
                    updated: now,
                };
                let plan = match Plan::of(&b) {
                    Ok(p) => p,
                    Err(e) => return Some(e),
                };
                let mut r = match self.revision(&s, content, b["note"].as_str().unwrap_or(""), &who)
                {
                    Ok(r) => r,
                    Err(e) => return Some(e),
                };
                r.plan = plan;
                let held = self
                    .require_approval
                    .load(std::sync::atomic::Ordering::Relaxed);
                if held {
                    s.pending = Some(r);
                } else {
                    s.revisions.push(r);
                }
                let msg = format!(
                    "{} {}/{} rev 1 for {}{}",
                    s.id,
                    s.plugin,
                    s.file,
                    selector_text(&s.selector),
                    if held { ", waiting for approval" } else { "" }
                );
                match self.store.update(|tx| {
                    if !held {
                        let plan = s.current().and_then(|r| r.plan.clone());
                        stage(&tx.data, &mut s, plan, now);
                    }
                    let saved = s.clone();
                    tx.put(s)?;
                    tx.event("config.create", "", &who, msg);
                    Ok::<ConfigSet, String>(saved)
                }) {
                    Ok(saved) => Response::json(201, &self.config_view(&saved, true)),
                    Err(e) => Response::error(500, "store", &e),
                }
            }
            ("GET", ["configs", id]) => match get(id) {
                Some(s) => Response::json(200, &self.config_view(&s, true)),
                None => not_found(),
            },
            ("GET", ["configs", id, "diff"]) => match get(id) {
                Some(s) => self.config_diff(&s, req).unwrap_or_else(|e| e),
                None => not_found(),
            },
            ("POST", ["configs", id, "preview"]) => match get(id) {
                Some(s) => self.config_preview(&s, &body()),
                None => not_found(),
            },
            ("POST", ["configs", id, action @ ("revisions" | "rollback")]) => {
                let Some(mut s) = get(id) else {
                    return Some(not_found());
                };
                let b = body();
                let (content, note) = if *action == "rollback" {
                    let Some(to) = b["rev"].as_u64() else {
                        return Some(bad("bad_rev", "rev: the revision to go back to"));
                    };
                    let Some(old) = s.revisions.iter().find(|r| r.rev == to) else {
                        return Some(Response::error(
                            404,
                            "not_found",
                            "no such revision (or no longer kept)",
                        ));
                    };
                    (old.content.clone(), format!("rollback to rev {to}"))
                } else {
                    let Some(c) = b["content"].as_str() else {
                        return Some(bad("bad_content", "content: the file's text"));
                    };
                    (c.to_string(), b["note"].as_str().unwrap_or("").to_string())
                };
                if s.current().is_some_and(|r| r.content == content) {
                    return Some(Response::error(
                        409,
                        "unchanged",
                        "the content is the current revision's",
                    ));
                }
                let plan = match Plan::of(&b) {
                    Ok(p) => p,
                    Err(e) => return Some(e),
                };
                let mut r = match self.revision(&s, &content, &note, &who) {
                    Ok(r) => r,
                    Err(e) => return Some(e),
                };
                r.plan = plan;
                let msg = format!(
                    "{} {}/{} rev {}{}{}",
                    s.id,
                    s.plugin,
                    s.file,
                    r.rev,
                    r.plan.as_ref().map_or(String::new(), waves_text),
                    if note.is_empty() {
                        String::new()
                    } else {
                        format!(": {note}")
                    }
                );
                let held = self
                    .require_approval
                    .load(std::sync::atomic::Ordering::Relaxed);
                let msg = if held {
                    s.pending = Some(r);
                    format!("{msg}, waiting for approval")
                } else {
                    s.revisions.push(r);
                    if s.revisions.len() > MAX_REVISIONS {
                        s.revisions.remove(0);
                    }
                    msg
                };
                s.updated = self.now();
                let kind = if *action == "rollback" {
                    "config.rollback"
                } else {
                    "config.update"
                };
                let now = self.now();
                match self.store.update(|tx| {
                    if !held {
                        let plan = s.current().and_then(|r| r.plan.clone());
                        stage(&tx.data, &mut s, plan, now);
                    }
                    let saved = s.clone();
                    tx.put(s)?;
                    tx.event(kind, "", &who, msg);
                    Ok::<ConfigSet, String>(saved)
                }) {
                    Ok(saved) => Response::json(200, &self.config_view(&saved, true)),
                    Err(e) => Response::error(500, "store", &e),
                }
            }
            ("POST", ["configs", id, "rollout"]) => self.config_rollout(id, &body(), &who),
            ("POST", ["configs", id, action @ ("approve" | "reject")]) => {
                self.decide_config(id, action, req, caller)
            }
            ("DELETE", ["configs", id]) => {
                let Some(s) = get(id) else {
                    return Some(not_found());
                };
                let msg = format!(
                    "{} {}/{} deleted (devices keep their file)",
                    s.id, s.plugin, s.file
                );
                match self.store.update(|tx| {
                    tx.remove::<ConfigSet>(&s.id)?;
                    tx.event("config.delete", "", &who, msg);
                    Ok::<(), String>(())
                }) {
                    Ok(()) => Response::json(200, &json!({"deleted": s.id})),
                    Err(e) => Response::error(500, "store", &e),
                }
            }
            (_, ["configs", ..]) => {
                Response::error(405, "method_not_allowed", "method not allowed")
            }
            _ => return None,
        })
    }
}

impl App {
    /// Approves or rejects a set's pending revision (faz-27/03; the rules
    /// in [`crate::approval::may`]). A rejected first revision takes the
    /// set away: it never was in effect.
    fn decide_config(&self, id: &str, action: &str, req: &Request, caller: &Caller) -> Response {
        let who = caller.name().to_string();
        let note = crate::approval::note(req);
        let now = self.now();
        let r = self.store.update(|tx| {
            let Some(mut s) = tx.data.configs.get(id).cloned() else {
                return Err(Response::error(404, "not_found", "no such config set"));
            };
            let Some(p) = s.pending.take() else {
                return Err(Response::error(
                    409,
                    "state",
                    "no revision of this set waits for approval",
                ));
            };
            let own = crate::approval::may(action, caller, &p.created_by, "a revision")?;
            let with = crate::approval::with(&note);
            let rev = p.rev;
            let gone = if action == "approve" {
                let plan = p.plan.clone();
                s.revisions.push(p);
                if s.revisions.len() > MAX_REVISIONS {
                    s.revisions.remove(0);
                }
                stage(&tx.data, &mut s, plan, now);
                false
            } else {
                s.revisions.is_empty()
            };
            s.updated = now;
            let what = format!("{} {}/{} rev {rev}", s.id, s.plugin, s.file);
            let msg = match (action, own) {
                ("approve", _) => format!("{what}: approved{with}"),
                (_, true) => format!("{what}: withdrawn{with}"),
                _ => format!("{what}: rejected{with}"),
            };
            if gone {
                tx.remove::<ConfigSet>(&s.id)
                    .map_err(|e| Response::error(500, "store", &e))?;
            } else {
                tx.put(s.clone())
                    .map_err(|e| Response::error(500, "store", &e))?;
            }
            tx.event(&format!("config.{action}"), "", &who, msg);
            Ok((s, gone))
        });
        match r {
            Ok((_, true)) => Response::json(200, &json!({"deleted": id})),
            Ok((s, false)) => Response::json(200, &self.config_view(&s, true)),
            Err(e) => e,
        }
    }
}

impl App {
    /// Pauses or resumes a set's staged rollout (faz-32/01); resuming a
    /// halted one counts crashes afresh.
    fn config_rollout(&self, id: &str, b: &Value, who: &str) -> Response {
        let action = b["action"].as_str().unwrap_or("");
        let now = self.now();
        let r = self.store.update(|tx| {
            let Some(mut s) = tx.data.configs.get(id).cloned() else {
                return Err(Response::error(404, "not_found", "no such config set"));
            };
            let Some(mut r) = s.staged().cloned() else {
                return Err(Response::error(
                    409,
                    "state",
                    "the set's current revision is not being rolled out in waves",
                ));
            };
            let (from, to): (&[Stage], Stage) = match action {
                "pause" => (&[Stage::Running], Stage::Paused),
                "resume" => (&[Stage::Paused, Stage::Halted], Stage::Running),
                _ => {
                    return Err(Response::error(
                        400,
                        "bad_action",
                        "action: pause or resume",
                    ))
                }
            };
            if !from.contains(&r.state) {
                return Err(Response::error(
                    409,
                    "state",
                    &format!("the rollout is {:?}", r.state).to_lowercase(),
                ));
            }
            r.state = to;
            r.updated = now;
            r.ok_since = 0;
            if to == Stage::Running {
                r.reason.clear();
                r.base.clear();
                r.down.clear();
                r.note(&tx.data, &s.plugin);
            }
            let msg = format!(
                "{} {}/{} rev {}: {action}d at wave {}/{}",
                s.id,
                s.plugin,
                s.file,
                r.rev,
                r.wave + 1,
                r.plan.waves.len()
            );
            s.rollout = Some(r);
            s.updated = now;
            tx.put(s.clone())
                .map_err(|e| Response::error(500, "store", &e))?;
            tx.event(&format!("config.{action}"), "", who, msg);
            Ok(s)
        });
        match r {
            Ok(s) => Response::json(200, &self.config_view(&s, true)),
            Err(e) => e,
        }
    }

    /// Moves the staged rollouts of configuration sets on; the server's
    /// tick calls it.
    pub fn configs_tick(&self) {
        let now = self.now();
        self.store.update(|tx| {
            let ids: Vec<String> = tx
                .data
                .configs
                .values()
                .filter(|s| s.staged().is_some_and(|r| r.state == Stage::Running))
                .map(|s| s.id.clone())
                .collect();
            for id in ids {
                let Some(mut s) = tx.data.configs.get(&id).cloned() else {
                    continue;
                };
                let ev = advance(&tx.data, &mut s, now);
                if tx.data.configs.get(&id) != Some(&s) {
                    let _ = tx.put(s);
                }
                for (kind, msg) in ev {
                    tx.event(kind, "", "", msg);
                }
            }
        });
    }
}

fn waves_text(p: &Plan) -> String {
    let w: Vec<String> = p.waves.iter().map(|w| format!("{w}%")).collect();
    format!(" in waves {} (soak {} s)", w.join("/"), p.soak)
}

fn selector_text(sel: &BTreeMap<String, String>) -> String {
    if sel.is_empty() {
        return "all devices".into();
    }
    sel.iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join(",")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::users::Role;
    use std::sync::atomic::Ordering;

    #[test]
    fn a_revision_waits_for_another_admin_before_any_device_gets_it() {
        let dir = std::env::temp_dir().join(format!("es-fleet-cfg-ap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = App::new(store::Store::open(&dir).unwrap());
        app.require_approval.store(true, Ordering::Relaxed);
        app.store.update(|tx| {
            let d: Device = serde_json::from_value(json!({
                "id": "d00", "name": "gw", "public_key": "", "enrolled": 0,
            }))
            .unwrap();
            tx.put(d).unwrap();
        });
        let call = |path: &[&str], body: &str, name: &str, role: Role| {
            let caller = Caller {
                role,
                ..Caller::test(name)
            };
            let req = Request {
                method: "POST".into(),
                body: body.as_bytes().to_vec(),
                ..Default::default()
            };
            let r = app.config_api("POST", path, &req, &caller).unwrap();
            let v: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
            (r.status, v)
        };
        let in_effect = || {
            app.store.read(|d| {
                let dev = &d.devices["d00"];
                effective(d, dev)
                    .iter()
                    .map(|s| s.id.clone())
                    .collect::<Vec<_>>()
            })
        };
        let new = r#"{"plugin": "meter", "file": "meter.toml", "content": "a = 1\n"}"#;
        let (s, v) = call(&["configs"], new, "olga", Role::Operator);
        assert_eq!(s, 201, "{v}");
        assert_eq!(v["pending"]["rev"], 1, "{v}");
        let id = v["id"].as_str().unwrap().to_string();
        assert!(in_effect().is_empty());
        // One proposal at a time.
        let revise = ["configs", id.as_str(), "revisions"];
        let (s, _) = call(&revise, r#"{"content": "a = 2\n"}"#, "olga", Role::Operator);
        assert_eq!(s, 409);
        let approve = ["configs", id.as_str(), "approve"];
        assert_eq!(call(&approve, "", "otto", Role::Operator).0, 403);
        let (s, v) = call(&approve, "", "olga", Role::Admin);
        assert_eq!(
            (s, v["error"]["code"].as_str()),
            (403, Some("own_proposal"))
        );
        let (s, v) = call(&approve, r#"{"note": "ok"}"#, "ada", Role::Admin);
        assert_eq!(s, 200, "{v}");
        assert!(v.get("pending").is_none_or(Value::is_null), "{v}");
        assert_eq!(in_effect(), vec![id.clone()]);
        // A second revision waits too; the first stays in effect meanwhile.
        let (s, _) = call(&revise, r#"{"content": "a = 2\n"}"#, "olga", Role::Operator);
        assert_eq!(s, 200);
        let content = || {
            app.store
                .read(|d| d.configs[&id].current().unwrap().content.clone())
        };
        assert_eq!(content(), "a = 1\n");
        let reject = ["configs", id.as_str(), "reject"];
        assert_eq!(call(&reject, "", "ada", Role::Admin).0, 200);
        assert_eq!(content(), "a = 1\n");
        assert_eq!(call(&approve, "", "ada", Role::Admin).0, 409);
        // A rejected new set goes away; its proposer may withdraw it.
        let new2 = r#"{"plugin": "meter", "file": "other.toml", "content": "b = 1\n"}"#;
        let (_, v) = call(&["configs"], new2, "olga", Role::Operator);
        let id2 = v["id"].as_str().unwrap().to_string();
        let (s, v) = call(
            &["configs", id2.as_str(), "reject"],
            "",
            "olga",
            Role::Operator,
        );
        assert_eq!((s, v["deleted"].as_str()), (200, Some(id2.as_str())));
        assert!(app.store.read(|d| !d.configs.contains_key(&id2)));
        let msgs: Vec<String> = app.store.read(|d| {
            d.events
                .iter()
                .filter(|e| e.kind.starts_with("config."))
                .map(|e| e.message.clone())
                .collect()
        });
        assert!(msgs.iter().any(|m| m.contains("approved")), "{msgs:?}");
        assert!(msgs.iter().any(|m| m.contains("withdrawn")), "{msgs:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn label_variables_fill_per_device_and_a_label_change_refills() {
        let dir = std::env::temp_dir().join(format!("es-fleet-cfg-fill-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut app = App::new(store::Store::open(&dir).unwrap());
        app.key = Some(edgeslotd::sign::Signer::from_seed([5; 32]));
        let public = app.key.as_ref().unwrap().public_hex();
        app.store.update(|tx| {
            for (id, labels) in [
                ("d1", json!({"site": "izmir", "unit": "1"})),
                ("d2", json!({"site": "bursa", "unit": "2"})),
                ("d3", json!({"site": "ankara"})),
            ] {
                let d: Device = serde_json::from_value(json!({
                    "id": id, "name": id, "public_key": "", "enrolled": 0, "labels": labels,
                }))
                .unwrap();
                tx.put(d).unwrap();
            }
        });
        let call = |m: &str, path: &[&str], body: Value| {
            let req = Request {
                method: m.into(),
                body: serde_json::to_vec(&body).unwrap(),
                ..Default::default()
            };
            let r = app.config_api(m, path, &req, &Caller::test("ada")).unwrap();
            let v: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
            (r.status, v)
        };
        // A bad variable is refused when saved.
        let (s, v) = call(
            "POST",
            &["configs"],
            json!({"plugin": "meter", "file": "m.toml", "content": "a = 1\nb = ${label:unit"}),
        );
        assert_eq!(
            (s, v["error"]["code"].as_str()),
            (400, Some("bad_template")),
            "{v}"
        );
        assert!(v["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("line 2:"));
        let content =
            "site = \"${label:site}\"\naddress = ${label:unit}\nraw = \"$${label:site}\"\n";
        let (s, v) = call(
            "POST",
            &["configs"],
            json!({"plugin": "meter", "file": "m.toml", "content": content}),
        );
        assert_eq!(s, 201, "{v}");
        let id = v["id"].as_str().unwrap().to_string();
        // One heartbeat of a device: what it gets, as the agent checks it.
        let beat = |dev: &str| {
            let mut d = app.store.read(|data| data.devices[dev].clone());
            let (items, refills, _) = app.store.read(|data| app.configs_for(data, &mut d, true));
            app.store.update(|tx| {
                for m in &refills {
                    tx.event("config.refill", dev, "", m.clone());
                }
                tx.put(d.clone()).unwrap();
            });
            items.iter().find(|c| c["id"] == id.as_str()).map(|c| {
                let rev = c["rev"].as_u64().unwrap();
                // No content: the device reports this revision already.
                let Some(text) = c["content"].as_str().map(str::to_string) else {
                    return (rev, String::new());
                };
                assert!(edgeslotd::sign::verify_config(
                    &public,
                    c["signature"].as_str().unwrap(),
                    &id,
                    "meter",
                    "m.toml",
                    rev,
                    text.as_bytes(),
                ));
                assert_eq!(
                    c["sha256"],
                    edgeslotd::sha256::hex(&edgeslotd::sha256::digest(text.as_bytes()))
                );
                (rev, text)
            })
        };
        let applied = |dev: &str, rev: u64| {
            app.store.update(|tx| {
                let mut d = tx.data.devices[dev].clone();
                d.status = json!({"configs": {id.as_str(): {"rev": rev, "state": "applied"}}});
                tx.put(d).unwrap();
            })
        };
        let state = |dev: &str| {
            let v = call("GET", &["configs", id.as_str()], Value::Null).1;
            v["devices"]
                .as_array()
                .unwrap()
                .iter()
                .find(|x| x["id"] == dev)
                .map(|x| (x["state"].as_str().unwrap().to_string(), x["rev"].clone()))
                .unwrap()
        };
        let (r1, t1) = beat("d1").unwrap();
        let (r2, t2) = beat("d2").unwrap();
        assert_eq!((r1, r2), (1, 1));
        assert_eq!(
            t1,
            "site = \"izmir\"\naddress = 1\nraw = \"${label:site}\"\n"
        );
        assert_eq!(
            t2,
            "site = \"bursa\"\naddress = 2\nraw = \"${label:site}\"\n"
        );
        // No unit label: nothing sent, and the panel says why.
        assert!(beat("d3").is_none());
        assert_eq!(state("d3").0, "missing_label");
        applied("d1", 1);
        assert_eq!(state("d1"), ("applied".into(), json!(1)));
        // A label the file uses changes: due at once, then a refill under
        // a higher revision, with no new revision of the set.
        app.store.update(|tx| {
            let mut d = tx.data.devices["d1"].clone();
            d.labels.insert("unit".into(), "9".into());
            tx.put(d).unwrap();
        });
        assert_eq!(state("d1").0, "pending");
        let (r, t) = beat("d1").unwrap();
        assert_eq!(r, 2);
        assert!(t.contains("address = 9"));
        applied("d1", 2);
        assert_eq!(state("d1"), ("applied".into(), json!(1)));
        // A label it does not use changes nothing.
        app.store.update(|tx| {
            let mut d = tx.data.devices["d1"].clone();
            d.labels.insert("line".into(), "x".into());
            tx.put(d).unwrap();
        });
        assert_eq!(beat("d1").unwrap().0, 2);
        // A new revision of the set stays above the refills.
        let (s, _) = call(
            "POST",
            &["configs", id.as_str(), "revisions"],
            json!({"content": "address = ${label:unit}\n"}),
        );
        assert_eq!(s, 200);
        assert_eq!(beat("d1").unwrap(), (3, "address = 9\n".to_string()));
        assert_eq!(beat("d2").unwrap(), (2, "address = 2\n".to_string()));
        // The editor's preview: a draft filled for one device.
        let (s, v) = call(
            "POST",
            &["configs", id.as_str(), "preview"],
            json!({"device": "d2", "content": "x = ${label:site}"}),
        );
        assert_eq!((s, v["content"].as_str()), (200, Some("x = bursa")), "{v}");
        let (_, v) = call(
            "POST",
            &["configs", id.as_str(), "preview"],
            json!({"device": "d3"}),
        );
        assert_eq!(v["missing"], "unit");
        let events: Vec<String> = app.store.read(|d| {
            d.events
                .iter()
                .filter(|e| e.kind == "config.refill")
                .map(|e| e.message.clone())
                .collect()
        });
        assert_eq!(events.len(), 1, "{events:?}");
        assert!(events[0].contains("unit=9"), "{events:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn waves_reach_the_devices_in_turn_and_a_crash_halts_the_rest() {
        let dir = std::env::temp_dir().join(format!("es-fleet-cfg-waves-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut app = App::new(store::Store::open(&dir).unwrap());
        app.key = Some(edgeslotd::sign::Signer::from_seed([5; 32]));
        let devs: Vec<String> = (0..10).map(|i| format!("d{i}")).collect();
        app.store.update(|tx| {
            for id in &devs {
                let d: Device = serde_json::from_value(json!({
                    "id": id, "name": id, "public_key": "", "enrolled": 0,
                }))
                .unwrap();
                tx.put(d).unwrap();
                tx.data.live.insert(
                    id.clone(),
                    store::Live {
                        last_seen: 1,
                        online: true,
                        written: 1,
                    },
                );
            }
        });
        let t0 = 1_000_000;
        app.clock.store(t0, Ordering::Relaxed);
        let call = |m: &str, path: &[&str], body: Value| {
            let req = Request {
                method: m.into(),
                body: serde_json::to_vec(&body).unwrap(),
                ..Default::default()
            };
            let r = app.config_api(m, path, &req, &Caller::test("ada")).unwrap();
            let v: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
            (r.status, v)
        };
        let (s, v) = call(
            "POST",
            &["configs"],
            json!({"plugin": "meter", "file": "m.toml", "content": "a = 1\n"}),
        );
        assert_eq!(s, 201, "{v}");
        let id = v["id"].as_str().unwrap().to_string();
        // The revision a device gets in a heartbeat.
        let beat = |dev: &str| {
            let mut d = app.store.read(|data| data.devices[dev].clone());
            let (items, _, _) = app.store.read(|data| app.configs_for(data, &mut d, true));
            items
                .iter()
                .find(|c| c["id"] == id.as_str())
                .and_then(|c| c["rev"].as_u64())
        };
        // The device reports a revision applied and its plugin's state.
        let report_as = |dev: &str, rev: u64, restarts: u64, state: &str| {
            app.store.update(|tx| {
                let mut d = tx.data.devices[dev].clone();
                d.status = json!({
                    "configs": {id.as_str(): {"rev": rev, "state": "applied"}},
                    "plugins": [{"name": "meter", "state": state, "restarts": restarts}],
                });
                tx.put(d).unwrap();
            })
        };
        let report = |dev: &str, rev: u64, restarts: u64| report_as(dev, rev, restarts, "running");
        for d in &devs {
            assert_eq!(beat(d), Some(1));
            report(d, 1, 0);
        }
        // Bad waves are refused.
        for w in [json!([50, 10]), json!([0]), json!("x"), json!([101])] {
            let (s, v) = call(
                "POST",
                &["configs", &id, "revisions"],
                json!({"content": "a = 2\n", "waves": w}),
            );
            assert_eq!((s, v["error"]["code"].as_str()), (400, Some("bad_waves")));
        }
        let (s, v) = call(
            "POST",
            &["configs", &id, "rollout"],
            json!({"action": "pause"}),
        );
        assert_eq!(s, 409, "{v}");
        // A plugin already down before the change does not halt it alone.
        for d in &devs {
            report_as(d, 1, 0, "backoff");
        }
        let (s, v) = call(
            "POST",
            &["configs", &id, "revisions"],
            json!({"content": "a = 2\n", "waves": [10, 50], "soak": 60}),
        );
        assert_eq!(s, 200, "{v}");
        let ro = &v["rollout"];
        assert_eq!(ro["waves"], json!([10, 50, 100]), "{v}");
        assert_eq!(
            (ro["reach"].as_u64(), ro["total"].as_u64()),
            (Some(1), Some(10))
        );
        assert_eq!(v["counts"]["waiting_wave"], 9, "{v}");
        let on = |rev: u64| -> Vec<String> {
            devs.iter()
                .filter(|d| beat(d) == Some(rev))
                .cloned()
                .collect()
        };
        let wave1 = on(2);
        assert_eq!(wave1.len(), 1);
        report_as(&wave1[0], 2, 0, "backoff");
        // The soak runs from when the whole wave has it.
        app.configs_tick();
        app.clock.store(t0 + 59, Ordering::Relaxed);
        app.configs_tick();
        assert_eq!(on(2).len(), 1);
        app.clock.store(t0 + 60, Ordering::Relaxed);
        app.configs_tick();
        let wave2 = on(2);
        assert_eq!(wave2.len(), 5);
        assert!(wave2.contains(&wave1[0]));
        // Pause and resume.
        let (s, v) = call(
            "POST",
            &["configs", &id, "rollout"],
            json!({"action": "pause"}),
        );
        assert_eq!((s, v["rollout"]["state"].as_str()), (200, Some("paused")));
        let (s, _) = call(
            "POST",
            &["configs", &id, "rollout"],
            json!({"action": "resume"}),
        );
        assert_eq!(s, 200);
        for d in &wave2 {
            report(d, 2, 0);
        }
        app.configs_tick();
        // The plugin crashes on one device of the second wave: halted.
        report(&wave2[3], 2, 1);
        app.clock.store(t0 + 70, Ordering::Relaxed);
        app.configs_tick();
        let v = call("GET", &["configs", &id], Value::Null).1;
        assert_eq!(v["rollout"]["state"], "halted", "{v}");
        assert!(v["rollout"]["reason"]
            .as_str()
            .unwrap()
            .contains("crashed after the change"));
        // Long after the soak the third wave still has the old revision.
        app.clock.store(t0 + 10_000, Ordering::Relaxed);
        app.configs_tick();
        assert_eq!(on(2).len(), 5);
        assert_eq!(on(1).len(), 5);
        let kinds: Vec<String> = app.store.read(|d| {
            d.events
                .iter()
                .filter(|e| e.kind.starts_with("config."))
                .map(|e| e.kind.clone())
                .collect()
        });
        assert_eq!(
            kinds.iter().filter(|k| *k == "config.wave").count(),
            1,
            "{kinds:?}"
        );
        assert_eq!(kinds.iter().filter(|k| *k == "config.halted").count(), 1);
        // A fix in waves keeps those reached; the rest still have rev 1.
        let (s, v) = call(
            "POST",
            &["configs", &id, "revisions"],
            json!({"content": "a = 3\n", "waves": [10]}),
        );
        assert_eq!(s, 200, "{v}");
        assert_eq!(
            (
                v["rollout"]["reach"].as_u64(),
                v["rollout"]["prev"].as_u64()
            ),
            (Some(5), Some(1))
        );
        let fixed = on(3);
        assert_eq!(fixed, wave2);
        // A rollback without waves reaches every device at once.
        let (s, v) = call("POST", &["configs", &id, "rollback"], json!({"rev": 1}));
        assert_eq!(s, 200, "{v}");
        assert!(v.get("rollout").is_none(), "{v}");
        assert_eq!(on(4).len(), 10);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn diffs_of_revisions_a_proposal_and_a_devices_filled_text() {
        let dir = std::env::temp_dir().join(format!("es-fleet-cfg-diff-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut app = App::new(store::Store::open(&dir).unwrap());
        app.key = Some(edgeslotd::sign::Signer::from_seed([6; 32]));
        app.store.update(|tx| {
            for (id, labels) in [
                ("d1", json!({"site": "izmir", "unit": "1"})),
                ("d2", json!({"site": "bursa"})),
                ("d3", json!({"site": "x", "unit": "3", "ring": "b"})),
            ] {
                let d: Device = serde_json::from_value(json!({
                    "id": id, "name": format!("gw-{id}"), "public_key": "", "enrolled": 0,
                    "labels": labels,
                }))
                .unwrap();
                tx.put(d).unwrap();
            }
        });
        let call = |m: &str, path: &[&str], query: &[(&str, &str)], body: Value, who: &str| {
            let req = Request {
                method: m.into(),
                body: serde_json::to_vec(&body).unwrap(),
                query: query
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
                ..Default::default()
            };
            let caller = Caller {
                role: Role::Admin,
                ..Caller::test(who)
            };
            let r = app.config_api(m, path, &req, &caller).unwrap();
            let v: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
            (r.status, v)
        };
        let v1: String = (1..=12).map(|i| format!("k{i} = {i}\n")).collect();
        let v1 = format!("{v1}address = ${{label:unit}}\n");
        let (s, v) = call(
            "POST",
            &["configs"],
            &[],
            json!({"plugin": "meter", "file": "m.toml", "content": v1,
                   "selector": {"site": "izmir"}}),
            "ada",
        );
        assert_eq!(s, 201, "{v}");
        let id = v["id"].as_str().unwrap().to_string();
        let diff = ["configs", id.as_str(), "diff"];
        // Revision 1 against nothing: every line added.
        let (s, v) = call("GET", &diff, &[], Value::Null, "ada");
        assert_eq!(s, 200, "{v}");
        assert_eq!(
            (v["from"]["rev"].as_u64(), v["to"]["rev"].as_u64()),
            (Some(0), Some(1))
        );
        assert_eq!(
            (v["added"].as_u64(), v["removed"].as_u64()),
            (Some(13), Some(0))
        );
        let v2 = v1.replace("k6 = 6\n", "k6 = 60\n");
        let (s, _) = call(
            "POST",
            &["configs", id.as_str(), "revisions"],
            &[],
            json!({"content": v2}),
            "ada",
        );
        assert_eq!(s, 200);
        // By default the current revision against the one before.
        let (_, v) = call("GET", &diff, &[], Value::Null, "ada");
        assert_eq!(
            (v["from"]["rev"].as_u64(), v["to"]["rev"].as_u64()),
            (Some(1), Some(2))
        );
        assert_eq!(
            (v["added"].as_u64(), v["removed"].as_u64()),
            (Some(1), Some(1))
        );
        assert_eq!(v["hunks"].as_array().unwrap().len(), 1);
        let u = v["unified"].as_str().unwrap();
        assert!(
            u.starts_with("--- meter/m.toml rev 1\n+++ meter/m.toml rev 2\n@@ -3,7 +3,7 @@\n"),
            "{u}"
        );
        assert!(u.contains("-k6 = 6\n+k6 = 60\n"), "{u}");
        // A proposal waiting for approval is the default `to`, against the
        // current revision: what the approver approves.
        app.require_approval.store(true, Ordering::Relaxed);
        let v3 = v2.replace("k12 = 12\n", "");
        let (s, _) = call(
            "POST",
            &["configs", id.as_str(), "revisions"],
            &[],
            json!({"content": v3}),
            "olga",
        );
        assert_eq!(s, 200);
        let (_, v) = call("GET", &diff, &[], Value::Null, "ada");
        assert_eq!(
            (v["from"]["rev"].as_u64(), v["to"]["rev"].as_u64()),
            (Some(2), Some(3))
        );
        assert_eq!(v["to"]["pending"], true);
        assert_eq!(
            (v["added"].as_u64(), v["removed"].as_u64()),
            (Some(0), Some(1))
        );
        // Any two kept revisions, either way round.
        let (_, v) = call(
            "GET",
            &diff,
            &[("from", "3"), ("to", "1")],
            Value::Null,
            "ada",
        );
        assert_eq!(
            (v["added"].as_u64(), v["removed"].as_u64()),
            (Some(2), Some(1)),
            "{v}"
        );
        // A device: both texts as filled with its labels.
        let (s, v) = call(
            "GET",
            &diff,
            &[("from", "0"), ("to", "2"), ("device", "d1")],
            Value::Null,
            "ada",
        );
        assert_eq!((s, &v["device"]["name"]), (200, &json!("gw-d1")), "{v}");
        let u = v["unified"].as_str().unwrap();
        assert!(
            u.contains("+address = 1\n") && u.contains("rev 2 for gw-d1"),
            "{u}"
        );
        let code = |q: &[(&str, &str)]| {
            let (s, v) = call("GET", &diff, q, Value::Null, "ada");
            (s, v["error"]["code"].as_str().unwrap_or("").to_string())
        };
        assert_eq!(code(&[("device", "d3")]), (409, "not_selected".into()));
        assert_eq!(code(&[("device", "nope")]), (404, "not_found".into()));
        assert_eq!(code(&[("from", "9")]), (404, "not_found".into()));
        assert_eq!(code(&[("to", "x")]), (400, "bad_rev".into()));
        // A device without a label the file uses gets no text.
        app.store.update(|tx| {
            let mut d = tx.data.devices["d2"].clone();
            d.labels.insert("site".into(), "izmir".into());
            tx.put(d).unwrap();
        });
        assert_eq!(code(&[("device", "d2")]), (409, "missing_label".into()));
        // Too many differing lines to compare.
        let big = |p: &str| (0..1100).map(|i| format!("{p}{i}\n")).collect::<String>();
        app.require_approval.store(false, Ordering::Relaxed);
        let (s, _) = call(
            "POST",
            &["configs", id.as_str(), "reject"],
            &[],
            json!({}),
            "ada",
        );
        assert_eq!(s, 200);
        for c in [big("a"), big("b")] {
            let (s, v) = call(
                "POST",
                &["configs", id.as_str(), "revisions"],
                &[],
                json!({"content": c}),
                "ada",
            );
            assert_eq!(s, 200, "{v}");
        }
        assert_eq!(code(&[]), (413, "too_large".into()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
