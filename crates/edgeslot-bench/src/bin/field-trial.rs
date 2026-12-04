//! Virtual field trial (faz-3/04): the Modbus -> MQTT chain under the real
//! edgeslotd for hours, with random faults and updates, the way a gateway
//! in the field would see them. A Rust binary so it runs inside the ARM VMs
//! (scripts/vm_run.sh --trial), where there is neither python nor a broker.
//!
//! In this process: a Modbus TCP device whose counter register goes up
//! every 100 ms, and the test MQTT broker. Installed as signed slots under
//! the daemon: `meter` (modbus-reader) and `uplink` (mqtt-bridge); the
//! runtime itself is a slot too (`--runtime-root`), restarted by this
//! process when it exits, like systemd would.
//!
//! Every `--every` seconds one random event: kill meter or uplink, broker
//! outage, device outage, plugin update (good, or one that crashes and must
//! roll back), runtime update (good, broken: refused, or dying during its
//! trial: rolled back). Every `--sample` seconds: daemon RSS, fds, threads,
//! plugins, free memory. At the end: did every event end as expected, did
//! RSS or fds grow, and was every gap in the data inside an event that
//! may lose data (broker outages and refused runtimes may not).
//!
//! Usage: field-trial [--seconds N] [--every S] [--sample S] [--seed N]
//!                    [--bin-dir DIR] [--out FILE]
//! DIR holds edgeslotd, modbus-reader, mqtt-bridge (default: this folder).
//! Events go to stderr as they happen (prefixed "@@ "), the JSON to stdout.

use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use edgeslot_bench::rig::{machine, pid_of, rss_kb, unix_ms, Device, COUNTER_REG};
use edgeslotd::install::{self, CURRENT};
use edgeslotd::package;
use edgeslotd::sign::{self, Signer, Trust};
use mqtt_bridge::broker::Broker;

const POLL_MS: u64 = 100;
const TOPIC: &str = "edgeslot/meter";
/// A gap longer than this between two OK counter records (10 polls) counts
/// as a gap and must lie inside a lossy event.
const GAP_MS: u64 = 1000;
/// Data may resume this long after a lossy event ended and still count as
/// explained (the plugin's own reconnect and poll).
const AFTER_MS: u64 = 5000;
const LOG_MAX: u64 = 1 << 20;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    KillMeter,
    KillUplink,
    BrokerOutage,
    DeviceOutage,
    MeterUpdate,
    MeterBadUpdate,
    UplinkUpdate,
    RuntimeUpdate,
    RuntimeBroken,
    RuntimeDying,
}

const KINDS: [Kind; 10] = [
    Kind::KillMeter,
    Kind::KillUplink,
    Kind::BrokerOutage,
    Kind::DeviceOutage,
    Kind::MeterUpdate,
    Kind::MeterBadUpdate,
    Kind::UplinkUpdate,
    Kind::RuntimeUpdate,
    Kind::RuntimeBroken,
    Kind::RuntimeDying,
];

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::KillMeter => "kill_meter",
            Kind::KillUplink => "kill_uplink",
            Kind::BrokerOutage => "broker_outage",
            Kind::DeviceOutage => "device_outage",
            Kind::MeterUpdate => "meter_update",
            Kind::MeterBadUpdate => "meter_bad_update",
            Kind::UplinkUpdate => "uplink_update",
            Kind::RuntimeUpdate => "runtime_update",
            Kind::RuntimeBroken => "runtime_broken",
            Kind::RuntimeDying => "runtime_dying",
        }
    }

    /// May this event lose data? A broker outage must not (the bridge
    /// spools), nor a runtime build that is refused before it runs.
    fn lossy(self) -> bool {
        !matches!(self, Kind::BrokerOutage | Kind::RuntimeBroken)
    }
}

struct Event {
    kind: Kind,
    start: u64,
    end: u64,
    ok: bool,
    detail: String,
}

struct Sample {
    t: u64,
    rss: u64,
    fds: u64,
    threads: u64,
    plugins: usize,
    mem_avail: u64,
}

/// xorshift64*: enough randomness for picking events, no dependency.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
}

fn field<'a>(json: &'a str, name: &str) -> Option<&'a str> {
    let at = json.find(&format!("\"{name}\":"))? + name.len() + 3;
    let rest = &json[at..];
    let end = rest.find([',', '}']).unwrap_or(rest.len());
    Some(&rest[..end])
}

