//! container-run: one container as an Edgeslot plugin (D-060, D-080).
//!
//! Images that do not convert to a package (interpreted programs: Node.js,
//! JVM, Erlang) run in podman (or Docker) next to Edgeslot. This plugin
//! asks the engine, over its API socket (the Docker-compatible API both
//! offer), to run one container, relays the container's output to its own
//! stdout/stderr and exits with the container's exit code, so edgeslotd
//! supervises it like any plugin: restarts, backoff, updates. On SIGTERM
//! it stops and removes the container. A container left behind by a
//! killed plugin is removed at the next start (same name).
//!
//! Access to the engine's socket is access to the engine: whoever may use
//! it can start any container. Give the plugin's user that socket only for
//! slots you trust.
//!
//! Usage: container-run --image <ref> [--socket <path>] [--name <container>]
//!            [--env K=V]... [--network host|none|<name>] [--pull missing|always|never]
//!            [--volume <name or path>:<path in the container>[:ro]]...
//!            [--entrypoint <word>]... [--add-host <name>:<ip>]...
//!            [--seed <path>:<path in the container>[:ro]]... [--device <host>:<path>]... [--user <uid[:gid]|name>]
//!            [--memory <bytes>] [--cpus <n>]
//!            [-- <command>...]
//! Defaults: --socket $EDGESLOT_ENGINE_SOCKET (the runtime sets it for
//! `[needs] engine`), else /run/podman/podman.sock, --name edgeslot-$EDGESLOT_PLUGIN,
//! --network host, --pull missing.
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Duration;

const API: &str = "/v1.41";

#[derive(Clone)]
struct Opts {
    socket: String,
    image: String,
    name: String,
    env: Vec<String>,
    network: String,
    pull: String,
    /// HostConfig.Binds: a named volume (kept by the engine) or a path.
    volumes: Vec<String>,
    entrypoint: Vec<String>,
    /// HostConfig.ExtraHosts: compose service names (`mosquitto:127.0.0.1`).
    hosts: Vec<String>,
    cmd: Option<Vec<String>>,
    /// `--seed <path in the plugin's folder>:<path in the container>[:ro]`
    /// (the package writes `${SLOT_DIR}/binds/<n>`).
    seeds: Vec<String>,
    /// HostConfig.Devices: (host device, path in the container).
    devices: Vec<(String, String)>,
    /// Config.User (`uid[:gid]` or a name).
    user: Option<String>,
    /// HostConfig.Memory (bytes) and NanoCpus.
    memory: Option<u64>,
    nano_cpus: Option<u64>,
}

fn parse(args: Vec<String>) -> Result<Opts, String> {
    let mut o = Opts {
        // The runtime's binding of `needs.engine` (D-124), else podman's.
        socket: std::env::var("EDGESLOT_ENGINE_SOCKET")
            .unwrap_or_else(|_| "/run/podman/podman.sock".into()),
        image: String::new(),
        name: format!(
            "edgeslot-{}",
            std::env::var("EDGESLOT_PLUGIN").unwrap_or_else(|_| "container".into())
        ),
        env: vec![],
        network: "host".into(),
        pull: "missing".into(),
        volumes: vec![],
        entrypoint: vec![],
        hosts: vec![],
        cmd: None,
        seeds: vec![],
        devices: vec![],
        user: None,
        memory: None,
        nano_cpus: None,
    };
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--socket" => o.socket = val()?,
            "--image" => o.image = val()?,
            "--name" => o.name = val()?,
            "--env" => o.env.push(val()?),
            "--network" => o.network = val()?,
            "--pull" => o.pull = val()?,
            "--volume" => {
                let v = val()?;
                if v.split(':').count() < 2 {
                    return Err(format!(
                        "--volume {v}: <source>:<path in the container>[:ro]"
                    ));
                }
                o.volumes.push(v);
            }
            "--entrypoint" => o.entrypoint.push(val()?),
            "--user" => o.user = Some(val()?),
            "--memory" => {
                let v = val()?;
                o.memory = Some(v.parse().map_err(|_| format!("--memory {v}: bytes"))?);
            }
            "--cpus" => {
                let v = val()?;
                let c: f64 = v
                    .parse()
                    .ok()
                    .filter(|c: &f64| *c > 0.0)
                    .ok_or(format!("--cpus {v}: a number above 0"))?;
                o.nano_cpus = Some((c * 1e9).round() as u64);
            }
            "--add-host" => o.hosts.push(val()?),
            "--device" => {
                let v = val()?;
                match v.split_once(':') {
                    Some((h, c)) if h.starts_with("/dev/") && c.starts_with("/dev/") => {
                        o.devices.push((h.into(), c.into()))
                    }
                    _ => {
                        return Err(format!(
                            "--device {v}: <host device>:<path in the container>"
                        ))
                    }
                }
            }
            "--seed" => {
                let v = val()?;
                if v.split(':').count() < 2 || !v.starts_with('/') {
                    return Err(format!(
                        "--seed {v}: <absolute path>:<path in the container>[:ro]"
                    ));
                }
                o.seeds.push(v);
            }
            "--" => {
                o.cmd = Some(it.collect());
                break;
            }
            _ => return Err(format!("unknown argument {a}")),
        }
    }
    if o.image.is_empty() {
        return Err("--image is required".into());
    }
    if !matches!(o.pull.as_str(), "missing" | "always" | "never") {
        return Err("--pull: missing, always or never".into());
    }
    Ok(o)
}

