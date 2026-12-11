//! Size and write/read time of `history.bin` with every ring full
//! (faz-23/05): `cargo run -p edgeslot-fleet --release --example
//! history_size -- [devices] [data-dir] [--keep]`. Prints one JSON line.
//! `--keep` leaves the data folder with its full history (a server started
//! on it has a day of history for every device; faz-25/03).

use std::time::Instant;

use edgeslot_fleet::api::App;
use edgeslot_fleet::store::{Device, Store};
use serde_json::json;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let n: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(10_000);
    let dir = std::path::PathBuf::from(args.get(2).cloned().unwrap_or_else(|| {
        std::env::temp_dir()
            .join(format!("es-history-size-{}", std::process::id()))
            .display()
            .to_string()
    }));
    let app = App::new(Store::open(&dir)?);
    let now = edgeslot_fleet::store::now();
    let t0 = now - now % 300 - 86_400;
    let ids: Vec<String> = (0..n).map(|i| format!("dev{i:05}")).collect();
    app.store.update(|tx| {
        for id in &ids {
            let d: Device = serde_json::from_value(json!({
                "id": id, "name": id, "public_key": "k", "enrolled": t0,
                "version": "0.0.1", "arch": "x86_64", "every": 30, "status": {}
            }))
            .map_err(|e| e.to_string())?;
            tx.put(d)?;
        }
        Ok::<_, String>(())
    })?;
    let fill = Instant::now();
    for (i, id) in ids.iter().enumerate() {
        // A heartbeat a minute for 24 hours fills both metric rings.
        for k in 0..1440u64 {
            let beat = json!({"mem_kb": 4000 + (i as u64 + k) % 500,
                "plugins": [{"state": "running", "restarts": k / 100}]});
            app.metrics.record(id, t0 + k * 60, &beat);
        }
        // Eight keys every five minutes fill the field data rings.
        for k in 0..288u64 {
            let t = t0 + k * 300;
            let values: serde_json::Map<String, serde_json::Value> = (0..8)
                .map(|j| (format!("key{j}"), json!(230.0 + (k + j) as f64 * 0.1)))
                .collect();
            app.metrics
                .record_preview(id, t, &json!({"meter": {"time": t, "values": values}}));
        }
    }
    let filled = fill.elapsed();
    let end = t0 + 86_400;
    app.clock.store(end, std::sync::atomic::Ordering::Relaxed);
    // The lock hold of a snapshot taken under one hold (faz-23/05) and in
    // chunks (faz-24/03).
    let (_, hold_one) = app.measure_snapshot(usize::MAX);
    let (_, hold_chunk) = app.measure_snapshot(edgeslot_fleet::history::CHUNK);
    // Longest hold and whole encoding time by chunk size (faz-27/01).
    let chunks: Vec<serde_json::Value> = [256usize, 128, 64, 32, 16, 8]
        .iter()
        .map(|&c| {
            let t = Instant::now();
            let (_, h) = app.measure_snapshot(c);
            json!({"chunk": c, "hold_ms": h.as_secs_f64() * 1000.0,
                   "encode_ms": t.elapsed().as_secs_f64() * 1000.0})
        })
        .collect();
    let w = Instant::now();
    let snap = app.save_history()?;
    let snapshot_ms = w.elapsed().as_secs_f64() * 1000.0;
    // Five more minutes of heartbeats and field data, then a journal record.
    for (i, id) in ids.iter().enumerate() {
        for k in 1440..1445u64 {
            let beat = json!({"mem_kb": 4000 + (i as u64 + k) % 500,
                "plugins": [{"state": "running", "restarts": k / 100}]});
            app.metrics.record(id, t0 + k * 60, &beat);
        }
        let values: serde_json::Map<String, serde_json::Value> = (0..8)
            .map(|j| (format!("key{j}"), json!(231.0 + j as f64 * 0.1)))
            .collect();
        app.metrics
            .record_preview(id, end, &json!({"meter": {"time": end, "values": values}}));
    }
    app.clock
        .store(end + 300, std::sync::atomic::Ordering::Relaxed);
    let w = Instant::now();
    let journal = app.write_history()?;
    let journal_ms = w.elapsed().as_secs_f64() * 1000.0;
    if args.get(3).map(String::as_str) == Some("--keep") {
        println!(
            "{}",
            json!({"devices": n, "snapshot_bytes": snap.bytes, "journal_bytes": journal.bytes,
                   "kept": dir.display().to_string()})
        );
        return Ok(());
    }
    let r = Instant::now();
    let fresh = App::new(Store::open(&dir)?);
    fresh
        .clock
        .store(end + 300, std::sync::atomic::Ordering::Relaxed);
    let line = fresh.load_history()?;
    let read_ms = r.elapsed().as_secs_f64() * 1000.0;
    let probe = |a: &App| {
        (
            a.metrics
                .preview_view(&ids[n / 2], "meter", "key3", 86_400, end + 300),
            a.metrics.view(&ids[n / 2], 3600, end + 300),
        )
    };
    let same = probe(&fresh) == probe(&app);
    // A day of five-minute writes: journal records, and a snapshot each
    // time the journal passes half a snapshot.
    let per_snapshot = (snap.bytes as f64 / 2.0 / journal.bytes as f64)
        .ceil()
        .max(1.0);
    let per_day = 288.0 * journal.bytes as f64 + 288.0 / per_snapshot * snap.bytes as f64;
    println!(
        "{}",
        json!({"devices": n, "keys": 8, "fill_s": filled.as_secs(),
               "snapshot_bytes": snap.bytes, "snapshot_ms": snapshot_ms.round(),
               "journal_bytes": journal.bytes, "journal_ms": journal_ms.round(),
               "journal_hold_ms": journal.hold.as_secs_f64() * 1000.0,
               "lock_hold_one_ms": hold_one.as_secs_f64() * 1000.0,
               "lock_hold_chunk_ms": hold_chunk.as_secs_f64() * 1000.0,
               "by_chunk": chunks,
               "chunk": edgeslot_fleet::history::CHUNK,
               "read_ms": read_ms.round(), "same_after_reload": same,
               "bytes_per_day_5min": per_day.round(),
               "bytes_per_day_snapshots_only": 288.0 * snap.bytes as f64,
               "loaded": line})
    );
    std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(())
}
