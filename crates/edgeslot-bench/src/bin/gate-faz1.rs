//! Phase 1 gate (faz-1/07): the Modbus -> MQTT chain under the real
//! edgeslotd daemon, checked end to end. A Rust binary, not a script, so the
//! same gate runs on x86 and inside the ARM VMs (scripts/vm_run.sh), where
//! there is neither python nor an MQTT broker.
//!
//! In this process: a Modbus TCP device (the simulator behind an on/off
//! switch, one register counting up) and the in-crate test MQTT broker.
//! Under edgeslotd: `meter` (modbus-reader) and `uplink` (mqtt-bridge).
//!
//! Checks: correct values in order; no loss across a broker outage; device
//! faults reported and recovered; killing the reader restarts only it;
//! daemon RSS <= 5 MB; shutdown leaves no plugin behind. Also reports
//! poll-to-broker latency.
//!
//! Usage: gate-faz1 [--bin-dir DIR] [--out FILE]   (DIR: edgeslotd,
//! modbus-reader, mqtt-bridge; default: this binary's folder)

use std::fs;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use modbus_reader::frame;
use modbus_reader::sim::Sim;
use mqtt_bridge::broker::Broker;

const POLL_MS: u64 = 100;
const COUNTER_REG: usize = 7;
const TOPIC: &str = "edgeslot/meter";

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// The simulator behind a switch: offline, it drops connections and
/// refuses new ones, like a meter that lost power.
struct Device {
    addr: String,
    sim: Arc<Mutex<Sim>>,
    online: Arc<AtomicBool>,
    conns: Arc<Mutex<Vec<TcpStream>>>,
}

impl Device {
    fn start() -> std::io::Result<Self> {
        let l = TcpListener::bind("127.0.0.1:0")?;
        let addr = l.local_addr()?.to_string();
        let sim = Arc::new(Mutex::new(Sim::new(1, 64)));
        let online = Arc::new(AtomicBool::new(true));
        let conns: Arc<Mutex<Vec<TcpStream>>> = Arc::default();
        let (s2, o2, c2) = (sim.clone(), online.clone(), conns.clone());
        std::thread::spawn(move || {
            for conn in l.incoming() {
                let Ok(mut s) = conn else { return };
                if !o2.load(Ordering::SeqCst) {
                    let _ = s.shutdown(Shutdown::Both);
                    continue;
                }
                if let Ok(c) = s.try_clone() {
                    c2.lock().unwrap().push(c);
                }
                let sim = s2.clone();
                std::thread::spawn(move || {
                    let mut mbap = [0u8; 7];
                    while s.read_exact(&mut mbap).is_ok() {
                        let len = u16::from_be_bytes([mbap[4], mbap[5]]) as usize;
                        let mut pdu = vec![0u8; len.saturating_sub(1)];
                        if s.read_exact(&mut pdu).is_err() {
                            return;
                        }
                        let tid = u16::from_be_bytes([mbap[0], mbap[1]]);
                        let answer = sim.lock().unwrap().respond(mbap[6], &pdu);
                        if let Some(a) = answer {
                            if s.write_all(&frame::tcp_frame(tid, mbap[6], &a)).is_err() {
                                return;
                            }
                        }
                    }
                });
            }
        });
        Ok(Self {
            addr,
            sim,
            online,
            conns,
        })
    }

    fn set_online(&self, on: bool) {
        self.online.store(on, Ordering::SeqCst);
        if !on {
            for c in self.conns.lock().unwrap().drain(..) {
                let _ = c.shutdown(Shutdown::Both);
            }
        }
    }

    fn bump(&self) {
        let mut s = self.sim.lock().unwrap();
        s.holding[COUNTER_REG] = s.holding[COUNTER_REG].wrapping_add(1);
    }
}

/// One JSON value record as the bridge publishes it.
#[derive(Debug, Clone, Copy)]
struct Rec {
    ts: u64,
    point: u32,
    status: u16,
    value: Option<f64>,
    arrived: u64,
}

fn field<'a>(json: &'a str, name: &str) -> Option<&'a str> {
    let at = json.find(&format!("\"{name}\":"))? + name.len() + 3;
    let rest = &json[at..];
    let end = rest.find([',', '}']).unwrap_or(rest.len());
    Some(&rest[..end])
}

fn parse(payload: &[u8], arrived: u64) -> Option<Rec> {
    let j = std::str::from_utf8(payload).ok()?;
    Some(Rec {
        ts: field(j, "ts")?.parse().ok()?,
        point: field(j, "point")?.parse().ok()?,
        status: field(j, "status")?.parse().ok()?,
        value: field(j, "value")?.parse().ok(),
        arrived,
    })
}

