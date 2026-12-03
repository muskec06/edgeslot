//! Interoperability with a real broker: runs only where `mosquitto` and
//! `mosquitto_sub` are installed (CI installs them), otherwise SKIPs.

use std::fs;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use edgeslotd::devices::FakeDevices;
use edgeslotd::manifest::{self, Loaded};
use edgeslotd::supervisor::{Config, RunAs, Supervisor};

const BRIDGE: &str = env!("CARGO_BIN_EXE_mqtt-bridge");

fn have(bin: &str) -> bool {
    Command::new(bin)
        .arg("--help")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok()
}

struct Kill(std::process::Child);

impl Drop for Kill {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn delivers_to_mosquitto() {
    if !have("mosquitto") || !have("mosquitto_sub") {
        eprintln!("SKIP: mosquitto not installed");
        return;
    }
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let addr = format!("127.0.0.1:{port}");
    let _broker = Kill(
        Command::new("mosquitto")
            .args(["-p", &port.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let end = Instant::now() + Duration::from_secs(5);
    while std::net::TcpStream::connect(&addr).is_err() {
        assert!(Instant::now() < end, "mosquitto did not start");
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut sub = Kill(
        Command::new("mosquitto_sub")
            .args(["-h", "127.0.0.1", "-p", &port.to_string(), "-q", "1"])
            .args(["-t", "site/seq", "-C", "100", "-W", "20"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let out = sub.0.stdout.take().unwrap();

    let d = std::env::temp_dir().join(format!("edgeslot-mosq-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    let pdir = d.join("plugins/uplink");
    fs::create_dir_all(&pdir).unwrap();
    let text = format!(
        "name = \"uplink\"\nversion = \"1\"\nexec = {BRIDGE:?}\n\
         args = [\"--broker\", {addr:?}, \"--map\", \"seq=site/seq\", \"--json\", \"seq=n:u64\"]\n\
         subscribe = [{{ topic = \"seq\", record_size = 8 }}]\n\
         [needs]\nconnect = [{addr:?}]\n"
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
    let log = sup.log_path("uplink");
    let end = Instant::now() + Duration::from_secs(10);
    while !fs::read_to_string(&log)
        .unwrap_or_default()
        .contains("connected to")
    {
        assert!(Instant::now() < end, "bridge did not connect");
        sup.tick();
        std::thread::sleep(Duration::from_millis(10));
    }
    // Give mosquitto_sub time to subscribe before publishing.
    std::thread::sleep(Duration::from_millis(500));
    let mut p = sup.bus().get("seq").unwrap().publisher().unwrap();
    for i in 0..100u64 {
        p.send(&i.to_le_bytes()).unwrap();
    }
    let lines: Vec<String> = BufReader::new(out).lines().map(Result::unwrap).collect();
    let want: Vec<String> = (0..100).map(|i| format!("{{\"n\":{i}}}")).collect();
    assert_eq!(lines, want);
    sup.shutdown();
}
