//! Per-device metrics from heartbeats (faz-21/01): memory, plugin restarts
//! and how many plugins run or have a problem, in two rings a device: the
//! last 6 hours a minute apart and the last 24 hours five minutes apart.
//! In memory, written to `history.bin` (history.rs, faz-23/05, D-169).
//!
//! Field data history (faz-22/04): the numbers of a device's `preview`
//! (D-152), one value every five minutes for 24 hours, at most
//! [`PREVIEW_KEYS`] keys a device: 1.2 KB a key (D-157).

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};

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

#[derive(Debug, Default, Clone)]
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

/// Field data history: keys a device keeps, the first in plugin and key
/// name order (the rest are shown live but not recorded). 8 keep 10 000
/// devices under about 150 MB more (x86, faz-22/04).
pub const PREVIEW_KEYS: usize = 8;
/// Five minutes apart, 24 hours.
pub const PREVIEW_STEP: u64 = 300;
const PREVIEW_SLOTS: usize = 288;

/// One key's last 24 hours: slot `(t / step) % 288` holds the latest value
/// written in the five minutes starting at `t`; NaN where none was.
#[derive(Debug, Clone)]
struct Ring {
    /// Start of the newest slot written (0: none yet).
    last: u64,
    vals: Box<[f32; PREVIEW_SLOTS]>,
}

impl Ring {
    fn new() -> Self {
        Ring {
            last: 0,
            vals: Box::new([f32::NAN; PREVIEW_SLOTS]),
        }
    }

    fn idx(t: u64) -> usize {
        (t / PREVIEW_STEP) as usize % PREVIEW_SLOTS
    }

    fn put(&mut self, time: u64, v: f32) {
        let slot = time - time % PREVIEW_STEP;
        if slot < self.last {
            return; // older than what the ring has: a clock went back
        }
        if self.last != 0 {
            // Empty the slots skipped since the newest one.
            let gap = ((slot - self.last) / PREVIEW_STEP).min(PREVIEW_SLOTS as u64);
            for k in 1..gap {
                self.vals[Self::idx(self.last + k * PREVIEW_STEP)] = f32::NAN;
            }
        }
        self.vals[Self::idx(slot)] = v;
        self.last = slot;
    }

    /// `(time, value)` of the slots after `since`, oldest first.
    fn points(&self, since: u64) -> Vec<(u64, f32)> {
        if self.last == 0 {
            return Vec::new();
        }
        (0..PREVIEW_SLOTS as u64)
            .rev()
            .filter_map(|k| self.last.checked_sub(k * PREVIEW_STEP))
            .filter(|&t| t + PREVIEW_STEP > since)
            .map(|t| (t, self.vals[Self::idx(t)]))
            .filter(|(_, v)| !v.is_nan())
            .collect()
    }
}

/// A device's field data: rings by (plugin, key), and the time of the last
/// preview of each plugin (a value the plugin did not write again is not
/// recorded again).
#[derive(Debug, Default, Clone)]
struct Field {
    rings: HashMap<(String, String), Ring>,
    written: HashMap<String, u64>,
}

