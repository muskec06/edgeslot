//! `edgeslot import --try <seconds>` (faz-8/03): run a freshly imported
//! package for a short while under the runtime, as a device would (sandbox,
//! plugin user), and turn what went wrong into import options to try.
//! Suggestions are only printed: applying one widens what the plugin may
//! do, which is the operator's call.

use std::fs;
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use edgeslotd::sign::{Signer, Trust};
use edgeslotd::supervisor::{Config, State, Supervisor};

/// What a trial saw.
#[derive(Debug, Clone, Default)]
pub struct Trial {
    /// `running`, `backoff`, `done`, `failed: ...`, `stopped`.
    pub state: String,
    pub restarts: u32,
    /// The first exposed TCP port and whether it accepted a connection.
    pub port: Option<(u16, bool)>,
    /// The plugin's log (its stdout and stderr).
    pub log: String,
}

impl Trial {
    pub fn healthy(&self) -> bool {
        self.state == "running" && self.restarts == 0 && self.port.map_or(true, |(_, open)| open)
    }
}

/// What the import knew, for the suggestions.
#[derive(Debug, Clone, Default)]
pub struct Context {
    /// `net` in the manifest (`none` when not set).
    pub net: String,
    /// `edgeslot import --mounts` was used.
    pub mounts: bool,
    /// See `Imported::init_candidates`.
    pub init_candidates: Vec<String>,
    /// See `Imported::script_env`.
    pub script_env: Vec<(String, String)>,
    /// Image volumes mounted at their own paths (`--mounts`, faz-10/05).
    pub volumes: Vec<String>,
}

/// Installs `pkg` (signed by `signer`) into a temporary root and runs it for
/// `secs` seconds; `port`: the image's first exposed TCP port.
pub fn run(pkg: &Path, signer: &Signer, secs: u64, port: Option<u16>) -> Result<Trial, String> {
    use std::os::unix::fs::PermissionsExt;
    let tmp = std::env::temp_dir().join(format!(
        "edgeslot-try-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
    // Plugins run as another user when the runtime is root.
    let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755));
    let r = run_in(&tmp, pkg, signer, secs, port);
    let _ = fs::remove_dir_all(&tmp);
    r
}

