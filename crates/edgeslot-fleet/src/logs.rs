//! Live plugin logs (docs/FLEET.md, "Live logs"): an operator asks for a
//! plugin's log; the device's next heartbeat answer carries the request,
//! the agent uploads the tail of `plugin.log` and keeps uploading what is
//! new every couple of seconds while someone is watching. Kept in memory
//! only, for as long as the panel keeps asking.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use serde_json::{json, Value};

use crate::api::{App, Caller};
use crate::http::{Request, Response};

/// A watch ends this long after the panel last asked.
pub const IDLE: u64 = 60;
/// Lines kept per watch.
pub const KEEP_LINES: usize = 2000;
/// Longest line kept (bytes); longer ones are cut.
pub const MAX_LINE: usize = 4096;
/// Most bytes one upload may carry per plugin (the agent sends no more).
pub const MAX_CHUNK: usize = 64 * 1024;
/// Lines of history asked for when a watch starts.
pub const FIRST_LINES: u64 = 200;
/// Seconds between uploads the agent is asked for while a watch is open.
pub const FOLLOW_EVERY: u64 = 2;

#[derive(Debug, Clone, Default)]
struct Watch {
    /// Last time the panel asked.
    asked: u64,
    /// Where the device's next upload starts (None: the first one).
    offset: Option<u64>,
    /// Lines with their sequence numbers.
    lines: VecDeque<(u64, String)>,
    next: u64,
    /// The unfinished last line of the previous upload.
    partial: String,
    /// Last upload from the device (0: none yet).
    received: u64,
    /// The device's error for this plugin (no such log, ...).
    error: String,
    by: String,
}

impl Watch {
    fn push(&mut self, text: &str) {
        let mut all = std::mem::take(&mut self.partial);
        all.push_str(text);
        let mut parts: Vec<&str> = all.split('\n').collect();
        let rest = parts.pop().unwrap_or("");
        for p in parts {
            self.line(p.trim_end_matches('\r'));
        }
        // A line that never ends is shown cut rather than held forever.
        if rest.len() > MAX_LINE {
            self.line(rest);
        } else {
            self.partial = rest.to_string();
        }
        while self.lines.len() > KEEP_LINES {
            self.lines.pop_front();
        }
    }

    fn line(&mut self, text: &str) {
        let mut line = text.to_string();
        if line.len() > MAX_LINE {
            let mut cut = MAX_LINE;
            while !line.is_char_boundary(cut) {
                cut -= 1;
            }
            line.truncate(cut);
            line.push('…');
        }
        self.lines.push_back((self.next, line));
        self.next += 1;
    }
}

/// Watches by (device, plugin).
#[derive(Default)]
pub struct Logs(Mutex<HashMap<(String, String), Watch>>);

impl Logs {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<(String, String), Watch>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// What a device should upload: `[{plugin, offset?, lines}]`.
    pub fn requests(&self, device: &str, now: u64) -> Vec<Value> {
        let mut m = self.lock();
        m.retain(|_, w| now.saturating_sub(w.asked) <= IDLE);
        let mut v: Vec<Value> = m
            .iter()
            .filter(|((d, _), _)| d == device)
            .map(|((_, p), w)| match w.offset {
                Some(o) => json!({"plugin": p, "offset": o}),
                None => json!({"plugin": p, "lines": FIRST_LINES}),
            })
            .collect();
        v.sort_by(|a, b| a["plugin"].as_str().cmp(&b["plugin"].as_str()));
        v
    }
}