#[derive(Debug, Default)]
pub struct Metrics {
    series: Mutex<HashMap<String, Series>>,
    field: Mutex<HashMap<String, Field>>,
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
        self.field_lock().remove(id);
    }

    fn field_lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Field>> {
        self.field.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Records the numbers of a cleaned `preview` (`{plugin: {values,
    /// time}}`) at the time the plugin wrote them, at most `now`. A plugin
    /// whose `time` did not move (it stopped writing) adds nothing.
    pub fn record_preview(&self, id: &str, now: u64, preview: &Value) {
        let Some(plugins) = preview.as_object() else {
            return;
        };
        let mut all = self.field_lock();
        let f = all.entry(id.to_string()).or_default();
        for (plugin, p) in plugins {
            let time = p["time"].as_u64().unwrap_or(0).min(now);
            if time == 0 || f.written.get(plugin).is_some_and(|&w| time <= w) {
                continue;
            }
            f.written.insert(plugin.clone(), time);
            for (key, v) in p["values"].as_object().into_iter().flatten() {
                let Some(x) = v.as_f64().filter(|x| x.is_finite()) else {
                    continue;
                };
                let k = (plugin.clone(), key.clone());
                if !f.rings.contains_key(&k) && f.rings.len() >= PREVIEW_KEYS {
                    continue;
                }
                f.rings
                    .entry(k)
                    .or_insert_with(Ring::new)
                    .put(time, x as f32);
            }
        }
    }

    /// One key's field data of the last `span` seconds (at most 24 hours).
    pub fn preview_view(&self, id: &str, plugin: &str, key: &str, span: u64, now: u64) -> Value {
        let since = now.saturating_sub(span.min(PREVIEW_STEP * PREVIEW_SLOTS as u64));
        let all = self.field_lock();
        let points: Vec<Value> = all
            .get(id)
            .and_then(|f| f.rings.get(&(plugin.to_string(), key.to_string())))
            .map(|r| r.points(since))
            .unwrap_or_default()
            .into_iter()
            // f32's shortest decimal form: 230.1, not 230.10000610351562.
            .map(|(t, v)| json!({"time": t, "value": v.to_string().parse::<f64>().unwrap_or(0.0)}))
            .collect();
        json!({"step": PREVIEW_STEP, "span": span, "plugin": plugin, "key": key, "points": points})
    }

    /// Keys with history, per plugin (the panel marks them).
    pub fn preview_keys(&self, id: &str) -> Vec<(String, String)> {
        let all = self.field_lock();
        let mut keys: Vec<(String, String)> = all
            .get(id)
            .map(|f| f.rings.keys().cloned().collect())
            .unwrap_or_default();
        keys.sort();
        keys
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

/// Where [`Metrics::encode_to`] hands its bytes.
pub(crate) type Spill<'a> = dyn FnMut(&[u8]) -> Result<(), String> + 'a;

/// Encoded bytes kept before they go to [`Metrics::encode_to`]'s `out`.
pub(crate) const SPILL: usize = 1 << 20;

/// Little-endian writer for [`Metrics::encode`].
#[derive(Default)]
pub(crate) struct Enc(pub Vec<u8>);

impl Enc {
    pub fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    /// At most 65535 bytes (ids, plugin and key names are far shorter).
    pub fn str(&mut self, s: &str) {
        let b = &s.as_bytes()[..s.len().min(u16::MAX as usize)];
        self.u16(b.len() as u16);
        self.0.extend_from_slice(b);
    }
    fn points<'a>(&mut self, ring: impl Iterator<Item = &'a Point>) {
        let at = self.0.len();
        self.u32(0);
        let mut n = 0u32;
        for p in ring {
            n += 1;
            self.u32(p.time);
            self.u32(p.mem_kb);
            self.u32(p.restarts);
            self.u16(p.running);
            self.u16(p.problems);
        }
        self.0[at..at + 4].copy_from_slice(&n.to_le_bytes());
    }
}

/// The reader matching [`Enc`]: every read is bounds-checked.
pub(crate) struct Dec<'a>(pub &'a [u8]);

impl Dec<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        if self.0.len() < n {
            return Err("truncated".into());
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    pub fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(
            self.take(2)?.try_into().unwrap_or_default(),
        ))
    }
    pub fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().unwrap_or_default(),
        ))
    }
    pub fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().unwrap_or_default(),
        ))
    }
    pub fn str(&mut self) -> Result<String, String> {
        let n = self.u16()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| "bad text".to_string())
    }
    /// A count of items of at least `min` bytes each: no larger than what
    /// is left, so a damaged count cannot make a huge allocation.
    pub fn count(&mut self, min: usize) -> Result<usize, String> {
        let n = self.u32()? as usize;
        if n.saturating_mul(min.max(1)) > self.0.len() {
            return Err("count past the end".into());
        }
        Ok(n)
    }
    fn points(&mut self, (_, cap): (u64, usize)) -> Result<VecDeque<Point>, String> {
        let n = self.count(16)?;
        let mut ring = VecDeque::with_capacity(n.min(cap));
        for _ in 0..n {
            let p = Point {
                time: self.u32()?,
                mem_kb: self.u32()?,
                restarts: self.u32()?,
                running: self.u16()?,
                problems: self.u16()?,
            };
            ring.push_back(p);
        }
        while ring.len() > cap {
            ring.pop_front();
        }
        Ok(ring)
    }
}

