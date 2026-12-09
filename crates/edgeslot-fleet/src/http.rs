//! A small HTTP/1.1 server, standard library only (D-138).
//!
//! The fleet server sits behind a TLS reverse proxy in production, so this
//! speaks plain HTTP: a fixed pool of worker threads, keep-alive with an
//! idle timeout, bodies only with Content-Length (no chunked uploads), and
//! hard limits on the header and body sizes.

use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, Weak};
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
    /// Instead of answering now, hand the connection to a [`Parker`]: it
    /// is answered when its key is woken or its deadline passes (this
    /// response then). The worker thread goes back to the pool.
    pub park: Option<Park>,
}

/// A connection waiting in a [`Parker`].
#[derive(Clone)]
pub struct Park {
    pub parker: Arc<Parker>,
    pub key: String,
    /// The key's generation when the handler looked for work: a wake in
    /// between answers at once.
    pub generation: u64,
    pub deadline: Instant,
    /// The answer to a wake.
    pub woken: Box<Response>,
}

impl std::fmt::Debug for Park {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Park({})", self.key)
    }
}

struct Parked {
    stream: TcpStream,
    deadline: Instant,
    timeout: Response,
    woken: Response,
}

/// Long-poll connections held without a thread each (a device waiting for
/// work, faz-22/01): [`Parker::wake`] answers every connection of a key.
#[derive(Default)]
pub struct Parker {
    inner: Mutex<ParkerInner>,
}

#[derive(Default)]
struct ParkerInner {
    waiting: HashMap<String, Vec<Parked>>,
    generation: HashMap<String, u64>,
    all: u64,
    count: usize,
}

/// At most this many connections wait at once; more are answered at once.
pub const MAX_PARKED: usize = 50_000;

fn answer(p: Parked, woken: bool) {
    let mut s = p.stream;
    let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
    let r = if woken { &p.woken } else { &p.timeout };
    let _ = write_response(&mut s, r, false, false);
    let _ = s.shutdown(std::net::Shutdown::Both);
}

