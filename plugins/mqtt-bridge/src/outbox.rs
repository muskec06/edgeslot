//! Messages waiting for the broker: a memory queue that spills its oldest
//! entries to a bounded on-disk spool. Order is kept: the spool always
//! holds older entries than the memory queue, and `pop` drains it first.
//!
//! Spool files are `<dir>/<id>.seg`, each a run of entries
//! `u16 topic length, topic, u32 payload length, payload` (big-endian).
//! A segment is deleted once every entry read from it has been acked, so
//! after a crash or restart unacked entries are sent again (at least once).
//! When the spool exceeds its size limit the oldest segment is dropped and
//! counted in `dropped`.

use std::collections::VecDeque;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub topic: Arc<str>,
    pub payload: Vec<u8>,
    /// Spool segment it was read from (acks delete segments).
    pub seg: Option<u64>,
}

impl Entry {
    pub fn new(topic: Arc<str>, payload: Vec<u8>) -> Self {
        Self {
            topic,
            payload,
            seg: None,
        }
    }

    fn disk_len(&self) -> u64 {
        (6 + self.topic.len() + self.payload.len()) as u64
    }
}

#[derive(Debug)]
struct Seg {
    id: u64,
    bytes: u64,
    entries: u64,
}

#[derive(Debug)]
struct Loaded {
    id: u64,
    bytes: u64,
    unacked: u64,
}

#[derive(Debug)]
pub struct Spool {
    dir: PathBuf,
    max_bytes: u64,
    seg_max: u64,
    /// Not yet read, oldest first; the last one may be open for writing.
    segs: VecDeque<Seg>,
    writer: Option<File>,
    /// Read into `buf`, waiting for acks before deletion.
    loaded: VecDeque<Loaded>,
    buf: VecDeque<Entry>,
    next_id: u64,
    bytes: u64,
    pub dropped: u64,
}

fn parse(data: &[u8], seg: u64) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut d = data;
    while d.len() >= 2 {
        let tl = u16::from_be_bytes([d[0], d[1]]) as usize;
        let Some(len_at) = d.get(2 + tl..6 + tl) else {
            break;
        };
        let pl = u32::from_be_bytes(len_at.try_into().unwrap()) as usize;
        // A torn last entry (crash mid-write) is ignored; a corrupted length
        // may overflow usize on 32-bit targets.
        let Some(end) = (6 + tl).checked_add(pl) else {
            break;
        };
        let (Some(topic), Some(payload)) = (d.get(2..2 + tl), d.get(6 + tl..end)) else {
            break;
        };
        let Ok(topic) = std::str::from_utf8(topic) else {
            break;
        };
        out.push(Entry {
            topic: topic.into(),
            payload: payload.to_vec(),
            seg: Some(seg),
        });
        d = &d[end..];
    }
    out
}

