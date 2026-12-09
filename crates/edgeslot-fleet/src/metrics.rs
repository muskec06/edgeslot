//! Per-device metrics from heartbeats (faz-21/01): memory, plugin restarts
//! and how many plugins run or have a problem, in two rings a device: the
//! last 6 hours a minute apart and the last 24 hours five minutes apart.
//! Memory only: a restarted server starts empty (D-148).

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use serde_json::{json, Value};

/// The fine ring: one point a minute for 6 hours.
pub const FINE: (u64, usize) = (60, 360);
/// The coarse ring: one point every five minutes for 24 hours.
pub const COARSE: (u64, usize) = (300, 288);

/// One point; 16 bytes, so 5000 devices keep both rings in about 52 MB.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Point {
    /// Start of the point's interval (seconds since the epoch).
    time: u32,
    mem_kb: u32,
    /// Sum of the plugins' restart counters at the end of the interval.
    restarts: u32,
    running: u16,
    problems: u16,
}

#[derive(Debug, Default)]
struct Series {
    fine: VecDeque<Point>,
    coarse: VecDeque<Point>,
}

fn put(ring: &mut VecDeque<Point>, (step, cap): (u64, usize), now: u64, mut p: Point) {
    p.time = (now - now % step) as u32;
    match ring.back_mut() {
        // The latest heartbeat of an interval stands for it; memory keeps
        // its peak.
        Some(last) if last.time == p.time => {
            p.mem_kb = p.mem_kb.max(last.mem_kb);
            *last = p;
        }
        _ => ring.push_back(p),
    }
    while ring.len() > cap {
        ring.pop_front();
    }
}

#[derive(Debug, Default)]
pub struct Metrics {
    series: Mutex<HashMap<String, Series>>,
}

impl Metrics {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Series>> {
        self.series.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Records a heartbeat body (`mem_kb`, `plugins[].state|restarts`).
    pub fn record(&self, id: &str, now: u64, status: &Value) {
        let plugins = status["plugins"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let state = |p: &Value| p["state"].as_str().unwrap_or("").to_string();
        let p = Point {
            time: 0,
            mem_kb: status["mem_kb"].as_u64().unwrap_or(0).min(u32::MAX as u64) as u32,
            restarts: plugins
                .iter()
                .map(|p| p["restarts"].as_u64().unwrap_or(0))
                .sum::<u64>()
                .min(u32::MAX as u64) as u32,
            running: plugins.iter().filter(|p| state(p) == "running").count() as u16,
            problems: plugins
                .iter()
                .filter(|p| matches!(state(p).as_str(), "failed" | "backoff"))
                .count() as u16,
        };
        let mut all = self.lock();
        let s = all.entry(id.to_string()).or_default();
        put(&mut s.fine, FINE, now, p);
        put(&mut s.coarse, COARSE, now, p);
    }

    pub fn forget(&self, id: &str) {
        self.lock().remove(id);
    }

    /// The points of the last `span` seconds: from the fine ring up to 6
    /// hours, else the coarse one. `restarts` is the count in each
    /// interval (a counter that went down, a restarted agent, counts 0).
    pub fn view(&self, id: &str, span: u64, now: u64) -> Value {
        let all = self.lock();
        let (step, ring) = match all.get(id) {
            Some(s) if span <= FINE.0 * FINE.1 as u64 => (FINE.0, &s.fine),
            Some(s) => (COARSE.0, &s.coarse),
            None => (if span <= 21600 { FINE.0 } else { COARSE.0 }, &EMPTY),
        };
        let since = now.saturating_sub(span);
        let mut prev: Option<u32> = None;
        let points: Vec<Value> = ring
            .iter()
            .filter_map(|p| {
                let delta = prev.map_or(0, |r| p.restarts.saturating_sub(r));
                prev = Some(p.restarts);
                (p.time as u64 + step > since).then(|| {
                    json!({"time": p.time, "mem_kb": p.mem_kb, "restarts": delta,
                           "running": p.running, "problems": p.problems})
                })
            })
            .collect();
        json!({ "step": step, "span": span, "points": points })
    }

    /// Memory of the last hour, oldest first (the device list's trend).
    pub fn trend(&self, id: &str, now: u64) -> Vec<u32> {
        let since = now.saturating_sub(3600);
        self.lock()
            .get(id)
            .map(|s| {
                s.fine
                    .iter()
                    .filter(|p| p.time as u64 >= since)
                    .map(|p| p.mem_kb)
                    .collect()
            })
            .unwrap_or_default()
    }
}

static EMPTY: VecDeque<Point> = VecDeque::new();

#[cfg(test)]
mod tests {
    use super::*;

    fn beat(mem: u64, restarts: u64, state: &str) -> Value {
        json!({"mem_kb": mem, "plugins": [
            {"name": "a", "state": "running", "restarts": 0},
            {"name": "b", "state": state, "restarts": restarts}]})
    }

    #[test]
    fn rings_keep_the_peak_and_count_restarts_per_interval() {
        let m = Metrics::default();
        let t0: u64 = 1_799_999_700; // a multiple of 300
        m.record("d1", t0, &beat(1000, 2, "running"));
        m.record("d1", t0 + 30, &beat(3000, 2, "running"));
        m.record("d1", t0 + 59, &beat(2000, 2, "running"));
        m.record("d1", t0 + 60, &beat(2500, 5, "backoff"));
        let v = m.view("d1", 3600, t0 + 60);
        assert_eq!(v["step"], 60);
        let p = v["points"].as_array().unwrap();
        assert_eq!(p.len(), 2);
        assert_eq!(p[0]["mem_kb"], 3000);
        assert_eq!(p[0]["restarts"], 0);
        assert_eq!(p[1]["restarts"], 3);
        assert_eq!(p[1]["running"], 1);
        assert_eq!(p[1]["problems"], 1);
        // Both minutes fall in one five-minute point.
        let v = m.view("d1", 86400, t0 + 60);
        assert_eq!(v["step"], 300);
        assert_eq!(v["points"].as_array().unwrap().len(), 1);
        // A counter going down (the agent restarted) is not negative.
        m.record("d1", t0 + 120, &beat(2500, 0, "running"));
        let v = m.view("d1", 3600, t0 + 120);
        assert_eq!(v["points"][2]["restarts"], 0);
        assert_eq!(m.trend("d1", t0 + 120), vec![3000, 2500, 2500]);
        assert_eq!(m.view("nobody", 3600, t0)["points"], json!([]));
    }

    #[test]
    fn rings_are_bounded() {
        let m = Metrics::default();
        let t0 = 1_800_000_000;
        for k in 0..3000 {
            m.record("d", t0 + k * 60, &beat(1, 0, "running"));
        }
        let all = m.lock();
        assert_eq!(all["d"].fine.len(), FINE.1);
        assert_eq!(all["d"].coarse.len(), COARSE.1);
        assert_eq!(std::mem::size_of::<Point>(), 16);
    }
}
