//! Fuzz-style tests with deterministic random input: frame parsers and the
//! RTU transport must reject garbage from a device, never panic.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use modbus_reader::frame;
use modbus_reader::transport::{Rtu, Transport};

/// Small deterministic PRNG (xorshift64*), so a failure reproduces.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    fn bytes(&mut self, max: usize) -> Vec<u8> {
        let n = self.below(max + 1);
        (0..n).map(|_| self.next() as u8).collect()
    }

    /// Flips, replaces, inserts, removes or truncates a few bytes.
    fn mutate(&mut self, mut v: Vec<u8>) -> Vec<u8> {
        for _ in 0..1 + self.below(4) {
            let i = self.below(v.len());
            match self.below(6) {
                0 if !v.is_empty() => v[i] ^= 1 << self.below(8),
                1 if !v.is_empty() => v[i] = self.next() as u8,
                2 if !v.is_empty() => v[i] = [0, 0x7f, 0x80, 0xff][self.below(4)],
                3 => v.insert(i, self.next() as u8),
                4 if !v.is_empty() => {
                    v.remove(i);
                }
                _ => v.truncate(i),
            }
        }
        v
    }
}

/// Iterations per fuzz test; `EDGESLOT_FUZZ_ITERS` raises it for long runs.
fn iters(default: usize) -> usize {
    std::env::var("EDGESLOT_FUZZ_ITERS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(default)
}

/// A valid read response PDU for `count` registers.
fn response(r: &mut Rng, function: u8, count: u16) -> Vec<u8> {
    let mut pdu = vec![function, (2 * count) as u8];
    for _ in 0..2 * count {
        pdu.push(r.next() as u8);
    }
    pdu
}

#[test]
fn fuzz_frame_parsers() {
    let mut r = Rng(0x5eed_0002);
    for _ in 0..iters(50_000) {
        let function = [3, 4, r.next() as u8][r.below(3)];
        let count = r.below(126) as u16;
        let valid = response(&mut r, function, count);
        let pdu = if r.below(4) == 0 {
            r.bytes(260)
        } else {
            r.mutate(valid)
        };
        let _ = frame::parse_read_response(function, count, &pdu);
        let unit = r.next() as u8;
        let rtu = frame::rtu_frame(unit, &pdu);
        if !pdu.is_empty() {
            assert_eq!(frame::rtu_unframe(&rtu).unwrap(), (unit, &pdu[..]));
        }
        let bad = r.mutate(rtu);
        if let Ok((_, p)) = frame::rtu_unframe(&bad) {
            let _ = frame::parse_read_response(function, count, p);
        }
    }
}

#[test]
fn fuzz_rtu_transport_against_a_hostile_device() {
    let mut r = Rng(0x5eed_0003);
    for _ in 0..iters(300) {
        let (a, mut dev) = UnixStream::pair().unwrap();
        let count = 1 + r.below(125) as u16;
        let valid = frame::rtu_frame(1, &response(&mut r, 3, count));
        let answer = if r.below(4) == 0 {
            r.bytes(300)
        } else {
            r.mutate(valid)
        };
        let t = std::thread::spawn(move || {
            let mut req = [0u8; 8];
            dev.read_exact(&mut req).unwrap();
            let _ = dev.write_all(&answer);
            // Closing ends a short answer at once instead of a timeout.
        });
        let mut rtu = Rtu::new(a, Duration::from_millis(200));
        if let Ok(v) = rtu.read(1, 3, 0, count) {
            assert_eq!(v.len(), count as usize);
        }
        t.join().unwrap();
    }
}
