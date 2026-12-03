//! The bridge as a real plugin under the supervisor, against the in-crate
//! test broker: records survive a broker outage and arrive in order.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use edgeslotd::devices::FakeDevices;
use edgeslotd::manifest::{self, Loaded};
use edgeslotd::supervisor::{Config, RunAs, Supervisor};
use mqtt_bridge::broker::Broker;

const BRIDGE: &str = env!("CARGO_BIN_EXE_mqtt-bridge");

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("edgeslot-mqtt-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn plugin(dir: &Path, broker: &str, extra: &[&str]) -> Loaded {
    let pdir = dir.join("plugins").join("uplink");
    fs::create_dir_all(&pdir).unwrap();
    let mut args = vec!["--broker", broker, "--map", "sensor/seq=site/seq"];
    args.extend_from_slice(extra);
    let args: Vec<String> = args.iter().map(|a| format!("{a:?}")).collect();
    let text = format!(
        "name = \"uplink\"\nversion = \"1\"\nexec = {BRIDGE:?}\nargs = [{}]\n\
         subscribe = [{{ topic = \"sensor/seq\", record_size = 8 }}]\n\
         [needs]\nconnect = [{broker:?}]\n",
        args.join(", ")
    );
    let file = pdir.join("slot.toml");
    fs::write(&file, &text).unwrap();
    Loaded {
        manifest: manifest::parse(&file, &text).unwrap(),
        file,
    }
}

fn start(dir: &Path, p: Loaded) -> Supervisor {
    let cfg = Config {
        state_dir: dir.join("state"),
        stop_grace: Duration::from_millis(500),
        cgroup: false,
        run_as: RunAs::Same,
        ..Config::default()
    };
    let (mut sup, _) =
        Supervisor::with_devices(cfg, vec![p], Arc::new(FakeDevices::new())).unwrap();
    sup.start_all();
    wait(&mut sup, "connected to", 10);
    sup
}

fn log(sup: &Supervisor) -> String {
    fs::read_to_string(sup.log_path("uplink")).unwrap_or_default()
}

fn wait(sup: &mut Supervisor, needle: &str, secs: u64) {
    let end = Instant::now() + Duration::from_secs(secs);
    while !log(sup).contains(needle) {
        assert!(
            Instant::now() < end,
            "no {needle:?}: {}\n{:?}",
            log(sup),
            sup.status()
        );
        sup.tick();
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Values the broker got, first occurrences only (QoS 1 may repeat).
fn delivered(b: &Broker) -> (Vec<u64>, usize) {
    let all = b.received();
    let mut seen = std::collections::HashSet::new();
    let mut firsts = Vec::new();
    for (topic, payload) in &all {
        assert_eq!(topic, "site/seq");
        let v = u64::from_le_bytes(payload[..8].try_into().unwrap());
        if seen.insert(v) {
            firsts.push(v);
        }
    }
    (firsts, all.len())
}

fn wait_delivered(sup: &mut Supervisor, b: &Broker, n: u64, secs: u64) -> Vec<u64> {
    let end = Instant::now() + Duration::from_secs(secs);
    loop {
        sup.tick();
        let (firsts, _) = delivered(b);
        if firsts.len() as u64 >= n {
            return firsts;
        }
        assert!(
            Instant::now() < end,
            "only {} of {n} delivered\n{}",
            firsts.len(),
            log(sup)
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn publish(sup: &Supervisor, range: std::ops::Range<u64>) {
    let mut p = sup.bus().get("sensor/seq").unwrap().publisher().unwrap();
    for i in range {
        p.send(&i.to_le_bytes()).unwrap();
        // Stay well inside the ring (the bridge drains it continuously).
        if i % 32 == 0 {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

#[test]
fn outage_loses_nothing_and_keeps_order() {
    let broker = Broker::start().unwrap();
    let d = tmp("outage");
    // A small memory queue forces the outage backlog onto the disk spool.
    let p = plugin(&d, broker.addr(), &["--mem-records", "50"]);
    let mut sup = start(&d, p);

    publish(&sup, 0..200);
    wait_delivered(&mut sup, &broker, 200, 10);

    broker.set_online(false);
    wait(&mut sup, "disconnected", 10);
    publish(&sup, 200..1200);
    // Let the bridge take everything off the ring into its queue.
    std::thread::sleep(Duration::from_millis(300));
    let spool = d.join("state/uplink/work/spool");
    let spooled: u64 = fs::read_dir(&spool)
        .unwrap()
        .map(|e| e.unwrap().metadata().unwrap().len())
        .sum();
    assert!(spooled > 0, "nothing reached the disk spool");

    broker.set_online(true);
    let firsts = wait_delivered(&mut sup, &broker, 1200, 30);
    assert_eq!(firsts, (0..1200).collect::<Vec<u64>>(), "lost or reordered");
    assert!(broker.connects() >= 2);
    // Everything acked: the spool is empty again.
    let end = Instant::now() + Duration::from_secs(5);
    while fs::read_dir(&spool).unwrap().count() != 0 {
        assert!(Instant::now() < end, "spool not emptied");
        std::thread::sleep(Duration::from_millis(20));
    }
    sup.shutdown();
}

#[test]
fn json_payloads() {
    let broker = Broker::start().unwrap();
    let d = tmp("json");
    let p = plugin(&d, broker.addr(), &["--json", "sensor/seq=n:u64"]);
    let mut sup = start(&d, p);
    publish(&sup, 7..9);
    let end = Instant::now() + Duration::from_secs(10);
    while broker.received().len() < 2 {
        assert!(Instant::now() < end, "{}", log(&sup));
        sup.tick();
        std::thread::sleep(Duration::from_millis(10));
    }
    let got: Vec<String> = broker
        .received()
        .into_iter()
        .map(|(_, p)| String::from_utf8(p).unwrap())
        .collect();
    assert_eq!(got, [r#"{"n":7}"#, r#"{"n":8}"#]);
    sup.shutdown();
}

#[test]
fn undeclared_broker_is_refused() {
    let broker = Broker::start().unwrap();
    let d = tmp("undeclared");
    let pdir = d.join("plugins").join("uplink");
    fs::create_dir_all(&pdir).unwrap();
    // Declares a different address than the one it tries.
    let text = format!(
        "name = \"uplink\"\nversion = \"1\"\nexec = {BRIDGE:?}\n\
         args = [\"--broker\", {:?}, \"--map\", \"sensor/seq=x\"]\n\
         subscribe = [{{ topic = \"sensor/seq\", record_size = 8 }}]\n\
         [needs]\nconnect = [\"127.0.0.1:9\"]\n",
        broker.addr()
    );
    let file = pdir.join("slot.toml");
    fs::write(&file, &text).unwrap();
    let p = Loaded {
        manifest: manifest::parse(&file, &text).unwrap(),
        file,
    };
    let cfg = Config {
        state_dir: d.join("state"),
        cgroup: false,
        run_as: RunAs::Same,
        ..Config::default()
    };
    let (mut sup, _) =
        Supervisor::with_devices(cfg, vec![p], Arc::new(FakeDevices::new())).unwrap();
    sup.start_all();
    wait(&mut sup, "not declared in the manifest", 10);
    assert_eq!(broker.connects(), 0);
    sup.shutdown();
}