/// Collects broker messages with their arrival time (polled every ms).
struct Feed {
    broker: Broker,
    seen: usize,
    recs: Vec<Rec>,
}

impl Feed {
    fn poll(&mut self) {
        let all = self.broker.received();
        let now = unix_ms();
        for (topic, payload) in &all[self.seen..] {
            if topic == TOPIC {
                if let Some(r) = parse(payload, now) {
                    self.recs.push(r);
                }
            }
        }
        self.seen = all.len();
    }

    /// Runs `tick` every ms for `d`, polling the broker; bumps the counter
    /// register every poll period.
    fn run(&mut self, dev: &Device, d: Duration) {
        let end = Instant::now() + d;
        let mut next_bump = Instant::now();
        while Instant::now() < end {
            if Instant::now() >= next_bump {
                dev.bump();
                next_bump += Duration::from_millis(POLL_MS);
            }
            self.poll();
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn wait(&mut self, dev: &Device, limit: Duration, mut f: impl FnMut(&[Rec]) -> bool) -> bool {
        let end = Instant::now() + limit;
        while Instant::now() < end {
            self.run(dev, Duration::from_millis(20));
            if f(&self.recs) {
                return true;
            }
        }
        false
    }
}

fn children(pid: u32) -> Vec<(u32, String)> {
    let mut out = Vec::new();
    let Ok(dir) = fs::read_dir("/proc") else {
        return out;
    };
    for e in dir.flatten() {
        let Ok(p) = e.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        let Ok(stat) = fs::read_to_string(format!("/proc/{p}/stat")) else {
            continue;
        };
        let fields: Vec<&str> = stat
            .rsplit(')')
            .next()
            .unwrap_or("")
            .split_whitespace()
            .collect();
        if fields.get(1).and_then(|s| s.parse().ok()) != Some(pid) || fields.first() == Some(&"Z") {
            continue;
        }
        let cmd = fs::read(format!("/proc/{p}/cmdline")).unwrap_or_default();
        let exe = cmd.split(|b| *b == 0).next().unwrap_or(&[]);
        let name = Path::new(&*String::from_utf8_lossy(exe))
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        out.push((p, name));
    }
    out
}

fn pid_of(daemon: u32, exe: &str) -> Option<u32> {
    children(daemon)
        .into_iter()
        .find(|(_, n)| n == exe)
        .map(|(p, _)| p)
}

/// RSS in KB from smaps_rollup (a page-table walk, exact); /proc/<pid>/status
/// can under-report on older kernels, whose RSS counters are cached per
/// thread (seen as 4 KB for an active plugin on 5.10).
fn rss_kb(pid: u32) -> Option<u64> {
    let field = |file: &str, key: &str| -> Option<u64> {
        let s = fs::read_to_string(format!("/proc/{pid}/{file}")).ok()?;
        s.lines()
            .find(|l| l.starts_with(key))?
            .split_whitespace()
            .nth(1)?
            .parse()
            .ok()
    };
    field("smaps_rollup", "Rss:").or_else(|| field("status", "VmRSS:"))
}

fn machine() -> String {
    match fs::read_to_string("/proc/device-tree/model") {
        Ok(m) if !m.contains("dummy-virt") => format!("board: {}", m.trim_end_matches('\0').trim()),
        Ok(_) => "qemu virt machine (emulated), not a board".into(),
        Err(_) => "development machine, not a board".into(),
    }
}

fn pct(v: &mut [u64], p: f64) -> u64 {
    if v.is_empty() {
        return 0;
    }
    v.sort_unstable();
    v[((v.len() - 1) as f64 * p).round() as usize]
}

/// Largest gap between consecutive OK records of `point` with ts in [a, b].
fn max_gap(recs: &[Rec], point: u32, a: u64, b: u64) -> u64 {
    let mut ts: Vec<u64> = recs
        .iter()
        .filter(|r| r.point == point && r.status == 0 && r.ts >= a && r.ts <= b)
        .map(|r| r.ts)
        .collect();
    ts.sort_unstable();
    ts.dedup();
    ts.windows(2).map(|w| w[1] - w[0]).max().unwrap_or(u64::MAX)
}

struct Gate {
    checks: Vec<(String, bool, String)>,
}

impl Gate {
    fn check(&mut self, name: &str, ok: bool, detail: String) {
        eprintln!("{} {name}: {detail}", if ok { "PASS" } else { "FAIL" });
        self.checks.push((name.into(), ok, detail));
    }
}

fn write_plugins(dir: &Path, bins: &Path, dev: &str, broker: &str) {
    let reader = bins.join("modbus-reader");
    let bridge = bins.join("mqtt-bridge");
    let meter = format!(
        "name = \"meter\"\nversion = \"1\"\nexec = {reader:?}\nargs = [\"--tcp\", {dev:?}, \
         \"--unit\", \"1\", \"--poll-ms\", \"{POLL_MS}\", \"--topic\", \"meter/values\", \
         \"--point\", \"voltage:input:4:u16:0.1\", \"--point\", \"counter:holding:{COUNTER_REG}:u16\"]\n\
         [limits]\nmemory_mb = 16\n[needs]\nconnect = [{dev:?}]\n\
         [[publish]]\ntopic = \"meter/values\"\nrecord_size = 24\n\
         [[publish]]\ntopic = \"meter/values/stats\"\nrecord_size = 32\n"
    );
    let uplink = format!(
        "name = \"uplink\"\nversion = \"1\"\nexec = {bridge:?}\nargs = [\"--broker\", {broker:?}, \
         \"--map\", \"meter/values={TOPIC}\", \
         \"--json\", \"meter/values=ts:u64,point:u32,status:u16,code:u16,value:f64\"]\n\
         [limits]\nmemory_mb = 16\n[needs]\nconnect = [{broker:?}]\n\
         [[subscribe]]\ntopic = \"meter/values\"\nrecord_size = 24\n"
    );
    for (name, text) in [("meter", meter), ("uplink", uplink)] {
        let p = dir.join("plugins").join(name);
        fs::create_dir_all(&p).unwrap();
        fs::write(p.join("slot.toml"), text).unwrap();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt = |n: &str| {
        args.iter()
            .position(|a| a == n)
            .and_then(|i| args.get(i + 1).cloned())
    };
    let bins = opt("--bin-dir").map(PathBuf::from).unwrap_or_else(|| {
        std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf()
    });
    let work = std::env::temp_dir().join(format!("edgeslot-gate1-{}", std::process::id()));
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).unwrap();

    let dev = Device::start().unwrap();
    let broker = Broker::start().unwrap();
    write_plugins(&work, &bins, &dev.addr, broker.addr());
    let mut daemon: Child = Command::new(bins.join("edgeslotd"))
        .arg("run")
        .arg(work.join("plugins"))
        .arg("--state-dir")
        .arg(work.join("state"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("start edgeslotd");
    let dpid = daemon.id();
    let t_start = Instant::now();
    let mut feed = Feed {
        broker,
        seen: 0,
        recs: Vec::new(),
    };
    let mut g = Gate { checks: Vec::new() };

    // 1. Chain: correct values, in order.
    let first = feed.wait(&dev, Duration::from_secs(30), |r| !r.is_empty());
    let first_ms = t_start.elapsed().as_millis() as u64;
    feed.run(&dev, Duration::from_secs(3));
    let ok_volt = feed
        .recs
        .iter()
        .filter(|r| r.point == 0)
        .all(|r| r.status == 0 && r.value.is_some_and(|v| (v - 100.4).abs() < 1e-9));
    let counter: Vec<f64> = feed
        .recs
        .iter()
        .filter(|r| r.point == 1)
        .filter_map(|r| r.value)
        .collect();
    let ordered = counter.windows(2).all(|w| w[1] >= w[0]) && counter.len() >= 10;
    g.check(
        "chain_values_in_order",
        first && ok_volt && ordered,
        format!(
            "first record after {first_ms} ms; {} records; voltage 100.4 ok={ok_volt}; counter non-decreasing over {} reads",
            feed.recs.len(),
            counter.len()
        ),
    );

    // 2. Broker outage: nothing lost (QoS 1 + spool), order kept.
    let before = unix_ms();
    feed.broker.set_online(false);
    feed.run(&dev, Duration::from_secs(3));
    feed.broker.set_online(true);
    let after_outage = unix_ms();
    let caught_up = feed.wait(&dev, Duration::from_secs(30), |r| {
        r.iter().any(|x| x.ts > after_outage + 500)
    });
    let gap = max_gap(&feed.recs, 1, before, after_outage + 500);
    g.check(
        "broker_outage_no_loss",
        caught_up && gap <= 3 * POLL_MS,
        format!(
            "3 s outage; largest ts gap {gap} ms (poll {POLL_MS} ms); broker connects {}",
            feed.broker.connects()
        ),
    );

    // 3. Device fault: reported as non-OK records, then recovered.
    dev.set_online(false);
    let fault_at = unix_ms();
    let reported = feed.wait(&dev, Duration::from_secs(15), |r| {
        r.iter().any(|x| x.ts >= fault_at && x.status != 0)
    });
    dev.set_online(true);
    let back_at = unix_ms();
    let recovered = feed.wait(&dev, Duration::from_secs(20), |r| {
        r.iter().any(|x| x.ts >= back_at && x.status == 0)
    });
    let recover_ms = unix_ms() - back_at;
    g.check(
        "device_fault_reported_and_recovered",
        reported && recovered,
        format!("fault reported={reported}; OK again {recover_ms} ms after the device came back"),
    );

    // 4. Crash isolation: kill the reader; only it restarts, data resumes.
    let meter = pid_of(dpid, "modbus-reader");
    let uplink = pid_of(dpid, "mqtt-bridge");
    if let Some(p) = meter {
        let _ = rustix::process::kill_process(
            rustix::process::Pid::from_raw(p as i32).unwrap(),
            rustix::process::Signal::KILL,
        );
    }
    let killed_at = unix_ms();
    let resumed = feed.wait(&dev, Duration::from_secs(20), |r| {
        r.iter().any(|x| x.ts > killed_at && x.status == 0)
    });
    let meter2 = pid_of(dpid, "modbus-reader");
    let uplink2 = pid_of(dpid, "mqtt-bridge");
    g.check(
        "reader_crash_restarts_only_reader",
        meter.is_some() && resumed && meter2.is_some() && meter2 != meter && uplink2 == uplink,
        format!(
            "meter {meter:?} -> {meter2:?}; uplink {uplink:?} -> {uplink2:?}; data resumed {} ms after the kill",
            unix_ms() - killed_at
        ),
    );

    // 5. Memory, steady state.
    feed.run(&dev, Duration::from_secs(2));
    let d_rss = rss_kb(dpid).unwrap_or(0);
    let m_rss = meter2.and_then(rss_kb).unwrap_or(0);
    let u_rss = uplink2.and_then(rss_kb).unwrap_or(0);
    g.check(
        "daemon_rss_at_most_5mb",
        d_rss > 0 && d_rss <= 5120,
        format!("edgeslotd {d_rss} KB; meter {m_rss} KB; uplink {u_rss} KB (RSS)"),
    );

    // Latency: reader timestamp -> broker arrival, OK records outside the
    // disturbances above.
    let mut lat: Vec<u64> = feed
        .recs
        .iter()
        .filter(|r| r.status == 0 && (r.ts < before || r.ts > killed_at + 2000))
        .map(|r| r.arrived.saturating_sub(r.ts))
        .collect();
    let (p50, p99, max) = (pct(&mut lat, 0.5), pct(&mut lat, 0.99), pct(&mut lat, 1.0));

    // 6. Shutdown: no plugin left.
    let _ = rustix::process::kill_process(
        rustix::process::Pid::from_raw(dpid as i32).unwrap(),
        rustix::process::Signal::TERM,
    );
    let end = Instant::now() + Duration::from_secs(10);
    let mut exited = false;
    while Instant::now() < end {
        if let Ok(Some(_)) = daemon.try_wait() {
            exited = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    if !exited {
        let _ = daemon.kill();
        let _ = daemon.wait();
    }
    std::thread::sleep(Duration::from_millis(200));
    let left: Vec<u32> = [meter2, uplink2]
        .into_iter()
        .flatten()
        .filter(|p| Path::new(&format!("/proc/{p}")).exists() && rss_kb(*p).is_some())
        .collect();
    g.check(
        "shutdown_leaves_no_plugin",
        exited && left.is_empty(),
        format!("daemon exited={exited}; left over {left:?}"),
    );

    let features = Command::new(bins.join("edgeslotd"))
        .arg("features")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let features = if features.starts_with('{') {
        features
    } else {
        "null".into()
    };
    let passed = g.checks.iter().all(|c| c.1);
    let checks: Vec<String> = g
        .checks
        .iter()
        .map(|(n, ok, d)| {
            format!(
                "{{\"name\":{n:?},\"ok\":{ok},\"detail\":{:?}}}",
                d.replace('"', "'")
            )
        })
        .collect();
    let kernel = fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    let json = format!(
        "{{\"bench\":\"gate-faz1\",\"machine\":{:?},\"arch\":{:?},\"kernel\":{:?},\"passed\":{passed},\
         \"checks\":[{}],\"latency_ms\":{{\"p50\":{p50},\"p99\":{p99},\"max\":{max},\"n\":{}}},\
         \"rss_kb\":{{\"edgeslotd\":{d_rss},\"meter\":{m_rss},\"uplink\":{u_rss}}},\
         \"first_record_ms\":{first_ms},\"features\":{features}}}",
        machine(),
        std::env::consts::ARCH,
        kernel.trim(),
        checks.join(","),
        lat.len()
    );
    println!("{json}");
    if let Some(out) = opt("--out") {
        fs::write(out, format!("{json}\n")).unwrap();
    }
    let _ = fs::remove_dir_all(&work);
    std::process::exit(if passed { 0 } else { 1 });
}
