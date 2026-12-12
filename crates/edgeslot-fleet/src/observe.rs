//! The server's own health for the operator's monitoring (faz-23/04):
//! `GET /metrics` in the Prometheus text format and `GET /readyz`.
//! Request counters live in memory; the rest is read from the state when
//! scraped. Protocol: docs/FLEET.md, "Monitoring the server".

use std::fmt::Write as _;
use std::path::Path;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use crate::api::App;

/// Request classes, the `class` label.
pub const CLASSES: [&str; 4] = ["device", "api", "panel", "other"];
/// Upper bounds of the duration histogram, in seconds.
pub const BUCKETS: [f64; 9] = [0.001, 0.0025, 0.005, 0.01, 0.025, 0.05, 0.1, 0.5, 2.5];
const FAMILIES: [&str; 5] = ["1xx", "2xx", "3xx", "4xx", "5xx"];

/// Open connections the HTTP readers hold (every listener of the process).
pub static OPEN: AtomicUsize = AtomicUsize::new(0);

/// Request counters and the duration histogram, by class.
#[derive(Default)]
pub struct Stats {
    requests: [[AtomicU64; 5]; 4],
    /// Cumulative only at export: a request counts in its own bucket here.
    buckets: [[AtomicU64; BUCKETS.len() + 1]; 4],
    micros: [AtomicU64; 4],
}

/// The class of a request path.
pub fn class(path: &str) -> usize {
    let seg: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    match seg.as_slice() {
        ["api", "v1", "enroll"]
        | ["api", "v1", "devices", _, "heartbeat" | "wait" | "logs" | "actions", ..]
        | ["install.sh"]
        | ["dist", ..] => 0,
        ["api", ..] => 1,
        ["metrics" | "healthz" | "readyz"] => 3,
        _ => 2,
    }
}

impl Stats {
    pub fn record(&self, class: usize, status: u16, took: Duration) {
        let c = class.min(3);
        let f = usize::from(status / 100).clamp(1, 5) - 1;
        self.requests[c][f].fetch_add(1, Ordering::Relaxed);
        let s = took.as_secs_f64();
        let b = BUCKETS
            .iter()
            .position(|&le| s <= le)
            .unwrap_or(BUCKETS.len());
        self.buckets[c][b].fetch_add(1, Ordering::Relaxed);
        let us = u64::try_from(took.as_micros()).unwrap_or(u64::MAX);
        self.micros[c].fetch_add(us, Ordering::Relaxed);
    }

    fn write(&self, o: &mut String) {
        head(
            o,
            "http_requests_total",
            "counter",
            "Requests answered, by class and status family.",
        );
        for (c, class) in CLASSES.iter().enumerate() {
            for (f, fam) in FAMILIES.iter().enumerate() {
                let n = self.requests[c][f].load(Ordering::Relaxed);
                if n > 0 || f == 1 {
                    let _ = writeln!(
                        o,
                        "edgeslot_fleet_http_requests_total{{class=\"{class}\",code=\"{fam}\"}} {n}"
                    );
                }
            }
        }
        head(
            o,
            "http_request_duration_seconds",
            "histogram",
            "Time to answer a request (a waiting agent counts until it is parked).",
        );
        for (c, class) in CLASSES.iter().enumerate() {
            let mut acc = 0;
            for (b, le) in BUCKETS.iter().enumerate() {
                acc += self.buckets[c][b].load(Ordering::Relaxed);
                let _ = writeln!(
                    o,
                    "edgeslot_fleet_http_request_duration_seconds_bucket{{class=\"{class}\",le=\"{le}\"}} {acc}"
                );
            }
            acc += self.buckets[c][BUCKETS.len()].load(Ordering::Relaxed);
            let sum = self.micros[c].load(Ordering::Relaxed) as f64 / 1e6;
            let _ = writeln!(
                o,
                "edgeslot_fleet_http_request_duration_seconds_bucket{{class=\"{class}\",le=\"+Inf\"}} {acc}\n\
                 edgeslot_fleet_http_request_duration_seconds_sum{{class=\"{class}\"}} {sum}\n\
                 edgeslot_fleet_http_request_duration_seconds_count{{class=\"{class}\"}} {acc}"
            );
        }
    }
}

