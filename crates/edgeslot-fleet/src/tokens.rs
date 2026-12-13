//! API token lifetime (faz-30/03): a token may expire, be rotated to a new
//! secret (the old one still working for a short grace), and opens a
//! built-in alert in its last week.

use serde_json::{json, Value};

use crate::alerts::Alert;
use crate::api::{App, Caller};
use crate::http::{Request, Response};
use crate::store::{self, Token};

/// The built-in rule of the expiry alerts (no rule record).
pub const EXPIRY_RULE: &str = "builtin-token-expiry";
pub const EXPIRING_KIND: &str = "token.expiring";
/// A token this close to its end opens the alert.
pub const WARN_SECS: u64 = 7 * 86_400;
/// Longest a lifetime or a rotation's grace may be.
pub const MAX_DAYS: u64 = 3650;
pub const MAX_GRACE_HOURS: u64 = 24;

/// The secret a rotation replaced, still accepted until `until`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Previous {
    pub sha256: String,
    pub until: u64,
}

/// Whether `t` has expired at `now`.
pub fn expired(t: &Token, now: u64) -> bool {
    t.expires != 0 && now >= t.expires
}

/// Whether `digest` is `t`'s secret, or its previous one in its grace.
pub fn matches(t: &Token, digest: &str, now: u64) -> bool {
    t.sha256 == digest
        || t.previous
            .as_ref()
            .is_some_and(|p| p.sha256 == digest && now < p.until)
}

/// `expires_in_days` of a request body: `Ok(None)` when absent.
pub fn days(body: &Value, key: &str) -> Result<Option<u64>, Response> {
    match body.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => match v.as_u64().filter(|d| (1..=MAX_DAYS).contains(d)) {
            Some(d) => Ok(Some(d)),
            None => Err(Response::error(
                400,
                "bad_expiry",
                &format!("{key}: 1 to {MAX_DAYS} days"),
            )),
        },
    }
}

/// What `GET /tokens` shows of a token.
pub fn view(t: &Token, now: u64) -> Value {
    json!({"id": t.id, "name": t.name, "role": t.role, "scope": t.scope,
           "created": t.created, "last_used": t.last_used, "expires": t.expires,
           "expired": expired(t, now), "rotated": t.rotated,
           "previous_until": t.previous.as_ref().filter(|p| now < p.until).map(|p| p.until)})
}

impl App {
    /// The 401 for a request whose token was valid once: expired, or a
    /// rotated secret past its grace.
    pub(crate) fn token_refusal(&self, req: &Request) -> Response {
        self.stale_token(req).unwrap_or_else(|| {
            Response::error(401, "unauthorized", "operator token required")
                .with_header("WWW-Authenticate", "Bearer")
        })
    }

    /// The refusal of a token that was valid once, if it is one.
    pub(crate) fn stale_token(&self, req: &Request) -> Option<Response> {
        let secret = crate::api::bearer(req).filter(|s| s.starts_with("esf_"))?;
        let digest = crate::api::token_digest(secret);
        let now = self.now();
        let found = self.store.read(|d| {
            d.tokens
                .values()
                .find(|t| {
                    t.sha256 == digest || t.previous.as_ref().is_some_and(|p| p.sha256 == digest)
                })
                .map(|t| (t.sha256 == digest, expired(t, now)))
        });
        let r = match found? {
            (true, true) => Response::error(
                401,
                "token_expired",
                "the token has expired: an admin can rotate it",
            ),
            (false, _) => Response::error(
                401,
                "token_rotated",
                "the token was rotated: use the new secret",
            ),
            (true, false) => return None,
        };
        Some(r.with_header("WWW-Authenticate", "Bearer"))
    }

    /// `POST /api/v1/tokens/<id>/rotate` `{"grace_hours"?, "expires_in_days"?}`
    /// (admin): a new secret, shown once; the old one keeps working for
    /// `grace_hours` (0 to 24, default 0). The lifetime is kept from now
    /// unless `expires_in_days` gives another.
    pub(crate) fn rotate_token(&self, id: &str, req: &Request, caller: &Caller) -> Response {
        let body: Value = serde_json::from_slice(&req.body).unwrap_or(json!({}));
        let grace = match body.get("grace_hours") {
            None | Some(Value::Null) => 0,
            Some(v) => match v.as_u64().filter(|h| *h <= MAX_GRACE_HOURS) {
                Some(h) => h,
                None => {
                    return Response::error(
                        400,
                        "bad_grace",
                        &format!("grace_hours: 0 to {MAX_GRACE_HOURS}"),
                    )
                }
            },
        };
        let days = match days(&body, "expires_in_days") {
            Ok(d) => d,
            Err(r) => return r,
        };
        let now = self.now();
        let (fresh, secret) = crate::api::new_token("", crate::users::Role::Viewer);
        let r = self.store.update(|tx| {
            let Some(mut t) = tx.data.tokens.get(id).cloned() else {
                return Ok(None);
            };
            let lifetime =
                (t.expires != 0).then(|| t.expires.saturating_sub(t.rotated.max(t.created)));
            // Kept even without a grace (it is over at once): the old
            // secret is then refused as rotated, not as unknown.
            t.previous = Some(Previous {
                sha256: t.sha256.clone(),
                until: now + grace * 3600,
            });
            t.sha256 = fresh.sha256;
            t.rotated = now;
            t.expired_noted = false;
            t.expires = match (days, lifetime) {
                (Some(d), _) => now + d * 86_400,
                (None, Some(l)) => now + l.max(86_400),
                (None, None) => 0,
            };
            let msg = format!(
                "token {id} ({}): new secret{}{}",
                t.name,
                if grace > 0 {
                    format!(", the old one works {grace} h more")
                } else {
                    String::new()
                },
                if t.expires != 0 {
                    format!(", expires {}", crate::groups::utc(t.expires))
                } else {
                    String::new()
                }
            );
            tx.put(t.clone())?;
            tx.event("token.rotate", "", caller.name(), msg);
            Ok::<_, String>(Some(t))
        });
        match r {
            Ok(Some(t)) => {
                // The alert of the old lifetime closes at the next tick.
                let mut v = view(&t, now);
                v["token"] = json!(secret);
                Response::json(200, &v)
            }
            Ok(None) => Response::error(404, "not_found", "no such token"),
            Err(e) => Response::error(500, "store", &e),
        }
    }

