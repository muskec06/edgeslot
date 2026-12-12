//! Groups and the audit trail (faz-19/05): the fleet summarised by the
//! values of one label, changes to many devices at once, and the event
//! log filtered and exported (CSV or JSON) from every log file on disk.

use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::api::{App, Caller};
use crate::devices::{labels, problems, valid_label};
use crate::http::{Request, Response};
use crate::store::{self, Event};

/// Most events one export returns.
pub const EXPORT_MAX: usize = 100_000;

/// The `GET /api/v1/events` filters: `kind` (comma-separated prefixes,
/// `device.` or `config.update`), `device`, `actor`, `since`, `until`
/// (Unix time), `q` (text in the message, case ignored).
pub struct Filter {
    kinds: Vec<String>,
    device: Option<String>,
    actor: Option<String>,
    since: u64,
    until: u64,
    q: Option<String>,
}

impl Filter {
    pub fn from(req: &Request) -> Filter {
        let s = |k: &str| req.query(k).filter(|v| !v.is_empty()).map(str::to_string);
        let n = |k: &str, d: u64| req.query(k).and_then(|v| v.parse().ok()).unwrap_or(d);
        Filter {
            kinds: s("kind")
                .map(|k| {
                    k.split(',')
                        .map(|x| x.trim().to_string())
                        .filter(|x| !x.is_empty())
                        .collect()
                })
                .unwrap_or_default(),
            device: s("device"),
            actor: s("actor"),
            since: n("since", 0),
            until: n("until", u64::MAX),
            q: s("q").map(|q| q.to_lowercase()),
        }
    }

    pub fn keep(&self, e: &Event) -> bool {
        (self.kinds.is_empty() || self.kinds.iter().any(|k| e.kind.starts_with(k.as_str())))
            && self.device.as_ref().map_or(true, |d| &e.device == d)
            && self.actor.as_ref().map_or(true, |a| &e.actor == a)
            && e.time >= self.since
            && e.time <= self.until
            && self
                .q
                .as_ref()
                .map_or(true, |q| e.message.to_lowercase().contains(q))
    }
}

pub(crate) fn csv_field(s: &str) -> String {
    // A leading = + - @ would be a formula in a spreadsheet.
    let s = if s.starts_with(['=', '+', '-', '@']) {
        format!("'{s}")
    } else {
        s.to_string()
    };
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

/// Events as CSV: time (Unix), time (UTC, RFC 3339), kind, device,
/// actor, message.
pub fn csv(events: &[Event]) -> String {
    let mut out = String::from("time,utc,kind,device,actor,message\r\n");
    for e in events {
        out += &format!(
            "{},{},{},{},{},{}\r\n",
            e.time,
            utc(e.time),
            csv_field(&e.kind),
            csv_field(&e.device),
            csv_field(&e.actor),
            csv_field(&e.message)
        );
    }
    out
}

/// RFC 3339 UTC time of a Unix time (civil-from-days).
pub fn utc(t: u64) -> String {
    let days = (t / 86400) as i64;
    let s = t % 86400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        s / 3600,
        s % 3600 / 60,
        s % 60
    )
}

impl App {
    /// `GET /api/v1/events`: the newest events in memory (`limit`, default
    /// 100), or with `format=csv|json` every matching event on disk as a
    /// download.
    /// `GET /groups` over the devices in `scope` (faz-29/03b; empty: all).
    pub(crate) fn groups_in(&self, req: &Request, scope: &crate::scope::Scope) -> Response {
        let now = self.now();
        let v = self.store.read(|data| {
            let devs: Vec<_> = data
                .devices
                .values()
                .filter(|d| !d.revoked && crate::scope::covers(scope, &d.labels))
                .collect();
            let mut keys: BTreeMap<&str, usize> = BTreeMap::new();
            for d in &devs {
                for k in d.labels.keys() {
                    *keys.entry(k).or_default() += 1;
                }
            }
            let by = req
                .query("by")
                .map(str::to_string)
                .or_else(|| keys.contains_key("site").then(|| "site".into()))
                .or_else(|| {
                    keys.iter()
                        .max_by_key(|(_, n)| **n)
                        .map(|(k, _)| k.to_string())
                })
                .unwrap_or_default();
            let mut groups: BTreeMap<String, Value> = BTreeMap::new();
            let mut none = 0;
            for d in &devs {
                let Some(val) = d.labels.get(&by) else {
                    none += 1;
                    continue;
                };
                let g = groups.entry(val.clone()).or_insert_with(|| {
                    json!({"value": val, "devices": 0, "online": 0, "problems": 0,
                                   "versions": {}, "channels": {}, "plugins": 0})
                });
                let online = self.is_online(d, data.live.get(&d.id), now);
                let bump = |g: &mut Value, k: &str| g[k] = json!(g[k].as_u64().unwrap_or(0) + 1);
                bump(g, "devices");
                if online {
                    bump(g, "online");
                    if !problems(&d.status).is_empty() {
                        bump(g, "problems");
                    }
                }
                let n = g["versions"][&d.version].as_u64().unwrap_or(0);
                g["versions"][&d.version] = json!(n + 1);
                let n = g["channels"][&d.channel].as_u64().unwrap_or(0);
                g["channels"][&d.channel] = json!(n + 1);
                let p = d.status["plugins"].as_array().map_or(0, Vec::len) as u64;
                g["plugins"] = json!(g["plugins"].as_u64().unwrap_or(0) + p);
            }
            json!({"by": by, "keys": keys, "groups": groups.into_values().collect::<Vec<_>>(),
                           "unlabelled": none})
        });
        Response::json(200, &v)
    }

