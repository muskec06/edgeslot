//! Remote actions (faz-21/02): the operator asks a device to restart one of
//! its plugins. The request rides on the device's next heartbeat answer;
//! the agent writes the slot's restart stamp, edgeslotd restarts the
//! plugin, and the agent reports what happened (signed, like a heartbeat).
//! Only the plugin's process restarts: nothing is written to field devices.
//!
//! A bulk action (faz-28/02) asks every device a label selector picks:
//! one action a device, made at once, or, with `serve --require-approval`,
//! once an admin other than its proposer approves it (`approval.rs`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::api::{App, Caller};
use crate::http::{Request, Response};
use crate::store::{self, Data, Record};

/// What an action may ask for.
pub const ACTIONS: [&str; 1] = ["restart-plugin"];
/// An action not finished within this long is shown as expired and no
/// longer sent.
pub const TTL: u64 = 600;
/// Actions kept (oldest finished ones go first).
pub const KEEP: usize = 1000;
/// Bulk actions kept (oldest go first).
pub const KEEP_BULK: usize = 200;
/// Devices one bulk action may reach.
pub const MAX_BULK: usize = 20_000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Action {
    pub id: String,
    pub device: String,
    pub action: String,
    pub plugin: String,
    /// `queued`, `sent` (in a heartbeat answer), `done`, `failed`.
    pub state: String,
    #[serde(default)]
    pub result: String,
    pub created: u64,
    pub created_by: String,
    #[serde(default)]
    pub sent: u64,
    #[serde(default)]
    pub finished: u64,
    /// The bulk action it is part of, if any.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub bulk: String,
}

/// One action for the devices a selector picks (faz-28/02).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Bulk {
    pub id: String,
    pub action: String,
    pub plugin: String,
    #[serde(default)]
    pub selector: BTreeMap<String, String>,
    /// `proposed`, `sent` (each device has its action) or `rejected`.
    pub state: String,
    pub created: u64,
    pub created_by: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub decided_by: String,
    #[serde(default)]
    pub decided: u64,
    /// The devices picked when it was made.
    #[serde(default)]
    pub devices: Vec<String>,
    /// The actions made, one a device that still had the plugin and no
    /// restart of it on the way.
    #[serde(default)]
    pub actions: Vec<String>,
    #[serde(default)]
    pub skipped: u32,
}

impl Record for Bulk {
    const KIND: &'static str = "bulk-actions";
    fn id(&self) -> &str {
        &self.id
    }
    fn table(d: &mut Data) -> &mut std::collections::BTreeMap<String, Self> {
        &mut d.bulks
    }
}

impl Record for Action {
    const KIND: &'static str = "actions";
    fn id(&self) -> &str {
        &self.id
    }
    fn table(d: &mut Data) -> &mut std::collections::BTreeMap<String, Self> {
        &mut d.actions
    }
}

impl Action {
    fn open(&self) -> bool {
        matches!(self.state.as_str(), "queued" | "sent")
    }

    /// The state the panel shows: an open action past its TTL is expired.
    pub fn view(&self, now: u64) -> Value {
        let mut v = json!(self);
        if self.open() && now.saturating_sub(self.created) > TTL {
            v["state"] = json!("expired");
        }
        v
    }
}

/// Open actions of `device` for its heartbeat answer.
pub fn for_heartbeat(d: &Data, device: &str, now: u64) -> Vec<Value> {
    d.actions
        .values()
        .filter(|a| a.device == device && a.open() && now.saturating_sub(a.created) <= TTL)
        .map(|a| json!({"id": a.id, "action": a.action, "plugin": a.plugin}))
        .collect()
}

/// Marks the actions just sent to `device` (in the heartbeat's own
/// transaction).
pub fn mark_sent(tx: &mut store::Tx, device: &str, now: u64) {
    let sent: Vec<Action> = tx
        .data
        .actions
        .values()
        .filter(|a| {
            a.device == device && a.state == "queued" && now.saturating_sub(a.created) <= TTL
        })
        .cloned()
        .collect();
    for mut a in sent {
        a.state = "sent".into();
        a.sent = now;
        let _ = tx.put(a);
    }
}

