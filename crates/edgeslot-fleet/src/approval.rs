//! Four eyes (faz-26/03, faz-27/03): with `serve --require-approval` a
//! rollout or a configuration revision is proposed and takes effect only
//! once an admin other than its proposer approves it; any admin, or the
//! proposer (who withdraws it), may reject it.

use crate::api::Caller;
use crate::http::{Request, Response};
use crate::users::Role;
use serde_json::Value;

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
