//! Maintenance windows (faz-24/04): the weekly times at which the devices
//! a label selector picks may take an update. A rollout pins a device only
//! inside its window (a target outside waits, it does not fail) and a new
//! configuration revision is sent only inside it. A device that no window
//! selects is always open. Times are local to a fixed UTC offset (no
//! time zone database, so no daylight saving).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::api::{App, Caller};
use crate::http::{Request, Response};
use crate::store::{self, Data, Device};

pub const DAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
/// Most ranges in one window.
pub const MAX_SLOTS: usize = 32;

/// One weekly range: on each of `days` (0 = Monday) from `start` to `end`
/// minutes after local midnight. An `end` not after `start` runs past
/// midnight into the next day.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Slot {
    pub days: Vec<u8>,
    pub start: u16,
    pub end: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Window {
    pub id: String,
    pub name: String,
    /// Labels a device must all have (empty: every device).
    #[serde(default)]
    pub selector: BTreeMap<String, String>,
    /// Local time minus UTC, in minutes.
    #[serde(default)]
    pub offset_min: i32,
    pub slots: Vec<Slot>,
    pub created: u64,
    pub created_by: String,
}

impl Window {
    pub fn selects(&self, d: &Device) -> bool {
        self.selector
            .iter()
            .all(|(k, v)| d.labels.get(k) == Some(v))
    }

    /// Whether the window is open at `now` (Unix seconds).
    pub fn open(&self, now: u64) -> bool {
        let local = now as i64 + self.offset_min as i64 * 60;
        let day = local.div_euclid(86_400);
        // 1970-01-01 was a Thursday (3 with Monday = 0).
        let wd = ((day + 3).rem_euclid(7)) as u8;
        let yd = (wd + 6) % 7;
        let m = (local.rem_euclid(86_400) / 60) as u16;
        self.slots.iter().any(|s| {
            if s.start < s.end {
                s.days.contains(&wd) && m >= s.start && m < s.end
            } else {
                (s.days.contains(&wd) && m >= s.start) || (s.days.contains(&yd) && m < s.end)
            }
        })
    }

    /// Seconds from `now` until the window next opens (None: never within
    /// a week), searched minute by minute.
    pub fn opens_in(&self, now: u64) -> Option<u64> {
        let first = now - now % 60;
        (0..=7 * 24 * 60u64)
            .map(|i| first + i * 60)
            .find(|t| *t >= now && self.open(*t))
            .map(|t| t - now)
    }
}

/// Whether a device may take an update now: no window selects it, or one
/// that does is open.
pub fn allowed(data: &Data, d: &Device, now: u64) -> bool {
    let mut sel = data.windows.values().filter(|w| w.selects(d)).peekable();
    sel.peek().is_none() || sel.any(|w| w.open(now))
}

/// `HH:MM` → minutes after midnight (`24:00` allowed as an end).
fn parse_time(s: &str) -> Option<u16> {
    let (h, m) = s.split_once(':')?;
    let (h, m): (u16, u16) = (h.parse().ok()?, m.parse().ok()?);
    (m < 60 && (h < 24 || (h == 24 && m == 0))).then_some(h * 60 + m)
}

/// `+03:00`, `-05:30`, `UTC` or `Z` → minutes.
fn parse_offset(s: &str) -> Option<i32> {
    if matches!(s, "UTC" | "Z" | "") {
        return Some(0);
    }
    let (sign, rest) = match s.as_bytes().first()? {
        b'+' => (1, &s[1..]),
        b'-' => (-1, &s[1..]),
        _ => return None,
    };
    let m = parse_time(rest)? as i32 * sign;
    (-720..=840).contains(&m).then_some(m)
}

fn fmt_time(m: u16) -> String {
    format!("{:02}:{:02}", m / 60, m % 60)
}

fn fmt_offset(m: i32) -> String {
    let a = m.unsigned_abs();
    format!(
        "{}{:02}:{:02}",
        if m < 0 { '-' } else { '+' },
        a / 60,
        a % 60
    )
}

