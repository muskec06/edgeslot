//! The reader running as a real plugin under the supervisor, against the
//! built-in simulator: RTU over a fake (pty) serial port and TCP on loopback.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use edgeslotd::devices::FakeDevices;
use edgeslotd::manifest::{self, Loaded};
use edgeslotd::supervisor::{Config, RunAs, Supervisor};
use modbus_reader::record::{self, Stats, Value};
use modbus_reader::sim::Sim;

const READER: &str = env!("CARGO_BIN_EXE_modbus-reader");

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("edgeslot-modbus-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn plugin(dir: &Path, args: &[&str], needs: &str) -> Loaded {
    let pdir = dir.join("plugins").join("meter");
    fs::create_dir_all(&pdir).unwrap();
    let args: Vec<String> = args.iter().map(|a| format!("{a:?}")).collect();
    let text = format!(
        "name = \"meter\"\nversion = \"1\"\nexec = {READER:?}\nargs = [{}]\n\
         publish = [{{ topic = \"meter/values\", record_size = 24 }}, \
         {{ topic = \"meter/values/stats\", record_size = 32 }}]\n{needs}",
        args.join(", ")
    );
    let file = pdir.join("slot.toml");
    fs::write(&file, &text).unwrap();
    Loaded {
        manifest: manifest::parse(&file, &text).unwrap(),
        file,
    }
}

