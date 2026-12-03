//! Benchmarks for Edgeslot, run through the real runtime: the bench binary
//! starts a supervisor whose plugins are this same binary in publisher and
//! subscriber modes.
//!
//! `edgeslot-bench [--quick] [--out <file.json>]` prints a table and one
//! JSON object; `--out` also writes the JSON. With `--quick` it checks
//! regression thresholds and exits non-zero when one is exceeded.

mod footprint;

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use edgeslot_sdk::Client;
use edgeslotd::manifest::{self, Loaded};
use edgeslotd::supervisor::{Config, RunAs, Supervisor};

const RECORD: usize = 1024;
const TOPIC: &str = "bench";

fn now_ns() -> u64 {
    let t = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
    t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64
}

fn wait_for(path: &Path, timeout: Duration) -> Option<String> {
    let end = Instant::now() + timeout;
    while Instant::now() < end {
        if let Ok(s) = fs::read_to_string(path) {
            if s.ends_with('\n') {
                return Some(s);
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    None
}

fn percentile(sorted: &[u64], p: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let i = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[i]
}

/// Publisher: `pub <mode> <n> <interval_us> <ready-file>`.
fn publisher(mode: &str, n: u64, interval_us: u64, ready: &Path) {
    let c = Client::from_env().expect("control socket");
    let mut p = c.publisher(TOPIC).expect("publisher");
    wait_for(ready, Duration::from_secs(10)).expect("subscriber not ready");
    let mut buf = vec![0xa5u8; RECORD];
    let interval = Duration::from_micros(interval_us);
    let start = Instant::now();
    for seq in 0..n {
        buf[..8].copy_from_slice(&seq.to_le_bytes());
        buf[8..16].copy_from_slice(&now_ns().to_le_bytes());
        p.send(&buf).unwrap();
        if mode == "lat" {
            std::thread::sleep(interval);
        }
    }
    let secs = start.elapsed().as_secs_f64();
    println!("published {n} in {secs:.3}s");
    loop {
        std::thread::sleep(Duration::from_secs(3600));
    }
}

/// Subscriber: `sub <mode> <n> <out-file>`; writes a JSON object.
fn subscriber(mode: &str, n: u64, out: &Path) {
    let c = Client::from_env().expect("control socket");
    let mut s = c.subscriber(TOPIC).expect("subscriber");
    let mut ready = out.as_os_str().to_owned();
    ready.push(".ready");
    fs::write(&ready, "ready\n").unwrap();
    let mut buf = vec![0u8; RECORD];
    let mut lat = Vec::with_capacity(n as usize);
    let mut received = 0u64;
    let mut first = None;
    loop {
        s.recv(&mut buf);
        let t = now_ns();
        first.get_or_insert_with(Instant::now);
        received += 1;
        let seq = u64::from_le_bytes(buf[..8].try_into().unwrap());
        let sent = u64::from_le_bytes(buf[8..16].try_into().unwrap());
        if mode == "lat" {
            lat.push(t.saturating_sub(sent));
        }
        if seq == n - 1 {
            break;
        }
    }
    let secs = first.unwrap().elapsed().as_secs_f64().max(1e-9);
    lat.sort_unstable();
    let json = if mode == "lat" {
        format!(
            "{{\"received\":{received},\"lost\":{},\"p50_us\":{:.1},\"p99_us\":{:.1},\"max_us\":{:.1}}}\n",
            s.lost(),
            percentile(&lat, 0.50) as f64 / 1e3,
            percentile(&lat, 0.99) as f64 / 1e3,
            percentile(&lat, 1.0) as f64 / 1e3,
        )
    } else {
        format!(
            "{{\"received\":{received},\"lost\":{},\"mb_per_s\":{:.1},\"msgs_per_s\":{:.0}}}\n",
            s.lost(),
            (received as f64 * RECORD as f64) / secs / 1e6,
            received as f64 / secs,
        )
    };
    fs::write(out, json).unwrap();
    loop {
        std::thread::sleep(Duration::from_secs(3600));
    }
}

fn plugin(dir: &Path, name: &str, args: &[String], section: &str) -> Loaded {
    let exe = std::env::current_exe().unwrap();
    let pdir = dir.join("plugins").join(name);
    fs::create_dir_all(&pdir).unwrap();
    let args: Vec<String> = args.iter().map(|a| format!("{a:?}")).collect();
    let text = format!(
        "name = {name:?}\nversion = \"1\"\nexec = {:?}\nargs = [{}]\n[needs]\nwrite = [{:?}]\n[[{section}]]\ntopic = \"{TOPIC}\"\nrecord_size = {RECORD}\n",
        exe.display().to_string(),
        args.join(", "),
        // The subscriber writes its result next to the plugin folders.
        dir.display().to_string()
    );
    let file = pdir.join("slot.toml");
    fs::write(&file, &text).unwrap();
    Loaded {
        manifest: manifest::parse(&file, &text).unwrap(),
        file,
    }
}

/// Runs one publisher/subscriber pair through the supervisor.
fn run_pair(root: &Path, mode: &str, n: u64, interval_us: u64) -> String {
    let dir = root.join(mode);
    let out = dir.join("result.json");
    let ready = dir.join("result.json.ready");
    let s = |v: &str| v.to_string();
    let sub = plugin(
        &dir,
        "sub",
        &[s("sub"), s(mode), n.to_string(), out.display().to_string()],
        "subscribe",
    );
    let publ = plugin(
        &dir,
        "pub",
        &[
            s("pub"),
            s(mode),
            n.to_string(),
            interval_us.to_string(),
            ready.display().to_string(),
        ],
        "publish",
    );
    let cfg = Config {
        state_dir: dir.join("state"),
        cgroup: false,
        run_as: RunAs::Same,
        stop_grace: Duration::from_millis(200),
        ..Config::default()
    };
    let (mut sup, _) = Supervisor::new(cfg, vec![sub, publ]).expect("supervisor");
    sup.start_all();
    let end = Instant::now() + Duration::from_secs(120);
    let result = loop {
        sup.tick();
        if let Some(r) = wait_for(&out, Duration::from_millis(20)) {
            break r;
        }
        assert!(Instant::now() < end, "bench timed out: {:?}", sup.status());
    };
    sup.shutdown();
    result.trim().to_string()
}

/// "board: <model>" from the device tree, else a development-machine note.
/// qemu's virt machine also has a device tree; it is never a board.
fn machine() -> String {
    match fs::read_to_string("/proc/device-tree/model") {
        Ok(m) if !m.contains("dummy-virt") => {
            format!("board: {}", m.trim_end_matches('\0').trim())
        }
        Ok(_) => "qemu virt machine (emulated), not a board".into(),
        Err(_) => "development machine, not a board".into(),
    }
}

fn cpu_model() -> String {
    fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("model name") || l.starts_with("Model"))
                .and_then(|l| l.split(':').nth(1))
                .map(|v| v.trim().to_string())
        })
        .unwrap_or_else(|| "unknown".into())
}

