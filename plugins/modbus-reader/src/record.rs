//! Records published by `modbus-reader`.
//!
//! Values topic, 24 bytes: `u64 unix_ms, u32 point index, u16 status,
//! u16 exception code, f64 value` (little-endian; value is NaN unless OK).
//! Stats topic (`<topic>/stats`), 32 bytes: `u64 ok, u64 timeouts,
//! u64 exceptions, u64 bad frames` — totals since start.

pub const VALUE_RECORD: u32 = 24;
pub const STATS_RECORD: u32 = 32;

pub const STATUS_OK: u16 = 0;
pub const STATUS_TIMEOUT: u16 = 1;
pub const STATUS_EXCEPTION: u16 = 2;
pub const STATUS_BAD_FRAME: u16 = 3;
pub const STATUS_IO: u16 = 4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Value {
    pub unix_ms: u64,
    pub point: u32,
    pub status: u16,
    pub code: u16,
    pub value: f64,
}

impl Value {
    pub fn encode(&self, out: &mut [u8]) {
        out[..8].copy_from_slice(&self.unix_ms.to_le_bytes());
        out[8..12].copy_from_slice(&self.point.to_le_bytes());
        out[12..14].copy_from_slice(&self.status.to_le_bytes());
        out[14..16].copy_from_slice(&self.code.to_le_bytes());
        out[16..24].copy_from_slice(&self.value.to_le_bytes());
    }

    pub fn decode(b: &[u8]) -> Self {
        Self {
            unix_ms: u64::from_le_bytes(b[..8].try_into().unwrap()),
            point: u32::from_le_bytes(b[8..12].try_into().unwrap()),
            status: u16::from_le_bytes(b[12..14].try_into().unwrap()),
            code: u16::from_le_bytes(b[14..16].try_into().unwrap()),
            value: f64::from_le_bytes(b[16..24].try_into().unwrap()),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
    pub ok: u64,
    pub timeouts: u64,
    pub exceptions: u64,
    pub bad_frames: u64,
}

impl Stats {
    pub fn encode(&self, out: &mut [u8]) {
        for (i, v) in [self.ok, self.timeouts, self.exceptions, self.bad_frames]
            .into_iter()
            .enumerate()
        {
            out[i * 8..i * 8 + 8].copy_from_slice(&v.to_le_bytes());
        }
    }

    pub fn decode(b: &[u8]) -> Self {
        let f = |i: usize| u64::from_le_bytes(b[i * 8..i * 8 + 8].try_into().unwrap());
        Self {
            ok: f(0),
            timeouts: f(1),
            exceptions: f(2),
            bad_frames: f(3),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let v = Value {
            unix_ms: 7,
            point: 2,
            status: STATUS_EXCEPTION,
            code: 2,
            value: f64::NAN,
        };
        let mut b = [0u8; 24];
        v.encode(&mut b);
        let d = Value::decode(&b);
        assert_eq!((d.unix_ms, d.point, d.status, d.code), (7, 2, 2, 2));
        let s = Stats {
            ok: 1,
            timeouts: 2,
            exceptions: 3,
            bad_frames: 4,
        };
        let mut b = [0u8; 32];
        s.encode(&mut b);
        assert_eq!(Stats::decode(&b), s);
    }
}
