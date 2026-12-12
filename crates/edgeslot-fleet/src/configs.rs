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
    pub created: u64,
    pub created_by: String,
    pub updated: u64,
}

impl ConfigSet {
    pub fn current(&self) -> Option<&Revision> {
        self.revisions.last()
    }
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

/// The `configs` part of a heartbeat answer: every set in effect, with
/// the content only when the device does not report that revision yet
/// and `open` (its maintenance window allows it; faz-24/04): without the
/// content the agent keeps what it has.
pub fn for_heartbeat(data: &Data, d: &Device, open: bool) -> Vec<Value> {
    effective(data, d)
        .into_iter()
        .filter_map(|s| {
            let r = s.current()?;
            let mut v = json!({"id": s.id, "plugin": s.plugin, "file": s.file, "rev": r.rev,
                               "sha256": r.sha256, "signature": r.signature});
            if open && reported(d, &s.id).map(|x| x.0) != Some(r.rev) {
                v["content"] = json!(r.content);
            }
            Some(v)
        })
        .collect()
}

/// A device's state for a set: applied, failed, pending (has not got the
/// current revision yet) or overridden (a more specific set wins).
pub(crate) fn device_state(
    data: &Data,
    s: &ConfigSet,
    d: &Device,
) -> (&'static str, Option<u64>, String) {
    let wins = effective(data, d).iter().any(|x| x.id == s.id);
    let rep = reported(d, &s.id);
    let rev = rep.as_ref().map(|r| r.0);
    if !wins {
        return ("overridden", rev, String::new());
    }
    let cur = s.current().map_or(0, |r| r.rev);
    match rep {
        Some((r, st, _)) if r == cur && st == "applied" => ("applied", rev, String::new()),
        Some((r, st, e)) if r == cur && st == "failed" => ("failed", rev, e),
        _ => ("pending", rev, String::new()),
    }
}

impl App {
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
        })
    }

    /// A set for the panel and the API: with `full`, every revision and
    /// each matching device's state; otherwise counts.
    pub fn config_view(&self, s: &ConfigSet, full: bool) -> Value {
        let now = self.now();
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
                let (mut st, rev, err) = device_state(data, s, d);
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
            "counts": counts,
        });
        if let Some(p) = &s.pending {
            v["pending"] = if full {
                json!(p)
            } else {
                json!({"rev": p.rev, "created": p.created, "created_by": p.created_by, "note": p.note})
            };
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
                    created: now,
                    created_by: who.clone(),
                    updated: now,
                };
                let r = match self.revision(&s, content, b["note"].as_str().unwrap_or(""), &who) {
                    Ok(r) => r,
                    Err(e) => return Some(e),
                };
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
                let saved = s.clone();
                match self.store.update(|tx| {
                    tx.put(s)?;
                    tx.event("config.create", "", &who, msg);
                    Ok::<(), String>(())
                }) {
                    Ok(()) => Response::json(201, &self.config_view(&saved, true)),
                    Err(e) => Response::error(500, "store", &e),
                }
            }
            ("GET", ["configs", id]) => match get(id) {
                Some(s) => Response::json(200, &self.config_view(&s, true)),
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
                let r = match self.revision(&s, &content, &note, &who) {
                    Ok(r) => r,
                    Err(e) => return Some(e),
                };
                let msg = format!(
                    "{} {}/{} rev {}{}",
                    s.id,
                    s.plugin,
                    s.file,
                    r.rev,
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
                let saved = s.clone();
                match self.store.update(|tx| {
                    tx.put(s)?;
                    tx.event(kind, "", &who, msg);
                    Ok::<(), String>(())
                }) {
                    Ok(()) => Response::json(200, &self.config_view(&saved, true)),
                    Err(e) => Response::error(500, "store", &e),
                }
            }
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
                s.revisions.push(p);
                if s.revisions.len() > MAX_REVISIONS {
                    s.revisions.remove(0);
                }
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
}
