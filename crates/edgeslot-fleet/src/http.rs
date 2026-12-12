//! A small HTTP/1.1 server, standard library only (D-138).
//!
//! The fleet server sits behind a TLS reverse proxy in production, so this
//! speaks plain HTTP: one thread reads every connection without blocking
//! and hands whole requests to a fixed pool of worker threads (a slow or
//! idle client holds no worker), keep-alive with an idle timeout, bodies
//! only with Content-Length (no chunked uploads), hard limits on the header
//! and body sizes and on the time a request may take to arrive.

use std::collections::HashMap;
use std::io::{self, BufRead, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::os::unix::net::UnixStream;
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
    pub park: Option<Box<Park>>,
    /// A body too large for memory (faz-29/01: a backup), sent from this
    /// file instead of `body`: its whole length, read by offset.
    pub file: Option<Arc<std::fs::File>>,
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
/// At most this many wait on one key (a device has one agent): one
/// misbehaving device cannot take the others' places.
pub const MAX_PARKED_PER_KEY: usize = 4;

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
        if g.count >= MAX_PARKED
            || g.waiting
                .get(&p.key)
                .is_some_and(|v| v.len() >= MAX_PARKED_PER_KEY)
        {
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
            file: None,
        }
    }

    /// A response whose body is the whole of `file` (usually one already
    /// unlinked, so it goes away with the last handle).
    pub fn file(status: u16, content_type: &str, file: std::fs::File) -> Response {
        Response {
            file: Some(Arc::new(file)),
            ..Response::new(status, content_type, Vec::new())
        }
    }

    /// The body as bytes, read from the file when there is one (tests).
    pub fn body_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match &self.file {
            Some(f) => {
                let _ = copy_file(f, &mut out);
            }
            None => out.extend_from_slice(&self.body),
        }
        out
    }

    /// The body's length.
    pub fn body_len(&self) -> u64 {
        self.file.as_ref().map_or(self.body.len() as u64, |f| {
            f.metadata().map_or(0, |m| m.len())
        })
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
    out.push_str(&format!("Content-Length: {}\r\n", resp.body_len()));
    out.push_str(if keep_alive {
        "Connection: keep-alive\r\n\r\n"
    } else {
        "Connection: close\r\n\r\n"
    });
    let mut buf = out.into_bytes();
    if !head_only && resp.file.is_none() {
        buf.extend_from_slice(&resp.body);
    }
    w.write_all(&buf)?;
    if let (Some(f), false) = (&resp.file, head_only) {
        copy_file(f, w)?;
    }
    w.flush()
}

/// Copies all of `f` to `w` by offset (a cloned response may share the
/// file: no shared position).
fn copy_file<W: Write + ?Sized>(f: &std::fs::File, w: &mut W) -> io::Result<()> {
    use std::os::unix::fs::FileExt;
    let len = f.metadata()?.len();
    let mut buf = vec![0u8; 1 << 16];
    let mut at = 0u64;
    while at < len {
        let n = f.read_at(&mut buf, at)?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        w.write_all(&buf[..n])?;
        at += n as u64;
    }
    Ok(())
}

pub type Handler = dyn Fn(&Request) -> Response + Send + Sync;

/// Most connections open at once outside the long-poll [`Parker`]: idle
/// keep-alive ones and ones still sending their request. A new one past it
/// is closed at once.
pub const MAX_OPEN: usize = 10_000;
/// From a request's first byte to its last: a client slower than that is
/// dropped (slow headers or body, "slowloris").
pub const REQUEST_DEADLINE: Duration = Duration::from_secs(30);
/// Bytes of unfinished requests held at once, over all connections.
pub const MAX_BUFFERED: usize = 64 << 20;

/// A connection between requests, owned by the reader thread until a whole
/// request has arrived, then by a worker until it is answered.
struct Conn {
    stream: TcpStream,
    /// Bytes received and not yet handled (a request, or the start of one).
    buf: Vec<u8>,
    /// When the connection went idle (empty `buf`) or got its first byte.
    since: Instant,
    served: usize,
}

enum Ready {
    /// `buf` starts with a whole request of this many bytes.
    Request(usize),
    /// The bytes so far cannot become a request: a worker answers the error.
    Malformed,
    NeedMore,
}

fn header_end(buf: &[u8]) -> Option<usize> {
    let mut i = 0;
    // Blank lines before the request line are allowed (RFC 9112 2.2).
    while buf[i..].starts_with(b"\r\n") || buf[i..].starts_with(b"\n") {
        i += if buf[i] == b'\r' { 2 } else { 1 };
    }
    let rest = &buf[i..];
    let crlf = rest
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|p| p + 4);
    let lf = rest.windows(2).position(|w| w == b"\n\n").map(|p| p + 2);
    match (crlf, lf) {
        (Some(a), Some(b)) => Some(i + a.min(b)),
        (a, b) => a.or(b).map(|p| i + p),
    }
}

