//! Remote actions (faz-21/02): the operator asks a device to restart one of
//! its plugins. The request rides on the device's next heartbeat answer;
//! the agent writes the slot's restart stamp, edgeslotd restarts the
//! plugin, and the agent reports what happened (signed, like a heartbeat).
//! Only the plugin's process restarts: nothing is written to field devices.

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

fn prune(tx: &mut store::Tx) {
    if tx.data.actions.len() <= KEEP {
        return;
    }
    let mut old: Vec<(u64, String)> = tx
        .data
        .actions
        .values()
        .map(|a| (a.created, a.id.clone()))
        .collect();
    old.sort();
    for (_, id) in &old[..old.len() - KEEP] {
        let _ = tx.remove::<Action>(id);
    }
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
        let installed = dev.status["plugins"]
            .as_array()
            .is_some_and(|ps| ps.iter().any(|p| p["name"] == plugin));
        if !installed {
            return Response::error(
                404,
                "no_plugin",
                &format!("{plugin} is not installed on {}", dev.name),
            );
        }
        let who = caller.name().to_string();
        let r = self.store.update(|tx| {
            let pending = tx.data.actions.values().any(|a| {
                a.device == id
                    && a.plugin == plugin
                    && a.open()
                    && now.saturating_sub(a.created) <= TTL
            });
            if pending {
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
            };
            tx.put(a.clone())
                .map_err(|e| Response::error(500, "store", &e))?;
            tx.event(
                "action.request",
                id,
                &who,
                format!("restart of {plugin} on {} requested", dev.name),
            );
            prune(tx);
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
}
