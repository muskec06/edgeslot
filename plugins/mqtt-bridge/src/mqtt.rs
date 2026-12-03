//! The subset of MQTT 3.1.1 a QoS 1 publisher needs.

use std::io::{self, Read};

pub const CONNECT: u8 = 1;
pub const CONNACK: u8 = 2;
pub const PUBLISH: u8 = 3;
pub const PUBACK: u8 = 4;
pub const PINGREQ: u8 = 12;
pub const PINGRESP: u8 = 13;
pub const DISCONNECT: u8 = 14;

/// Largest packet we accept from a broker (we only expect tiny ones).
const MAX_INCOMING: usize = 1 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    /// Packet type (high nibble of the first byte).
    pub kind: u8,
    /// Low nibble of the first byte.
    pub flags: u8,
    pub body: Vec<u8>,
}

fn put_len(out: &mut Vec<u8>, mut n: usize) {
    loop {
        let mut b = (n % 128) as u8;
        n /= 128;
        if n > 0 {
            b |= 0x80;
        }
        out.push(b);
        if n == 0 {
            break;
        }
    }
}

fn put_str(out: &mut Vec<u8>, s: &[u8]) {
    out.extend_from_slice(&(s.len() as u16).to_be_bytes());
    out.extend_from_slice(s);
}

fn packet(first: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![first];
    put_len(&mut out, body.len());
    out.extend_from_slice(body);
    out
}

/// CONNECT with a clean session. `password` needs `username` (MQTT 3.1.1).
pub fn connect(
    client_id: &str,
    keepalive_s: u16,
    username: Option<&str>,
    password: Option<&[u8]>,
) -> Vec<u8> {
    let mut b = Vec::new();
    put_str(&mut b, b"MQTT");
    b.push(4);
    let mut flags = 0x02;
    if username.is_some() {
        flags |= 0x80;
        if password.is_some() {
            flags |= 0x40;
        }
    }
    b.push(flags);
    b.extend_from_slice(&keepalive_s.to_be_bytes());
    put_str(&mut b, client_id.as_bytes());
    if let Some(u) = username {
        put_str(&mut b, u.as_bytes());
        if let Some(p) = password {
            put_str(&mut b, p);
        }
    }
    packet(CONNECT << 4, &b)
}

/// PUBLISH at QoS 1.
pub fn publish(topic: &str, packet_id: u16, payload: &[u8], dup: bool) -> Vec<u8> {
    let mut b = Vec::with_capacity(topic.len() + payload.len() + 4);
    put_str(&mut b, topic.as_bytes());
    b.extend_from_slice(&packet_id.to_be_bytes());
    b.extend_from_slice(payload);
    packet((PUBLISH << 4) | 0x02 | if dup { 0x08 } else { 0 }, &b)
}

pub fn puback(packet_id: u16) -> Vec<u8> {
    packet(PUBACK << 4, &packet_id.to_be_bytes())
}

pub fn pingreq() -> Vec<u8> {
    vec![PINGREQ << 4, 0]
}

pub fn pingresp() -> Vec<u8> {
    vec![PINGRESP << 4, 0]
}

pub fn disconnect() -> Vec<u8> {
    vec![DISCONNECT << 4, 0]
}

/// CONNACK with return code `rc` (0 = accepted).
pub fn connack(rc: u8) -> Vec<u8> {
    vec![CONNACK << 4, 2, 0, rc]
}

/// Reads one packet; `Ok(None)` on a clean end of stream before it starts.
pub fn read_packet(r: &mut impl Read) -> io::Result<Option<Packet>> {
    let mut first = [0u8; 1];
    match r.read(&mut first) {
        Ok(0) => return Ok(None),
        Ok(_) => {}
        Err(e) => return Err(e),
    }
    let mut len = 0usize;
    for i in 0..4 {
        let mut b = [0u8; 1];
        r.read_exact(&mut b)?;
        len |= usize::from(b[0] & 0x7f) << (7 * i);
        if b[0] & 0x80 == 0 {
            break;
        }
        if i == 3 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "bad length"));
        }
    }
    if len > MAX_INCOMING {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "packet too large",
        ));
    }
    let mut body = vec![0u8; len];
    r.read_exact(&mut body)?;
    Ok(Some(Packet {
        kind: first[0] >> 4,
        flags: first[0] & 0x0f,
        body,
    }))
}

/// Packet id of a PUBACK body.
pub fn packet_id(body: &[u8]) -> Option<u16> {
    Some(u16::from_be_bytes([*body.first()?, *body.get(1)?]))
}

/// (topic, packet id if QoS > 0, payload) of a PUBLISH.
pub fn parse_publish(p: &Packet) -> Option<(String, Option<u16>, Vec<u8>)> {
    let n = u16::from_be_bytes([*p.body.first()?, *p.body.get(1)?]) as usize;
    let topic = String::from_utf8(p.body.get(2..2 + n)?.to_vec()).ok()?;
    let mut rest = &p.body[2 + n..];
    let id = if (p.flags >> 1) & 3 > 0 {
        let id = packet_id(rest)?;
        rest = &rest[2..];
        Some(id)
    } else {
        None
    };
    Some((topic, id, rest.to_vec()))
}

/// Client id from a CONNECT body.
pub fn parse_connect(p: &Packet) -> Option<String> {
    // "MQTT" (6 bytes), level, flags, keepalive (2) -> payload at 10.
    let b = &p.body;
    if b.get(..6)? != b"\x00\x04MQTT" {
        return None;
    }
    let n = u16::from_be_bytes([*b.get(10)?, *b.get(11)?]) as usize;
    String::from_utf8(b.get(12..12 + n)?.to_vec()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remaining_length_encoding() {
        for n in [0usize, 127, 128, 16_383, 16_384, 1 << 20] {
            let mut v = vec![0x30];
            put_len(&mut v, n);
            v.resize(v.len() + n, 7);
            let p = read_packet(&mut v.as_slice()).unwrap().unwrap();
            assert_eq!(p.body.len(), n);
        }
    }

    #[test]
    fn publish_roundtrip() {
        let b = publish("a/b", 513, b"xyz", true);
        assert_eq!(b[0], 0x3A);
        let p = read_packet(&mut b.as_slice()).unwrap().unwrap();
        assert_eq!(p.kind, PUBLISH);
        assert_eq!(
            parse_publish(&p).unwrap(),
            ("a/b".to_string(), Some(513), b"xyz".to_vec())
        );
    }

    #[test]
    fn connect_layout() {
        let b = connect("edge-1", 30, Some("u"), Some(b"p"));
        let p = read_packet(&mut b.as_slice()).unwrap().unwrap();
        assert_eq!(p.kind, CONNECT);
        assert_eq!(p.body[7], 0xC2);
        assert_eq!(parse_connect(&p).unwrap(), "edge-1");
    }
}