/// Whether `buf` holds a whole request yet; limits as [`read_request`].
fn ready(buf: &[u8]) -> Ready {
    let Some(end) = header_end(buf) else {
        return if buf.len() > MAX_HEADER + 4 {
            Ready::Malformed
        } else {
            Ready::NeedMore
        };
    };
    if end > MAX_HEADER + 4 {
        return Ready::Malformed;
    }
    let head = String::from_utf8_lossy(&buf[..end]);
    let mut len = 0usize;
    for l in head.lines().skip(1) {
        let Some((k, v)) = l.split_once(':') else {
            continue;
        };
        let k = k.trim();
        if k.eq_ignore_ascii_case("content-length") {
            match v.trim().parse::<usize>() {
                Ok(n) if n <= MAX_BODY => len = n,
                _ => return Ready::Malformed,
            }
        } else if k.eq_ignore_ascii_case("transfer-encoding")
            && !v.trim().eq_ignore_ascii_case("identity")
        {
            return Ready::Malformed;
        }
    }
    if buf.len() >= end + len {
        Ready::Request(end + len)
    } else {
        Ready::NeedMore
    }
}

/// Handles the whole request at the start of `c.buf` (or answers why it is
/// none) and says whether the connection goes on.
fn handle_one(c: &mut Conn, n: Option<usize>, handler: &Handler, quiet: bool) -> bool {
    let n = n.unwrap_or(c.buf.len());
    let raw: Vec<u8> = c.buf.drain(..n).collect();
    let mut req = match read_request(&mut io::Cursor::new(&raw), MAX_BODY) {
        Ok(r) => r,
        Err(e) => {
            let (status, msg) = match e {
                ReadError::Bad(s, m) => (s, m),
                ReadError::Closed => (400, "incomplete request"),
            };
            let resp = Response::error(status, "bad_request", msg);
            let _ = write_response(&mut c.stream, &resp, false, false);
            return false;
        }
    };
    req.peer = c.stream.peer_addr().ok();
    c.served += 1;
    let started = Instant::now();
    // A panic in a handler answers 500 and keeps the worker: a request
    // that hits a bug must not shrink the pool, one thread at a time.
    let resp = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handler(&req)))
        .unwrap_or_else(|_| Response::error(500, "internal", "internal error"));
    let keep_alive = c.served < MAX_REQUESTS_PER_CONNECTION
        && !req
            .header("connection")
            .is_some_and(|v| v.eq_ignore_ascii_case("close"));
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
        if let Ok(s) = c.stream.try_clone() {
            p.parker.park(&p, s, timeout);
        }
        return false;
    }
    write_response(&mut c.stream, &resp, req.method == "HEAD", keep_alive).is_ok() && keep_alive
}

/// A worker: answers the requests of each connection it is given while
/// whole ones are buffered, then hands it back to the reader.
fn work(c: Conn, handler: &Handler, quiet: bool, back: &mpsc::Sender<Conn>, wake: &UnixStream) {
    let mut c = c;
    if c.stream.set_nonblocking(false).is_err() {
        return;
    }
    let _ = c.stream.set_write_timeout(Some(IDLE_TIMEOUT));
    loop {
        let n = match ready(&c.buf) {
            Ready::Request(n) => Some(n),
            Ready::Malformed => None,
            Ready::NeedMore => break,
        };
        if !handle_one(&mut c, n, handler, quiet) {
            return;
        }
    }
    if c.stream.set_nonblocking(true).is_err() {
        return;
    }
    c.since = Instant::now();
    if back.send(c).is_ok() {
        let _ = (&*wake).write(&[1]);
    }
}

