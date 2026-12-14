//! Field data and metrics history on disk (faz-23/05, D-169): the
//! dashboard samples, each device's metric rings and its field data rings
//! in one binary file, `<data>/history.bin`, written every five minutes
//! (`serve --history-every`) and when the server stops; read when it starts. A damaged file is
//! logged and left aside: the server starts without history.
//!
//! Layout: `ESFHIST1`, format (u32), payload length (u64), payload,
//! SHA-256 of the payload. Little-endian throughout.
//!
//! The journal (faz-24/03, D-173): between snapshots, each periodic write
//! appends to `<data>/history.log` only what changed since the last write
//! (a record sealed the same way, magic `ESFJRNL1`), about 150 bytes a
//! device instead of 20 KB. A snapshot is taken again when the journal
//! passes half the snapshot's size (and 1 MB), and when the server stops; it empties
//! the journal. Reading replays the records in order and stops at the
//! first damaged one (a write cut short).

use std::path::Path;

use crate::api::App;
use crate::metrics::{Dec, Enc, SPILL};
use crate::store::Sample;

pub const FILE: &str = "history.bin";
pub const JOURNAL: &str = "history.log";
const MAGIC: &[u8; 8] = b"ESFHIST1";
const JMAGIC: &[u8; 8] = b"ESFJRNL1";
/// Devices encoded under one hold of a metrics lock: 32 holds ~0.7 ms
/// where 256 held ~4 ms, for ~7 % more encoding time (10 000 devices,
/// x86; faz-27/01). The writer runs SCHED_IDLE, so a hold can be stretched
/// by preemption: the shorter, the less a heartbeat waits behind it.
pub const CHUNK: usize = 32;
/// A journal record starts this long before the last write's time: the
/// newest interval of every ring may have changed since.
const OVERLAP: u64 = 300;
/// A journal this small never calls for a snapshot (a small fleet would
/// otherwise take one at nearly every write).
const JOURNAL_MIN: u64 = 1 << 20;

/// What a write did, for the log and for measurements.
#[derive(Debug, Clone, Copy)]
pub struct Written {
    pub snapshot: bool,
    pub bytes: usize,
    /// The longest a metrics lock was held while encoding.
    pub hold: std::time::Duration,
}
/// The payload layout this server writes and reads.
pub const FORMAT: u32 = 4;
/// The oldest layout still read: format 1 has no groups (before faz-30/01),
/// format 2 no daily counts (before faz-32/02), format 3 no device days
/// (before faz-33/03).
pub const FORMAT_MIN: u32 = 1;

/// Wraps a payload with the header and checksum.
fn seal(payload: &[u8]) -> Vec<u8> {
    seal_as(MAGIC, payload)
}

fn seal_as(magic: &[u8; 8], payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(payload.len() + 52);
    out.extend_from_slice(magic);
    out.extend_from_slice(&FORMAT.to_le_bytes());
    out.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    out.extend_from_slice(payload);
    out.extend_from_slice(&edgeslotd::sha256::digest(payload));
    out
}

/// The payload of a sealed file, checked.
fn open(bytes: &[u8]) -> Result<(u32, &[u8]), String> {
    if bytes.len() < 20 + 32 || &bytes[..8] != MAGIC {
        return Err("not a history file".into());
    }
    open_payload(bytes)
}

/// The journal's records in order: the payloads up to the first damaged
/// or cut one, and whether one was.
fn records(mut bytes: &[u8]) -> (Vec<(u32, &[u8])>, bool) {
    let mut out = Vec::new();
    while !bytes.is_empty() {
        if bytes.len() < 52 || &bytes[..8] != JMAGIC {
            return (out, true);
        }
        let len = u64::from_le_bytes(bytes[12..20].try_into().unwrap_or_default());
        let Some(end) = usize::try_from(len).ok().and_then(|l| l.checked_add(52)) else {
            return (out, true);
        };
        if end > bytes.len() {
            return (out, true);
        }
        match open_payload(&bytes[..end]) {
            Ok(p) => out.push(p),
            Err(_) => return (out, true),
        }
        bytes = &bytes[end..];
    }
    (out, false)
}