impl Metrics {
    /// The rings as bytes (faz-23/05): devices' metrics, then their field
    /// data. With `since`, only what changed from that time on (a journal
    /// record, faz-24/03): points and field slots at or after it, which a
    /// replay puts in place of or after what it has. The maps are locked
    /// `chunk` devices at a time, so heartbeats wait at most for one
    /// chunk; returns the longest hold.
    pub(crate) fn encode(&self, e: &mut Enc, since: Option<u64>, chunk: usize) -> Duration {
        self.encode_to(e, since, chunk, SPILL, None)
            .unwrap_or(Duration::ZERO)
    }

    /// [`Metrics::encode`], handing the bytes to `out` whenever a chunk
    /// leaves `spill` or more of them ([`SPILL`]) (faz-28/01: a snapshot of 10 000
    /// devices is ~200 MB; written as it is made, one chunk is in memory).
    /// The counts are the device lists taken first: a device that went
    /// away meanwhile is written with nothing (a load keeps only enrolled
    /// devices), so no count has to be filled in afterwards.
    pub(crate) fn encode_to(
        &self,
        e: &mut Enc,
        since: Option<u64>,
        chunk: usize,
        spill_at: usize,
        mut out: Option<&mut Spill<'_>>,
    ) -> Result<Duration, String> {
        let mut spill = |e: &mut Enc| -> Result<(), String> {
            if let Some(o) = out.as_mut() {
                if e.0.len() >= spill_at {
                    o(&e.0)?;
                    e.0.clear();
                }
            }
            Ok(())
        };
        let mut longest = Duration::ZERO;
        let ids: Vec<String> = self.lock().keys().cloned().collect();
        e.u32(ids.len() as u32);
        for part in ids.chunks(chunk.max(1)) {
            // Under the lock only a copy of the chunk (faz-27/01): the
            // writer runs SCHED_IDLE and may be preempted; encoding comes
            // after the lock is let go.
            let t0 = Instant::now();
            let all = self.lock();
            let copy: Vec<(&String, Option<Series>)> =
                part.iter().map(|id| (id, all.get(id).cloned())).collect();
            drop(all);
            longest = longest.max(t0.elapsed());
            for (id, s) in &copy {
                e.str(id);
                let t = since.unwrap_or(0) as u32;
                match s {
                    Some(s) => {
                        e.points(s.fine.iter().filter(|p| p.time >= t));
                        e.points(s.coarse.iter().filter(|p| p.time >= t));
                    }
                    None => {
                        e.u32(0);
                        e.u32(0);
                    }
                }
            }
            spill(e)?;
        }

        let ids: Vec<String> = self.field_lock().keys().cloned().collect();
        e.u32(ids.len() as u32);
        for part in ids.chunks(chunk.max(1)) {
            let t0 = Instant::now();
            let all = self.field_lock();
            let copy: Vec<(&String, Field)> = part
                .iter()
                .map(|id| (id, all.get(id).cloned().unwrap_or_default()))
                .collect();
            drop(all);
            longest = longest.max(t0.elapsed());
            for (id, f) in &copy {
                e.str(id);
                e.u32(f.written.len() as u32);
                for (plugin, t) in &f.written {
                    e.str(plugin);
                    e.u64(*t);
                }
                e.u32(f.rings.len() as u32);
                for ((plugin, key), r) in &f.rings {
                    e.str(plugin);
                    e.str(key);
                    match since {
                        None => {
                            e.u64(r.last);
                            for v in r.vals.iter() {
                                e.0.extend_from_slice(&v.to_le_bytes());
                            }
                        }
                        Some(t) => {
                            let pts: Vec<(u64, f32)> =
                                r.points(t).into_iter().filter(|p| p.0 >= t).collect();
                            e.u32(pts.len() as u32);
                            for (time, v) in pts {
                                e.u64(time);
                                e.0.extend_from_slice(&v.to_le_bytes());
                            }
                        }
                    }
                }
            }
            spill(e)?;
        }
        Ok(longest)
    }

