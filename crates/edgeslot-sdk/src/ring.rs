//! Topic rings: [`Publisher`] and [`Subscriber`].
//!
//! Single writer, many readers, fixed-size records, sequence numbers. When
//! the ring is full the oldest record is overwritten; readers that fall
//! behind skip ahead and count what they missed ([`Subscriber::lost`]).
//! Data does not pass through the runtime or the kernel: the publisher
//! writes into shared memory, each subscriber copies the record out.

use std::io;
use std::os::fd::OwnedFd;
use std::sync::atomic::{fence, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use edgeslot_proto::layout::{self, *};
use rustix::thread::futex;

/// Longest futex sleep of a waiting subscriber before it looks again.
const MAX_SLEEP: Duration = Duration::from_secs(1);

use crate::map::Mapping;

/// Parameters of a topic as granted by the runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TopicInfo {
    pub record_size: u32,
    pub capacity: u32,
    pub ring_len: u64,
    pub signal_len: u64,
}

impl TopicInfo {
    fn check(&self) -> io::Result<()> {
        let needed = layout::ring_len(self.record_size, self.capacity) as u64;
        if self.record_size == 0
            || self.capacity == 0
            || self.ring_len < needed
            || self.signal_len < SIGNAL_LEN as u64
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "bad topic parameters",
            ));
        }
        Ok(())
    }
}

struct Shared {
    info: TopicInfo,
    ring: Mapping,
    signal: Mapping,
}

impl Shared {
    fn new(ring: OwnedFd, signal: OwnedFd, info: TopicInfo, writable: bool) -> io::Result<Self> {
        info.check()?;
        let ring = Mapping::new(&ring, info.ring_len as usize, writable)?;
        let signal = Mapping::new(&signal, info.signal_len as usize, true)?;
        Ok(Self { info, ring, signal })
    }

    fn write_seq(&self) -> &AtomicU64 {
        self.ring.u64_at(OFF_WRITE_SEQ)
    }

    fn notify(&self) -> &AtomicU32 {
        self.signal.u32_at(SIGNAL_OFF_NOTIFY)
    }

    fn waiters(&self) -> &AtomicU32 {
        self.signal.u32_at(SIGNAL_OFF_WAITERS)
    }

    fn slot(&self, seq: u64) -> usize {
        slot_offset(self.info.record_size, self.info.capacity, seq)
    }
}

/// Writing end of a topic.
pub struct Publisher {
    s: Shared,
}

impl Publisher {
    /// Maps a topic from the fds the runtime granted.
    pub fn from_fds(ring: OwnedFd, signal: OwnedFd, info: TopicInfo) -> io::Result<Self> {
        Ok(Self {
            s: Shared::new(ring, signal, info, true)?,
        })
    }

    pub fn record_size(&self) -> usize {
        self.s.info.record_size as usize
    }

    /// Publishes one record; returns its sequence number.
    pub fn send(&mut self, data: &[u8]) -> io::Result<u64> {
        self.send_with(data.len(), |buf| buf.copy_from_slice(data))
    }

    /// Publishes a record of `len` bytes written in place by `fill`
    /// (no intermediate buffer).
    pub fn send_with(&mut self, len: usize, fill: impl FnOnce(&mut [u8])) -> io::Result<u64> {
        if len > self.record_size() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("record of {len} bytes exceeds {}", self.record_size()),
            ));
        }
        let s = &self.s;
        let seq = s.write_seq().load(Ordering::Relaxed);
        let off = s.slot(seq);
        let stamp = s.ring.u64_at(off + SLOT_OFF_STAMP);
        // Sequence numbers live in shared memory another plugin may corrupt:
        // wrapping arithmetic, never an overflow panic.
        stamp.store(seq.wrapping_mul(2).wrapping_add(1), Ordering::Relaxed);
        fence(Ordering::Release);
        s.ring
            .write(off + SLOT_OFF_LEN, &(len as u32).to_le_bytes());
        s.ring.write_with(off + SLOT_HEADER, len, fill);
        stamp.store(seq.wrapping_mul(2).wrapping_add(2), Ordering::Release);
        s.write_seq().store(seq.wrapping_add(1), Ordering::SeqCst);
        s.notify().fetch_add(1, Ordering::SeqCst);
        if s.waiters().load(Ordering::SeqCst) > 0 {
            let _ = futex::wake(s.notify(), futex::Flags::empty(), i32::MAX as u32);
        }
        Ok(seq)
    }
}

/// Reading end of a topic. Starts at the newest record: it sees only what
/// is published after it subscribed.
pub struct Subscriber {
    s: Shared,
    next: u64,
    lost: u64,
}

impl Subscriber {
    /// Maps a topic from the fds the runtime granted (ring may be read-only).
    pub fn from_fds(ring: OwnedFd, signal: OwnedFd, info: TopicInfo) -> io::Result<Self> {
        let s = Shared::new(ring, signal, info, false)?;
        let next = s.write_seq().load(Ordering::Acquire);
        Ok(Self { s, next, lost: 0 })
    }

    pub fn record_size(&self) -> usize {
        self.s.info.record_size as usize
    }