/// A JSON string literal.
fn js(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out += "\\\"",
            '\\' => out += "\\\\",
            '\n' => out += "\\n",
            '\r' => out += "\\r",
            '\t' => out += "\\t",
            c if (c as u32) < 0x20 => out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out + "\""
}

fn js_list(v: &[String]) -> String {
    format!(
        "[{}]",
        v.iter().map(|s| js(s)).collect::<Vec<_>>().join(",")
    )
}

/// Percent-encodes a query or path value.
fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The response of one request, its body read through `Transfer-Encoding: chunked`.
struct Response {
    status: u16,
    body: Box<dyn Read + Send>,
}

impl Response {
    fn text(mut self) -> Result<(u16, String), String> {
        let mut s = String::new();
        self.body
            .read_to_string(&mut s)
            .map_err(|e| e.to_string())?;
        Ok((self.status, s))
    }
}

struct Chunked<R> {
    r: R,
    left: usize,
    done: bool,
}

impl<R: BufRead> Read for Chunked<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.done || buf.is_empty() {
            return Ok(0);
        }
        if self.left == 0 {
            let mut line = String::new();
            self.r.read_line(&mut line)?;
            if line.trim().is_empty() {
                // The CRLF after the previous chunk.
                line.clear();
                self.r.read_line(&mut line)?;
            }
            let size = line.trim().split(';').next().unwrap_or("");
            self.left = usize::from_str_radix(size, 16)
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "bad chunk size"))?;
            if self.left == 0 {
                self.done = true;
                return Ok(0);
            }
        }
        let k = buf.len().min(self.left);
        let n = self.r.read(&mut buf[..k])?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.left -= n;
        Ok(n)
    }
}

/// This process's (uid, gid, supplementary groups), from /proc.
fn creds() -> Option<(u32, u32, Vec<u32>)> {
    let st = std::fs::read_to_string("/proc/self/status").ok()?;
    let field = |k: &str| -> Option<Vec<u32>> {
        let l = st.lines().find(|l| l.starts_with(k))?;
        Some(
            l[k.len()..]
                .split_whitespace()
                .filter_map(|n| n.parse().ok())
                .collect(),
        )
    };
    let (u, g) = (field("Uid:")?, field("Gid:")?);
    Some((*u.get(1)?, *g.get(1)?, field("Groups:").unwrap_or_default()))
}

/// Which part of `socket`'s path the engine socket is denied by: the first
/// folder this process cannot search, or the socket it cannot write
/// (faz-14/02).
fn denied(socket: &str) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let (uid, gid, groups) = creds()?;
    let allowed = |m: &std::fs::Metadata, bit: u32| {
        let mode = m.mode();
        if uid == 0 {
            return true;
        }
        if m.uid() == uid {
            mode & (bit << 6) != 0
        } else if m.gid() == gid || groups.contains(&m.gid()) {
            mode & (bit << 3) != 0
        } else {
            mode & bit != 0
        }
    };
    let who = format!("uid {uid} gid {gid} groups {groups:?}");
    let path = std::path::Path::new(socket);
    let mut dirs: Vec<&std::path::Path> = path.ancestors().skip(1).collect();
    dirs.reverse();
    for d in dirs {
        let m = std::fs::metadata(d).ok()?;
        if !allowed(&m, 0o1) {
            return Some(format!(
                "{who} cannot search {} ({}:{} {:o})",
                d.display(),
                m.uid(),
                m.gid(),
                m.mode() & 0o7777
            ));
        }
    }
    let m = std::fs::metadata(path).ok()?;
    if !allowed(&m, 0o2) {
        return Some(format!(
            "{who} cannot write the socket ({}:{} {:o}); give its group to the plugin or widen its mode",
            m.uid(),
            m.gid(),
            m.mode() & 0o7777
        ));
    }
    Some(format!(
        "{who} has the file permissions: a security module (AppArmor, SELinux) or the engine refused"
    ))
}