impl Parker {
    /// A parker whose deadlines a thread checks every `tick` (it ends with
    /// the parker).
    pub fn start(tick: Duration) -> Arc<Parker> {
        let p = Arc::new(Parker::default());
        let weak: Weak<Parker> = Arc::downgrade(&p);
        thread::spawn(move || loop {
            thread::sleep(tick);
            match weak.upgrade() {
                Some(p) => p.expire(Instant::now()),
                None => return,
            }
        });
        p
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, ParkerInner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The key's generation now (wakes of the key and of all keys count).
    pub fn generation(&self, key: &str) -> u64 {
        let g = self.lock();
        g.generation.get(key).copied().unwrap_or(0) + g.all
    }

    /// Connections waiting now.
    pub fn len(&self) -> usize {
        self.lock().count
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn park(&self, p: &Park, stream: TcpStream, timeout: Response) {
        let parked = Parked {
            stream,
            deadline: p.deadline,
            timeout,
            woken: (*p.woken).clone(),
        };
        let mut g = self.lock();
        let now = g.generation.get(&p.key).copied().unwrap_or(0) + g.all;
        if now != p.generation {
            drop(g);
            return answer(parked, true);
        }
        if g.count >= MAX_PARKED {
            drop(g);
            return answer(parked, false);
        }
        g.count += 1;
        g.waiting.entry(p.key.clone()).or_default().push(parked);
    }

    /// Answers the key's waiting connections (and any that park with an
    /// older generation).
    pub fn wake(&self, key: &str) {
        let list = {
            let mut g = self.lock();
            *g.generation.entry(key.to_string()).or_default() += 1;
            let list = g.waiting.remove(key).unwrap_or_default();
            g.count -= list.len();
            list
        };
        for p in list {
            answer(p, true);
        }
    }

    /// Answers every waiting connection.
    pub fn wake_all(&self) {
        let all: Vec<Parked> = {
            let mut g = self.lock();
            g.all += 1;
            g.count = 0;
            g.waiting.drain().flat_map(|(_, v)| v).collect()
        };
        for p in all {
            answer(p, true);
        }
    }

    /// Answers the connections whose deadline has passed.
    pub fn expire(&self, now: Instant) {
        let mut due = Vec::new();
        {
            let mut g = self.lock();
            let mut n = 0;
            g.waiting.retain(|_, v| {
                let (gone, keep): (Vec<_>, Vec<_>) = v.drain(..).partition(|p| p.deadline <= now);
                n += gone.len();
                due.extend(gone);
                *v = keep;
                !v.is_empty()
            });
            g.count -= n;
        }
        for p in due {
            answer(p, false);
        }
    }
}

impl Response {
    pub fn new(status: u16, content_type: &str, body: impl Into<Vec<u8>>) -> Response {
        Response {
            status,
            headers: vec![("Content-Type".into(), content_type.into())],
            body: body.into(),
            park: None,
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
        if let Some(p) = resp.park.clone() {
            let mut timeout = resp;
            timeout.park = None;
            // A parked connection is answered once, then closed.
            drop(reader);
            p.parker.park(&p, writer, timeout);
            return;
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

    /// A server whose `/wait/<key>` parks for 2 s and whose
    /// `/wake/<key>` wakes it.
    fn parking_server() -> (String, Arc<Parker>) {
        let parker = Parker::start(Duration::from_millis(50));
        let p = parker.clone();
        let handler: Arc<Handler> = Arc::new(move |r: &Request| {
            let seg = r.segments();
            match seg[..] {
                ["wait", key] => {
                    let mut resp = Response::new(200, "text/plain", "timeout");
                    resp.park = Some(Park {
                        parker: p.clone(),
                        key: key.into(),
                        generation: r
                            .query("gen")
                            .and_then(|g| g.parse().ok())
                            .unwrap_or_else(|| p.generation(key)),
                        deadline: Instant::now() + Duration::from_secs(2),
                        woken: Box::new(Response::new(200, "text/plain", "woken")),
                    });
                    resp
                }
                ["wake", key] => {
                    p.wake(key);
                    Response::new(200, "text/plain", "ok")
                }
                _ => Response::new(404, "text/plain", ""),
            }
        });
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap().to_string();
        // One worker: a parked connection must not hold it.
        thread::spawn(move || serve(l, 1, handler, Arc::new(AtomicBool::new(false)), true));
        (addr, parker)
    }

    fn get(addr: &str, path: &str) -> String {
        let mut s = TcpStream::connect(addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        write!(s, "GET {path} HTTP/1.1\r\nConnection: close\r\n\r\n").unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out.rsplit("\r\n\r\n").next().unwrap().to_string()
    }

    #[test]
    fn parked_connections_wake_or_time_out_without_a_worker() {
        let (addr, parker) = parking_server();
        let a = addr.clone();
        let t0 = Instant::now();
        let waiting = thread::spawn(move || get(&a, "/wait/d1"));
        let a = addr.clone();
        let other = thread::spawn(move || get(&a, "/wait/d2"));
        let end = Instant::now() + Duration::from_secs(5);
        while parker.len() < 2 {
            assert!(Instant::now() < end, "not parked");
            thread::sleep(Duration::from_millis(10));
        }
        // The only worker is free: it serves the wake.
        assert_eq!(get(&addr, "/wake/d1"), "ok");
        assert_eq!(waiting.join().unwrap(), "woken");
        assert!(t0.elapsed() < Duration::from_secs(2));
        assert_eq!(other.join().unwrap(), "timeout");
        assert!(t0.elapsed() >= Duration::from_secs(2));
        assert!(parker.is_empty());
        // A wake between looking for work and parking answers at once.
        let g = parker.generation("d3");
        parker.wake("d3");
        let t1 = Instant::now();
        assert_eq!(get(&addr, &format!("/wait/d3?gen={g}")), "woken");
        assert!(t1.elapsed() < Duration::from_secs(1));
        parker.wake_all();
        assert_eq!(parker.generation("d3"), g + 2);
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