fn proc_count(pid: u32, what: &str) -> u64 {
    match what {
        "fds" => fs::read_dir(format!("/proc/{pid}/fd")).map_or(0, |d| d.count() as u64),
        key => fs::read_to_string(format!("/proc/{pid}/status"))
            .ok()
            .and_then(|s| {
                s.lines()
                    .find(|l| l.starts_with(key))?
                    .split_whitespace()
                    .nth(1)?
                    .parse()
                    .ok()
            })
            .unwrap_or(0),
    }
}

fn mem_available_kb() -> u64 {
    fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("MemAvailable:"))?
                .split_whitespace()
                .nth(1)?
                .parse()
                .ok()
        })
        .unwrap_or(0)
}

fn median(mut v: Vec<u64>) -> u64 {
    v.sort_unstable();
    v.get(v.len() / 2).copied().unwrap_or(0)
}

/// The daemon, restarted when it exits (systemd's Restart=always). Its log
/// is read incrementally and truncated when large (opened O_APPEND, so the
/// daemon keeps writing at the new end).
struct Daemon {
    child: Child,
    cmd: Vec<String>,
    log: PathBuf,
    pos: u64,
    restarts: u32,
}

impl Daemon {
    fn spawn(cmd: &[String], log: &Path) -> Child {
        let f = || {
            fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(log)
                .unwrap()
        };
        Command::new(&cmd[0])
            .args(&cmd[1..])
            .stdout(f())
            .stderr(f())
            .spawn()
            .unwrap()
    }

    fn keep_running(&mut self) {
        if matches!(self.child.try_wait(), Ok(Some(_))) {
            std::thread::sleep(Duration::from_millis(500));
            self.child = Self::spawn(&self.cmd, &self.log);
            self.restarts += 1;
        }
    }

    fn new_lines(&mut self) -> Vec<String> {
        let Ok(mut f) = fs::File::open(&self.log) else {
            return Vec::new();
        };
        let len = f.metadata().map_or(0, |m| m.len());
        if len < self.pos {
            self.pos = 0;
        }
        let mut buf = String::new();
        let _ = f.seek(SeekFrom::Start(self.pos));
        let _ = f.read_to_string(&mut buf);
        // Only whole lines; the rest is read next time.
        let upto = buf.rfind('\n').map_or(0, |i| i + 1);
        self.pos += upto as u64;
        let lines = buf[..upto].lines().map(str::to_string).collect();
        if self.pos > LOG_MAX {
            let _ = fs::OpenOptions::new()
                .write(true)
                .open(&self.log)
                .and_then(|f| f.set_len(0));
            self.pos = 0;
        }
        lines
    }

