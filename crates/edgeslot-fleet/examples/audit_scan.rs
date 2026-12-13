//! The audit report's read of the event log at a large size (faz-30/05):
//! `cargo run -p edgeslot-fleet --release --example audit_scan -- [events]`.
//! Writes `events` events (default 1 000 000; 1 in 100 a proposal or a
//! decision, the rest heartbeat-like noise) into a store whose log
//! rotates late enough to keep them all, then reads the report's events
//! two ways: the old one (every line decoded, under the store lock) and
//! the new one (`Store::events_where`: lines filtered by text, read
//! outside the lock). Prints one JSON line: time, memory, and the longest
//! a writer waited for the lock meanwhile.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use edgeslot_fleet::store::{event_files, Event, Store};
use serde_json::json;

fn status_kb(key: &str) -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .unwrap_or_default()
        .lines()
        .find_map(|l| l.strip_prefix(key))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok())
        .unwrap_or(0)
}

const NEEDLES: [&str; 5] = [
    ", waiting for approval",
    ".approve\"",
    ".reject\"",
    "\"session.failed\"",
    "\"access.denied\"",
];

fn wanted(e: &Event) -> bool {
    e.message.contains(", waiting for approval")
        || e.kind.ends_with(".approve")
        || e.kind.ends_with(".reject")
        || e.kind == "session.failed"
        || e.kind == "access.denied"
}

/// Runs `f` while another thread takes the store lock every millisecond;
/// answers `f`'s result, its time and the longest wait for the lock.
fn probed<R>(store: &Arc<Store>, f: impl FnOnce() -> R) -> (R, Duration, Duration) {
    let stop = Arc::new(AtomicBool::new(false));
    let worst = Arc::new(AtomicU64::new(0));
    let (s2, st2, w2) = (store.clone(), stop.clone(), worst.clone());
    let probe = std::thread::spawn(move || {
        while !st2.load(Ordering::Relaxed) {
            let t = Instant::now();
            s2.read(|_| ());
            w2.fetch_max(t.elapsed().as_micros() as u64, Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(1));
        }
    });
    let t = Instant::now();
    let r = f();
    let took = t.elapsed();
    stop.store(true, Ordering::Relaxed);
    let _ = probe.join();
    (
        r,
        took,
        Duration::from_micros(worst.load(Ordering::Relaxed)),
    )
}

fn main() -> Result<(), String> {
    let n: usize = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(1_000_000);
    let dir = std::env::temp_dir().join(format!("es-audit-scan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = Arc::new(Store::open(&dir)?);
    let t = Instant::now();
    let mut written = 0;
    while written < n {
        store.update(|tx| {
            // Large enough that the kept files hold every event.
            tx.data.events_max = 256 << 20;
            for i in written..(written + 10_000).min(n) {
                match i % 100 {
                    0 => tx.event(
                        "rollout.propose",
                        "",
                        "ada",
                        format!("r{i}: mqtt-bridge 2.2.0 to site=izmir, waiting for approval"),
                    ),
                    50 => tx.event(
                        "rollout.approve",
                        "",
                        "bob",
                        format!("r{}: approved", i - 50),
                    ),
                    _ => tx.event(
                        "device.update",
                        &format!("d{:05}", i % 10_000),
                        "",
                        format!("version 0.0.{} reported, plugins healthy", i % 7),
                    ),
                }
            }
        });
        written = (written + 10_000).min(n);
    }
    let write_s = t.elapsed().as_secs_f64();
    let bytes: u64 = event_files(&dir)
        .iter()
        .filter_map(|p| std::fs::metadata(p).ok())
        .map(|m| m.len())
        .sum();
    let rss0 = status_kb("VmRSS:");

    // The new read first (the old one's allocations would raise the peak).
    let (new, new_t, new_wait) = probed(&store, || store.events_where(&NEEDLES, wanted));
    let rss_new = status_kb("VmHWM:");
    // The old read: every line decoded while the lock is held.
    let (old, old_t, old_wait) = probed(&store, || {
        store.read(|_| {
            let mut out = Vec::new();
            for p in event_files(&dir) {
                let text = std::fs::read_to_string(&p).unwrap_or_default();
                for line in text.lines() {
                    if let Ok(e) = serde_json::from_str::<Event>(line) {
                        if wanted(&e) {
                            out.push(e);
                        }
                    }
                }
            }
            out
        })
    });
    assert_eq!(old, new, "the two reads differ");
    println!(
        "{}",
        json!({
            "events": n,
            "log_bytes": bytes,
            "write_s": (write_s * 10.0).round() / 10.0,
            "matched": new.len(),
            "new": {"ms": new_t.as_millis(), "longest_lock_wait_ms": new_wait.as_secs_f64() * 1e3,
                    "peak_rss_mb_over_start": rss_new.saturating_sub(rss0) / 1024},
            "old": {"ms": old_t.as_millis(), "longest_lock_wait_ms": old_wait.as_secs_f64() * 1e3},
        })
    );
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
