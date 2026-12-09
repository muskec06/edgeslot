//! Load generator for the fleet server (faz-21/04): `N` simulated devices
//! enroll and send signed heartbeats over real HTTP, one new connection per
//! request like the agent, spread evenly over the heartbeat interval. A
//! panel poll (what an open panel asks for, every `--panel-every`
//! seconds, 0: none; `--panel-full`: the whole device list) runs alongside. With
//! `--pid` it samples the server's RSS, CPU time and disk writes from
//! `/proc`. Prints one JSON object.
//!
//! cargo run --release -p edgeslot-fleet --example fleet_load -- \
//!     --url http://127.0.0.1:8640 --token est_... --devices 1000

use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use edgeslotd::sign::Signer;
use serde_json::{json, Value};

struct Args {
    host: String,
    token: String,
    devices: usize,
    every: u64,
    seconds: u64,
    warmup: u64,
    threads: usize,
    pid: Option<u32>,
    seed: u64,
    panel: u64,
    panel_full: bool,
    waiters: usize,
}

fn args() -> Result<Args, String> {
    let mut a = Args {
        host: "127.0.0.1:8640".into(),
        token: String::new(),
        devices: 1000,
        every: 30,
        seconds: 90,
        warmup: 0,
        threads: 64,
        pid: None,
        seed: 1,
        panel: 5,
        panel_full: false,
        waiters: 0,
    };
    let v: Vec<String> = std::env::args().skip(1).collect();
    let mut it = v.iter();
    while let Some(k) = it.next() {
        if k == "--panel-full" {
            a.panel_full = true;
            continue;
        }
        let val = it.next().ok_or(format!("{k}: value missing"))?;
        let num = || val.parse::<u64>().map_err(|_| format!("{k}: a number"));
        match k.as_str() {
            "--url" => {
                a.host = val
                    .strip_prefix("http://")
                    .ok_or("--url: http://host:port")?
                    .trim_end_matches('/')
                    .to_string();
            }
            "--token" => a.token = val.clone(),
            "--devices" => a.devices = num()? as usize,
            "--every" => a.every = num()?.max(1),
            "--seconds" => a.seconds = num()?,
            "--warmup" => a.warmup = num()?,
            "--threads" => a.threads = num()?.max(1) as usize,
            "--pid" => a.pid = Some(num()? as u32),
            "--seed" => a.seed = num()?,
            "--panel-every" => a.panel = num()?,
            "--waiters" => a.waiters = num()? as usize,
            "--preview" => PREVIEW.store(num()? as usize, Ordering::Relaxed),
            _ => return Err(format!("unknown argument {k}")),
        }
    }
    if a.warmup == 0 {
        a.warmup = a.every;
    }
    if a.token.is_empty() {
        return Err("--token: an operator API token".into());
    }
    Ok(a)
}

fn unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// One HTTP/1.1 request on a new connection; the status and body.
fn call(
    host: &str,
    method: &str,
    path: &str,
    headers: &[(String, String)],
    body: &[u8],
) -> Result<(u16, Vec<u8>), String> {
    let mut s = TcpStream::connect(host).map_err(|e| format!("connect: {e}"))?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = s.set_nodelay(true);
    let mut head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nContent-Length: {}\r\n",
        body.len()
    );
    if !body.is_empty() {
        head.push_str("Content-Type: application/json\r\n");
    }
    for (k, v) in headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    let mut msg = head.into_bytes();
    msg.extend_from_slice(body);
    s.write_all(&msg).map_err(|e| format!("write: {e}"))?;
    let mut out = Vec::new();
    s.read_to_end(&mut out).map_err(|e| format!("read: {e}"))?;
    let end = out
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or("no response head")?;
    let status = std::str::from_utf8(&out[..end])
        .ok()
        .and_then(|h| h.split(' ').nth(1))
        .and_then(|c| c.parse().ok())
        .ok_or("bad status line")?;
    Ok((status, out[end + 4..].to_vec()))
}