fn open_payload(bytes: &[u8]) -> Result<(u32, &[u8]), String> {
    let format = u32::from_le_bytes(bytes[8..12].try_into().unwrap_or_default());
    if !(FORMAT_MIN..=FORMAT).contains(&format) {
        return Err(format!(
            "format {format}, this server reads {FORMAT_MIN} to {FORMAT}"
        ));
    }
    let len = u64::from_le_bytes(bytes[12..20].try_into().unwrap_or_default());
    if len != (bytes.len() - 52) as u64 {
        return Err("length does not match".into());
    }
    let (payload, sum) = bytes[20..].split_at(bytes.len() - 52);
    if edgeslotd::sha256::digest(payload)[..] != sum[..] {
        return Err("checksum does not match".into());
    }
    Ok((format, payload))
}

fn put_samples(e: &mut Enc, samples: &[Sample]) {
    e.u32(samples.len() as u32);
    for s in samples {
        e.u64(s.time);
        e.u64(s.devices);
        e.u64(s.online);
        e.u64(s.problems);
        e.u32(s.groups.len() as u32);
        for g in &s.groups {
            e.str(&g.value);
            e.u32(g.devices);
            e.u32(g.online);
            e.u32(g.problems);
        }
    }
}

fn read_samples(d: &mut Dec, format: u32) -> Result<Vec<Sample>, String> {
    let mut out: Vec<Sample> = Vec::new();
    for _ in 0..d.count(32)? {
        let mut s = Sample {
            time: d.u64()?,
            devices: d.u64()?,
            online: d.u64()?,
            problems: d.u64()?,
            groups: Vec::new(),
        };
        if format >= 2 {
            let prev = out.last().map(|p| p.groups.as_slice()).unwrap_or(&[]);
            // A group: the value (u16 length + bytes) and three u32.
            for _ in 0..d.count(14)? {
                let value = d.str()?;
                s.groups.push(crate::store::GroupCount {
                    value: crate::devices::shared(&value, prev),
                    devices: d.u32()?,
                    online: d.u32()?,
                    problems: d.u32()?,
                });
            }
        }
        out.push(s);
    }
    Ok(out)
}

/// Puts `newer`'s days over `into`'s, day by day (faz-33/03).
fn merge(into: &mut crate::devdays::DevMap, newer: crate::devdays::DevMap) {
    for (id, n) in newer {
        let e = into.entry(id).or_default();
        let from = (n.last + 1).saturating_sub(crate::devdays::DAYS as u32);
        for day in from..=n.last {
            if let Some(x) = n.get(day).filter(|x| x.secs > 0 || x.outages > 0) {
                e.set(day, x);
            }
        }
        e.run = n.run;
    }
}

impl App {
    /// The history as a sealed snapshot's bytes, and the longest lock hold.
    fn snapshot(&self) -> (Vec<u8>, std::time::Duration) {
        let mut e = Enc(Vec::with_capacity(1 << 20));
        let samples: Vec<Sample> = self.store.read(|d| d.history.iter().cloned().collect());
        put_samples(&mut e, &samples);
        self.store.read(|d| crate::daily::put(&mut e, &d.daily, 0));
        self.store
            .read(|d| crate::devdays::put(&mut e, &d.dev_days, 0));
        let hold = self.metrics.encode(&mut e, None, CHUNK);
        (seal(&e.0), hold)
    }

