//! A small deterministic Modbus slave for tests and manual trials.
//!
//! Register banks: `holding[i] = i * 10`, `input[i] = 1000 + i` for
//! `i < size`; reads past the end answer exception 2 (illegal address).
//! Requests for other units get no answer at all (the reader times out).

use std::io::{Read, Write};
use std::net::TcpListener;

use crate::frame::{self, READ_HOLDING, READ_INPUT};

#[derive(Debug, Clone)]
pub struct Sim {
    pub unit: u8,
    pub holding: Vec<u16>,
    pub input: Vec<u16>,
    /// Corrupt the CRC of every n-th RTU answer (0 = never).
    pub corrupt_every: u32,
    answered: u32,
}

impl Sim {
    pub fn new(unit: u8, size: u16) -> Self {
        Self {
            unit,
            holding: (0..size).map(|i| i.wrapping_mul(10)).collect(),
            input: (0..size).map(|i| 1000u16.wrapping_add(i)).collect(),
            corrupt_every: 0,
            answered: 0,
        }
    }

    /// Answer PDU for a request PDU addressed to `unit`, or None to stay silent.
    pub fn respond(&mut self, unit: u8, pdu: &[u8]) -> Option<Vec<u8>> {
        if unit != self.unit || pdu.is_empty() {
            return None;
        }
        let function = pdu[0];
        let bank = match function {
            READ_HOLDING => &self.holding,
            READ_INPUT => &self.input,
            // This simulator, like the reader, has no write functions.
            f => return Some(vec![f | 0x80, 1]),
        };
        if pdu.len() != 5 {
            return Some(vec![function | 0x80, 3]);
        }
        let addr = u16::from_be_bytes([pdu[1], pdu[2]]) as usize;
        let count = u16::from_be_bytes([pdu[3], pdu[4]]) as usize;
        if count == 0 || count > frame::MAX_REGISTERS as usize {
            return Some(vec![function | 0x80, 3]);
        }
        let Some(regs) = bank.get(addr..addr + count) else {
            return Some(vec![function | 0x80, 2]);
        };
        let mut out = vec![function, (2 * count) as u8];
        for r in regs {
            out.extend_from_slice(&r.to_be_bytes());
        }
        Some(out)
    }

    /// Serves RTU requests (always 8 bytes for FC 3/4) until the stream ends.
    pub fn serve_rtu(mut self, mut port: impl Read + Write) {
        let mut req = [0u8; 8];
        while port.read_exact(&mut req).is_ok() {
            let Ok((unit, pdu)) = frame::rtu_unframe(&req) else {
                continue; // a real slave stays silent on CRC errors
            };
            let Some(answer) = self.respond(unit, pdu) else {
                continue;
            };
            let mut f = frame::rtu_frame(unit, &answer);
            self.answered += 1;
            if self.corrupt_every != 0 && self.answered.is_multiple_of(self.corrupt_every) {
                let last = f.len() - 1;
                f[last] ^= 0xFF;
            }
            if port.write_all(&f).is_err() {
                return;
            }
        }
    }

    /// Serves Modbus TCP, one thread per connection, until accept fails.
    pub fn serve_tcp(self, listener: TcpListener) {
        for conn in listener.incoming() {
            let Ok(mut s) = conn else { return };
            let mut sim = self.clone();
            std::thread::spawn(move || {
                let mut mbap = [0u8; 7];
                while s.read_exact(&mut mbap).is_ok() {
                    let len = u16::from_be_bytes([mbap[4], mbap[5]]) as usize;
                    let mut pdu = vec![0u8; len.saturating_sub(1)];
                    if s.read_exact(&mut pdu).is_err() {
                        return;
                    }
                    let tid = u16::from_be_bytes([mbap[0], mbap[1]]);
                    if let Some(answer) = sim.respond(mbap[6], &pdu) {
                        if s.write_all(&frame::tcp_frame(tid, mbap[6], &answer))
                            .is_err()
                        {
                            return;
                        }
                    }
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::Error;
    use crate::transport::{Rtu, Tcp, Transport};
    use std::os::unix::net::UnixStream;
    use std::time::Duration;

    #[test]
    fn rtu_roundtrip_over_socket() {
        let (a, b) = UnixStream::pair().unwrap();
        let mut sim = Sim::new(1, 100);
        sim.corrupt_every = 3;
        std::thread::spawn(move || sim.serve_rtu(b));
        let mut rtu = Rtu::new(a, Duration::from_millis(300));
        assert_eq!(rtu.read(1, READ_HOLDING, 2, 3).unwrap(), vec![20, 30, 40]);
        assert_eq!(rtu.read(1, READ_INPUT, 99, 1).unwrap(), vec![1099]);
        assert_eq!(
            rtu.read(1, READ_INPUT, 0, 1),
            Err(Error::BadFrame("CRC mismatch"))
        );
        assert_eq!(rtu.read(1, READ_INPUT, 99, 2), Err(Error::Exception(2)));
        assert_eq!(rtu.read(7, READ_INPUT, 0, 1), Err(Error::Timeout));
        assert_eq!(rtu.read(1, READ_INPUT, 5, 1).unwrap(), vec![1005]);
    }

    #[test]
    fn tcp_roundtrip() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap().to_string();
        std::thread::spawn(move || Sim::new(5, 10).serve_tcp(l));
        let mut tcp = Tcp::new(&addr, Duration::from_millis(300));
        assert_eq!(tcp.read(5, READ_HOLDING, 1, 2).unwrap(), vec![10, 20]);
        assert_eq!(tcp.read(5, READ_HOLDING, 9, 2), Err(Error::Exception(2)));
        assert_eq!(tcp.read(4, READ_HOLDING, 0, 1), Err(Error::Timeout));
        // The late-answer skip keeps the connection usable after a timeout.
        assert_eq!(tcp.read(5, READ_INPUT, 3, 1).unwrap(), vec![1003]);
    }
}
