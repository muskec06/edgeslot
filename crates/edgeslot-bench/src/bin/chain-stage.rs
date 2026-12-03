//! One stage of the comparison workload (faz-1/06), runnable as an
//! Edgeslot plugin or as a plain process / container:
//!
//! ```text
//! chain-stage src <interval-us>     emit 16-byte records: u64 seq, u64 t (monotonic ns)
//! chain-stage filter                forward records whose seq is not a multiple of 10
//! chain-stage sink <n> <out.json>   measure end-to-end latency of n records
//! chain-stage tally <out.json>      count records forever, rewrite the file each second
//! ```
//!
//! Under Edgeslot (EDGESLOT_CONTROL_FD set) stages talk over the topics
//! `cmp/raw` and `cmp/clean`; otherwise over Unix datagram sockets
//! `filter.sock` and `sink.sock` in `$CHAIN_DIR` (default /run/chain), the
//! cheapest IPC available between containers that share a volume.

use std::io;
use std::os::unix::net::UnixDatagram;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const RECORD: usize = 16;

fn now_ns() -> u64 {
    let t = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
    t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64
}

enum In {
    Bus(edgeslot_sdk::Subscriber),
    Sock(UnixDatagram),
}

enum Out {
    Bus(edgeslot_sdk::Publisher),
    Sock(UnixDatagram, PathBuf),
}

impl In {
    fn recv(&mut self, buf: &mut [u8; RECORD]) -> io::Result<()> {
        match self {
            In::Bus(s) => {
                s.recv(buf);
                Ok(())
            }
            In::Sock(s) => s.recv(buf).map(|_| ()),
        }
    }
}

impl Out {
    fn send(&mut self, buf: &[u8]) -> io::Result<()> {
        match self {
            Out::Bus(p) => p.send(buf).map(|_| ()),
            // The next stage may not be up yet: drop until it is.
            Out::Sock(s, to) => match s.send_to(buf, &*to) {
                Ok(_) => Ok(()),
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                    ) =>
                {
                    Ok(())
                }
                Err(e) => Err(e),
            },
        }
    }
}

struct Io {
    client: Option<edgeslot_sdk::Client>,
    dir: PathBuf,
}

impl Io {
    fn input(&self, topic: &str, sock: &str) -> io::Result<In> {
        match &self.client {
            Some(c) => Ok(In::Bus(c.subscriber(topic)?)),
            None => {
                let path = self.dir.join(sock);
                let _ = std::fs::remove_file(&path);
                Ok(In::Sock(UnixDatagram::bind(path)?))
            }
        }
    }

    fn output(&self, topic: &str, sock: &str) -> io::Result<Out> {
        match &self.client {
            Some(c) => Ok(Out::Bus(c.publisher(topic)?)),
            None => Ok(Out::Sock(UnixDatagram::unbound()?, self.dir.join(sock))),
        }
    }
}

fn pct(sorted: &[u64], p: f64) -> f64 {
    let i = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[i] as f64 / 1000.0
}

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).cloned().unwrap_or_default();
    let client = if std::env::var_os("EDGESLOT_CONTROL_FD").is_some() {
        Some(edgeslot_sdk::Client::from_env()?)
    } else {
        None
    };
    // Under Edgeslot the result goes to the work dir (the cwd).
    let dir = match (&client, std::env::var_os("CHAIN_DIR")) {
        (Some(_), _) => PathBuf::from("."),
        (None, Some(d)) => PathBuf::from(d),
        (None, None) => PathBuf::from("/run/chain"),
    };
    let io = Io { client, dir };
    let mut buf = [0u8; RECORD];
    match arg(0).as_str() {
        "src" => {
            let interval = Duration::from_micros(arg(1).parse().unwrap_or(1000));
            let mut out = io.output("cmp/raw", "filter.sock")?;
            println!("ready src");
            for seq in 0u64.. {
                buf[..8].copy_from_slice(&seq.to_le_bytes());
                buf[8..].copy_from_slice(&now_ns().to_le_bytes());
                out.send(&buf)?;
                std::thread::sleep(interval);
            }
        }
        "filter" => {
            let mut inp = io.input("cmp/raw", "filter.sock")?;
            let mut out = io.output("cmp/clean", "sink.sock")?;
            println!("ready filter");
            loop {
                inp.recv(&mut buf)?;
                if u64::from_le_bytes(buf[..8].try_into().unwrap()) % 10 != 0 {
                    out.send(&buf)?;
                }
            }
        }
        "sink" => {
            let n: usize = arg(1).parse().unwrap_or(1000);
            let out_file = io.dir.join(arg(2));
            let mut inp = io.input("cmp/clean", "sink.sock")?;
            println!("ready sink");
            let mut lat = Vec::with_capacity(n);
            let mut first_unix_ms = 0u128;
            while lat.len() < n {
                inp.recv(&mut buf)?;
                if first_unix_ms == 0 {
                    first_unix_ms = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map_or(0, |d| d.as_millis());
                }
                let t = u64::from_le_bytes(buf[8..].try_into().unwrap());
                lat.push(now_ns().saturating_sub(t));
            }
            lat.sort_unstable();
            let json = format!(
                "{{\"received\": {n}, \"first_unix_ms\": {first_unix_ms}, \"p50_us\": {:.1}, \"p99_us\": {:.1}, \"max_us\": {:.1}}}\n",
                pct(&lat, 0.5),
                pct(&lat, 0.99),
                pct(&lat, 1.0)
            );
            std::fs::write(&out_file, json)?;
            println!("sink done");
            loop {
                std::thread::sleep(Duration::from_secs(3600));
            }
        }
        "tally" => {
            // Long runs (scripts/soak.py): received count and newest seq.
            let out_file = io.dir.join(arg(1));
            let mut inp = io.input("cmp/clean", "sink.sock")?;
            println!("ready tally");
            let (mut n, mut last) = (0u64, std::time::Instant::now());
            loop {
                inp.recv(&mut buf)?;
                n += 1;
                if last.elapsed() >= Duration::from_secs(1) {
                    last = std::time::Instant::now();
                    let seq = u64::from_le_bytes(buf[..8].try_into().unwrap());
                    let tmp = out_file.with_extension("tmp");
                    std::fs::write(&tmp, format!("{{\"received\": {n}, \"seq\": {seq}}}\n"))?;
                    std::fs::rename(&tmp, &out_file)?;
                }
            }
        }
        _ => {
            eprintln!(
                "usage: chain-stage src <interval-us> | filter | sink <n> <out.json> | tally <out.json>"
            );
            std::process::exit(2);
        }
    }
    Ok(())
}