    /// Writes a snapshot to `path` as it is encoded (faz-28/01): the
    /// same bytes as [`App::history_bytes`], but no more than a chunk and
    /// [`SPILL`] of them in memory, where the whole file and its sealed
    /// copy were before (~2 × 200 MB for 10 000 devices). The checksum is
    /// taken on the way; the length goes into the header at the end; the
    /// file replaces the old one atomically.
    fn write_snapshot(
        &self,
        path: &Path,
        spill_at: usize,
    ) -> Result<(usize, std::time::Duration), String> {
        use std::os::unix::fs::OpenOptionsExt;
        let tmp = path.with_extension("tmp");
        let r = (|| {
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&tmp)
                .map_err(|e| e.to_string())?;
            let (len, hold) = self.encode_snapshot(&mut f, spill_at)?;
            if trial() != "nosync" {
                f.sync_all().map_err(|e| e.to_string())?;
            }
            std::fs::rename(&tmp, path).map_err(|e| e.to_string())?;
            Ok((len as usize, hold))
        })();
        if r.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        r.map_err(|e: String| format!("{}: {e}", path.display()))
    }

    /// Encodes a snapshot into `f` (at its start); returns the file's
    /// length and the longest lock hold.
    fn encode_snapshot(
        &self,
        f: &mut std::fs::File,
        spill_at: usize,
    ) -> Result<(u64, std::time::Duration), String> {
        use std::io::{Seek, SeekFrom, Write};
        {
            let mut head = Vec::with_capacity(20);
            head.extend_from_slice(MAGIC);
            head.extend_from_slice(&FORMAT.to_le_bytes());
            head.extend_from_slice(&0u64.to_le_bytes());
            f.write_all(&head).map_err(|e| e.to_string())?;
            let mut sum = edgeslotd::sha256::Sha256::default();
            let mut len = 0u64;
            let mut e = Enc(Vec::with_capacity(spill_at.min(SPILL) * 2));
            let samples: Vec<Sample> = self.store.read(|d| d.history.iter().cloned().collect());
            put_samples(&mut e, &samples);
            drop(samples);
            self.store.read(|d| crate::daily::put(&mut e, &d.daily, 0));
            self.store
                .read(|d| crate::devdays::put(&mut e, &d.dev_days, 0));
            let hold = {
                let mut out = |b: &[u8]| -> Result<(), String> {
                    sum.update(b);
                    len += b.len() as u64;
                    f.write_all(b).map_err(|e| e.to_string())
                };
                let hold = self
                    .metrics
                    .encode_to(&mut e, None, CHUNK, spill_at, Some(&mut out))?;
                out(&e.0)?;
                hold
            };
            f.write_all(&sum.finish()).map_err(|e| e.to_string())?;
            f.seek(SeekFrom::Start(12))
                .and_then(|_| f.write_all(&len.to_le_bytes()))
                .map_err(|e| e.to_string())?;
            Ok((len + 52, hold))
        }
    }

    /// A snapshot in a file of its own, already unlinked (faz-29/01: a
    /// backup streams it instead of holding it in memory), with its
    /// length. It is written in the data folder: the same disk the
    /// snapshot itself needs.
    pub fn history_file(&self) -> Result<(std::fs::File, u64), String> {
        use std::os::unix::fs::OpenOptionsExt;
        let path = self.store.dir().join(format!(
            ".history-{}.tmp",
            crate::store::hex(&crate::store::random(6))
        ));
        let mut f = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let _ = std::fs::remove_file(&path);
        let (len, _) = self.encode_snapshot(&mut f, SPILL)?;
        std::io::Seek::rewind(&mut f).map_err(|e| e.to_string())?;
        Ok((f, len))
    }

    /// A snapshot's size and longest lock hold with `chunk` devices a
    /// hold (examples/history_size.rs compares chunk sizes).
    pub fn measure_snapshot(&self, chunk: usize) -> (usize, std::time::Duration) {
        let mut e = Enc(Vec::with_capacity(1 << 20));
        let hold = self.metrics.encode(&mut e, None, chunk);
        (e.0.len(), hold)
    }

    /// The history as a sealed snapshot's bytes (a backup's member).
    pub fn history_bytes(&self) -> Vec<u8> {
        self.snapshot().0
    }

    /// Writes a snapshot, `<data>/history.bin` (atomically), and empties
    /// the journal.
    pub fn save_history(&self) -> Result<Written, String> {
        let t0 = self.now();
        let dir = self.store.dir();
        let (bytes, hold) = if trial() == "dry" {
            let (b, hold) = self.snapshot();
            (b.len(), hold)
        } else {
            self.write_snapshot(&dir.join(FILE), SPILL)?
        };
        match std::fs::remove_file(dir.join(JOURNAL)) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{JOURNAL}: {e}")),
        }
        self.history_mark.store(
            t0.saturating_sub(OVERLAP),
            std::sync::atomic::Ordering::Relaxed,
        );
        Ok(Written {
            snapshot: true,
            bytes,
            hold,
        })
    }

    /// The periodic write: a journal record of what changed since the
    /// last write, or a snapshot when there is none yet or the journal
    /// has grown past half of it.
    pub fn write_history(&self) -> Result<Written, String> {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mark = self.history_mark.load(std::sync::atomic::Ordering::Relaxed);
        let dir = self.store.dir();
        let size = |f: &str| std::fs::metadata(dir.join(f)).map_or(0, |m| m.len());
        if mark == 0 || size(JOURNAL) > (size(FILE) / 2).max(JOURNAL_MIN) {
            return self.save_history();
        }
        let t0 = self.now();
        let mut e = Enc(Vec::with_capacity(1 << 16));
        e.u64(mark);
        let samples: Vec<Sample> = self.store.read(|d| {
            d.history
                .iter()
                .filter(|s| s.time >= mark)
                .cloned()
                .collect()
        });
        put_samples(&mut e, &samples);
        // The days the samples since the mark (and outages) changed.
        let from = (mark.saturating_sub(OVERLAP) / crate::daily::DAY) as u32;
        self.store
            .read(|d| crate::daily::put(&mut e, &d.daily, from));
        self.store
            .read(|d| crate::devdays::put(&mut e, &d.dev_days, from));
        let hold = self.metrics.encode(&mut e, Some(mark), CHUNK);
        let bytes = seal_as(JMAGIC, &e.0);
        let path = dir.join(JOURNAL);
        let r = (|| {
            if trial() == "dry" {
                return Ok(());
            }
            let mut f = std::fs::OpenOptions::new()
                .append(true)
                .create(true)
                .mode(0o600)
                .open(&path)?;
            f.write_all(&bytes)?;
            if trial() == "nosync" {
                return Ok(());
            }
            f.sync_all()
        })();
        r.map_err(|e| format!("{}: {e}", path.display()))?;
        self.history_mark.store(
            t0.saturating_sub(OVERLAP),
            std::sync::atomic::Ordering::Relaxed,
        );
        Ok(Written {
            snapshot: false,
            bytes: bytes.len(),
            hold,
        })
    }

    /// Reads `<data>/history.bin` and replays `history.log` if there are
    /// any; history of devices no longer enrolled is dropped. Returns a
    /// line for the log.
    pub fn load_history(&self) -> Result<String, String> {
        let dir = self.store.dir();
        let path = dir.join(FILE);
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok("no history file".into())
            }
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let mut line = self
            .restore_history(&bytes)
            .map_err(|e| format!("{}: {e}; starting without history", path.display()))?;
        let journal = match std::fs::read(dir.join(JOURNAL)) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(format!("{JOURNAL}: {e}; history from the snapshot only")),
        };
        let (recs, damaged) = records(&journal);
        let ids: std::collections::HashSet<String> =
            self.store.read(|d| d.devices.keys().cloned().collect());
        let mut applied = 0;
        for (format, p) in recs {
            let mut d = Dec(p);
            let r = (|| {
                let _since = d.u64()?;
                let samples = read_samples(&mut d, format)?;
                let days = if format >= 3 {
                    crate::daily::read(&mut d)?
                } else {
                    Default::default()
                };
                let mut dev = crate::devdays::DevMap::new();
                if format >= 4 {
                    crate::devdays::read(&mut d, &mut dev, |id| ids.contains(id))?;
                }
                self.metrics.apply(&mut d, |id| ids.contains(id))?;
                if !d.0.is_empty() {
                    return Err("bytes after the end".to_string());
                }
                Ok((samples, days, dev))
            })();
            let Ok((samples, days, dev)) = r else { break };
            self.store.update(|tx| {
                // A record's days are whole: they replace those before.
                tx.data.daily.extend(days);
                merge(&mut tx.data.dev_days, dev);
                let last = tx.data.history.back().map_or(0, |s| s.time);
                tx.data
                    .history
                    .extend(samples.into_iter().filter(|s| s.time > last));
                while tx.data.history.len() > crate::devices::SAMPLES {
                    tx.data.history.pop_front();
                }
            });
            applied += 1;
        }
        line.push_str(&format!(", {applied} journal records"));
        if damaged {
            line.push_str(" (the rest of the journal was damaged or cut: left out)");
        }
        // What is in memory now is on disk: the next write is a journal record.
        self.history_mark.store(
            self.now().saturating_sub(OVERLAP),
            std::sync::atomic::Ordering::Relaxed,
        );
        Ok(line)
    }

    fn restore_history(&self, bytes: &[u8]) -> Result<String, String> {
        let (format, payload) = open(bytes)?;
        let mut d = Dec(payload);
        let samples: std::collections::VecDeque<Sample> = read_samples(&mut d, format)?.into();
        let days = if format >= 3 {
            crate::daily::read(&mut d)?
        } else {
            Default::default()
        };
        let ids: std::collections::HashSet<String> =
            self.store.read(|d| d.devices.keys().cloned().collect());
        let mut dev = crate::devdays::DevMap::new();
        if format >= 4 {
            crate::devdays::read(&mut d, &mut dev, |id| ids.contains(id))?;
        }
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
            // Days counted since the start (none, normally) stay newest.
            let counted = std::mem::replace(&mut tx.data.daily, days);
            tx.data.daily.extend(counted);
            // Device days counted since the start stay newest.
            let counted = std::mem::replace(&mut tx.data.dev_days, dev);
            merge(&mut tx.data.dev_days, counted);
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

/// Puts the calling thread under SCHED_IDLE (`idle`) or back under the
/// normal policy. The history writer runs idle: encoding a day of history
/// for 10 000 devices takes a core for ~150 ms, and at normal priority
/// heartbeats arriving meanwhile waited for it (faz-26/01: p99 24.5 ms →
/// 9 ms, x86). It goes back to normal before the save at shutdown, which
/// must not starve. The `normal` trial keeps it normal for comparison.
#[allow(unsafe_code)]
pub fn writer_priority(idle: bool) -> Result<(), String> {
    if idle && trial() == "normal" {
        return Ok(());
    }
    // The kernel's struct sched_param is one int; libc's differs by C
    // library (musl adds fields, and its wrapper only returns ENOSYS), so
    // the system call is made directly.
    let priority: libc::c_int = 0;
    let policy = if idle {
        libc::SCHED_IDLE
    } else {
        libc::SCHED_OTHER
    };
    // SAFETY: sched_setscheduler with pid 0 changes only the calling
    // thread's policy; the pointer is to a live, initialized int, the
    // kernel's whole sched_param, and is only read. rustix has no wrapper
    // for it (D-180).
    let r = unsafe {
        libc::syscall(
            libc::SYS_sched_setscheduler,
            0 as libc::pid_t,
            policy,
            &priority as *const libc::c_int,
        )
    };
    if r == 0 {
        Ok(())
    } else {
        Err(format!(
            "sched_setscheduler: {}",
            std::io::Error::last_os_error()
        ))
    }
}

/// A measurement trial (scripts/history_load.py only), from
/// `EDGESLOT_FLEET_HISTORY_TRIAL`: `nosync` writes without fsync, `dry`
/// encodes but writes nothing, `normal` keeps the writer at normal
/// priority. Empty in normal use.
pub(crate) fn trial() -> &'static str {
    static T: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    T.get_or_init(|| std::env::var("EDGESLOT_FLEET_HISTORY_TRIAL").unwrap_or_default())
}