fn run_in(
    tmp: &Path,
    pkg: &Path,
    signer: &Signer,
    secs: u64,
    port: Option<u16>,
) -> Result<Trial, String> {
    let slots = tmp.join("slots");
    edgeslotd::install::install(pkg, &slots, &Trust::Keys(vec![signer.public()]))?;
    let report = edgeslotd::manifest::check_dir(&slots);
    if !report.is_ok() {
        let e: Vec<String> = report.errors.iter().map(ToString::to_string).collect();
        return Err(e.join("; "));
    }
    let name = report
        .loaded
        .first()
        .map(|l| l.manifest.name.clone())
        .ok_or("no plugin in the package")?;
    let cfg = Config {
        state_dir: tmp.join("state"),
        stop_grace: Duration::from_secs(2),
        ..Config::default()
    };
    let (mut sup, _) = Supervisor::new(cfg, report.loaded).map_err(|e| e.to_string())?;
    sup.start_all();
    let end = Instant::now() + Duration::from_secs(secs);
    let mut open = false;
    while Instant::now() < end {
        sup.tick();
        if let (Some(p), false) = (port, open) {
            open =
                TcpStream::connect_timeout(&([127, 0, 0, 1], p).into(), Duration::from_millis(200))
                    .is_ok();
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let st = sup.status().into_iter().find(|s| s.name == name);
    let log = fs::read_to_string(sup.log_path(&name)).unwrap_or_default();
    sup.shutdown();
    let (state, restarts) = match st {
        Some(s) => (
            match s.state {
                State::Running { .. } => "running".to_string(),
                State::Backoff => "backoff".into(),
                State::Done => "done".into(),
                State::Failed(why) => format!("failed: {why}"),
                State::Stopped => "stopped".into(),
                State::Waiting => "waiting".into(),
            },
            s.restarts,
        ),
        None => ("?".into(), 0),
    };
    Ok(Trial {
        state,
        restarts,
        port: port.map(|p| (p, open)),
        log,
    })
}

/// The image's first exposed TCP port, from the manifest's `# image ports:`
/// comment.
pub fn first_port(manifest: &str) -> Option<u16> {
    manifest
        .lines()
        .find_map(|l| l.trim().strip_prefix("# image ports:"))?
        .split(',')
        .find_map(|p| p.trim().strip_suffix("/tcp")?.parse().ok())
}

/// `net` in the manifest text, `none` when it is not set.
/// Targets of the manifest's `[[mount]]`s from `vol/...` work folders.
pub fn volumes_of(manifest: &str) -> Vec<String> {
    let Ok(m) = edgeslotd::manifest::parse(Path::new("slot.toml"), manifest) else {
        return Vec::new();
    };
    m.mount
        .iter()
        .filter(|x| x.work.as_deref().is_some_and(|w| w.starts_with("vol/")))
        .map(|x| x.target.clone())
        .collect()
}

pub fn net_of(manifest: &str) -> String {
    manifest
        .lines()
        .find_map(|l| {
            let v = l.trim().strip_prefix("net = ")?;
            Some(v.trim_matches('"').to_string())
        })
        .unwrap_or_else(|| "none".into())
}

/// Absolute paths in `line` (quotes and punctuation trimmed).
fn paths_in(line: &str) -> Vec<String> {
    line.split(|c: char| c.is_whitespace() || "\"'`=,;()[]{}".contains(c))
        .filter(|w| w.starts_with('/') && w.len() > 1)
        .map(|w| w.trim_end_matches([':', '.']).to_string())
        .collect()
}

/// The top folder of `p` (`/sys` for /sys/class/net).
fn top(p: &str) -> String {
    format!(
        "/{}",
        p.trim_start_matches('/').split('/').next().unwrap_or("")
    )
}

/// Import options (or what to change) for the failures in the log.
pub fn suggest(t: &Trial, c: &Context) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |s: String| {
        if !out.contains(&s) {
            out.push(s);
        }
    };
    for line in t.log.lines() {
        let l = line.to_ascii_lowercase();
        // A socket refused by the seccomp filter (`net = "none"`), or no
        // route out of the empty network namespace.
        if c.net == "none"
            && (l.contains("socket: operation not permitted")
                || l.contains("address family not supported")
                || l.contains("network is unreachable"))
        {
            add(
                "--net open: the program opens network sockets (or --net local for loopback only)"
                    .into(),
            );
        }
        if l.contains("permission denied") {
            for p in paths_in(line) {
                let tp = top(&p);
                if !Path::new(&tp).exists() {
                    add(format!(
                        "{p}: {tp} exists neither in the image nor on the host (often the home folder \
                         of the plugin's user in /etc/passwd); point the program's data path into the \
                         work folder with --arg or its environment"
                    ));
                } else if ["/sys", "/proc"].contains(&tp.as_str()) {
                    add(format!("--read {tp}: the program reads {p}"));
                } else if ["mkdir", "create", "write", "rename", "remove", "unlink"]
                    .iter()
                    .any(|w| l.contains(w))
                {
                    let dir = Path::new(&p)
                        .parent()
                        .map_or(p.clone(), |d| d.display().to_string());
                    add(format!("--write {dir}: the program writes {p}"));
                } else {
                    add(format!("--read {p}: the program reads it"));
                }
            }
        }
        if l.contains("no such file or directory") {
            for p in paths_in(line) {
                let in_volume = c
                    .volumes
                    .iter()
                    .any(|v| p.starts_with(&format!("{}/", v.trim_end_matches('/'))));
                if p.contains("/work/vol/") || in_volume {
                    let cands = if c.init_candidates.is_empty() {
                        String::new()
                    } else {
                        format!(" (the image has: {})", c.init_candidates.join(", "))
                    };
                    add(format!(
                        "--init \"<command>\": {p} is missing in an empty volume; the image's \
                         entrypoint fills it on the first start{cands}"
                    ));
                } else if l.contains("retry") {
                    add(format!(
                        "{p} is waited for: another service provides it (start that service, or \
                         turn the feature off in the program's config)"
                    ));
                } else if !c.mounts && ["/etc", "/var", "/run"].contains(&top(&p).as_str()) {
                    add(format!(
                        "--mounts: {p} is a path the program was built with"
                    ));
                }
            }
        }
        if l.contains("config")
            && (l.contains("invalid") || l.contains("no outputs") || l.contains("not found"))
        {
            add(
                "--config <file>: the image's default config is not usable as is; give your own \
                 (in place of the image's, at the path the program reads)"
                    .into(),
            );
        }
    }
    // A failed run: the defaults the dropped entrypoint script would have
    // set (influxdb 2.7: INFLUXD_BOLT_PATH, ...), faz-11/04.
    if !t.healthy() {
        for (k, v) in &c.script_env {
            add(format!(
                "--env {k}={v}: a default of the image's entrypoint script, which the import dropped"
            ));
        }
    }
    if let Some((p, false)) = t.port {
        if t.state == "running" && t.restarts == 0 {
            add(format!(
                "--config <file>: port {p} (exposed by the image) did not open; the image's \
                 default config may leave it off: give a config that enables it, or \
                 --ready-port <port>|none so plugins `after` it do not wait for it"
            ));
        }
    }
    out
}

/// The package for this machine among the import's files.
pub fn native_package(files: &[PathBuf]) -> Option<&PathBuf> {
    let arch = std::env::consts::ARCH;
    files
        .iter()
        .find(|f| f.to_string_lossy().contains(&format!("-{arch}.slot")))
        .or_else(|| (files.len() == 1).then(|| &files[0]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trial(log: &str) -> Trial {
        Trial {
            state: "failed: too many".into(),
            restarts: 4,
            port: None,
            log: log.into(),
        }
    }

    fn ctx() -> Context {
        Context {
            net: "none".into(),
            ..Context::default()
        }
    }

    #[test]
    fn a_failed_run_suggests_the_scripts_defaults() {
        let c = Context {
            script_env: vec![(
                "INFLUXD_BOLT_PATH".into(),
                "/var/lib/influxdb2/influxd.bolt".into(),
            )],
            ..ctx()
        };
        let s = suggest(&trial("mkdir /nonexistent: permission denied"), &c);
        // A volume at its own path, empty on the first start: --init.
        let c = Context {
            volumes: vec!["/var/lib/postgresql/data".into()],
            init_candidates: vec!["initdb".into()],
            ..ctx()
        };
        let i = suggest(
            &trial("could not access \"/var/lib/postgresql/data/postgresql.conf\": No such file or directory"),
            &c,
        );
        assert!(
            i.iter()
                .any(|x| x.starts_with("--init") && x.contains("initdb")),
            "{i:?}"
        );
        assert!(
            s.iter()
                .any(|x| x.starts_with("--env INFLUXD_BOLT_PATH=/var/lib/influxdb2/influxd.bolt:")),
            "{s:?}"
        );
    }

    #[test]
    fn logs_become_options() {
        let s = suggest(
            &trial(
                r#"msg="error creating promtail" error="listen tcp :9080: socket: operation not permitted""#,
            ),
            &ctx(),
        );
        assert!(s[0].starts_with("--net open"), "{s:?}");
        let s = suggest(&trial("open /sys/class/net: permission denied"), &ctx());
        assert!(s[0].starts_with("--read /sys:"), "{s:?}");
        let s = suggest(&trial("mkdir /nonexistent: permission denied"), &ctx());
        assert!(s[0].contains("home folder"), "{s:?}");
        let mut c = ctx();
        c.init_candidates = vec!["initdb".into()];
        let s = suggest(
            &trial(
                r#"could not access "/x/st/pg/work/vol/data/postgresql.conf": No such file or directory"#,
            ),
            &c,
        );
        assert!(
            s[0].starts_with("--init") && s[0].contains("initdb"),
            "{s:?}"
        );
        let s = suggest(
            &trial(
                r#"msg="Retryable failure while creating SecretClient: open /tmp/edgex/secrets/t.json: no such file or directory""#,
            ),
            &ctx(),
        );
        assert!(s[0].contains("another service"), "{s:?}");
        let s = suggest(
            &trial(r#"open() "/var/log/nginx/error.log" failed (2: No such file or directory)"#),
            &ctx(),
        );
        assert!(s[0].starts_with("--mounts"), "{s:?}");
        let t = Trial {
            state: "running".into(),
            restarts: 0,
            port: Some((2020, false)),
            log: String::new(),
        };
        let s = suggest(&t, &ctx());
        assert!(
            s[0].starts_with("--config") && s[0].contains("port 2020"),
            "{s:?}"
        );
        let s = suggest(
            &trial("E! [telegraf] Error running agent: no outputs found, probably invalid config file provided"),
            &ctx(),
        );
        assert!(s[0].starts_with("--config <file>:"), "{s:?}");
        // A healthy run suggests nothing.
        let t = Trial {
            state: "running".into(),
            restarts: 0,
            port: Some((80, true)),
            log: "started".into(),
        };
        assert!(t.healthy() && suggest(&t, &ctx()).is_empty());
    }

    #[test]
    fn manifest_fields() {
        let m = "name = \"x\"\n\n[needs]\n# image ports: 9100/tcp, 53/udp\nnet = \"open\"\n";
        assert_eq!(first_port(m), Some(9100));
        assert_eq!(net_of(m), "open");
        assert_eq!(net_of("name = \"x\"\n"), "none");
    }
}
