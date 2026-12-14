//! Label scopes (faz-29/03): a user or API token limited to the devices
//! whose labels hold every pair of its scope (`site=izmir`), as a site
//! team that runs only its own gateways. An empty scope is the whole
//! fleet. Admins are never scoped: they manage users and tokens.
//!
//! A scoped caller reaches only the routes [`App::scope_gate`] knows:
//! devices in its scope (others are not found), the fleet summary and
//! groups of those, the events about them or by it, their alerts, and
//! rollouts, configuration sets, bulk actions, alert rules, maintenance
//! windows and proposals whose selector holds its scope (a new one
//! must). Everything else (the fleet-wide history, enrollment, the
//! event export, ...) is refused, so a route added later is closed to it
//! until it is made scope-aware.

use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::api::{App, Caller};
use crate::http::{Request, Response};

pub type Scope = BTreeMap<String, String>;

/// Whether `labels` (a device's labels or a selector) hold every pair of
/// `scope`.
pub fn covers(scope: &Scope, labels: &BTreeMap<String, String>) -> bool {
    scope.iter().all(|(k, v)| labels.get(k) == Some(v))
}

/// `site=izmir,ring=canary`; empty: the whole fleet.
pub fn text(scope: &Scope) -> String {
    scope
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// `k=v,k2=v2` (the command line's form); labels checked.
pub fn parse_text(s: &str) -> Result<Scope, String> {
    let mut out = Scope::new();
    for kv in s.split(',').map(str::trim).filter(|kv| !kv.is_empty()) {
        let (k, v) = kv
            .split_once('=')
            .ok_or_else(|| format!("scope {kv:?}: label=value"))?;
        let (k, v) = (k.trim(), v.trim());
        if !crate::devices::valid_label(k) || !crate::devices::valid_label(v) {
            return Err(format!("scope {k}={v}: 1-63 of a-z A-Z 0-9 . _ - /"));
        }
        out.insert(k.to_string(), v.to_string());
    }
    Ok(out)
}

/// A request body's `scope` (an object of labels), absent: `None`.
pub fn from_body(b: &Value) -> Result<Option<Scope>, Response> {
    match b.get("scope") {
        None => Ok(None),
        Some(v) => crate::devices::labels(v).map(Some),
    }
}

pub fn admin_refused() -> Response {
    Response::error(
        400,
        "scoped_admin",
        "an admin cannot have a scope (admins manage users and tokens of the whole fleet)",
    )
}

/// How a list's items are kept for a scoped caller.
#[derive(Clone, Copy)]
enum Keep {
    /// Their `selector` holds the scope.
    Selector,
    /// Their `device` is in the scope.
    Device,
}

/// List routes filtered after they ran: (route, field, how).
const LISTS: [(&str, &str, Keep); 8] = [
    ("rollouts", "rollouts", Keep::Selector),
    ("configs", "configs", Keep::Selector),
    ("actions", "bulk", Keep::Selector),
    ("approvals", "approvals", Keep::Selector),
    ("windows", "windows", Keep::Selector),
    ("alerts", "rules", Keep::Selector),
    ("alerts", "open", Keep::Device),
    ("alerts", "closed", Keep::Device),
];

/// Kinds of record a scoped caller reaches by id when its selector holds
/// the scope; also where new ones must.
const SELECTED: [&str; 5] = ["rollouts", "configs", "actions", "alert-rules", "windows"];

impl App {
    /// For a scoped caller, before the route runs: `Some` answers now
    /// (refused, not found, or the scoped form of the route).
    pub(crate) fn scope_gate(
        &self,
        m: &str,
        rest: &[&str],
        req: &Request,
        caller: &Caller,
    ) -> Option<Response> {
        let scope = &caller.scope;
        if scope.is_empty() {
            return None;
        }
        let not_found = |what: &str| {
            Some(Response::error(
                404,
                "not_found",
                &format!("no such {what}"),
            ))
        };
        let new_work = |what: &str| {
            let b = serde_json::from_slice::<Value>(&req.body).unwrap_or(Value::Null);
            let selector = crate::devices::labels(b.get("selector").unwrap_or(&Value::Null))
                .unwrap_or_default();
            if covers(scope, &selector) {
                None
            } else {
                Some(self.out_of_scope(caller, &format!("new {what} outside {}", text(scope))))
            }
        };
        match (m, rest) {
            ("GET", ["info"]) | (_, ["users", "me", ..]) | ("GET", ["releases"]) => None,
            ("GET", ["summary"]) => Some(Response::json(200, &self.summary_in(scope))),
            ("GET", ["devices"]) => Some(self.list_in(req, scope)),
            ("GET", ["groups"]) => Some(self.groups_in(req, scope)),
            // The history of its own group when the server counts by the
            // one label the scope names (faz-30/01); the fleet's otherwise.
            ("GET", ["history"]) => match (self.history_by.get(), scope.iter().next()) {
                (Some(by), Some((k, v))) if scope.len() == 1 && k == by => {
                    Some(self.history_in(req, Some(v)))
                }
                _ => Some(self.out_of_scope(caller, "the fleet's history")),
            },
            // Its own site alone, on the same terms (faz-31/01).
            ("GET", ["sites"]) => match (self.history_by.get(), scope.iter().next()) {
                (Some(by), Some((k, v))) if scope.len() == 1 && k == by => {
                    Some(self.sites(Some(v)))
                }
                _ => Some(self.out_of_scope(caller, "the sites")),
            },
            ("GET", ["sites", "report"]) => match (self.history_by.get(), scope.iter().next()) {
                (Some(by), Some((k, v))) if scope.len() == 1 && k == by => {
                    Some(self.sites_report(req, Some(v)))
                }
                _ => Some(self.out_of_scope(caller, "the sites' report")),
            },
            // The log on screen: what happened to its devices, and what it
            // did itself; no export (all of the fleet's history).
            ("GET", ["events"]) if req.query("format").is_none() => {
                Some(self.events_in(req, scope, caller.name()))
            }
            ("GET", ["device-names"]) => {
                let names: BTreeMap<String, String> = self.store.read(|d| {
                    d.devices
                        .values()
                        .filter(|dev| covers(scope, &dev.labels))
                        .map(|dev| (dev.id.clone(), dev.name.clone()))
                        .collect()
                });
                Some(Response::json(200, &json!({ "names": names })))
            }
            // Labels of many devices at once: a selector must hold the
            // scope, like new work; listed devices and imported rows are
            // narrowed to it by the route, which also keeps the scope's own
            // labels unchanged (faz-30/02).
            ("POST", ["devices", "bulk"]) => {
                let b = serde_json::from_slice::<Value>(&req.body).unwrap_or(Value::Null);
                if b.get("selector").is_some() {
                    new_work("label change")
                } else {
                    None
                }
            }
            (_, ["devices", id, ..]) => {
                let ok = self.store.read(|d| {
                    d.devices
                        .get(*id)
                        .is_some_and(|dev| covers(scope, &dev.labels))
                });
                if ok {
                    None
                } else {
                    not_found("device")
                }
            }
            // New work, and a rollout's preview: its selector must hold the scope.
            ("POST", [kind] | [kind @ "rollouts", "preview"]) if SELECTED.contains(kind) => {
                new_work(kind)
            }
            // Lists: filtered after the route ran (`scope_filter`).
            ("GET", ["rollouts" | "configs" | "actions" | "approvals" | "windows" | "alerts"]) => {
                None
            }
            ("POST", ["alerts", id, "ack"]) => {
                let ok = self.store.read(|d| {
                    d.alerts.get(*id).is_some_and(|a| {
                        d.devices
                            .get(&a.device)
                            .is_some_and(|dev| covers(scope, &dev.labels))
                    })
                });
                if ok {
                    None
                } else {
                    not_found("alert")
                }
            }
            (_, [kind, id, ..]) if SELECTED.contains(kind) => {
                let selector = self.store.read(|d| match *kind {
                    "rollouts" => d.rollouts.get(*id).map(|r| r.selector.clone()),
                    "configs" => d.configs.get(*id).map(|c| c.selector.clone()),
                    "actions" => d.bulks.get(*id).map(|b| b.selector.clone()),
                    "alert-rules" => d.alert_rules.get(*id).map(|r| r.selector.clone()),
                    _ => d.windows.get(*id).map(|w| w.selector.clone()),
                });
                match selector {
                    // A change that moves it (an alert rule's selector)
                    // must keep it inside.
                    Some(s) if covers(scope, &s) => {
                        let b = serde_json::from_slice::<Value>(&req.body).unwrap_or(Value::Null);
                        if b.get("selector").is_some() {
                            new_work(kind)
                        } else {
                            None
                        }
                    }
                    _ => not_found(kind.trim_end_matches('s')),
                }
            }
            _ => Some(self.out_of_scope(
                caller,
                &format!("{m} /api/v1/{} with scope {}", rest.join("/"), text(scope)),
            )),
        }
    }

    /// For a scoped caller, after a list route ran: only the records whose
    /// selector holds its scope, or about one of its devices.
    pub(crate) fn scope_filter(
        &self,
        m: &str,
        rest: &[&str],
        r: Response,
        caller: &Caller,
    ) -> Response {
        if caller.scope.is_empty() || m != "GET" || r.status != 200 {
            return r;
        }
        let [kind] = rest else { return r };
        let lists: Vec<(&str, Keep)> = LISTS
            .iter()
            .filter(|(k, ..)| k == kind)
            .map(|(_, f, keep)| (*f, *keep))
            .collect();
        if lists.is_empty() {
            return r;
        }
        let Ok(mut v) = serde_json::from_slice::<Value>(&r.body) else {
            return r;
        };
        let scope = &caller.scope;
        self.store.read(|d| {
            for (field, keep) in &lists {
                if let Some(list) = v[*field].as_array_mut() {
                    list.retain(|x| match keep {
                        Keep::Selector => {
                            let s: BTreeMap<String, String> =
                                serde_json::from_value(x["selector"].clone()).unwrap_or_default();
                            covers(scope, &s)
                        }
                        Keep::Device => x["device"].as_str().is_some_and(|id| {
                            d.devices
                                .get(id)
                                .is_some_and(|dev| covers(scope, &dev.labels))
                        }),
                    });
                }
            }
        });
        let mut out = Response::json(200, &v);
        out.headers = r.headers;
        out
    }

    pub(crate) fn out_of_scope(&self, caller: &Caller, what: &str) -> Response {
        let what = what.to_string();
        self.store
            .update(|tx| tx.event("access.denied", "", caller.name(), what));
        Response::error(
            403,
            "out_of_scope",
            &format!("outside your scope ({})", text(&caller.scope)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Device, Store};
    use crate::users::Role;

    /// A token for `role` limited to `scope`, put in the store.
    fn token(app: &App, name: &str, role: Role, scope: &str) -> String {
        let (mut t, secret) = crate::api::new_token(name, role);
        t.scope = parse_text(scope).unwrap();
        app.store.update(|tx| tx.put(t)).unwrap();
        secret
    }

    fn call(app: &App, m: &str, path: &str, tok: &str, body: Value) -> (u16, Value) {
        let r = app.handle(&Request {
            method: m.into(),
            path: path.split('?').next().unwrap_or("").into(),
            query: path
                .split_once('?')
                .map(|(_, q)| {
                    q.split('&')
                        .filter_map(|kv| kv.split_once('='))
                        .map(|(k, v)| (k.to_string(), v.to_string()))
                        .collect()
                })
                .unwrap_or_default(),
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
    fn a_scoped_operator_reaches_only_the_devices_of_its_scope() {
        let dir = std::env::temp_dir().join(format!("es-fleet-scope-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = App::new(Store::open(&dir).unwrap());
        app.store.update(|tx| {
            for i in 0..5 {
                let mut d: Device = serde_json::from_value(json!({
                    "id": format!("d{i}"), "name": format!("gw-{i}"), "public_key": "", "enrolled": 0,
                    "labels": {"site": if i < 3 { "izmir" } else { "bursa" }},
                }))
                .unwrap();
                d.status = json!({"plugins": [{"name": "meter", "state": "running"}]});
                tx.put(d).unwrap();
            }
        });
        let ada = token(&app, "ada", Role::Admin, "");
        let ida = token(&app, "ida", Role::Operator, "site=izmir");

        // Devices: only hers; another site's is not found.
        let (s, v) = call(&app, "GET", "/api/v1/devices", &ida, Value::Null);
        assert_eq!((s, v["total"].as_u64()), (200, Some(3)), "{v}");
        assert_eq!(
            call(&app, "GET", "/api/v1/devices", &ada, Value::Null).1["total"],
            5
        );
        assert_eq!(
            call(&app, "GET", "/api/v1/devices/d0", &ida, Value::Null).0,
            200
        );
        assert_eq!(
            call(&app, "GET", "/api/v1/devices/d4", &ida, Value::Null).0,
            404
        );
        let restart = json!({"action": "restart-plugin", "plugin": "meter"});
        assert_eq!(
            call(
                &app,
                "POST",
                "/api/v1/devices/d4/actions",
                &ida,
                restart.clone()
            )
            .0,
            404
        );
        assert_eq!(
            call(&app, "POST", "/api/v1/devices/d1/actions", &ida, restart).0,
            201
        );
        let (_, v) = call(&app, "GET", "/api/v1/summary", &ida, Value::Null);
        assert_eq!(
            (v["devices"].as_u64(), v["enroll_tokens"].as_u64()),
            (Some(3), Some(0)),
            "{v}"
        );
        let (_, v) = call(&app, "GET", "/api/v1/device-names", &ida, Value::Null);
        assert_eq!(v["names"].as_object().map(|m| m.len()), Some(3));

        // New work must stay inside; the whole fleet or another site is refused.
        let cfg = |site: Option<&str>| {
            let mut b = json!({"plugin": "meter", "file": "m.toml", "content": "a = 1\n"});
            if let Some(s) = site {
                b["selector"] = json!({"site": s});
            }
            b
        };
        for b in [cfg(None), cfg(Some("bursa"))] {
            let (s, v) = call(&app, "POST", "/api/v1/configs", &ida, b);
            assert_eq!(
                (s, v["error"]["code"].as_str()),
                (403, Some("out_of_scope")),
                "{v}"
            );
        }
        let (s, mine) = call(&app, "POST", "/api/v1/configs", &ida, cfg(Some("izmir")));
        assert_eq!(s, 201, "{mine}");
        let preview =
            json!({"package": "meter", "version": "1.0.0", "selector": {"site": "bursa"}});
        assert_eq!(
            call(&app, "POST", "/api/v1/rollouts/preview", &ida, preview).0,
            403
        );
        let preview =
            json!({"package": "meter", "version": "1.0.0", "selector": {"site": "izmir"}});
        assert_ne!(
            call(&app, "POST", "/api/v1/rollouts/preview", &ida, preview).0,
            404
        );
        let bulk =
            json!({"action": "restart-plugin", "plugin": "meter", "selector": {"site": "bursa"}});
        assert_eq!(call(&app, "POST", "/api/v1/actions", &ida, bulk).0, 403);
        let (s, theirs) = call(&app, "POST", "/api/v1/configs", &ada, cfg(Some("bursa")));
        assert_eq!(s, 201, "{theirs}");
        // Lists hide what is not hers; the record itself is not found.
        let (_, v) = call(&app, "GET", "/api/v1/configs", &ida, Value::Null);
        let ids: Vec<&str> = v["configs"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|c| c["id"].as_str())
            .collect();
        assert_eq!(ids, vec![mine["id"].as_str().unwrap()]);
        assert_eq!(
            call(&app, "GET", "/api/v1/configs", &ada, Value::Null).1["configs"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        let path = format!("/api/v1/configs/{}", theirs["id"].as_str().unwrap());
        assert_eq!(call(&app, "GET", &path, &ida, Value::Null).0, 404);

        // The fleet's history, enrollment and the export stay closed; logged.
        for path in [
            "/api/v1/history",
            "/api/v1/enroll-tokens",
            "/api/v1/events?format=csv",
        ] {
            let (s, v) = call(&app, "GET", path, &ida, Value::Null);
            assert_eq!(
                (s, v["error"]["code"].as_str()),
                (403, Some("out_of_scope")),
                "{path}"
            );
        }

        // Groups and events: her devices only (and what she did herself).
        let (_, v) = call(&app, "GET", "/api/v1/groups?by=site", &ida, Value::Null);
        let groups: Vec<&str> = v["groups"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|g| g["value"].as_str())
            .collect();
        assert_eq!(groups, vec!["izmir"], "{v}");
        app.store
            .update(|tx| {
                tx.event("device.offline", "d4", "", "gw-4 offline");
                tx.event("device.offline", "d1", "", "gw-1 offline");
                Ok::<_, String>(())
            })
            .unwrap();
        let (_, v) = call(&app, "GET", "/api/v1/events?limit=300", &ida, Value::Null);
        let evs = v["events"].as_array().unwrap();
        assert!(evs.iter().any(|e| e["device"] == "d1"));
        assert!(evs.iter().all(|e| e["device"] != "d4"), "{v}");
        assert!(evs
            .iter()
            .any(|e| e["kind"] == "config.create" && e["actor"] == "ida"));
        assert!(evs
            .iter()
            .all(|e| e["actor"] != "ada" || e["device"].as_str().is_some()));

        // Alert rules and maintenance windows: inside her scope, like new work.
        let rule = |site: &str| json!({"name": "off", "kind": "device.offline", "minutes": 5, "selector": {"site": site}});
        assert_eq!(
            call(&app, "POST", "/api/v1/alert-rules", &ida, rule("bursa")).0,
            403
        );
        let (s, r) = call(&app, "POST", "/api/v1/alert-rules", &ida, rule("izmir"));
        assert_eq!(s, 201, "{r}");
        let (s, theirs_rule) = call(&app, "POST", "/api/v1/alert-rules", &ada, rule("bursa"));
        assert_eq!(s, 201, "{theirs_rule}");
        let path = format!("/api/v1/alert-rules/{}", r["id"].as_str().unwrap());
        assert_eq!(
            call(
                &app,
                "PATCH",
                &path,
                &ida,
                json!({"selector": {"site": "bursa"}})
            )
            .0,
            403
        );
        assert_eq!(
            call(&app, "PATCH", &path, &ida, json!({"minutes": 9})).0,
            200
        );
        let path = format!(
            "/api/v1/alert-rules/{}",
            theirs_rule["id"].as_str().unwrap()
        );
        assert_eq!(call(&app, "DELETE", &path, &ida, Value::Null).0, 404);
        let (_, v) = call(&app, "GET", "/api/v1/alerts", &ida, Value::Null);
        assert_eq!(v["rules"].as_array().unwrap().len(), 1, "{v}");
        let win = |site: &str| json!({"name": "night", "selector": {"site": site}, "slots": [{"days": ["mon"], "start": "02:00", "end": "04:00"}]});
        assert_eq!(
            call(&app, "POST", "/api/v1/windows", &ida, win("bursa")).0,
            403
        );
        // Windows are an admin's to change; she sees those of her scope.
        assert_eq!(
            call(&app, "POST", "/api/v1/windows", &ada, win("izmir")).0,
            201
        );
        assert_eq!(
            call(&app, "POST", "/api/v1/windows", &ada, win("bursa")).0,
            201
        );
        let (_, v) = call(&app, "GET", "/api/v1/windows", &ida, Value::Null);
        assert_eq!(v["windows"].as_array().unwrap().len(), 1, "{v}");
        // Labels of many devices: within her scope only.
        let relabel = |sel: Value| json!({"selector": sel, "labels": {"team": "x"}});
        assert_eq!(
            call(
                &app,
                "POST",
                "/api/v1/devices/bulk",
                &ida,
                relabel(json!({}))
            )
            .0,
            403
        );
        assert_eq!(
            call(
                &app,
                "POST",
                "/api/v1/devices/bulk",
                &ida,
                relabel(json!({"site": "izmir"}))
            )
            .0,
            200
        );
        // A config revision (no selector in the body) is hers to make.
        let path = format!("/api/v1/configs/{}/revisions", mine["id"].as_str().unwrap());
        assert_eq!(
            call(&app, "POST", &path, &ida, json!({"content": "a = 2\n"})).0,
            200
        );

        let (_, v) = call(&app, "GET", "/api/v1/info", &ida, Value::Null);
        assert_eq!(v["scope"], json!({"site": "izmir"}));
        let denied = app.store.read(|d| {
            d.events
                .iter()
                .filter(|e| e.kind == "access.denied" && e.actor == "ida")
                .count()
        });
        assert!(denied >= 9, "{denied}");

        // An admin is never scoped.
        let t = json!({"name": "x", "role": "admin", "scope": {"site": "izmir"}});
        assert_eq!(
            call(&app, "POST", "/api/v1/tokens", &ada, t).1["error"]["code"],
            "scoped_admin"
        );
        let u = json!({"name": "uma", "role": "admin", "password": "long enough pass 1", "scope": {"site": "izmir"}});
        assert_eq!(call(&app, "POST", "/api/v1/users", &ada, u).0, 400);
        let u = json!({"name": "uma", "role": "operator", "password": "long enough pass 1", "scope": {"site": "izmir"}});
        let (s, v) = call(&app, "POST", "/api/v1/users", &ada, u);
        assert_eq!((s, &v["scope"]), (201, &json!({"site": "izmir"})), "{v}");
        let (s, v) = call(
            &app,
            "PATCH",
            "/api/v1/users/uma",
            &ada,
            json!({"role": "admin"}),
        );
        assert_eq!(
            (s, v["error"]["code"].as_str()),
            (400, Some("scoped_admin"))
        );
        let (s, v) = call(
            &app,
            "PATCH",
            "/api/v1/users/uma",
            &ada,
            json!({"scope": {}}),
        );
        assert_eq!((s, &v["scope"]), (200, &json!({})), "{v}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_scope_covers_labels_holding_each_pair() {
        let s = parse_text("site=izmir").unwrap();
        let l = |t: &str| parse_text(t).unwrap();
        assert!(covers(&s, &l("site=izmir,ring=canary")));
        assert!(!covers(&s, &l("site=bursa")));
        assert!(!covers(&s, &l("ring=canary")));
        assert!(covers(&Scope::new(), &l("site=bursa")));
        assert_eq!(text(&l("b=2,a=1")), "a=1,b=2");
        assert!(parse_text("site").is_err());
        assert!(parse_text("site=a b").is_err());
    }

    #[test]
    fn a_scoped_account_sees_the_history_of_its_own_site() {
        let dir = std::env::temp_dir().join(format!("es-fleet-scope-hist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = App::new(Store::open(&dir).unwrap());
        app.store.update(|tx| {
            for i in 0..5 {
                let d: Device = serde_json::from_value(json!({
                    "id": format!("d{i}"), "name": format!("gw-{i}"), "public_key": "", "enrolled": 0,
                    "labels": {"site": if i < 3 { "izmir" } else { "bursa" }, "line": "a"},
                }))
                .unwrap();
                tx.put(d).unwrap();
            }
        });
        let ada = token(&app, "ada", Role::Admin, "");
        let ida = token(&app, "ida", Role::Operator, "site=izmir");
        let two = token(&app, "two", Role::Viewer, "site=izmir,line=a");
        let lea = token(&app, "lea", Role::Viewer, "line=a");
        let get = |tok: &str, path: &str| call(&app, "GET", path, tok, Value::Null);
        // Without --history-by: closed, as before.
        app.sample(1000);
        assert_eq!(get(&ida, "/api/v1/history").0, 403);
        assert_eq!(get(&ada, "/api/v1/history?group=izmir").0, 400);
        app.history_by.set("site".into()).unwrap();
        app.sample(1030);
        let (s, v) = get(&ida, "/api/v1/history");
        assert_eq!(s, 200, "{v}");
        // Only the sample counted by site, only izmir's numbers.
        assert_eq!(v["samples"].as_array().unwrap().len(), 1);
        assert_eq!(v["samples"][0]["devices"], 3);
        assert_eq!(v["group"], "izmir");
        assert!(!v.to_string().contains("bursa"));
        // A scope of another label, or of two: the fleet's history stays closed.
        assert_eq!(get(&two, "/api/v1/history").0, 403);
        assert_eq!(get(&lea, "/api/v1/history").0, 403);
        // An admin: the fleet, or one site.
        let (_, v) = get(&ada, "/api/v1/history");
        assert_eq!(v["samples"][1]["devices"], 5);
        assert_eq!(
            get(&ada, "/api/v1/history?group=bursa").1["samples"][0]["devices"],
            2
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sites_side_by_side_worst_first_and_a_scoped_account_its_own() {
        let dir = std::env::temp_dir().join(format!("es-fleet-sites-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = App::new(Store::open(&dir).unwrap());
        let t0: u64 = 1_800_000_000;
        app.clock.store(t0, std::sync::atomic::Ordering::Relaxed);
        let ada = token(&app, "ada", Role::Admin, "");
        let ida = token(&app, "ida", Role::Viewer, "site=izmir");
        let lea = token(&app, "lea", Role::Viewer, "line=a");
        let get = |tok: &str| call(&app, "GET", "/api/v1/sites", tok, Value::Null);
        // Without --history-by: an empty answer the panel explains.
        let (s, v) = get(&ada);
        assert_eq!(
            (s, &v["by"], v["sites"].as_array().unwrap().len()),
            (200, &Value::Null, 0)
        );
        app.history_by.set("site".into()).unwrap();
        // izmir: d2 offline; bursa: d4's plugin failed; ankara: fine.
        let site = |i: usize| ["izmir", "bursa", "ankara"][i / 3];
        let set_online = |off: &[usize], t: u64| {
            app.store.update(|tx| {
                for i in 0..9 {
                    tx.data.live.insert(
                        format!("d{i}"),
                        crate::store::Live {
                            last_seen: t,
                            online: !off.contains(&i),
                            written: t,
                        },
                    );
                }
            })
        };
        app.store.update(|tx| {
            for i in 0..9 {
                let state = if i == 4 { "failed" } else { "running" };
                let d: Device = serde_json::from_value(json!({
                    "id": format!("d{i}"), "name": format!("gw-{i}"), "public_key": "", "enrolled": 0,
                    "every": 30, "last_seen": t0 - 10 * i as u64,
                    "labels": {"site": site(i), "line": "a"},
                    "status": {"plugins": [{"name": "p", "state": state}]},
                }))
                .unwrap();
                tx.put(d).unwrap();
            }
        });
        // 12 hours of samples: d2 offline in the second 6 (izmir 2/3), d8 in the first.
        for k in 0..1440u64 {
            let t = t0 - 86_400 + k * 30;
            app.clock.store(t, std::sync::atomic::Ordering::Relaxed);
            set_online(if k < 720 { &[8] } else { &[2] }, t);
            app.sample(t);
        }
        app.clock.store(t0, std::sync::atomic::Ordering::Relaxed);
        set_online(&[2], t0);
        let (s, v) = get(&ada);
        assert_eq!(s, 200, "{v}");
        let sites = v["sites"].as_array().unwrap();
        let names: Vec<&str> = sites.iter().map(|x| x["value"].as_str().unwrap()).collect();
        // Offline first, then problems, then the rest.
        assert_eq!(names, ["izmir", "bursa", "ankara"]);
        let iz = &sites[0];
        assert_eq!(
            (
                iz["devices"].as_u64(),
                iz["online"].as_u64(),
                iz["offline"].as_u64()
            ),
            (Some(3), Some(2), Some(1))
        );
        assert_eq!(iz["worst"][0]["id"], "d2");
        assert_eq!(iz["worst"][0]["state"], "offline");
        // Half the day at 3/3, half at 2/3: 5/6 online.
        assert_eq!(iz["online_share_24h"], 83.3);
        assert_eq!(sites[1]["worst"][0]["id"], "d4");
        assert_eq!(sites[1]["worst"][0]["state"], "problem");
        assert_eq!(sites[1]["online_share_24h"], 100.0);
        assert_eq!(sites[2]["online_share_24h"], 83.3);
        assert_eq!(sites[2]["worst"].as_array().unwrap().len(), 0);
        let chart = iz["chart"].as_array().unwrap();
        assert_eq!(chart.len(), 96);
        // Samples cover the first 12 hours: the later buckets are empty.
        assert_eq!(
            (chart[0].as_f64(), chart[47].as_f64(), &chart[95]),
            (Some(100.0), Some(66.7), &Value::Null)
        );
        // A viewer scoped to izmir: izmir alone; another label: refused.
        let (s, v) = get(&ida);
        assert_eq!(s, 200);
        assert_eq!(v["sites"].as_array().unwrap().len(), 1);
        assert!(!v.to_string().contains("bursa"));
        assert_eq!(get(&lea).0, 403);
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn one_bulk_line_and_a_scoped_account_counts_only_its_own() {
        let dir = std::env::temp_dir().join(format!("es-fleet-bulkev-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = App::new(Store::open(&dir).unwrap());
        let ada = token(&app, "ada", Role::Admin, "");
        let ida = token(&app, "ida", Role::Viewer, "site=izmir");
        app.store.update(|tx| {
            for i in 0..9 {
                let d: Device = serde_json::from_value(json!({
                    "id": format!("d{i}"), "name": format!("gw-{i}"), "public_key": "", "enrolled": 0,
                    "labels": {"site": if i < 3 { "izmir" } else { "bursa" }, "env": "prod"},
                }))
                .unwrap();
                tx.put(d).unwrap();
            }
        });
        let lines = |app: &App| app.store.read(|d| d.event_lines);
        let before = lines(&app);
        let (s, v) = call(
            &app,
            "POST",
            "/api/v1/devices/bulk",
            &ada,
            json!({"selector": {"env": "prod"}, "channel": "beta"}),
        );
        assert_eq!((s, v["changed"].as_u64()), (200, Some(9)), "{v}");
        assert_eq!(lines(&app) - before, 1);
        let full = app.store.all_events(|e| e.kind == "device.bulk");
        assert_eq!(full[0].devices.len(), 9);
        // The admin: the whole count. ida: her three, no selector.
        let bulk = |tok: &str| {
            let (_, v) = call(
                &app,
                "GET",
                "/api/v1/events?kind=device.bulk",
                tok,
                Value::Null,
            );
            v["events"][0].clone()
        };
        let a = bulk(&ada);
        assert_eq!(a["device_count"], 9);
        assert!(
            a["message"]
                .as_str()
                .unwrap()
                .contains("on 9 device(s) (env=prod)"),
            "{a}"
        );
        let i = bulk(&ida);
        assert_eq!(i["device_count"], 3);
        assert_eq!(i["message"], "channel beta on 3 of your device(s)");
        assert!(i.get("devices").is_none());
        // Her device page shows it too.
        let (_, v) = call(&app, "GET", "/api/v1/devices/d1/events", &ida, Value::Null);
        assert_eq!(
            v["events"][0]["message"],
            "channel beta on 3 of your device(s)"
        );
        // The chain holds with the new field.
        let key = edgeslotd::sign::Signer::from_seed([6; 32]);
        let (mut text, count, last) = app.store.event_log();
        let end = json!({"export": {"count": count, "last": last, "time": 9,
                                    "server_key": key.public_hex(),
                                    "signature": key.sign_events(count, &last, 9)}});
        text.extend_from_slice(format!("{end}\n").as_bytes());
        let r = edgeslot_tool::audit::verify(&String::from_utf8(text).unwrap(), None).unwrap();
        assert_eq!(r.events, count);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_import_keeps_each_devices_change_and_a_large_one_is_split() {
        let dir = std::env::temp_dir().join(format!("es-fleet-import-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = App::new(Store::open(&dir).unwrap());
        let ada = token(&app, "ada", Role::Admin, "");
        let ida = token(&app, "ida", Role::Viewer, "site=izmir");
        let n = 3000;
        app.store.update(|tx| {
            for i in 0..n {
                let mut labels = json!({"site": if i < 3 { "izmir" } else { "bursa" }, "env": "prod"});
                if i == 0 {
                    labels["team"] = json!("ops");
                }
                let d: Device = serde_json::from_value(json!({
                    "id": format!("d{i}"), "name": format!("gw-{i}"), "public_key": "", "enrolled": 0,
                    "labels": labels,
                }))
                .unwrap();
                tx.put(d).unwrap();
            }
        });
        let lines = |app: &App| app.store.read(|d| d.event_lines);
        let before = lines(&app);
        // Three rows that change something, one that does not.
        let (s, v) = call(
            &app,
            "POST",
            "/api/v1/devices/bulk",
            &ada,
            json!({"rows": [{"device": "d0", "labels": {"team": "field"}},
                            {"device": "gw-1", "labels": {"team": "ops"}},
                            {"device": "d2", "labels": {"env": "prod"}},
                            {"device": "d4", "labels": {"room": "2"}}]}),
        );
        assert_eq!((s, v["changed"].as_u64()), (200, Some(3)), "{v}");
        assert_eq!(lines(&app) - before, 1);
        let full = app.store.all_events(|e| e.kind == "device.bulk");
        let c = &full[0].changes;
        assert_eq!(c.len(), 3);
        assert_eq!(
            c["d0"]["team"],
            [Some("ops".to_string()), Some("field".to_string())]
        );
        assert_eq!(c["d1"]["team"], [None, Some("ops".to_string())]);
        assert_eq!(c["d4"]["room"], [None, Some("2".to_string())]);
        // The list: how many, not what; ida counts her own.
        let list = |tok: &str| {
            call(
                &app,
                "GET",
                "/api/v1/events?kind=device.bulk",
                tok,
                Value::Null,
            )
            .1["events"][0]
                .clone()
        };
        let a = list(&ada);
        assert_eq!(
            (a["change_count"].as_u64(), a.get("changes")),
            (Some(3), None),
            "{a}"
        );
        assert_eq!(list(&ida)["change_count"], 2);
        // A device's page: its own row only.
        let (_, v) = call(&app, "GET", "/api/v1/devices/d0/events", &ida, Value::Null);
        assert_eq!(v["events"][0]["change"], json!({"team": ["ops", "field"]}));
        assert!(v["events"][0].get("changes").is_none());
        // A large import: every device, six long labels each, in parts of
        // at most a megabyte a line.
        let long = |i: usize, k: usize| format!("{k}-{i}-{}", "x".repeat(50));
        let rows: Vec<Value> = (0..n)
            .map(|i| {
                let l: serde_json::Map<String, Value> = (0..6)
                    .map(|k| (format!("key{k}"), json!(long(i, k))))
                    .collect();
                json!({"device": format!("d{i}"), "labels": l})
            })
            .collect();
        let before = lines(&app);
        let (s, v) = call(
            &app,
            "POST",
            "/api/v1/devices/bulk",
            &ada,
            json!({ "rows": rows }),
        );
        assert_eq!((s, v["changed"].as_u64()), (200, Some(n as u64)), "{v}");
        let parts = (lines(&app) - before) as usize;
        assert!(parts >= 2, "{parts}");
        let (text, count, last) = app.store.event_log();
        let body = String::from_utf8(text.clone()).unwrap();
        let big: Vec<&str> = body.lines().rev().take(parts).collect();
        assert!(
            big.iter().all(|l| l.len() <= crate::groups::EVENT_LINE_MAX),
            "{:?}",
            big.iter().map(|l| l.len()).collect::<Vec<_>>()
        );
        let all = app.store.all_events(|e| e.kind == "device.bulk");
        let changed: usize = all.iter().skip(1).map(|e| e.changes.len()).sum();
        assert_eq!(changed, n);
        assert!(all
            .last()
            .unwrap()
            .message
            .contains(&format!("part {parts} of {parts}")));
        let d7 = all
            .iter()
            .skip(1)
            .find_map(|e| e.changes.get("d7"))
            .unwrap();
        assert_eq!(d7["key3"], [None, Some(long(7, 3))]);
        // The chain holds.
        let key = edgeslotd::sign::Signer::from_seed([6; 32]);
        let end = json!({"export": {"count": count, "last": last, "time": 9,
                                    "server_key": key.public_hex(),
                                    "signature": key.sign_events(count, &last, 9)}});
        let mut text = text;
        text.extend_from_slice(format!("{end}\n").as_bytes());
        let r = edgeslot_tool::audit::verify(&String::from_utf8(text).unwrap(), None).unwrap();
        assert_eq!(r.events, count);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_monthly_report_per_site_from_three_days_with_a_six_hour_outage() {
        let dir = std::env::temp_dir().join(format!("es-fleet-report-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = App::new(Store::open(&dir).unwrap());
        app.history_by.set("site".into()).unwrap();
        // 2026-11-29 00:00 UTC; the third day is 2026-12-01.
        let t0: u64 = 20_786 * 86_400;
        app.clock.store(t0, std::sync::atomic::Ordering::Relaxed);
        let ada = token(&app, "ada", Role::Admin, "");
        let ida = token(&app, "ida", Role::Viewer, "site=izmir");
        let lea = token(&app, "lea", Role::Viewer, "line=a");
        let site = |i: usize| ["izmir", "bursa"][i / 2];
        app.store.update(|tx| {
            for i in 0..4 {
                let d: Device = serde_json::from_value(json!({
                    "id": format!("d{i}"), "name": format!("gw-{i}"), "public_key": "", "enrolled": 0,
                    "every": 30, "labels": {"site": site(i), "line": "a"},
                }))
                .unwrap();
                tx.put(d).unwrap();
            }
        });
        // izmir is gone 2026-11-30 06:00 to 12:00.
        let (down, up) = (t0 + 86_400 + 6 * 3600, t0 + 86_400 + 12 * 3600);
        for k in 0..=(3 * 86_400 / 30) {
            let t = t0 + k * 30;
            app.clock.store(t, std::sync::atomic::Ordering::Relaxed);
            app.store.update(|tx| {
                for i in 0..4 {
                    if i < 2 && (down..up).contains(&t) {
                        continue;
                    }
                    tx.data.live.insert(
                        format!("d{i}"),
                        crate::store::Live {
                            last_seen: t,
                            online: true,
                            written: t,
                        },
                    );
                }
            });
            app.tick();
        }
        let get = |tok: &str, q: &str| {
            call(
                &app,
                "GET",
                &format!("/api/v1/sites/report?{q}"),
                tok,
                Value::Null,
            )
        };
        let (s, v) = get(&ada, "month=2026-11");
        assert_eq!(s, 200, "{v}");
        assert_eq!(
            (v["from"].as_str(), v["to"].as_str()),
            (Some("2026-11-01"), Some("2026-11-30"))
        );
        let sites = v["sites"].as_array().unwrap();
        let names: Vec<&str> = sites.iter().map(|x| x["value"].as_str().unwrap()).collect();
        assert_eq!(names, ["bursa", "izmir"]);
        let iz = &sites[1];
        // 6 hours of 48 offline, a heartbeat's grace (90 s) later: ~87.6 %.
        let share = iz["online"].as_f64().unwrap();
        assert!((87.4..87.8).contains(&share), "{iz}");
        assert_eq!(iz["outages"], 2);
        assert_eq!(iz["worst_day"]["date"], "2026-11-30");
        assert!(iz["worst_day"]["online"].as_f64().unwrap() < 76.0, "{iz}");
        assert_eq!(iz["days"], 2);
        assert_eq!(sites[0]["online"], 100.0);
        assert_eq!(sites[0]["outages"], 0);
        // Two days measured of the whole month (30 days).
        let m = iz["measured"].as_f64().unwrap();
        assert!((6.6..6.7).contains(&m), "{iz}");
        let fleet = &v["fleet"];
        assert!(
            (93.7..93.9).contains(&fleet["online"].as_f64().unwrap()),
            "{fleet}"
        );
        // December: one full day and the first sample of the next, of 2 so far.
        let (_, v) = get(&ada, "month=2026-12");
        let iz = &v["sites"][1];
        assert_eq!(
            (&iz["online"], &iz["outages"], &iz["days"]),
            (&json!(100.0), &json!(0), &json!(2))
        );
        assert!(
            (50.0..50.1).contains(&iz["measured"].as_f64().unwrap()),
            "{iz}"
        );
        assert_eq!(v["months"], json!(["2026-11", "2026-12"]));
        // A month without data; a bad one.
        assert_eq!(get(&ada, "month=2026-10").1["sites"], json!([]));
        assert_eq!(get(&ada, "month=2026-1").0, 400);
        // CSV.
        let r = app.handle(&Request {
            method: "GET".into(),
            path: "/api/v1/sites/report".into(),
            query: vec![
                ("month".into(), "2026-11".into()),
                ("format".into(), "csv".into()),
            ],
            headers: vec![("authorization".into(), format!("Bearer {ada}"))],
            ..Default::default()
        });
        let text = String::from_utf8(r.body).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 4, "{text}");
        assert!(
            lines[2].starts_with("izmir,87.")
                && lines[2].contains(",2,")
                && lines[2].contains("2026-11-30"),
            "{text}"
        );
        assert!(lines[3].starts_with("(all devices),"), "{text}");
        // Scoped to izmir: izmir alone, no fleet row; another label: refused.
        let (s, v) = get(&ida, "month=2026-11");
        assert_eq!(
            (s, v["sites"].as_array().unwrap().len(), &v["fleet"]),
            (200, 1, &Value::Null)
        );
        assert_eq!(v["sites"][0]["value"], "izmir");
        assert_eq!(get(&lea, "month=2026-11").0, 403);
        // The days survive a restart (history.bin, format 3).
        app.save_history().unwrap();
        // And through the journal: ten more minutes, one izmir device gone.
        for k in 1..=20u64 {
            let t = t0 + 3 * 86_400 + k * 30;
            app.clock.store(t, std::sync::atomic::Ordering::Relaxed);
            app.store.update(|tx| {
                for i in 1..4 {
                    let l = tx.data.live.get_mut(&format!("d{i}")).unwrap();
                    l.last_seen = t;
                }
            });
            app.tick();
        }
        assert!(!app.write_history().unwrap().snapshot);
        let dec = get(&ada, "month=2026-12").1;
        assert_eq!(dec["sites"][1]["outages"], 1, "{dec}");
        let before = get(&ada, "month=2026-11").1;
        let again = App::new(Store::open(&dir).unwrap());
        again.history_by.set("site".into()).unwrap();
        again
            .clock
            .store(t0 + 3 * 86_400, std::sync::atomic::Ordering::Relaxed);
        again.load_history().unwrap();
        let tok = token(&again, "ada2", Role::Admin, "");
        let after = call(
            &again,
            "GET",
            "/api/v1/sites/report?month=2026-11",
            &tok,
            Value::Null,
        )
        .1;
        assert_eq!(before["sites"], after["sites"]);
        let dec2 = call(
            &again,
            "GET",
            "/api/v1/sites/report?month=2026-12",
            &tok,
            Value::Null,
        )
        .1;
        assert_eq!(dec["sites"], dec2["sites"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_month_is_frozen_once_with_its_digests_in_the_chain() {
        use crate::daily::DayCount;
        use crate::monthly::sha256_hex;
        use std::sync::atomic::Ordering::Relaxed;
        let dir = std::env::temp_dir().join(format!("es-fleet-frozen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = App::new(Store::open(&dir).unwrap());
        app.history_by.set("site".into()).unwrap();
        app.alerts.allow_local.store(true, Relaxed);
        let ada = token(&app, "ada", Role::Admin, "");
        let ida = token(&app, "ida", Role::Operator, "site=izmir");
        // 2026-11-30: izmir online half of its device time, bursa all.
        let day = 20_787u32;
        let row = |v: &str, devices: u64, online: u64| DayCount {
            value: v.into(),
            secs: 3600,
            devices: devices * 3600,
            online: online * 3600,
            ..Default::default()
        };
        app.store.update(|tx| {
            tx.data.daily.insert(
                day,
                vec![row("", 4, 3), row("izmir", 2, 1), row("bursa", 2, 2)],
            );
        });
        // Rules: the whole report, one site's, and a selector that cannot narrow it.
        let rule = |sel: Value| {
            call(
                &app,
                "POST",
                "/api/v1/alert-rules",
                &ada,
                json!({"name": "monthly", "kind": "sites.report", "selector": sel,
                        "targets": ["http://127.0.0.1:9/hook"]}),
            )
        };
        assert_eq!(rule(json!({})).0, 201);
        assert_eq!(rule(json!({"site": "izmir"})).0, 201);
        let (s, v) = rule(json!({"line": "a"}));
        assert_eq!(
            (s, v["error"]["code"].as_str()),
            (400, Some("bad_selector")),
            "{v}"
        );
        let dec1 = u64::from(day + 1) * 86_400;
        // Still within the grace after midnight: nothing yet.
        app.clock.store(dec1 + 60, Relaxed);
        assert!(app.reports_tick().is_empty());
        app.clock.store(dec1 + 400, Relaxed);
        assert_eq!(app.reports_tick(), ["2026-11"]);
        assert!(app.reports_tick().is_empty(), "frozen once");
        let get = |tok: &str, q: &str| {
            let r = app.handle(&Request {
                method: "GET".into(),
                path: "/api/v1/sites/report".into(),
                query: q
                    .split('&')
                    .filter_map(|kv| kv.split_once('='))
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
                headers: vec![("authorization".into(), format!("Bearer {tok}"))],
                ..Default::default()
            });
            (r.status, r.body)
        };
        let json_of = |b: &[u8]| serde_json::from_slice::<Value>(b).unwrap();
        let (s, b) = get(&ada, "month=2026-11");
        let v = json_of(&b);
        assert_eq!(s, 200, "{v}");
        let f = &v["frozen"];
        assert_eq!(f["intact"], true, "{v}");
        assert_eq!(v["sites"].as_array().unwrap().len(), 2);
        assert_eq!(v["fleet"]["online"], 75.0);
        // The files as written have the digests the chain holds.
        let (_, csv) = get(&ada, "month=2026-11&format=csv");
        let (_, raw) = get(&ada, "month=2026-11&format=frozen");
        assert_eq!(sha256_hex(&csv), f["csv_sha256"].as_str().unwrap());
        assert_eq!(sha256_hex(&raw), f["json_sha256"].as_str().unwrap());
        let msg = app.store.read(|d| {
            d.events
                .iter()
                .find(|e| e.kind == "sites.report")
                .map(|e| e.message.clone())
                .unwrap()
        });
        assert!(
            msg.starts_with("2026-11: 2 site value(s), fleet online 75 %"),
            "{msg}"
        );
        assert!(msg.contains(f["json_sha256"].as_str().unwrap()), "{msg}");
        assert!(msg.contains(f["csv_sha256"].as_str().unwrap()), "{msg}");
        // Counts arriving later do not move a frozen month.
        app.store
            .update(|tx| tx.data.daily.get_mut(&day).unwrap()[1].online = 0);
        assert_eq!(
            json_of(&get(&ada, "month=2026-11").1)["fleet"]["online"],
            75.0
        );
        // Scoped: its own row of the frozen month; not the whole file.
        let v = json_of(&get(&ida, "month=2026-11").1);
        assert_eq!(v["sites"].as_array().unwrap().len(), 1, "{v}");
        assert_eq!(
            (&v["sites"][0]["value"], &v["fleet"]),
            (&json!("izmir"), &Value::Null)
        );
        assert_eq!(get(&ida, "month=2026-11&format=frozen").0, 403);
        let (s, b) = get(&ida, "month=2026-11&format=csv");
        assert_eq!((s, String::from_utf8(b).unwrap().lines().count()), (200, 2));
        // This month is not frozen yet.
        assert_eq!(get(&ada, "month=2026-12&format=frozen").0, 404);
        // Each rule's webhook: the whole report, or izmir's row alone.
        let q: Vec<Value> = app
            .alerts
            .queue
            .lock()
            .unwrap()
            .iter()
            .map(|d| d.body.clone())
            .collect();
        assert_eq!(q.len(), 2);
        let mut n: Vec<usize> = q
            .iter()
            .map(|b| b["report"]["sites"].as_array().unwrap().len())
            .collect();
        n.sort();
        assert_eq!(n, [1, 2]);
        assert!(
            q[0]["text"]
                .as_str()
                .unwrap()
                .starts_with("[edgeslot] Monthly report 2026-11:"),
            "{}",
            q[0]
        );
        // A restart keeps the frozen month and does not freeze it again.
        drop(app);
        let app = App::new(Store::open(&dir).unwrap());
        app.history_by.set("site".into()).unwrap();
        app.clock.store(dec1 + 500, Relaxed);
        assert!(app.reports_tick().is_empty());
        // A changed file no longer has its digest.
        let p = dir.join("reports").join("sites-2026-11.json");
        let text = std::fs::read_to_string(&p).unwrap();
        std::fs::write(&p, text.replacen("75.0", "99.0", 1)).unwrap();
        let app = App::new(Store::open(&dir).unwrap());
        app.history_by.set("site".into()).unwrap();
        let ada2 = token(&app, "ada2", Role::Admin, "");
        let r = app.handle(&Request {
            method: "GET".into(),
            path: "/api/v1/sites/report".into(),
            query: vec![("month".into(), "2026-11".into())],
            headers: vec![("authorization".into(), format!("Bearer {ada2}"))],
            ..Default::default()
        });
        let v: Value = serde_json::from_slice(&r.body).unwrap();
        assert_eq!(v["frozen"]["intact"], false, "{v}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_sites_worst_devices_come_from_each_devices_own_days() {
        use std::sync::atomic::Ordering::Relaxed;
        let dir = std::env::temp_dir().join(format!("es-fleet-devdays-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = App::new(Store::open(&dir).unwrap());
        app.history_by.set("site".into()).unwrap();
        let ada = token(&app, "ada", Role::Admin, "");
        let bea = token(&app, "bea", Role::Viewer, "site=bursa");
        let t0: u64 = 20_787 * 86_400; // 2026-11-30
        app.clock.store(t0, Relaxed);
        let site = |i: usize| if i < 3 { "izmir" } else { "bursa" };
        app.store.update(|tx| {
            for i in 0..4 {
                let d: Device = serde_json::from_value(json!({
                    "id": format!("d{i}"), "name": format!("gw-{i}"), "public_key": "", "enrolled": 0,
                    "every": 30, "labels": {"site": site(i)},
                }))
                .unwrap();
                tx.put(d).unwrap();
            }
        });
        // gw-1 is gone 06:00 to 12:00, gw-2 two short times of 10 minutes.
        let gone = |i: usize, t: u64| {
            let h = t - t0;
            (i == 1 && (6 * 3600..12 * 3600).contains(&h))
                || (i == 2 && ((3600..4200).contains(&h) || (7200..7800).contains(&h)))
        };
        for k in 0..2880u64 {
            let t = t0 + k * 30;
            app.clock.store(t, Relaxed);
            app.store.update(|tx| {
                for i in 0..4 {
                    if !gone(i, t) {
                        tx.data.live.insert(
                            format!("d{i}"),
                            crate::store::Live {
                                last_seen: t,
                                online: true,
                                written: t,
                            },
                        );
                    }
                }
            });
            app.tick();
        }
        let (s, v) = call(
            &app,
            "GET",
            "/api/v1/sites/report?month=2026-11&site=izmir",
            &ada,
            Value::Null,
        );
        assert_eq!(s, 200, "{v}");
        let list = v["site"]["devices"].as_array().unwrap();
        let names: Vec<&str> = list.iter().map(|x| x["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["gw-1", "gw-2", "gw-0"], "{v}");
        let w = &list[0];
        // 6 h of 24 offline, a heartbeat's grace (90 s) later.
        let share = w["online"].as_f64().unwrap();
        assert!((75.0..75.3).contains(&share), "{w}");
        assert_eq!(w["outages"], 1);
        let longest = w["longest_outage_min"].as_u64().unwrap();
        assert!((355..=360).contains(&longest), "{w}");
        assert_eq!(
            (list[1]["outages"].as_u64(), list[2]["online"].as_f64()),
            (Some(2), Some(100.0))
        );
        assert_eq!(v["site"]["counted"], 3);
        assert_eq!(v["site"]["from"], "2026-11-30");
        // Scoped to bursa: izmir's devices are not its to see.
        assert_eq!(
            call(
                &app,
                "GET",
                "/api/v1/sites/report?month=2026-11&site=izmir",
                &bea,
                Value::Null
            )
            .0,
            404
        );
        let (s, v) = call(
            &app,
            "GET",
            "/api/v1/sites/report?month=2026-11&site=bursa",
            &bea,
            Value::Null,
        );
        assert_eq!(
            (s, v["site"]["devices"].as_array().map(Vec::len)),
            (200, Some(1)),
            "{v}"
        );
        // A restart keeps the device days (history.bin format 4).
        app.save_history().unwrap();
        let before = app.store.read(|d| d.dev_days["d1"].clone());
        drop(app);
        let app = App::new(Store::open(&dir).unwrap());
        app.load_history().unwrap();
        let after = app.store.read(|d| d.dev_days["d1"].clone());
        assert_eq!(after.get(20_787), before.get(20_787));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