/// Checks a history file's bytes (a backup member) without loading them.
pub fn check(bytes: &[u8]) -> Result<(), String> {
    open(bytes).map(|_| ())
}

/// [`check`] for a file, read in pieces (faz-30/05: an offline backup
/// streams the history instead of holding it); answers its length and
/// leaves the file at its start.
pub fn check_file(f: &mut std::fs::File) -> Result<u64, String> {
    use std::io::{Read, Seek};
    let size = f.metadata().map_err(|e| e.to_string())?.len();
    let mut head = [0u8; 20];
    if size < 20 + 32 || f.read_exact(&mut head).is_err() || &head[..8] != MAGIC {
        return Err("not a history file".into());
    }
    let format = u32::from_le_bytes(head[8..12].try_into().unwrap_or_default());
    if !(FORMAT_MIN..=FORMAT).contains(&format) {
        return Err(format!(
            "format {format}, this server reads {FORMAT_MIN} to {FORMAT}"
        ));
    }
    let len = u64::from_le_bytes(head[12..20].try_into().unwrap_or_default());
    if len != size - 52 {
        return Err("length does not match".into());
    }
    let mut h = edgeslotd::sha256::Sha256::default();
    let mut buf = vec![0u8; 1 << 16];
    let mut left = len;
    while left > 0 {
        let n = buf.len().min(left as usize);
        f.read_exact(&mut buf[..n]).map_err(|e| e.to_string())?;
        h.update(&buf[..n]);
        left -= n as u64;
    }
    let mut sum = [0u8; 32];
    f.read_exact(&mut sum).map_err(|e| e.to_string())?;
    if h.finish() != sum {
        return Err("checksum does not match".into());
    }
    f.rewind().map_err(|e| e.to_string())?;
    Ok(size)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;
    use serde_json::json;

    #[test]
    fn a_file_is_checked_in_pieces_like_bytes() {
        let d = std::env::temp_dir().join(format!("es-fleet-hcheck-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let payload: Vec<u8> = (0..200_000u32).map(|i| (i * 7) as u8).collect();
        let good = seal(&payload);
        let p = d.join("h.bin");
        std::fs::write(&p, &good).unwrap();
        let mut f = std::fs::File::open(&p).unwrap();
        assert_eq!(check_file(&mut f), Ok(good.len() as u64));
        assert_eq!(std::io::Read::bytes(f).count(), good.len());
        let mut bad = good.clone();
        bad[100_000] ^= 1;
        std::fs::write(&p, &bad).unwrap();
        let e = check_file(&mut std::fs::File::open(&p).unwrap()).unwrap_err();
        assert_eq!(Err(e), check(&bad));
        std::fs::write(&p, &good[..good.len() - 1]).unwrap();
        assert!(check_file(&mut std::fs::File::open(&p).unwrap()).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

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
                    groups: crate::devices::group_counts(
                        [("bursa", true, false), ("izmir", true, true)].into_iter(),
                        &[],
                    ),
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
        let w = a.save_history().unwrap();
        assert!(w.snapshot && w.bytes > 288 * 4, "{w:?}");
        // Written as encoded (faz-28/01), spilling after every chunk here:
        // the same bytes as the snapshot made in memory.
        let whole = a.history_bytes();
        assert_eq!(std::fs::read(d.join(FILE)).unwrap(), whole);
        a.write_snapshot(&d.join(FILE), 1).unwrap();
        assert_eq!(std::fs::read(d.join(FILE)).unwrap(), whole);
        assert!(!d.join("history.tmp").exists());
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
        // The per-label counts too (faz-30/01).
        let g = b.store.read(|d| d.history[0].groups.clone());
        assert_eq!(
            g.iter()
                .map(|g| (&*g.value, g.devices, g.online, g.problems))
                .collect::<Vec<_>>(),
            [("bursa", 1, 1, 0), ("izmir", 1, 1, 1)]
        );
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

    #[test]
    fn the_writer_thread_runs_idle_and_only_that_thread() {
        // Field 41 of /proc/thread-self/stat is the policy (SCHED_IDLE = 5).
        fn policy() -> u32 {
            let s = std::fs::read_to_string("/proc/thread-self/stat").unwrap();
            let rest = &s[s.rfind(')').unwrap() + 2..];
            rest.split(' ').nth(38).unwrap().parse().unwrap()
        }
        let before = policy();
        std::thread::spawn(|| {
            writer_priority(true).unwrap();
            assert_eq!(policy(), libc::SCHED_IDLE as u32);
        })
        .join()
        .unwrap();
        assert_eq!(policy(), before);
    }

    #[test]
    fn the_journal_carries_what_changed_and_a_cut_tail_is_left_out() {
        let d = std::env::temp_dir().join(format!("es-fleet-journal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let a = app(&d);
        let t0: u64 = 1_799_999_700;
        a.clock.store(t0, std::sync::atomic::Ordering::Relaxed);
        a.store
            .update(|tx| {
                let dev: crate::store::Device = serde_json::from_value(json!({
                    "id": "d1", "name": "d1", "public_key": "k", "enrolled": t0,
                    "every": 30, "status": {}
                }))
                .unwrap();
                tx.put(dev)
            })
            .unwrap();
        let beat = |m: u64| json!({"mem_kb": m, "plugins": []});
        let field = |t: u64, v: f64| json!({"meter": {"time": t, "values": {"v": v}}});
        let mut t = t0;
        let step = |a: &App, t: &mut u64, k: u64| {
            for _ in 0..5 {
                *t += 60;
                a.metrics.record("d1", *t, &beat(1000 + k));
            }
            a.metrics.record_preview("d1", *t, &field(*t, k as f64));
            a.clock.store(*t, std::sync::atomic::Ordering::Relaxed);
        };
        // No snapshot yet: the first write takes one.
        step(&a, &mut t, 1);
        assert!(a.write_history().unwrap().snapshot);
        // Then journal records, small.
        let mut sizes = Vec::new();
        for k in 2..6 {
            step(&a, &mut t, k);
            let w = a.write_history().unwrap();
            assert!(!w.snapshot);
            sizes.push(w.bytes);
        }
        assert!(sizes.iter().all(|&b| b < 1000), "{sizes:?}");
        let want = (
            a.metrics.view("d1", 86_400, t),
            a.metrics.view("d1", 3600, t),
            a.metrics.preview_view("d1", "meter", "v", 86_400, t),
        );
        let got = |b: &App| {
            (
                b.metrics.view("d1", 86_400, t),
                b.metrics.view("d1", 3600, t),
                b.metrics.preview_view("d1", "meter", "v", 86_400, t),
            )
        };
        let b = app(&d);
        let line = b.load_history().unwrap();
        assert!(line.ends_with("4 journal records"), "{line}");
        assert_eq!(got(&b), want);
        assert_eq!(want.2["points"].as_array().unwrap().len(), 5);

        // A record cut short (a crash mid-write): the ones before it count.
        let j = d.join(JOURNAL);
        let bytes = std::fs::read(&j).unwrap();
        std::fs::write(&j, &bytes[..bytes.len() - 7]).unwrap();
        let c = app(&d);
        let line = c.load_history().unwrap();
        assert!(line.contains("3 journal records"), "{line}");
        assert!(line.contains("left out"), "{line}");
        assert_eq!(
            c.metrics.preview_view("d1", "meter", "v", 86_400, t)["points"]
                .as_array()
                .unwrap()
                .len(),
            4
        );
        // Replayed twice over a snapshot that has it all: no change.
        std::fs::write(&j, [bytes.clone(), bytes.clone()].concat()).unwrap();
        let e = app(&d);
        e.load_history().unwrap();
        assert_eq!(got(&e), want);

        // A snapshot (as on stop) empties the journal.
        let w = a.save_history().unwrap();
        assert!(w.snapshot);
        assert!(!j.exists());
        let f = app(&d);
        assert!(f.load_history().unwrap().ends_with("0 journal records"));
        assert_eq!(got(&f), want);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn samples_of_format_1_are_read_without_groups() {
        let mut e = Enc(Vec::new());
        e.u32(1);
        for v in [7u64, 3, 2, 1] {
            e.u64(v);
        }
        let s = read_samples(&mut Dec(&e.0), 1).unwrap();
        assert_eq!((s[0].time, s[0].devices, s[0].groups.len()), (7, 3, 0));
        // Format 2: the values a sample shares with the one before it.
        let g = crate::devices::group_counts([("a", true, false)].into_iter(), &[]);
        let samples = vec![
            Sample {
                time: 1,
                devices: 1,
                online: 1,
                problems: 0,
                groups: g.clone(),
            },
            Sample {
                time: 2,
                devices: 1,
                online: 1,
                problems: 0,
                groups: g,
            },
        ];
        let mut e = Enc(Vec::new());
        put_samples(&mut e, &samples);
        let back = read_samples(&mut Dec(&e.0), 2).unwrap();
        assert_eq!(back, samples);
        assert!(std::sync::Arc::ptr_eq(
            &back[0].groups[0].value,
            &back[1].groups[0].value
        ));
    }
}