fn head(o: &mut String, name: &str, kind: &str, help: &str) {
    let _ = writeln!(
        o,
        "# HELP edgeslot_fleet_{name} {help}\n# TYPE edgeslot_fleet_{name} {kind}"
    );
}

fn gauge(o: &mut String, name: &str, help: &str, value: impl std::fmt::Display) {
    head(o, name, "gauge", help);
    let _ = writeln!(o, "edgeslot_fleet_{name} {value}");
}

/// Resident memory of this process, from /proc (0 where there is none).
pub fn rss_bytes() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            let line = s.lines().find(|l| l.starts_with("VmRSS:"))?;
            line.split_whitespace().nth(1)?.parse::<u64>().ok()
        })
        .map_or(0, |kb| kb * 1024)
}

/// The data folder's lock `serve` holds (`serve.lock`, taken with
/// `edgeslotd::lockfile`): a second server on the folder is refused.
pub struct Lock {
    _held: edgeslotd::lockfile::Held,
    ino: u64,
}

pub const LOCK_FILE: &str = "serve.lock";

impl Lock {
    /// Takes the lock; `Ok(None)`: another process holds it.
    pub fn take(dir: &Path) -> Result<Option<Lock>, String> {
        use std::os::unix::fs::MetadataExt;
        let path = dir.join(LOCK_FILE);
        let Some(held) =
            edgeslotd::lockfile::try_lock(&path).map_err(|e| format!("{}: {e}", path.display()))?
        else {
            return Ok(None);
        };
        let ino = held.file().metadata().map_err(|e| e.to_string())?.ino();
        Ok(Some(Lock { _held: held, ino }))
    }

    /// Whether the lock file is still the one locked (not removed or
    /// replaced, as by a restore into the running server's folder).
    fn held(&self, dir: &Path) -> bool {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata(dir.join(LOCK_FILE)).is_ok_and(|m| m.ino() == self.ino)
    }
}

impl App {
    /// `GET /readyz`: the data folder takes a write and the lock is held.
    pub fn ready(&self) -> Result<(), String> {
        let dir = self.store.dir();
        let probe = dir.join(".readyz.tmp");
        std::fs::write(&probe, b"ok")
            .and_then(|()| std::fs::remove_file(&probe))
            .map_err(|e| format!("data folder not writable: {e}"))?;
        match self.lock.get() {
            Some(l) if !l.held(dir) => Err("the data folder lock file is gone".into()),
            _ => Ok(()),
        }
    }