/// A window from a request body: `{name, selector, offset: "+03:00",
/// slots: [{days: ["mon", ...], start: "22:00", end: "04:00"}]}`.
pub fn from_body(body: &Value, who: &str, now: u64) -> Result<Window, String> {
    let name = body["name"].as_str().unwrap_or("").trim().to_string();
    if name.is_empty() || name.len() > 80 {
        return Err("name: 1-80 characters".into());
    }
    let selector: BTreeMap<String, String> = match body.get("selector") {
        None | Some(Value::Null) => BTreeMap::new(),
        Some(v) => {
            serde_json::from_value(v.clone()).map_err(|_| "selector: {label: value}".to_string())?
        }
    };
    let offset_min = match &body["offset"] {
        Value::Null => 0,
        Value::String(s) => parse_offset(s.trim()).ok_or("offset: like +03:00 or -05:30")?,
        _ => return Err("offset: like +03:00 or -05:30".into()),
    };
    let raw = body["slots"].as_array().ok_or("slots: a list of ranges")?;
    if raw.is_empty() || raw.len() > MAX_SLOTS {
        return Err(format!("slots: 1-{MAX_SLOTS} ranges"));
    }
    let mut slots = Vec::new();
    for s in raw {
        let mut days = Vec::new();
        for d in s["days"].as_array().ok_or("days: a list like [\"mon\"]")? {
            let i = match d {
                Value::String(x) => DAYS.iter().position(|n| x.eq_ignore_ascii_case(n)),
                Value::Number(n) => n.as_u64().filter(|n| *n < 7).map(|n| n as usize),
                _ => None,
            }
            .ok_or_else(|| format!("days: unknown day {d}"))?;
            if !days.contains(&(i as u8)) {
                days.push(i as u8);
            }
        }
        days.sort();
        let t = |k: &str| {
            s[k].as_str()
                .and_then(parse_time)
                .ok_or_else(|| format!("{k}: HH:MM"))
        };
        let (start, end) = (t("start")?, t("end")?);
        if days.is_empty() || start == end || start >= 1440 {
            return Err("each range needs days and a start other than its end".into());
        }
        slots.push(Slot { days, start, end });
    }
    Ok(Window {
        id: format!("w{}", store::hex(&store::random(5))),
        name,
        selector,
        offset_min,
        slots,
        created: now,
        created_by: who.to_string(),
    })
}

impl App {
    fn window_view(&self, w: &Window, now: u64) -> Value {
        let devices = self.store.read(|d| {
            d.devices
                .values()
                .filter(|x| !x.revoked && w.selects(x))
                .count()
        });
        let slots: Vec<Value> = w
            .slots
            .iter()
            .map(|s| {
                json!({"days": s.days.iter().map(|d| DAYS[*d as usize % 7]).collect::<Vec<_>>(),
                       "start": fmt_time(s.start), "end": fmt_time(s.end)})
            })
            .collect();
        json!({"id": w.id, "name": w.name, "selector": w.selector,
               "offset": fmt_offset(w.offset_min), "slots": slots,
               "created": w.created, "created_by": w.created_by,
               "open": w.open(now), "opens_in": w.opens_in(now), "devices": devices})
    }

