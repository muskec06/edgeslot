//! Data bus through the real runtime: plugins are separate processes.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use edgeslotd::manifest::{self, Loaded};
use edgeslotd::supervisor::{Config, RunAs, State, Supervisor};

const TESTEE: &str = env!("CARGO_BIN_EXE_edgeslot-testee");

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("edgeslot-bus-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn plugin(dir: &Path, name: &str, args: &[&str], extra: &str) -> Loaded {
    let pdir = dir.join("plugins").join(name);
    fs::create_dir_all(&pdir).unwrap();
    let args: Vec<String> = args.iter().map(|a| format!("{a:?}")).collect();
    let text = format!(
        "name = {name:?}\nversion = \"1\"\nexec = {TESTEE:?}\nargs = [{}]\n{extra}",
        args.join(", ")
    );
    // Test plugins write their reports into the test folder.
    let text = with_write(text, dir);
    let file = pdir.join("slot.toml");
    fs::write(&file, &text).unwrap();
    Loaded {
        manifest: manifest::parse(&file, &text).unwrap(),
        file,
    }
}

fn cfg(dir: &Path) -> Config {
    Config {
        state_dir: dir.join("state"),
        backoff_initial: Duration::from_millis(20),
        stop_grace: Duration::from_millis(200),
        cgroup: false,
        run_as: RunAs::Same,
        ..Config::default()
    }
}

fn wait_file(sup: &mut Supervisor, p: &Path) -> String {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        sup.tick();
        if let Ok(s) = fs::read_to_string(p) {
            if s.ends_with('\n') {
                return s;
            }
        }
        assert!(
            Instant::now() < end,
            "no {}: {:?}",
            p.display(),
            sup.status()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

const PUB: &str = "[[publish]]\ntopic = \"count\"\nrecord_size = 64\n";
const SUB: &str = "[[subscribe]]\ntopic = \"count\"\nrecord_size = 64\n";

#[test]
fn one_publisher_three_subscribers_and_a_crashing_one() {
    let d = tmp("fanout");
    let mut plugins = vec![plugin(&d, "source", &["pub", "count", "200"], PUB)];
    let outs: Vec<PathBuf> = (0..3).map(|i| d.join(format!("sub{i}.txt"))).collect();
    for (i, out) in outs.iter().enumerate() {
        plugins.push(plugin(
            &d,
            &format!("sink{i}"),
            &["sub", "count", "500", out.to_str().unwrap()],
            SUB,
        ));
    }
    plugins.push(plugin(&d, "crashy", &["sub-crash", "count", "20"], SUB));
    let (mut sup, _) = Supervisor::new(cfg(&d), plugins).unwrap();
    sup.start_all();
    for out in &outs {
        let r = wait_file(&mut sup, out);
        assert!(r.contains("gaps 0 lost 0"), "{r}");
    }
    let st = sup.status();
    let source = st.iter().find(|s| s.name == "source").unwrap();
    assert!(matches!(source.state, State::Running { .. }), "{st:?}");
    assert_eq!(
        source.restarts, 0,
        "publisher must not notice subscriber crashes"
    );
    let crashy = st.iter().find(|s| s.name == "crashy").unwrap();
    assert!(crashy.restarts >= 1, "{st:?}");
    sup.shutdown();
}

#[test]
fn undeclared_topic_is_refused() {
    let d = tmp("deny");
    let p = plugin(&d, "nosy", &["open", "sub", "count"], "");
    let src = plugin(&d, "source", &["pub", "count", "1000"], PUB);
    let (mut sup, _) = Supervisor::new(cfg(&d), vec![p, src]).unwrap();
    sup.start_all();
    let log = sup.log_path("nosy");
    let end = Instant::now() + Duration::from_secs(10);
    let text = loop {
        sup.tick();
        let s = fs::read_to_string(&log).unwrap_or_default();
        if s.contains("open sub count:") {
            break s;
        }
        assert!(Instant::now() < end, "{s}");
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(
        text.contains("open sub count: Err(PermissionDenied)"),
        "{text}"
    );
    sup.shutdown();
}

/// Adds `dir` to the manifest's `needs.write` (the sandbox allows only the
/// work dir otherwise).
fn with_write(text: String, dir: &Path) -> String {
    let line = format!("write = [{:?}]\n", dir.display().to_string());
    if text.contains("[needs]\n") {
        text.replacen("[needs]\n", &format!("[needs]\n{line}"), 1)
    } else {
        format!("{text}\n[needs]\n{line}")
    }
}

/// faz-22/02: a plugin added while running may declare topics nobody had:
/// the ring is made then, and its publisher and a subscriber added later
/// meet on it. Plugins already running are not touched.
#[test]
fn a_topic_added_while_running_reaches_its_subscriber() {
    let d = tmp("live");
    let first = plugin(&d, "source", &["pub", "count", "200"], PUB);
    let (mut sup, _) = Supervisor::new(cfg(&d), vec![first]).unwrap();
    sup.start_all();
    assert!(sup.bus().get("fresh").is_none());
    let fresh_pub = "[[publish]]\ntopic = \"fresh\"\nrecord_size = 32\n";
    let fresh_sub = "[[subscribe]]\ntopic = \"fresh\"\nrecord_size = 32\n";
    sup.add(plugin(&d, "newpub", &["pub", "fresh", "200"], fresh_pub))
        .unwrap();
    assert_eq!(sup.bus().get("fresh").unwrap().record_size, 32);
    let out = d.join("fresh.txt");
    sup.add(plugin(
        &d,
        "newsub",
        &["sub", "fresh", "100", out.to_str().unwrap()],
        fresh_sub,
    ))
    .unwrap();
    let r = wait_file(&mut sup, &out);
    assert!(r.contains("lost 0"), "{r}");

    // A ring cannot be resized under its readers: refused, nothing changes.
    let other = "[[subscribe]]\ntopic = \"fresh\"\nrecord_size = 64\n";
    let e = sup
        .add(plugin(
            &d,
            "wide",
            &["sub", "fresh", "10", "/dev/null"],
            other,
        ))
        .unwrap_err();
    assert!(e.contains("64") && e.contains("32"), "{e}");
    assert_eq!(sup.bus().get("fresh").unwrap().record_size, 32);
    let st = sup.status();
    assert!(!st.iter().any(|s| s.name == "wide"), "{st:?}");
    let source = st.iter().find(|s| s.name == "source").unwrap();
    assert_eq!(source.restarts, 0, "{st:?}");
    sup.shutdown();
}