/// Keeps the newest [`KEEP`] actions; one still on its way stays (a bulk
/// action may queue more than that at once).
fn prune(tx: &mut store::Tx, now: u64) {
    if tx.data.actions.len() <= KEEP {
        return;
    }
    let mut old: Vec<(u64, String)> = tx
        .data
        .actions
        .values()
        .filter(|a| !a.open() || now.saturating_sub(a.created) > TTL)
        .map(|a| (a.created, a.id.clone()))
        .collect();
    old.sort();
    let over = (tx.data.actions.len() - KEEP).min(old.len());
    for (_, id) in &old[..over] {
        let _ = tx.remove::<Action>(id);
    }
    if tx.data.bulks.len() > KEEP_BULK {
        let mut old: Vec<(u64, String)> = tx
            .data
            .bulks
            .values()
            .filter(|b| b.state != "proposed")
            .map(|b| (b.created, b.id.clone()))
            .collect();
        old.sort();
        let over = (tx.data.bulks.len() - KEEP_BULK).min(old.len());
        for (_, id) in &old[..over] {
            let _ = tx.remove::<Bulk>(id);
        }
    }
}

/// Whether `d` has `plugin` installed.
fn has_plugin(d: &store::Device, plugin: &str) -> bool {
    d.status["plugins"]
        .as_array()
        .is_some_and(|ps| ps.iter().any(|p| p["name"] == plugin))
}

/// Whether a restart of `plugin` is on its way to `device`.
fn pending(d: &Data, device: &str, plugin: &str, now: u64) -> bool {
    d.actions.values().any(|a| {
        a.device == device && a.plugin == plugin && a.open() && now.saturating_sub(a.created) <= TTL
    })
}

/// Makes a bulk action's per-device actions; answers the devices to wake.
fn dispatch(tx: &mut store::Tx, b: &mut Bulk, now: u64) -> Result<Vec<String>, String> {
    let mut wake = Vec::new();
    for dev in b.devices.clone() {
        let ok = tx
            .data
            .devices
            .get(&dev)
            .is_some_and(|d| !d.revoked && has_plugin(d, &b.plugin))
            && !pending(&tx.data, &dev, &b.plugin, now);
        if !ok {
            b.skipped += 1;
            continue;
        }
        let a = Action {
            id: format!("x{}", store::hex(&store::random(5))),
            device: dev.clone(),
            action: b.action.clone(),
            plugin: b.plugin.clone(),
            state: "queued".into(),
            result: String::new(),
            created: now,
            created_by: b.created_by.clone(),
            sent: 0,
            finished: 0,
            bulk: b.id.clone(),
        };
        b.actions.push(a.id.clone());
        tx.put(a)?;
        wake.push(dev);
    }
    b.state = "sent".into();
    Ok(wake)
}

