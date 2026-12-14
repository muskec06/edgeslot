//! Cost of each device's last days (faz-33/03): `cargo run -p
//! edgeslot-fleet --release --example device_days -- [devices]`. Counts
//! one sample of every device as the server does (time per sample), fills
//! the 35 days, and prints one JSON line: the resident memory they add,
//! `history.bin` and a journal record with and without them, write and
//! read times, a site's worst-20 query, and whether a reload is the same.

use std::time::Instant;

use edgeslot_fleet::api::App;
use edgeslot_fleet::daily::DAY;
use edgeslot_fleet::devdays::{self, DevDays, DAYS};
use edgeslot_fleet::store::{Device, Store};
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
    let dir = std::env::temp_dir().join(format!("es-device-days-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let app = App::new(Store::open(&dir)?);
    let ids: Vec<String> = (0..n).map(|i| format!("d{:012x}", i * 7919)).collect();
    app.store.update(|tx| {
        for (i, id) in ids.iter().enumerate() {
            let d: Device = serde_json::from_value(json!({
                "id": id, "name": format!("gw-{i:05}"), "public_key": "", "enrolled": 0,
                "labels": {"site": format!("site-{:02}", i % 64)},
            }))
            .map_err(|e| e.to_string())?;
            tx.put(d)?;
        }
        Ok::<(), String>(())
    })?;
    let w = Instant::now();
    let without = app.save_history()?;
    let without_ms = w.elapsed().as_secs_f64() * 1000.0;
    let today = (edgeslot_fleet::store::now() / DAY) as u32;
    let rss0 = rss_kb();
    // One sample of every device, as the server's tick counts it.
    let t = Instant::now();
    app.store.update(|tx| {
        for (i, id) in ids.iter().enumerate() {
            let mut d = DevDays::default();
            devdays::add(&mut d, u64::from(today) * DAY + 30, 30, i % 97 != 0);
            tx.data.dev_days.insert(id.clone(), Box::new(d));
        }
    });
    let first_ms = t.elapsed().as_secs_f64() * 1000.0;
    let t = Instant::now();
    app.store.update(|tx| {
        for (i, id) in ids.iter().enumerate() {
            if let Some(d) = tx.data.dev_days.get_mut(id) {
                devdays::add(d, u64::from(today) * DAY + 60, 30, i % 97 != 0);
            }
        }
    });
    let sample_ms = t.elapsed().as_secs_f64() * 1000.0;
    // The other days: a full day each, some outages.
    app.store.update(|tx| {
        for (i, d) in tx.data.dev_days.values_mut().enumerate() {
            for k in 0..DAYS as u32 {
                let day = today - (DAYS as u32 - 1) + k;
                for h in 0..24u64 {
                    devdays::add_span(
                        d,
                        u64::from(day) * DAY + h * 3600,
                        3600,
                        (i + h as usize) % 41 != 0,
                    );
                }
                if i % 13 == 0 {
                    devdays::add_outage(d, u64::from(day) * DAY);
                }
            }
        }
    });
    let rss1 = rss_kb();
    let w = Instant::now();
    let with = app.save_history()?;
    let with_ms = w.elapsed().as_secs_f64() * 1000.0;
    // A site's worst 20 over a month.
    let q = Instant::now();
    let (worst, counted, _) = app.store.read(|d| {
        devdays::worst(
            &d.dev_days,
            d.devices
                .values()
                .filter(|x| x.labels.get("site").is_some_and(|s| s == "site-07"))
                .map(|x| (x.id.as_str(), x.name.as_str())),
            today + 1 - 30,
            today + 1,
            devdays::WORST,
        )
    });
    let query_ms = q.elapsed().as_secs_f64() * 1000.0;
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
    let same = app.store.read(|a| {
        fresh.store.read(|b| {
            a.dev_days.len() == b.dev_days.len()
                && a.dev_days.iter().all(|(id, x)| {
                    let y = &b.dev_days[id];
                    (today + 1 - DAYS as u32..=today).all(|k| x.get(k) == y.get(k))
                })
        })
    });
    let _ = std::fs::remove_dir_all(&dir);
    let r1 = |x: f64| (x * 10.0).round() / 10.0;
    println!(
        "{}",
        json!({"devices": n, "days": DAYS,
               "rss_added_kb": rss1.saturating_sub(rss0),
               "first_sample_ms": r1(first_ms), "sample_ms": r1(sample_ms),
               "history_bytes_without": without.bytes, "history_bytes_with": with.bytes,
               "added_bytes": with.bytes - without.bytes,
               "write_ms_without": r1(without_ms), "write_ms_with": r1(with_ms),
               "journal_bytes": journal.bytes, "journal_ms": r1(journal_ms),
               "worst_query_ms": r1(query_ms), "worst_listed": worst.len(), "site_devices": counted,
               "read_ms": r1(read_ms), "same_after_reload": same, "loaded": line})
    );
    Ok(())
}