/// Accepts connections until `stop` is set and reads them without
/// blocking: a worker gets a connection only once a whole request has
/// arrived, so slow or idle clients never hold one of the `workers`
/// threads. Blocks.
pub fn serve(
    listener: TcpListener,
    workers: usize,
    handler: Arc<Handler>,
    stop: Arc<AtomicBool>,
    quiet: bool,
) {
    use rustix::event::{poll, PollFd, PollFlags, Timespec};
    use std::os::fd::AsFd;
    let Ok(()) = listener.set_nonblocking(true) else {
        return;
    };
    let Ok((wake_rd, wake_wr)) = UnixStream::pair() else {
        return;
    };
    let _ = wake_rd.set_nonblocking(true);
    let wake_wr = Arc::new(wake_wr);
    let (tx, rx) = mpsc::channel::<Conn>();
    let (back_tx, back_rx) = mpsc::channel::<Conn>();
    let rx = Arc::new(Mutex::new(rx));
    let mut pool = Vec::new();
    for _ in 0..workers.max(1) {
        let rx = Arc::clone(&rx);
        let handler = Arc::clone(&handler);
        let back = back_tx.clone();
        let wake = Arc::clone(&wake_wr);
        pool.push(thread::spawn(move || loop {
            let next = rx.lock().map(|r| r.recv());
            match next {
                Ok(Ok(c)) => work(c, &*handler, quiet, &back, &wake),
                _ => return,
            }
        }));
    }
    drop(back_tx);
    let mut conns: Vec<Conn> = Vec::new();
    let mut chunk = vec![0u8; 64 * 1024];
    // This reader's share of [`crate::observe::OPEN`].
    let mut shown = 0usize;
    let show = |shown: &mut usize, n: usize| {
        let open = &crate::observe::OPEN;
        if n > *shown {
            open.fetch_add(n - *shown, Ordering::Relaxed);
        } else {
            open.fetch_sub(*shown - n, Ordering::Relaxed);
        }
        *shown = n;
    };
    while !stop.load(Ordering::Relaxed) {
        show(&mut shown, conns.len());
        let (listen_ready, mut readable) = {
            let mut fds = Vec::with_capacity(conns.len() + 2);
            fds.push(PollFd::new(&listener, PollFlags::IN));
            fds.push(PollFd::new(&wake_rd, PollFlags::IN));
            for c in &conns {
                fds.push(PollFd::from_borrowed_fd(c.stream.as_fd(), PollFlags::IN));
            }
            let tick = Timespec {
                tv_sec: 0,
                tv_nsec: 200_000_000,
            };
            if poll(&mut fds, Some(&tick)).is_err() {
                continue;
            }
            let ready: Vec<bool> = fds[2..].iter().map(|f| !f.revents().is_empty()).collect();
            (!fds[0].revents().is_empty(), ready)
        };
        // Connections workers handed back, with what they still hold.
        let mut drain = [0u8; 64];
        while (&wake_rd).read(&mut drain).is_ok_and(|n| n > 0) {}
        while let Ok(c) = back_rx.try_recv() {
            // A pipelined request may already be whole.
            readable.push(!c.buf.is_empty());
            conns.push(c);
        }
        if listen_ready {
            while let Ok((s, _)) = listener.accept() {
                if conns.len() >= MAX_OPEN || s.set_nonblocking(true).is_err() {
                    continue; // dropped: closed
                }
                // Read at once: a client usually sends right after connecting.
                readable.push(true);
                conns.push(Conn {
                    stream: s,
                    buf: Vec::new(),
                    since: Instant::now(),
                    served: 0,
                });
            }
        }
        let now = Instant::now();
        let mut buffered: usize = conns.iter().map(|c| c.buf.len()).sum();
        let mut i = 0;
        while i < conns.len() {
            let mut keep = true;
            let mut dispatch = false;
            if readable.get(i).copied().unwrap_or(true) {
                let c = &mut conns[i];
                loop {
                    match c.stream.read(&mut chunk) {
                        Ok(0) => {
                            keep = false;
                            break;
                        }
                        Ok(n) => {
                            if c.buf.is_empty() {
                                c.since = now;
                            }
                            buffered += n;
                            if buffered > MAX_BUFFERED {
                                keep = false;
                                break;
                            }
                            c.buf.extend_from_slice(&chunk[..n]);
                            if c.buf.len() > MAX_HEADER + MAX_BODY + 4 {
                                break;
                            }
                        }
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                        Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                        Err(_) => {
                            keep = false;
                            break;
                        }
                    }
                }
            }
            let c = &conns[i];
            if keep {
                if !c.buf.is_empty() {
                    dispatch = !matches!(ready(&c.buf), Ready::NeedMore);
                }
                let limit = if c.buf.is_empty() {
                    IDLE_TIMEOUT
                } else {
                    REQUEST_DEADLINE
                };
                if !dispatch && now.duration_since(c.since) > limit {
                    keep = false;
                    if !c.buf.is_empty() {
                        let r = Response::error(408, "timeout", "request not received in time");
                        let mut s = &c.stream;
                        let _ = write_response(&mut s, &r, false, false);
                    }
                }
            }
            if !keep || dispatch {
                let c = conns.swap_remove(i);
                readable.swap_remove(i);
                buffered -= c.buf.len().min(buffered);
                if dispatch && tx.send(c).is_err() {
                    return;
                }
                continue;
            }
            i += 1;
        }
    }
    show(&mut shown, 0);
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
                    resp.park = Some(Box::new(Park {
                        parker: p.clone(),
                        key: key.into(),
                        generation: r
                            .query("gen")
                            .and_then(|g| g.parse().ok())
                            .unwrap_or_else(|| p.generation(key)),
                        deadline: Instant::now() + Duration::from_secs(2),
                        woken: Box::new(Response::new(200, "text/plain", "woken")),
                    }));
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
        // One key holds at most MAX_PARKED_PER_KEY places; more time out
        // at once.
        let held: Vec<_> = (0..MAX_PARKED_PER_KEY)
            .map(|_| {
                let a = addr.clone();
                thread::spawn(move || get(&a, "/wait/d4"))
            })
            .collect();
        let end = Instant::now() + Duration::from_secs(5);
        while parker.len() < MAX_PARKED_PER_KEY {
            assert!(Instant::now() < end, "not parked");
            thread::sleep(Duration::from_millis(10));
        }
        let t2 = Instant::now();
        assert_eq!(get(&addr, "/wait/d4"), "timeout");
        assert!(t2.elapsed() < Duration::from_secs(1));
        parker.wake("d4");
        for h in held {
            assert_eq!(h.join().unwrap(), "woken");
        }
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

    fn echo_server(workers: usize) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap().to_string();
        let handler: Arc<Handler> = Arc::new(|r: &Request| {
            assert!(r.path != "/panic", "a handler bug");
            Response::new(200, "text/plain", r.path.clone())
        });
        thread::spawn(move || serve(l, workers, handler, Arc::new(AtomicBool::new(false)), true));
        addr
    }

    /// Slow and idle clients hold no worker: one worker still answers at
    /// once while many connections dribble their headers ("slowloris").
    #[test]
    fn slow_clients_do_not_hold_the_workers() {
        let addr = echo_server(1);
        let mut slow = Vec::new();
        for _ in 0..20 {
            let mut s = TcpStream::connect(&addr).unwrap();
            s.write_all(b"GET /slow HTTP/1.1\r\nX-A: ").unwrap();
            slow.push(s);
        }
        let idle: Vec<TcpStream> = (0..20)
            .map(|_| TcpStream::connect(&addr).unwrap())
            .collect();
        let t = Instant::now();
        assert!(get(&addr, "/fast").ends_with("/fast"));
        assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
        drop((slow, idle));
    }

    #[test]
    fn a_panicking_handler_answers_500_and_keeps_its_worker() {
        let addr = echo_server(1);
        for _ in 0..3 {
            assert!(get(&addr, "/panic").contains("internal error"));
        }
        assert!(get(&addr, "/after").ends_with("/after"));
    }

    /// Keep-alive, pipelined requests and a body split over several
    /// packets all reach the handler whole.
    #[test]
    fn keep_alive_pipelining_and_split_bodies() {
        let addr = echo_server(2);
        let mut s = TcpStream::connect(&addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        s.write_all(b"GET /a HTTP/1.1\r\n\r\nGET /b HTTP/1.1\r\n\r\n")
            .unwrap();
        s.write_all(b"POST /c HTTP/1.1\r\nContent-Length: 6\r\n\r\nab")
            .unwrap();
        thread::sleep(Duration::from_millis(100));
        s.write_all(b"cdef").unwrap();
        s.write_all(b"GET /d HTTP/1.1\r\nConnection: close\r\n\r\n")
            .unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        let bodies: Vec<&str> = out
            .split("HTTP/1.1 200 OK")
            .skip(1)
            .map(|r| r.rsplit("\r\n\r\n").next().unwrap())
            .collect();
        assert_eq!(bodies, ["/a", "/b", "/c", "/d"], "{out}");
    }

    #[test]
    fn oversized_and_chunked_requests_are_refused() {
        let addr = echo_server(1);
        for (req, status) in [
            (
                format!(
                    "POST / HTTP/1.1\r\nContent-Length: {}\r\n\r\n",
                    MAX_BODY + 1
                ),
                "413",
            ),
            (
                "POST / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n".into(),
                "411",
            ),
            (
                format!("GET / HTTP/1.1\r\nX: {}\r\n\r\n", "a".repeat(MAX_HEADER)),
                "431",
            ),
        ] {
            let mut s = TcpStream::connect(&addr).unwrap();
            s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
            let _ = s.write_all(req.as_bytes());
            let mut out = String::new();
            let _ = s.read_to_string(&mut out);
            assert!(
                out.starts_with(&format!("HTTP/1.1 {status}")),
                "{status}: {out:.60}"
            );
        }
    }
}
