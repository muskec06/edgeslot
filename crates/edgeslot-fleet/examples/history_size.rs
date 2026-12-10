//! Size and write/read time of `history.bin` with every ring full
//! (faz-23/05): `cargo run -p edgeslot-fleet --release --example
//! history_size -- [devices] [data-dir]`. Prints one JSON line.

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
    let w = Instant::now();
    let size = app.save_history()?;
    let write_ms = w.elapsed().as_secs_f64() * 1000.0;
    let r = Instant::now();
    let fresh = App::new(Store::open(&dir)?);
    let opened = r.elapsed();
    let r = Instant::now();
    let line = fresh.load_history()?;
    let read_ms = r.elapsed().as_secs_f64() * 1000.0;
    let same = fresh
        .metrics
        .preview_view(&ids[n / 2], "meter", "key3", 86_400, now)
        == app
            .metrics
            .preview_view(&ids[n / 2], "meter", "key3", 86_400, now);
    println!(
        "{}",
        json!({"devices": n, "keys": 8, "bytes": size, "write_ms": write_ms.round(),
               "read_ms": read_ms.round(), "store_open_ms": opened.as_millis(),
               "fill_s": filled.as_secs(), "same_after_reload": same, "loaded": line})
    );
    std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(())
}
