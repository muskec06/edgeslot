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
            && self.device.as_ref().map_or(true, |d| e.about(d))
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
            csv_field(&if e.devices.is_empty() {
                e.device.clone()
            } else {
                e.devices.join(" ")
            }),
            csv_field(&e.actor),
            csv_field(&e.message)
        );
    }
    out
}

/// Whether a caller limited to `scope` sees an event (faz-29/03b): its
/// own, or one about a device of its scope (one of a bulk change's will
/// do, faz-31/04).
pub(crate) fn event_visible(
    e: &Event,
    d: &store::Data,
    scope: &crate::scope::Scope,
    me: &str,
) -> bool {
    let mine = |id: &String| {
        d.devices
            .get(id)
            .is_some_and(|dev| crate::scope::covers(scope, &dev.labels))
    };
    scope.is_empty()
        || (!me.is_empty() && e.actor == me)
        || mine(&e.device)
        || e.devices.iter().any(mine)
}

/// An event for a list on screen: the device's name; a bulk change's ids
/// become a count (the export keeps them), and a scoped caller counts
/// only its own devices, without the selector (faz-31/04).
pub(crate) fn event_view(e: &Event, d: &store::Data, scope: &crate::scope::Scope) -> Value {
    let mut v = serde_json::to_value(e).unwrap_or(Value::Null);
    if let Some(dev) = d.devices.get(&e.device) {
        v["device_name"] = json!(dev.name);
    }
    if let Some(o) = v.as_object_mut() {
        o.remove("changes");
    }
    if !e.changes.is_empty() {
        // The list shows how many; a device's page its own row
        // ([`event_for`]); the export has them all.
        v["change_count"] = json!(e
            .changes
            .keys()
            .filter(|id| {
                scope.is_empty()
                    || d.devices
                        .get(*id)
                        .is_some_and(|dev| crate::scope::covers(scope, &dev.labels))
            })
            .count());
    }
    if !e.devices.is_empty() {
        let own = if scope.is_empty() {
            e.devices.len()
        } else {
            e.devices
                .iter()
                .filter(|id| {
                    d.devices
                        .get(*id)
                        .is_some_and(|dev| crate::scope::covers(scope, &dev.labels))
                })
                .count()
        };
        if let Some(o) = v.as_object_mut() {
            o.remove("devices");
        }
        v["device_count"] = json!(own);
        if !scope.is_empty() {
            if let Some((what, _)) = e.message.rsplit_once(" on ") {
                v["message"] = json!(format!("{what} on {own} of your device(s)"));
            }
        }
    }
    v
}

/// [`event_view`] on device `id`'s page: with its own label changes
/// (`change`: key → [before, after]).
pub(crate) fn event_for(
    e: &Event,
    d: &store::Data,
    scope: &crate::scope::Scope,
    id: &str,
) -> Value {
    let mut v = event_view(e, d, scope);
    if let Some(c) = e.changes.get(id) {
        v["change"] = json!(c);
    }
    v
}

/// Largest event line an import writes (faz-32/03): one with more
/// changes is split into parts.
pub const EVENT_LINE_MAX: usize = 1 << 20;

/// An import's changes in parts whose lines stay under `max` bytes
/// (estimated from the JSON of each device's changes, with room for the
/// rest of the line).
pub(crate) fn split_changes(changes: store::Changes, max: usize) -> Vec<store::Changes> {
    let room = max.saturating_sub(4096).max(1);
    let mut parts = vec![store::Changes::new()];
    let mut size = 0;
    for (id, c) in changes {
        // The id twice (devices and changes) and its changes.
        let n = serde_json::to_string(&c).map_or(0, |s| s.len()) + 2 * id.len() + 8;
        if size + n > room && !parts.last().is_some_and(|p| p.is_empty()) {
            parts.push(store::Changes::new());
            size = 0;
        }
        size += n;
        if let Some(p) = parts.last_mut() {
            p.insert(id, c);
        }
    }
    parts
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
                        .filter(|e| event_visible(e, d, scope, me))
                        .take(limit)
                        .map(|e| event_view(e, d, scope))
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
        Some(match (m, rest) {
            ("GET", ["groups"]) => self.groups_in(req, &Default::default()),
            ("POST", ["devices", "bulk"]) => self.bulk_labels(req, caller),
            _ => return None,
        })
    }
}