impl Spool {
    /// Opens (or creates) the spool in `dir`, picking up segments left by
    /// an earlier run.
    pub fn open(dir: &Path, max_bytes: u64) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        let mut ids: Vec<u64> = fs::read_dir(dir)?
            .filter_map(|e| {
                let name = e.ok()?.file_name();
                name.to_str()?.strip_suffix(".seg")?.parse().ok()
            })
            .collect();
        ids.sort_unstable();
        let mut s = Spool {
            dir: dir.to_path_buf(),
            max_bytes,
            seg_max: (max_bytes / 4).clamp(1, 256 * 1024),
            segs: VecDeque::new(),
            writer: None,
            loaded: VecDeque::new(),
            buf: VecDeque::new(),
            next_id: ids.last().map_or(0, |i| i + 1),
            bytes: 0,
            dropped: 0,
        };
        for id in ids {
            let data = fs::read(s.path(id))?;
            let entries = parse(&data, id).len() as u64;
            s.bytes += data.len() as u64;
            s.segs.push_back(Seg {
                id,
                bytes: data.len() as u64,
                entries,
            });
        }
        Ok(s)
    }

    fn path(&self, id: u64) -> PathBuf {
        self.dir.join(format!("{id:020}.seg"))
    }

    /// Entries on disk or read but not yet taken.
    pub fn len(&self) -> u64 {
        self.segs.iter().map(|s| s.entries).sum::<u64>() + self.buf.len() as u64
    }

    pub fn is_empty(&self) -> bool {
        self.segs.is_empty() && self.buf.is_empty()
    }

    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    pub fn append(&mut self, e: &Entry) -> io::Result<()> {
        let full = self.segs.back().is_none_or(|s| s.bytes >= self.seg_max);
        if self.writer.is_none() || full {
            let id = self.next_id;
            self.next_id += 1;
            self.writer = Some(
                OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(self.path(id))?,
            );
            self.segs.push_back(Seg {
                id,
                bytes: 0,
                entries: 0,
            });
        }
        let mut rec = Vec::with_capacity(e.disk_len() as usize);
        rec.extend_from_slice(&(e.topic.len() as u16).to_be_bytes());
        rec.extend_from_slice(e.topic.as_bytes());
        rec.extend_from_slice(&(e.payload.len() as u32).to_be_bytes());
        rec.extend_from_slice(&e.payload);
        self.writer
            .as_mut()
            .expect("opened above")
            .write_all(&rec)?;
        let seg = self.segs.back_mut().expect("pushed above");
        seg.bytes += rec.len() as u64;
        seg.entries += 1;
        self.bytes += rec.len() as u64;
        // Over the limit: drop whole oldest segments (never the one being written).
        while self.bytes > self.max_bytes && self.segs.len() > 1 {
            let old = self.segs.pop_front().expect("len > 1");
            let _ = fs::remove_file(self.path(old.id));
            self.bytes -= old.bytes;
            self.dropped += old.entries;
        }
        Ok(())
    }

    pub fn pop(&mut self) -> io::Result<Option<Entry>> {
        while self.buf.is_empty() {
            let Some(seg) = self.segs.pop_front() else {
                return Ok(None);
            };
            if self.segs.is_empty() {
                self.writer = None; // reading the segment being written
            }
            let entries = parse(&fs::read(self.path(seg.id))?, seg.id);
            self.loaded.push_back(Loaded {
                id: seg.id,
                bytes: seg.bytes,
                unacked: entries.len() as u64,
            });
            self.buf.extend(entries);
            self.reap();
        }
        Ok(self.buf.pop_front())
    }

    /// Marks one entry taken from segment `seg` as delivered.
    pub fn ack(&mut self, seg: u64) {
        if let Some(l) = self.loaded.iter_mut().find(|l| l.id == seg) {
            l.unacked = l.unacked.saturating_sub(1);
        }
        self.reap();
    }

    fn reap(&mut self) {
        while self.loaded.front().is_some_and(|l| l.unacked == 0) {
            let l = self.loaded.pop_front().expect("checked");
            let _ = fs::remove_file(self.path(l.id));
            self.bytes -= l.bytes;
        }
    }
}

#[derive(Debug)]
pub struct Outbox {
    mem: VecDeque<Entry>,
    mem_max: usize,
    pub spool: Spool,
    /// Entries that could not be written to the spool (disk error).
    pub spool_errors: u64,
}

impl Outbox {
    pub fn new(mem_max: usize, spool: Spool) -> Self {
        Self {
            mem: VecDeque::new(),
            mem_max: mem_max.max(1),
            spool,
            spool_errors: 0,
        }
    }

    pub fn push(&mut self, e: Entry) {
        self.mem.push_back(e);
        while self.mem.len() > self.mem_max {
            let old = self.mem.pop_front().expect("len > max");
            if self.spool.append(&old).is_err() {
                self.spool_errors += 1;
            }
        }
    }

    /// Next entry in order: spooled ones first.
    pub fn pop(&mut self) -> Option<Entry> {
        match self.spool.pop() {
            Ok(Some(e)) => Some(e),
            Ok(None) => self.mem.pop_front(),
            Err(_) => {
                self.spool_errors += 1;
                self.mem.pop_front()
            }
        }
    }

