//! Footprint: the real `edgeslotd` daemon with N idle plugins.
//!
//! Measures daemon RSS/PSS (`/proc/<pid>/smaps_rollup`), average plugin
//! RSS/PSS, boot time (spawn until every plugin has completed the
//! handshake) and idle CPU of the daemon.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

pub struct Row {
    pub plugins: usize,
    pub daemon_rss_kb: u64,
    pub daemon_pss_kb: u64,
    pub plugin_rss_kb: u64,
    pub plugin_pss_kb: u64,
    pub boot_ms: f64,
    pub idle_cpu_pct: f64,
}

pub struct Footprint {
    pub rows: Vec<Row>,
    pub daemon_bytes: u64,
    pub daemon_aarch64_bytes: Option<u64>,
    pub plugin_bytes: u64,
}

/// Directory holding the release binaries next to this executable.
fn bin_dir() -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    let dir = exe.parent().unwrap();
    // `cargo run`/`cargo test` put binaries in target/<profile>/ (deps/ for tests).
    if dir.ends_with("deps") {
        dir.parent().unwrap().to_path_buf()
    } else {
        dir.to_path_buf()
    }
}

/// Builds edgeslotd and hello-plugin (release) if they are missing.
fn ensure_binaries() -> io::Result<(PathBuf, PathBuf)> {
    let dir = bin_dir();
    let (d, p) = (dir.join("edgeslotd"), dir.join("hello-plugin"));
    if !d.is_file() || !p.is_file() {
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
        let st = Command::new(cargo)
            .args([
                "build",
                "-q",
                "--release",
                "-p",
                "edgeslotd",
                "-p",
                "hello-plugin",
            ])
            .status()?;
        if !st.success() {
            return Err(io::Error::other("cargo build failed"));
        }
    }
    Ok((d, p))
}

fn rollup(pid: u32) -> (u64, u64) {
    let s = fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).unwrap_or_default();
    let field = |name: &str| {
        s.lines()
            .find(|l| l.starts_with(name))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    };
    (field("Rss:"), field("Pss:"))
}

/// utime + stime in clock ticks.
fn cpu_ticks(pid: u32) -> u64 {
    let s = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    let after = s.rsplit(')').next().unwrap_or("");
    let f: Vec<&str> = after.split_whitespace().collect();
    // Fields after the comm: state is index 0, utime 11, stime 12.
    f.get(11).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0)
        + f.get(12).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0)
}

fn children(pid: u32) -> Vec<u32> {
    fs::read_to_string(format!("/proc/{pid}/task/{pid}/children"))
        .unwrap_or_default()
        .split_whitespace()
        .filter_map(|v| v.parse().ok())
        .collect()
}

struct Daemon(Child);

impl Drop for Daemon {
    fn drop(&mut self) {
        let pid = rustix::process::Pid::from_raw(self.0.id() as i32).unwrap();
        let _ = rustix::process::kill_process(pid, rustix::process::Signal::TERM);
        let _ = self.0.wait();
    }
}

