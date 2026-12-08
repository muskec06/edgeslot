//! A small HTTP/1.1 server, standard library only (D-138).
//!
//! The fleet server sits behind a TLS reverse proxy in production, so this
//! speaks plain HTTP: a fixed pool of worker threads, keep-alive with an
//! idle timeout, bodies only with Content-Length (no chunked uploads), and
//! hard limits on the header and body sizes.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub const MAX_HEADER: usize = 16 * 1024;
pub const MAX_BODY: usize = 1024 * 1024;
const IDLE_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_REQUESTS_PER_CONNECTION: usize = 1000;

#[derive(Debug, Clone, Default)]
pub struct Request {
    pub method: String,
    /// The path without the query, percent-decoded.
    pub path: String,
    pub query: Vec<(String, String)>,
    /// Header names in lower case.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub peer: Option<SocketAddr>,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    pub fn query(&self, name: &str) -> Option<&str> {
        self.query
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// The value of one cookie.
    pub fn cookie(&self, name: &str) -> Option<&str> {
        self.header("cookie")?.split(';').find_map(|c| {
            let (k, v) = c.trim().split_once('=')?;
            (k == name).then_some(v)
        })
    }

    /// Path segments, empty ones dropped: `/api/v1/devices/` → api, v1, devices.
    pub fn segments(&self) -> Vec<&str> {
        self.path.split('/').filter(|s| !s.is_empty()).collect()
    }
}

#[derive(Debug, Clone)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    pub fn new(status: u16, content_type: &str, body: impl Into<Vec<u8>>) -> Response {
        Response {
            status,
            headers: vec![("Content-Type".into(), content_type.into())],
            body: body.into(),
        }
    }

    pub fn json(status: u16, v: &serde_json::Value) -> Response {
        let mut body = serde_json::to_vec(v).unwrap_or_default();
        body.push(b'\n');
        Response::new(status, "application/json", body)
    }

    /// The error body every endpoint uses: `{"error":{"code","message"}}`.
    pub fn error(status: u16, code: &str, message: &str) -> Response {
        Response::json(
            status,
            &serde_json::json!({"error": {"code": code, "message": message}}),
        )
    }

    pub fn with_header(mut self, k: &str, v: &str) -> Response {
        self.headers.push((k.into(), v.into()));
        self
    }
}

pub fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        301 => "Moved Permanently",
        302 => "Found",
        304 => "Not Modified",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        411 => "Length Required",
        413 => "Payload Too Large",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        _ => "Status",
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ReadError {
    /// The client closed or went idle between requests: no response.
    Closed,
    /// A malformed or oversized request: answer with this status and close.
    Bad(u16, &'static str),
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => {
                let hexval = |c: u8| (c as char).to_digit(16);
                match (hexval(b[i + 1]), hexval(b[i + 2])) {
                    (Some(h), Some(l)) => {
                        out.push((h * 16 + l) as u8);
                        i += 3;
                        continue;
                    }
                    _ => out.push(b'%'),
                }
            }
            b'+' => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Decodes a query string (`a=1&b=x%20y`).
pub fn parse_query(q: &str) -> Vec<(String, String)> {
    q.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| match p.split_once('=') {
            Some((k, v)) => (decode(k), decode(v)),
            None => (decode(p), String::new()),
        })
        .collect()
}

/// Reads one request. The header block must fit in [`MAX_HEADER`] bytes,
/// the body in `max_body`.
pub fn read_request<R: BufRead>(r: &mut R, max_body: usize) -> Result<Request, ReadError> {
    let mut head = Vec::new();
    loop {
        let mut line = Vec::new();
        let n = r
            .by_ref()
            .take((MAX_HEADER + 1 - head.len().min(MAX_HEADER)) as u64)
            .read_until(b'\n', &mut line)
            .map_err(|_| ReadError::Closed)?;
        if n == 0 {
            return Err(if head.is_empty() {
                ReadError::Closed
            } else {
                ReadError::Bad(400, "incomplete request")
            });
        }
        if head.len() + line.len() > MAX_HEADER {
            return Err(ReadError::Bad(431, "header too large"));
        }
        // Tolerate blank lines before the request line (RFC 9112 2.2).
        if head.is_empty() && (line == b"\r\n" || line == b"\n") {
            continue;
        }
        let end = line == b"\r\n" || line == b"\n";
        head.extend_from_slice(&line);
        if end {
            break;
        }
    }
    let head = String::from_utf8(head).map_err(|_| ReadError::Bad(400, "header not UTF-8"))?;
    let mut lines = head.lines();
    let first = lines.next().unwrap_or_default();
    let mut parts = first.split(' ');
    let (method, target, version) = match (parts.next(), parts.next(), parts.next()) {
        (Some(m), Some(t), Some(v)) if !m.is_empty() && t.starts_with('/') => (m, t, v),
        _ => return Err(ReadError::Bad(400, "bad request line")),
    };
    if !version.starts_with("HTTP/1.") {
        return Err(ReadError::Bad(400, "unsupported HTTP version"));
    }
    let mut headers = Vec::new();
    for l in lines {
        if l.is_empty() {
            continue;
        }
        let (k, v) = l
            .split_once(':')
            .ok_or(ReadError::Bad(400, "bad header line"))?;
        headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
    }
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p, parse_query(q)),
        None => (target, Vec::new()),
    };
    let mut req = Request {
        method: method.to_string(),
        path: decode(path),
        query,
        headers,
        ..Default::default()
    };
    if req
        .header("transfer-encoding")
        .is_some_and(|t| !t.eq_ignore_ascii_case("identity"))
    {
        return Err(ReadError::Bad(411, "chunked bodies are not accepted"));
    }
    if let Some(len) = req.header("content-length") {
        let len: usize = len
            .parse()
            .map_err(|_| ReadError::Bad(400, "bad Content-Length"))?;
        if len > max_body {
            return Err(ReadError::Bad(413, "body too large"));
        }
        let mut body = vec![0; len];
        r.read_exact(&mut body)
            .map_err(|_| ReadError::Bad(400, "incomplete body"))?;
        req.body = body;
    }
    Ok(req)
}