fn bearer(token: &str) -> Vec<(String, String)> {
    vec![("Authorization".into(), format!("Bearer {token}"))]
}

/// Device `i`'s key: the same seed gives the same devices, so a second
/// run against the same server re-enrolls them without new records.
fn key(seed: u64, i: usize) -> Signer {
    let mut s = [0u8; 32];
    s[..8].copy_from_slice(&seed.to_le_bytes());
    s[8..16].copy_from_slice(&(i as u64).to_le_bytes());
    s[16..24].copy_from_slice(b"fleetld!");
    Signer::from_seed(s)
}

struct Device {
    id: String,
    key: Signer,
}

/// Enrolls the devices from `threads` threads.
fn enroll(a: &Args) -> Result<Vec<Device>, String> {
    let (s, v) = call(
        &a.host,
        "POST",
        "/api/v1/enroll-tokens",
        &bearer(&a.token),
        json!({"name": "load test", "labels": {"site": "load"}})
            .to_string()
            .as_bytes(),
    )?;
    if s != 201 {
        return Err(format!("enroll token: {s} {}", String::from_utf8_lossy(&v)));
    }
    let secret = serde_json::from_slice::<Value>(&v).map_err(|e| e.to_string())?["token"]
        .as_str()
        .ok_or("enroll token: no secret")?
        .to_string();
    let next = Arc::new(AtomicU64::new(0));
    let out = Arc::new(Mutex::new(Vec::new()));
    std::thread::scope(|sc| {
        for _ in 0..a.threads.min(16) {
            let next = Arc::clone(&next);
            let out = Arc::clone(&out);
            let secret = &secret;
            sc.spawn(move || loop {
                let i = next.fetch_add(1, Ordering::Relaxed) as usize;
                if i >= a.devices {
                    return;
                }
                let k = key(a.seed, i);
                let body = json!({"token": secret, "public_key": k.public_hex(),
                    "name": format!("load-{i:05}"), "arch": "aarch64", "version": "0.0.1"});
                let r = call(
                    &a.host,
                    "POST",
                    "/api/v1/enroll",
                    &[],
                    body.to_string().as_bytes(),
                );
                let id = match r {
                    Ok((200 | 201, v)) => serde_json::from_slice::<Value>(&v)
                        .ok()
                        .and_then(|v| v["device"].as_str().map(String::from)),
                    _ => None,
                };
                out.lock()
                    .unwrap()
                    .push((i, id.map(|id| Device { id, key: k })));
            });
        }
    });
    let mut all = std::mem::take(&mut *out.lock().unwrap());
    all.sort_by_key(|(i, _)| *i);
    let n = all.len();
    let devices: Vec<Device> = all.into_iter().filter_map(|(_, d)| d).collect();
    if devices.len() != n {
        return Err(format!("enrolled {} of {n}", devices.len()));
    }
    Ok(devices)
}

/// Numbers each heartbeat's `preview` carries (`--preview`, faz-22/04).
static PREVIEW: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn heartbeat(i: usize, round: u64) -> Vec<u8> {
    let plugins: Vec<Value> = ["modbus-reader", "mqtt-bridge", "meter"]
        .iter()
        .map(|p| {
            json!({"name": p, "version": "1.0.0", "state": "running", "restarts": 0,
                        "rss_kb": 1200 + (i % 700), "update": "applied"})
        })
        .collect();
    json!({"version": "0.0.1", "arch": "aarch64", "every": 30, "uptime": 100 + round * 30,
           "mem_kb": 180_000 + ((i as u64 * 37 + round * 101) % 20_000), "mem_total_kb": 1_000_000,
           "channel": "stable", "plugins": plugins, "failed": [], "configs": {},
           "preview": preview(i, round)})
    .to_string()
    .into_bytes()
}

