//! Modbus PDUs and their RTU (CRC-16) and TCP (MBAP) framing.

/// Function code: read holding registers.
pub const READ_HOLDING: u8 = 3;
/// Function code: read input registers.
pub const READ_INPUT: u8 = 4;
/// Most registers one read may return.
pub const MAX_REGISTERS: u16 = 125;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// No (complete) answer within the timeout.
    Timeout,
    /// The device answered with an exception code.
    Exception(u8),
    /// CRC mismatch, wrong unit/function/length, truncated frame.
    BadFrame(&'static str),
    Io(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Timeout => write!(f, "timeout"),
            Error::Exception(c) => write!(f, "exception {c}"),
            Error::BadFrame(w) => write!(f, "bad frame: {w}"),
            Error::Io(e) => write!(f, "i/o: {e}"),
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        match e.kind() {
            std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock => Error::Timeout,
            _ => Error::Io(e.to_string()),
        }
    }
}

/// CRC-16/MODBUS (poly 0xA001 reflected, init 0xFFFF).
pub fn crc16(data: &[u8]) -> u16 {
    let mut crc = 0xFFFFu16;
    for b in data {
        crc ^= u16::from(*b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xA001
            } else {
                crc >> 1
            };
        }
    }
    crc
}

/// PDU of a read request.
pub fn read_request(function: u8, addr: u16, count: u16) -> [u8; 5] {
    let [ah, al] = addr.to_be_bytes();
    let [ch, cl] = count.to_be_bytes();
    [function, ah, al, ch, cl]
}

/// RTU frame: unit, PDU, CRC (low byte first).
pub fn rtu_frame(unit: u8, pdu: &[u8]) -> Vec<u8> {
    let mut f = Vec::with_capacity(pdu.len() + 3);
    f.push(unit);
    f.extend_from_slice(pdu);
    let crc = crc16(&f);
    f.extend_from_slice(&crc.to_le_bytes());
    f
}

/// Splits a complete RTU frame into (unit, PDU) after checking the CRC.
pub fn rtu_unframe(frame: &[u8]) -> Result<(u8, &[u8]), Error> {
    if frame.len() < 4 {
        return Err(Error::BadFrame("short RTU frame"));
    }
    let (body, crc) = frame.split_at(frame.len() - 2);
    if crc16(body).to_le_bytes() != [crc[0], crc[1]] {
        return Err(Error::BadFrame("CRC mismatch"));
    }
    Ok((body[0], &body[1..]))
}

/// Length of the RTU response to a read of `count` registers, given its
/// first two bytes (unit, function): exceptions are 5 bytes.
pub fn rtu_response_len(function_byte: u8, count: u16) -> usize {
    if function_byte & 0x80 != 0 {
        5
    } else {
        5 + 2 * count as usize
    }
}

/// TCP frame: MBAP header (transaction, protocol 0, length, unit) + PDU.
pub fn tcp_frame(transaction: u16, unit: u8, pdu: &[u8]) -> Vec<u8> {
    let mut f = Vec::with_capacity(7 + pdu.len());
    f.extend_from_slice(&transaction.to_be_bytes());
    f.extend_from_slice(&[0, 0]);
    f.extend_from_slice(&((pdu.len() + 1) as u16).to_be_bytes());
    f.push(unit);
    f.extend_from_slice(pdu);
    f
}

/// Decodes a read response PDU into register values.
pub fn parse_read_response(function: u8, count: u16, pdu: &[u8]) -> Result<Vec<u16>, Error> {
    match pdu {
        [f, code, ..] if *f == function | 0x80 => Err(Error::Exception(*code)),
        [f, n, data @ ..] if *f == function => {
            if *n as usize != 2 * count as usize || data.len() != *n as usize {
                return Err(Error::BadFrame("byte count mismatch"));
            }
            Ok(data
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_be_bytes(*c))
                .collect())
        }
        _ => Err(Error::BadFrame("unexpected function")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_known_vector() {
        // 01 03 00 00 00 0A -> CRC C5 CD (sent low byte first: C5 CD).
        let f = rtu_frame(1, &read_request(READ_HOLDING, 0, 10));
        assert_eq!(f, [0x01, 0x03, 0x00, 0x00, 0x00, 0x0A, 0xC5, 0xCD]);
        assert_eq!(rtu_unframe(&f).unwrap(), (1, &f[1..6]));
    }

    #[test]
    fn corrupted_frame_is_rejected() {
        let mut f = rtu_frame(1, &read_request(READ_INPUT, 7, 2));
        f[3] ^= 1;
        assert_eq!(rtu_unframe(&f), Err(Error::BadFrame("CRC mismatch")));
    }

    #[test]
    fn responses_and_exceptions() {
        assert_eq!(
            parse_read_response(3, 2, &[3, 4, 0, 1, 0xFF, 0xFE]).unwrap(),
            vec![1, 0xFFFE]
        );
        assert_eq!(
            parse_read_response(3, 2, &[0x83, 2]),
            Err(Error::Exception(2))
        );
        assert!(parse_read_response(3, 2, &[3, 2, 0, 1]).is_err());
        assert_eq!(rtu_response_len(0x83, 10), 5);
        assert_eq!(rtu_response_len(0x03, 10), 25);
    }

    #[test]
    fn tcp_header() {
        let f = tcp_frame(0x1234, 9, &read_request(READ_INPUT, 1, 1));
        assert_eq!(&f[..7], &[0x12, 0x34, 0, 0, 0, 6, 9]);
    }
}