    pub fn window_api(
        &self,
        m: &str,
        rest: &[&str],
        req: &Request,
        caller: &Caller,
    ) -> Option<Response> {
        let now = self.now();
        Some(match (m, rest) {
            ("GET", ["windows"]) => {
                let mut list: Vec<Window> =
                    self.store.read(|d| d.windows.values().cloned().collect());
                list.sort_by(|a, b| a.name.cmp(&b.name));
                let list: Vec<Value> = list.iter().map(|w| self.window_view(w, now)).collect();
                Response::json(200, &json!({ "windows": list }))
            }
            ("POST", ["windows"]) => {
                let body = serde_json::from_slice::<Value>(&req.body).unwrap_or(Value::Null);
                match from_body(&body, caller.name(), now) {
                    Ok(w) => {
                        let v = self.window_view(&w, now);
                        let msg = format!("maintenance window {} added", w.name);
                        let r = self.store.update(|tx| {
                            tx.put(w)?;
                            tx.event("window.create", "", caller.name(), msg);
                            Ok::<_, String>(())
                        });
                        match r {
                            Ok(()) => Response::json(201, &v),
                            Err(e) => Response::error(500, "store", &e),
                        }
                    }
                    Err(e) => Response::error(400, "bad_window", &e),
                }
            }
            ("DELETE", ["windows", id]) => {
                let r = self.store.update(|tx| {
                    let w = tx.remove::<Window>(id).ok()??;
                    tx.event(
                        "window.delete",
                        "",
                        caller.name(),
                        format!("maintenance window {} deleted", w.name),
                    );
                    Some(())
                });
                match r {
                    Some(()) => Response::new(204, "text/plain", ""),
                    None => Response::error(404, "not_found", "no such window"),
                }
            }
            (_, ["windows", ..]) => {
                Response::error(405, "method_not_allowed", "method not allowed")
            }
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(body: Value) -> Window {
        from_body(&body, "t", 0).unwrap()
    }

    /// Unix time of a UTC date: 2026-12-07 is a Monday.
    fn at(day: u64, h: u64, m: u64) -> u64 {
        // 2026-12-07T00:00:00Z
        1_796_601_600 + day * 86_400 + h * 3600 + m * 60
    }

    #[test]
    fn the_weekday_and_the_range_decide() {
        assert_eq!(
            (1_796_601_600 / 86_400 + 3) % 7,
            0,
            "2026-12-07 is a Monday"
        );
        let x = w(
            json!({"name": "day", "slots": [{"days": ["tue", "thu"], "start": "09:00", "end": "17:00"}]}),
        );
        assert!(!x.open(at(0, 10, 0)), "Monday");
        assert!(x.open(at(1, 9, 0)), "Tuesday 09:00, the start is in");
        assert!(x.open(at(1, 16, 59)));
        assert!(!x.open(at(1, 17, 0)), "the end is out");
        assert!(x.open(at(3, 12, 0)), "Thursday");
        assert_eq!(x.opens_in(at(1, 17, 0)), Some(40 * 3600), "Thursday 09:00");
    }

    #[test]
    fn a_range_past_midnight_belongs_to_the_day_it_starts() {
        let x = w(
            json!({"name": "night", "slots": [{"days": ["fri"], "start": "22:00", "end": "04:00"}]}),
        );
        assert!(!x.open(at(4, 21, 59)), "Friday before");
        assert!(x.open(at(4, 23, 0)), "Friday night");
        assert!(x.open(at(5, 3, 59)), "Saturday early: Friday's range");
        assert!(!x.open(at(5, 4, 0)));
        assert!(!x.open(at(5, 23, 0)), "Saturday night is not in");
        assert!(!x.open(at(4, 2, 0)), "Friday early: Thursday's range, none");
        // Sunday night into Monday wraps the week.
        let s = w(
            json!({"name": "sun", "slots": [{"days": ["sun"], "start": "23:00", "end": "01:00"}]}),
        );
        assert!(s.open(at(7, 0, 30)), "next Monday 00:30");
        assert!(s.open(at(6, 23, 30)));
    }

    #[test]
    fn the_offset_moves_the_window() {
        // 02:00-04:00 at +03:00 is 23:00-01:00 UTC the day before.
        let x = w(json!({"name": "ist", "offset": "+03:00",
                         "slots": [{"days": ["tue"], "start": "02:00", "end": "04:00"}]}));
        assert_eq!(x.offset_min, 180);
        assert!(
            x.open(at(0, 23, 30)),
            "Monday 23:30 UTC = Tuesday 02:30 local"
        );
        assert!(!x.open(at(1, 2, 30)), "Tuesday 02:30 UTC = 05:30 local");
        let y = w(json!({"name": "ny", "offset": "-05:30",
                         "slots": [{"days": [0], "start": "00:00", "end": "24:00"}]}));
        assert!(y.open(at(0, 5, 30)) && !y.open(at(0, 5, 29)));
    }

    #[test]
    fn bad_windows_are_refused() {
        for b in [
            json!({"name": "", "slots": [{"days": ["mon"], "start": "01:00", "end": "02:00"}]}),
            json!({"name": "a", "slots": []}),
            json!({"name": "a", "slots": [{"days": ["xyz"], "start": "01:00", "end": "02:00"}]}),
            json!({"name": "a", "slots": [{"days": ["mon"], "start": "25:00", "end": "02:00"}]}),
            json!({"name": "a", "slots": [{"days": ["mon"], "start": "02:00", "end": "02:00"}]}),
            json!({"name": "a", "slots": [{"days": [], "start": "01:00", "end": "02:00"}]}),
            json!({"name": "a", "offset": "+15:00", "slots": [{"days": ["mon"], "start": "01:00", "end": "02:00"}]}),
            json!({"name": "a", "offset": "3", "slots": [{"days": ["mon"], "start": "01:00", "end": "02:00"}]}),
        ] {
            assert!(from_body(&b, "t", 0).is_err(), "{b}");
        }
    }

    #[test]
    fn a_device_no_window_selects_is_always_allowed() {
        let mut data = Data::default();
        let dev = |labels: Value| -> Device {
            serde_json::from_value(
                json!({"id": "d", "name": "d", "public_key": "", "enrolled": 0,
                                          "labels": labels}),
            )
            .unwrap()
        };
        let mut x = w(json!({"name": "a", "selector": {"site": "a"},
                             "slots": [{"days": ["mon"], "start": "01:00", "end": "02:00"}]}));
        x.id = "w1".into();
        data.windows.insert(x.id.clone(), x.clone());
        let a = dev(json!({"site": "a"}));
        let b = dev(json!({"site": "b"}));
        assert!(allowed(&data, &b, at(0, 12, 0)));
        assert!(!allowed(&data, &a, at(0, 12, 0)));
        assert!(allowed(&data, &a, at(0, 1, 30)));
        // Two windows: either one open is enough.
        x.id = "w2".into();
        x.slots[0].start = 11 * 60;
        x.slots[0].end = 13 * 60;
        data.windows.insert(x.id.clone(), x);
        assert!(allowed(&data, &a, at(0, 12, 0)));
    }
}
