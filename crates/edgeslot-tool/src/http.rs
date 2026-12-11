//! A small HTTP/1.1 client, standard library only, for `http://`; an
//! `https://` request is handed to the system's `curl` (D-071), so the tool
//! carries no TLS stack and still cross-builds with the plain linker.
//! Every byte that matters is verified against the signed index, the OCI
//! digest and the package signature; transport security adds privacy,
//! not integrity. Supports byte ranges (to resume a download), chunked
//! bodies and up to five redirects for GET and HEAD.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const IO_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_REDIRECTS: usize = 5;
const MAX_HEADER: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Url {
    pub https: bool,
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl Url {
    pub fn parse(s: &str) -> Result<Url, String> {
        let (https, rest) = match s.split_once("://") {
            Some(("http", rest)) => (false, rest),
            Some(("https", rest)) => (true, rest),
            _ => return Err(format!("{s}: not an http:// or https:// URL")),
        };
        let default_port = if https { 443 } else { 80 };
        let (authority, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        let (host, port) = if let Some(v6) = authority.strip_prefix('[') {
            let (h, after) = v6.split_once(']').ok_or(format!("{s}: bad host"))?;
            match after.strip_prefix(':') {
                Some(p) => (h, p.parse().map_err(|_| format!("{s}: bad port"))?),
                None if after.is_empty() => (h, default_port),
                None => return Err(format!("{s}: bad host")),
            }
        } else {
            match authority.rsplit_once(':') {
                Some((h, p)) => (h, p.parse().map_err(|_| format!("{s}: bad port"))?),
                None => (authority, default_port),
            }
        };
        if host.is_empty() || authority.contains('@') {
            return Err(format!("{s}: bad host"));
        }
        Ok(Url {
            https,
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
        if self.port == if self.https { 443 } else { 80 } {
            h
        } else {
            format!("{h}:{}", self.port)
        }
    }

    pub fn to_url_string(&self) -> String {
        let scheme = if self.https { "https" } else { "http" };
        format!("{scheme}://{}{}", self.host_header(), self.path)
    }
}

/// Status, headers and body size of a reply (any status).
#[derive(Debug)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub written: u64,
}

impl Reply {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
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

fn connect(url: &Url, pin: Option<std::net::SocketAddr>) -> io::Result<TcpStream> {
    let mut last = io::Error::new(io::ErrorKind::NotFound, "no address");
    let addrs: Vec<std::net::SocketAddr> = match pin {
        Some(a) => vec![a],
        None => (url.host.as_str(), url.port).to_socket_addrs()?.collect(),
    };
    for addr in addrs {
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

/// One request to `addr` only, whatever `url`'s name resolves to now (the
/// name still goes in Host, SNI and the certificate check): an address
/// checked once stays the one connected to (DNS rebinding, faz-25/02).
/// No redirects are followed.
pub fn request_to(
    method: &str,
    url: &Url,
    addr: std::net::SocketAddr,
    headers: &[(String, String)],
    body: Option<&[u8]>,
    sink: &mut dyn Write,
) -> io::Result<Reply> {
    if url.https {
        curl(method, url, Some(addr), headers, body, sink)
    } else {
        plain(method, url, Some(addr), headers, body, sink)
    }
}

/// Sends one request and returns the reply whatever its status; only a
/// 2xx body goes to `sink` (others are dropped). GET and HEAD follow redirects.
pub fn request(
    method: &str,
    url: &Url,
    headers: &[(String, String)],
    body: Option<&[u8]>,
    sink: &mut dyn Write,
) -> io::Result<Reply> {
    let mut url = url.clone();
    for _ in 0..=MAX_REDIRECTS {
        let reply = if url.https {
            curl(method, &url, None, headers, body, sink)?
        } else {
            plain(method, &url, None, headers, body, sink)?
        };
        let follow =
            matches!(method, "GET" | "HEAD") && matches!(reply.status, 301 | 302 | 303 | 307 | 308);
        if !follow || url.https {
            // curl followed the redirects itself.
            return Ok(reply);
        }
        let loc = reply
            .header("location")
            .ok_or_else(|| bad(format!("{} without Location", reply.status)))?;
        url = url.join(loc).map_err(bad)?;
    }
    Err(bad(format!("more than {MAX_REDIRECTS} redirects")))
}

/// GETs bytes `start..end` of `url` into `sink`. Only a 206 reply for that
/// range is accepted (a server that ignores ranges is an error: the caller
/// downloads the whole file instead). Returns the bytes written.
pub fn get_range(url: &Url, start: u64, end: u64, sink: &mut dyn Write) -> io::Result<u64> {
    get_range_with(&url.path, start, end, sink, &mut |h, w| {
        request("GET", url, h, None, w)
    })
}

/// Sends one GET with the given headers into a sink.
pub type Sender<'a> = dyn FnMut(&[(String, String)], &mut dyn Write) -> io::Result<Reply> + 'a;

/// [`get_range`] over any sender (`send(headers, sink)`, e.g. a registry
/// client that adds its login).
pub fn get_range_with(
    what: &str,
    start: u64,
    end: u64,
    sink: &mut dyn Write,
    send: &mut Sender,
) -> io::Result<u64> {
    let headers = vec![("Range".to_string(), format!("bytes={start}-{}", end - 1))];
    // At most the range in memory: a server that ignores ranges and sends
    // the whole file is cut off at once.
    struct Limited {
        buf: Vec<u8>,
        max: usize,
    }
    impl Write for Limited {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            if self.buf.len() + b.len() > self.max {
                return Err(io::Error::other("reply longer than the range asked for"));
            }
            self.buf.extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut lim = Limited {
        buf: Vec::new(),
        max: (end - start) as usize,
    };
    let r = send(&headers, &mut lim)?;
    let body = lim.buf;
    if r.status != 206 || range_start(&r) != Some(start) || body.len() as u64 != end - start {
        return Err(io::Error::other(format!(
            "range {start}-{end} of {what}: http {} ({} bytes)",
            r.status,
            body.len()
        )));
    }
    sink.write_all(&body)?;
    Ok(body.len() as u64)
}

/// The first byte a 206 reply's Content-Range names.
fn range_start(r: &Reply) -> Option<u64> {
    r.header("content-range")
        .and_then(|v| v.strip_prefix("bytes "))
        .and_then(|v| v.split('-').next())
        .and_then(|v| v.parse::<u64>().ok())
}

/// The `Range` header asking for the bytes from `from` on.
pub fn from_header(from: Option<u64>) -> Vec<(String, String)> {
    from.map(|n| vec![("Range".to_string(), format!("bytes={n}-"))])
        .unwrap_or_default()
}

/// GETs `url` into `sink`. With `from`, asks for the bytes from that
/// offset on; the caller must check `status` (206: appended from `from`,
/// 200: the whole body). Any other final status is an error.
pub fn get(url: &Url, from: Option<u64>, sink: &mut dyn Write) -> io::Result<Response> {
    let r = request("GET", url, &from_header(from), None, sink)?;
    check_get(&r, from, &url.path)
}

/// What [`get`] accepts of a reply to a GET sent with [`from_header`].
pub fn check_get(r: &Reply, from: Option<u64>, what: &str) -> io::Result<Response> {
    match r.status {
        200 | 206 => {}
        404 => {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("http 404 for {what}"),
            ))
        }
        s => return Err(io::Error::other(format!("http {s} for {what}"))),
    }
    if r.status == 206 && range_start(r) != from {
        return Err(bad(format!("206 for another range ({:?})", range_start(r))));
    }
    Ok(Response {
        status: r.status,
        written: r.written,
    })
}

fn plain(
    method: &str,
    url: &Url,
    pin: Option<std::net::SocketAddr>,
    headers: &[(String, String)],
    body: Option<&[u8]>,
    sink: &mut dyn Write,
) -> io::Result<Reply> {
    let mut s = connect(url, pin)?;
    let mut head = format!(
        "{method} {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: edgeslot/{}\r\nAccept-Encoding: identity\r\nConnection: close\r\n",
        url.path,
        url.host_header(),
        env!("CARGO_PKG_VERSION")
    );
    for (k, v) in headers {
        head += &format!("{k}: {v}\r\n");
    }
    if let Some(b) = body {
        head += &format!("Content-Length: {}\r\n", b.len());
    } else if matches!(method, "PUT" | "POST" | "PATCH") {
        head += "Content-Length: 0\r\n";
    }
    head += "\r\n";
    s.write_all(head.as_bytes())?;
    if let Some(b) = body {
        s.write_all(b)?;
    }
    let mut r = BufReader::new(s);
    let (status, headers) = read_head(&mut r)?;
    let reply_header = |name: &str| {
        headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    };
    let chunked =
        reply_header("transfer-encoding").is_some_and(|v| v.eq_ignore_ascii_case("chunked"));
    let length = reply_header("content-length").and_then(|v| v.parse::<u64>().ok());
    let no_body =
        method == "HEAD" || status == 204 || status == 304 || (100..200).contains(&status);
    let mut sink = sink;
    let mut drop_sink = io::sink();
    if !(200..300).contains(&status) {
        sink = &mut drop_sink; // an error or redirect body is not the resource
    }
    let written = if no_body {
        0
    } else if chunked {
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
    Ok(Reply {
        status,
        headers,
        written,
    })
}

/// `https://` through the system's curl: same contract as [`plain`], with
/// redirects followed by curl. curl writes the reply heads and the body to
/// its stdout (`-D - -o -`); the body is streamed to `sink` as it arrives,
/// never kept in a file or in memory.
fn curl(
    method: &str,
    url: &Url,
    pin: Option<std::net::SocketAddr>,
    headers: &[(String, String)],
    body: Option<&[u8]>,
    sink: &mut dyn Write,
) -> io::Result<Reply> {
    use std::process::{Command, Stdio};
    let mut cmd = Command::new("curl");
    cmd.args([
        "-sS",
        "--proto",
        "=https",
        "--max-redirs",
        "5",
        "--connect-timeout",
        "10",
        // A proxy's "200 Connection established" is not the reply.
        "--suppress-connect-headers",
        "-D",
        "-",
        "-o",
        "-",
    ]);
    // A pinned request follows no redirect: another host would be resolved.
    let follow = pin.is_none() && matches!(method, "GET" | "HEAD");
    match method {
        "HEAD" => {
            cmd.arg("-I");
            if follow {
                cmd.arg("-L");
            }
        }
        "GET" => {
            if follow {
                cmd.arg("-L");
            }
        }
        m => {
            cmd.args(["-X", m]);
        }
    }
    for (k, v) in headers {
        cmd.arg("-H").arg(format!("{k}: {v}"));
    }
    if body.is_some() {
        cmd.args(["--data-binary", "@-"]);
    }
    if let Some(a) = pin {
        // The name stays in the URL (SNI, certificate name, Host); only
        // the address it connects to is fixed.
        let ip = match a.ip() {
            std::net::IpAddr::V6(v6) => format!("[{v6}]"),
            ip => ip.to_string(),
        };
        let host = url.host.trim_start_matches('[').trim_end_matches(']');
        cmd.arg("--resolve")
            .arg(format!("{host}:{}:{ip}", url.port));
    }
    cmd.arg(url.to_url_string())
        .stdin(if body.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| {
        io::Error::new(
            e.kind(),
            format!("https needs the curl program ({e}); use http:// or a local folder"),
        )
    })?;
    // The request body is small (manifests, uploads): write it from a
    // thread so a large one cannot block against curl's output.
    let feeder = match (body, child.stdin.take()) {
        (Some(b), Some(mut stdin)) => {
            let b = b.to_vec();
            Some(std::thread::spawn(move || stdin.write_all(&b)))
        }
        _ => None,
    };
    let mut out = BufReader::new(child.stdout.take().expect("piped stdout"));
    let mut in_body = false;
    let result = (|| {
        // Heads of 1xx replies and of followed redirects come first.
        let (status, headers) = loop {
            let (status, headers) = read_head(&mut out)?;
            let redirect = follow
                && (300..400).contains(&status)
                && headers
                    .iter()
                    .any(|(k, _)| k.eq_ignore_ascii_case("location"));
            if !(100..200).contains(&status) && !redirect {
                break (status, headers);
            }
        };
        in_body = true;
        let written = if (200..300).contains(&status) && method != "HEAD" {
            io::copy(&mut out, sink)?
        } else {
            io::copy(&mut out, &mut io::sink())?;
            0
        };
        Ok(Reply {
            status,
            headers,
            written,
        })
    })();
    // An error in the body while curl still runs is ours (the sink refused
    // more): stop the transfer and report it. Otherwise (no head: curl
    // failed to connect, or it already exited) curl's message says more.
    let ours = result.is_err() && in_body && matches!(child.try_wait(), Ok(None));
    if ours {
        let _ = child.kill();
    }
    drop(out);
    let mut err = String::new();
    if let Some(mut e) = child.stderr.take() {
        let _ = e.read_to_string(&mut err);
    }
    let status = child.wait()?;
    if let Some(f) = feeder {
        let _ = f.join();
    }
    match result {
        Err(e) if ours => Err(e),
        Ok(r) if status.success() => Ok(r),
        // curl's own message says more than a cut-off head or body.
        _ if !status.success() && !err.trim().is_empty() => {
            let msg = err.trim().to_string();
            Err(io::Error::other(if msg.starts_with("curl:") {
                msg
            } else {
                format!("curl: {msg}")
            }))
        }
        Ok(_) => Err(io::Error::other(format!("curl exited with {status}"))),
        Err(e) => Err(e),
    }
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
    // "HTTP/1.1 200 OK", or "HTTP/2 200" in headers written by curl.
    let status = status_line
        .strip_prefix("HTTP/")
        .and_then(|s| s.split(' ').nth(1))
        .filter(|s| s.len() == 3)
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
        let h = Url::parse("https://h/x").unwrap();
        assert!(h.https && h.port == 443 && h.to_url_string() == "https://h/x");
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