pub fn valid_plugin(p: &str) -> bool {
    (1..=64).contains(&p.len())
        && !p.starts_with('.')
        && p.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

impl App {
    /// `POST /api/v1/devices/<id>/logs` `{"plugin","after"}` (operator):
    /// opens or keeps a watch and returns the lines after `after`.
    pub(crate) fn logs_watch(&self, req: &Request, id: &str, caller: &Caller) -> Response {
        let b: Value = serde_json::from_slice(&req.body).unwrap_or_default();
        let plugin = b["plugin"].as_str().unwrap_or("");
        if !valid_plugin(plugin) {
            return Response::error(400, "bad_plugin", "plugin: a plugin name");
        }
        let Some(dev) = self.store.read(|d| d.devices.get(id).cloned()) else {
            return Response::error(404, "not_found", "no such device");
        };
        let now = self.now();
        let after = b["after"].as_u64();
        let mut m = self.logs.lock();
        let fresh = !m.contains_key(&(id.to_string(), plugin.to_string()));
        let w = m.entry((id.to_string(), plugin.to_string())).or_default();
        w.asked = now;
        if fresh {
            w.by = caller.name().to_string();
            // A waiting device starts uploading now.
            self.parker.wake(id);
        }
        let lines: Vec<Value> = w
            .lines
            .iter()
            .filter(|(n, _)| after.map_or(true, |a| *n > a))
            .map(|(n, l)| json!([n, l]))
            .collect();
        let online = self
            .store
            .read(|d| self.is_online(&dev, d.live.get(id), now));
        let state = if !w.error.is_empty() {
            "error"
        } else if w.received == 0 {
            if online {
                "waiting"
            } else {
                "offline"
            }
        } else if now.saturating_sub(w.received) > 3 * FOLLOW_EVERY + 5 {
            "stale"
        } else {
            "live"
        };
        let v = json!({
            "plugin": plugin,
            "lines": lines,
            "next": w.next.saturating_sub(1),
            "state": state,
            "error": w.error,
            "received": w.received,
            "every": dev.every,
        });
        drop(m);
        if fresh {
            self.store.update(|tx| {
                tx.event(
                    "logs.open",
                    id,
                    caller.name(),
                    format!("{} log opened on {}", plugin, dev.name),
                )
            });
        }
        Response::json(200, &v)
    }

    /// `POST /api/v1/devices/<id>/logs` from the device itself (signed):
    /// `{"logs": [{"plugin","offset","data","reset"?,"error"?}]}`. Answers
    /// the open requests, and how soon to send again.
    pub(crate) fn logs_upload(&self, req: &Request, id: &str) -> Response {
        if let Err(r) = self.device_auth(req, id) {
            return r;
        }
        let b: Value = match serde_json::from_slice(&req.body) {
            Ok(v) => v,
            Err(e) => return Response::error(400, "bad_json", &e.to_string()),
        };
        let now = self.now();
        {
            let mut m = self.logs.lock();
            for item in b["logs"].as_array().into_iter().flatten() {
                let plugin = item["plugin"].as_str().unwrap_or("");
                let Some(w) = m.get_mut(&(id.to_string(), plugin.to_string())) else {
                    continue;
                };
                w.received = now;
                w.error = item["error"]
                    .as_str()
                    .unwrap_or("")
                    .chars()
                    .take(300)
                    .collect();
                let data = item["data"].as_str().unwrap_or("");
                if data.len() > MAX_CHUNK + 1024 {
                    w.error = "upload too large".into();
                    continue;
                }
                if item["reset"].as_bool() == Some(true) && w.offset.is_some() {
                    w.push("\n");
                    w.line("── log rotated ──");
                }
                w.push(data);
                if let Some(o) = item["offset"].as_u64() {
                    w.offset = Some(o);
                }
            }
        }
        let logs = self.logs.requests(id, now);
        Response::json(200, &json!({"logs": logs, "every": FOLLOW_EVERY}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uploads_become_numbered_lines_across_chunks() {
        let mut w = Watch::default();
        w.push("one\ntw");
        w.push("o\r\nthree\n");
        w.push(&"x".repeat(MAX_LINE + 10));
        let got: Vec<&str> = w.lines.iter().map(|(_, l)| l.as_str()).collect();
        assert_eq!(&got[..3], ["one", "two", "three"]);
        assert!(got[3].ends_with('…') && got[3].len() <= MAX_LINE + 3);
        assert_eq!(w.lines.back().unwrap().0, 3);
        for i in 0..KEEP_LINES + 5 {
            w.push(&format!("l{i}\n"));
        }
        assert_eq!(w.lines.len(), KEEP_LINES);
        assert!(valid_plugin("modbus-reader") && !valid_plugin("../x") && !valid_plugin(".hidden"));
    }

    #[test]
    fn watches_expire_when_nobody_asks() {
        let l = Logs::default();
        l.lock().insert(
            ("d1".into(), "meter".into()),
            Watch {
                asked: 100,
                ..Default::default()
            },
        );
        assert_eq!(
            l.requests("d1", 120),
            vec![json!({"plugin": "meter", "lines": FIRST_LINES})]
        );
        assert!(l.requests("d2", 120).is_empty());
        assert!(l.requests("d1", 100 + IDLE + 1).is_empty());
    }
}
