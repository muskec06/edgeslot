//! Field data and metrics history on disk (faz-23/05, D-169): the
//! dashboard samples, each device's metric rings and its field data rings
//! in one binary file, `<data>/history.bin`, written every five minutes
//! (`serve --history-every`) and when the server stops; read when it starts. A damaged file is
//! logged and left aside: the server starts without history.
//!
//! Layout: `ESFHIST1`, format (u32), payload length (u64), payload,
//! SHA-256 of the payload. Little-endian throughout.

use std::path::Path;

use crate::api::App;
use crate::metrics::{Dec, Enc};
use crate::store::Sample;

pub const FILE: &str = "history.bin";
const MAGIC: &[u8; 8] = b"ESFHIST1";
/// The payload layout this server writes and reads.
pub const FORMAT: u32 = 1;

/// Wraps a payload with the header and checksum.
fn seal(payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(payload.len() + 52);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&FORMAT.to_le_bytes());
    out.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    out.extend_from_slice(payload);
    out.extend_from_slice(&edgeslotd::sha256::digest(payload));
    out
}

/// The payload of a sealed file, checked.
fn open(bytes: &[u8]) -> Result<&[u8], String> {
    if bytes.len() < 20 + 32 || &bytes[..8] != MAGIC {
        return Err("not a history file".into());
    }
    let format = u32::from_le_bytes(bytes[8..12].try_into().unwrap_or_default());
    if format != FORMAT {
        return Err(format!("format {format}, this server reads {FORMAT}"));
    }
    let len = u64::from_le_bytes(bytes[12..20].try_into().unwrap_or_default());
    if len != (bytes.len() - 52) as u64 {
        return Err("length does not match".into());
    }
    let (payload, sum) = bytes[20..].split_at(bytes.len() - 52);
    if edgeslotd::sha256::digest(payload)[..] != sum[..] {
        return Err("checksum does not match".into());
    }
    Ok(payload)
}

impl App {
    /// The history as a sealed file's bytes.
    pub fn history_bytes(&self) -> Vec<u8> {
        let mut e = Enc(Vec::with_capacity(1 << 20));
        let samples: Vec<Sample> = self.store.read(|d| d.history.iter().cloned().collect());
        e.u32(samples.len() as u32);
        for s in &samples {
            e.u64(s.time);
            e.u64(s.devices);
            e.u64(s.online);
            e.u64(s.problems);
        }
        self.metrics.encode(&mut e);
        seal(&e.0)
    }

    /// Writes `<data>/history.bin` (atomically); returns its size.
    pub fn save_history(&self) -> Result<usize, String> {
        let bytes = self.history_bytes();
        let path = self.store.dir().join(FILE);
        write_file(&path, &bytes)?;
        Ok(bytes.len())
    }

    /// Reads `<data>/history.bin` if there is one; history of devices no
    /// longer enrolled is dropped. Returns a line for the log.
    pub fn load_history(&self) -> Result<String, String> {
        let path = self.store.dir().join(FILE);
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok("no history file".into())
            }
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        self.restore_history(&bytes)
            .map_err(|e| format!("{}: {e}; starting without history", path.display()))
    }

    fn restore_history(&self, bytes: &[u8]) -> Result<String, String> {
        let mut d = Dec(open(bytes)?);
        let mut samples = std::collections::VecDeque::new();
        for _ in 0..d.count(32)? {
            samples.push_back(Sample {
                time: d.u64()?,
                devices: d.u64()?,
                online: d.u64()?,
                problems: d.u64()?,
            });
        }
        let ids: std::collections::HashSet<String> =
            self.store.read(|d| d.devices.keys().cloned().collect());
        let (m, f) = self.metrics.decode(&mut d, |id| ids.contains(id))?;
        if !d.0.is_empty() {
            return Err("bytes after the end".into());
        }
        let n = samples.len();
        self.store.update(|tx| {
            // Samples taken since the start (none, normally) stay newest.
            let newer: Vec<Sample> = tx.data.history.drain(..).collect();
            let last = samples.back().map_or(0, |s| s.time);
            tx.data.history = samples;
            tx.data
                .history
                .extend(newer.into_iter().filter(|s| s.time > last));
            while tx.data.history.len() > crate::devices::SAMPLES {
                tx.data.history.pop_front();
            }
        });
        Ok(format!(
            "history: {n} fleet samples, metrics of {m} devices, field data of {f} devices"
        ))
    }
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let tmp = path.with_extension("tmp");
    let r = (|| {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    })();
    r.map_err(|e| format!("{}: {e}", path.display()))
}