/// Thresholds for `--quick` (x86 CI machines; generous to absorb noise).
const MAX_IDLE_RSS_KB: u64 = 5 * 1024;
const MAX_P99_US: f64 = 20_000.0;
const MAX_BOOT_MS_10: f64 = 2_000.0;

fn json_f64(json: &str, key: &str) -> f64 {
    let pat = format!("\"{key}\":");
    json.find(&pat)
        .map(|i| &json[i + pat.len()..])
        .and_then(|rest| {
            let end = rest.find([',', '}']).unwrap_or(rest.len());
            rest[..end].trim().parse().ok()
        })
        .unwrap_or(f64::NAN)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).cloned().unwrap_or_default();
    match arg(0).as_str() {
        "pub" => {
            return publisher(
                &arg(1),
                arg(2).parse().unwrap(),
                arg(3).parse().unwrap(),
                Path::new(&arg(4)),
            )
        }
        "sub" => return subscriber(&arg(1), arg(2).parse().unwrap(), Path::new(&arg(3))),
        _ => {}
    }
    let quick = args.iter().any(|a| a == "--quick");
    let out = args
        .iter()
        .position(|a| a == "--out")
        .and_then(|i| args.get(i + 1));
    let (lat_n, tput_n) = if quick {
        (2_000, 200_000)
    } else {
        (20_000, 2_000_000)
    };
    let counts: &[usize] = if quick { &[1, 10] } else { &[1, 10, 50] };
    let root = std::env::temp_dir().join(format!("edgeslot-bench-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let fp = footprint::run(&root.join("footprint"), counts).unwrap_or_else(|e| {
        eprintln!("edgeslot-bench: footprint: {e}");
        std::process::exit(1);
    });
    let lat = run_pair(&root, "lat", lat_n, 200);
    let tput = run_pair(&root, "tput", tput_n, 0);
    let _ = fs::remove_dir_all(&root);

    println!("{}", fp.table());
    println!(
        "bus 1 KB: p50 {} us, p99 {} us, max {} us; throughput {} MB/s (lost {})",
        json_f64(&lat, "p50_us"),
        json_f64(&lat, "p99_us"),
        json_f64(&lat, "max_us"),
        json_f64(&tput, "mb_per_s"),
        json_f64(&tput, "lost"),
    );
    let json = format!(
        "{{\"bench\":\"edgeslot\",\"machine\":{:?},\"arch\":\"{}\",\"cpu\":{:?},\"cpus\":{},\"kernel\":{:?},\"quick\":{quick},\"footprint\":{},\"bus\":{{\"record_bytes\":{RECORD},\"latency\":{lat},\"throughput\":{tput}}}}}",
        machine(),
        std::env::consts::ARCH,
        cpu_model(),
        std::thread::available_parallelism().map_or(0, |n| n.get()),
        fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default().trim(),
        fp.json(),
    );
    println!("{json}");
    if let Some(out) = out {
        fs::write(out, format!("{json}\n")).unwrap();
    }
    if quick {
        let mut failed = Vec::new();
        let idle = fp.rows[0].daemon_rss_kb;
        if idle > MAX_IDLE_RSS_KB {
            failed.push(format!("idle daemon RSS {idle} KB > {MAX_IDLE_RSS_KB} KB"));
        }
        let p99 = json_f64(&lat, "p99_us");
        if p99.is_nan() || p99 > MAX_P99_US {
            failed.push(format!("p99 {p99} us > {MAX_P99_US} us"));
        }
        if let Some(r) = fp.rows.iter().find(|r| r.plugins == 10) {
            if r.boot_ms > MAX_BOOT_MS_10 {
                failed.push(format!(
                    "boot with 10 plugins {} ms > {MAX_BOOT_MS_10} ms",
                    r.boot_ms
                ));
            }
        }
        if !failed.is_empty() {
            eprintln!("edgeslot-bench: regression: {}", failed.join("; "));
            std::process::exit(1);
        }
    }
}
