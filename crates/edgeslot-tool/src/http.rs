//! A small HTTP/1.1 client for GET requests, standard library only.
//!
//! Plain `http://` only (D-069): every byte that matters is verified
//! against the signed index and the package signature, so transport
//! encryption is not what makes a download safe. Supports byte ranges
//! (to resume a download), chunked bodies and up to five redirects.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const IO_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_REDIRECTS: usize = 5;
const MAX_HEADER: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Url {
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl Url {
    pub fn parse(s: &str) -> Result<Url, String> {
        let rest = match s.split_once("://") {
            Some(("http", rest)) => rest,
            Some(("https", _)) => {
                return Err(format!(
                    "{s}: https is not supported (D-069); use http:// (the index and packages are signed) or a local folder"
                ))
            }
            _ => return Err(format!("{s}: not an http:// URL")),
        };
        let (authority, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        let (host, port) = if let Some(v6) = authority.strip_prefix('[') {
            let (h, after) = v6.split_once(']').ok_or(format!("{s}: bad host"))?;
            match after.strip_prefix(':') {
                Some(p) => (h, p.parse().map_err(|_| format!("{s}: bad port"))?),
                None if after.is_empty() => (h, 80),
                None => return Err(format!("{s}: bad host")),
            }
        } else {
            match authority.rsplit_once(':') {
                Some((h, p)) => (h, p.parse().map_err(|_| format!("{s}: bad port"))?),
                None => (authority, 80),
            }
        };
        if host.is_empty() || authority.contains('@') {
            return Err(format!("{s}: bad host"));
        }
        Ok(Url {
            host: host.to_string(),
            port,
            path: path.to_string(),
        })
    }

    /// Resolves `rel` (a path or an absolute URL) against this URL.
    pub fn join(&self, rel: &str) -> Result<Url, String> {
        if rel.contains("://") {
            return Url::parse(rel);
        }
        let path = if rel.starts_with('/') {
            rel.to_string()
        } else {
            let dir = &self.path[..=self.path.rfind('/').unwrap_or(0)];
            format!("{dir}{rel}")
        };
        Ok(Url {
            path,
            ..self.clone()
        })
    }

    fn host_header(&self) -> String {
        let h = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        if self.port == 80 {
            h
        } else {
            format!("{h}:{}", self.port)
        }
    }
}

/// What a GET returned.
#[derive(Debug)]
pub struct Response {
    /// 200, or 206 when a range was asked for and honoured.
    pub status: u16,
    /// Bytes written to the sink.
    pub written: u64,
}

fn connect(url: &Url) -> io::Result<TcpStream> {
    let mut last = io::Error::new(io::ErrorKind::NotFound, "no address");
    for addr in (url.host.as_str(), url.port).to_socket_addrs()? {
        match TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT) {
            Ok(s) => {
                s.set_read_timeout(Some(IO_TIMEOUT))?;
                s.set_write_timeout(Some(IO_TIMEOUT))?;
                return Ok(s);
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

fn bad(msg: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

/// GETs `url` into `sink`. With `from`, asks for the bytes from that
/// offset on; the caller must check `status` (206: appended from `from`,
/// 200: the whole body). Any other final status is an error.
pub fn get(url: &Url, from: Option<u64>, sink: &mut dyn Write) -> io::Result<Response> {
    let mut url = url.clone();
    for _ in 0..=MAX_REDIRECTS {
        let mut s = connect(&url)?;
        let range = from
            .map(|n| format!("Range: bytes={n}-\r\n"))
            .unwrap_or_default();
        write!(
            s,
            "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: edgeslot/{}\r\nAccept-Encoding: identity\r\n{range}Connection: close\r\n\r\n",
            url.path,
            url.host_header(),
            env!("CARGO_PKG_VERSION")
        )?;
        let mut r = BufReader::new(s);
        let (status, headers) = read_head(&mut r)?;
        let header = |name: &str| {
            headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(name))
                .map(|(_, v)| v.as_str())
        };
        if (300..400).contains(&status) {
            let loc =
                header("location").ok_or_else(|| bad(format!("{status} without Location")))?;
            url = url.join(loc).map_err(bad)?;
            continue;
        }
        if status == 206 {
            let start = header("content-range")
                .and_then(|v| v.strip_prefix("bytes "))
                .and_then(|v| v.split('-').next())
                .and_then(|v| v.parse::<u64>().ok());
            if start != from {
                return Err(bad(format!("206 for another range ({start:?})")));
            }
        } else if status != 200 {
            return Err(io::Error::new(
                if status == 404 {
                    io::ErrorKind::NotFound
                } else {
                    io::ErrorKind::Other
                },
                format!("http {status} for {}", url.path),
            ));
        }
        let chunked =
            header("transfer-encoding").is_some_and(|v| v.eq_ignore_ascii_case("chunked"));
        let length = header("content-length").and_then(|v| v.parse::<u64>().ok());
        let written = if chunked {
            read_chunked(&mut r, sink)?
        } else if let Some(n) = length {
            let got = io::copy(&mut (&mut r).take(n), sink)?;
            if got != n {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    format!("body cut after {got} of {n} bytes"),
                ));
            }
            got
        } else {
            io::copy(&mut r, sink)?
        };
        return Ok(Response { status, written });
    }
    Err(bad(format!("more than {MAX_REDIRECTS} redirects")))
}

fn read_line(r: &mut impl BufRead, budget: &mut usize) -> io::Result<String> {
    let mut line = Vec::new();
    let n = r
        .by_ref()
        .take(*budget as u64)
        .read_until(b'\n', &mut line)?;
    *budget = budget.saturating_sub(n);
    if !line.ends_with(b"\n") {
        return Err(bad("truncated or oversized response head".into()));
    }
    Ok(String::from_utf8_lossy(&line).trim_end().to_string())
}

fn read_head(r: &mut impl BufRead) -> io::Result<(u16, Vec<(String, String)>)> {
    let mut budget = MAX_HEADER;
    let status_line = read_line(r, &mut budget)?;
    let status = status_line
        .strip_prefix("HTTP/1.")
        .and_then(|s| s.get(2..5))
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| bad(format!("bad status line {status_line:?}")))?;
    let mut headers = Vec::new();
    loop {
        let l = read_line(r, &mut budget)?;
        if l.is_empty() {
            return Ok((status, headers));
        }
        if let Some((k, v)) = l.split_once(':') {
            headers.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
}

fn read_chunked(r: &mut impl BufRead, sink: &mut dyn Write) -> io::Result<u64> {
    let mut total = 0;
    loop {
        let mut budget = 1024;
        let l = read_line(r, &mut budget)?;
        let size = u64::from_str_radix(l.split(';').next().unwrap_or("").trim(), 16)
            .map_err(|_| bad(format!("bad chunk size {l:?}")))?;
        if size == 0 {
            // Trailers until an empty line.
            while !read_line(r, &mut budget)?.is_empty() {}
            return Ok(total);
        }
        let got = io::copy(&mut r.by_ref().take(size), sink)?;
        if got != size {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "chunk cut"));
        }
        total += got;
        let mut crlf = [0u8; 2];
        r.read_exact(&mut crlf)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls() {
        let u = Url::parse("http://repo.local:8080/edge/").unwrap();
        assert_eq!(
            (u.host.as_str(), u.port, u.path.as_str()),
            ("repo.local", 8080, "/edge/")
        );
        assert_eq!(u.join("index").unwrap().path, "/edge/index");
        assert_eq!(u.join("/x").unwrap().path, "/x");
        assert_eq!(Url::parse("http://h").unwrap().path, "/");
        assert_eq!(Url::parse("http://[::1]:81/a").unwrap().host, "::1");
        assert!(Url::parse("https://h/").unwrap_err().contains("D-069"));
        assert!(Url::parse("ftp://h/").is_err());
        assert!(Url::parse("http://u@h/").is_err());
    }

    #[test]
    fn chunked_body() {
        let mut r = io::Cursor::new(b"4\r\nedge\r\n4;x=1\r\nslot\r\n0\r\n\r\n".to_vec());
        let mut out = Vec::new();
        assert_eq!(read_chunked(&mut r, &mut out).unwrap(), 8);
        assert_eq!(out, b"edgeslot");
    }
}
