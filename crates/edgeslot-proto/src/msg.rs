//! Control messages. Encoding: `u32 length` (of the rest, little-endian),
//! `u8 tag`, then the fields; strings are `u16 length` + UTF-8.

use std::fmt;

/// Largest encoded message.
pub const MAX_FRAME: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Publish,
    Subscribe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    BadMessage,
    VersionMismatch,
    NotPermitted,
    UnknownTopic,
    Internal,
    Other(u16),
}

impl ErrorCode {
    fn to_u16(self) -> u16 {
        match self {
            Self::BadMessage => 1,
            Self::VersionMismatch => 2,
            Self::NotPermitted => 3,
            Self::UnknownTopic => 4,
            Self::Internal => 5,
            Self::Other(v) => v,
        }
    }

    fn from_u16(v: u16) -> Self {
        match v {
            1 => Self::BadMessage,
            2 => Self::VersionMismatch,
            3 => Self::NotPermitted,
            4 => Self::UnknownTopic,
            5 => Self::Internal,
            v => Self::Other(v),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Msg {
    /// Plugin → runtime, first message.
    Hello {
        version: u32,
    },
    /// Runtime → plugin, answer to `Hello`.
    Welcome {
        version: u32,
        name: String,
    },
    /// Plugin → runtime: open a topic for publishing or subscribing.
    Open {
        kind: Kind,
        topic: String,
    },
    /// Runtime → plugin, carries two fds: ring, signal.
    Granted {
        kind: Kind,
        topic: String,
        record_size: u32,
        capacity: u32,
        ring_len: u64,
        signal_len: u64,
    },
    Error {
        code: ErrorCode,
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeError(pub &'static str);

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "malformed message: {}", self.0)
    }
}

impl std::error::Error for DecodeError {}

const T_HELLO: u8 = 1;
const T_WELCOME: u8 = 2;
const T_OPEN: u8 = 3;
const T_GRANTED: u8 = 4;
const T_ERROR: u8 = 5;

struct Enc(Vec<u8>);

impl Enc {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn str(&mut self, s: &str) {
        let b = &s.as_bytes()[..s.len().min(u16::MAX as usize)];
        self.u16(b.len() as u16);
        self.0.extend_from_slice(b);
    }
    fn kind(&mut self, k: Kind) {
        self.u8(match k {
            Kind::Publish => 0,
            Kind::Subscribe => 1,
        });
    }
}

struct Dec<'a>(&'a [u8]);

impl<'a> Dec<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        if self.0.len() < n {
            return Err(DecodeError("truncated"));
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, DecodeError> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32, DecodeError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, DecodeError> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn str(&mut self) -> Result<String, DecodeError> {
        let n = self.u16()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| DecodeError("invalid UTF-8"))
    }
    fn kind(&mut self) -> Result<Kind, DecodeError> {
        match self.u8()? {
            0 => Ok(Kind::Publish),
            1 => Ok(Kind::Subscribe),
            _ => Err(DecodeError("unknown kind")),
        }
    }
}

impl Msg {
    /// Encodes with the length prefix.
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc(vec![0; 4]);
        match self {
            Msg::Hello { version } => {
                e.u8(T_HELLO);
                e.u32(*version);
            }
            Msg::Welcome { version, name } => {
                e.u8(T_WELCOME);
                e.u32(*version);
                e.str(name);
            }
            Msg::Open { kind, topic } => {
                e.u8(T_OPEN);
                e.kind(*kind);
                e.str(topic);
            }
            Msg::Granted {
                kind,
                topic,
                record_size,
                capacity,
                ring_len,
                signal_len,
            } => {
                e.u8(T_GRANTED);
                e.kind(*kind);
                e.str(topic);
                e.u32(*record_size);
                e.u32(*capacity);
                e.u64(*ring_len);
                e.u64(*signal_len);
            }
            Msg::Error { code, message } => {
                e.u8(T_ERROR);
                e.u16(code.to_u16());
                e.str(message);
            }
        }
        let len = (e.0.len() - 4) as u32;
        e.0[..4].copy_from_slice(&len.to_le_bytes());
        e.0
    }

    /// Decodes one complete frame (length prefix included).
    pub fn decode(frame: &[u8]) -> Result<Msg, DecodeError> {
        let mut d = Dec(frame);
        let len = d.u32()? as usize;
        if len != d.0.len() {
            return Err(DecodeError("length prefix does not match frame"));
        }
        let msg = match d.u8()? {
            T_HELLO => Msg::Hello { version: d.u32()? },
            T_WELCOME => Msg::Welcome {
                version: d.u32()?,
                name: d.str()?,
            },
            T_OPEN => Msg::Open {
                kind: d.kind()?,
                topic: d.str()?,
            },
            T_GRANTED => Msg::Granted {
                kind: d.kind()?,
                topic: d.str()?,
                record_size: d.u32()?,
                capacity: d.u32()?,
                ring_len: d.u64()?,
                signal_len: d.u64()?,
            },
            T_ERROR => Msg::Error {
                code: ErrorCode::from_u16(d.u16()?),
                message: d.str()?,
            },
            _ => return Err(DecodeError("unknown message tag")),
        };
        if !d.0.is_empty() {
            return Err(DecodeError("trailing bytes"));
        }
        Ok(msg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<Msg> {
        vec![
            Msg::Hello { version: 1 },
            Msg::Welcome {
                version: 1,
                name: "meter".into(),
            },
            Msg::Open {
                kind: Kind::Subscribe,
                topic: "a/b".into(),
            },
            Msg::Granted {
                kind: Kind::Publish,
                topic: "a/b".into(),
                record_size: 64,
                capacity: 128,
                ring_len: 8192,
                signal_len: 64,
            },
            Msg::Error {
                code: ErrorCode::NotPermitted,
                message: "no".into(),
            },
        ]
    }

    #[test]
    fn roundtrip() {
        for m in all() {
            let b = m.encode();
            assert!(b.len() <= MAX_FRAME);
            assert_eq!(Msg::decode(&b).unwrap(), m);
        }
    }

    #[test]
    fn rejects_bad_frames() {
        let b = Msg::Hello { version: 1 }.encode();
        assert!(Msg::decode(&b[..b.len() - 1]).is_err());
        let mut extra = b.clone();
        extra.push(0);
        assert!(Msg::decode(&extra).is_err());
        assert!(Msg::decode(&[1, 0, 0, 0, 99]).is_err());
        assert!(Msg::decode(&[]).is_err());
    }
}