    /// Replays a journal record ([`Metrics::encode`] with `since`) over
    /// what is in memory: a point of an interval already there replaces
    /// it, an older one is left out. Applying a record twice changes
    /// nothing more.
    pub(crate) fn apply(&self, d: &mut Dec, keep: impl Fn(&str) -> bool) -> Result<(), String> {
        let mut series = Vec::new();
        for _ in 0..d.count(2 + 8)? {
            let id = d.str()?;
            series.push((id, d.points(FINE)?, d.points(COARSE)?));
        }
        let mut field = Vec::new();
        for _ in 0..d.count(2 + 8)? {
            let id = d.str()?;
            let mut written = Vec::new();
            for _ in 0..d.count(2 + 8)? {
                written.push((d.str()?, d.u64()?));
            }
            let mut rings = Vec::new();
            for _ in 0..d.count(4 + 4)? {
                let k = (d.str()?, d.str()?);
                let mut pts = Vec::new();
                for _ in 0..d.count(12)? {
                    let t = d.u64()?;
                    pts.push((
                        t,
                        f32::from_le_bytes(d.take(4)?.try_into().unwrap_or_default()),
                    ));
                }
                rings.push((k, pts));
            }
            field.push((id, written, rings));
        }
        // All of it read: now into memory.
        let merge = |ring: &mut VecDeque<Point>, (_, cap): (u64, usize), pts: VecDeque<Point>| {
            for p in pts {
                match ring.back_mut() {
                    Some(last) if last.time == p.time => *last = p,
                    Some(last) if last.time > p.time => {}
                    _ => ring.push_back(p),
                }
            }
            while ring.len() > cap {
                ring.pop_front();
            }
        };
        let mut all = self.lock();
        for (id, fine, coarse) in series {
            if keep(&id) {
                let s = all.entry(id).or_default();
                merge(&mut s.fine, FINE, fine);
                merge(&mut s.coarse, COARSE, coarse);
            }
        }
        drop(all);
        let mut all = self.field_lock();
        for (id, written, rings) in field {
            if !keep(&id) {
                continue;
            }
            let f = all.entry(id).or_default();
            for (plugin, t) in written {
                let w = f.written.entry(plugin).or_default();
                *w = (*w).max(t);
            }
            for (k, pts) in rings {
                if !f.rings.contains_key(&k) && f.rings.len() >= PREVIEW_KEYS {
                    continue;
                }
                let r = f.rings.entry(k).or_insert_with(Ring::new);
                for (t, v) in pts {
                    r.put(t, v);
                }
            }
        }
        Ok(())
    }

    /// Reads what [`Metrics::encode`] wrote, keeping the devices `keep`
    /// accepts; nothing changes unless all of it reads. Returns the number
    /// of devices with metrics and with field data.
    pub(crate) fn decode(
        &self,
        d: &mut Dec,
        keep: impl Fn(&str) -> bool,
    ) -> Result<(usize, usize), String> {
        let mut series = HashMap::new();
        for _ in 0..d.count(2 + 8)? {
            let id = d.str()?;
            let s = Series {
                fine: d.points(FINE)?,
                coarse: d.points(COARSE)?,
            };
            if keep(&id) {
                series.insert(id, s);
            }
        }
        let mut field = HashMap::new();
        for _ in 0..d.count(2 + 8)? {
            let id = d.str()?;
            let mut f = Field::default();
            for _ in 0..d.count(2 + 8)? {
                let plugin = d.str()?;
                f.written.insert(plugin, d.u64()?);
            }
            for _ in 0..d.count(4 + 8 + 4 * PREVIEW_SLOTS)? {
                let k = (d.str()?, d.str()?);
                let mut r = Ring::new();
                r.last = d.u64()?;
                for v in r.vals.iter_mut() {
                    *v = f32::from_le_bytes(d.take(4)?.try_into().unwrap_or_default());
                }
                if f.rings.len() < PREVIEW_KEYS {
                    f.rings.insert(k, r);
                }
            }
            if keep(&id) {
                field.insert(id, f);
            }
        }
        let n = (series.len(), field.len());
        *self.lock() = series;
        *self.field_lock() = field;
        Ok(n)
    }