fn request(socket: &str, method: &str, path: &str, body: Option<&str>) -> Result<Response, String> {
    let mut s = UnixStream::connect(socket).map_err(|e| {
        if e.kind() == io::ErrorKind::PermissionDenied {
            if let Some(why) = denied(socket) {
                return format!("{socket}: {e}: {why}");
            }
        }
        format!("{socket}: {e}")
    })?;
    let body = body.unwrap_or("");
    let head = format!(
        "{method} {API}{path} HTTP/1.1\r\nHost: engine\r\nConnection: close\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    s.write_all(head.as_bytes())
        .and_then(|_| s.write_all(body.as_bytes()))
        .map_err(|e| format!("{socket}: {e}"))?;
    let mut r = BufReader::new(s);
    let mut line = String::new();
    r.read_line(&mut line).map_err(|e| e.to_string())?;
    let status = line
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .ok_or(format!("{method} {path}: bad response {line:?}"))?;
    let mut chunked = false;
    let mut length = None;
    loop {
        line.clear();
        r.read_line(&mut line).map_err(|e| e.to_string())?;
        let l = line.trim_end();
        if l.is_empty() {
            break;
        }
        if let Some((k, v)) = l.split_once(':') {
            let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
            if k == "transfer-encoding" && v.eq_ignore_ascii_case("chunked") {
                chunked = true;
            } else if k == "content-length" {
                length = v.parse::<u64>().ok();
            }
        }
    }
    let body: Box<dyn Read + Send> = if chunked {
        Box::new(Chunked {
            r,
            left: 0,
            done: false,
        })
    } else if let Some(n) = length {
        Box::new(r.take(n))
    } else {
        Box::new(r)
    };
    Ok(Response { status, body })
}

fn expect(r: Response, ok: &[u16], what: &str) -> Result<String, String> {
    let (status, text) = r.text()?;
    if ok.contains(&status) {
        Ok(text)
    } else {
        Err(format!("{what}: HTTP {status}: {}", text.trim()))
    }
}

/// The string value of `"key":"..."` in a flat JSON object.
fn field<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let i = json.find(&format!("\"{key}\""))? + key.len() + 2;
    let rest = json[i..].trim_start().strip_prefix(':')?.trim_start();
    if let Some(r) = rest.strip_prefix('"') {
        r.split('"').next()
    } else {
        rest.split([',', '}']).next().map(str::trim)
    }
}

fn ensure_image(o: &Opts) -> Result<(), String> {
    let have = request(
        &o.socket,
        "GET",
        &format!("/images/{}/json", enc(&o.image)),
        None,
    )?
    .text()?
    .0 == 200;
    match (o.pull.as_str(), have) {
        ("never", false) => return Err(format!("{}: image not present (--pull never)", o.image)),
        ("missing", true) | ("never", true) => return Ok(()),
        _ => {}
    }
    eprintln!("container-run: pulling {}", o.image);
    let text = expect(
        request(
            &o.socket,
            "POST",
            &format!("/images/create?fromImage={}", enc(&o.image)),
            None,
        )?,
        &[200],
        "pull",
    )?;
    // Errors during a pull arrive inside the 200 stream.
    if let Some(e) = text.lines().find_map(|l| field(l, "error")) {
        return Err(format!("pull {}: {e}", o.image));
    }
    Ok(())
}

fn create(o: &Opts) -> Result<String, String> {
    // A container of the same name was left by a killed plugin: replace it.
    let _ = request(
        &o.socket,
        "DELETE",
        &format!("/containers/{}?force=true", enc(&o.name)),
        None,
    )
    .and_then(Response::text);
    let mut body = format!(
        "{{\"Image\":{},\"Env\":{},\"HostConfig\":{{\"NetworkMode\":{},\"Binds\":{},\"ExtraHosts\":{}}}",
        js(&o.image),
        js_list(&o.env),
        js(&o.network),
        js_list(&o.volumes),
        js_list(&o.hosts)
    );
    if !o.devices.is_empty() {
        let list: Vec<String> = o
            .devices
            .iter()
            .map(|(h, c)| {
                format!(
                    "{{\"PathOnHost\":{},\"PathInContainer\":{},\"CgroupPermissions\":\"rwm\"}}",
                    js(h),
                    js(c)
                )
            })
            .collect();
        // HostConfig is the last object opened: put Devices inside it.
        body.pop();
        body += &format!(",\"Devices\":[{}]}}", list.join(","));
    }
    for (k, v) in [("Memory", o.memory), ("NanoCpus", o.nano_cpus)] {
        if let Some(v) = v {
            body.pop();
            body += &format!(",\"{k}\":{v}}}");
        }
    }
    if let Some(u) = &o.user {
        body += &format!(",\"User\":{}", js(u));
    }
    if !o.entrypoint.is_empty() {
        body += &format!(",\"Entrypoint\":{}", js_list(&o.entrypoint));
    }
    if let Some(c) = &o.cmd {
        body += &format!(",\"Cmd\":{}", js_list(c));
    }
    body += "}";
    let text = expect(
        request(
            &o.socket,
            "POST",
            &format!("/containers/create?name={}", enc(&o.name)),
            Some(&body),
        )?,
        &[201],
        "create",
    )?;
    field(&text, "Id")
        .map(str::to_string)
        .ok_or(format!("create: no Id in {text}"))
}