/// Writes a response with Content-Length (HEAD answers carry no body).
pub fn write_response<W: Write>(
    w: &mut W,
    resp: &Response,
    head_only: bool,
    keep_alive: bool,
) -> io::Result<()> {
    let mut out = format!("HTTP/1.1 {} {}\r\n", resp.status, reason(resp.status));
    for (k, v) in &resp.headers {
        out.push_str(&format!("{k}: {v}\r\n"));
    }
    out.push_str(&format!("Content-Length: {}\r\n", resp.body.len()));
    out.push_str(if keep_alive {
        "Connection: keep-alive\r\n\r\n"
    } else {
        "Connection: close\r\n\r\n"
    });
    let mut buf = out.into_bytes();
    if !head_only {
        buf.extend_from_slice(&resp.body);
    }
    w.write_all(&buf)?;
    w.flush()
}

pub type Handler = dyn Fn(&Request) -> Response + Send + Sync;

fn connection(stream: TcpStream, handler: &Handler, quiet: bool) {
    let peer = stream.peer_addr().ok();
    let _ = stream.set_read_timeout(Some(IDLE_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IDLE_TIMEOUT));
    let _ = stream.set_nodelay(true);
    let Ok(mut writer) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(stream);
    for n in 0..MAX_REQUESTS_PER_CONNECTION {
        let mut req = match read_request(&mut reader, MAX_BODY) {
            Ok(r) => r,
            Err(ReadError::Closed) => return,
            Err(ReadError::Bad(status, msg)) => {
                let _ = write_response(
                    &mut writer,
                    &Response::error(status, "bad_request", msg),
                    false,
                    false,
                );
                return;
            }
        };
        req.peer = peer;
        let started = Instant::now();
        let resp = handler(&req);
        let keep_alive = n + 1 < MAX_REQUESTS_PER_CONNECTION
            && !req
                .header("connection")
                .is_some_and(|c| c.eq_ignore_ascii_case("close"));
        if !quiet {
            eprintln!(
                "{} {} {} {}us",
                req.method,
                req.path,
                resp.status,
                started.elapsed().as_micros()
            );
        }
        if write_response(&mut writer, &resp, req.method == "HEAD", keep_alive).is_err()
            || !keep_alive
        {
            return;
        }
    }
}