fn start(dir: &Path, p: Loaded, fake: FakeDevices) -> Supervisor {
    let cfg = Config {
        state_dir: dir.join("state"),
        stop_grace: Duration::from_millis(200),
        cgroup: false,
        run_as: RunAs::Same,
        ..Config::default()
    };
    let (mut sup, _) = Supervisor::with_devices(cfg, vec![p], Arc::new(fake)).unwrap();
    sup.start_all();
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        sup.tick();
        let log = fs::read_to_string(sup.log_path("meter")).unwrap_or_default();
        if log.contains("ready modbus-reader") {
            return sup;
        }
        assert!(
            Instant::now() < end,
            "no ready line: {log}\n{:?}",
            sup.status()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Collects value records until every point has `per_point` of them.
fn values(sup: &mut Supervisor, points: u32, per_point: usize) -> Vec<Vec<Value>> {
    let mut sub = sup.bus().get("meter/values").unwrap().subscriber().unwrap();
    let mut out = vec![Vec::new(); points as usize];
    let mut buf = [0u8; 24];
    let end = Instant::now() + Duration::from_secs(20);
    while out.iter().any(|v| v.len() < per_point) {
        assert!(Instant::now() < end, "too few records: {out:?}");
        sup.tick();
        if sub
            .recv_timeout(&mut buf, Duration::from_millis(50))
            .is_some()
        {
            let v = Value::decode(&buf);
            out[v.point as usize].push(v);
        }
    }
    out
}

fn last_stats(sup: &mut Supervisor) -> Stats {
    let mut sub = sup
        .bus()
        .get("meter/values/stats")
        .unwrap()
        .subscriber()
        .unwrap();
    let mut buf = [0u8; 32];
    for _ in 0..200 {
        sup.tick();
        if sub
            .recv_timeout(&mut buf, Duration::from_millis(50))
            .is_some()
        {
            return Stats::decode(&buf);
        }
    }
    panic!("no stats record");
}

const SERIAL: &str = "[needs]\nserial = [{ path = \"/dev/ttyMB0\", baud = 19200 }]\n";

fn rtu_setup(name: &str, sim: Sim, extra: &[&str]) -> (PathBuf, Supervisor) {
    let d = tmp(name);
    let fake = FakeDevices::new();
    let master = fake.add_serial("/dev/ttyMB0").unwrap();
    let mut args = vec![
        "--rtu",
        "/dev/ttyMB0",
        "--poll-ms",
        "20",
        "--timeout-ms",
        "100",
    ];
    args.extend_from_slice(extra);
    args.extend_from_slice(&[
        "--topic",
        "meter/values",
        "--point",
        "volt:input:4:u16:0.1",
        "--point",
        "power:holding:7:i16",
        "--point",
        "far:holding:5000:u16",
    ]);
    let p = plugin(&d, &args, SERIAL);
    let sup = start(&d, p, fake);
    // The plugin holds the pty slave now, so reading the master won't EIO.
    std::thread::spawn(move || sim.serve_rtu(File::from(master)));
    (d, sup)
}

#[test]
fn rtu_reads_scaled_values_and_reports_exceptions() {
    let (_d, mut sup) = rtu_setup("rtu", Sim::new(1, 100), &[]);
    let got = values(&mut sup, 3, 3);
    let ok = |v: &Value| v.status == record::STATUS_OK;
    // input[4] = 1004, scaled by 0.1; holding[7] = 70.
    assert!(
        got[0]
            .iter()
            .any(|v| ok(v) && (v.value - 100.4).abs() < 1e-9),
        "{:?}",
        got[0]
    );
    assert!(
        got[1].iter().any(|v| ok(v) && v.value == 70.0),
        "{:?}",
        got[1]
    );
    // Address 5000 is past the simulator's bank: illegal data address.
    assert!(got[2]
        .iter()
        .all(|v| v.status == record::STATUS_EXCEPTION && v.code == 2 && v.value.is_nan()));
    let s = last_stats(&mut sup);
    assert!(s.ok >= 4 && s.exceptions >= 2, "{s:?}");
    sup.shutdown();
}

#[test]
fn rtu_silent_slave_times_out_and_retries() {
    // The reader asks unit 9; the simulator only answers unit 1.
    let (_d, mut sup) = rtu_setup(
        "timeout",
        Sim::new(1, 100),
        &["--unit", "9", "--retries", "1"],
    );
    let got = values(&mut sup, 3, 1);
    assert!(got
        .iter()
        .flatten()
        .all(|v| v.status == record::STATUS_TIMEOUT));
    let s = last_stats(&mut sup);
    // Two attempts (1 retry) per point per cycle, no successes.
    assert!(
        s.ok == 0 && s.timeouts >= 6 && s.timeouts.is_multiple_of(2),
        "{s:?}"
    );
    sup.shutdown();
}

#[test]
fn rtu_bad_crc_is_counted_and_retried() {
    let mut sim = Sim::new(1, 100);
    sim.corrupt_every = 2;
    let (_d, mut sup) = rtu_setup("crc", sim, &["--retries", "2"]);
    let got = values(&mut sup, 3, 3);
    // With a retry every corrupted answer is followed by a good one.
    assert!(
        got[0].iter().all(|v| v.status == record::STATUS_OK),
        "{:?}",
        got[0]
    );
    let s = last_stats(&mut sup);
    assert!(s.bad_frames >= 2 && s.ok >= 4, "{s:?}");
    sup.shutdown();
}

#[test]
fn tcp_reads_from_loopback_simulator() {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap().to_string();
    std::thread::spawn(move || Sim::new(3, 50).serve_tcp(l));
    let d = tmp("tcp");
    let p = plugin(
        &d,
        &[
            "--tcp",
            &addr,
            "--unit",
            "3",
            "--poll-ms",
            "20",
            "--topic",
            "meter/values",
            "--point",
            "e:holding:10:u32",
        ],
        &format!("[needs]\nconnect = [{addr:?}]\n"),
    );
    let mut sup = start(&d, p, FakeDevices::new());
    let got = values(&mut sup, 1, 2);
    // holding[10..12] = 100, 110 -> (100 << 16) | 110.
    assert!(got[0]
        .iter()
        .all(|v| v.status == record::STATUS_OK && v.value == 6_553_710.0));
    sup.shutdown();
}

/// With `[fleet] preview` the runtime names a file in the plugin's work
/// folder and the reader keeps its latest values there (what the fleet
/// agent sends to the panel).
#[test]
fn declared_preview_gets_the_latest_values() {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap().to_string();
    std::thread::spawn(move || Sim::new(3, 50).serve_tcp(l));
    let d = tmp("preview");
    let p = plugin(
        &d,
        &[
            "--tcp",
            &addr,
            "--unit",
            "3",
            "--poll-ms",
            "20",
            "--topic",
            "meter/values",
            "--point",
            "e:holding:10:u32",
        ],
        &format!("[needs]\nconnect = [{addr:?}]\n\n[fleet]\npreview = [\"e\"]\n"),
    );
    let mut sup = start(&d, p, FakeDevices::new());
    let file = d.join("state/meter/work").join(manifest::PREVIEW_FILE);
    let end = Instant::now() + Duration::from_secs(10);
    let text = loop {
        sup.tick();
        if let Ok((b, _)) = manifest::read_preview_file(&file, 4096) {
            let t = String::from_utf8(b).unwrap();
            if t.contains("\"e\"") {
                break t;
            }
        }
        assert!(Instant::now() < end, "no preview at {}", file.display());
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(text, r#"{"e":6553710}"#);
    sup.shutdown();
}