fn measure(dir: &Path, daemon: &Path, plugin: &Path, n: usize) -> io::Result<Row> {
    let _ = fs::remove_dir_all(dir);
    let plugins = dir.join("plugins");
    for i in 0..n {
        let p = plugins.join(format!("p{i}"));
        fs::create_dir_all(&p)?;
        fs::write(
            p.join("slot.toml"),
            format!(
                "name = \"p{i}\"\nversion = \"1\"\nexec = {:?}\nargs = [\"--idle\"]\n",
                plugin.display().to_string()
            ),
        )?;
    }
    let state = dir.join("state");
    let t0 = Instant::now();
    let d = Daemon(
        Command::new(daemon)
            .arg("run")
            .arg(&plugins)
            .arg("--state-dir")
            .arg(&state)
            .stderr(Stdio::null())
            .spawn()?,
    );
    let logs: Vec<PathBuf> = (0..n)
        .map(|i| state.join(format!("p{i}")).join("plugin.log"))
        .collect();
    let deadline = t0 + Duration::from_secs(30);
    while !logs
        .iter()
        .all(|l| fs::read_to_string(l).is_ok_and(|s| s.contains("ready")))
    {
        if Instant::now() > deadline {
            return Err(io::Error::other(format!(
                "{n} plugins did not become ready"
            )));
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    let boot_ms = t0.elapsed().as_secs_f64() * 1e3;
    let pid = d.0.id();
    // Let start-up allocations settle, then measure idle CPU over 2 s.
    std::thread::sleep(Duration::from_millis(300));
    let c0 = cpu_ticks(pid);
    let w = Instant::now();
    std::thread::sleep(Duration::from_secs(2));
    let ticks_per_s = rustix::param::clock_ticks_per_second() as f64;
    let idle_cpu_pct =
        (cpu_ticks(pid) - c0) as f64 / ticks_per_s / w.elapsed().as_secs_f64() * 100.0;
    let (daemon_rss_kb, daemon_pss_kb) = rollup(pid);
    let kids = children(pid);
    let (mut rss, mut pss) = (0, 0);
    for k in &kids {
        let (r, p) = rollup(*k);
        rss += r;
        pss += p;
    }
    let k = kids.len().max(1) as u64;
    Ok(Row {
        plugins: n,
        daemon_rss_kb,
        daemon_pss_kb,
        plugin_rss_kb: rss / k,
        plugin_pss_kb: pss / k,
        boot_ms,
        idle_cpu_pct,
    })
}

pub fn run(dir: &Path, counts: &[usize]) -> io::Result<Footprint> {
    let (daemon, plugin) = ensure_binaries()?;
    let size = |p: &Path| fs::metadata(p).map(|m| m.len());
    let aarch64 = bin_dir()
        .parent()
        .map(|t| t.join("aarch64-unknown-linux-musl/release/edgeslotd"));
    let mut rows = Vec::new();
    for &n in counts {
        rows.push(measure(&dir.join(format!("n{n}")), &daemon, &plugin, n)?);
    }
    let _ = fs::remove_dir_all(dir);
    Ok(Footprint {
        rows,
        daemon_bytes: size(&daemon)?,
        daemon_aarch64_bytes: aarch64.and_then(|p| size(&p).ok()),
        plugin_bytes: size(&plugin)?,
    })
}

impl Footprint {
    /// Daemon memory added per plugin (linear fit between first and last row).
    pub fn per_plugin_daemon_kb(&self) -> Option<f64> {
        let (a, b) = (self.rows.first()?, self.rows.last()?);
        (b.plugins > a.plugins).then(|| {
            (b.daemon_rss_kb as f64 - a.daemon_rss_kb as f64) / (b.plugins - a.plugins) as f64
        })
    }

    pub fn table(&self) -> String {
        let mut s = String::from(
            "plugins | daemon RSS KB | daemon PSS KB | plugin RSS KB | plugin PSS KB | boot ms | idle CPU %\n",
        );
        for r in &self.rows {
            s += &format!(
                "{:>7} | {:>13} | {:>13} | {:>13} | {:>13} | {:>7.1} | {:>10.2}\n",
                r.plugins,
                r.daemon_rss_kb,
                r.daemon_pss_kb,
                r.plugin_rss_kb,
                r.plugin_pss_kb,
                r.boot_ms,
                r.idle_cpu_pct
            );
        }
        s += &format!(
            "daemon +{:.0} KB RSS per plugin; edgeslotd {} B (x86_64), {} (aarch64); hello-plugin {} B",
            self.per_plugin_daemon_kb().unwrap_or(f64::NAN),
            self.daemon_bytes,
            self.daemon_aarch64_bytes
                .map_or("not built".to_string(), |b| format!("{b} B")),
            self.plugin_bytes
        );
        s
    }

    pub fn json(&self) -> String {
        let rows: Vec<String> = self
            .rows
            .iter()
            .map(|r| {
                format!(
                    "{{\"plugins\":{},\"daemon_rss_kb\":{},\"daemon_pss_kb\":{},\"plugin_rss_kb\":{},\"plugin_pss_kb\":{},\"boot_ms\":{:.1},\"idle_cpu_pct\":{:.2}}}",
                    r.plugins, r.daemon_rss_kb, r.daemon_pss_kb, r.plugin_rss_kb, r.plugin_pss_kb, r.boot_ms, r.idle_cpu_pct
                )
            })
            .collect();
        format!(
            "{{\"rows\":[{}],\"per_plugin_daemon_kb\":{},\"edgeslotd_bytes_x86_64\":{},\"edgeslotd_bytes_aarch64\":{},\"hello_plugin_bytes\":{}}}",
            rows.join(","),
            self.per_plugin_daemon_kb().map_or("null".into(), |v| format!("{v:.1}")),
            self.daemon_bytes,
            self.daemon_aarch64_bytes.map_or("null".into(), |b| b.to_string()),
            self.plugin_bytes
        )
    }
}