/// Accepts connections until `stop` is set, handing each to one of
/// `workers` threads. Blocks.
pub fn serve(
    listener: TcpListener,
    workers: usize,
    handler: Arc<Handler>,
    stop: Arc<AtomicBool>,
    quiet: bool,
) {
    let (tx, rx) = mpsc::channel::<TcpStream>();
    let rx = Arc::new(Mutex::new(rx));
    let mut pool = Vec::new();
    for _ in 0..workers.max(1) {
        let rx = Arc::clone(&rx);
        let handler = Arc::clone(&handler);
        pool.push(thread::spawn(move || loop {
            let next = rx.lock().map(|r| r.recv());
            match next {
                Ok(Ok(stream)) => connection(stream, &*handler, quiet),
                _ => return,
            }
        }));
    }
    for stream in listener.incoming() {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        if let Ok(s) = stream {
            if tx.send(s).is_err() {
                break;
            }
        }
    }
    drop(tx);
    for t in pool {
        let _ = t.join();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(raw: &str) -> Result<Request, ReadError> {
        read_request(&mut io::Cursor::new(raw.as_bytes().to_vec()), 64)
    }

    #[test]
    fn a_request_with_query_and_body() {
        let r = read(
            "POST /api/v1/x%20y?a=1&b=two%2Bthree&c HTTP/1.1\r\nHost: h\r\n\
             Content-Length: 5\r\nCookie: a=b; esf=tok\r\n\r\nhelloEXTRA",
        )
        .unwrap();
        assert_eq!(r.method, "POST");
        assert_eq!(r.path, "/api/v1/x y");
        assert_eq!(r.query("a"), Some("1"));
        assert_eq!(r.query("b"), Some("two+three"));
        assert_eq!(r.query("c"), Some(""));
        assert_eq!(r.header("HOST"), Some("h"));
        assert_eq!(r.cookie("esf"), Some("tok"));
        assert_eq!(r.body, b"hello");
        assert_eq!(r.segments(), vec!["api", "v1", "x y"]);
    }

    #[test]
    fn two_requests_on_one_connection() {
        let mut c = io::Cursor::new(
            b"GET /a HTTP/1.1\r\n\r\nGET /b HTTP/1.1\r\nConnection: close\r\n\r\n".to_vec(),
        );
        assert_eq!(read_request(&mut c, 0).unwrap().path, "/a");
        assert_eq!(read_request(&mut c, 0).unwrap().path, "/b");
        assert_eq!(read_request(&mut c, 0).unwrap_err(), ReadError::Closed);
    }

    #[test]
    fn limits_and_malformed_requests() {
        let big = format!("GET / HTTP/1.1\r\nX: {}\r\n\r\n", "a".repeat(MAX_HEADER));
        assert_eq!(
            read(&big).unwrap_err(),
            ReadError::Bad(431, "header too large")
        );
        assert!(matches!(
            read("POST / HTTP/1.1\r\nContent-Length: 65\r\n\r\n").unwrap_err(),
            ReadError::Bad(413, _)
        ));
        assert!(matches!(
            read("POST / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n").unwrap_err(),
            ReadError::Bad(411, _)
        ));
        assert!(matches!(
            read("GET nopath HTTP/1.1\r\n\r\n").unwrap_err(),
            ReadError::Bad(400, _)
        ));
        assert!(matches!(
            read("GET / HTTP/1.1\r\nContent-Length: 9\r\n\r\nshort").unwrap_err(),
            ReadError::Bad(400, _)
        ));
        assert!(matches!(
            read("GET / HTTP/1.1\r\nHost").unwrap_err(),
            ReadError::Bad(400, _)
        ));
    }

    #[test]
    fn responses_carry_length_and_no_body_for_head() {
        let r = Response::error(404, "not_found", "no");
        let mut out = Vec::new();
        write_response(&mut out, &r, false, true).unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(s.starts_with("HTTP/1.1 404 Not Found\r\n"), "{s}");
        assert!(s.contains("Connection: keep-alive"));
        assert!(s.ends_with("{\"error\":{\"code\":\"not_found\",\"message\":\"no\"}}\n"));
        let mut out = Vec::new();
        write_response(&mut out, &r, true, false).unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(s.ends_with("Connection: close\r\n\r\n"), "{s}");
    }
}