    pub fn events_api(&self, req: &Request) -> Response {
        self.events_in(req, &Default::default(), "")
    }

    /// The events on screen for a caller limited to `scope` (faz-29/03b):
    /// those about its devices and its own; no export.
    pub(crate) fn events_in(
        &self,
        req: &Request,
        scope: &crate::scope::Scope,
        me: &str,
    ) -> Response {
        let f = Filter::from(req);
        if !scope.is_empty() && req.query("format").is_some() {
            return Response::error(403, "out_of_scope", "the export is the whole fleet's");
        }
        match req.query("format") {
            None => {
                let limit = req
                    .query("limit")
                    .and_then(|l| l.parse::<usize>().ok())
                    .unwrap_or(100)
                    .min(store::EVENTS_IN_MEMORY);
                let events: Vec<Value> = self.store.read(|d| {
                    d.events
                        .iter()
                        .rev()
                        .filter(|e| f.keep(e))
                        .filter(|e| {
                            scope.is_empty()
                                || (!me.is_empty() && e.actor == me)
                                || d.devices
                                    .get(&e.device)
                                    .is_some_and(|dev| crate::scope::covers(scope, &dev.labels))
                        })
                        .take(limit)
                        .map(|e| {
                            let mut v = serde_json::to_value(e).unwrap_or(Value::Null);
                            // The panel shows names without the device list.
                            if let Some(dev) = d.devices.get(&e.device) {
                                v["device_name"] = json!(dev.name);
                            }
                            v
                        })
                        .collect()
                });
                Response::json(200, &json!({ "events": events }))
            }
            Some(fmt @ ("csv" | "json")) => {
                let mut all = self.store.all_events(|e| f.keep(e));
                all.reverse();
                all.truncate(EXPORT_MAX);
                let name = format!(
                    "edgeslot-fleet-events-{}.{fmt}",
                    utc(self.now()).replace(':', "")
                );
                let r = if fmt == "csv" {
                    Response::new(200, "text/csv; charset=utf-8", csv(&all))
                } else {
                    Response::json(200, &json!({ "events": all }))
                };
                r.with_header(
                    "Content-Disposition",
                    &format!("attachment; filename=\"{name}\""),
                )
            }
            Some(_) => Response::error(400, "bad_format", "format: csv or json"),
        }
    }