/// Copies the container's multiplexed output (8-byte frame headers: stream,
/// 0, 0, 0, big-endian length) to stdout and stderr.
fn relay(mut r: impl Read) {
    let mut h = [0u8; 8];
    let mut buf = vec![0u8; 32 * 1024];
    while r.read_exact(&mut h).is_ok() {
        let mut n = u32::from_be_bytes([h[4], h[5], h[6], h[7]]) as usize;
        while n > 0 {
            let k = n.min(buf.len());
            if r.read_exact(&mut buf[..k]).is_err() {
                return;
            }
            let _ = if h[0] == 2 {
                io::stderr().write_all(&buf[..k])
            } else {
                io::stdout().write_all(&buf[..k])
            };
            n -= k;
        }
        let _ = io::stdout().flush();
    }
}

/// The `n`th `--seed`: the package's copy (in the plugin's folder) is
/// copied into the work folder once (`$HOME/seed/<n>`), so the container
/// may change it and finds its changes after a restart, as with a compose
/// bind mount; a copy the package left out (an empty folder) is an empty
/// folder. Returns the bind (faz-14/03, D-125).
fn seed(n: usize, sd: &str) -> Result<String, String> {
    use std::os::unix::fs::PermissionsExt;
    let mut parts = sd.splitn(3, ':');
    let (from, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let ro = parts.next().map_or(String::new(), |m| format!(":{m}"));
    let home = std::env::var("HOME").map_err(|_| "--seed: HOME is not set".to_string())?;
    let src = std::path::Path::new(from);
    let mut dst = std::path::Path::new(&home).join("seed").join(n.to_string());
    if src.is_file() {
        dst = dst.join(src.file_name().unwrap_or_default());
    }
    if !dst.exists() {
        let e = |p: &std::path::Path| {
            let p = p.display().to_string();
            move |e: io::Error| format!("--seed {p}: {e}")
        };
        // The container's user is not the plugin's: let it write, as a
        // bound folder of the compose folder would.
        let open = |p: &std::path::Path, m| fs::set_permissions(p, fs::Permissions::from_mode(m));
        if src.is_file() {
            let parent = dst.parent().unwrap_or(&dst);
            fs::create_dir_all(parent).map_err(e(parent))?;
            fs::copy(src, &dst).map_err(e(src))?;
            open(&dst, 0o666).map_err(e(&dst))?;
        } else {
            let mut stack = vec![(src.to_path_buf(), dst.clone())];
            while let Some((from, to)) = stack.pop() {
                fs::create_dir_all(&to).map_err(e(&to))?;
                open(&to, 0o777).map_err(e(&to))?;
                for f in fs::read_dir(&from).into_iter().flatten().flatten() {
                    let (a, b) = (f.path(), to.join(f.file_name()));
                    if a.is_dir() {
                        stack.push((a, b));
                    } else {
                        fs::copy(&a, &b).map_err(e(&a))?;
                        open(&b, 0o666).map_err(e(&b))?;
                    }
                }
            }
        }
    }
    Ok(format!("{}:{target}{ro}", dst.display()))
}

fn run(o: &Opts) -> Result<u8, String> {
    let stop = Arc::new(AtomicBool::new(false));
    for sig in [signal_hook::consts::SIGTERM, signal_hook::consts::SIGINT] {
        signal_hook::flag::register(sig, Arc::clone(&stop)).map_err(|e| e.to_string())?;
    }
    let mut o = o.clone();
    for (n, sd) in std::mem::take(&mut o.seeds).iter().enumerate() {
        o.volumes.push(seed(n, sd)?);
    }
    // The runtime binds a declared port at its path in the plugin's own
    // /dev (`serial.at`); absent there, the manifest did not grant it
    // (faz-15/02, D-128).
    for (host, c) in &o.devices {
        if !std::path::Path::new(c).exists() {
            return Err(format!(
                "--device {host}:{c}: {c} is not in this plugin's /dev: declare it in \
                 [needs] serial = [{{ path = \"{host}\", at = \"{c}\" }}]"
            ));
        }
    }
    let o = &o;
    ensure_image(o)?;
    let id = create(o)?;
    let short = &id[..id.len().min(12)];
    expect(
        request(&o.socket, "POST", &format!("/containers/{id}/start"), None)?,
        &[204, 304],
        "start",
    )?;
    eprintln!("container-run: {} started as {} ({short})", o.image, o.name);
    // Podman answers a follow request only once there is output: its own thread.
    let (sock, lid) = (o.socket.clone(), id.clone());
    let relayer = thread::spawn(move || {
        let path = format!("/containers/{lid}/logs?follow=true&stdout=true&stderr=true");
        if let Ok(r) = request(&sock, "GET", &path, None) {
            relay(r.body);
        }
    });
    let (tx, rx) = mpsc::channel();
    let (sock, wid) = (o.socket.clone(), id.clone());
    thread::spawn(move || {
        let r = request(&sock, "POST", &format!("/containers/{wid}/wait"), None)
            .and_then(|r| expect(r, &[200], "wait"));
        let _ = tx.send(r);
    });
    let mut stopping = false;
    let code = loop {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(r) => {
                let text = r?;
                let code = field(&text, "StatusCode")
                    .and_then(|c| c.parse::<i64>().ok())
                    .unwrap_or(1);
                break if stopping {
                    143
                } else {
                    code.clamp(0, 255) as u8
                };
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if stop.load(Ordering::Relaxed) && !stopping {
                    stopping = true;
                    eprintln!("container-run: stopping {short}");
                    let _ = request(
                        &o.socket,
                        "POST",
                        &format!("/containers/{id}/stop?t=10"),
                        None,
                    )
                    .and_then(Response::text);
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break 1,
        }
    };
    let _ = relayer.join();
    let _ = request(
        &o.socket,
        "DELETE",
        &format!("/containers/{id}?force=true"),
        None,
    )
    .and_then(Response::text);
    if !stopping {
        eprintln!("container-run: {short} exited with {code}");
    }
    Ok(code)
}

fn main() -> ExitCode {
    let o = match parse(std::env::args().skip(1).collect()) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("container-run: {e}");
            return ExitCode::from(2);
        }
    };
    match run(&o) {
        Ok(c) => ExitCode::from(c),
        Err(e) => {
            eprintln!("container-run: {e}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_and_query_encoding() {
        assert_eq!(js("a\"b\\c\n"), r#""a\"b\\c\n""#);
        assert_eq!(js_list(&["x".into(), "y z".into()]), r#"["x","y z"]"#);
        assert_eq!(enc("nodered/node-red:4"), "nodered%2Fnode-red%3A4");
        assert_eq!(field(r#"{"Id":"abc","Warnings":[]}"#, "Id"), Some("abc"));
        assert_eq!(field(r#"{"StatusCode": 3}"#, "StatusCode"), Some("3"));
    }

    #[test]
    fn chunked_bodies_are_joined() {
        let raw = b"4\r\nWiki\r\n5;x=1\r\npedia\r\n0\r\n\r\n";
        let mut c = Chunked {
            r: BufReader::new(&raw[..]),
            left: 0,
            done: false,
        };
        let mut s = String::new();
        c.read_to_string(&mut s).unwrap();
        assert_eq!(s, "Wikipedia");
    }

    #[test]
    fn options() {
        let o = parse(
            ["--image", "a:1", "--env", "K=V", "--", "node", "x.js"]
                .map(String::from)
                .to_vec(),
        )
        .unwrap();
        assert_eq!(o.cmd.unwrap(), ["node", "x.js"]);
        assert_eq!(o.env, ["K=V"]);
        let o = parse(
            [
                "--image",
                "a",
                "--volume",
                "data:/data",
                "--entrypoint",
                "/bin/x",
            ]
            .map(String::from)
            .to_vec(),
        )
        .unwrap();
        assert_eq!(
            (o.volumes, o.entrypoint),
            (vec!["data:/data".into()], vec!["/bin/x".into()])
        );
        assert!(parse(["--image", "a", "--volume", "x"].map(String::from).to_vec()).is_err());
        assert!(parse(vec![]).is_err());
        assert!(parse(["--image", "a", "--pull", "x"].map(String::from).to_vec()).is_err());
    }
}