impl App {
    /// `POST /api/v1/devices/<id>/actions` (operator) and `GET` (viewer).
    pub fn actions_api(&self, m: &str, id: &str, req: &Request, caller: &Caller) -> Response {
        let now = self.now();
        let Some(dev) = self.store.read(|d| d.devices.get(id).cloned()) else {
            return Response::error(404, "not_found", "no such device");
        };
        if m == "GET" {
            let mut list: Vec<Action> = self.store.read(|d| {
                d.actions
                    .values()
                    .filter(|a| a.device == id)
                    .cloned()
                    .collect()
            });
            list.sort_by(|a, b| (b.created, &b.id).cmp(&(a.created, &a.id)));
            let list: Vec<Value> = list.iter().take(20).map(|a| a.view(now)).collect();
            return Response::json(200, &json!({ "actions": list }));
        }
        let b = serde_json::from_slice::<Value>(&req.body).unwrap_or(Value::Null);
        let action = b["action"].as_str().unwrap_or("");
        if !ACTIONS.contains(&action) {
            return Response::error(
                400,
                "bad_action",
                &format!("action: one of {}", ACTIONS.join(", ")),
            );
        }
        let plugin = b["plugin"].as_str().unwrap_or("");
        if !crate::logs::valid_plugin(plugin) {
            return Response::error(400, "bad_plugin", "plugin: a plugin name");
        }
        if dev.revoked {
            return Response::error(409, "revoked", "the device is revoked");
        }
        if !has_plugin(&dev, plugin) {
            return Response::error(
                404,
                "no_plugin",
                &format!("{plugin} is not installed on {}", dev.name),
            );
        }
        let who = caller.name().to_string();
        let r = self.store.update(|tx| {
            if pending(&tx.data, id, plugin, now) {
                return Err(Response::error(
                    409,
                    "pending",
                    &format!("a restart of {plugin} is already on its way"),
                ));
            }
            let a = Action {
                id: format!("x{}", store::hex(&store::random(5))),
                device: id.to_string(),
                action: action.to_string(),
                plugin: plugin.to_string(),
                state: "queued".into(),
                result: String::new(),
                created: now,
                created_by: who.clone(),
                sent: 0,
                finished: 0,
                bulk: String::new(),
            };
            tx.put(a.clone())
                .map_err(|e| Response::error(500, "store", &e))?;
            tx.event(
                "action.request",
                id,
                &who,
                format!("restart of {plugin} on {} requested", dev.name),
            );
            prune(tx, now);
            Ok(a)
        });
        match r {
            Ok(a) => {
                self.parker.wake(id);
                Response::json(201, &a.view(now))
            }
            Err(r) => r,
        }
    }

    /// `POST /api/v1/devices/<id>/actions/result` (signed by the device):
    /// `{"results":[{"id","state":"done"|"failed","result"}]}`.
    pub fn actions_result(&self, req: &Request, id: &str) -> Response {
        let dev = match self.device_auth(req, id) {
            Ok(d) => d,
            Err(r) => return r,
        };
        let b = serde_json::from_slice::<Value>(&req.body).unwrap_or(Value::Null);
        let now = self.now();
        let mut taken = 0;
        let r = self.store.update(|tx| {
            for r in b["results"].as_array().into_iter().flatten().take(16) {
                let Some(mut a) = r["id"]
                    .as_str()
                    .and_then(|x| tx.data.actions.get(x))
                    .cloned()
                else {
                    continue;
                };
                let state = r["state"].as_str().unwrap_or("");
                if a.device != id || !a.open() || !matches!(state, "done" | "failed") {
                    continue;
                }
                a.state = state.to_string();
                a.result = r["result"]
                    .as_str()
                    .unwrap_or("")
                    .chars()
                    .take(300)
                    .collect();
                a.finished = now;
                tx.event(
                    &format!("action.{state}"),
                    id,
                    "",
                    format!("restart of {} on {}: {}", a.plugin, dev.name, a.result),
                );
                tx.put(a)?;
                taken += 1;
            }
            Ok::<_, String>(())
        });
        match r {
            Ok(()) => Response::json(200, &json!({ "taken": taken })),
            Err(e) => Response::error(500, "store", &e),
        }
    }

