//! Devices: enrollment, signed heartbeats, online state, and the operator
//! endpoints for devices and enrollment tokens (docs/FLEET.md).

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{json, Value};

use crate::api::{App, Caller};
use crate::http::{Request, Response};
use crate::store::{self, Device, EnrollToken, Live};

/// A request's time may differ from the server's by this much.
pub const CLOCK_WINDOW: u64 = 300;
/// The longest a device's `wait` request is held (below common reverse
/// proxy read timeouts of 60 s).
pub const WAIT_MAX: u64 = 25;
/// A device is offline after this many missed heartbeats ...
pub const MISSED_BEATS: u64 = 3;
/// ... counted with at least this interval.
pub const MIN_EVERY: u64 = 2;
/// Seconds between history samples, and how many are kept (24 h).
pub const SAMPLE_EVERY: u64 = 30;
/// Most label values a history sample counts apart (faz-30/01); the
/// smaller ones beyond it are summed as [`OTHER`].
pub const GROUPS: usize = 64;
pub const OTHER: &str = "(other)";

/// `value` as the [`Arc`](std::sync::Arc) the sample before used for it,
/// or a new one.
pub fn shared(value: &str, prev: &[store::GroupCount]) -> std::sync::Arc<str> {
    match prev.binary_search_by(|g| (*g.value).cmp(value)) {
        Ok(i) => prev[i].value.clone(),
        Err(_) => value.into(),
    }
}

/// Counts per label value from `(value, online, problem)` of each active
/// device that has the label: by value, the [`GROUPS`] - 1 largest apart
/// and the rest summed as [`OTHER`] when there are more.
pub fn group_counts<'a>(
    devices: impl Iterator<Item = (&'a str, bool, bool)>,
    prev: &[store::GroupCount],
) -> Vec<store::GroupCount> {
    let mut by: BTreeMap<&str, [u32; 3]> = BTreeMap::new();
    for (v, online, problem) in devices {
        let c = by.entry(v).or_default();
        c[0] += 1;
        c[1] += u32::from(online);
        c[2] += u32::from(problem);
    }
    let mut all: Vec<(&str, [u32; 3])> = by.into_iter().collect();
    if all.len() > GROUPS {
        all.sort_by(|a, b| b.1[0].cmp(&a.1[0]).then_with(|| a.0.cmp(b.0)));
        let rest = all.split_off(GROUPS - 1);
        let mut other = [0u32; 3];
        for (_, c) in rest {
            for k in 0..3 {
                other[k] += c[k];
            }
        }
        all.push((OTHER, other));
        all.sort_by(|a, b| a.0.cmp(b.0));
    }
    all.into_iter()
        .map(|(v, c)| store::GroupCount {
            value: shared(v, prev),
            devices: c[0],
            online: c[1],
            problems: c[2],
        })
        .collect()
}
pub const SAMPLES: usize = 2880;
/// The device record is written at most this often for heartbeats alone
/// (a version, plugin problem or coming back online writes at once); at
/// 10 000 devices one file every 30 ms (faz-21/04).
const WRITE_EVERY: u64 = 300;

pub const H_DEVICE: &str = "x-edgeslot-device";
pub const H_TIME: &str = "x-edgeslot-time";
pub const H_SIGNATURE: &str = "x-edgeslot-signature";
pub const H_NONCE: &str = "x-edgeslot-nonce";

fn bad(code: &str, msg: &str) -> Response {
    Response::error(400, code, msg)
}

fn parse_body(req: &Request) -> Result<Value, Response> {
    match serde_json::from_slice::<Value>(&req.body) {
        Ok(v) if v.is_object() => Ok(v),
        Ok(_) => Err(bad("bad_json", "a JSON object expected")),
        Err(e) => Err(bad("bad_json", &e.to_string())),
    }
}

/// A label key or value: 1–63 of `a-z A-Z 0-9 . _ - /`.
pub fn valid_label(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 63
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-' | b'/'))
}

fn valid_name(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 64 && !s.chars().any(char::is_control)
}

pub(crate) fn labels(v: &Value) -> Result<BTreeMap<String, String>, Response> {
    let mut out = BTreeMap::new();
    let Some(m) = v.as_object() else {
        return if v.is_null() {
            Ok(out)
        } else {
            Err(bad("bad_labels", "labels: an object of strings"))
        };
    };
    for (k, v) in m {
        let v = v.as_str().unwrap_or("");
        if !valid_label(k) || !valid_label(v) {
            return Err(bad(
                "bad_labels",
                &format!("label {k}={v}: 1-63 of a-z A-Z 0-9 . _ - /"),
            ));
        }
        out.insert(k.clone(), v.to_string());
    }
    Ok(out)
}

/// A device's id: `d` and the first 12 hex digits of its key's SHA-256.
pub fn device_id(public_hex: &str) -> String {
    let d = edgeslotd::sha256::digest(public_hex.as_bytes());
    format!("d{}", &edgeslotd::sha256::hex(&d)[..12])
}

/// `95 s`, `12 min`, `3 h`, `2 d`.
pub fn span(s: u64) -> String {
    match s {
        0..=119 => format!("{s} s"),
        120..=7199 => format!("{} min", s / 60),
        7200..=172_799 => format!("{} h", s / 3600),
        _ => format!("{} d", s / 86400),
    }
}

fn offline_after(every: u64) -> u64 {
    MISSED_BEATS * every.max(MIN_EVERY)
}