    /// A key's field data of the last 24 hours as CSV: `time,utc,value`.
    pub fn preview_csv(&self, id: &str, plugin: &str, key: &str, now: u64) -> String {
        let since = now.saturating_sub(PREVIEW_STEP * PREVIEW_SLOTS as u64);
        let all = self.field_lock();
        let mut out = String::from("time,utc,value\n");
        let points = all
            .get(id)
            .and_then(|f| f.rings.get(&(plugin.to_string(), key.to_string())))
            .map(|r| r.points(since))
            .unwrap_or_default();
        for (t, v) in points {
            out.push_str(&format!("{t},{},{v}\n", crate::groups::utc(t)));
        }
        out
    }
}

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

    fn preview(time: u64, kwh: f64, temp: f64) -> Value {
        json!({"grid": {"time": time, "values": {"energy_kwh": kwh, "state": "ok"}},
               "meter": {"time": time, "values": {"temperature_c": temp}}})
    }

    #[test]
    fn field_data_keeps_new_values_five_minutes_apart() {
        let m = Metrics::default();
        let t0: u64 = 1_799_999_700; // a multiple of 300
        m.record_preview("d", t0 + 10, &preview(t0 + 10, 100.0, 30.0));
        // Same five minutes: the latest value stands for them.
        m.record_preview("d", t0 + 40, &preview(t0 + 40, 101.5, 31.0));
        // The plugin stopped writing: the same time adds nothing.
        m.record_preview("d", t0 + 400, &preview(t0 + 40, 999.0, 99.0));
        // Ten minutes later; a slot in between stays empty.
        m.record_preview("d", t0 + 700, &preview(t0 + 690, 104.0, 33.0));
        let v = m.preview_view("d", "grid", "energy_kwh", 86400, t0 + 700);
        assert_eq!(v["step"], 300);
        assert_eq!(
            v["points"],
            json!([{"time": t0, "value": 101.5}, {"time": t0 + 600, "value": 104.0}])
        );
        // Strings are not kept; unknown keys give no points.
        assert_eq!(
            m.preview_view("d", "grid", "state", 86400, t0)["points"],
            json!([])
        );
        assert_eq!(
            m.preview_keys("d"),
            vec![
                ("grid".into(), "energy_kwh".into()),
                ("meter".into(), "temperature_c".into())
            ]
        );
        // A span shorter than the history; then a day later the ring wrapped.
        let v = m.preview_view("d", "meter", "temperature_c", 300, t0 + 700);
        assert_eq!(v["points"], json!([{"time": t0 + 600, "value": 33.0}]));
        let later = t0 + 86400 + 600;
        m.record_preview("d", later, &preview(later, 200.0, 20.0));
        let v = m.preview_view("d", "grid", "energy_kwh", 86400, later);
        assert_eq!(v["points"], json!([{"time": later, "value": 200.0}]));
        m.forget("d");
        assert!(m.preview_keys("d").is_empty());
    }

    #[test]
    fn field_data_keys_are_bounded() {
        let m = Metrics::default();
        let values: serde_json::Map<String, Value> =
            (0..40).map(|k| (format!("k{k:02}"), json!(k))).collect();
        m.record_preview("d", 1000, &json!({"p": {"time": 900, "values": values}}));
        assert_eq!(m.preview_keys("d").len(), PREVIEW_KEYS);
        assert_eq!(std::mem::size_of::<[f32; PREVIEW_SLOTS]>(), 1152);
    }
}