    /// A bulk action with its devices' states: counts, and with `full`
    /// each device's action.
    fn bulk_view(&self, b: &Bulk, full: bool) -> Value {
        let now = self.now();
        let (counts, rows) = self.store.read(|d| {
            let mut counts: BTreeMap<String, usize> = BTreeMap::new();
            let mut rows = Vec::new();
            for id in &b.actions {
                let Some(a) = d.actions.get(id) else {
                    *counts.entry("pruned".into()).or_default() += 1;
                    continue;
                };
                let v = a.view(now);
                *counts
                    .entry(v["state"].as_str().unwrap_or("").to_string())
                    .or_default() += 1;
                if full {
                    let name = d.devices.get(&a.device).map_or("", |x| x.name.as_str());
                    rows.push(
                        json!({"device": a.device, "name": name, "state": v["state"],
                                     "result": a.result, "finished": a.finished}),
                    );
                }
            }
            (counts, rows)
        });
        let mut v = json!(b);
        v.as_object_mut().map(|o| o.remove("actions"));
        v["targets"] = json!(b.devices.len());
        v["counts"] = json!(counts);
        if full {
            v["rows"] = json!(rows);
        } else {
            v.as_object_mut().map(|o| o.remove("devices"));
        }
        v
    }

    /// `/api/v1/actions...`: bulk actions (faz-28/02). GET lists (viewer);
    /// POST makes one (operator); approve and reject as for rollouts.
    pub(crate) fn bulk_api(
        &self,
        m: &str,
        rest: &[&str],
        req: &Request,
        caller: &Caller,
    ) -> Option<Response> {
        let now = self.now();
        let who = caller.name().to_string();
        Some(match (m, rest) {
            ("GET", ["actions"]) => {
                let mut list: Vec<Bulk> = self.store.read(|d| d.bulks.values().cloned().collect());
                list.sort_by(|a, b| (b.created, &b.id).cmp(&(a.created, &a.id)));
                let list: Vec<Value> = list
                    .iter()
                    .take(50)
                    .map(|b| self.bulk_view(b, false))
                    .collect();
                Response::json(200, &json!({ "bulk": list }))
            }
            ("GET", ["actions", id]) => match self.store.read(|d| d.bulks.get(*id).cloned()) {
                Some(b) => Response::json(200, &self.bulk_view(&b, true)),
                None => Response::error(404, "not_found", "no such bulk action"),
            },
            ("POST", ["actions"]) => {
                let body = serde_json::from_slice::<Value>(&req.body).unwrap_or(Value::Null);
                let action = body["action"].as_str().unwrap_or("");
                if !ACTIONS.contains(&action) {
                    return Some(Response::error(
                        400,
                        "bad_action",
                        &format!("action: one of {}", ACTIONS.join(", ")),
                    ));
                }
                let plugin = body["plugin"].as_str().unwrap_or("");
                if !crate::logs::valid_plugin(plugin) {
                    return Some(Response::error(400, "bad_plugin", "plugin: a plugin name"));
                }
                let selector: BTreeMap<String, String> = match body.get("selector") {
                    None | Some(Value::Null) => BTreeMap::new(),
                    Some(v) => match serde_json::from_value(v.clone()) {
                        Ok(s) => s,
                        Err(_) => {
                            return Some(Response::error(
                                400,
                                "bad_selector",
                                "selector: {label: value}",
                            ))
                        }
                    },
                };
                if !selector
                    .iter()
                    .all(|(k, v)| crate::devices::valid_label(k) && crate::devices::valid_label(v))
                {
                    return Some(Response::error(
                        400,
                        "bad_selector",
                        "selector: label keys and values",
                    ));
                }
                let note: String = body["note"]
                    .as_str()
                    .unwrap_or("")
                    .trim()
                    .chars()
                    .take(200)
                    .collect();
                let propose = self
                    .require_approval
                    .load(std::sync::atomic::Ordering::Relaxed);
                let r = self.store.update(|tx| {
                    let devices: Vec<String> = tx
                        .data
                        .devices
                        .values()
                        .filter(|d| {
                            !d.revoked
                                && selector.iter().all(|(k, v)| d.labels.get(k) == Some(v))
                                && has_plugin(d, plugin)
                        })
                        .map(|d| d.id.clone())
                        .collect();
                    if devices.is_empty() {
                        return Err(Response::error(
                            404,
                            "no_device",
                            &format!("no device the selector picks has {plugin} installed"),
                        ));
                    }
                    if devices.len() > MAX_BULK {
                        return Err(Response::error(
                            400,
                            "too_many",
                            &format!("at most {MAX_BULK} devices at once"),
                        ));
                    }
                    let mut b = Bulk {
                        id: format!("b{}", store::hex(&store::random(5))),
                        action: action.to_string(),
                        plugin: plugin.to_string(),
                        selector: selector.clone(),
                        state: "proposed".into(),
                        created: now,
                        created_by: who.clone(),
                        note: note.clone(),
                        decided_by: String::new(),
                        decided: 0,
                        devices,
                        actions: Vec::new(),
                        skipped: 0,
                    };
                    let n = b.devices.len();
                    let wake = if propose {
                        Vec::new()
                    } else {
                        dispatch(tx, &mut b, now).map_err(|e| Response::error(500, "store", &e))?
                    };
                    tx.put(b.clone())
                        .map_err(|e| Response::error(500, "store", &e))?;
                    tx.event(
                        "bulk.request",
                        "",
                        &who,
                        format!(
                            "{} {action} of {plugin} on {n} devices ({}){}",
                            b.id,
                            selector_text(&selector),
                            if propose {
                                ", waiting for approval"
                            } else {
                                ""
                            }
                        ),
                    );
                    prune(tx, now);
                    Ok((b, wake))
                });
                match r {
                    Ok((b, wake)) => {
                        for d in wake {
                            self.parker.wake(&d);
                        }
                        Response::json(201, &self.bulk_view(&b, false))
                    }
                    Err(r) => r,
                }
            }
            ("POST", ["actions", id, action @ ("approve" | "reject")]) => {
                let note = crate::approval::note(req);
                let r = self.store.update(|tx| {
                    let Some(mut b) = tx.data.bulks.get(*id).cloned() else {
                        return Err(Response::error(404, "not_found", "no such bulk action"));
                    };
                    if b.state != "proposed" {
                        return Err(Response::error(
                            409,
                            "state",
                            "the bulk action is not proposed",
                        ));
                    }
                    let own = crate::approval::may(action, caller, &b.created_by, "a bulk action")?;
                    b.decided_by = who.clone();
                    b.decided = now;
                    let wake = if *action == "approve" {
                        dispatch(tx, &mut b, now).map_err(|e| Response::error(500, "store", &e))?
                    } else {
                        b.state = "rejected".into();
                        Vec::new()
                    };
                    let with = crate::approval::with(&note);
                    let msg = match (*action, own) {
                        ("approve", _) => {
                            format!("{}: approved, {} actions{}", b.id, b.actions.len(), with)
                        }
                        (_, true) => format!("{}: withdrawn{with}", b.id),
                        _ => format!("{}: rejected{with}", b.id),
                    };
                    tx.put(b.clone())
                        .map_err(|e| Response::error(500, "store", &e))?;
                    tx.event(&format!("bulk.{action}"), "", &who, msg);
                    prune(tx, now);
                    Ok((b, wake))
                });
                match r {
                    Ok((b, wake)) => {
                        for d in wake {
                            self.parker.wake(&d);
                        }
                        Response::json(200, &self.bulk_view(&b, true))
                    }
                    Err(r) => r,
                }
            }
            _ => return None,
        })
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
    use crate::store::{Device, Store};
    use crate::users::Role;
    use std::sync::atomic::Ordering;

    #[test]
    fn a_bulk_action_waits_for_another_admin_then_reaches_each_device() {
        let dir = std::env::temp_dir().join(format!("es-fleet-bulk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = App::new(Store::open(&dir).unwrap());
        app.clock.store(1000, Ordering::Relaxed);
        app.require_approval.store(true, Ordering::Relaxed);
        app.store.update(|tx| {
            for i in 0..5 {
                let mut d: Device = serde_json::from_value(json!({
                    "id": format!("d{i}"), "name": format!("gw-{i}"), "public_key": "", "enrolled": 0,
                    "labels": {"site": if i < 4 { "a" } else { "b" }},
                }))
                .unwrap();
                // d3 lacks the plugin.
                let name = if i == 3 { "other" } else { "meter" };
                d.status = json!({"plugins": [{"name": name, "state": "running"}]});
                tx.put(d).unwrap();
            }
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
            let r = app.bulk_api("POST", path, &req, &caller).unwrap();
            let v: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
            (r.status, v)
        };
        let open_for = |dev: &str| app.store.read(|d| for_heartbeat(d, dev, 1000).len());
        let body = r#"{"action": "restart-plugin", "plugin": "meter", "selector": {"site": "a"}}"#;
        let (s, v) = call(&["actions"], body, "olga", Role::Operator);
        assert_eq!(
            (s, v["state"].as_str(), v["targets"].as_u64()),
            (201, Some("proposed"), Some(3)),
            "{v}"
        );
        let id = v["id"].as_str().unwrap().to_string();
        assert!(
            (0..5).all(|i| open_for(&format!("d{i}")) == 0),
            "nothing before approval"
        );
        let approve = ["actions", id.as_str(), "approve"];
        assert_eq!(call(&approve, "", "otto", Role::Operator).0, 403);
        let (s, v) = call(&approve, "", "olga", Role::Admin);
        assert_eq!(
            (s, v["error"]["code"].as_str()),
            (403, Some("own_proposal"))
        );
        // Meanwhile d1 gets a restart of its own: the bulk skips it.
        let caller = Caller::test("ada");
        let req = Request {
            method: "POST".into(),
            body: br#"{"action": "restart-plugin", "plugin": "meter"}"#.to_vec(),
            ..Default::default()
        };
        assert_eq!(app.actions_api("POST", "d1", &req, &caller).status, 201);
        let (s, v) = call(&approve, r#"{"note": "ok"}"#, "ada", Role::Admin);
        assert_eq!(s, 200, "{v}");
        assert_eq!(
            (v["state"].as_str(), v["skipped"].as_u64()),
            (Some("sent"), Some(1)),
            "{v}"
        );
        assert_eq!(v["counts"]["queued"], 2, "{v}");
        assert_eq!(v["rows"].as_array().map(Vec::len), Some(2));
        assert_eq!(
            (0..5)
                .map(|i| open_for(&format!("d{i}")))
                .collect::<Vec<_>>(),
            vec![1, 1, 1, 0, 0]
        );
        assert_eq!(call(&approve, "", "ada", Role::Admin).0, 409);
        // No device: refused; withdrawn by its proposer.
        let none = r#"{"action": "restart-plugin", "plugin": "meter", "selector": {"site": "z"}}"#;
        assert_eq!(call(&["actions"], none, "olga", Role::Operator).0, 404);
        let (_, v) = call(&["actions"], body, "olga", Role::Operator);
        let id2 = v["id"].as_str().unwrap().to_string();
        let (s, v) = call(
            &["actions", id2.as_str(), "reject"],
            "",
            "olga",
            Role::Operator,
        );
        assert_eq!((s, v["state"].as_str()), (200, Some("rejected")));
        let kinds: Vec<String> = app.store.read(|d| {
            d.events
                .iter()
                .filter(|e| e.kind.starts_with("bulk."))
                .map(|e| format!("{} {}", e.kind, e.message))
                .collect()
        });
        assert!(
            kinds
                .iter()
                .any(|k| k.starts_with("bulk.approve") && k.contains("2 actions")),
            "{kinds:?}"
        );
        assert!(kinds.iter().any(|k| k.contains("withdrawn")), "{kinds:?}");
        // Without the policy it goes out at once.
        app.require_approval.store(false, Ordering::Relaxed);
        app.clock.store(2000, Ordering::Relaxed);
        let (s, v) = call(&["actions"], body, "olga", Role::Operator);
        assert_eq!((s, v["state"].as_str()), (201, Some("sent")), "{v}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