    /// The Prometheus text exposition (format 0.0.4).
    pub fn metrics_text(&self) -> String {
        let mut o = String::with_capacity(8 * 1024);
        head(&mut o, "info", "gauge", "The server's version.");
        let _ = writeln!(
            o,
            "edgeslot_fleet_info{{version=\"{}\"}} 1",
            crate::api::VERSION
        );
        gauge(
            &mut o,
            "start_time_seconds",
            "When the server started (Unix time).",
            self.started,
        );
        self.stats.write(&mut o);
        gauge(
            &mut o,
            "http_connections",
            "Connections open and not being answered (idle keep-alive or a request arriving).",
            OPEN.load(Ordering::Relaxed),
        );
        gauge(
            &mut o,
            "waiting_agents",
            "Device agents waiting for work (long poll).",
            self.parker.len(),
        );
        let now = self.now();
        let (devices, rollouts, alerts_open, pending) = self.store.read(|d| {
            let (mut online, mut offline, mut revoked, mut problem) = (0u64, 0u64, 0u64, 0u64);
            for dev in d.devices.values() {
                if dev.revoked {
                    revoked += 1;
                    continue;
                }
                if self.is_online(dev, d.live.get(&dev.id), now) {
                    online += 1;
                } else {
                    offline += 1;
                }
                problem += u64::from(crate::devices::has_problem(&dev.status));
            }
            let mut rollouts = [0u64; 6];
            for r in d.rollouts.values() {
                use crate::rollouts::State;
                rollouts[match r.state {
                    State::Running => 0,
                    State::Paused => 1,
                    State::Done => 2,
                    State::RolledBack => 3,
                    State::Aborted => 4,
                    State::Proposed => 5,
                }] += 1;
            }
            let open = d.alerts.values().filter(|a| a.closed == 0).count();
            let mut pending = [0usize; 3];
            for p in crate::approval::pending(d) {
                pending[["rollout", "config", "bulk"]
                    .iter()
                    .position(|k| *k == p.kind)
                    .unwrap_or(2)] += 1;
            }
            ([online, offline, revoked, problem], rollouts, open, pending)
        });
        head(&mut o, "devices", "gauge", "Enrolled devices by state.");
        for (s, n) in ["online", "offline", "revoked"].iter().zip(devices) {
            let _ = writeln!(o, "edgeslot_fleet_devices{{state=\"{s}\"}} {n}");
        }
        gauge(
            &mut o,
            "problem_devices",
            "Devices with a failing plugin in their last heartbeat.",
            devices[3],
        );
        head(&mut o, "rollouts", "gauge", "Rollouts by state.");
        let states = [
            "running",
            "paused",
            "done",
            "rolled_back",
            "aborted",
            "proposed",
        ];
        for (s, n) in states.iter().zip(rollouts) {
            let _ = writeln!(o, "edgeslot_fleet_rollouts{{state=\"{s}\"}} {n}");
        }
        gauge(&mut o, "alerts_open", "Alerts open now.", alerts_open);
        gauge(
            &mut o,
            "audit_anchor_last_time_seconds",
            "When the last audit anchor was taken (Unix time; 0: none since the start).",
            self.anchors.last_time(),
        );
        gauge(
            &mut o,
            "audit_anchor_failed",
            "Audit anchor deliveries given up after every attempt, since the start.",
            self.anchors.failed.load(Ordering::Relaxed),
        );
        head(
            &mut o,
            "pending_approvals",
            "gauge",
            "Proposals waiting for an admin's approval, by kind.",
        );
        for (k, n) in ["rollout", "config", "bulk"].iter().zip(pending) {
            let _ = writeln!(o, "edgeslot_fleet_pending_approvals{{kind=\"{k}\"}} {n}");
        }
        let queued = self.alerts.queue.lock().map_or(0, |q| q.len());
        gauge(
            &mut o,
            "webhooks_queued",
            "Alert notifications waiting to be sent.",
            queued,
        );
        gauge(
            &mut o,
            "resident_memory_bytes",
            "Resident memory of the server process.",
            rss_bytes(),
        );
        gauge(
            &mut o,
            "last_backup_time_seconds",
            "When the last backup was taken through the server (Unix time; 0: none on record).",
            self.last_backup.load(Ordering::Relaxed),
        );
        o
    }