/// Plugins of a heartbeat that failed or are restarting after a crash
/// (edgeslotd's `failed` and `backoff`; `done` and `stopped` are normal).
pub(crate) fn problems(status: &Value) -> Vec<String> {
    status["plugins"]
        .as_array()
        .map(|ps| {
            ps.iter()
                .filter(|p| matches!(p["state"].as_str(), Some("failed" | "backoff")))
                .filter_map(|p| p["name"].as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

/// A device as the list shows it (plain fields: copied under the store's
/// lock with few allocations, serialized after it).
#[derive(Serialize)]
pub struct Row {
    id: String,
    name: String,
    arch: String,
    version: String,
    /// The agent's version (faz-23/01), empty from older agents.
    agent: String,
    labels: BTreeMap<String, String>,
    channel: String,
    pins: BTreeMap<String, String>,
    enrolled: u64,
    last_seen: u64,
    every: u64,
    online: bool,
    revoked: bool,
    problems: Vec<String>,
    plugins: usize,
    uptime: Option<u64>,
    mem_kb: Option<u64>,
    mem_trend: Vec<u32>,
}

/// Packages that are the device's runtime and agent, not plugins: their
/// slots are under `--runtime-root` and the heartbeat reports them under
/// `runtime` (faz-23/02).
pub const RUNTIME_PACKAGES: [&str; 2] = ["edgeslotd", "edgeslot"];

/// The version of `package` a heartbeat shows on the device, its state and
/// restarts: a plugin from `plugins`, the runtime or the agent from
/// `runtime`: `trial` until the device kept that version (its own update
/// check, `update` `ok` for it), then `running`.
pub(crate) fn installed(status: &Value, package: &str) -> Option<(String, String, u64)> {
    if RUNTIME_PACKAGES.contains(&package) {
        let r = &status["runtime"][package];
        let v = r["version"].as_str()?;
        let kept = r["update"] == "ok" && r["tried"] == v;
        let state = if kept { "running" } else { "trial" };
        return Some((v.to_string(), state.into(), 0));
    }
    status["plugins"].as_array()?.iter().find_map(|p| {
        (p["name"].as_str()? == package).then(|| {
            (
                p["version"].as_str().unwrap_or("").to_string(),
                p["state"].as_str().unwrap_or("unknown").to_string(),
                p["restarts"].as_u64().unwrap_or(0),
            )
        })
    })
}

/// A heartbeat's `runtime` as the server keeps it: the two known slots,
/// short strings only.
fn clean_runtime(v: &Value) -> Option<Value> {
    let text = |x: &Value, n: usize| match x.as_str() {
        Some(s) => json!(s.chars().take(n).collect::<String>()),
        None => Value::Null,
    };
    let mut out = serde_json::Map::new();
    for name in RUNTIME_PACKAGES {
        let e = &v[name];
        if e.is_object() {
            out.insert(
                name.into(),
                json!({"version": text(&e["version"], 64), "update": text(&e["update"], 32),
                       "tried": text(&e["tried"], 64), "reason": text(&e["reason"], 200)}),
            );
        }
    }
    (!out.is_empty()).then(|| out.into())
}

/// A heartbeat's `preview` as the server keeps it: at most 32 plugins with
/// safe names, 16 values each (numbers, booleans, strings up to 64
/// characters) and the time the plugin wrote them. `None`: nothing to keep.
pub(crate) fn clean_preview(v: &Value) -> Option<Value> {
    let ok_key = |k: &str| {
        (1..=64).contains(&k.len())
            && k.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
    };
    let mut out = serde_json::Map::new();
    for (plugin, p) in v.as_object()?.iter().take(32) {
        if !ok_key(plugin) {
            continue;
        }
        let mut values = serde_json::Map::new();
        for (k, x) in p["values"].as_object().into_iter().flatten().take(16) {
            let x = match x {
                Value::Number(_) | Value::Bool(_) => x.clone(),
                Value::String(t) => json!(t.chars().take(64).collect::<String>()),
                _ => continue,
            };
            if ok_key(k) {
                values.insert(k.clone(), x);
            }
        }
        out.insert(
            plugin.clone(),
            json!({"values": values, "time": p["time"].as_u64().unwrap_or(0)}),
        );
    }
    (!out.is_empty()).then_some(Value::Object(out))
}

/// Whether a plugin of this heartbeat is failing (without collecting names).
pub(crate) fn has_problem(status: &Value) -> bool {
    status["plugins"].as_array().is_some_and(|ps| {
        ps.iter()
            .any(|p| matches!(p["state"].as_str(), Some("failed" | "backoff")))
    })
}

/// Counts `key` without allocating when it is there already.
fn count(m: &mut BTreeMap<String, u64>, key: &str) {
    match m.get_mut(key) {
        Some(n) => *n += 1,
        None => {
            m.insert(key.to_string(), 1);
        }
    }
}

impl App {
    pub(crate) fn is_online(&self, d: &Device, live: Option<&Live>, now: u64) -> bool {
        !d.revoked
            && live.is_some_and(|l| {
                l.online && now.saturating_sub(l.last_seen) <= offline_after(d.every)
            })
    }

    /// A device as the operator API shows it.
    pub fn device_view(&self, d: &Device, live: Option<&Live>, full: bool) -> Value {
        let now = self.now();
        let mut row = self.device_row(d, live, now);
        row.mem_trend = self.metrics.trend(&d.id, now);
        let mut v = serde_json::to_value(row).unwrap_or(Value::Null);
        if full {
            v["preview"] = d.status.get("preview").cloned().unwrap_or(json!({}));
            // Keys with field data history (`GET .../preview`).
            v["preview_history"] = json!(self.metrics.preview_keys(&d.id));
            v["status"] = d.status.clone();
            v["public_key"] = json!(d.public_key);
            v["enroll_token"] = json!(d.enroll_token);
        }
        v
    }

    /// A device's list row without its memory trend (that comes from
    /// [`crate::metrics::Metrics`], outside the store's lock).
    fn device_row(&self, d: &Device, live: Option<&Live>, now: u64) -> Row {
        Row {
            id: d.id.clone(),
            name: d.name.clone(),
            arch: d.arch.clone(),
            version: d.version.clone(),
            agent: d.status["agent"].as_str().unwrap_or("").to_string(),
            labels: d.labels.clone(),
            channel: d.channel.clone(),
            pins: d.pins.clone(),
            enrolled: d.enrolled,
            last_seen: live.map_or(d.last_seen, |l| l.last_seen.max(d.last_seen)),
            every: d.every,
            online: self.is_online(d, live, now),
            revoked: d.revoked,
            problems: problems(&d.status),
            plugins: d.status["plugins"].as_array().map_or(0, Vec::len),
            uptime: d.status["uptime"].as_u64(),
            mem_kb: d.status["mem_kb"].as_u64(),
            mem_trend: Vec::new(),
        }
    }

    /// `POST /api/v1/enroll` (no operator token: the enrollment token is
    /// the credential).
    pub fn enroll(&self, req: &Request) -> Response {
        let body = match parse_body(req) {
            Ok(b) => b,
            Err(r) => return r,
        };
        let secret = body["token"].as_str().unwrap_or("");
        let public = body["public_key"]
            .as_str()
            .unwrap_or("")
            .to_ascii_lowercase();
        let name = body["name"].as_str().unwrap_or("").trim().to_string();
        if public.len() != 64 || !public.bytes().all(|c| c.is_ascii_hexdigit()) {
            return bad("bad_key", "public_key: 64 hex digits");
        }
        if !valid_name(&name) {
            return bad("bad_name", "name: 1-64 characters");
        }
        let digest = crate::api::token_digest(secret);
        let now = self.now();
        let id = device_id(&public);
        let r = self.store.update(|tx| {
            let Some(mut t) = tx
                .data
                .enroll
                .values()
                .find(|t| t.sha256 == digest)
                .cloned()
            else {
                return Err(Response::error(
                    401,
                    "enroll_token",
                    "enrollment token not valid",
                ));
            };
            if let Some(d) = tx.data.devices.get(&id).cloned() {
                // The same key enrolling again (a reinstall): same device.
                if d.revoked {
                    return Err(Response::error(403, "revoked", "device revoked"));
                }
                return Ok((d.id, d.channel, false));
            }
            if (t.expires != 0 && now > t.expires) || t.uses_left == Some(0) {
                return Err(Response::error(
                    401,
                    "enroll_token",
                    "enrollment token not valid",
                ));
            }
            t.used += 1;
            t.uses_left = t.uses_left.map(|n| n - 1);
            let d = Device {
                id: id.clone(),
                name: name.clone(),
                public_key: public.clone(),
                arch: body["arch"]
                    .as_str()
                    .unwrap_or("")
                    .chars()
                    .take(32)
                    .collect(),
                version: body["version"]
                    .as_str()
                    .unwrap_or("")
                    .chars()
                    .take(64)
                    .collect(),
                labels: t.labels.clone(),
                enrolled: now,
                enroll_token: t.id.clone(),
                revoked: false,
                last_seen: now,
                every: 0,
                channel: "stable".into(),
                pins: BTreeMap::new(),
                status: Value::Null,
                fills: BTreeMap::new(),
            };
            let tid = t.id.clone();
            tx.put(t).map_err(|e| Response::error(500, "store", &e))?;
            tx.put(d).map_err(|e| Response::error(500, "store", &e))?;
            tx.event(
                "device.enroll",
                &id,
                "",
                format!("{name} enrolled with {tid}"),
            );
            Ok((id.clone(), "stable".to_string(), true))
        });
        match r {
            Ok((id, channel, new)) => Response::json(
                if new { 201 } else { 200 },
                &json!({"device": id, "channel": channel,
                        "server_key": self.key.as_ref().map(|k| k.public_hex())}),
            ),
            Err(r) => r,
        }
    }

    /// Checks a device request's signature headers; returns the device.
    pub fn device_auth(&self, req: &Request, id: &str) -> Result<Device, Response> {
        let deny = |msg: &str| Err(Response::error(401, "signature", msg));
        if req.header(H_DEVICE) != Some(id) {
            return deny("X-Edgeslot-Device does not name this device");
        }
        let Some(time) = req.header(H_TIME).and_then(|t| t.parse::<u64>().ok()) else {
            return deny("X-Edgeslot-Time missing");
        };
        let now = self.now();
        if time.abs_diff(now) > CLOCK_WINDOW {
            return Err(Response::error(
                401,
                "clock",
                &format!(
                    "request time {time} is more than {CLOCK_WINDOW} s from the server's {now}"
                ),
            ));
        }
        let sig = req.header(H_SIGNATURE).unwrap_or("").to_ascii_lowercase();
        let nonce = req.header(H_NONCE).unwrap_or("");
        if !(8..=64).contains(&nonce.len()) || !nonce.bytes().all(|c| c.is_ascii_alphanumeric()) {
            return deny("X-Edgeslot-Nonce: 8-64 letters and digits");
        }
        let Some(d) = self.store.read(|data| data.devices.get(id).cloned()) else {
            return Err(Response::error(
                404,
                "unknown_device",
                "no such device: enroll again",
            ));
        };
        if !edgeslotd::sign::verify_request(
            &d.public_key,
            &sig,
            &req.method,
            &req.path,
            time,
            nonce,
            &req.body,
        ) {
            return deny("bad signature");
        }
        if d.revoked {
            return Err(Response::error(403, "revoked", "device revoked"));
        }
        let fresh = self.store.update(|tx| {
            // Pruning walks every nonce of the last 10 minutes (hundreds of
            // thousands at 10 000 devices): once a second is enough.
            if tx.data.seen_pruned != now {
                tx.data.seen_pruned = now;
                tx.data
                    .seen
                    .retain(|_, t| now.saturating_sub(*t) <= 2 * CLOCK_WINDOW);
            }
            tx.data.seen.insert(format!("{id} {nonce}"), now).is_none()
        });
        if !fresh {
            return Err(Response::error(409, "replay", "request already seen"));
        }
        Ok(d)
    }

    /// `POST /api/v1/devices/<id>/heartbeat`, signed by the device.
    pub fn heartbeat(&self, req: &Request, id: &str) -> Response {
        let d = match self.device_auth(req, id) {
            Ok(d) => d,
            Err(r) => return r,
        };
        let body = match parse_body(req) {
            Ok(b) => b,
            Err(r) => return r,
        };
        let now = self.now();
        let r = self.store.update(|tx| {
            let mut d = tx.data.devices.get(id).cloned().unwrap_or(d);
            let before = problems(&d.status);
            let live = tx.data.live.get(id).cloned().unwrap_or_default();
            let was_online =
                live.online && now.saturating_sub(live.last_seen) <= offline_after(d.every);
            if !was_online {
                let gap = now.saturating_sub(d.last_seen.max(live.last_seen));
                tx.event(
                    "device.online",
                    id,
                    "",
                    if d.status.is_null() {
                        format!("{} sent its first heartbeat", d.name)
                    } else {
                        format!("{} is back online after {}", d.name, span(gap))
                    },
                );
            }
            let version = body["version"].as_str().unwrap_or(&d.version).to_string();
            let changed = version != d.version;
            if changed {
                tx.event(
                    "device.version",
                    id,
                    "",
                    format!("{} → {version}", d.version),
                );
            }
            d.version = version;
            if let Some(a) = body["arch"].as_str() {
                d.arch = a.chars().take(32).collect();
            }
            d.every = body["every"].as_u64().unwrap_or(d.every).min(86400);
            d.status = body.clone();
            if let Some(o) = d.status.as_object_mut() {
                match clean_preview(&body["preview"]) {
                    Some(p) => o.insert("preview".into(), p),
                    None => o.remove("preview"),
                };
                match clean_runtime(&body["runtime"]) {
                    Some(r) => o.insert("runtime".into(), r),
                    None => o.remove("runtime"),
                };
                match body["agent"].as_str() {
                    Some(a) => o.insert(
                        "agent".into(),
                        json!(a.chars().take(64).collect::<String>()),
                    ),
                    None => o.remove("agent"),
                };
            }
            let after = problems(&d.status);
            for p in after.iter().filter(|p| !before.contains(p)) {
                tx.event("plugin.problem", id, "", format!("{p} is not running"));
            }
            for p in before.iter().filter(|p| !after.contains(p)) {
                tx.event("plugin.recovered", id, "", format!("{p} is running again"));
            }
            let write = changed
                || !was_online
                || before != after
                || now.saturating_sub(live.written) >= WRITE_EVERY;
            d.last_seen = now;
            let open = crate::windows::allowed(&tx.data, &d, now);
            let (configs, refills, filled) = self.configs_for(&tx.data, &mut d, open);
            for m in &refills {
                tx.event("config.refill", id, "", m.clone());
            }
            // A device's fill counts must survive a restart: its
            // revisions never go down.
            let write = write || filled;
            let answer = json!({
                "device": d.id,
                "channel": d.channel,
                "pins": d.pins,
                "labels": d.labels,
                "time": now,
                "server_key": self.key.as_ref().map(|k| k.public_hex()),
                "configs": configs,
                "logs": self.logs.requests(id, now),
                "actions": crate::actions::for_heartbeat(&tx.data, id, now),
            });
            crate::actions::mark_sent(tx, id, now);
            let written = if write {
                tx.put(d).map_err(|e| Response::error(500, "store", &e))?;
                now
            } else {
                tx.data.devices.insert(id.to_string(), d);
                live.written
            };
            tx.data.live.insert(
                id.to_string(),
                Live {
                    last_seen: now,
                    online: true,
                    written,
                },
            );
            Ok(answer)
        });
        if r.is_ok() {
            self.metrics.record(id, now, &body);
            if let Some(p) = clean_preview(&body["preview"]) {
                self.metrics.record_preview(id, now, &p);
            }
        }
        match r {
            Ok(v) => Response::json(200, &v),
            Err(r) => r,
        }
    }

    /// `POST /api/v1/devices/<id>/wait` (signed, `{"timeout"?}` seconds,
    /// at most [`WAIT_MAX`]): answers `{"wake":true}` as soon as the
    /// device has something to come for (a queued action, a log watch, a
    /// changed record or configuration), else `{"wake":false}` at the
    /// timeout. The connection waits without a worker thread.
    pub fn wait(&self, req: &Request, id: &str) -> Response {
        // Before looking for work: a wake from here on answers at once.
        let generation = self.parker.generation(id);
        if let Err(r) = self.device_auth(req, id) {
            return r;
        }
        let b: Value = serde_json::from_slice(&req.body).unwrap_or_default();
        let secs = b["timeout"].as_u64().unwrap_or(WAIT_MAX).clamp(1, WAIT_MAX);
        let now = self.now();
        let queued = self.store.read(|d| {
            d.actions
                .values()
                .any(|a| a.device == id && a.state == "queued")
        });
        let woken = Response::json(200, &json!({"wake": true}));
        if queued || !self.logs.requests(id, now).is_empty() {
            return woken;
        }
        let mut r = Response::json(200, &json!({"wake": false}));
        r.park = Some(Box::new(crate::http::Park {
            parker: self.parker.clone(),
            key: id.to_string(),
            generation,
            deadline: std::time::Instant::now() + std::time::Duration::from_secs(secs),
            woken: Box::new(woken),
        }));
        r
    }

    /// Marks devices offline whose heartbeats stopped; the server calls it
    /// every second or two.
    pub fn tick(&self) {
        let now = self.now();
        self.store.update(|tx| {
            let gone: Vec<(String, u64)> = tx
                .data
                .live
                .iter()
                .filter(|(_, l)| l.online)
                .filter_map(|(id, l)| {
                    let d = tx.data.devices.get(id)?;
                    (now.saturating_sub(l.last_seen) > offline_after(d.every))
                        .then(|| (id.clone(), l.last_seen))
                })
                .collect();
            let by = self.history_by.get();
            for (id, seen) in gone {
                if let Some(l) = tx.data.live.get_mut(&id) {
                    l.online = false;
                }
                let value = by
                    .and_then(|k| tx.data.devices.get(&id)?.labels.get(k))
                    .map(|v| crate::daily::group_of(&tx.data, v).to_string());
                crate::daily::add_outage(&mut tx.data.daily, now, value.as_deref());
                if let Some(d) = tx.data.dev_days.get_mut(&id) {
                    crate::devdays::add_outage(d, now);
                }
                if let Some(mut d) = tx.data.devices.get(&id).cloned() {
                    let name = d.name.clone();
                    d.last_seen = d.last_seen.max(seen);
                    let _ = tx.put(d);
                    tx.event(
                        "device.offline",
                        &id,
                        "",
                        format!(
                            "{name} went offline (no heartbeat for {})",
                            span(now - seen)
                        ),
                    );
                }
            }
        });
        self.sample(now);
        self.reports_tick();
        self.rollouts_tick();
        self.configs_tick();
        self.alerts_tick();
    }

    /// Records a history sample when one is due.
    pub(crate) fn sample(&self, now: u64) {
        let due = self.store.read(|d| {
            d.history
                .back()
                .map_or(true, |s| now.saturating_sub(s.time) >= SAMPLE_EVERY)
        });
        if !due {
            return;
        }
        let s = self.summary();
        let groups = match self.history_by.get() {
            Some(key) => self.store.read(|d| {
                let prev = d.history.back().map_or(&[][..], |s| s.groups.as_slice());
                group_counts(
                    d.devices.values().filter(|x| !x.revoked).filter_map(|x| {
                        let v = x.labels.get(key)?;
                        let online = self.is_online(x, d.live.get(&x.id), now);
                        Some((v.as_str(), online, has_problem(&x.status)))
                    }),
                    prev,
                )
            }),
            None => Vec::new(),
        };
        let sample = store::Sample {
            time: now,
            devices: s["devices"].as_u64().unwrap_or(0),
            online: s["online"].as_u64().unwrap_or(0),
            problems: s["problem_devices"].as_u64().unwrap_or(0),
            groups,
        };
        self.store.update(|tx| {
            let step = tx
                .data
                .history
                .back()
                .map_or(SAMPLE_EVERY, |p| now.saturating_sub(p.time));
            crate::daily::add_sample(&mut tx.data.daily, &sample, step);
            // Each device's own day (faz-33/03), for the sites' reports.
            if self.history_by.get().is_some() {
                let data = &mut *tx.data;
                for x in data.devices.values().filter(|x| !x.revoked) {
                    let online = self.is_online(x, data.live.get(&x.id), now);
                    match data.dev_days.get_mut(&x.id) {
                        Some(d) => crate::devdays::add(d, now, step, online),
                        None => {
                            let mut d = crate::devdays::DevDays::default();
                            crate::devdays::add(&mut d, now, step, online);
                            data.dev_days.insert(x.id.clone(), Box::new(d));
                        }
                    }
                }
                let devices = &data.devices;
                data.dev_days.retain(|id, _| devices.contains_key(id));
            }
            tx.data.history.push_back(sample);
            while tx.data.history.len() > SAMPLES {
                tx.data.history.pop_front();
            }
        });
    }

    /// `GET /api/v1/history[?since=&group=]`: the dashboard samples, or
    /// with `group` one value's counts of the `--history-by` label
    /// (faz-30/01; samples from before it was counted left out).
    pub(crate) fn history_in(&self, req: &Request, group: Option<&str>) -> Response {
        let since = req
            .query("since")
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        let by = self.history_by.get();
        if group.is_some() && by.is_none() {
            return Response::error(
                400,
                "no_groups",
                "the server was started without --history-by",
            );
        }
        let h: Vec<Value> = self.store.read(|d| {
            let recent = d.history.iter().filter(|s| s.time >= since);
            match group {
                None => recent
                    .map(|s| serde_json::to_value(s).unwrap_or(Value::Null))
                    .collect(),
                Some(g) => recent
                    .filter(|s| !s.groups.is_empty())
                    .map(|s| {
                        let c = s.groups.iter().find(|x| &*x.value == g);
                        json!({"time": s.time,
                               "devices": c.map_or(0, |c| c.devices),
                               "online": c.map_or(0, |c| c.online),
                               "problems": c.map_or(0, |c| c.problems)})
                    })
                    .collect(),
            }
        });
        let mut v = json!({ "every": SAMPLE_EVERY, "samples": h });
        if let Some(g) = group {
            v["by"] = json!(by);
            v["group"] = json!(g);
        }
        Response::json(200, &v)
    }

    /// `GET /api/v1/devices`: filtered, sorted and paged on the server, so
    /// a panel with 10 000 devices fetches one page (faz-22/03).
    ///
    /// - `q`: name or id contains it; `key=value` matches a label
    ///   (case-insensitive)
    /// - `selector`: `k=v,k2=v2`, every label exactly (`*`: all devices)
    /// - `label`: `k=v`, one label exactly
    /// - `state`: `online`, `offline`, `revoked`, `problem` (a failing
    ///   plugin), `healthy` (online, no failing plugin), `degraded` (online
    ///   with a failing plugin), `attention` (degraded or offline), `active`
    ///   (not revoked); none: every device
    /// - `sort`: `status` (degraded, offline, healthy, revoked, then name)
    ///   or `name`; none: by id
    /// - `offset`, `limit`: the page; `total` counts every match
    /// - `counts=1`: also the number of devices per panel state for the
    ///   same `q`/`selector`/`label`, before `state`
    fn list(&self, req: &Request) -> Response {
        self.list_in(req, &Default::default())
    }

    /// [`Self::list`] of the devices in `scope` (faz-29/03).
    pub(crate) fn list_in(&self, req: &Request, scope: &crate::scope::Scope) -> Response {
        let q = req.query("q").unwrap_or("").trim().to_ascii_lowercase();
        let q_label = q
            .split_once('=')
            .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()));
        let state = req.query("state").unwrap_or("");
        let label = req.query("label").and_then(|l| l.split_once('='));
        let selector: Option<Vec<(String, String)>> = req.query("selector").map(|s| {
            s.split(',')
                .filter_map(|kv| kv.split_once('='))
                .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
                .collect()
        });
        let runtime = req.query("runtime");
        let agent = req.query("agent");
        let sort = req.query("sort").unwrap_or("");
        let want_counts = req.query("counts") == Some("1");
        let offset = req
            .query("offset")
            .and_then(|n| n.parse().ok())
            .unwrap_or(0);
        let limit = req
            .query("limit")
            .and_then(|n| n.parse().ok())
            .unwrap_or(usize::MAX);
        let now = self.now();
        // Filters on the records and sorts references; rows only for the
        // page: the lock is held for milliseconds even with 10 000 devices.
        let (total, counts, mut list) = self.store.read(|d| {
            let mut counts = [0usize; 4]; // healthy, degraded, offline, revoked
            let mut keep: Vec<(u8, &Device)> = Vec::new();
            for dev in d.devices.values() {
                let matches = crate::scope::covers(scope, &dev.labels)
                    && (match &q_label {
                        _ if q.is_empty() => true,
                        Some((k, v)) => dev
                            .labels
                            .iter()
                            .any(|(a, b)| a.eq_ignore_ascii_case(k) && b.eq_ignore_ascii_case(v)),
                        None => dev.name.to_ascii_lowercase().contains(&q) || dev.id.contains(&q),
                    })
                    && label.map_or(true, |(k, v)| {
                        dev.labels.get(k).map(String::as_str) == Some(v)
                    })
                    && selector.as_ref().map_or(true, |sel| {
                        sel.iter()
                            .all(|(k, v)| dev.labels.get(k).map(String::as_str) == Some(v.as_str()))
                    })
                    && runtime.map_or(true, |v| dev.version == v)
                    && agent.map_or(true, |v| dev.status["agent"].as_str().unwrap_or("") == v);
                if !matches {
                    continue;
                }
                let online = self.is_online(dev, d.live.get(&dev.id), now);
                let problem = has_problem(&dev.status);
                // Panel order: degraded, offline, healthy, revoked.
                let rank = match (dev.revoked, online, problem) {
                    (true, ..) => 3,
                    (_, false, _) => 1,
                    (_, true, true) => 0,
                    (_, true, false) => 2,
                };
                counts[[1, 2, 0, 3][rank as usize]] += 1;
                let shown = match state {
                    "online" => online,
                    "offline" => !dev.revoked && !online,
                    "revoked" => dev.revoked,
                    "problem" => problem,
                    "healthy" => online && !problem,
                    "degraded" => online && problem,
                    "attention" => !dev.revoked && (!online || problem),
                    "active" => !dev.revoked,
                    _ => true,
                };
                if shown {
                    keep.push((rank, dev));
                }
            }
            match sort {
                "status" => {
                    keep.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name)))
                }
                "name" => keep.sort_by(|a, b| a.1.name.cmp(&b.1.name)),
                _ => {}
            }
            let rows: Vec<Row> = keep
                .iter()
                .skip(offset)
                .take(limit)
                .map(|(_, dev)| self.device_row(dev, d.live.get(&dev.id), now))
                .collect();
            (keep.len(), counts, rows)
        });
        for r in &mut list {
            r.mem_trend = self.metrics.trend(&r.id, now);
        }
        #[derive(Serialize)]
        struct Counts {
            active: usize,
            healthy: usize,
            degraded: usize,
            offline: usize,
            revoked: usize,
        }
        #[derive(Serialize)]
        struct List {
            devices: Vec<Row>,
            total: usize,
            #[serde(skip_serializing_if = "Option::is_none")]
            counts: Option<Counts>,
        }
        let [healthy, degraded, offline, revoked] = counts;
        let mut body = serde_json::to_vec(&List {
            devices: list,
            total,
            counts: want_counts.then_some(Counts {
                active: healthy + degraded + offline,
                healthy,
                degraded,
                offline,
                revoked,
            }),
        })
        .unwrap_or_default();
        body.push(b'\n');
        Response::new(200, "application/json", body)
    }

    /// Counts for the panel's dashboard.
    pub fn summary(&self) -> Value {
        self.summary_in(&Default::default())
    }

    /// [`Self::summary`] of the devices in `scope` (faz-29/03): rollouts,
    /// configurations and proposals whose selector holds it, alerts about
    /// its devices; no enrollment tokens.
    pub fn summary_in(&self, scope: &crate::scope::Scope) -> Value {
        use crate::scope::covers;
        let now = self.now();
        self.store.read(|d| {
            let dev_in = |id: &str| d.devices.get(id).is_some_and(|x| covers(scope, &x.labels));
            let mut total = 0;
            let (mut online, mut revoked, mut problem_devices) = (0, 0, 0);
            let (mut degraded, mut plugins_online) = (0, 0);
            let mut labels: BTreeMap<(&str, &str), u64> = BTreeMap::new();
            let mut versions: BTreeMap<String, u64> = BTreeMap::new();
            let mut agents: BTreeMap<String, u64> = BTreeMap::new();
            let mut arches: BTreeMap<String, u64> = BTreeMap::new();
            let mut plugins = 0;
            for dev in d.devices.values() {
                if !covers(scope, &dev.labels) {
                    continue;
                }
                total += 1;
                if dev.revoked {
                    revoked += 1;
                    continue;
                }
                let is_online = self.is_online(dev, d.live.get(&dev.id), now);
                let problem = has_problem(&dev.status);
                let n = dev.status["plugins"].as_array().map_or(0, Vec::len);
                if is_online {
                    online += 1;
                    plugins_online += n;
                    degraded += usize::from(problem);
                }
                problem_devices += usize::from(problem);
                plugins += n;
                for (k, v) in &dev.labels {
                    *labels.entry((k.as_str(), v.as_str())).or_default() += 1;
                }
                count(&mut versions, &dev.version);
                count(&mut agents, dev.status["agent"].as_str().unwrap_or(""));
                count(&mut arches, &dev.arch);
            }
            let active = total - revoked;
            // The most used labels, for selector hints.
            let mut top: Vec<((&str, &str), u64)> = labels.into_iter().collect();
            top.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            let top_labels: Vec<Value> = top
                .iter()
                .take(10)
                .map(|((k, v), n)| json!({"key": k, "value": v, "devices": n}))
                .collect();
            let since = now.saturating_sub(86_400);
            let rollouts = d
                .rollouts
                .values()
                .filter(|r| r.created >= since && covers(scope, &r.selector));
            let configs = || d.configs.values().filter(|c| covers(scope, &c.selector));
            // Alerts about a device or a `<config>:<device>`; others (a
            // rollout's) only for the whole fleet.
            let alert_in = |a: &&crate::alerts::Alert| {
                scope.is_empty() || (!a.device.is_empty() && dev_in(&a.device))
            };
            let last_24h = json!({
                "rollouts": rollouts.clone().count(),
                "completed": rollouts.clone().filter(|r| r.state == crate::rollouts::State::Done).count(),
                "rolled_back": d.rollouts.values()
                    .filter(|r| r.updated >= since && r.state == crate::rollouts::State::RolledBack
                        && covers(scope, &r.selector))
                    .count(),
                "config_changes": configs()
                    .flat_map(|c| &c.revisions)
                    .filter(|r| r.created >= since)
                    .count(),
                "config_rollbacks": configs()
                    .flat_map(|c| &c.revisions)
                    .filter(|r| r.created >= since && r.note.starts_with("rollback to rev"))
                    .count(),
                "alerts": d.alerts.values().filter(alert_in).filter(|a| a.opened >= since).count(),
            });
            json!({
                "last_24h": last_24h,
                "devices": active,
                "online": online,
                "offline": active - online,
                "revoked": revoked,
                "problem_devices": problem_devices,
                "degraded": degraded,
                "plugins": plugins,
                "plugins_online": plugins_online,
                "top_labels": top_labels,
                "versions": versions,
                "agents": agents,
                "arches": arches,
                "enroll_tokens": if scope.is_empty() { d.enroll.len() } else { 0 },
                "alerts_open": d.alerts.values().filter(alert_in).filter(|a| a.closed == 0).count(),
                "approvals_pending": crate::approval::pending(d)
                    .iter()
                    .filter(|p| covers(scope, &p.selector))
                    .count(),
                "time": now,
            })
        })
    }

    /// Operator endpoints under `/api/v1/devices` and `/api/v1/enroll-tokens`.
    pub fn device_api(
        &self,
        m: &str,
        rest: &[&str],
        req: &Request,
        caller: &Caller,
    ) -> Option<Response> {
        let who = caller.name().to_string();
        Some(match (m, rest) {
            ("GET", ["summary"]) => Response::json(200, &self.summary()),
            ("GET", ["history"]) => self.history_in(req, req.query("group")),
            ("GET", ["sites"]) => self.sites(None),
            ("GET", ["sites", "report"]) => self.sites_report(req, None),
            ("GET", ["devices"]) => self.list(req),
            ("GET", ["device-names"]) => {
                // Every device's name, for pickers: about 40 bytes a device.
                let names: BTreeMap<String, String> = self.store.read(|d| {
                    d.devices
                        .values()
                        .map(|dev| (dev.id.clone(), dev.name.clone()))
                        .collect()
                });
                Response::json(200, &json!({ "names": names }))
            }
            ("GET", ["devices", id, "preview"]) => {
                if !self.store.read(|d| d.devices.contains_key(*id)) {
                    return Some(Response::error(404, "not_found", "no such device"));
                }
                let (Some(plugin), Some(key)) = (req.query("plugin"), req.query("key")) else {
                    return Some(Response::error(400, "bad_key", "plugin and key needed"));
                };
                if req.query("format") == Some("csv") {
                    let csv = self.metrics.preview_csv(id, plugin, key, self.now());
                    let name: String = format!("{id}-{plugin}-{key}.csv")
                        .chars()
                        .map(|c| {
                            if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                                c
                            } else {
                                '_'
                            }
                        })
                        .collect();
                    return Some(
                        Response::new(200, "text/csv; charset=utf-8", csv).with_header(
                            "Content-Disposition",
                            &format!("attachment; filename=\"{name}\""),
                        ),
                    );
                }
                let span = match req.query("span").unwrap_or("24h") {
                    "1h" => 3600,
                    "6h" => 21600,
                    "24h" => 86400,
                    _ => return Some(Response::error(400, "bad_span", "span: 1h, 6h or 24h")),
                };
                Response::json(
                    200,
                    &self.metrics.preview_view(id, plugin, key, span, self.now()),
                )
            }
            ("GET", ["devices", id, "metrics"]) => {
                if !self.store.read(|d| d.devices.contains_key(*id)) {
                    return Some(Response::error(404, "not_found", "no such device"));
                }
                let span = match req.query("span").unwrap_or("6h") {
                    "1h" => 3600,
                    "6h" => 21600,
                    "24h" => 86400,
                    _ => return Some(Response::error(400, "bad_span", "span: 1h, 6h or 24h")),
                };
                Response::json(200, &self.metrics.view(id, span, self.now()))
            }
            ("GET", ["devices", id]) => match self.store.read(|d| {
                d.devices.get(*id).map(|dev| {
                    let mut v = self.device_view(dev, d.live.get(*id), true);
                    // The maintenance windows that select it (faz-25/04).
                    let now = self.now();
                    v["windows"] = d
                        .windows
                        .values()
                        .filter(|w| w.selects(dev))
                        .map(|w| {
                            json!({"id": w.id, "name": w.name, "open": w.open(now),
                                   "opens_in": w.opens_in(now)})
                        })
                        .collect();
                    v["window_open"] = json!(crate::windows::allowed(d, dev, now));
                    v
                })
            }) {
                Some(v) => Response::json(200, &v),
                None => Response::error(404, "not_found", "no such device"),
            },
            ("GET", ["devices", id, "events"]) => {
                let events: Vec<Value> = self.store.read(|d| {
                    d.events
                        .iter()
                        .rev()
                        .filter(|e| e.about(id))
                        .take(200)
                        .map(|e| crate::groups::event_for(e, d, &caller.scope, id))
                        .collect()
                });
                Response::json(200, &json!({ "events": events }))
            }
            ("PATCH", ["devices", id]) => {
                let body = match parse_body(req) {
                    Ok(b) => b,
                    Err(r) => return Some(r),
                };
                let new_labels = match body.get("labels").map(labels).transpose() {
                    Ok(l) => l,
                    Err(r) => return Some(r),
                };
                let pins = match body.get("pins").map(labels).transpose() {
                    Ok(l) => l,
                    Err(r) => return Some(r),
                };
                let r = self.store.update(|tx| {
                    let Some(mut d) = tx.data.devices.get(*id).cloned() else {
                        return Err(Response::error(404, "not_found", "no such device"));
                    };
                    let mut what = Vec::new();
                    if let Some(n) = body["name"].as_str() {
                        if !valid_name(n) {
                            return Err(bad("bad_name", "name: 1-64 characters"));
                        }
                        d.name = n.trim().to_string();
                        what.push(format!("name {n}"));
                    }
                    if let Some(c) = body["channel"].as_str() {
                        if !valid_label(c) {
                            return Err(bad("bad_channel", "channel: 1-63 of a-z A-Z 0-9 . _ - /"));
                        }
                        d.channel = c.to_string();
                        what.push(format!("channel {c}"));
                    }
                    if let Some(l) = new_labels {
                        what.push(format!(
                            "labels {}",
                            l.iter()
                                .map(|(k, v)| format!("{k}={v}"))
                                .collect::<Vec<_>>()
                                .join(",")
                        ));
                        d.labels = l;
                    }
                    if let Some(p) = pins {
                        what.push(format!(
                            "pins {}",
                            p.iter()
                                .map(|(k, v)| format!("{k}={v}"))
                                .collect::<Vec<_>>()
                                .join(",")
                        ));
                        d.pins = p;
                    }
                    tx.put(d).map_err(|e| Response::error(500, "store", &e))?;
                    tx.event("device.update", id, &who, what.join("; "));
                    Ok(())
                });
                match r {
                    Ok(()) => self.device_api("GET", &["devices", id], req, caller)?,
                    Err(r) => r,
                }
            }
            ("POST", ["devices", id, "revoke"]) => {
                let r = self.store.update(|tx| {
                    let Some(mut d) = tx.data.devices.get(*id).cloned() else {
                        return Err(Response::error(404, "not_found", "no such device"));
                    };
                    d.revoked = true;
                    let name = d.name.clone();
                    tx.put(d).map_err(|e| Response::error(500, "store", &e))?;
                    tx.data.live.remove(*id);
                    tx.event("device.revoke", id, &who, format!("{name} revoked"));
                    Ok(())
                });
                match r {
                    Ok(()) => Response::new(204, "text/plain", ""),
                    Err(r) => r,
                }
            }
            ("DELETE", ["devices", id]) => {
                let r = self.store.update(|tx| {
                    let gone = tx.remove::<Device>(id)?;
                    tx.data.live.remove(*id);
                    if let Some(d) = &gone {
                        tx.event("device.delete", id, &who, format!("{} removed", d.name));
                    }
                    Ok::<_, String>(gone)
                });
                match r {
                    Ok(Some(_)) => {
                        self.metrics.forget(id);
                        Response::new(204, "text/plain", "")
                    }
                    Ok(None) => Response::error(404, "not_found", "no such device"),
                    Err(e) => Response::error(500, "store", &e),
                }
            }
            ("GET", ["enroll-tokens"]) => {
                let list: Vec<Value> = self.store.read(|d| {
                    d.enroll
                        .values()
                        .map(|t| {
                            json!({"id": t.id, "name": t.name, "labels": t.labels, "created": t.created,
                                   "created_by": t.created_by, "expires": t.expires,
                                   "uses_left": t.uses_left, "used": t.used})
                        })
                        .collect()
                });
                Response::json(200, &json!({ "enroll_tokens": list }))
            }
            ("POST", ["enroll-tokens"]) => {
                let body = match parse_body(req) {
                    Ok(b) => b,
                    Err(r) => return Some(r),
                };
                let name = body["name"].as_str().unwrap_or("").trim().to_string();
                if !valid_name(&name) {
                    return Some(bad("bad_name", "name: 1-64 characters"));
                }
                let l = match labels(&body["labels"]) {
                    Ok(l) => l,
                    Err(r) => return Some(r),
                };
                let now = self.now();
                let secret = format!("ese_{}", store::hex(&store::random(24)));
                let sha256 = crate::api::token_digest(&secret);
                let t = EnrollToken {
                    id: format!("e{}", &sha256[..10]),
                    name: name.clone(),
                    sha256,
                    labels: l,
                    created: now,
                    created_by: who.clone(),
                    expires: body["expires_in"].as_u64().map_or(0, |s| now + s),
                    uses_left: body["uses"].as_u64().map(|n| n.min(u32::MAX as u64) as u32),
                    used: 0,
                };
                let id = t.id.clone();
                let r = self.store.update(|tx| {
                    tx.put(t)?;
                    tx.event(
                        "enroll.create",
                        "",
                        &who,
                        format!("enrollment token {id} ({name})"),
                    );
                    Ok::<_, String>(())
                });
                match r {
                    // The server key travels with the token (faz-26/02): the
                    // install line pins it, so a device trusts no other
                    // key for configuration, even on its first contact.
                    Ok(()) => Response::json(
                        201,
                        &json!({"id": id, "name": name, "token": secret,
                                "server_key": self.key.as_ref().map(|k| k.public_hex())}),
                    ),
                    Err(e) => Response::error(500, "store", &e),
                }
            }
            ("DELETE", ["enroll-tokens", id]) => {
                let r = self.store.update(|tx| {
                    let gone = tx.remove::<EnrollToken>(id)?;
                    if gone.is_some() {
                        tx.event("enroll.delete", "", &who, format!("enrollment token {id}"));
                    }
                    Ok::<_, String>(gone)
                });
                match r {
                    Ok(Some(_)) => Response::new(204, "text/plain", ""),
                    Ok(None) => Response::error(404, "not_found", "no such token"),
                    Err(e) => Response::error(500, "store", &e),
                }
            }
            (_, ["summary" | "history" | "devices" | "enroll-tokens", ..]) => {
                Response::error(405, "method_not_allowed", "method not allowed")
            }
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;
    use edgeslotd::sign::{keygen, Signer};
    use std::path::PathBuf;
    use std::sync::atomic::Ordering;

    struct T {
        app: App,
        op: String,
        dir: PathBuf,
    }

    impl Drop for T {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn setup(name: &str) -> T {
        let dir = std::env::temp_dir().join(format!("es-fleet-dev-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::open(&dir.join("data")).unwrap();
        let (t, op) = crate::api::new_token("ops", crate::users::Role::Admin);
        store.update(|tx| tx.put(t)).unwrap();
        let app = App::new(store);
        app.clock.store(1_000_000, Ordering::Relaxed);
        T { app, op, dir }
    }

    impl T {
        fn call(&self, method: &str, path: &str, body: &str, op: bool) -> (u16, Value) {
            let (path, q) = path.split_once('?').unwrap_or((path, ""));
            let mut r = Request {
                method: method.into(),
                path: path.into(),
                query: crate::http::parse_query(q),
                body: body.as_bytes().to_vec(),
                ..Default::default()
            };
            if op {
                r.headers
                    .push(("authorization".into(), format!("Bearer {}", self.op)));
            }
            let resp = self.app.handle(&r);
            (
                resp.status,
                serde_json::from_slice(&resp.body).unwrap_or(Value::Null),
            )
        }

        fn signed(&self, key: &Signer, id: &str, body: &str, time: u64) -> (u16, Value) {
            let path = format!("/api/v1/devices/{id}/heartbeat");
            let nonce = store::hex(&store::random(8));
            let sig = key.sign_request("POST", &path, time, &nonce, body.as_bytes());
            self.signed_raw(id, &path, body, time, &nonce, &sig)
        }

        fn signed_raw(
            &self,
            id: &str,
            path: &str,
            body: &str,
            time: u64,
            nonce: &str,
            sig: &str,
        ) -> (u16, Value) {
            let r = Request {
                method: "POST".into(),
                path: path.into(),
                headers: vec![
                    (H_DEVICE.into(), id.into()),
                    (H_TIME.into(), time.to_string()),
                    (H_SIGNATURE.into(), sig.into()),
                    (H_NONCE.into(), nonce.into()),
                ],
                body: body.as_bytes().to_vec(),
                ..Default::default()
            };
            let resp = self.app.handle(&r);
            (
                resp.status,
                serde_json::from_slice(&resp.body).unwrap_or(Value::Null),
            )
        }

        fn key(&self, name: &str) -> Signer {
            let (k, _) = keygen(&self.dir.join(name), "").unwrap();
            Signer::load(&k).unwrap()
        }

        fn enroll_token(&self, body: &str) -> String {
            let (s, v) = self.call("POST", "/api/v1/enroll-tokens", body, true);
            assert_eq!(s, 201, "{v}");
            v["token"].as_str().unwrap().to_string()
        }

        fn enroll(&self, token: &str, key: &Signer, name: &str) -> (u16, Value) {
            let body = json!({"token": token, "public_key": key.public_hex(), "name": name,
                              "arch": "aarch64", "version": "0.0.1"});
            self.call("POST", "/api/v1/enroll", &body.to_string(), false)
        }

        fn kinds(&self) -> Vec<String> {
            let (_, v) = self.call("GET", "/api/v1/events?limit=50", "", true);
            v["events"]
                .as_array()
                .unwrap()
                .iter()
                .rev()
                .map(|e| e["kind"].as_str().unwrap().to_string())
                .collect()
        }
    }

    const BEAT: &str = r#"{"version":"0.0.1","arch":"aarch64","every":10,"uptime":5,"mem_kb":900,
        "plugins":[{"name":"meter","version":"1.0.0","state":"running","restarts":0}]}"#;

    #[test]
    fn runtime_and_agent_versions_are_kept_counted_and_filtered() {
        let t = setup("agentv");
        let tok = t.enroll_token(r#"{"name":"av","uses":2}"#);
        let mut ids = Vec::new();
        for (n, agent) in [("a", "1.0.0"), ("b", "2.0.0")] {
            let k = t.key(n);
            let id = t.enroll(&tok, &k, &format!("gw-{n}")).1["device"]
                .as_str()
                .unwrap()
                .to_string();
            let body = json!({"version": "0.9.0", "agent": agent, "every": 10, "plugins": [],
                "runtime": {"edgeslot": {"version": agent, "update": "rolled_back", "tried": "3.0.0",
                                          "reason": "r".repeat(500), "extra": 1},
                            "other": {"version": "x"}}});
            let (s, _) = t.signed(&k, &id, &body.to_string(), t.app.now());
            assert_eq!(s, 200);
            ids.push(id);
        }
        let (_, d) = t.call("GET", &format!("/api/v1/devices/{}", ids[1]), "", true);
        assert_eq!(d["agent"], "2.0.0");
        let rt = &d["status"]["runtime"];
        assert_eq!(rt["edgeslot"]["update"], "rolled_back");
        assert_eq!(rt["edgeslot"]["reason"].as_str().unwrap().len(), 200);
        assert!(rt["edgeslot"].get("extra").is_none() && rt.get("other").is_none());
        let (_, l) = t.call("GET", "/api/v1/devices?agent=2.0.0", "", true);
        assert_eq!(l["devices"].as_array().unwrap().len(), 1);
        assert_eq!(l["devices"][0]["id"], json!(ids[1]));
        let (_, l) = t.call("GET", "/api/v1/devices?runtime=0.9.0", "", true);
        assert_eq!(l["devices"].as_array().unwrap().len(), 2);
        let (_, s) = t.call("GET", "/api/v1/summary", "", true);
        assert_eq!(s["agents"], json!({"1.0.0": 1, "2.0.0": 1}));
    }

    #[test]
    fn a_heartbeat_preview_is_kept_cleaned() {
        let t = setup("preview");
        let tok = t.enroll_token(r#"{"name":"pv"}"#);
        let k = t.key("pv");
        let id = t.enroll(&tok, &k, "gw-pv").1["device"]
            .as_str()
            .unwrap()
            .to_string();
        let long = "x".repeat(100);
        let body = json!({"version": "0.0.1", "every": 10, "plugins": [], "preview": {
            "meter": {"values": {"voltage": 230.1, "on": true, "label": long, "nested": {"a": 1},
                                 "bad key": 1}, "time": 999_990},
            "../x": {"values": {"a": 1}},
        }});
        let (s, _) = t.signed(&k, &id, &body.to_string(), t.app.now());
        assert_eq!(s, 200);
        let (_, d) = t.call("GET", &format!("/api/v1/devices/{id}"), "", true);
        assert_eq!(
            d["preview"],
            json!({"meter": {"values": {"voltage": 230.1, "on": true, "label": "x".repeat(64)},
                             "time": 999_990}})
        );
        // Its numbers have a history (faz-22/04); `on` is a boolean, not kept.
        assert_eq!(d["preview_history"], json!([["meter", "voltage"]]));
        let path = format!("/api/v1/devices/{id}/preview?plugin=meter&key=voltage");
        let (s, h) = t.call("GET", &path, "", true);
        assert_eq!(s, 200);
        assert_eq!(h["points"], json!([{"time": 999_900, "value": 230.1}]));
        let (s, _) = t.call("GET", &format!("{path}&span=2d"), "", true);
        assert_eq!(s, 400);
        let (s, _) = t.call(
            "GET",
            &format!("/api/v1/devices/{id}/preview?key=voltage"),
            "",
            true,
        );
        assert_eq!(s, 400);
        let (s, _) = t.call(
            "GET",
            "/api/v1/devices/nobody/preview?plugin=a&key=b",
            "",
            true,
        );
        assert_eq!(s, 404);
        // A heartbeat without one drops it.
        let (s, _) = t.signed(&k, &id, BEAT, t.app.now());
        assert_eq!(s, 200);
        let (_, d) = t.call("GET", &format!("/api/v1/devices/{id}"), "", true);
        assert_eq!(d["preview"], json!({}));
    }

    #[test]
    fn the_device_list_pages_after_filtering() {
        let t = setup("page");
        let tok = t.enroll_token(r#"{"name":"many"}"#);
        let mut ids = Vec::new();
        for i in 0..5 {
            let k = t.key(&format!("p{i}"));
            let (s, v) = t.enroll(&tok, &k, &format!("gw-{i}"));
            assert_eq!(s, 201, "{v}");
            ids.push(v["device"].as_str().unwrap().to_string());
        }
        ids.sort();
        let (_, l) = t.call("GET", "/api/v1/devices", "", true);
        assert_eq!(
            (l["devices"].as_array().unwrap().len(), l["total"].as_u64()),
            (5, Some(5))
        );
        assert!(l["devices"][0]["mem_trend"].is_array());
        let (_, l) = t.call("GET", "/api/v1/devices?limit=2&offset=1", "", true);
        let got: Vec<&str> = l["devices"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| d["id"].as_str().unwrap())
            .collect();
        assert_eq!(
            (got, l["total"].as_u64()),
            (vec![ids[1].as_str(), ids[2].as_str()], Some(5))
        );
        let (_, l) = t.call("GET", "/api/v1/devices?q=gw-3&limit=10", "", true);
        assert_eq!(
            (l["devices"][0]["name"].as_str(), l["total"].as_u64()),
            (Some("gw-3"), Some(1))
        );
        let (_, l) = t.call("GET", "/api/v1/devices?offset=9", "", true);
        assert_eq!(
            (l["devices"].as_array().unwrap().len(), l["total"].as_u64()),
            (0, Some(5))
        );
    }

    /// faz-22/03: the panel's pages ask the server for what they show.
    #[test]
    fn the_list_sorts_by_status_counts_and_matches_selectors() {
        let t = setup("sort");
        let tok = t.enroll_token(r#"{"name":"many","uses":5}"#);
        let mut ids = Vec::new();
        for i in 0..5 {
            let k = t.key(&format!("s{i}"));
            let (s, v) = t.enroll(&tok, &k, &format!("gw-{i}"));
            assert_eq!(s, 201, "{v}");
            let id = v["device"].as_str().unwrap().to_string();
            let beat = match i {
                0 | 2 => BEAT.to_string(),
                1 => BEAT.replace("running", "failed"),
                _ => String::new(),
            };
            if !beat.is_empty() {
                let (s, v) = t.signed(&k, &id, &beat, t.app.now());
                assert_eq!(s, 200, "{v}");
            }
            if i < 2 {
                let (s, v) = t.call(
                    "PATCH",
                    &format!("/api/v1/devices/{id}"),
                    r#"{"labels":{"site":"izmir"}}"#,
                    true,
                );
                assert_eq!(s, 200, "{v}");
            }
            ids.push(id);
        }
        t.call(
            "POST",
            &format!("/api/v1/devices/{}/revoke", ids[4]),
            "",
            true,
        );
        let names = |l: &Value| -> Vec<String> {
            l["devices"]
                .as_array()
                .unwrap()
                .iter()
                .map(|d| d["name"].as_str().unwrap().to_string())
                .collect()
        };
        // Degraded, offline, healthy, revoked; then by name.
        let (_, l) = t.call("GET", "/api/v1/devices?sort=status&counts=1", "", true);
        assert_eq!(names(&l), ["gw-1", "gw-3", "gw-0", "gw-2", "gw-4"]);
        assert_eq!(
            l["counts"],
            json!({"active": 4, "healthy": 2, "degraded": 1, "offline": 1, "revoked": 1})
        );
        let (_, l) = t.call(
            "GET",
            "/api/v1/devices?state=attention&sort=status&limit=1",
            "",
            true,
        );
        assert_eq!(
            (names(&l), l["total"].as_u64()),
            (vec!["gw-1".to_string()], Some(2))
        );
        assert!(l.get("counts").is_none());
        let (_, l) = t.call("GET", "/api/v1/devices?state=healthy&sort=name", "", true);
        assert_eq!(names(&l), ["gw-0", "gw-2"]);
        // Labels: exactly with `selector`, case-insensitive in the search.
        let (_, l) = t.call(
            "GET",
            "/api/v1/devices?selector=site%3Dizmir&state=active&limit=0",
            "",
            true,
        );
        assert_eq!((names(&l).len(), l["total"].as_u64()), (0, Some(2)));
        let (_, l) = t.call("GET", "/api/v1/devices?q=SITE%3DIzmir&sort=name", "", true);
        assert_eq!(names(&l), ["gw-0", "gw-1"]);
        let (_, l) = t.call("GET", "/api/v1/devices?selector=&state=active", "", true);
        assert_eq!(l["total"].as_u64(), Some(4));
        // Names for pickers; names in events; summary counts for the overview.
        let (_, n) = t.call("GET", "/api/v1/device-names", "", true);
        assert_eq!(n["names"][&ids[3]], "gw-3");
        assert_eq!(n["names"].as_object().unwrap().len(), 5);
        let (_, ev) = t.call("GET", "/api/v1/events?limit=50", "", true);
        assert!(ev["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["device"] == json!(ids[1]) && e["device_name"] == "gw-1"));
        let (_, s) = t.call("GET", "/api/v1/summary", "", true);
        assert_eq!(
            (s["degraded"].as_u64(), s["plugins_online"].as_u64()),
            (Some(1), Some(3))
        );
        assert_eq!(
            s["top_labels"][0],
            json!({"key": "site", "value": "izmir", "devices": 2})
        );
    }

    #[test]
    fn a_device_enrolls_and_sends_signed_heartbeats() {
        let t = setup("beat");
        let tok = t.enroll_token(r#"{"name":"line 1","labels":{"site":"izmir"},"uses":2}"#);
        let k = t.key("a");
        let (s, v) = t.enroll(&tok, &k, "gw-01");
        assert_eq!(s, 201, "{v}");
        let id = v["device"].as_str().unwrap().to_string();
        assert_eq!(id, device_id(&k.public_hex()));
        assert_eq!(v["channel"], "stable");
        // Enrolling again with the same key is the same device, no use spent.
        assert_eq!(t.enroll(&tok, &k, "gw-01").0, 200);

        let now = t.app.now();
        let (s, v) = t.signed(&k, &id, BEAT, now);
        assert_eq!(s, 200, "{v}");
        assert_eq!(v["channel"], "stable");
        assert_eq!(v["labels"]["site"], "izmir");

        let (_, d) = t.call("GET", &format!("/api/v1/devices/{id}"), "", true);
        assert_eq!(d["online"], true);
        assert_eq!(d["name"], "gw-01");
        assert_eq!(d["plugins"], 1);
        assert_eq!(d["status"]["mem_kb"], 900);
        let (_, sum) = t.call("GET", "/api/v1/summary", "", true);
        assert_eq!(
            (sum["devices"].as_u64(), sum["online"].as_u64()),
            (Some(1), Some(1))
        );
        assert_eq!(sum["versions"]["0.0.1"], 1);
        // Metrics from the heartbeat (faz-21/01).
        let (s, m) = t.call(
            "GET",
            &format!("/api/v1/devices/{id}/metrics?span=1h"),
            "",
            true,
        );
        assert_eq!(s, 200, "{m}");
        assert_eq!(m["points"][0]["mem_kb"], 900);
        assert_eq!(m["points"][0]["running"], 1);
        assert_eq!(d["mem_trend"], json!([900]));
        let bad = format!("/api/v1/devices/{id}/metrics?span=2d");
        assert_eq!(t.call("GET", &bad, "", true).0, 400);
        assert_eq!(
            t.call("GET", "/api/v1/devices/dffffffffffff/metrics", "", true)
                .0,
            404
        );

        // The same nonce again is a replay; another device's key, a
        // changed body, a stale clock: all refused.
        let path = format!("/api/v1/devices/{id}/heartbeat");
        let sig = k.sign_request("POST", &path, now, "fixednonce", BEAT.as_bytes());
        assert_eq!(
            t.signed_raw(&id, &path, BEAT, now, "fixednonce", &sig).0,
            200
        );
        assert_eq!(
            t.signed_raw(&id, &path, BEAT, now, "fixednonce", &sig).0,
            409
        );
        let sig = k.sign_request("POST", &path, now, "short", BEAT.as_bytes());
        assert_eq!(t.signed_raw(&id, &path, BEAT, now, "short", &sig).0, 401);
        let other = t.key("b");
        assert_eq!(t.signed(&other, &id, BEAT, now + 1).0, 401);
        let sig = k.sign_request("POST", &path, now + 2, "othernonce", b"{}");
        assert_eq!(
            t.signed_raw(&id, &path, BEAT, now + 2, "othernonce", &sig)
                .0,
            401
        );
        let (s, v) = t.signed(&k, &id, BEAT, now - CLOCK_WINDOW - 1);
        assert_eq!((s, v["error"]["code"].as_str()), (401, Some("clock")));
        assert_eq!(t.signed(&k, "dffffffffffff", BEAT, now + 3).0, 404);

        // Operator changes reach the device in the next answer.
        let (s, _) = t.call(
            "PATCH",
            &format!("/api/v1/devices/{id}"),
            r#"{"channel":"canary","pins":{"meter":"1.0.0"},"labels":{"site":"izmir","line":"2"}}"#,
            true,
        );
        assert_eq!(s, 200);
        let (_, v) = t.signed(&k, &id, BEAT, now + 4);
        assert_eq!(v["channel"], "canary");
        assert_eq!(v["pins"]["meter"], "1.0.0");
        let (_, l) = t.call("GET", "/api/v1/devices?label=line=2", "", true);
        assert_eq!(l["devices"].as_array().unwrap().len(), 1);
        let (_, l) = t.call("GET", "/api/v1/devices?label=line=3", "", true);
        assert_eq!(l["devices"].as_array().unwrap().len(), 0);

        // Revoked: heartbeats and enrolling again get 403; still listed.
        assert_eq!(
            t.call("POST", &format!("/api/v1/devices/{id}/revoke"), "", true)
                .0,
            204
        );
        assert_eq!(t.signed(&k, &id, BEAT, now + 5).0, 403);
        assert_eq!(t.enroll(&tok, &k, "gw-01").0, 403);
        let (_, l) = t.call("GET", "/api/v1/devices?state=revoked", "", true);
        assert_eq!(l["devices"].as_array().unwrap().len(), 1);
        let kinds = t.kinds();
        for k in [
            "enroll.create",
            "device.enroll",
            "device.online",
            "device.update",
            "device.revoke",
        ] {
            assert!(kinds.contains(&k.to_string()), "{k} missing: {kinds:?}");
        }
    }

    #[test]
    fn enrollment_tokens_run_out_and_expire() {
        let t = setup("tokens");
        let one = t.enroll_token(r#"{"name":"one","uses":1}"#);
        assert_eq!(t.enroll(&one, &t.key("a"), "a").0, 201);
        assert_eq!(t.enroll(&one, &t.key("b"), "b").0, 401);
        let soon = t.enroll_token(r#"{"name":"soon","expires_in":60}"#);
        t.app.clock.fetch_add(61, Ordering::Relaxed);
        assert_eq!(t.enroll(&soon, &t.key("c"), "c").0, 401);
        assert_eq!(t.enroll("ese_nothing", &t.key("d"), "d").0, 401);
        let (_, l) = t.call("GET", "/api/v1/enroll-tokens", "", true);
        let l = l["enroll_tokens"].as_array().unwrap();
        assert_eq!(l.len(), 2);
        assert!(
            !l.iter().any(|e| e.to_string().contains(&one[4..])),
            "secret listed"
        );
        assert_eq!(
            t.call(
                "POST",
                "/api/v1/enroll-tokens",
                r#"{"name":"x","labels":{"a b":"c"}}"#,
                true
            )
            .0,
            400
        );
        let (s, v) = t.enroll(&soon, &t.key("e"), "");
        assert_eq!((s, v["error"]["code"].as_str()), (400, Some("bad_name")));
    }

    #[test]
    fn silent_devices_go_offline_and_come_back_with_events() {
        let t = setup("offline");
        let tok = t.enroll_token(r#"{"name":"n"}"#);
        let k = t.key("a");
        let id = t.enroll(&tok, &k, "gw").1["device"]
            .as_str()
            .unwrap()
            .to_string();
        let now = t.app.now();
        assert_eq!(t.signed(&k, &id, BEAT, now).0, 200);
        t.app.clock.store(now + 30, Ordering::Relaxed);
        t.app.tick();
        assert!(
            !t.kinds().contains(&"device.offline".to_string()),
            "offline too early"
        );
        t.app.clock.store(now + 31, Ordering::Relaxed);
        t.app.tick();
        t.app.tick();
        let (_, d) = t.call("GET", &format!("/api/v1/devices/{id}"), "", true);
        assert_eq!(d["online"], false);
        assert_eq!(
            t.kinds().iter().filter(|k| *k == "device.offline").count(),
            1
        );
        // A plugin stops while the device is back: both reported.
        let failing = BEAT.replace("\"running\"", "\"failed\"");
        t.app.clock.store(now + 40, Ordering::Relaxed);
        assert_eq!(t.signed(&k, &id, &failing, now + 40).0, 200);
        let (_, d) = t.call("GET", &format!("/api/v1/devices/{id}"), "", true);
        assert_eq!(d["online"], true);
        assert_eq!(d["problems"][0], "meter");
        let (_, sum) = t.call("GET", "/api/v1/summary", "", true);
        assert_eq!(sum["problem_devices"], 1);
        t.app.clock.store(now + 41, Ordering::Relaxed);
        assert_eq!(t.signed(&k, &id, BEAT, now + 41).0, 200);
        let kinds = t.kinds();
        let tail: Vec<&str> = kinds
            .iter()
            .rev()
            .take(3)
            .rev()
            .map(String::as_str)
            .collect();
        assert_eq!(
            tail,
            ["device.online", "plugin.problem", "plugin.recovered"]
        );
        // Device state survives a restart of the server.
        let dir = t.app.store.dir().to_path_buf();
        let again = Store::open(&dir).unwrap();
        again.read(|d| {
            assert_eq!(d.devices[&id].status["plugins"][0]["state"], "running");
            assert_eq!(d.devices[&id].last_seen, now + 41);
        });
    }

    #[test]
    fn history_groups_keep_the_largest_values_and_sum_the_rest() {
        // 70 sites, site k with k + 1 devices, the even ones online.
        let names: Vec<String> = (0..70).map(|k| format!("s{k:02}")).collect();
        let devs: Vec<(&str, bool, bool)> = names
            .iter()
            .enumerate()
            .flat_map(|(k, n)| (0..=k).map(move |i| (n.as_str(), i % 2 == 0, i == 0)))
            .collect();
        let g = group_counts(devs.iter().copied(), &[]);
        assert_eq!(g.len(), GROUPS);
        let total: u32 = g.iter().map(|x| x.devices).sum();
        assert_eq!(total as usize, devs.len());
        // s00..s06 (1 to 7 devices) are the smallest: summed.
        let other = g.iter().find(|x| &*x.value == OTHER).unwrap();
        assert_eq!((other.devices, other.problems), (28, 7));
        assert!(g.iter().all(|x| &*x.value != "s06"));
        assert!(g.iter().any(|x| &*x.value == "s07"));
        assert!(g.windows(2).all(|w| w[0].value < w[1].value));
        // The next sample shares the strings.
        let h = group_counts(devs.iter().copied(), &g);
        assert!(std::sync::Arc::ptr_eq(&g[5].value, &h[5].value));
    }
}