    /// Records skipped because they were overwritten before being read.
    pub fn lost(&self) -> u64 {
        self.lost
    }

    /// Records published but not yet read (lower bound if lagging).
    pub fn pending(&self) -> u64 {
        self.s
            .write_seq()
            .load(Ordering::Acquire)
            .saturating_sub(self.next)
    }

    /// Copies the next record into `buf` (truncated to `buf.len()`) and
    /// returns its full length; `None` if nothing new.
    pub fn try_recv(&mut self, buf: &mut [u8]) -> Option<usize> {
        let s = &self.s;
        let cap = u64::from(s.info.capacity);
        loop {
            let w = s.write_seq().load(Ordering::Acquire);
            if self.next >= w {
                return None;
            }
            if w - self.next > cap {
                self.lost += w - cap - self.next;
                self.next = w - cap;
            }
            let off = s.slot(self.next);
            let stamp = s.ring.u64_at(off + SLOT_OFF_STAMP);
            let expect = self.next.wrapping_mul(2).wrapping_add(2);
            if stamp.load(Ordering::Acquire) != expect {
                // Already overwritten (or being overwritten) by a newer record.
                self.lost += 1;
                self.next += 1;
                continue;
            }
            let mut len = [0u8; 4];
            s.ring.read(off + SLOT_OFF_LEN, &mut len);
            let len = (u32::from_le_bytes(len) as usize).min(self.record_size());
            let n = len.min(buf.len());
            s.ring.read(off + SLOT_HEADER, &mut buf[..n]);
            fence(Ordering::Acquire);
            if stamp.load(Ordering::Relaxed) != expect {
                self.lost += 1;
                self.next += 1;
                continue;
            }
            self.next += 1;
            return Some(len);
        }
    }

    /// Blocks until a record arrives.
    pub fn recv(&mut self, buf: &mut [u8]) -> usize {
        loop {
            if let Some(n) = self.recv_timeout(buf, Duration::from_secs(3600)) {
                return n;
            }
        }
    }