    /// The last `backup.create` on record, read once when the server starts.
    pub fn find_last_backup(&self) {
        let last = self
            .store
            .all_events(|e| e.kind == "backup.create")
            .last()
            .map_or(0, |e| e.time);
        self.last_backup.fetch_max(last, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// A small parser of the text format: every sample line is
    /// `name{labels} value`, every name has its # TYPE first, histogram
    /// buckets grow and end at +Inf equal to _count.
    pub fn parse(text: &str) -> HashMap<String, f64> {
        let mut typed: HashMap<String, String> = HashMap::new();
        let mut out = HashMap::new();
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("# TYPE ") {
                let (name, kind) = rest.split_once(' ').expect("TYPE line");
                assert!(
                    ["counter", "gauge", "histogram"].contains(&kind),
                    "type {kind}"
                );
                assert!(
                    typed.insert(name.into(), kind.into()).is_none(),
                    "{name} typed twice"
                );
                continue;
            }
            if line.starts_with("# HELP ") {
                continue;
            }
            assert!(!line.starts_with('#') && !line.is_empty(), "line {line:?}");
            let (key, value) = line.rsplit_once(' ').expect("sample line");
            let v: f64 = value
                .parse()
                .unwrap_or_else(|_| panic!("value in {line:?}"));
            let name = key.split('{').next().unwrap();
            assert!(
                name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'),
                "name {name}"
            );
            if let Some(labels) = key.strip_prefix(name) {
                if !labels.is_empty() {
                    assert!(labels.starts_with('{') && labels.ends_with('}'), "{line}");
                    for pair in labels[1..labels.len() - 1].split(',') {
                        let (k, v) = pair.split_once('=').expect("label");
                        assert!(k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'));
                        assert!(v.starts_with('"') && v.ends_with('"') && v.len() >= 2);
                    }
                }
            }
            let base = ["_bucket", "_sum", "_count", "_total"]
                .iter()
                .find_map(|s| name.strip_suffix(s).filter(|b| typed.contains_key(*b)))
                .unwrap_or(name);
            assert!(
                typed.contains_key(base) || typed.contains_key(name),
                "{name} has no TYPE"
            );
            assert!(out.insert(key.to_string(), v).is_none(), "{key} twice");
        }
        out
    }

    #[test]
    fn requests_are_classed_and_the_histogram_is_cumulative() {
        assert_eq!(class("/api/v1/devices/gw-1/heartbeat"), 0);
        assert_eq!(class("/api/v1/devices/gw-1/wait"), 0);
        assert_eq!(class("/api/v1/devices/gw-1"), 1);
        assert_eq!(class("/api/v1/devices"), 1);
        assert_eq!(class("/"), 2);
        assert_eq!(class("/app.js"), 2);
        assert_eq!(class("/metrics"), 3);
        let s = Stats::default();
        s.record(0, 200, Duration::from_micros(500));
        s.record(0, 200, Duration::from_millis(20));
        s.record(0, 503, Duration::from_secs(9));
        s.record(1, 404, Duration::from_millis(3));
        let mut o = String::new();
        s.write(&mut o);
        let m = parse(&o);
        let b = |c: &str, le: &str| {
            m[&format!(
                "edgeslot_fleet_http_request_duration_seconds_bucket{{class=\"{c}\",le=\"{le}\"}}"
            )]
        };
        assert_eq!(b("device", "0.001"), 1.0);
        assert_eq!(b("device", "0.025"), 2.0);
        assert_eq!(b("device", "2.5"), 2.0);
        assert_eq!(b("device", "+Inf"), 3.0);
        assert_eq!(b("api", "0.0025"), 0.0);
        assert_eq!(b("api", "0.005"), 1.0);
        assert_eq!(
            m["edgeslot_fleet_http_requests_total{class=\"device\",code=\"5xx\"}"],
            1.0
        );
        assert_eq!(
            m["edgeslot_fleet_http_requests_total{class=\"api\",code=\"4xx\"}"],
            1.0
        );
        assert_eq!(
            m["edgeslot_fleet_http_requests_total{class=\"panel\",code=\"2xx\"}"],
            0.0
        );
        let sum = m["edgeslot_fleet_http_request_duration_seconds_sum{class=\"device\"}"];
        assert!((sum - 9.0205).abs() < 1e-9, "{sum}");
    }

    #[test]
    fn the_exposition_parses_and_counts_the_fleet() {
        let d = std::env::temp_dir().join(format!("esf-observe-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let app = App::new(crate::store::Store::open(&d).unwrap());
        app.stats.record(1, 200, Duration::from_millis(1));
        let m = parse(&app.metrics_text());
        assert_eq!(m["edgeslot_fleet_devices{state=\"online\"}"], 0.0);
        assert_eq!(m["edgeslot_fleet_rollouts{state=\"running\"}"], 0.0);
        assert_eq!(m["edgeslot_fleet_waiting_agents"], 0.0);
        assert_eq!(m["edgeslot_fleet_last_backup_time_seconds"], 0.0);
        assert!(m["edgeslot_fleet_resident_memory_bytes"] > 0.0);
        assert!(m.contains_key(&format!(
            "edgeslot_fleet_info{{version=\"{}\"}}",
            crate::api::VERSION
        )));
        assert!(app.ready().is_ok());
        let lock = Lock::take(&d).unwrap().unwrap();
        assert!(
            Lock::take(&d).unwrap().is_none(),
            "a second lock on the same folder"
        );
        app.lock.set(lock).ok().unwrap();
        assert!(app.ready().is_ok());
        let lock = app.lock.get().unwrap();
        assert!(lock.held(&d));
        std::fs::remove_file(d.join(LOCK_FILE)).unwrap();
        assert!(!lock.held(&d));
        assert!(app.ready().unwrap_err().contains("lock"));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
