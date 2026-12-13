//! Cost of the daily availability counts (faz-32/02): `cargo run -p
//! edgeslot-fleet --release --example daily_size -- [devices] [sites]
//! [days]`. Counts a sample of `devices` devices over `sites` sites into
//! the days as the server does (time per sample), fills `days` days, and
//! prints one JSON line: `history.bin` and a journal record with and
//! without them, write and read times, and the resident memory they add.

use std::time::Instant;

use edgeslot_fleet::api::App;
use edgeslot_fleet::daily::{self, DAY};
use edgeslot_fleet::devices::group_counts;
use edgeslot_fleet::store::{Sample, Store};
use serde_json::json;

fn rss_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .unwrap_or_default()
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok())
        .unwrap_or(0)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let n: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(10_000);
    let v: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(64);
    let days: u64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(400);
    let dir = std::env::temp_dir().join(format!("es-daily-size-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let app = App::new(Store::open(&dir)?);
    let names: Vec<String> = (0..v).map(|k| format!("site-{k:02}")).collect();
    let sample = |t: u64| Sample {
        time: t,
        devices: n as u64,
        online: n as u64 - 7,
        problems: 3,
        groups: group_counts(
            (0..n).map(|i| (names[i % v].as_str(), i % 997 != 0, i % 1009 == 0)),
            &[],
        ),
    };
    let today = edgeslot_fleet::store::now() / DAY;
    let start = (today + 1 - days) * DAY;
    // Empty: the history without days.
    let w = Instant::now();
    let without = app.save_history()?;
    let without_ms = w.elapsed().as_secs_f64() * 1000.0;
    let rss0 = rss_kb();
    // One sample's groups counted into its day, as at every sample.
    let s = sample(start);
    let t = Instant::now();
    let reps = 2880u64;
    app.store.update(|tx| {
        for k in 0..reps {
            let mut x = s.clone();
            x.time = start + k * 30;
            daily::add_sample(&mut tx.data.daily, &x, 30);
        }
    });
    let per_sample_us = t.elapsed().as_secs_f64() * 1e6 / reps as f64;
    // The other days: the same rows.
    app.store.update(|tx| {
        let first = tx.data.daily.values().next().cloned().unwrap_or_default();
        for d in 1..days {
            tx.data
                .daily
                .insert(((start / DAY) + d) as u32, first.clone());
        }
    });
    let rss1 = rss_kb();
    let rows: usize = app.store.read(|d| d.daily.values().map(Vec::len).sum());
    let w = Instant::now();
    let with = app.save_history()?;
    let with_ms = w.elapsed().as_secs_f64() * 1000.0;
    // A journal record five minutes later: today's (and yesterday's) days.
    app.clock.store(
        edgeslot_fleet::store::now() + 300,
        std::sync::atomic::Ordering::Relaxed,
    );
    let w = Instant::now();
    let journal = app.write_history()?;
    let journal_ms = w.elapsed().as_secs_f64() * 1000.0;
    let r = Instant::now();
    let fresh = App::new(Store::open(&dir)?);
    let line = fresh.load_history()?;
    let read_ms = r.elapsed().as_secs_f64() * 1000.0;
    let same = fresh.store.read(|d| d.daily.clone()) == app.store.read(|d| d.daily.clone());
    let _ = std::fs::remove_dir_all(&dir);
    println!(
        "{}",
        json!({"devices": n, "sites": v, "days": days, "rows": rows,
               "add_sample_us": (per_sample_us * 10.0).round() / 10.0,
               "history_bytes_without": without.bytes, "history_bytes_with": with.bytes,
               "added_bytes": with.bytes - without.bytes,
               "write_ms_without": (without_ms * 10.0).round() / 10.0,
               "write_ms_with": (with_ms * 10.0).round() / 10.0,
               "journal_bytes": journal.bytes, "journal_ms": (journal_ms * 10.0).round() / 10.0,
               "read_ms": (read_ms * 10.0).round() / 10.0, "same_after_reload": same,
               "rss_added_kb": rss1.saturating_sub(rss0), "loaded": line})
    );
    Ok(())
}
