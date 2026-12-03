//! Fuzz-style tests with deterministic random input: broker packets, a
//! spool left corrupted by a power cut, and field specs must never panic.

use std::fs;
use std::io::Cursor;
use std::sync::Arc;

use mqtt_bridge::format;
use mqtt_bridge::mqtt;
use mqtt_bridge::outbox::{Entry, Spool};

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

#[test]
fn fuzz_packet_reader_and_parsers() {
    let mut r = Rng(0x5eed_0004);
    let samples = [
        mqtt::publish("a/b", 7, b"payload", false),
        mqtt::publish("x", 1, &[0; 300], true),
        mqtt::puback(9),
        mqtt::connack(0),
        mqtt::pingresp(),
        mqtt::connect("client", 30, None, None),
    ];
    for _ in 0..iters(50_000) {
        let mut stream = Vec::new();
        for _ in 0..1 + r.below(3) {
            let i = r.below(samples.len());
            stream.extend(r.mutate(samples[i].clone()));
        }
        if r.below(4) == 0 {
            stream = r.bytes(400);
        }
        let mut c = Cursor::new(stream);
        while let Ok(Some(p)) = mqtt::read_packet(&mut c) {
            let _ = mqtt::parse_publish(&p);
            let _ = mqtt::parse_connect(&p);
            let _ = mqtt::packet_id(&p.body);
        }
    }
}

#[test]
fn fuzz_corrupted_spool_is_read_without_panic() {
    let mut r = Rng(0x5eed_0005);
    let d = std::env::temp_dir().join(format!("edgeslot-fuzz-spool-{}", std::process::id()));
    for _ in 0..iters(400) {
        let _ = fs::remove_dir_all(&d);
        // A real spool, then damage to its segment files.
        let mut s = Spool::open(&d, 2000).unwrap();
        for i in 0..1 + r.below(40) {
            let e = Entry::new(Arc::from("t/x"), vec![i as u8; r.below(40)]);
            s.append(&e).unwrap();
        }
        drop(s);
        for f in fs::read_dir(&d).unwrap() {
            let p = f.unwrap().path();
            let data = fs::read(&p).unwrap();
            fs::write(&p, r.mutate(data)).unwrap();
        }
        let mut s = Spool::open(&d, 2000).unwrap();
        let mut n = 0;
        while let Ok(Some(e)) = s.pop() {
            s.ack(e.seg.unwrap());
            n += 1;
            assert!(n < 10_000);
        }
    }
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn fuzz_field_specs_and_records() {
    let mut r = Rng(0x5eed_0006);
    let sample = b"temp:f32,_:u16,count:u64,flag:i8".to_vec();
    for _ in 0..iters(50_000) {
        let spec = String::from_utf8_lossy(&r.mutate(sample.clone())).into_owned();
        if let Ok(fields) = format::parse_fields(&spec) {
            let rec = r.bytes(2 * format::width(&fields));
            let _ = format::to_json(&fields, &rec);
        }
    }
}