    /// Like [`recv`](Self::recv) but gives up after `timeout`.
    pub fn recv_timeout(&mut self, buf: &mut [u8], timeout: Duration) -> Option<usize> {
        let deadline = Instant::now() + timeout;
        loop {
            let seen = self.s.notify().load(Ordering::SeqCst);
            if let Some(n) = self.try_recv(buf) {
                return Some(n);
            }
            // At most 1 s asleep, then look again: the waiter count is in
            // memory every subscriber can write, and one that miscounts
            // (or a hostile plugin) must not leave this one asleep for good.
            let left = deadline
                .checked_duration_since(Instant::now())?
                .min(MAX_SLEEP);
            self.s.waiters().fetch_add(1, Ordering::SeqCst);
            // Re-check after announcing ourselves so a concurrent send
            // either sees the waiter or is visible here.
            if self.s.write_seq().load(Ordering::SeqCst) <= self.next {
                let ts = rustix::time::Timespec {
                    tv_sec: left.as_secs() as i64,
                    tv_nsec: i64::from(left.subsec_nanos()),
                };
                let _ = futex::wait(self.s.notify(), futex::Flags::empty(), seen, Some(&ts));
            }
            self.s.waiters().fetch_sub(1, Ordering::SeqCst);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Creates a ring the way the runtime does, for in-process tests.
    pub fn topic(record_size: u32, capacity: u32) -> (OwnedFd, OwnedFd, TopicInfo) {
        use rustix::fs::{memfd_create, MemfdFlags};
        let info = TopicInfo {
            record_size,
            capacity,
            ring_len: layout::ring_len(record_size, capacity) as u64,
            signal_len: SIGNAL_LEN as u64,
        };
        let ring = memfd_create("t", MemfdFlags::CLOEXEC).unwrap();
        rustix::fs::ftruncate(&ring, info.ring_len).unwrap();
        let sig = memfd_create("s", MemfdFlags::CLOEXEC).unwrap();
        rustix::fs::ftruncate(&sig, info.signal_len).unwrap();
        (ring, sig, info)
    }

    fn pair(cap: u32, subs: usize) -> (Publisher, Vec<Subscriber>) {
        let (ring, sig, info) = topic(16, cap);
        let subs = (0..subs)
            .map(|_| {
                Subscriber::from_fds(ring.try_clone().unwrap(), sig.try_clone().unwrap(), info)
                    .unwrap()
            })
            .collect();
        (Publisher::from_fds(ring, sig, info).unwrap(), subs)
    }

    /// A waiter count another plugin zeroed (the Python SDK's non-atomic
    /// update did, faz-22/05) costs latency, not the record.
    #[test]
    fn a_miscounted_waiter_still_gets_the_record() {
        let (ring, sig, info) = topic(16, 8);
        let mut s = Subscriber::from_fds(ring.try_clone().unwrap(), sig.try_clone().unwrap(), info)
            .unwrap();
        // Another plugin's view of the same signal page.
        let other =
            Publisher::from_fds(ring.try_clone().unwrap(), sig.try_clone().unwrap(), info).unwrap();
        let mut p = Publisher::from_fds(ring, sig, info).unwrap();
        let t = std::thread::spawn(move || {
            let mut buf = [0u8; 16];
            let t0 = Instant::now();
            let n = s.recv_timeout(&mut buf, Duration::from_secs(10));
            (n, t0.elapsed())
        });
        let end = Instant::now() + Duration::from_secs(5);
        while other.s.waiters().load(Ordering::SeqCst) == 0 {
            assert!(Instant::now() < end, "the subscriber never waited");
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(50));
        other.s.waiters().store(0, Ordering::SeqCst);
        p.send(&7u64.to_le_bytes()).unwrap();
        let (n, took) = t.join().unwrap();
        assert_eq!(n, Some(8));
        assert!(took < Duration::from_secs(3), "{took:?}");
    }

    #[test]
    fn one_publisher_three_subscribers_in_order() {
        let (mut p, mut subs) = pair(8, 3);
        for i in 0u64..5 {
            p.send(&i.to_le_bytes()).unwrap();
        }
        for s in &mut subs {
            let mut buf = [0u8; 16];
            for i in 0u64..5 {
                assert_eq!(s.try_recv(&mut buf), Some(8));
                assert_eq!(u64::from_le_bytes(buf[..8].try_into().unwrap()), i);
            }
            assert_eq!(s.try_recv(&mut buf), None);
            assert_eq!(s.lost(), 0);
        }
    }

    #[test]
    fn slow_subscriber_counts_lost_and_reads_newest() {
        let (mut p, mut subs) = pair(8, 1);
        for i in 0u64..24 {
            p.send(&i.to_le_bytes()).unwrap();
        }
        let s = &mut subs[0];
        let mut buf = [0u8; 16];
        let mut got = Vec::new();
        while s.try_recv(&mut buf).is_some() {
            got.push(u64::from_le_bytes(buf[..8].try_into().unwrap()));
        }
        assert_eq!(got, (16..24).collect::<Vec<_>>());
        assert_eq!(s.lost(), 16);
    }

    #[test]
    fn subscriber_starts_at_newest() {
        let (ring, sig, info) = topic(16, 8);
        let mut p =
            Publisher::from_fds(ring.try_clone().unwrap(), sig.try_clone().unwrap(), info).unwrap();
        p.send(b"old").unwrap();
        let mut s = Subscriber::from_fds(ring, sig, info).unwrap();
        let mut buf = [0u8; 16];
        assert_eq!(s.try_recv(&mut buf), None);
        p.send(b"new").unwrap();
        assert_eq!(s.try_recv(&mut buf), Some(3));
        assert_eq!(&buf[..3], b"new");
    }

    #[test]
    fn oversized_record_is_rejected() {
        let (mut p, _) = pair(8, 0);
        assert!(p.send(&[0u8; 17]).is_err());
    }

    #[test]
    fn blocking_recv_wakes_across_threads() {
        let (mut p, subs) = pair(64, 3);
        let handles: Vec<_> = subs
            .into_iter()
            .map(|mut s| {
                std::thread::spawn(move || {
                    let mut buf = [0u8; 16];
                    let mut received = 0u64;
                    loop {
                        // A lost wakeup would hang here; fail instead.
                        s.recv_timeout(&mut buf, Duration::from_secs(5))
                            .expect("subscriber was not woken");
                        received += 1;
                        if u64::from_le_bytes(buf[..8].try_into().unwrap()) == 999 {
                            return received + s.lost();
                        }
                    }
                })
            })
            .collect();
        std::thread::sleep(Duration::from_millis(20));
        for i in 0u64..1000 {
            p.send(&i.to_le_bytes()).unwrap();
            if i % 32 == 0 {
                std::thread::sleep(Duration::from_micros(200));
            }
        }
        for h in handles {
            assert_eq!(h.join().unwrap(), 1000);
        }
    }

    #[test]
    fn recv_timeout_expires() {
        let (_p, mut subs) = pair(8, 1);
        let t = Instant::now();
        assert_eq!(
            subs[0].recv_timeout(&mut [0u8; 16], Duration::from_millis(30)),
            None
        );
        assert!(t.elapsed() >= Duration::from_millis(30));
    }

    /// A hostile publisher may write anything into the ring: subscribers
    /// must neither panic nor return more than a record.
    #[test]
    fn garbage_ring_never_panics_a_subscriber() {
        let (p, mut subs) = pair(8, 1);
        let mut x: u64 = 0x5eed_0007;
        let mut buf = [0u8; 64];
        for round in 0..20_000 {
            for _ in 0..4 {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                let off = ((x as usize >> 8) % (p.s.ring.len() - 8)) & !7;
                let v = match round % 4 {
                    0 => u64::MAX - (x & 0xff),
                    _ => x,
                };
                p.s.ring.u64_at(off).store(v, Ordering::Relaxed);
            }
            for _ in 0..16 {
                match subs[0].try_recv(&mut buf) {
                    Some(n) => assert!(n <= 16),
                    None => break,
                }
            }
        }
    }
}