    pub fn ack(&mut self, e: &Entry) {
        if let Some(seg) = e.seg {
            self.spool.ack(seg);
        }
    }

    pub fn len(&self) -> u64 {
        self.mem.len() as u64 + self.spool.len()
    }

    pub fn is_empty(&self) -> bool {
        self.mem.is_empty() && self.spool.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("edgeslot-spool-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    fn e(i: u32) -> Entry {
        Entry::new("t".into(), i.to_be_bytes().to_vec())
    }

    fn val(e: &Entry) -> u32 {
        u32::from_be_bytes(e.payload[..].try_into().unwrap())
    }

    #[test]
    fn keeps_order_across_memory_and_disk() {
        let d = dir("order");
        let mut o = Outbox::new(10, Spool::open(&d, 1 << 20).unwrap());
        for i in 0..100 {
            o.push(e(i));
        }
        assert_eq!(o.len(), 100);
        assert_eq!(o.spool.len(), 90);
        let mut got = Vec::new();
        // Interleave new pushes with pops: order must still hold.
        for i in 100..150 {
            let x = o.pop().unwrap();
            o.ack(&x);
            got.push(val(&x));
            o.push(e(i));
        }
        while let Some(x) = o.pop() {
            o.ack(&x);
            got.push(val(&x));
        }
        assert_eq!(got, (0..150).collect::<Vec<_>>());
        assert_eq!(o.spool.bytes(), 0);
        assert_eq!(fs::read_dir(&d).unwrap().count(), 0);
    }

    #[test]
    fn survives_restart_and_resends_unacked() {
        let d = dir("restart");
        let mut s = Spool::open(&d, 1 << 20).unwrap();
        for i in 0..20 {
            s.append(&e(i)).unwrap();
        }
        let first = s.pop().unwrap().unwrap(); // taken, never acked
        assert_eq!(val(&first), 0);
        drop(s);
        let mut s = Spool::open(&d, 1 << 20).unwrap();
        assert_eq!(s.len(), 20);
        let mut got = Vec::new();
        while let Some(x) = s.pop().unwrap() {
            s.ack(x.seg.unwrap());
            got.push(val(&x));
        }
        assert_eq!(got, (0..20).collect::<Vec<_>>());
    }

    #[test]
    fn bounded_by_size_dropping_oldest() {
        let d = dir("bound");
        let mut s = Spool::open(&d, 400).unwrap(); // 11-byte entries, 100-byte segments
        for i in 0..1000 {
            s.append(&e(i)).unwrap();
        }
        assert!(s.bytes() <= 400 + 11, "{}", s.bytes());
        assert_eq!(s.dropped + s.len(), 1000);
        let mut got = Vec::new();
        while let Some(x) = s.pop().unwrap() {
            s.ack(x.seg.unwrap());
            got.push(val(&x));
        }
        // What is left is the newest, still in order.
        assert_eq!(*got.last().unwrap(), 999);
        assert!(got.windows(2).all(|w| w[0] + 1 == w[1]));
    }

    #[test]
    fn torn_tail_is_ignored() {
        let d = dir("torn");
        let mut s = Spool::open(&d, 1 << 20).unwrap();
        s.append(&e(1)).unwrap();
        drop(s);
        let f = fs::read_dir(&d).unwrap().next().unwrap().unwrap().path();
        let mut data = fs::read(&f).unwrap();
        data.extend_from_slice(&[0, 1, b't', 0, 0]);
        fs::write(&f, data).unwrap();
        let mut s = Spool::open(&d, 1 << 20).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!(val(&s.pop().unwrap().unwrap()), 1);
    }

    #[test]
    fn corrupted_length_ends_the_segment() {
        // Topic length 0, payload length u32::MAX: overflowed usize on 32-bit.
        let mut data = vec![0, 0, 0xff, 0xff, 0xff, 0xff];
        data.extend([0; 16]);
        assert!(parse(&data, 0).is_empty());
    }
}