    /// Logs a token's expiry once and keeps the built-in alert of the
    /// tokens in their last week (or past it) open; closes those of
    /// tokens rotated, extended or deleted (faz-30/03).
    pub fn tokens_tick(&self) {
        let now = self.now();
        self.store.update(|tx| {
            let tokens: Vec<Token> = tx.data.tokens.values().cloned().collect();
            let mut due = std::collections::BTreeSet::new();
            for mut t in tokens {
                if expired(&t, now) && !t.expired_noted {
                    t.expired_noted = true;
                    tx.event(
                        "token.expired",
                        "",
                        "",
                        format!("token {} ({}) expired", t.id, t.name),
                    );
                    let _ = tx.put(t.clone());
                }
                if t.expires == 0 || t.expires > now + WARN_SECS {
                    continue;
                }
                due.insert(t.id.clone());
                let message = if expired(&t, now) {
                    format!(
                        "the API token {} expired {}",
                        t.name,
                        crate::groups::utc(t.expires)
                    )
                } else {
                    format!(
                        "the API token {} expires in {} day(s), {}",
                        t.name,
                        (t.expires - now).div_ceil(86_400),
                        crate::groups::utc(t.expires)
                    )
                };
                let open = tx
                    .data
                    .alerts
                    .values()
                    .find(|a| a.rule == EXPIRY_RULE && a.key == t.id && a.closed == 0)
                    .cloned();
                match open {
                    Some(mut a) if a.message != message => {
                        a.message = message;
                        let _ = tx.put(a);
                    }
                    Some(_) => {}
                    None => {
                        let a = Alert {
                            id: format!("a{}", store::hex(&store::random(5))),
                            rule: EXPIRY_RULE.into(),
                            kind: EXPIRING_KIND.into(),
                            key: t.id.clone(),
                            device: String::new(),
                            subject: format!("API token {}", t.name),
                            message,
                            opened: now,
                            closed: 0,
                            clear_since: 0,
                            acked_by: String::new(),
                        };
                        tx.event(
                            "alert.open",
                            "",
                            "",
                            format!("{}: {}", a.subject, a.message),
                        );
                        let _ = tx.put(a);
                    }
                }
            }
            let stale: Vec<Alert> = tx
                .data
                .alerts
                .values()
                .filter(|a| a.rule == EXPIRY_RULE && a.closed == 0 && !due.contains(&a.key))
                .cloned()
                .collect();
            for mut a in stale {
                a.closed = now;
                tx.event(
                    "alert.resolved",
                    "",
                    "",
                    format!("{}: no longer expiring", a.subject),
                );
                let _ = tx.put(a);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;
    use crate::users::Role;

    fn call(app: &App, m: &str, path: &str, tok: &str, body: Value) -> (u16, Value) {
        let r = app.handle(&Request {
            method: m.into(),
            path: path.into(),
            headers: vec![("authorization".into(), format!("Bearer {tok}"))],
            body: if body.is_null() {
                Vec::new()
            } else {
                body.to_string().into_bytes()
            },
            ..Default::default()
        });
        (
            r.status,
            serde_json::from_slice(&r.body).unwrap_or(Value::Null),
        )
    }

    #[test]
    fn tokens_expire_rotate_with_a_grace_and_warn_in_their_last_week() {
        let dir = std::env::temp_dir().join(format!("es-fleet-tokens-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = App::new(Store::open(&dir).unwrap());
        let (t, admin) = crate::api::new_token("ada", Role::Admin);
        app.store.update(|tx| tx.put(t)).unwrap();
        let t0 = 1_800_000_000;
        app.clock.store(t0, std::sync::atomic::Ordering::Relaxed);

        // A token for 10 days; one for 3 (in its last week from the start).
        let (s, v) = call(
            &app,
            "POST",
            "/api/v1/tokens",
            &admin,
            json!({"name": "ci", "role": "viewer", "expires_in_days": 10}),
        );
        assert_eq!(s, 201, "{v}");
        assert_eq!(v["expires"], t0 + 10 * 86_400);
        let (ci_id, ci) = (
            v["id"].as_str().unwrap().to_string(),
            v["token"].as_str().unwrap().to_string(),
        );
        let (_, v) = call(
            &app,
            "POST",
            "/api/v1/tokens",
            &admin,
            json!({"name": "short", "role": "viewer", "expires_in_days": 3}),
        );
        let short = v["token"].as_str().unwrap().to_string();
        for bad in [json!(0), json!(4000), json!("x")] {
            let (s, _) = call(
                &app,
                "POST",
                "/api/v1/tokens",
                &admin,
                json!({"name": "x", "expires_in_days": bad}),
            );
            assert_eq!(s, 400);
        }
        app.tokens_tick();
        let open = |app: &App| {
            app.store.read(|d| {
                d.alerts
                    .values()
                    .filter(|a| a.rule == EXPIRY_RULE && a.closed == 0)
                    .map(|a| a.subject.clone())
                    .collect::<Vec<_>>()
            })
        };
        assert_eq!(open(&app), ["API token short"]);
        assert_eq!(
            call(&app, "GET", "/api/v1/info", &short, Value::Null).0,
            200
        );

        // Day 4: short has expired; logged once, refused with its reason.
        app.clock
            .store(t0 + 4 * 86_400, std::sync::atomic::Ordering::Relaxed);
        app.tokens_tick();
        app.tokens_tick();
        let (s, v) = call(&app, "GET", "/api/v1/info", &short, Value::Null);
        assert_eq!(
            (s, v["error"]["code"].as_str()),
            (401, Some("token_expired")),
            "{v}"
        );
        let logged = app.store.all_events(|e| e.kind == "token.expired").len();
        assert_eq!(logged, 1);
        // ci now in its last week too.
        assert_eq!(open(&app).len(), 2);
        let (_, v) = call(&app, "GET", "/api/v1/tokens", &admin, Value::Null);
        let row = v["tokens"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == "short")
            .cloned()
            .unwrap();
        assert_eq!(row["expired"], true);

        // Rotate ci with a 2 h grace: both secrets work, then only the new.
        let (s, v) = call(
            &app,
            "POST",
            &format!("/api/v1/tokens/{ci_id}/rotate"),
            &admin,
            json!({"grace_hours": 2}),
        );
        assert_eq!(s, 200, "{v}");
        let ci2 = v["token"].as_str().unwrap().to_string();
        // The lifetime (10 days) starts again.
        assert_eq!(v["expires"], t0 + 14 * 86_400);
        assert_eq!(call(&app, "GET", "/api/v1/info", &ci, Value::Null).0, 200);
        assert_eq!(call(&app, "GET", "/api/v1/info", &ci2, Value::Null).0, 200);
        app.tokens_tick();
        assert_eq!(open(&app), ["API token short"], "ci's alert closes");
        app.clock.store(
            t0 + 4 * 86_400 + 2 * 3600,
            std::sync::atomic::Ordering::Relaxed,
        );
        let (s, v) = call(&app, "GET", "/api/v1/info", &ci, Value::Null);
        assert_eq!(
            (s, v["error"]["code"].as_str()),
            (401, Some("token_rotated"))
        );
        assert_eq!(call(&app, "GET", "/api/v1/info", &ci2, Value::Null).0, 200);
        // Without a grace the old secret stops at once, refused as rotated.
        let (s, v) = call(
            &app,
            "POST",
            &format!("/api/v1/tokens/{ci_id}/rotate"),
            &admin,
            json!({}),
        );
        assert_eq!(s, 200);
        let ci3 = v["token"].as_str().unwrap().to_string();
        let (s, v) = call(&app, "GET", "/api/v1/info", &ci2, Value::Null);
        assert_eq!(
            (s, v["error"]["code"].as_str()),
            (401, Some("token_rotated"))
        );
        assert_eq!(call(&app, "GET", "/api/v1/info", &ci3, Value::Null).0, 200);
        // Refusals: grace too long, unknown token, a non-admin.
        assert_eq!(
            call(
                &app,
                "POST",
                &format!("/api/v1/tokens/{ci_id}/rotate"),
                &admin,
                json!({"grace_hours": 25})
            )
            .0,
            400
        );
        assert_eq!(
            call(
                &app,
                "POST",
                "/api/v1/tokens/nope/rotate",
                &admin,
                json!({})
            )
            .0,
            404
        );
        assert_eq!(
            call(
                &app,
                "POST",
                &format!("/api/v1/tokens/{ci_id}/rotate"),
                &ci3,
                json!({})
            )
            .0,
            403
        );
        // Deleting the expired token closes its alert.
        let short_id = app.store.read(|d| {
            d.tokens
                .values()
                .find(|t| t.name == "short")
                .unwrap()
                .id
                .clone()
        });
        assert_eq!(
            call(
                &app,
                "DELETE",
                &format!("/api/v1/tokens/{short_id}"),
                &admin,
                Value::Null
            )
            .0,
            204
        );
        app.tokens_tick();
        assert!(open(&app).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