    fn stop(mut self) -> bool {
        let pid = rustix::process::Pid::from_raw(self.child.id() as i32).unwrap();
        let _ = rustix::process::kill_process(pid, rustix::process::Signal::TERM);
        let end = Instant::now() + Duration::from_secs(20);
        while Instant::now() < end {
            if let Ok(Some(s)) = self.child.try_wait() {
                return s.success();
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        false
    }
}

struct Trial {
    work: PathBuf,
    bins: PathBuf,
    signer: Signer,
    trust: Trust,
    dev: Device,
    broker: Broker,
    daemon: Daemon,
    /// Timestamps of OK counter records (deduplicated at the end).
    ts: Vec<u64>,
    /// Daemon log lines since the current event started.
    recent: Vec<String>,
    log_tail: Vec<String>,
    rollbacks: u32,
    samples: Vec<Sample>,
    sample_every: Duration,
    next_sample: Instant,
    next_bump: Instant,
    started: Instant,
    versions: [u32; 3], // meter, uplink, runtime
}

impl Trial {
    fn slots(&self) -> PathBuf {
        self.work.join("slots")
    }

    fn runtime_root(&self) -> PathBuf {
        self.work.join("runtime")
    }

    fn meter_toml(&self, version: u32, exec: &str) -> String {
        let dev = &self.dev.addr;
        format!(
            "name = \"meter\"\nversion = \"{version}\"\nexec = \"{exec}\"\nargs = [\"--tcp\", {dev:?}, \
             \"--unit\", \"1\", \"--poll-ms\", \"{POLL_MS}\", \"--topic\", \"meter/values\", \
             \"--point\", \"voltage:input:4:u16:0.1\", \"--point\", \"counter:holding:{COUNTER_REG}:u16\"]\n\
             [limits]\nmemory_mb = 16\n[needs]\nconnect = [{dev:?}]\n\
             [[publish]]\ntopic = \"meter/values\"\nrecord_size = 24\n\
             [[publish]]\ntopic = \"meter/values/stats\"\nrecord_size = 32\n\
             [health]\nready_seconds = 20\nstable_seconds = 20\n"
        )
    }

    fn uplink_toml(&self, version: u32) -> String {
        let broker = self.broker.addr();
        format!(
            "name = \"uplink\"\nversion = \"{version}\"\nexec = \"mqtt-bridge\"\nargs = [\"--broker\", {broker:?}, \
             \"--map\", \"meter/values={TOPIC}\", \
             \"--json\", \"meter/values=ts:u64,point:u32,status:u16,code:u16,value:f64\"]\n\
             [limits]\nmemory_mb = 16\n[needs]\nconnect = [{broker:?}]\n\
             [[subscribe]]\ntopic = \"meter/values\"\nrecord_size = 24\n\
             [health]\nready_seconds = 20\nstable_seconds = 20\n"
        )
    }

    /// Packs `files` (name, content, executable) plus `bins` and installs it.
    fn install(
        &self,
        root: &Path,
        name: &str,
        version: u32,
        files: &[(&str, String)],
        bins: &[&str],
    ) -> Result<(), String> {
        let src = self.work.join(format!("src-{name}-{version}"));
        let _ = fs::remove_dir_all(&src);
        fs::create_dir_all(&src).map_err(|e| e.to_string())?;
        for (f, text) in files {
            fs::write(src.join(f), text).map_err(|e| e.to_string())?;
        }
        let bins: Vec<PathBuf> = bins.iter().map(|b| self.bins.join(b)).collect();
        let out = self.work.join(format!("{name}-{version}.slot"));
        package::pack(&src, &bins, &out, Some(&self.signer))?;
        let r = install::install(&out, root, &self.trust).map(|_| ());
        let _ = fs::remove_dir_all(&src);
        let _ = fs::remove_file(&out);
        r
    }

    fn runtime_files(&self, version: u32, body: &str, stable: u32) -> Vec<(&'static str, String)> {
        vec![
            (
                "slot.toml",
                format!("name = \"edgeslotd\"\nversion = \"{version}\"\nexec = \"edgeslotd\"\n[health]\nstable_seconds = {stable}\n"),
            ),
            (
                "edgeslotd",
                format!(
                    "#!/bin/sh\nunset EDGESLOT_TEST_ABORT_AFTER_MS\n{body}\nexec \"{}\" \"$@\"\n",
                    self.bins.join("edgeslotd").display()
                ),
            ),
        ]
    }

    /// Runs everything for `d`: device counter, broker feed, daemon log,
    /// restarts and samples.
    fn pump(&mut self, d: Duration) {
        let end = Instant::now() + d;
        loop {
            let now = Instant::now();
            while now >= self.next_bump {
                self.dev.bump();
                self.next_bump += Duration::from_millis(POLL_MS);
            }
            for (topic, payload) in self.broker.take() {
                let Ok(j) = std::str::from_utf8(&payload) else {
                    continue;
                };
                if topic == TOPIC
                    && field(j, "point") == Some("1")
                    && field(j, "status") == Some("0")
                {
                    if let Some(ts) = field(j, "ts").and_then(|t| t.parse().ok()) {
                        self.ts.push(ts);
                    }
                }
            }
            self.daemon.keep_running();
            for l in self.daemon.new_lines() {
                if l.contains("rolled back to") || l.contains("rolling back to") {
                    self.rollbacks += 1;
                }
                self.log_tail.push(l.clone());
                if self.log_tail.len() > 40 {
                    self.log_tail.remove(0);
                }
                self.recent.push(l);
            }
            if now >= self.next_sample {
                self.sample();
                self.next_sample += self.sample_every;
            }
            if now >= end {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn sample(&mut self) {
        let pid = self.daemon.child.id();
        let plugins = ["modbus-reader", "mqtt-bridge"]
            .iter()
            .filter(|n| pid_of(pid, n).is_some())
            .count();
        self.samples.push(Sample {
            t: self.started.elapsed().as_secs(),
            rss: rss_kb(pid).unwrap_or(0),
            fds: proc_count(pid, "fds"),
            threads: proc_count(pid, "Threads:"),
            plugins,
            mem_avail: mem_available_kb(),
        });
    }

    fn wait_line(&mut self, needle: &str, secs: u64) -> bool {
        let end = Instant::now() + Duration::from_secs(secs);
        while Instant::now() < end {
            if self.recent.iter().any(|l| l.contains(needle)) {
                return true;
            }
            self.pump(Duration::from_millis(100));
        }
        false
    }

    fn wait_plugin(&mut self, exe: &str, not: Option<u32>, secs: u64) -> Option<u32> {
        let end = Instant::now() + Duration::from_secs(secs);
        while Instant::now() < end {
            let p = pid_of(self.daemon.child.id(), exe);
            if p.is_some() && p != not {
                return p;
            }
            self.pump(Duration::from_millis(50));
        }
        None
    }

    /// Waits for an OK record stamped after `after` (data flows again).
    fn wait_data(&mut self, after: u64, secs: u64) -> bool {
        let end = Instant::now() + Duration::from_secs(secs);
        while Instant::now() < end {
            if self.ts.iter().rev().take(50).any(|&t| t > after) {
                return true;
            }
            self.pump(Duration::from_millis(100));
        }
        false
    }

    fn current(&self, root: &Path, name: &str) -> String {
        fs::read_link(root.join(name).join(CURRENT))
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    fn kill(&mut self, exe: &str) -> (bool, String) {
        let Some(pid) = self.wait_plugin(exe, None, 30) else {
            return (false, format!("{exe} not running"));
        };
        let at = unix_ms();
        let _ = rustix::process::kill_process(
            rustix::process::Pid::from_raw(pid as i32).unwrap(),
            rustix::process::Signal::KILL,
        );
        let new = self.wait_plugin(exe, Some(pid), 60);
        let data = self.wait_data(at, 60);
        (
            new.is_some() && data,
            format!("pid {pid} -> {new:?}, data again={data}"),
        )
    }

    fn outage(&mut self, broker: bool) -> (bool, String) {
        let secs = 20;
        if broker {
            self.broker.set_online(false);
        } else {
            self.dev.set_online(false);
        }
        self.pump(Duration::from_secs(secs));
        if broker {
            self.broker.set_online(true);
        } else {
            self.dev.set_online(true);
        }
        let back = unix_ms();
        let data = self.wait_data(back, 60);
        (data, format!("{secs} s, data again={data}"))
    }

    fn run(&mut self, kind: Kind) -> (bool, String) {
        let slots = self.slots();
        let rt = self.runtime_root();
        match kind {
            Kind::KillMeter => self.kill("modbus-reader"),
            Kind::KillUplink => self.kill("mqtt-bridge"),
            Kind::BrokerOutage => self.outage(true),
            Kind::DeviceOutage => self.outage(false),
            Kind::MeterUpdate | Kind::MeterBadUpdate | Kind::UplinkUpdate => {
                let (i, name) = if kind == Kind::UplinkUpdate {
                    (1, "uplink")
                } else {
                    (0, "meter")
                };
                let before = self.current(&slots, name);
                self.versions[i] += 1;
                let v = self.versions[i];
                let (files, bins): (Vec<(&str, String)>, Vec<&str>) = match kind {
                    Kind::MeterUpdate => (
                        vec![("slot.toml", self.meter_toml(v, "modbus-reader"))],
                        vec!["modbus-reader"],
                    ),
                    Kind::MeterBadUpdate => (
                        vec![
                            ("slot.toml", self.meter_toml(v, "meter.sh")),
                            ("meter.sh", "#!/bin/sh\necho broken build\nexit 3\n".into()),
                        ],
                        vec![],
                    ),
                    _ => (
                        vec![("slot.toml", self.uplink_toml(v))],
                        vec!["mqtt-bridge"],
                    ),
                };
                if let Err(e) = self.install(&slots, name, v, &files, &bins) {
                    return (false, format!("install {v}: {e}"));
                }
                let at = unix_ms();
                if kind == Kind::MeterBadUpdate {
                    let back = self.wait_line(&format!("{name}: {v} crashed"), 120);
                    let cur = self.current(&slots, name);
                    let data = self.wait_data(at, 60);
                    (
                        back && cur == before && data,
                        format!("{v} rolled back={back} current {cur}, data again={data}"),
                    )
                } else {
                    let kept = self.wait_line(&format!("{name}: {v} healthy, kept"), 120);
                    let data = self.wait_data(at, 60);
                    (kept && data, format!("{v} kept={kept}, data again={data}"))
                }
            }
            Kind::RuntimeUpdate | Kind::RuntimeBroken | Kind::RuntimeDying => {
                let before = self.current(&rt, "edgeslotd");
                self.versions[2] += 1;
                let v = self.versions[2];
                let files = match kind {
                    Kind::RuntimeUpdate => self.runtime_files(v, "", 10),
                    Kind::RuntimeBroken => self.runtime_files(v, "echo broken; exit 1", 10),
                    _ => self.runtime_files(v, "export EDGESLOT_TEST_ABORT_AFTER_MS=3000", 30),
                };
                if let Err(e) = self.install(&rt, "edgeslotd", v, &files, &[]) {
                    return (false, format!("install {v}: {e}"));
                }
                let at = unix_ms();
                let (ok, what) = match kind {
                    Kind::RuntimeUpdate => (
                        self.wait_line(&format!("runtime {v}: healthy, kept"), 120),
                        "kept",
                    ),
                    Kind::RuntimeBroken => (
                        self.wait_line(&format!("runtime {v}: not applied"), 60),
                        "refused",
                    ),
                    _ => (
                        self.wait_line(&format!("rolling back to {before}"), 120),
                        "rolled back",
                    ),
                };
                let cur = self.current(&rt, "edgeslotd");
                let want = if kind == Kind::RuntimeUpdate {
                    v.to_string()
                } else {
                    before.clone()
                };
                let data = self.wait_data(at, 90);
                (
                    ok && cur == want && data,
                    format!("{v} {what}={ok} current {cur}, data again={data}"),
                )
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt = |n: &str| {
        args.iter()
            .position(|a| a == n)
            .and_then(|i| args.get(i + 1).cloned())
    };
    let num = |n: &str, d: u64| opt(n).and_then(|s| s.parse().ok()).unwrap_or(d);
    let seconds = num("--seconds", 6 * 3600);
    let every = num("--every", 240);
    let sample_every = num("--sample", 60);
    let seed = num("--seed", unix_ms()) | 1;
    let me = std::env::current_exe().unwrap();
    let bins = opt("--bin-dir")
        .map(PathBuf::from)
        .unwrap_or_else(|| me.parent().unwrap().to_path_buf());
    let work = std::env::temp_dir().join(format!("edgeslot-trial-{}", std::process::id()));
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(work.join("trusted")).unwrap();
    // Plugins run as nobody when root runs the daemon.
    let _ = Command::new("chmod").arg("755").arg(&work).status();
    let (key, _) = sign::keygen(&work.join("trusted/trial"), "field trial").unwrap();
    let signer = Signer::load(&key).unwrap();
    let trust = Trust::from_dir(&work.join("trusted")).unwrap();
    let dev = Device::start().unwrap();
    let broker = Broker::start().unwrap();

    let runtime = work.join("runtime");
    let cmd = vec![
        runtime
            .join("edgeslotd")
            .join(CURRENT)
            .join("edgeslotd")
            .to_string_lossy()
            .into_owned(),
        "run".into(),
        work.join("slots").to_string_lossy().into_owned(),
        "--state-dir".into(),
        work.join("state").to_string_lossy().into_owned(),
        "--runtime-root".into(),
        runtime.to_string_lossy().into_owned(),
    ];
    let log = work.join("daemon.log");
    let mut t = Trial {
        work: work.clone(),
        bins,
        signer,
        trust,
        dev,
        broker,
        // Placeholder child, replaced below once everything is installed.
        daemon: Daemon {
            child: Command::new("true").spawn().unwrap(),
            cmd,
            log: log.clone(),
            pos: 0,
            restarts: 0,
        },
        ts: Vec::new(),
        recent: Vec::new(),
        log_tail: Vec::new(),
        rollbacks: 0,
        samples: Vec::new(),
        sample_every: Duration::from_secs(sample_every),
        next_sample: Instant::now(),
        next_bump: Instant::now(),
        started: Instant::now(),
        versions: [1, 1, 1],
    };
    let slots = t.slots();
    let files = vec![("slot.toml", t.meter_toml(1, "modbus-reader"))];
    t.install(&slots, "meter", 1, &files, &["modbus-reader"])
        .unwrap();
    let files = vec![("slot.toml", t.uplink_toml(1))];
    t.install(&slots, "uplink", 1, &files, &["mqtt-bridge"])
        .unwrap();
    let files = t.runtime_files(1, "", 10);
    t.install(&runtime, "edgeslotd", 1, &files, &[]).unwrap();
    let _ = t.daemon.child.wait();
    t.daemon.child = Daemon::spawn(&t.daemon.cmd, &log);
    let start_ms = unix_ms();
    t.started = Instant::now();
    t.next_sample = Instant::now();
    eprintln!(
        "@@ trial start: {seconds} s, an event every {every} s, seed {seed}, {}",
        machine()
    );
    let up = t.wait_data(start_ms, 120);
    eprintln!("@@ chain up={up}");

    let mut rng = Rng(seed);
    let mut events: Vec<Event> = Vec::new();
    let mut next_hour = 3600;
    while t.started.elapsed().as_secs() < seconds {
        t.pump(Duration::from_secs(every));
        if t.started.elapsed().as_secs() >= seconds {
            break;
        }
        let kind = KINDS[(rng.next() % KINDS.len() as u64) as usize];
        t.recent.clear();
        let start = unix_ms();
        let (ok, detail) = t.run(kind);
        let end = unix_ms();
        eprintln!(
            "@@ ev {:>6} s {} {} {} ms: {detail}",
            t.started.elapsed().as_secs(),
            kind.name(),
            if ok { "ok" } else { "FAIL" },
            end - start
        );
        if !ok {
            for l in &t.log_tail {
                eprintln!("@@   log: {l}");
            }
        }
        events.push(Event {
            kind,
            start,
            end,
            ok,
            detail,
        });
        if t.started.elapsed().as_secs() >= next_hour {
            next_hour += 3600;
            if let Some(s) = t.samples.last() {
                eprintln!(
                    "@@ hour {}: rss {} KB, fds {}, threads {}, plugins {}, mem avail {} KB, records {}",
                    s.t / 3600, s.rss, s.fds, s.threads, s.plugins, s.mem_avail, t.ts.len()
                );
            }
        }
    }
    t.pump(Duration::from_secs(10));
    let end_ms = unix_ms();
    let pid = t.daemon.child.id();
    let leftover_before = ["modbus-reader", "mqtt-bridge"]
        .iter()
        .filter(|n| pid_of(pid, n).is_some())
        .count();
    let restarts = t.daemon.restarts;
    let clean = t.daemon.stop();

    // Data: gaps between OK counter records, each inside a lossy event?
    let mut ts = std::mem::take(&mut t.ts);
    ts.sort_unstable();
    ts.dedup();
    let mut explained = 0;
    let mut unexplained = Vec::new();
    let mut lost_ms = 0;
    // Polls missing anywhere (a gap of more than 1.5 polls), for the record.
    let mut missing = 0;
    for w in ts.windows(2) {
        let (a, b) = (w[0], w[1]);
        if (b - a) * 2 > POLL_MS * 3 {
            missing += ((b - a) + POLL_MS / 2) / POLL_MS - 1;
        }
        if b - a <= GAP_MS {
            continue;
        }
        lost_ms += b - a;
        let ev = events
            .iter()
            .find(|e| e.kind.lossy() && a <= e.end + AFTER_MS && b + 1000 >= e.start);
        match ev {
            Some(_) => explained += 1,
            None => {
                let near: Vec<&str> = events
                    .iter()
                    .filter(|e| a <= e.end + 60_000 && b + 60_000 >= e.start)
                    .map(|e| e.kind.name())
                    .collect();
                unexplained.push(format!(
                    "{} ms at +{} s (near: {near:?})",
                    b - a,
                    (a - start_ms) / 1000
                ));
            }
        }
    }
    let span = ts.last().zip(ts.first()).map_or(0, |(l, f)| l - f);
    let coverage = if span > 0 {
        100.0 * (span - lost_ms) as f64 / span as f64
    } else {
        0.0
    };

    // Leaks: median of the first and last fifth of the samples (the first
    // ten minutes are warm-up).
    let steady: Vec<&Sample> = t
        .samples
        .iter()
        .filter(|s| s.t >= 600.min(seconds / 4))
        .collect();
    let fifth = (steady.len() / 5).max(1);
    let head = &steady[..fifth.min(steady.len())];
    let tail = &steady[steady.len().saturating_sub(fifth)..];
    let med = |v: &[&Sample], f: fn(&Sample) -> u64| median(v.iter().map(|s| f(s)).collect());
    let rss = (med(head, |s| s.rss), med(tail, |s| s.rss));
    let fds = (med(head, |s| s.fds), med(tail, |s| s.fds));
    let rss_max = t.samples.iter().map(|s| s.rss).max().unwrap_or(0);
    let no_leak = rss.1 <= rss.0 + 256 && fds.1 <= fds.0 + 2;

    let mut kinds = Vec::new();
    for k in KINDS {
        let n = events.iter().filter(|e| e.kind == k).count();
        let ok = events.iter().filter(|e| e.kind == k && e.ok).count();
        kinds.push(format!("\"{}\":{{\"n\":{n},\"ok\":{ok}}}", k.name()));
    }
    let failed: Vec<String> = events
        .iter()
        .filter(|e| !e.ok)
        .map(|e| {
            format!(
                "{:?}",
                format!(
                    "{} at +{} s: {}",
                    e.kind.name(),
                    (e.start - start_ms) / 1000,
                    e.detail
                )
            )
        })
        .collect();
    let all_ok = events.iter().all(|e| e.ok);
    let passed = up && all_ok && unexplained.is_empty() && no_leak && clean && leftover_before == 2;
    let samples: Vec<String> = t
        .samples
        .iter()
        .map(|s| {
            format!(
                "[{},{},{},{},{},{}]",
                s.t, s.rss, s.fds, s.threads, s.plugins, s.mem_avail
            )
        })
        .collect();
    let unexplained_json: Vec<String> = unexplained.iter().map(|u| format!("{u:?}")).collect();
    let json = format!(
        "{{\"bench\":\"field-trial\",\"machine\":{:?},\"arch\":{:?},\"kernel\":{:?},\"passed\":{passed},\
         \"seconds\":{},\"seed\":{seed},\"event_every_s\":{every},\"events\":{},\"events_ok\":{all_ok},\
         \"by_kind\":{{{}}},\"failed\":[{}],\"rollbacks_logged\":{},\"daemon_restarts\":{restarts},\
         \"records\":{},\"missing_polls_est\":{missing},\"coverage_pct\":{coverage:.3},\"gaps_explained\":{explained},\"gaps_unexplained\":[{}],\
         \"daemon_rss_kb\":{{\"first\":{},\"last\":{},\"max\":{rss_max}}},\"daemon_fds\":{{\"first\":{},\"last\":{}}},\
         \"no_leak\":{no_leak},\"clean_shutdown\":{clean},\
         \"samples_cols\":[\"t_s\",\"rss_kb\",\"fds\",\"threads\",\"plugins\",\"mem_avail_kb\"],\"samples\":[{}]}}",
        machine(),
        std::env::consts::ARCH,
        fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default().trim(),
        (end_ms - start_ms) / 1000,
        events.len(),
        kinds.join(","),
        failed.join(","),
        t.rollbacks,
        ts.len(),
        unexplained_json.join(","),
        rss.0,
        rss.1,
        fds.0,
        fds.1,
        samples.join(","),
    );
    eprintln!(
        "@@ trial end: passed={passed}: {} events (all ok={all_ok}), {} gaps explained, {} unexplained, coverage {coverage:.2} %, rss {} -> {} KB, fds {} -> {}",
        events.len(),
        explained,
        unexplained.len(),
        rss.0,
        rss.1,
        fds.0,
        fds.1
    );
    println!("{json}");
    if let Some(out) = opt("--out") {
        fs::write(out, format!("{json}\n")).unwrap();
    }
    let _ = fs::remove_dir_all(&work);
    std::process::exit(if passed { 0 } else { 1 });
}