/// A plugin's field data: `--preview` numbers written now.
fn preview(i: usize, round: u64) -> Value {
    let n = PREVIEW.load(Ordering::Relaxed);
    if n == 0 {
        return json!({});
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let values: serde_json::Map<String, Value> = (0..n)
        .map(|k| {
            (
                format!("value_{k:02}"),
                json!((i * 31 + k) as f64 + round as f64 * 0.5),
            )
        })
        .collect();
    json!({"modbus-reader": {"time": now, "values": values}})
}

/// One heartbeat: (latency µs, status or 0 on a transport error).
fn beat(host: &str, d: &Device, i: usize, round: u64, nonce: u64) -> (u64, u16) {
    let path = format!("/api/v1/devices/{}/heartbeat", d.id);
    signed(host, d, &path, &heartbeat(i, round), nonce)
}

/// One `wait` at the server, as an agent between heartbeats: the status.
fn wait(host: &str, d: &Device, nonce: u64) -> u16 {
    let path = format!("/api/v1/devices/{}/wait", d.id);
    signed(host, d, &path, br#"{"timeout":25}"#, nonce).1
}

fn signed(host: &str, d: &Device, path: &str, body: &[u8], nonce: u64) -> (u64, u16) {
    let t = unix();
    let nonce = format!("{nonce:016x}");
    let sig = d.key.sign_request("POST", path, t, &nonce, body);
    let h = vec![
        ("X-Edgeslot-Device".to_string(), d.id.clone()),
        ("X-Edgeslot-Time".into(), t.to_string()),
        ("X-Edgeslot-Nonce".into(), nonce),
        ("X-Edgeslot-Signature".into(), sig),
    ];
    let start = Instant::now();
    let s = call(host, "POST", path, &h, body).map_or(0, |(s, _)| s);
    (start.elapsed().as_micros() as u64, s)
}

#[derive(Default, Clone, Copy)]
struct Proc {
    rss_kb: u64,
    cpu_ticks: u64,
    write_bytes: u64,
}

fn sample(pid: u32) -> Option<Proc> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let rss_kb = status
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .and_then(|v| v.split_whitespace().next()?.parse().ok())?;
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // Fields after the command name: utime and stime are the 14th and 15th.
    let rest: Vec<&str> = stat.rsplit_once(')')?.1.split_whitespace().collect();
    let cpu_ticks = rest.get(11)?.parse::<u64>().ok()? + rest.get(12)?.parse::<u64>().ok()?;
    let write_bytes = std::fs::read_to_string(format!("/proc/{pid}/io"))
        .ok()
        .and_then(|io| {
            io.lines()
                .find_map(|l| l.strip_prefix("write_bytes:"))
                .and_then(|v| v.trim().parse().ok())
        })
        .unwrap_or(0);
    Some(Proc {
        rss_kb,
        cpu_ticks,
        write_bytes,
    })
}

fn pct(v: &mut [u64], p: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_unstable();
    let k = ((v.len() as f64 * p).ceil() as usize).clamp(1, v.len()) - 1;
    v[k] as f64 / 1000.0
}

fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

fn run(a: &Args) -> Result<Value, String> {
    let rss_idle = a.pid.and_then(sample).map(|p| p.rss_kb);
    let t = Instant::now();
    let devices = Arc::new(enroll(a)?);
    let enroll_s = t.elapsed().as_secs_f64();

    // Scheduler: device i beats at i * every / n into each round.
    let (tx, rx) = mpsc::channel::<(usize, u64, Instant)>();
    let rx = Arc::new(Mutex::new(rx));
    let measuring = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let lat = Arc::new(Mutex::new(Vec::<u64>::new()));
    let lag = Arc::new(Mutex::new(Vec::<u64>::new()));
    let errors = Arc::new(Mutex::new(std::collections::BTreeMap::<u16, u64>::new()));
    let nonce = Arc::new(AtomicU64::new(a.seed << 40 | (unix() & 0xff_ffff) << 16));
    let mut workers = Vec::new();
    for _ in 0..a.threads {
        let rx = Arc::clone(&rx);
        let devices = Arc::clone(&devices);
        let (lat, lag, errors, measuring, nonce) = (
            Arc::clone(&lat),
            Arc::clone(&lag),
            Arc::clone(&errors),
            Arc::clone(&measuring),
            Arc::clone(&nonce),
        );
        let host = a.host.clone();
        workers.push(std::thread::spawn(move || loop {
            let job = rx.lock().unwrap().recv();
            let Ok((i, round, due)) = job else { return };
            let late = due.elapsed().as_micros() as u64;
            let n = nonce.fetch_add(1, Ordering::Relaxed);
            let (us, s) = beat(&host, &devices[i], i, round, n);
            if measuring.load(Ordering::Relaxed) {
                lat.lock().unwrap().push(us);
                lag.lock().unwrap().push(late);
                if s != 200 {
                    *errors.lock().unwrap().entry(s).or_default() += 1;
                }
            }
        }));
    }

    // The panel: every 5 s, what an open panel asks for (faz-22/03): the
    // summary and info, one page of the device list, and the overview's
    // attention list, history and recent events. With `--panel-full`, the
    // whole device list instead (the panel before faz-22/03).
    let panel = Arc::new(Mutex::new((
        Vec::<u64>::new(),
        Vec::<u64>::new(),
        0u64,
        0u64,
    )));
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let poller = {
        let (panel, stop, measuring) = (
            Arc::clone(&panel),
            Arc::clone(&stop),
            Arc::clone(&measuring),
        );
        let (host, token, panel_every) = (a.host.clone(), a.token.clone(), a.panel);
        let list = if a.panel_full {
            "/api/v1/devices"
        } else {
            "/api/v1/devices?sort=status&counts=1&offset=0&limit=100"
        };
        std::thread::spawn(move || {
            let paths = [
                list,
                "/api/v1/summary",
                "/api/v1/info",
                "/api/v1/devices?state=attention&sort=status&limit=5",
                "/api/v1/history",
                "/api/v1/events?limit=8",
            ];
            while panel_every > 0 && !stop.load(Ordering::Relaxed) {
                let mut round = 0u64;
                for (k, path) in paths.iter().enumerate() {
                    let t = Instant::now();
                    let r = call(&host, "GET", path, &bearer(&token), &[]);
                    let us = t.elapsed().as_micros() as u64;
                    let bytes = match &r {
                        Ok((200, b)) => b.len() as u64,
                        _ => 0,
                    };
                    round += bytes;
                    if measuring.load(Ordering::Relaxed) {
                        let mut p = panel.lock().unwrap();
                        match k {
                            0 => {
                                p.0.push(us);
                                p.2 = p.2.max(bytes);
                            }
                            1 => p.1.push(us),
                            _ => {}
                        }
                    }
                }
                if measuring.load(Ordering::Relaxed) {
                    let mut p = panel.lock().unwrap();
                    p.3 = p.3.max(round);
                }
                std::thread::sleep(Duration::from_secs(panel_every));
            }
        })
    };

    // Devices waiting at the server between heartbeats (one thread each,
    // small stacks): connections the server holds without a worker.
    let wait_errors = Arc::new(AtomicU64::new(0));
    let wait_answers = Arc::new(AtomicU64::new(0));
    let mut waiters = Vec::new();
    for i in 0..a.waiters.min(devices.len()) {
        let (devices, stop, nonce, errs, answers) = (
            Arc::clone(&devices),
            Arc::clone(&stop),
            Arc::clone(&nonce),
            Arc::clone(&wait_errors),
            Arc::clone(&wait_answers),
        );
        let host = a.host.clone();
        let t = std::thread::Builder::new()
            .stack_size(128 * 1024)
            .spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    let n = nonce.fetch_add(1, Ordering::Relaxed);
                    match wait(&host, &devices[i], n) {
                        200 => {
                            answers.fetch_add(1, Ordering::Relaxed);
                        }
                        _ => {
                            errs.fetch_add(1, Ordering::Relaxed);
                            std::thread::sleep(Duration::from_secs(1));
                        }
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        waiters.push(t);
    }
    let n = devices.len();
    let step = Duration::from_secs(a.every).as_nanos() / n as u128;
    let start = Instant::now();
    let total = a.warmup + a.seconds;
    let mut before = None;
    let mut samples = Vec::new();
    let mut next_sample = Duration::ZERO;
    let mut k: u64 = 0;
    loop {
        let round = k / n as u64;
        let i = (k % n as u64) as usize;
        let at = Duration::from_nanos((k as u128 * step) as u64);
        if at >= Duration::from_secs(total) {
            break;
        }
        if !measuring.load(Ordering::Relaxed) && at >= Duration::from_secs(a.warmup) {
            measuring.store(true, Ordering::Relaxed);
            before = a.pid.and_then(sample).map(|p| (p, Instant::now()));
        }
        if at >= next_sample {
            if let Some(p) = a.pid.and_then(sample) {
                samples.push(p.rss_kb);
            }
            next_sample += Duration::from_secs(5);
        }
        let due = start + at;
        if let Some(w) = due.checked_duration_since(Instant::now()) {
            std::thread::sleep(w);
        }
        tx.send((i, round, due)).map_err(|e| e.to_string())?;
        k += 1;
    }
    drop(tx);
    for w in workers {
        let _ = w.join();
    }
    let after = a.pid.and_then(sample).map(|p| (p, Instant::now()));
    stop.store(true, Ordering::Relaxed);
    let _ = poller.join();
    // Waiters end with their current wait (at most 25 s): not joined.
    drop(waiters);

    let mut lat = std::mem::take(&mut *lat.lock().unwrap());
    let mut lag = std::mem::take(&mut *lag.lock().unwrap());
    let errors = std::mem::take(&mut *errors.lock().unwrap());
    let (mut list, mut summary, list_bytes, round_bytes) =
        std::mem::take(&mut *panel.lock().unwrap());
    let ticks = 100.0; // USER_HZ on Linux
    let server = match (before, after) {
        (Some((b, tb)), Some((e, te))) => {
            let secs = te.duration_since(tb).as_secs_f64();
            json!({
                "rss_idle_kb": rss_idle,
                "rss_end_kb": e.rss_kb,
                "rss_max_kb": samples.iter().copied().max().unwrap_or(e.rss_kb).max(e.rss_kb),
                "cpu_percent": round2((e.cpu_ticks - b.cpu_ticks) as f64 / ticks / secs * 100.0),
                "disk_write_kb_per_s": round2((e.write_bytes - b.write_bytes) as f64 / 1024.0 / secs),
            })
        }
        _ => Value::Null,
    };
    let count = lat.len();
    Ok(json!({
        "devices": n,
        "every_s": a.every,
        "measured_s": a.seconds,
        "enroll_s": round2(enroll_s),
        "heartbeats": count,
        "heartbeats_per_s": round2(count as f64 / a.seconds as f64),
        "errors": errors.iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<serde_json::Map<_, _>>(),
        "latency_ms": {"p50": pct(&mut lat, 0.50), "p90": pct(&mut lat, 0.90),
                       "p99": pct(&mut lat, 0.99), "max": pct(&mut lat, 1.0)},
        "client_lag_ms_p99": pct(&mut lag, 0.99),
        "panel_ms": {"devices_p50": pct(&mut list, 0.5), "devices_max": pct(&mut list, 1.0),
                     "devices_bytes": list_bytes,
                     "round_bytes": round_bytes,
                     "full_list": a.panel_full,
                     "summary_p50": pct(&mut summary, 0.5), "summary_max": pct(&mut summary, 1.0)},
        "server": server,
        "waiters": a.waiters.min(n),
        "wait_answers": wait_answers.load(Ordering::Relaxed),
        "wait_errors": wait_errors.load(Ordering::Relaxed),
    }))
}

fn main() {
    match args().and_then(|a| run(&a)) {
        Ok(v) => println!("{v}"),
        Err(e) => {
            eprintln!("fleet_load: {e}");
            std::process::exit(1);
        }
    }
}
