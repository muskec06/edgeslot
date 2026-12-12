//! Four eyes (faz-26/03, faz-27/03): with `serve --require-approval` a
//! rollout or a configuration revision is proposed and takes effect only
//! once an admin other than its proposer approves it; any admin, or the
//! proposer (who withdraws it), may reject it.

use std::collections::BTreeMap;

use crate::api::Caller;
use crate::http::{Request, Response};
use crate::store::Data;
use crate::users::Role;
use serde_json::{json, Value};

/// A proposal waiting for an admin (faz-28/03).
#[derive(Debug, Clone, PartialEq)]
pub struct Pending {
    /// `rollout`, `config` or `bulk`.
    pub kind: &'static str,
    pub id: String,
    /// What it would do, in a few words.
    pub subject: String,
    pub by: String,
    pub since: u64,
    pub selector: BTreeMap<String, String>,
}

impl Pending {
    /// The panel page it is decided on.
    pub fn page(&self) -> String {
        let p = match self.kind {
            "rollout" => "rollouts",
            "config" => "configs",
            _ => "actions",
        };
        format!("#/{p}/{}", self.id)
    }

    pub fn view(&self) -> Value {
        json!({"kind": self.kind, "id": self.id, "subject": self.subject, "by": self.by,
               "since": self.since, "selector": self.selector, "page": self.page()})
    }
}

/// Every proposal waiting now, oldest first: proposed rollouts, pending
/// configuration revisions, proposed bulk actions.
pub fn pending(d: &Data) -> Vec<Pending> {
    let mut v: Vec<Pending> = Vec::new();
    for r in d.rollouts.values() {
        if r.state == crate::rollouts::State::Proposed {
            v.push(Pending {
                kind: "rollout",
                id: r.id.clone(),
                subject: format!("rollout of {} {}", r.package, r.version),
                by: r.created_by.clone(),
                since: r.created,
                selector: r.selector.clone(),
            });
        }
    }
    for s in d.configs.values() {
        if let Some(p) = &s.pending {
            v.push(Pending {
                kind: "config",
                id: s.id.clone(),
                subject: format!("{}/{} rev {}", s.plugin, s.file, p.rev),
                by: p.created_by.clone(),
                since: p.created,
                selector: s.selector.clone(),
            });
        }
    }
    for b in d.bulks.values() {
        if b.state == "proposed" {
            v.push(Pending {
                kind: "bulk",
                id: b.id.clone(),
                subject: format!(
                    "{} of {} on {} devices",
                    b.action,
                    b.plugin,
                    b.devices.len()
                ),
                by: b.created_by.clone(),
                since: b.created,
                selector: b.selector.clone(),
            });
        }
    }
    v.sort_by(|a, b| (a.since, &a.id).cmp(&(b.since, &b.id)));
    v
}

/// The note of an approve or reject request (`{"note"}`, at most 200
/// characters).
pub fn note(req: &Request) -> String {
    serde_json::from_slice::<Value>(&req.body)
        .ok()
        .and_then(|v| {
            v["note"]
                .as_str()
                .map(|n| n.trim().chars().take(200).collect())
        })
        .unwrap_or_default()
}

/// Whether `caller` may `approve` or `reject` what `proposer` proposed
/// (`what` names it in the refusal); `Ok(true)` when the caller is the
/// proposer (a reject is then a withdrawal).
pub fn may(action: &str, caller: &Caller, proposer: &str, what: &str) -> Result<bool, Response> {
    let own = caller.name() == proposer;
    match action {
        "approve" if caller.role < Role::Admin => Err(Response::error(
            403,
            "forbidden",
            "only an admin may approve",
        )),
        "approve" if own => Err(Response::error(
            403,
            "own_proposal",
            &format!("another admin must approve {what} you proposed"),
        )),
        "reject" if caller.role < Role::Admin && !own => Err(Response::error(
            403,
            "forbidden",
            "only an admin or the proposer may reject",
        )),
        _ => Ok(own),
    }
}

/// `": note"`, or nothing.
pub fn with(note: &str) -> String {
    if note.is_empty() {
        String::new()
    } else {
        format!(": {note}")
    }
}