    pub fn group_api(
        &self,
        m: &str,
        rest: &[&str],
        req: &Request,
        caller: &Caller,
    ) -> Option<Response> {
        let who = caller.name().to_string();
        Some(match (m, rest) {
            ("GET", ["groups"]) => self.groups_in(req, &Default::default()),
            ("POST", ["devices", "bulk"]) => {
                let body = serde_json::from_slice::<Value>(&req.body).unwrap_or(Value::Null);
                let Some(sel) = body.get("selector") else {
                    return Some(Response::error(
                        400,
                        "bad_selector",
                        "selector needed ({} for every device)",
                    ));
                };
                let sel = match labels(sel) {
                    Ok(s) => s,
                    Err(r) => return Some(r),
                };
                let set = match body.get("labels").map(labels).transpose() {
                    Ok(l) => l.unwrap_or_default(),
                    Err(r) => return Some(r),
                };
                let remove: Vec<String> = body["remove_labels"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|k| k.as_str().map(String::from))
                    .collect();
                if remove.iter().any(|k| !valid_label(k)) {
                    return Some(Response::error(
                        400,
                        "bad_labels",
                        "remove_labels: label keys",
                    ));
                }
                let channel = body["channel"].as_str().map(String::from);
                if channel.as_deref().is_some_and(|c| !valid_label(c)) {
                    return Some(Response::error(
                        400,
                        "bad_channel",
                        "channel: 1-63 of a-z A-Z 0-9 . _ - /",
                    ));
                }
                if set.is_empty() && remove.is_empty() && channel.is_none() {
                    return Some(Response::error(
                        400,
                        "nothing",
                        "labels, remove_labels or channel needed",
                    ));
                }
                let mut what = Vec::new();
                if !set.is_empty() {
                    what.push(format!(
                        "labels +{}",
                        set.iter()
                            .map(|(k, v)| format!("{k}={v}"))
                            .collect::<Vec<_>>()
                            .join(",")
                    ));
                }
                if !remove.is_empty() {
                    what.push(format!("labels -{}", remove.join(",")));
                }
                if let Some(c) = &channel {
                    what.push(format!("channel {c}"));
                }
                let what = what.join("; ");
                let r = self.store.update(|tx| {
                    let ids: Vec<String> = tx
                        .data
                        .devices
                        .values()
                        .filter(|d| {
                            !d.revoked && sel.iter().all(|(k, v)| d.labels.get(k) == Some(v))
                        })
                        .map(|d| d.id.clone())
                        .collect();
                    for id in &ids {
                        let mut d = tx.data.devices[id].clone();
                        for k in &remove {
                            d.labels.remove(k);
                        }
                        d.labels.extend(set.clone());
                        if let Some(c) = &channel {
                            d.channel = c.clone();
                        }
                        tx.put(d)?;
                        tx.event("device.update", id, &who, format!("bulk: {what}"));
                    }
                    let s = if sel.is_empty() {
                        "every device".to_string()
                    } else {
                        sel.iter()
                            .map(|(k, v)| format!("{k}={v}"))
                            .collect::<Vec<_>>()
                            .join(",")
                    };
                    tx.event(
                        "device.bulk",
                        "",
                        &who,
                        format!("{what} on {} device(s) ({s})", ids.len()),
                    );
                    Ok::<_, String>(ids)
                });
                match r {
                    Ok(ids) => Response::json(200, &json!({"changed": ids.len(), "devices": ids})),
                    Err(e) => Response::error(500, "store", &e),
                }
            }
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Device, Live, Store};
    use std::sync::atomic::Ordering;

    struct T {
        app: App,
        dir: std::path::PathBuf,
        caller: Caller,
    }
    impl Drop for T {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }
    impl T {
        fn new(name: &str) -> T {
            let dir =
                std::env::temp_dir().join(format!("es-fleet-gr-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            let app = App::new(Store::open(&dir).unwrap());
            app.clock.store(1000, Ordering::Relaxed);
            app.store.update(|tx| {
                for i in 0..6 {
                    let site = ["izmir", "bursa"][i % 2];
                    let mut d: Device = serde_json::from_value(json!({
                        "id": format!("d{i:02}"), "name": format!("gw-{i:02}"), "public_key": "",
                        "enrolled": 0, "labels": {"site": site}, "version": "0.0.1",
                    }))
                    .unwrap();
                    let state = if i == 2 { "backoff" } else { "running" };
                    d.status = json!({"plugins": [{"name": "meter", "state": state}]});
                    tx.put(d).unwrap();
                    tx.data.live.insert(
                        format!("d{i:02}"),
                        Live {
                            last_seen: 1000,
                            online: i != 4,
                            written: 0,
                        },
                    );
                }
            });
            T {
                app,
                dir,
                caller: Caller::test("ops"),
            }
        }
        fn call(&self, m: &str, path: &str, body: Value) -> Response {
            let (path, q) = path.split_once('?').unwrap_or((path, ""));
            let rest: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
            let req = Request {
                method: m.into(),
                path: path.into(),
                query: crate::http::parse_query(q),
                body: body.to_string().into_bytes(),
                ..Default::default()
            };
            if rest == ["events"] {
                return self.app.events_api(&req);
            }
            self.app.group_api(m, &rest, &req, &self.caller).unwrap()
        }
        fn json(&self, m: &str, path: &str, body: Value) -> (u16, Value) {
            let r = self.call(m, path, body);
            (
                r.status,
                serde_json::from_slice(&r.body).unwrap_or(Value::Null),
            )
        }
    }

    #[test]
    fn groups_summarise_a_label() {
        let t = T::new("groups");
        let (s, v) = t.json("GET", "groups", Value::Null);
        assert_eq!(s, 200);
        assert_eq!(v["by"], "site");
        let g = &v["groups"];
        assert_eq!(g[0]["value"], "bursa");
        assert_eq!(
            (g[0]["devices"].as_u64(), g[0]["online"].as_u64()),
            (Some(3), Some(3))
        );
        assert_eq!(g[1]["value"], "izmir");
        // d04 is offline, d02 has a plugin in backoff.
        assert_eq!(
            (g[1]["online"].as_u64(), g[1]["problems"].as_u64()),
            (Some(2), Some(1))
        );
        assert_eq!(g[1]["versions"]["0.0.1"], 3);
        let (_, v) = t.json("GET", "groups?by=line", Value::Null);
        assert_eq!(
            (
                v["groups"].as_array().unwrap().len(),
                v["unlabelled"].as_u64()
            ),
            (0, Some(6))
        );
    }

    #[test]
    fn bulk_changes_the_selected_devices_with_an_audit_trail() {
        let t = T::new("bulk");
        let (s, v) = t.json(
            "POST",
            "devices/bulk",
            json!({"selector": {"site": "izmir"}, "labels": {"line": "2"}, "channel": "canary"}),
        );
        assert_eq!((s, v["changed"].as_u64()), (200, Some(3)), "{v}");
        t.app.store.read(|d| {
            assert_eq!(d.devices["d00"].labels["line"], "2");
            assert_eq!(d.devices["d00"].channel, "canary");
            assert!(!d.devices["d01"].labels.contains_key("line"));
        });
        let (s, v) = t.json(
            "POST",
            "devices/bulk",
            json!({"selector": {}, "remove_labels": ["line"]}),
        );
        assert_eq!((s, v["changed"].as_u64()), (200, Some(6)));
        assert!(t
            .app
            .store
            .read(|d| d.devices.values().all(|x| !x.labels.contains_key("line"))));
        // Refusals.
        assert_eq!(
            t.call("POST", "devices/bulk", json!({"labels": {"a": "b"}}))
                .status,
            400
        );
        assert_eq!(
            t.call("POST", "devices/bulk", json!({"selector": {}}))
                .status,
            400
        );
        assert_eq!(
            t.call(
                "POST",
                "devices/bulk",
                json!({"selector": {}, "labels": {"a b": "c"}})
            )
            .status,
            400
        );

        // The trail: filters and exports.
        let (_, v) = t.json("GET", "events?kind=device.bulk", Value::Null);
        assert_eq!(v["events"].as_array().unwrap().len(), 2);
        let (_, v) = t.json("GET", "events?kind=device.update&device=d00", Value::Null);
        assert_eq!(v["events"].as_array().unwrap().len(), 2);
        let (_, v) = t.json("GET", "events?actor=ops&q=CANARY", Value::Null);
        assert_eq!(v["events"].as_array().unwrap().len(), 4, "{v}");
        let r = t.call("GET", "events?format=csv&kind=device.", Value::Null);
        assert_eq!(r.status, 200);
        assert!(r
            .headers
            .iter()
            .any(|(k, v)| k == "Content-Disposition" && v.contains(".csv")));
        let text = String::from_utf8(r.body).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "time,utc,kind,device,actor,message");
        assert_eq!(lines.len(), 1 + 9 + 2);
        assert!(lines[1].contains("device.bulk"), "{}", lines[1]);
        let (_, v) = t.json("GET", "events?format=json&device=d01", Value::Null);
        assert_eq!(v["events"].as_array().unwrap().len(), 1);
        assert_eq!(t.call("GET", "events?format=xml", Value::Null).status, 400);
    }

    #[test]
    fn the_event_log_rotates_and_exports_read_every_file() {
        let t = T::new("rotate");
        t.app.store.update(|tx| {
            tx.data.events_max = 2000;
            for i in 0..200 {
                tx.event("test.tick", "", "", format!("event {i:03}"));
            }
        });
        let files = store::event_files(t.app.store.dir());
        assert_eq!(files.len(), store::EVENTS_KEEP + 1, "{files:?}");
        for f in &files {
            assert!(std::fs::metadata(f).unwrap().len() <= 2000 + 200);
        }
        let all = t.app.store.all_events(|e| e.kind == "test.tick");
        // The oldest fell off; the rest are in order.
        assert!(all.len() < 200 && all.len() > 40, "{}", all.len());
        assert_eq!(all.last().unwrap().message, "event 199");
        assert!(all.windows(2).all(|w| w[0].message < w[1].message));
    }

    #[test]
    fn csv_quotes_and_defuses_formulas_and_utc_is_right() {
        let e = Event {
            time: 1_765_152_000,
            kind: "x".into(),
            device: String::new(),
            actor: "=cmd".into(),
            message: "a, \"b\"\nc".into(),
            prev: String::new(),
        };
        let text = csv(&[e]);
        assert!(
            text.contains("1765152000,2025-12-08T00:00:00Z,x,,'=cmd,\"a, \"\"b\"\"\nc\""),
            "{text}"
        );
        assert_eq!(utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc(951_782_400), "2000-02-29T00:00:00Z");
    }
}
