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
            curl(method, &url, headers, body, sink)?
        } else {
            plain(method, &url, headers, body, sink)?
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
    let r = request("GET", url, &headers, None, &mut lim)?;
    let body = lim.buf;
    let first = r
        .header("content-range")
        .and_then(|v| v.strip_prefix("bytes "))
        .and_then(|v| v.split('-').next())
        .and_then(|v| v.parse::<u64>().ok());
    if r.status != 206 || first != Some(start) || body.len() as u64 != end - start {
        return Err(io::Error::other(format!(
            "range {start}-{end} of {}: http {} ({} bytes)",
            url.path,
            r.status,
            body.len()
        )));
    }
    sink.write_all(&body)?;
    Ok(body.len() as u64)
}

/// GETs `url` into `sink`. With `from`, asks for the bytes from that
/// offset on; the caller must check `status` (206: appended from `from`,
/// 200: the whole body). Any other final status is an error.
pub fn get(url: &Url, from: Option<u64>, sink: &mut dyn Write) -> io::Result<Response> {
    let headers: Vec<(String, String)> = from
        .map(|n| vec![("Range".to_string(), format!("bytes={n}-"))])
        .unwrap_or_default();
    let r = request("GET", url, &headers, None, sink)?;
    match r.status {
        200 | 206 => {}
        404 => {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("http 404 for {}", url.path),
            ))
        }
        s => return Err(io::Error::other(format!("http {s} for {}", url.path))),
    }
    if r.status == 206 {
        let start = r
            .header("content-range")
            .and_then(|v| v.strip_prefix("bytes "))
            .and_then(|v| v.split('-').next())
            .and_then(|v| v.parse::<u64>().ok());
        if start != from {
            return Err(bad(format!("206 for another range ({start:?})")));
        }
    }
    Ok(Response {
        status: r.status,
        written: r.written,
    })
}

fn plain(
    method: &str,
    url: &Url,
    headers: &[(String, String)],
    body: Option<&[u8]>,
    sink: &mut dyn Write,
) -> io::Result<Reply> {
    let mut s = connect(url)?;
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
/// redirects followed by curl. The reply head is read from `-D`.
fn curl(
    method: &str,
    url: &Url,
    headers: &[(String, String)],
    body: Option<&[u8]>,
    sink: &mut dyn Write,
) -> io::Result<Reply> {
    let dir = std::env::temp_dir().join(format!(
        "edgeslot-curl-{}-{}",
        std::process::id(),
        CURL_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir)?;
    let (head_f, out_f, body_f) = (dir.join("head"), dir.join("out"), dir.join("body"));
    let mut cmd = std::process::Command::new("curl");
    cmd.args([
        "-sS",
        "--proto",
        "=https",
        "--max-redirs",
        "5",
        "--connect-timeout",
        "10",
    ])
    .arg("-D")
    .arg(&head_f)
    .arg("-o")
    .arg(&out_f);
    match method {
        "HEAD" => {
            cmd.args(["-I", "-L"]);
        }
        "GET" => {
            cmd.arg("-L");
        }
        m => {
            cmd.args(["-X", m]);
        }
    }
    for (k, v) in headers {
        cmd.arg("-H").arg(format!("{k}: {v}"));
    }
    if let Some(b) = body {
        std::fs::write(&body_f, b)?;
        cmd.arg("--data-binary")
            .arg(format!("@{}", body_f.display()));
    }
    cmd.arg(url.to_url_string());
    let out = cmd.output().map_err(|e| {
        io::Error::new(
            e.kind(),
            format!("https needs the curl program ({e}); use http:// or a local folder"),
        )
    })?;
    let result = (|| {
        if !out.status.success() {
            let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(io::Error::other(if msg.starts_with("curl:") {
                msg
            } else {
                format!("curl: {msg}")
            }));
        }
        let head = std::fs::read_to_string(&head_f)?;
        // After redirects the dump holds several heads: use the last.
        let last = head
            .rsplit("\r\n\r\n")
            .find(|b| b.starts_with("HTTP/"))
            .ok_or_else(|| bad("curl: no reply head".into()))?
            .to_string();
        let (status, headers) = read_head(&mut io::Cursor::new(format!("{last}\r\n\r\n")))?;
        let mut written = 0;
        if (200..300).contains(&status) {
            if let Ok(mut f) = std::fs::File::open(&out_f) {
                written = io::copy(&mut f, sink)?;
            }
        }
        Ok(Reply {
            status,
            headers,
            written,
        })
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}

static CURL_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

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