/// Most devices or rows one bulk change names (faz-30/02).
pub const BULK_MAX: usize = 10_000;

/// What a bulk change does to one device.
struct Change {
    id: String,
    set: BTreeMap<String, String>,
    remove: Vec<String>,
}

impl App {
    /// `POST /api/v1/devices/bulk`: labels (and the channel) of many devices
    /// at once (faz-21, faz-30/02). The devices: those a `selector` picks,
    /// a list of `devices` (ids), or `rows` of `{"device": id or name,
    /// "labels"}` each with its own labels (the panel's CSV import). A
    /// scoped caller changes only its own devices and never a label its
    /// scope names: a device would leave the scope, or join another's.
    fn bulk_labels(&self, req: &Request, caller: &Caller) -> Response {
        let who = caller.name().to_string();
        let body = serde_json::from_slice::<Value>(&req.body).unwrap_or(Value::Null);
        let set = match body.get("labels").map(labels).transpose() {
            Ok(l) => l.unwrap_or_default(),
            Err(r) => return r,
        };
        let remove: Vec<String> = body["remove_labels"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|k| k.as_str().map(String::from))
            .collect();
        if remove.iter().any(|k| !valid_label(k)) {
            return Response::error(400, "bad_labels", "remove_labels: label keys");
        }
        let channel = body["channel"].as_str().map(String::from);
        if channel.as_deref().is_some_and(|c| !valid_label(c)) {
            return Response::error(400, "bad_channel", "channel: 1-63 of a-z A-Z 0-9 . _ - /");
        }
        // The rows of an import: each its own labels.
        let mut rows: Vec<(String, BTreeMap<String, String>)> = Vec::new();
        if let Some(r) = body.get("rows") {
            let Some(r) = r.as_array().filter(|r| r.len() <= BULK_MAX) else {
                return Response::error(
                    400,
                    "bad_rows",
                    &format!("rows: at most {BULK_MAX} of {{\"device\", \"labels\"}}"),
                );
            };
            for row in r {
                let dev = row["device"].as_str().unwrap_or("").trim().to_string();
                let l = match labels(&row["labels"]) {
                    Ok(l) => l,
                    Err(r) => return r,
                };
                if dev.is_empty() {
                    return Response::error(400, "bad_rows", "rows: a device id or name each");
                }
                rows.push((dev, l));
            }
        }
        let list: Option<Vec<String>> = body.get("devices").map(|v| {
            v.as_array()
                .into_iter()
                .flatten()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        });
        let sel = match body.get("selector").map(labels).transpose() {
            Ok(s) => s,
            Err(r) => return r,
        };
        let ways = usize::from(sel.is_some())
            + usize::from(list.is_some())
            + usize::from(!rows.is_empty());
        if ways != 1 {
            return Response::error(
                400,
                "bad_selector",
                "one of selector ({} for every device), devices or rows",
            );
        }
        if list.as_ref().is_some_and(|l| l.len() > BULK_MAX) {
            return Response::error(400, "bad_devices", &format!("devices: at most {BULK_MAX}"));
        }
        if rows.is_empty() && set.is_empty() && remove.is_empty() && channel.is_none() {
            return Response::error(400, "nothing", "labels, remove_labels or channel needed");
        }
        let scope = &caller.scope;
        let touched = set
            .keys()
            .chain(remove.iter())
            .chain(rows.iter().flat_map(|r| r.1.keys()));
        if let Some(k) = touched.into_iter().find(|k| scope.contains_key(*k)) {
            return self.out_of_scope(caller, &format!("label {k} of its scope"));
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
        let what = if rows.is_empty() {
            what.join("; ")
        } else {
            "labels from an import".to_string()
        };
        let r = self.store.update(|tx| {
            let mine =
                |d: &crate::store::Device| !d.revoked && crate::scope::covers(scope, &d.labels);
            let mut unknown = Vec::new();
            let changes: Vec<Change> = if let Some(sel) = &sel {
                tx.data
                    .devices
                    .values()
                    .filter(|d| mine(d) && sel.iter().all(|(k, v)| d.labels.get(k) == Some(v)))
                    .map(|d| Change {
                        id: d.id.clone(),
                        set: set.clone(),
                        remove: remove.clone(),
                    })
                    .collect()
            } else {
                // Ids, or names for the rows of an import.
                let names: BTreeMap<&str, &str> = if rows.is_empty() {
                    BTreeMap::new()
                } else {
                    tx.data
                        .devices
                        .values()
                        .filter(|d| mine(d))
                        .map(|d| (d.name.as_str(), d.id.as_str()))
                        .collect()
                };
                let pick = |key: &str| -> Option<String> {
                    match tx.data.devices.get(key) {
                        Some(d) if mine(d) => Some(d.id.clone()),
                        _ => names.get(key).map(|s| s.to_string()),
                    }
                };
                let wanted: Vec<(String, BTreeMap<String, String>)> = match &list {
                    Some(l) => l.iter().map(|k| (k.clone(), set.clone())).collect(),
                    None => rows.clone(),
                };
                let mut out = Vec::new();
                for (key, l) in wanted {
                    // Another scope's device is as unknown as a missing one.
                    match pick(&key) {
                        Some(id) => out.push(Change {
                            id,
                            set: l,
                            remove: remove.clone(),
                        }),
                        None => unknown.push(key),
                    }
                }
                out
            };
            let mut changed = Vec::new();
            let mut diffs = store::Changes::new();
            for c in &changes {
                let mut d = tx.data.devices[&c.id].clone();
                let before = (d.labels.clone(), d.channel.clone());
                for k in &c.remove {
                    d.labels.remove(k);
                }
                d.labels.extend(c.set.clone());
                if let Some(ch) = &channel {
                    d.channel = ch.clone();
                }
                if (d.labels.clone(), d.channel.clone()) == before {
                    continue;
                }
                // An import keeps what changed on each (faz-32/03).
                if !rows.is_empty() {
                    let keys: std::collections::BTreeSet<&String> =
                        before.0.keys().chain(d.labels.keys()).collect();
                    let diff: BTreeMap<String, [Option<String>; 2]> = keys
                        .into_iter()
                        .filter(|k| before.0.get(*k) != d.labels.get(*k))
                        .map(|k| {
                            (
                                (*k).clone(),
                                [before.0.get(k).cloned(), d.labels.get(k).cloned()],
                            )
                        })
                        .collect();
                    if !diff.is_empty() {
                        diffs.insert(c.id.clone(), diff);
                    }
                }
                // One `device.bulk` line below names them all (faz-31/04).
                tx.put(d)?;
                changed.push(c.id.clone());
            }
            let s = match (&sel, &list) {
                (Some(sel), _) if sel.is_empty() => "every device".to_string(),
                (Some(sel), _) => sel
                    .iter()
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect::<Vec<_>>()
                    .join(","),
                (None, Some(l)) => format!("{} listed", l.len()),
                (None, None) => format!("{} rows", rows.len()),
            };
            let tail = if unknown.is_empty() {
                String::new()
            } else {
                format!(", {} unknown", unknown.len())
            };
            if diffs.is_empty() {
                tx.event_on(
                    "device.bulk",
                    "",
                    &who,
                    format!("{what} on {} device(s) ({s}{tail})", changed.len()),
                    changed.clone(),
                );
            } else {
                // An import: its changes, in parts of at most a megabyte
                // a line; a device whose labels stayed (only a channel)
                // goes in the first.
                let mut parts = split_changes(diffs, EVENT_LINE_MAX);
                let n = parts.len();
                let first: std::collections::BTreeSet<&String> =
                    parts.iter().flat_map(|p| p.keys()).collect();
                let mut rest: Vec<String> = changed
                    .iter()
                    .filter(|id| !first.contains(id))
                    .cloned()
                    .collect();
                for (i, p) in parts.drain(..).enumerate() {
                    let mut ids: Vec<String> = p.keys().cloned().collect();
                    if i == 0 {
                        ids.append(&mut rest);
                    }
                    let part = if n > 1 {
                        format!(", part {} of {n}", i + 1)
                    } else {
                        String::new()
                    };
                    tx.event_with(
                        "device.bulk",
                        "",
                        &who,
                        format!("{what} on {} device(s) ({s}{tail}{part})", ids.len()),
                        ids,
                        p,
                    );
                }
            }
            Ok::<_, String>((changed, unknown))
        });
        match r {
            Ok((ids, unknown)) => Response::json(
                200,
                &json!({"changed": ids.len(), "devices": ids, "unknown": unknown}),
            ),
            Err(e) => Response::error(500, "store", &e),
        }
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
            self.app
                .group_api(m, &rest, &req, &self.caller)
                .or_else(|| self.app.device_api(m, &rest, &req, &self.caller))
                .unwrap()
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
        // Only those that had it: an unchanged device is not written.
        assert_eq!((s, v["changed"].as_u64()), (200, Some(3)));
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
        // One line per change, not one per device (faz-31/04); the list
        // gives a count, a device's filter finds it.
        assert_eq!(v["events"][1]["device_count"], 3, "{v}");
        assert!(v["events"][1].get("devices").is_none());
        let (_, v) = t.json("GET", "events?kind=device.update", Value::Null);
        assert_eq!(v["events"].as_array().unwrap().len(), 0);
        let (_, v) = t.json("GET", "events?kind=device.bulk&device=d00", Value::Null);
        assert_eq!(v["events"].as_array().unwrap().len(), 2);
        let (_, v) = t.json("GET", "devices/d00/events", Value::Null);
        assert_eq!(
            v["events"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|e| e["kind"] == "device.bulk")
                .count(),
            2
        );
        let (_, v) = t.json("GET", "events?actor=ops&q=CANARY", Value::Null);
        assert_eq!(v["events"].as_array().unwrap().len(), 1, "{v}");
        let r = t.call("GET", "events?format=csv&kind=device.", Value::Null);
        assert_eq!(r.status, 200);
        assert!(r
            .headers
            .iter()
            .any(|(k, v)| k == "Content-Disposition" && v.contains(".csv")));
        let text = String::from_utf8(r.body).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "time,utc,kind,device,actor,message");
        assert_eq!(lines.len(), 1 + 2);
        assert!(lines[1].contains("device.bulk"), "{}", lines[1]);
        // The export names every device.
        assert!(
            lines[2].contains("d00 ") || lines[2].contains(" d00"),
            "{}",
            lines[2]
        );
        // d01 never had the label: nothing logged for it.
        let (_, v) = t.json("GET", "events?format=json&device=d00", Value::Null);
        assert_eq!(v["events"].as_array().unwrap().len(), 2);
        let (_, v) = t.json("GET", "events?format=json&device=d01", Value::Null);
        assert_eq!(v["events"].as_array().unwrap().len(), 0);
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
            devices: Vec::new(),
            changes: Default::default(),
        };
        let text = csv(&[e]);
        assert!(
            text.contains("1765152000,2025-12-08T00:00:00Z,x,,'=cmd,\"a, \"\"b\"\"\nc\""),
            "{text}"
        );
        assert_eq!(utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc(951_782_400), "2000-02-29T00:00:00Z");
    }

    #[test]
    fn listed_devices_and_imported_rows_keep_a_scope_whole() {
        let t = T::new("bulk-rows");
        // Listed ids; one unknown.
        let (s, v) = t.json(
            "POST",
            "devices/bulk",
            json!({"devices": ["d00", "d03", "nope"], "labels": {"line": "a"}}),
        );
        assert_eq!((s, v["changed"].as_u64()), (200, Some(2)), "{v}");
        assert_eq!(v["unknown"], json!(["nope"]));
        // Rows of an import, by id or name, each its own labels.
        let name = t.app.store.read(|d| d.devices["d01"].name.clone());
        let (s, v) = t.json(
            "POST",
            "devices/bulk",
            json!({"rows": [{"device": "d00", "labels": {"line": "b"}},
                            {"device": name, "labels": {"line": "c", "room": "2"}}]}),
        );
        assert_eq!((s, v["changed"].as_u64()), (200, Some(2)), "{v}");
        t.app.store.read(|d| {
            assert_eq!(d.devices["d00"].labels["line"], "b");
            assert_eq!(d.devices["d01"].labels["room"], "2");
            assert_eq!(d.devices["d03"].labels["line"], "a");
        });
        // One way at a time.
        assert_eq!(
            t.call(
                "POST",
                "devices/bulk",
                json!({"selector": {}, "devices": ["d00"], "labels": {"a": "b"}})
            )
            .status,
            400
        );

        // A caller scoped to izmir: only izmir's devices, never `site`.
        let mut ida = t.caller.clone();
        ida.scope = crate::scope::parse_text("site=izmir").unwrap();
        ida.role = crate::users::Role::Operator;
        let call = |body: Value| {
            let r = t.app.bulk_labels(
                &Request {
                    method: "POST".into(),
                    path: "/api/v1/devices/bulk".into(),
                    body: body.to_string().into_bytes(),
                    ..Default::default()
                },
                &ida,
            );
            (
                r.status,
                serde_json::from_slice::<Value>(&r.body).unwrap_or(Value::Null),
            )
        };
        let izmir: Vec<String> = t.app.store.read(|d| {
            d.devices
                .values()
                .filter(|x| x.labels.get("site").map(String::as_str) == Some("izmir"))
                .map(|x| x.id.clone())
                .collect()
        });
        let bursa: String = t.app.store.read(|d| {
            d.devices
                .values()
                .find(|x| x.labels.get("site").map(String::as_str) == Some("bursa"))
                .unwrap()
                .id
                .clone()
        });
        let (s, v) = call(json!({"devices": [izmir[0], bursa], "labels": {"line": "z"}}));
        assert_eq!((s, v["changed"].as_u64()), (200, Some(1)), "{v}");
        assert_eq!(v["unknown"], json!([bursa]));
        assert_ne!(
            t.app
                .store
                .read(|d| d.devices[&bursa].labels.get("line").cloned()),
            Some("z".into())
        );
        for body in [
            json!({"devices": [izmir[0]], "labels": {"site": "bursa"}}),
            json!({"devices": [izmir[0]], "remove_labels": ["site"]}),
            json!({"rows": [{"device": izmir[0], "labels": {"site": "ankara"}}]}),
        ] {
            assert_eq!(call(body).0, 403);
        }
        assert!(t
            .app
            .store
            .read(|d| izmir.iter().all(|i| d.devices[i].labels["site"] == "izmir")));
        // Through the gate: a selector must hold the scope; a list need not.
        let tok = {
            let (mut tk, secret) = crate::api::new_token("ida", crate::users::Role::Operator);
            tk.scope = ida.scope.clone();
            t.app.store.update(|tx| tx.put(tk)).unwrap();
            secret
        };
        let http = |body: Value| {
            t.app
                .handle(&Request {
                    method: "POST".into(),
                    path: "/api/v1/devices/bulk".into(),
                    headers: vec![("authorization".into(), format!("Bearer {tok}"))],
                    body: body.to_string().into_bytes(),
                    ..Default::default()
                })
                .status
        };
        assert_eq!(http(json!({"selector": {}, "labels": {"x": "1"}})), 403);
        assert_eq!(
            http(json!({"devices": [izmir[1]], "labels": {"x": "1"}})),
            200
        );
    }
}
