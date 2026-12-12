//! Memory and disk cost of the per-label history counts (faz-30/01):
//! `cargo run -p edgeslot-fleet --release --example history_groups --
//! [devices] [values]`. A day of samples (2880) of `devices` devices spread
//! over `values` sites, each sample counted by site as the server does;
//! prints one JSON line: the time to count one sample, the resident
//! memory the day of groups adds, and `history.bin` with and without them.

use std::time::Instant;

use edgeslot_fleet::api::App;
use edgeslot_fleet::devices::{group_counts, SAMPLES};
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
    let dir = std::env::temp_dir().join(format!("es-history-groups-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let app = App::new(Store::open(&dir)?);
    let sites: Vec<String> = (0..n).map(|i| format!("site-{:02}", i % v)).collect();
    // Each sample: a few devices offline or failing, varying over the day.
    let devices = |k: usize| {
        sites
            .iter()
            .enumerate()
            .map(move |(i, s)| (s.as_str(), (i + k) % 97 != 0, (i + k) % 211 == 0))
    };
    let t = Instant::now();
    let one = group_counts(devices(0), &[]);
    let count_ms = t.elapsed().as_secs_f64() * 1000.0;
    let before = rss_kb();
    app.store.update(|tx| {
        let mut prev = one.clone();
        for k in 0..SAMPLES {
            let groups = group_counts(devices(k), &prev);
            prev = groups.clone();
            tx.data.history.push_back(Sample {
                time: 1_800_000_000 + 30 * k as u64,
                devices: n as u64,
                online: n as u64,
                problems: 0,
                groups,
            });
        }
    });
    let after = rss_kb();
    let with = app.save_history()?.bytes;
    app.store.update(|tx| {
        for s in tx.data.history.iter_mut() {
            s.groups = Vec::new();
        }
    });
    let without = app.save_history()?.bytes;
    let _ = std::fs::remove_dir_all(&dir);
    println!(
        "{}",
        json!({"devices": n, "values": v, "groups": one.len(), "samples": SAMPLES,
               "count_one_sample_ms": (count_ms * 100.0).round() / 100.0,
               "rss_groups_kb": after.saturating_sub(before),
               "history_bin_bytes_with": with, "history_bin_bytes_without": without,
               "history_bin_groups_bytes": with.saturating_sub(without)})
    );
    Ok(())
}