/// Checks a history file's bytes (a backup member) without loading them.
pub fn check(bytes: &[u8]) -> Result<(), String> {
    open(bytes).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;
    use serde_json::json;

    fn app(dir: &Path) -> App {
        App::new(Store::open(dir).unwrap())
    }

    #[test]
    fn history_survives_a_restart_and_a_damaged_file_is_left_aside() {
        let d = std::env::temp_dir().join(format!("es-fleet-history-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let a = app(&d);
        let t0: u64 = 1_799_999_700;
        a.store
            .update(|tx| {
                for id in ["d1", "d2"] {
                    let dev: crate::store::Device = serde_json::from_value(json!({
                        "id": id, "name": id, "public_key": "k", "enrolled": t0, "last_seen": t0,
                        "version": "0.0.1", "arch": "x86_64", "every": 30, "status": {}
                    }))
                    .unwrap();
                    tx.put(dev)?;
                }
                tx.data.history.push_back(Sample {
                    time: t0,
                    devices: 2,
                    online: 2,
                    problems: 0,
                });
                Ok::<_, String>(())
            })
            .unwrap();
        for k in 0..3u64 {
            let t = t0 + k * 300;
            a.metrics.record(
                "d1",
                t,
                &json!({"mem_kb": 1000 + k, "plugins": [{"state": "running", "restarts": k}]}),
            );
            a.metrics.record_preview(
                "d1",
                t,
                &json!({"meter": {"time": t, "values": {"voltage": 230.5 + k as f64}}}),
            );
        }
        // A device removed while the server is down keeps no history.
        a.metrics.record("gone", t0, &json!({"mem_kb": 5}));
        let before_m = a.metrics.view("d1", 86400, t0 + 900);
        let before_p = a
            .metrics
            .preview_view("d1", "meter", "voltage", 86400, t0 + 900);
        a.store
            .update(|tx| tx.remove::<crate::store::Device>("d2"))
            .unwrap();
        let size = a.save_history().unwrap();
        assert!(size > 288 * 4, "{size}");
        drop(a);

        let b = app(&d);
        let line = b.load_history().unwrap();
        assert!(line.contains("metrics of 1 devices"), "{line}");
        assert!(line.contains("field data of 1 devices"), "{line}");
        assert_eq!(b.metrics.view("d1", 86400, t0 + 900), before_m);
        assert_eq!(
            b.metrics
                .preview_view("d1", "meter", "voltage", 86400, t0 + 900),
            before_p
        );
        assert_eq!(before_p["points"].as_array().unwrap().len(), 3);
        assert_eq!(b.metrics.view("gone", 86400, t0)["points"], json!([]));
        assert_eq!(b.store.read(|d| d.history.len()), 1);
        let csv = b.metrics.preview_csv("d1", "meter", "voltage", t0 + 900);
        assert_eq!(csv.lines().count(), 4, "{csv}");
        assert!(csv.lines().nth(1).unwrap().ends_with(",230.5"), "{csv}");

        // Every single damaged byte is noticed; the server goes on empty.
        let good = std::fs::read(d.join(FILE)).unwrap();
        for at in [0, 9, 13, 30, good.len() / 2, good.len() - 1] {
            let mut bad = good.clone();
            bad[at] ^= 0x40;
            std::fs::write(d.join(FILE), &bad).unwrap();
            let c = app(&d);
            let e = c.load_history().unwrap_err();
            assert!(e.contains("starting without history"), "{e}");
            assert_eq!(c.metrics.view("d1", 86400, t0 + 900)["points"], json!([]));
        }
        std::fs::write(d.join(FILE), &good[..good.len() - 10]).unwrap();
        assert!(app(&d).load_history().is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
