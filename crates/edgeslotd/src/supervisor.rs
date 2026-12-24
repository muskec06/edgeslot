//! Process supervisor: starts plugins, watches them and restarts only the
//! one that crashed.
//!
//! Every plugin runs in its own session (process group). The runtime treats
//! the group as the plugin: when the plugin's main process exits, whatever is
//! left in its group is killed, so no orphans survive. Plugins also get
//! `PR_SET_PDEATHSIG=SIGKILL`, so they die if the runtime is killed.

use std::ffi::CString;
use std::fs;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rustix::process::Signal;
use rustix::process::{Pid, WaitOptions};

use crate::bus::Bus;
use crate::control::{self, Grants};
use crate::devices::{self, DeviceProvider, KernelDevices};
use crate::limits::{self, Mode, Prepared};
use crate::logfile::RotatingLog;
use crate::manifest::{Loaded, Net};

/// Supervisor settings.
#[derive(Debug, Clone)]
pub struct Config {
    /// Per-plugin working folders and logs live under `<state_dir>/<name>/`.
    pub state_dir: PathBuf,
    pub log_max_bytes: u64,
    pub backoff_initial: Duration,
    pub backoff_max: Duration,
    /// Consecutive failures after which a plugin is left stopped.
    pub max_failures: u32,
    /// A run at least this long resets the failure counter.
    pub stable_after: Duration,
    /// Time between SIGTERM and SIGKILL on shutdown.
    pub stop_grace: Duration,
    /// Try cgroup v2 before falling back to rlimits.
    pub cgroup: bool,
    /// Give each plugin a private, nearly empty `/dev` (mount namespace).
    pub hide_dev: bool,
    /// User the plugins run as.
    pub run_as: RunAs,
    /// Landlock + seccomp + network namespace (see [`crate::sandbox`]).
    pub sandbox: bool,
}

/// User plugins run as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunAs {
    /// A root runtime: a user and group of its own for every plugin
    /// ([`ROOT_IDS`]); else the runtime's user, or one of its subuid range.
    Auto,
    /// The runtime's own user.
    Same,
    User {
        uid: u32,
        gid: u32,
    },
}

/// Sandboxing actually in effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Isolation {
    pub dev_hidden: bool,
    /// `Some(uid)` when plugins run as another user (with `own_ids`, the
    /// first id of that range).
    pub uid: Option<u32>,
    /// A root runtime under `RunAs::Auto`: each plugin runs as an id of
    /// [`ROOT_IDS`] of its own, so plugins never share a user.
    pub own_ids: Option<crate::subids::SubIds>,
    /// Sandbox features in effect (all off when `Config::sandbox` is false).
    pub sandbox: crate::sandbox::Support,
    /// `net = "none"` plugins get an empty network namespace.
    pub netns: bool,
    /// A runtime that is not root: each plugin runs as an id of the
    /// user's subuid/subgid range.
    pub subids: Option<crate::subids::SubIds>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            state_dir: PathBuf::from("/var/lib/edgeslot"),
            log_max_bytes: 256 * 1024,
            backoff_initial: Duration::from_millis(100),
            backoff_max: Duration::from_secs(30),
            max_failures: 5,
            stable_after: Duration::from_secs(10),
            stop_grace: Duration::from_secs(5),
            cgroup: true,
            hide_dev: true,
            run_as: RunAs::Auto,
            sandbox: true,
        }
    }
}

/// How a plugin process ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    Code(i32),
    Signal(i32),
    /// Killed by the kernel for exceeding its cgroup memory limit.
    OutOfMemory,
}

impl Exit {
    pub fn is_failure(self) -> bool {
        self != Exit::Code(0)
    }
}

/// Lifecycle state of one plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Running {
        pid: u32,
    },
    /// Waiting to be restarted.
    Backoff,
    /// Exited with code 0; not restarted.
    Done,
    /// Too many consecutive failures, or it could not be started.
    Failed(String),
    Stopped,
    /// Not started yet: a plugin in its `after` is not ready.
    Waiting,
}

/// Snapshot for status queries and tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub name: String,
    pub state: State,
    pub restarts: u32,
    pub last_exit: Option<Exit>,
}

struct Slot {
    loaded: Loaded,
    prepared: Prepared,
    state: State,
    /// Main pid (= process group id) while running.
    pid: Option<Pid>,
    started: Instant,
    restart_at: Option<Instant>,
    failures: u32,
    restarts: u32,
    last_exit: Option<Exit>,
    oom_before: u64,
    /// Groups of exited instances whose leftovers are still being reaped.
    dead_groups: Vec<Pid>,
    /// Set by the control thread once the current instance said Hello.
    ready: Arc<AtomicBool>,
    /// A newly installed version on probation.
    trial: Option<Trial>,
    /// `restarts` when this version was loaded: the run file reports
    /// restarts of the version, not of the slot.
    restarts_at_load: u32,
    /// What the run file last said (state key) and when it was written.
    run_written: Option<(String, Instant)>,
    /// The running process is the manifest's `[init]` command.
    initializing: bool,
    /// Offset of the plugin's id in the subuid range.
    subid: Option<u32>,
    /// User and group the plugin runs as, when not the runtime's own.
    ids: Option<(u32, u32)>,
    /// It could not be started because of the disk (full, read-only): tried again every
    /// [`FULL_RETRY`] and not held against the plugin.
    disk_full: bool,
    /// `[init]` ended well, but the disk was too full to record it.
    init_unrecorded: bool,
    /// Since when it waits for its `after`.
    waiting_since: Option<Instant>,
    /// The installed slot's configuration stamp when it was last started:
    /// a new one restarts the plugin.
    config_stamp: Option<Vec<u8>>,
    /// The installed slot's restart stamp when it was last started:
    /// a new one restarts the plugin, whatever its state.
    restart_stamp: Option<Vec<u8>>,
}

/// How soon a start that failed on a full disk is tried again.
const FULL_RETRY: Duration = Duration::from_secs(5);

/// Name of the stamp the agent writes in a slot after changing its
/// configuration files (edgeslot_tool::fleet::CONFIG_STAMP).
pub const CONFIG_STAMP: &str = "config.stamp";
/// Name of the stamp the agent writes in a slot when the operator asks to
/// restart the plugin (edgeslot_tool::fleet::RESTART_STAMP).
pub const RESTART_STAMP: &str = "restart.stamp";
/// Folder of a slot's configuration files (a dot folder: install's
/// recovery removes other folders than versions); copied to
/// [`WORK_CONFIG_DIR`] in the plugin's work folder each time it starts.
pub const CONFIG_DIR: &str = ".config";
/// Where a plugin finds its configuration files, relative to its work
/// folder (where it starts).
pub const WORK_CONFIG_DIR: &str = "config";

/// The installed slot (crate::install) a plugin was loaded from, if it
/// was: the folder whose `current` is the plugin's folder.
fn installed_slot(l: &Loaded) -> Option<PathBuf> {
    let slot = l.dir().parent()?;
    let cur = crate::install::current_dir(slot)?;
    (fs::canonicalize(cur).ok()? == fs::canonicalize(l.dir()).ok()?).then(|| slot.to_path_buf())
}

fn config_stamp(l: &Loaded) -> Option<Vec<u8>> {
    fs::read(installed_slot(l)?.join(CONFIG_STAMP)).ok()
}

fn restart_stamp(l: &Loaded) -> Option<Vec<u8>> {
    fs::read(installed_slot(l)?.join(RESTART_STAMP)).ok()
}

/// In `<state-dir>/<name>/`: the `[init]` command has succeeded.
pub const INIT_DONE: &str = "init.done";

/// The run file is rewritten when the state changes, else at most this
/// often (for RSS).
pub const RUN_REFRESH: Duration = Duration::from_secs(60);

/// Whether a plugin others wait for (`after`) is ready: done (a one-shot
/// setup), or running its own program (not `[init]`) and then its
/// `ready_port` open, else its Hello said when it must say one.
fn slot_ready(s: &Slot) -> bool {
    let m = &s.loaded.manifest;
    match s.state {
        State::Done => true,
        State::Running { .. } if !s.initializing => match m.ready_port {
            Some(p) => std::net::TcpStream::connect_timeout(
                &([127, 0, 0, 1], p).into(),
                Duration::from_millis(50),
            )
            .is_ok(),
            None if m.health.ready_seconds > 0 => s.ready.load(Ordering::Relaxed),
            None => true,
        },
        _ => false,
    }
}

/// The run file's detail for a waiting plugin: what it waits for, how
/// long already and its limit.
fn self_waiting_for(s: &Slot) -> String {
    let m = &s.loaded.manifest;
    let secs = s.waiting_since.map_or(0, |t| t.elapsed().as_secs());
    match after_timeout(m) {
        Some(t) => format!(
            "waiting for {} ({secs} s of {} s)",
            m.after.join(", "),
            t.as_secs()
        ),
        None => format!("waiting for {} ({secs} s)", m.after.join(", ")),
    }
}

/// `after_timeout` as a duration; `None`: no limit.
fn after_timeout(m: &crate::manifest::Manifest) -> Option<Duration> {
    match m
        .after_timeout
        .unwrap_or(crate::manifest::AFTER_TIMEOUT_DEFAULT)
    {
        0 => None,
        s => Some(Duration::from_secs(u64::from(s))),
    }
}

/// Resident memory of `pid` in KiB (VmRSS), if it is still there.
fn rss_kb(pid: u32) -> Option<u64> {
    let s = fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    s.lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))?
        .trim()
        .trim_end_matches("kB")
        .trim()
        .parse()
        .ok()
}

/// Probation of a new version: if it is not healthy by its manifest's
/// [`Health`](crate::manifest::Health), `old` is restored.
struct Trial {
    since: Instant,
    restarts_before: u32,
    old: Loaded,
}

/// Points the slot's `current` back at `keep` (the version that runs) and
/// records why in the slot's status file; returns a log line.
fn back_to(slot_dir: &Path, keep: &Loaded, bad: &Path, event: &str, why: &str) -> String {
    let keep_dir = keep.file.parent().and_then(Path::file_name);
    let bad_ver = bad
        .parent()
        .and_then(Path::file_name)
        .map(|v| v.to_string_lossy().into_owned())
        .unwrap_or_default();
    let res = keep_dir
        .and_then(|v| v.to_str())
        .ok_or("version folder name".to_string())
        .and_then(|v| {
            crate::install::rollback(slot_dir, v)?;
            crate::install::write_status(slot_dir, event, &bad_ver, v, why)
        });
    match res {
        Ok(()) => format!(
            "{}: current -> {} ({event})",
            slot_dir.display(),
            keep.manifest.version
        ),
        Err(e) => format!("{}: cannot restore current: {e}", slot_dir.display()),
    }
}

pub struct Supervisor {
    cfg: Config,
    mode: Mode,
    bus: Arc<Bus>,
    devices: Arc<dyn DeviceProvider>,
    isolation: Isolation,
    slots: Vec<Slot>,
    /// Installed manifests that could not be applied (reported once).
    rejected: Vec<PathBuf>,
    /// New slots that did not start for want of disk space, and when they
    /// are tried again.
    later: Vec<(PathBuf, Instant)>,
}

impl Supervisor {
    /// Prepares state folders and limits; does not start anything yet.
    /// Returns the supervisor and any warnings (e.g. the limit fallback).
    pub fn new(cfg: Config, plugins: Vec<Loaded>) -> io::Result<(Self, Vec<String>)> {
        Self::with_devices(cfg, plugins, Arc::new(KernelDevices))
    }

    /// Like [`new`](Self::new) with a custom device provider (e.g. fakes).
    pub fn with_devices(
        cfg: Config,
        plugins: Vec<Loaded>,
        devices: Arc<dyn DeviceProvider>,
    ) -> io::Result<(Self, Vec<String>)> {
        protect_from_oom_killer();
        let (errors, _) = crate::manifest::validate_set(&plugins);
        if !errors.is_empty() {
            let list: Vec<String> = errors.iter().map(ToString::to_string).collect();
            return Err(io::Error::new(io::ErrorKind::InvalidInput, list.join("; ")));
        }
        let mut warnings = Vec::new();
        let isolation = Isolation {
            dev_hidden: cfg.hide_dev
                && {
                    // Not root: in a user namespace of each child's own.
                    let ok = probe_mount_namespace() || userns_dev_ok();
                    if !ok {
                        warnings.push(
                        "cannot create mount namespaces (needs root/CAP_SYS_ADMIN, or user namespaces that may mount); plugins can see /dev"
                            .to_string(),
                    );
                    }
                    ok
                },
            uid: match cfg.run_as {
                RunAs::Same => None,
                RunAs::User { uid, .. } => Some(uid),
                RunAs::Auto => rustix::process::getuid().is_root().then_some(NOBODY),
            },
            sandbox: if cfg.sandbox {
                crate::sandbox::probe()
            } else {
                crate::sandbox::Support::default()
            },
            netns: cfg.sandbox && probe_net_namespace(),
            subids: None,
            own_ids: None,
        };
        let mut isolation = isolation;
        if rustix::process::geteuid().is_root() && cfg.run_as == RunAs::Auto {
            isolation.own_ids = Some(ROOT_IDS);
            isolation.uid = Some(ROOT_IDS.uid.0);
        }
        if !rustix::process::geteuid().is_root() && cfg.run_as == RunAs::Auto {
            match crate::subids::usable() {
                Ok(ids) => isolation.subids = Some(ids),
                Err(e) => warnings.push(format!(
                    "plugins run as the runtime's user, not one each ({e})"
                )),
            }
        }
        if cfg.sandbox {
            let s = isolation.sandbox;
            if s.landlock_abi == 0 {
                warnings.push("Landlock unavailable: plugins can read and write any file their user can (strict plugins will not start)".into());
            }
            if !s.seccomp {
                warnings.push(
                    "seccomp unavailable: no system call filter (strict plugins will not start)"
                        .into(),
                );
            }
        }
        // Orphans of plugins are re-parented to us, so we can reap them.
        if let Err(e) = rustix::process::set_child_subreaper(Some(rustix::process::getpid())) {
            warnings.push(format!("cannot become child subreaper: {e}"));
        }
        let wants_limits = plugins.iter().any(|l| {
            l.manifest.limits.memory_mb.is_some() || l.manifest.limits.cpu_percent.is_some()
        });
        let (mode, why) = if wants_limits {
            limits::detect(cfg.cgroup)
        } else {
            (Mode::Rlimit, None)
        };
        if let Some(why) = why {
            warnings.push(format!(
                "cgroup v2 unavailable ({why}); memory limited with RLIMIT_DATA, cpu limits not enforced"
            ));
        }
        let bus = Arc::new(Bus::from_manifests(&plugins)?);
        let mut sup = Self {
            cfg,
            mode,
            bus,
            devices,
            isolation,
            slots: Vec::new(),
            rejected: Vec::new(),
            later: Vec::new(),
        };
        for loaded in plugins {
            let slot = sup.new_slot(loaded)?;
            sup.slots.push(slot);
        }
        Ok((sup, warnings))
    }

    /// State folder and limits for a plugin that is not started yet.
    fn new_slot(&self, loaded: Loaded) -> io::Result<Slot> {
        let name = loaded.manifest.name.clone();
        let work = self.cfg.state_dir.join(&name).join("work");
        fs::create_dir_all(&work)?;
        let ids = match (self.isolation.own_ids, self.isolation.uid) {
            (Some(own), _) => {
                let off = crate::subids::assign(&self.cfg.state_dir, &name, &own)?;
                Some(own.ids(off))
            }
            (None, Some(uid)) => Some((uid, run_as_gid(self.cfg.run_as))),
            (None, None) => None,
        };
        if let Some((uid, gid)) = ids {
            give_tree(&work, uid, gid)?;
        }
        let subid = self
            .isolation
            .subids
            .map(|ids| crate::subids::assign(&self.cfg.state_dir, &name, &ids))
            .transpose()?;
        let prepared = limits::prepare(&self.mode, &name, &loaded.manifest.limits)
            .map_err(|e| io::Error::other(format!("{name}: limits: {e}")))?;
        Ok(Slot {
            loaded,
            prepared,
            state: State::Stopped,
            pid: None,
            started: Instant::now(),
            restart_at: None,
            failures: 0,
            restarts: 0,
            last_exit: None,
            oom_before: 0,
            dead_groups: Vec::new(),
            ready: Arc::default(),
            trial: None,
            restarts_at_load: 0,
            run_written: None,
            initializing: false,
            disk_full: false,
            init_unrecorded: false,
            subid,
            ids,
            waiting_since: None,
            config_stamp: None,
            restart_stamp: None,
        })
    }

    /// Whether `l` can join the running set in place of slot `skip`:
    /// cross-manifest checks, and its topics that exist must keep their
    /// record size (shared rings cannot be resized under readers). New
    /// topics are created when `l` is applied.
    fn compatible(&self, l: &Loaded, skip: Option<usize>) -> Result<(), String> {
        let mut set: Vec<Loaded> = (0..self.slots.len())
            .filter(|i| Some(*i) != skip)
            .map(|i| self.slots[i].loaded.clone())
            .collect();
        set.push(l.clone());
        let (errors, _) = crate::manifest::validate_set(&set);
        if !errors.is_empty() {
            let list: Vec<String> = errors.iter().map(ToString::to_string).collect();
            return Err(list.join("; "));
        }
        self.bus.check(l)
    }

    /// Stops plugin `name` and starts `l` (its new version) in its place;
    /// other plugins are not touched. Refused, with the old version left
    /// running, if `l` is not [compatible](Self::compatible).
    pub fn replace(&mut self, l: Loaded) -> Result<(), String> {
        let i = self
            .slots
            .iter()
            .position(|s| s.loaded.manifest.name == l.manifest.name)
            .ok_or(format!("no plugin {}", l.manifest.name))?;
        self.compatible(&l, Some(i))?;
        self.bus.add_manifest(&l)?;
        let prepared = limits::prepare(&self.mode, &l.manifest.name, &l.manifest.limits)
            .map_err(|e| format!("{}: limits: {e}", l.manifest.name))?;
        self.stop(i);
        let s = &mut self.slots[i];
        s.loaded = l;
        s.prepared = prepared;
        s.failures = 0;
        s.last_exit = None;
        s.trial = None;
        s.restarts_at_load = s.restarts;
        self.start(i);
        Ok(())
    }

    /// Adds and starts a plugin that is not running yet.
    pub fn add(&mut self, l: Loaded) -> Result<(), String> {
        self.compatible(&l, None)?;
        self.bus.add_manifest(&l)?;
        let slot = self.new_slot(l).map_err(|e| e.to_string())?;
        self.slots.push(slot);
        self.start(self.slots.len() - 1);
        Ok(())
    }

    /// Stops and starts a plugin because it was asked for: the end of the old
    /// process is no failure, and a version on probation starts it anew.
    fn restart(&mut self, i: usize) {
        self.stop(i);
        let s = &mut self.slots[i];
        s.failures = 0;
        s.last_exit = None;
        if let Some(t) = s.trial.as_mut() {
            t.since = Instant::now();
        }
        self.start(i);
    }

    /// Stops one plugin: SIGTERM to its group, SIGKILL after the grace
    /// period; leftovers are reaped by [`tick`](Self::tick).
    fn stop(&mut self, i: usize) {
        let grace = self.cfg.stop_grace;
        let s = &mut self.slots[i];
        s.restart_at = None;
        if let Some(pid) = s.pid.take() {
            let _ = rustix::process::kill_process_group(pid, Signal::TERM);
            let deadline = Instant::now() + grace;
            while Instant::now() < deadline {
                if let Some(exit) = reap_group(pid, Some(pid)).flatten() {
                    let exit = classify(s, exit);
                    s.last_exit = Some(exit);
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            let _ = rustix::process::kill_process_group(pid, Signal::KILL);
            s.dead_groups.push(pid);
        }
        s.state = State::Stopped;
    }

    /// Follows installed slots (crate::install) under `dir`: a slot whose
    /// `current` now names another version is restarted on it, on
    /// probation (see [`check_trials`](Self::check_trials)); a new slot is
    /// started. A version that cannot be applied is reported once and the
    /// running one is kept, with `current` pointed back at it. Returns what
    /// happened, for the log.
    pub fn sync_installed(&mut self, dir: &Path) -> Vec<String> {
        let mut out = self.check_trials();
        let Ok(entries) = fs::read_dir(dir) else {
            return out;
        };
        for e in entries.flatten() {
            let Ok(slot_dir) = fs::canonicalize(e.path()) else {
                continue;
            };
            let Some(cur) = crate::install::current_dir(&slot_dir) else {
                continue;
            };
            let Ok(file) = fs::canonicalize(cur.join(crate::manifest::MANIFEST_FILE)) else {
                continue;
            };
            if let Some(i) = self.slots.iter().position(|s| s.loaded.file == file) {
                // Same version: restart it when asked to, even when it is
                // waiting to be restarted or gave up after failures.
                let asked = restart_stamp(&self.slots[i].loaded);
                if asked.is_some() && asked != self.slots[i].restart_stamp {
                    self.restart(i);
                    self.slots[i].restart_stamp = asked;
                    out.push(format!(
                        "{}: restart requested, restarted",
                        self.slots[i].loaded.manifest.name
                    ));
                    continue;
                }
                // Restart it when its configuration changed: also one
                // waiting to be restarted or that gave up after crashes (a
                // configuration rolled back is the fix).
                let stamp = config_stamp(&self.slots[i].loaded);
                let down = matches!(self.slots[i].state, State::Backoff | State::Failed(_));
                if stamp != self.slots[i].config_stamp && (self.slots[i].pid.is_some() || down) {
                    self.restart(i);
                    out.push(format!(
                        "{}: configuration changed, restarted",
                        self.slots[i].loaded.manifest.name
                    ));
                }
                continue;
            }
            self.later.retain(|(_, t)| Instant::now() < *t);
            if self.rejected.contains(&file) || self.later.iter().any(|(f, _)| *f == file) {
                continue;
            }
            // The plugin now running from this slot, if any.
            let running = self
                .slots
                .iter()
                .position(|s| s.loaded.file.parent().and_then(Path::parent) == Some(&slot_dir));
            let res = crate::manifest::load(&file)
                .map_err(|d| {
                    d.iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join("; ")
                })
                .and_then(|l| {
                    let version = l.manifest.version.clone();
                    match running {
                        Some(i) if self.slots[i].loaded.manifest.name == l.manifest.name => {
                            let before = self.slots[i].loaded.clone();
                            self.replace(l)?;
                            let s = &mut self.slots[i];
                            s.trial = Some(Trial {
                                since: Instant::now(),
                                restarts_before: s.restarts,
                                old: before.clone(),
                            });
                            Ok(format!(
                                "{}: {} -> {version} (on probation)",
                                before.manifest.name, before.manifest.version
                            ))
                        }
                        Some(_) => Err("the plugin name changed".to_string()),
                        None => self
                            .add(l)
                            .map(|()| format!("{}: started {version}", slot_dir.display())),
                    }
                });
            match res {
                Ok(msg) => out.push(msg),
                Err(err) => {
                    out.push(format!("{}: not applied: {err}", file.display()));
                    if let Some(i) = running {
                        let keep = self.slots[i].loaded.clone();
                        out.push(back_to(&slot_dir, &keep, &file, "not_applied", &err));
                    }
                    if running.is_none() && crate::install::disk_error(&err, &slot_dir) {
                        // Its folders did not fit: tried again.
                        self.later.push((file, Instant::now() + FULL_RETRY));
                    } else {
                        self.rejected.push(file);
                    }
                }
            }
        }
        out
    }

    /// Ends probations: a new version that crashed, or did not say Hello
    /// within `health.ready_seconds`, is replaced by the version it
    /// replaced (also on disk); one that ran `health.stable_seconds` is kept.
    pub fn check_trials(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        for i in 0..self.slots.len() {
            if self.slots[i].disk_full {
                // Not the version's fault: its probation waits for space.
                if let Some(t) = self.slots[i].trial.as_mut() {
                    t.since = Instant::now();
                }
                continue;
            }
            let s = &self.slots[i];
            let Some(t) = &s.trial else { continue };
            let h = &s.loaded.manifest.health;
            let age = t.since.elapsed();
            let ready = s.ready.load(Ordering::Relaxed);
            let crashed = s.restarts > t.restarts_before
                || matches!(s.state, State::Backoff | State::Failed(_))
                || s.last_exit.is_some_and(Exit::is_failure);
            let late =
                h.ready_seconds > 0 && !ready && age >= Duration::from_secs(h.ready_seconds.into());
            let file = s.loaded.file.clone();
            let slot_dir = file.parent().and_then(Path::parent).map(Path::to_path_buf);
            if crashed || late {
                let why = if crashed {
                    format!("crashed ({:?})", s.last_exit)
                } else {
                    format!("no Hello within {} s", h.ready_seconds)
                };
                let old = self.slots[i].trial.take().expect("on trial").old;
                let version = self.slots[i].loaded.manifest.version.clone();
                if let Some(d) = &slot_dir {
                    out.push(back_to(d, &old, &file, "rolled_back", &why));
                }
                match self.replace(old) {
                    Ok(()) => out.push(format!(
                        "{}: {version} {why}; rolled back to {}",
                        self.slots[i].loaded.manifest.name, self.slots[i].loaded.manifest.version
                    )),
                    Err(e) => out.push(format!("rollback failed: {e}")),
                }
                // A rolled-back version is not tried again until reinstalled.
                self.rejected.push(file);
            } else if age >= Duration::from_secs(h.stable_seconds.into())
                && (h.ready_seconds == 0 || ready)
            {
                let s = &mut self.slots[i];
                s.trial = None;
                if let Some(d) = &slot_dir {
                    let v = &s.loaded.manifest.version;
                    let _ = crate::install::write_status(d, "ok", v, v, "healthy");
                }
                out.push(format!(
                    "{}: {} healthy, kept",
                    s.loaded.manifest.name, s.loaded.manifest.version
                ));
            }
        }
        out
    }

    pub fn limit_mode(&self) -> &Mode {
        &self.mode
    }

    /// The topic registry (e.g. to watch a topic from the runtime side).
    pub fn bus(&self) -> &Bus {
        &self.bus
    }

    pub fn isolation(&self) -> Isolation {
        self.isolation
    }

    /// Starts every plugin; one with `after` waits until those are ready.
    pub fn start_all(&mut self) {
        for i in 0..self.slots.len() {
            self.start(i);
        }
    }

    /// Spawns plugin `i` when the plugins in its `after` are ready, else
    /// marks it waiting ([`tick`](Self::tick) starts it later).
    fn start(&mut self, i: usize) {
        if self.deps_ready(i) {
            self.spawn(i);
        } else {
            self.slots[i].state = State::Waiting;
            self.slots[i].waiting_since = Some(Instant::now());
        }
    }

    fn deps_ready(&self, i: usize) -> bool {
        self.slots[i].loaded.manifest.after.iter().all(|a| {
            self.slots
                .iter()
                .find(|s| s.loaded.manifest.name == *a)
                .is_some_and(slot_ready)
        })
    }

    /// Plugin log file.
    pub fn log_path(&self, name: &str) -> PathBuf {
        self.cfg.state_dir.join(name).join("plugin.log")
    }

    fn spawn(&mut self, i: usize) {
        let init_done = self.init_done_path(i);
        if self.slots[i].init_unrecorded && !self.record_init(i, &init_done) {
            return;
        }
        let slot = &mut self.slots[i];
        slot.ready = Arc::default();
        slot.initializing = slot.loaded.manifest.init.is_some() && !init_done.exists();
        slot.config_stamp = config_stamp(&slot.loaded);
        slot.restart_stamp = restart_stamp(&slot.loaded);
        let env = SpawnEnv {
            cfg: &self.cfg,
            bus: &self.bus,
            devices: self.devices.as_ref(),
            isolation: self.isolation,
        };
        match spawn_plugin(&env, slot, slot.initializing) {
            Ok(pid) => {
                slot.pid = Some(pid);
                slot.disk_full = false;
                slot.started = Instant::now();
                slot.oom_before = limits::oom_kills(&slot.prepared);
                slot.state = State::Running {
                    pid: pid.as_raw_nonzero().get() as u32,
                };
            }
            Err(e) => {
                slot.pid = None;
                not_started(slot, "cannot start", &e);
            }
        }
    }

    /// Marks the plugin initialised; false (and tried again when the disk
    /// is full) when that could not be written.
    fn record_init(&mut self, i: usize, done: &Path) -> bool {
        let r = fs::write(done, b"");
        let slot = &mut self.slots[i];
        slot.init_unrecorded = r.is_err();
        if let Err(e) = r {
            not_started(slot, &format!("cannot record init: {}", done.display()), &e);
            return false;
        }
        true
    }

    fn init_done_path(&self, i: usize) -> PathBuf {
        self.cfg
            .state_dir
            .join(&self.slots[i].loaded.manifest.name)
            .join(INIT_DONE)
    }

    /// Reaps exited processes and restarts due plugins. Call periodically.
    pub fn tick(&mut self) {
        let now = Instant::now();
        for i in 0..self.slots.len() {
            let slot = &mut self.slots[i];
            slot.dead_groups.retain(|g| reap_group(*g, None).is_some());
            if let Some(pid) = slot.pid {
                if let Some(exit) = reap_group(pid, Some(pid)).flatten() {
                    let exit = classify(slot, exit);
                    self.on_exit(i, exit);
                } else if slot.failures > 0 && now - slot.started >= self.cfg.stable_after {
                    slot.failures = 0;
                }
            }
            if self.slots[i].state == State::Waiting {
                let s = &self.slots[i];
                let timed_out = after_timeout(&s.loaded.manifest)
                    .zip(s.waiting_since)
                    .is_some_and(|(t, since)| now - since >= t);
                if self.deps_ready(i) {
                    self.spawn(i);
                } else if timed_out {
                    let m = &self.slots[i].loaded.manifest;
                    let late: Vec<&str> = m
                        .after
                        .iter()
                        .filter(|a| {
                            !self
                                .slots
                                .iter()
                                .find(|x| x.loaded.manifest.name == **a)
                                .is_some_and(slot_ready)
                        })
                        .map(String::as_str)
                        .collect();
                    eprintln!(
                        "edgeslotd: warning: {}: {} not ready after {} s (after_timeout); starting anyway",
                        m.name,
                        late.join(", "),
                        m.after_timeout.unwrap_or(crate::manifest::AFTER_TIMEOUT_DEFAULT)
                    );
                    self.spawn(i);
                }
            }
            let slot = &mut self.slots[i];
            if slot.state == State::Backoff && slot.restart_at.is_some_and(|t| now >= t) {
                slot.restart_at = None;
                if !slot.disk_full {
                    slot.restarts += 1;
                }
                self.spawn(i);
            }
        }
    }

    fn on_exit(&mut self, i: usize, exit: Exit) {
        let cfg = &self.cfg;
        let slot = &mut self.slots[i];
        let pid = slot.pid.take().expect("running slot has a pid");
        // The plugin is its process group: clear out anything it left behind.
        let _ = rustix::process::kill_process_group(pid, Signal::KILL);
        slot.dead_groups.push(pid);
        slot.last_exit = Some(exit);
        if std::mem::take(&mut slot.initializing) && !exit.is_failure() {
            // Initialised: record it, then start the plugin itself.
            let done = self.init_done_path(i);
            if self.record_init(i, &done) {
                self.spawn(i);
            }
            return;
        }
        if !exit.is_failure() {
            slot.state = State::Done;
            return;
        }
        slot.failures += 1;
        if slot.failures >= cfg.max_failures {
            slot.state = State::Failed(format!(
                "{} consecutive failures, last: {exit:?}",
                slot.failures
            ));
            return;
        }
        let shift = (slot.failures - 1).min(16);
        let delay = (cfg.backoff_initial * (1u32 << shift)).min(cfg.backoff_max);
        slot.restart_at = Some(Instant::now() + delay);
        slot.state = State::Backoff;
    }

    /// Writes [`crate::install::RUN_FILE`] into the slot folder of each
    /// installed plugin (one with a `current` link): state, restarts of this
    /// version, last exit, RSS of the main process, start time. Written when
    /// any of these but RSS changed, else every [`RUN_REFRESH`].
    pub fn write_run_files(&mut self) {
        let now = Instant::now();
        let unix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        for s in &mut self.slots {
            let Some(slot_dir) = s.loaded.file.parent().and_then(Path::parent) else {
                continue;
            };
            if crate::install::current_dir(slot_dir).is_none() {
                continue;
            }
            let restarts = s.restarts - s.restarts_at_load;
            // A waiting plugin's detail counts seconds: rewrite every 5 s.
            let waited = match s.state {
                State::Waiting => s.waiting_since.map_or(0, |t| t.elapsed().as_secs() / 5),
                _ => 0,
            };
            let key = format!(
                "{:?} {restarts} {:?} {} {waited}",
                s.state, s.last_exit, s.loaded.manifest.version
            );
            if s.run_written
                .as_ref()
                .is_some_and(|(k, t)| *k == key && now - *t < RUN_REFRESH)
            {
                continue;
            }
            let (state, detail) = match &s.state {
                State::Running { .. } => ("running", String::new()),
                State::Backoff if s.disk_full => {
                    ("backoff", "the disk is full or read-only".into())
                }
                State::Backoff => ("backoff", String::new()),
                State::Done => ("done", String::new()),
                State::Failed(why) => ("failed", why.clone()),
                State::Stopped => ("stopped", String::new()),
                State::Waiting => ("waiting", self_waiting_for(s)),
            };
            let pid = s.pid.map(|p| p.as_raw_nonzero().get() as u32);
            let opt = |v: Option<String>| v.unwrap_or_else(|| "null".into());
            let last_exit = s.last_exit.map(|e| match e {
                Exit::Code(c) => format!("\"code {c}\""),
                Exit::Signal(n) => format!("\"signal {n}\""),
                Exit::OutOfMemory => "\"oom\"".into(),
            });
            let up = s.pid.map(|_| (now - s.started).as_secs());
            let text = format!(
                "{{\"version\": {}, \"state\": \"{state}\", \"detail\": {}, \"pid\": {}, \"restarts\": {restarts}, \"restarts_total\": {}, \"last_exit\": {}, \"rss_kb\": {}, \"started_unix\": {}, \"unix_time\": {unix}}}\n",
                crate::install::json_str(&s.loaded.manifest.version),
                crate::install::json_str(&detail),
                opt(pid.map(|p| p.to_string())),
                s.restarts,
                opt(last_exit),
                opt(pid.and_then(rss_kb).map(|k| k.to_string())),
                opt(up.map(|u| unix.saturating_sub(u).to_string())), // a clock set back
            );
            if crate::install::write_run(slot_dir, &text).is_ok() {
                s.run_written = Some((key, now));
            }
        }
    }

    pub fn status(&self) -> Vec<Status> {
        self.slots
            .iter()
            .map(|s| Status {
                name: s.loaded.manifest.name.clone(),
                state: s.state.clone(),
                restarts: s.restarts,
                last_exit: s.last_exit,
            })
            .collect()
    }

    /// SIGTERM to every plugin group, SIGKILL after the grace period, then
    /// reaps everything. Leaves no plugin process behind.
    pub fn shutdown(&mut self) {
        for s in &mut self.slots {
            s.restart_at = None;
            if let Some(pid) = s.pid {
                let _ = rustix::process::kill_process_group(pid, Signal::TERM);
            }
        }
        let deadline = Instant::now() + self.cfg.stop_grace;
        while Instant::now() < deadline && self.slots.iter().any(|s| s.pid.is_some()) {
            for s in &mut self.slots {
                if let Some(pid) = s.pid {
                    if let Some(exit) = reap_group(pid, Some(pid)).flatten() {
                        s.last_exit = Some(classify(s, exit));
                        s.dead_groups.push(pid);
                        s.pid = None;
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        for s in &mut self.slots {
            if let Some(pid) = s.pid.take() {
                s.dead_groups.push(pid);
            }
            s.state = State::Stopped;
            for g in std::mem::take(&mut s.dead_groups) {
                let _ = rustix::process::kill_process_group(g, Signal::KILL);
                while reap_group_blocking(g) {}
            }
        }
    }
}

impl Drop for Supervisor {
    fn drop(&mut self) {
        if self
            .slots
            .iter()
            .any(|s| s.pid.is_some() || !s.dead_groups.is_empty())
        {
            self.cfg.stop_grace = Duration::ZERO;
            self.shutdown();
        }
    }
}

fn classify(slot: &Slot, exit: Exit) -> Exit {
    if limits::oom_kills(&slot.prepared) > slot.oom_before {
        Exit::OutOfMemory
    } else {
        exit
    }
}

/// Reaps whatever has exited in group `pgid` without blocking.
/// Returns `None` when the group has no children left, otherwise
/// `Some(exit of main)` (inner `None` if `main` has not exited).
fn reap_group(pgid: Pid, main: Option<Pid>) -> Option<Option<Exit>> {
    let mut main_exit = None;
    loop {
        match rustix::process::waitpgid(pgid, WaitOptions::NOHANG) {
            Ok(Some((pid, st))) => {
                if Some(pid) == main {
                    main_exit = Some(match st.terminating_signal() {
                        Some(sig) => Exit::Signal(sig),
                        None => Exit::Code(st.exit_status().unwrap_or(-1)),
                    });
                }
            }
            Ok(None) => return Some(main_exit),
            Err(rustix::io::Errno::INTR) => {}
            // ECHILD: nothing of ours is left in this group.
            Err(_) => return main_exit.map(Some),
        }
    }
}

/// Blocks until one member of `pgid` is reaped; false when none are left.
fn reap_group_blocking(pgid: Pid) -> bool {
    loop {
        match rustix::process::waitpgid(pgid, WaitOptions::empty()) {
            Ok(_) => return true,
            Err(rustix::io::Errno::INTR) => {}
            Err(_) => return false,
        }
    }
}

/// oom_score_adj of plugins: under system-wide memory pressure the kernel
/// kills a plugin (which is restarted) before the runtime or other programs.
pub const PLUGIN_OOM_SCORE_ADJ: &[u8] = b"500";
/// oom_score_adj the runtime asks for itself; lowering needs
/// CAP_SYS_RESOURCE, so without it the runtime keeps its inherited value.
const RUNTIME_OOM_SCORE_ADJ: &str = "-500";

fn protect_from_oom_killer() {
    let _ = fs::write("/proc/self/oom_score_adj", RUNTIME_OOM_SCORE_ADJ);
}

const PLUGIN_PATH: &str = "/usr/local/bin:/usr/bin:/bin";

/// Sets close-on-exec on every fd of this process above stderr. Fds the
/// runtime itself inherited without the flag (e.g. a parent's jobserver
/// pipe) would otherwise leak into every plugin. Our own fds already have it.
fn mark_inherited_cloexec() {
    let Ok(dir) = fs::read_dir("/proc/self/fd") else {
        return;
    };
    let fds: Vec<i32> = dir
        .filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok())
        .filter(|fd| *fd > 2)
        .collect();
    for fd in fds {
        set_cloexec(fd);
    }
}

#[allow(unsafe_code)]
fn set_cloexec(fd: i32) {
    // SAFETY: only borrowed for one fcntl; if the fd was closed in the
    // meantime the call fails with EBADF and nothing happens.
    let fd = unsafe { std::os::fd::BorrowedFd::borrow_raw(fd) };
    if let Ok(flags) = rustix::io::fcntl_getfd(fd) {
        let _ = rustix::io::fcntl_setfd(fd, flags | rustix::io::FdFlags::CLOEXEC);
    }
}

const NOBODY: u32 = 65534;

/// Ids a root runtime gives its plugins, one user and group each (offset
/// kept in `<state>/<name>/subid`). Above the 16-bit ids of the user
/// database and systemd's dynamic users, below its container range
/// (524288...) and well below 2^31.
pub const ROOT_IDS: crate::subids::SubIds = crate::subids::SubIds {
    uid: (0x0004_0000, 0x0001_0000),
    gid: (0x0004_0000, 0x0001_0000),
    tools: "",
};

/// Gives `dir` and everything under it to `uid:gid`, unless `dir` already
/// belongs to them (a state folder of a plugin that ran as another user
/// before, e.g. `nobody` in early versions). Walks by descriptor with
/// `O_NOFOLLOW`: a link the plugin left (or swaps in) is changed itself,
/// never followed out of the folder.
fn give_tree(dir: &Path, uid: u32, gid: u32) -> io::Result<()> {
    use rustix::fs::{AtFlags, Mode, OFlags};
    let ids = (
        Some(rustix::process::Uid::from_raw(uid)),
        Some(rustix::process::Gid::from_raw(gid)),
    );
    let flags =
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let top = rustix::fs::open(dir, flags, Mode::empty())?;
    let st = rustix::fs::fstat(&top)?;
    if st.st_uid == uid && st.st_gid == gid {
        return Ok(());
    }
    fn walk(
        d: &std::os::fd::OwnedFd,
        ids: (Option<Uid>, Option<Gid>),
        flags: OFlags,
    ) -> io::Result<()> {
        rustix::fs::fchown(d, ids.0, ids.1)?;
        for e in rustix::fs::Dir::read_from(d)? {
            let e = e?;
            let name = e.file_name();
            if name == c"." || name == c".." {
                continue;
            }
            match rustix::fs::openat(d, name, flags, Mode::empty()) {
                Ok(sub) => walk(&sub, ids, flags)?,
                // Not a folder (or a link to one): change the entry itself.
                Err(rustix::io::Errno::NOTDIR | rustix::io::Errno::LOOP) => {
                    rustix::fs::chownat(d, name, ids.0, ids.1, AtFlags::SYMLINK_NOFOLLOW)?
                }
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    }
    use rustix::process::{Gid, Uid};
    walk(&top, ids, flags)
}

fn run_as_gid(r: RunAs) -> u32 {
    match r {
        RunAs::User { gid, .. } => gid,
        _ => NOBODY,
    }
}

struct SpawnEnv<'a> {
    cfg: &'a Config,
    bus: &'a Arc<Bus>,
    devices: &'a dyn DeviceProvider,
    isolation: Isolation,
}

/// Starts the plugin, or with `init` its `[init]` command (same sandbox,
/// user, env and work folder).
/// A plugin that did not start: a full disk passes, so it is tried again;
/// anything else needs someone.
fn not_started(slot: &mut Slot, what: &str, e: &io::Error) {
    let why = format!("{what}: {e}");
    if !crate::install::disk_error(&why, slot.loaded.dir()) {
        slot.disk_full = false;
        slot.state = State::Failed(why);
        return;
    }
    if !slot.disk_full {
        eprintln!(
            "edgeslotd: {}: {why}; tried again every {} s",
            slot.loaded.manifest.name,
            FULL_RETRY.as_secs()
        );
    }
    slot.disk_full = true;
    slot.state = State::Backoff;
    slot.restart_at = Some(Instant::now() + FULL_RETRY);
}

fn spawn_plugin(env: &SpawnEnv<'_>, slot: &Slot, init: bool) -> io::Result<Pid> {
    let (cfg, bus) = (env.cfg, env.bus);
    let m = &slot.loaded.manifest;
    // Devices first: if one is missing the plugin does not start.
    let opened = devices::open_all(env.devices, &m.needs)?;
    mark_inherited_cloexec();
    let dir = cfg.state_dir.join(&m.name);
    let work = dir.join("work");
    let log = RotatingLog::open(&dir.join("plugin.log"), cfg.log_max_bytes)?;
    let (rd, wr) = rustix::pipe::pipe_with(rustix::pipe::PipeFlags::CLOEXEC)?;
    let wr2 = wr.try_clone()?;
    // The plugin's user owns its output pipe, so it can open it again by
    // name: /dev/stdout, /proc/self/fd/1, or an image's log file linked
    // there. A pipe is mode 0600, owned by its creator.
    if let Some((uid, gid)) = slot.ids {
        rustix::fs::fchown(
            &wr,
            Some(rustix::process::Uid::from_raw(uid)),
            Some(rustix::process::Gid::from_raw(gid)),
        )?;
    }
    // Control socket. Both ends stay close-on-exec in the runtime; only the
    // forked child clears the flag on its end (see `ChildSetup::run`), so a
    // concurrent spawn elsewhere can never inherit it.
    let owner = slot.ids;
    make_work_dirs(&work, &m.work_dirs, owner)?;
    copy_config(&work, &slot.loaded, owner)?;
    link_slot(&work, &std::path::absolute(slot.loaded.dir())?)?;
    // A plugin id of the subuid range: the runtime cannot chown to it, the
    // child does, in its user namespace (see `Handover`).
    let sub = env
        .isolation
        .subids
        .zip(slot.subid)
        .map(|(ids, off)| (ids, off, ids.ids(off)));
    let mounts = mount_plan(slot, &work, owner, sub.map(|s| s.2))?;
    let handover = match sub {
        Some((_, _, ids)) => Some(Handover::new(&work, m, ids, wr.try_clone()?)?),
        None => None,
    };
    let mut sandbox = sandbox_for(env, slot, &work, mounts.as_ref())?;
    // Ports a program opens by name (`serial.at`): bound into the private
    // /dev, readable and writable there only.
    let at: Vec<(&str, &str)> = m
        .needs
        .serial
        .iter()
        .filter_map(|s| s.at.as_deref().map(|a| (s.path.as_str(), a)))
        .collect();
    if !at.is_empty() && !env.isolation.dev_hidden {
        return Err(io::Error::other(
            "serial `at` needs a private /dev (root, or user namespaces that may mount)",
        ));
    }
    let mut dev_nodes = at
        .iter()
        .map(|(src, at)| DevNode::new(src, at))
        .collect::<io::Result<Vec<_>>>()?;
    // The engine socket: bound into the private /dev, where no
    // folder mode stands between the plugin and it; else its own path.
    let engine_env = match &m.needs.engine {
        Some(e) if env.isolation.dev_hidden => {
            dev_nodes.push(DevNode::new(e, crate::manifest::ENGINE_AT)?);
            Some(crate::manifest::ENGINE_AT.to_string())
        }
        other => other.clone(),
    };
    for (_, a) in &at {
        sandbox.mount_rules.push((
            CString::new(*a).map_err(io::Error::other)?,
            crate::sandbox::DEV_NODE_RIGHTS,
        ));
    }
    // A root runtime runs the plugin as another user: give it the group of
    // each such port (dialout), not the node's owner. Root's group never.
    let mut groups = Vec::new();
    if slot.ids.is_some() {
        for src in at.iter().map(|(s, _)| *s).chain(m.needs.engine.as_deref()) {
            let gid = rustix::fs::stat(src)
                .map_err(|e| io::Error::other(format!("{src}: {e}")))?
                .st_gid;
            let g = rustix::process::Gid::from_raw(gid);
            if gid != 0 && !groups.contains(&g) {
                groups.push(g);
            }
        }
    }
    let (rt_end, plugin_end) = edgeslot_proto::wire::pair()?;
    let control_fd = std::os::fd::AsRawFd::as_raw_fd(&plugin_end).to_string();

    // Absolute: the child changes into its work dir before exec, where a
    // manifest-relative path would no longer resolve.
    let (exec, args) = match (&m.init, init) {
        (Some(i), true) => (slot.loaded.path_of(&i.exec), &i.args),
        _ => (slot.loaded.exec_path(), &m.args),
    };
    let exec = std::path::absolute(exec)?;
    let env_values: Vec<String> = m.env.values().cloned().collect();
    let mut both = args.clone();
    both.extend(env_values);
    let mut both = expand_args(&both, slot.loaded.dir(), &exec)?;
    let env_values = both.split_off(args.len());
    let args = both;
    let mut cmd = Command::new(exec);
    cmd.args(&args)
        .env_clear()
        .envs(m.env.keys().zip(&env_values))
        .env("PATH", PLUGIN_PATH)
        .env("HOME", &work)
        .env("TMPDIR", &work)
        .env(edgeslot_proto::PLUGIN_NAME_ENV, &m.name)
        .env(edgeslot_proto::CONTROL_FD_ENV, control_fd)
        .envs(engine_env.iter().map(|e| (crate::manifest::ENGINE_ENV, e)))
        .envs((!m.fleet.preview.is_empty()).then(|| {
            (
                edgeslot_proto::PREVIEW_ENV,
                work.join(edgeslot_proto::PREVIEW_FILE),
            )
        }))
        .current_dir(&work)
        .stdin(Stdio::null())
        .stdout(Stdio::from(wr))
        .stderr(Stdio::from(wr2));
    let child_setup = ChildSetup {
        parent: rustix::process::getpid(),
        cgroup_procs: slot.prepared.cgroup_procs.clone(),
        data_limit: slot.prepared.data_limit,
        control: plugin_end,
        hide_dev: env.isolation.dev_hidden,
        ids: slot.ids.or(sub.map(|s| s.2)),
        new_netns: env.isolation.netns && m.needs.net == Net::None,
        bind_low: m.needs.bind_low_ports,
        dev_nodes,
        groups,
        userns: match sub {
            Some((ids, off, _)) => Some(UserNs::Mapped(crate::subids::map_helper(ids, off)?)),
            // A private /dev or mounts without root: a user namespace that
            // maps the runtime's own user only.
            None if !rustix::process::geteuid().is_root()
                && (mounts.is_some() || env.isolation.dev_hidden) =>
            {
                let (u, g) = userns_maps()?;
                Some(UserNs::Own(u, g))
            }
            None => None,
        },
        handover,
        mounts,
        sandbox,
    };
    child_setup.install(&mut cmd);
    // ETXTBSY: a moment after a program file is written, a process forked
    // meanwhile elsewhere may still hold it open for writing; retry briefly.
    let mut tries = 0;
    let child = loop {
        match cmd.spawn() {
            Err(e) if e.raw_os_error() == Some(libc::ETXTBSY) && tries < 50 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(10));
            }
            r => break r?,
        }
    };
    // `cmd` holds the pipe's write ends and the plugin's control end; drop
    // it so the logger sees EOF and the socket closes when the plugin dies.
    drop(cmd);
    let pid = Pid::from_child(&child);
    drop(child); // We reap by pid ourselves.
    let mut grants = Grants::from_manifest(m);
    grants.ready = Arc::clone(&slot.ready);
    let bus = Arc::clone(bus);
    std::thread::Builder::new()
        .name(format!("ctl-{}", m.name))
        .stack_size(64 * 1024)
        .spawn(move || {
            let name = grants.name.clone();
            if let Err(e) = control::serve(rt_end, grants, bus, opened) {
                eprintln!("edgeslotd: {name}: control channel: {e}");
            }
        })?;
    std::thread::Builder::new()
        .name(format!("log-{}", m.name))
        .stack_size(64 * 1024)
        .spawn(move || log.pump(fs::File::from(rd)))?;
    Ok(pid)
}

/// Everything the forked child does before `exec`.
struct ChildSetup {
    parent: Pid,
    cgroup_procs: Option<CString>,
    data_limit: Option<u64>,
    /// Plugin end of the control socket, kept open across exec.
    control: std::os::fd::OwnedFd,
    hide_dev: bool,
    /// (uid, gid) to switch to.
    ids: Option<(u32, u32)>,
    new_netns: bool,
    /// Keep CAP_NET_BIND_SERVICE across the uid change and exec.
    bind_low: bool,
    /// `[[mount]]`, applied in the child's mount namespace.
    mounts: Option<crate::mounts::Plan>,
    /// A runtime that is not root: a user namespace of the child's own.
    userns: Option<UserNs>,
    /// Folders and the output pipe given to the plugin's subuid there.
    handover: Option<Handover>,
    /// `serial` ports with `at`, put in the private /dev.
    dev_nodes: Vec<DevNode>,
    /// Supplementary groups after the uid change: the groups of those
    /// ports' nodes (a runtime running as root).
    groups: Vec<rustix::process::Gid>,
    sandbox: crate::sandbox::Prepared,
}

/// A device node bound into the private /dev: the host's `src` at
/// `target`, with the folders `dirs` made first.
struct DevNode {
    src: CString,
    target: CString,
    dirs: Vec<CString>,
}

impl DevNode {
    fn new(src: &str, at: &str) -> io::Result<Self> {
        let c = |p: &str| CString::new(p).map_err(io::Error::other);
        let mut dirs = Vec::new();
        let mut cur = String::from("/dev");
        let comps: Vec<&str> = at.trim_start_matches("/dev/").split('/').collect();
        for d in &comps[..comps.len().saturating_sub(1)] {
            cur = format!("{cur}/{d}");
            dirs.push(c(&cur)?);
        }
        Ok(DevNode {
            src: c(src)?,
            target: c(at)?,
            dirs,
        })
    }
}

impl ChildSetup {
    #[allow(unsafe_code)]
    fn install(self, cmd: &mut Command) {
        // SAFETY: the closure runs between fork and exec, where only
        // async-signal-safe operations are allowed. It performs raw syscalls
        // only (setsid, unshare, mount, open_tree, move_mount, mkdir, symlink,
        // prctl, getppid, fcntl, open, openat, read, write, close, fchown,
        // fchmod, setrlimit, set*id, capset) on data prepared before the
        // fork (C strings, descriptors, integers); it does not allocate or
        // take locks.
        unsafe {
            cmd.pre_exec(move || self.run());
        }
    }

    fn run(&self) -> io::Result<()> {
        use rustix::process::{Resource, Rlimit};
        rustix::process::setsid()?;
        // Raising the score needs no privilege; ignore a missing /proc.
        if let Ok(fd) = rustix::fs::open(
            c"/proc/self/oom_score_adj",
            rustix::fs::OFlags::WRONLY | rustix::fs::OFlags::CLOEXEC,
            rustix::fs::Mode::empty(),
        ) {
            let _ = rustix::io::write(&fd, PLUGIN_OOM_SCORE_ADJ);
        }
        if let Some(procs) = &self.cgroup_procs {
            let fd = rustix::fs::open(
                procs.as_c_str(),
                rustix::fs::OFlags::WRONLY | rustix::fs::OFlags::CLOEXEC,
                rustix::fs::Mode::empty(),
            )?;
            rustix::io::write(&fd, b"0")?;
        }
        if let Some(bytes) = self.data_limit {
            rustix::process::setrlimit(
                Resource::Data,
                Rlimit {
                    current: Some(bytes),
                    maximum: Some(bytes),
                },
            )?;
        }
        match &self.userns {
            Some(UserNs::Own(uid_map, gid_map)) => enter_userns(uid_map, gid_map)?,
            Some(UserNs::Mapped(ends)) => crate::subids::enter(ends)?,
            None => {}
        }
        if let Some(h) = &self.handover {
            h.give()?;
        }
        if self.hide_dev || self.mounts.is_some() {
            new_mount_ns()?;
        }
        if self.hide_dev {
            private_dev_mounts(&self.dev_nodes)?;
        }
        if let Some(p) = &self.mounts {
            p.apply()?;
        }
        if self.new_netns {
            // SAFETY: single-threaded child, as for the mount namespace.
            #[allow(unsafe_code)]
            unsafe {
                rustix::thread::unshare_unsafe(rustix::thread::UnshareFlags::NEWNET)?
            };
        }
        rustix::io::fcntl_setfd(&self.control, rustix::io::FdFlags::empty())?;
        if let Some((uid, gid)) = self.ids {
            // In the forked child there is a single thread, so the
            // thread-level calls change the whole process.
            if self.bind_low {
                // Keep the permitted set through setuid so one capability
                // can be put back below.
                rustix::thread::set_keep_capabilities(true)?;
            }
            rustix::thread::set_thread_groups(&self.groups)?;
            rustix::thread::set_thread_gid(rustix::process::Gid::from_raw(gid))?;
            rustix::thread::set_thread_uid(rustix::process::Uid::from_raw(uid))?;
            if self.bind_low {
                use rustix::thread::{CapabilitySet, CapabilitySets};
                let one = CapabilitySet::NET_BIND_SERVICE;
                rustix::thread::set_capabilities(
                    None,
                    CapabilitySets {
                        effective: one,
                        permitted: one,
                        inheritable: one,
                    },
                )?;
                // Ambient: survives exec of an unprivileged binary, also
                // under no_new_privs (the sandbox sets it last).
                rustix::thread::configure_capability_in_ambient_set(one, true)?;
                rustix::thread::set_keep_capabilities(false)?;
            }
        }
        // After the uid change: changing credentials clears PDEATHSIG.
        rustix::process::set_parent_process_death_signal(Some(Signal::KILL))?;
        // The runtime may have died before PDEATHSIG was armed.
        if rustix::process::getppid() != Some(self.parent) {
            return Err(io::Error::other("runtime exited"));
        }
        // Last: the seccomp filter forbids several of the calls above.
        self.sandbox.apply()
    }
}

/// How the child enters its user namespace.
enum UserNs {
    /// Only the runtime's user, mapped by the child itself: these uid_map
    /// and gid_map lines.
    Own(CString, CString),
    /// The runtime's user and the plugin's subuid, mapped by newuidmap.
    Mapped(crate::subids::ChildEnds),
}

/// What a plugin with an id of its own gets from the runtime's
/// user, in the child's user namespace: the work folder and the folders
/// the runtime made in it (owner the plugin, group the runtime, 0770, so
/// the runtime can still prepare them), and its output pipe.
struct Handover {
    work: CString,
    /// Each folder as its path components below `work`.
    dirs: Vec<Vec<CString>>,
    uid: u32,
    gid: u32,
    runtime_gid: u32,
    pipe: std::os::fd::OwnedFd,
}

impl Handover {
    fn new(
        work: &Path,
        m: &crate::manifest::Manifest,
        (uid, gid): (u32, u32),
        pipe: std::os::fd::OwnedFd,
    ) -> io::Result<Self> {
        use std::os::unix::ffi::OsStrExt;
        let c = |b: &[u8]| CString::new(b).map_err(io::Error::other);
        let mut dirs = Vec::new();
        let named = m
            .work_dirs
            .iter()
            .chain(m.mount.iter().filter_map(|x| x.work.as_ref()));
        for d in named {
            let parts: Vec<&str> = d.split('/').filter(|p| !p.is_empty()).collect();
            for n in 1..=parts.len() {
                let chain = parts[..n]
                    .iter()
                    .map(|p| c(p.as_bytes()))
                    .collect::<io::Result<Vec<_>>>()?;
                if !dirs.contains(&chain) {
                    dirs.push(chain);
                }
            }
        }
        Ok(Self {
            work: c(std::path::absolute(work)?.as_os_str().as_bytes())?,
            dirs,
            uid,
            gid,
            runtime_gid: rustix::process::getgid().as_raw(),
            pipe,
        })
    }

    /// In the child, inside the namespace: raw syscalls only.
    fn give(&self) -> io::Result<()> {
        use rustix::fs::{fchmod, fchown, open, openat, Gid, Mode, OFlags, Uid};
        let flags = OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::RDONLY;
        let (u, rg) = (Uid::from_raw(self.uid), Gid::from_raw(self.runtime_gid));
        let own = |fd: &std::os::fd::OwnedFd| -> io::Result<()> {
            fchown(fd, Some(u), Some(rg))?;
            fchmod(fd, Mode::from_raw_mode(0o770))?;
            Ok(())
        };
        let work = open(self.work.as_c_str(), flags, Mode::empty())?;
        own(&work)?;
        for chain in &self.dirs {
            let mut cur = openat(&work, chain[0].as_c_str(), flags, Mode::empty())?;
            for p in &chain[1..] {
                cur = openat(&cur, p.as_c_str(), flags, Mode::empty())?;
            }
            own(&cur)?;
        }
        // As for root: it may open its output again by name.
        fchown(&self.pipe, Some(u), Some(Gid::from_raw(self.gid)))?;
        Ok(())
    }
}

/// Device nodes every program may expect; everything else in /dev is gone.
const KEEP_DEV: [&std::ffi::CStr; 5] = [
    c"/dev/null",
    c"/dev/zero",
    c"/dev/full",
    c"/dev/random",
    c"/dev/urandom",
];

/// Runs in the forked child: new mount namespace with a tmpfs over /dev
/// holding only [`KEEP_DEV`], /dev/shm and the /dev/fd links.
fn private_dev() -> io::Result<()> {
    new_mount_ns()?;
    private_dev_mounts(&[])
}

/// `uid_map` and `gid_map` lines mapping the runtime's own user only.
fn userns_maps() -> io::Result<(CString, CString)> {
    let line = |id: u32| CString::new(format!("{id} {id} 1")).map_err(io::Error::other);
    Ok((
        line(rustix::process::getuid().as_raw())?,
        line(rustix::process::getgid().as_raw())?,
    ))
}

/// In the forked child: a user namespace of its own where only the
/// runtime's user is mapped. The child holds every capability there until
/// it execs the plugin, which then runs as that user without any.
#[allow(unsafe_code)]
fn enter_userns(uid_map: &std::ffi::CStr, gid_map: &std::ffi::CStr) -> io::Result<()> {
    use rustix::fs::{Mode, OFlags};
    // SAFETY: the child is single-threaded (a requirement of NEWUSER too).
    unsafe { rustix::thread::unshare_unsafe(rustix::thread::UnshareFlags::NEWUSER)? };
    for (file, text) in [
        (c"/proc/self/setgroups", c"deny"),
        (c"/proc/self/uid_map", uid_map),
        (c"/proc/self/gid_map", gid_map),
    ] {
        let fd = rustix::fs::open(file, OFlags::WRONLY | OFlags::CLOEXEC, Mode::empty())?;
        rustix::io::write(&fd, text.to_bytes())?;
    }
    Ok(())
}

/// In the forked child: a private mount namespace (nothing propagates back).
#[allow(unsafe_code)]
fn new_mount_ns() -> io::Result<()> {
    use rustix::mount::*;
    // SAFETY: the child is single-threaded, so unsharing the mount namespace
    // cannot surprise another thread.
    unsafe { rustix::thread::unshare_unsafe(rustix::thread::UnshareFlags::NEWNS)? };
    mount_change(
        c"/",
        MountPropagationFlags::REC | MountPropagationFlags::PRIVATE,
    )?;
    Ok(())
}

/// The /dev part of [`private_dev`], inside a namespace made already;
/// `nodes` are the ports with `serial.at`.
fn private_dev_mounts(nodes: &[DevNode]) -> io::Result<()> {
    use rustix::fs::{Mode, OFlags, CWD};
    use rustix::mount::*;
    let mut keep: [Option<std::os::fd::OwnedFd>; 5] = [None, None, None, None, None];
    for (slot, path) in keep.iter_mut().zip(KEEP_DEV) {
        *slot = open_tree(
            CWD,
            path,
            OpenTreeFlags::OPEN_TREE_CLONE | OpenTreeFlags::OPEN_TREE_CLOEXEC,
        )
        .ok();
    }
    // Copies of the declared ports, taken before the tmpfs hides them;
    // a missing port fails the start (as a missing device does).
    let mut ports: [Option<std::os::fd::OwnedFd>; crate::manifest::MAX_SERIAL_AT + 1] =
        Default::default();
    for (slot, n) in ports.iter_mut().zip(nodes) {
        *slot = Some(open_tree(
            CWD,
            n.src.as_c_str(),
            OpenTreeFlags::OPEN_TREE_CLONE | OpenTreeFlags::OPEN_TREE_CLOEXEC,
        )?);
    }
    mount(
        c"tmpfs",
        c"/dev",
        c"tmpfs",
        MountFlags::NOSUID | MountFlags::NOEXEC,
        c"mode=755,size=64k",
    )?;
    for (tree, path) in keep.iter().zip(KEEP_DEV) {
        if let Some(tree) = tree {
            drop(rustix::fs::open(
                path,
                OFlags::CREATE | OFlags::WRONLY | OFlags::CLOEXEC,
                Mode::from_raw_mode(0o666),
            )?);
            move_mount(
                tree,
                c"",
                CWD,
                path,
                MoveMountFlags::MOVE_MOUNT_F_EMPTY_PATH,
            )?;
        }
    }
    rustix::fs::mkdir(c"/dev/shm", Mode::from_raw_mode(0o1777))?;
    mount(
        c"tmpfs",
        c"/dev/shm",
        c"tmpfs",
        MountFlags::NOSUID | MountFlags::NODEV,
        c"mode=1777,size=16m",
    )?;
    for (target, link) in [
        (c"/proc/self/fd", c"/dev/fd"),
        (c"/proc/self/fd/0", c"/dev/stdin"),
        (c"/proc/self/fd/1", c"/dev/stdout"),
        (c"/proc/self/fd/2", c"/dev/stderr"),
    ] {
        rustix::fs::symlink(target, link)?;
    }
    for (tree, n) in ports.iter().zip(nodes) {
        let Some(tree) = tree else { continue };
        for d in &n.dirs {
            match rustix::fs::mkdir(d.as_c_str(), Mode::from_raw_mode(0o755)) {
                Ok(()) | Err(rustix::io::Errno::EXIST) => {}
                Err(e) => return Err(e.into()),
            }
        }
        drop(rustix::fs::open(
            n.target.as_c_str(),
            OFlags::CREATE | OFlags::WRONLY | OFlags::CLOEXEC,
            Mode::from_raw_mode(0o600),
        )?);
        move_mount(
            tree,
            c"",
            CWD,
            n.target.as_c_str(),
            MoveMountFlags::MOVE_MOUNT_F_EMPTY_PATH,
        )?;
    }
    Ok(())
}

/// Copies the installed slot's configuration files to
/// [`WORK_CONFIG_DIR`] in the work folder, owned by the plugin's user. The work
/// folder belongs to the plugin: the folder is opened without following
/// links and each file is created relative to it with O_NOFOLLOW.
fn copy_config(work: &Path, l: &Loaded, owner: Option<(u32, u32)>) -> io::Result<()> {
    let Some(src) = installed_slot(l).map(|s| s.join(CONFIG_DIR)) else {
        return Ok(());
    };
    let Ok(entries) = fs::read_dir(&src) else {
        return Ok(());
    };
    let dir = open_work_dir(work, WORK_CONFIG_DIR, owner)?;
    for e in entries.flatten() {
        let name = e.file_name();
        if name.to_string_lossy().starts_with('.') || !e.file_type()?.is_file() {
            continue;
        }
        write_work_file(&dir, name.as_os_str(), &fs::read(e.path())?, owner)?;
    }
    Ok(())
}

/// Writes `data` as `name` in a folder of the plugin's work folder. The
/// plugin may have put anything there under that name: a link is not
/// followed, a FIFO does not block the runtime (O_NONBLOCK), and only a
/// regular file is truncated and written.
fn write_work_file(
    dir: &std::os::fd::OwnedFd,
    name: &std::ffi::OsStr,
    data: &[u8],
    owner: Option<(u32, u32)>,
) -> io::Result<()> {
    use rustix::fs::{fchown, openat, Gid, Mode, OFlags, Uid};
    let fd = openat(
        dir,
        name,
        OFlags::RDWR | OFlags::CREATE | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::from_raw_mode(0o644),
    )
    .map_err(|e| io::Error::other(format!("{}: {e}", name.to_string_lossy())))?;
    if !rustix::fs::FileType::from_raw_mode(rustix::fs::fstat(&fd)?.st_mode).is_file() {
        return Err(io::Error::other(format!(
            "{}: not a regular file",
            name.to_string_lossy()
        )));
    }
    if let Some((uid, gid)) = owner {
        fchown(&fd, Some(Uid::from_raw(uid)), Some(Gid::from_raw(gid)))?;
    }
    // The same content stays as it is: a full disk is no reason not to start.
    let mut f = fs::File::from(fd);
    let mut have = Vec::new();
    io::Read::read_to_end(
        &mut io::Read::take(&mut f, data.len() as u64 + 1),
        &mut have,
    )?;
    if have == data {
        return Ok(());
    }
    io::Seek::rewind(&mut f)?;
    f.set_len(0)?;
    io::Write::write_all(&mut f, data)
}

/// Creates the manifest's `work_dirs` under `work`, owned by the plugin's
/// user. The work folder belongs to the plugin, which may have put
/// symlinks there: every component is opened with O_NOFOLLOW relative to
/// its parent, so nothing outside the work folder is created or chowned.
fn make_work_dirs(work: &Path, dirs: &[String], owner: Option<(u32, u32)>) -> io::Result<()> {
    for d in dirs {
        open_work_dir(work, d, owner)?;
    }
    Ok(())
}

/// One of [`make_work_dirs`], returned open (O_PATH-like, never through a
/// symlink the plugin planted).
fn open_work_dir(
    work: &Path,
    d: &str,
    owner: Option<(u32, u32)>,
) -> io::Result<std::os::fd::OwnedFd> {
    use rustix::fs::{fchown, mkdirat, openat, Gid, Mode, OFlags, Uid};
    let flags = OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::RDONLY;
    {
        let mut cur = openat(rustix::fs::CWD, work, flags, Mode::empty())?;
        for c in d.split('/') {
            match mkdirat(&cur, c, Mode::from_raw_mode(0o755)) {
                Ok(()) | Err(rustix::io::Errno::EXIST) => {}
                Err(e) => return Err(e.into()),
            }
            let next = openat(&cur, c, flags, Mode::empty())
                .map_err(|e| io::Error::other(format!("work_dirs {d}: {c}: {e}")))?;
            if let Some((uid, gid)) = owner {
                fchown(&next, Some(Uid::from_raw(uid)), Some(Gid::from_raw(gid)))?;
            }
            cur = next;
        }
        Ok(cur)
    }
}

/// `[[mount]]` resolved for this start; `None` without mounts.
fn mount_plan(
    slot: &Slot,
    work: &Path,
    owner: Option<(u32, u32)>,
    subuid: Option<(u32, u32)>,
) -> io::Result<Option<crate::mounts::Plan>> {
    use crate::mounts::{Plan, Source};
    let m = &slot.loaded.manifest;
    if m.mount.is_empty() {
        return Ok(None);
    }
    if !rustix::process::geteuid().is_root() && !userns_mount_ok() {
        return Err(io::Error::other(
            "[[mount]] needs a runtime running as root, or user namespaces that may mount \
             (see `edgeslotd features`: user_namespace_mount, userns_limits)",
        ));
    }
    let dir = std::path::absolute(slot.loaded.dir())?;
    let mut list = Vec::new();
    for mt in &m.mount {
        let src = if let Some(p) = &mt.source {
            Source::Package(dir.join(p))
        } else if let Some(w) = &mt.work {
            Source::Work(open_work_dir(work, w, owner)?)
        } else {
            Source::Tmpfs
        };
        list.push((mt.target.clone(), src));
    }
    // Not root: applied in a user namespace of the child's own.
    Plan::build(
        list,
        owner.or(subuid),
        !rustix::process::geteuid().is_root(),
    )
    .map(Some)
}

/// The plugin's own folder as `.slot` in its work folder, so files a
/// package ships can be named by a relative path where `${SLOT_DIR}` is not
/// expanded (inside config files). Replaced at every start (the
/// slot moves with each version); the name is removed without following.
pub const SLOT_LINK: &str = ".slot";

fn link_slot(work: &Path, slot_dir: &Path) -> io::Result<()> {
    use rustix::fs::{openat, symlinkat, unlinkat, AtFlags, Mode, OFlags};
    let flags = OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::RDONLY;
    let w = openat(rustix::fs::CWD, work, flags, Mode::empty())?;
    if rustix::fs::readlinkat(&w, SLOT_LINK, Vec::new())
        .is_ok_and(|t| t.as_bytes() == std::os::unix::ffi::OsStrExt::as_bytes(slot_dir.as_os_str()))
    {
        return Ok(());
    }
    match unlinkat(&w, SLOT_LINK, AtFlags::empty()) {
        Ok(()) | Err(rustix::io::Errno::NOENT) => {}
        Err(e) => {
            return Err(io::Error::other(format!(
                "{}/{SLOT_LINK}: {e}",
                work.display()
            )))
        }
    }
    symlinkat(slot_dir, &w, SLOT_LINK)?;
    Ok(())
}

/// `${SLOT_DIR}` in an argument or `[env]` value is the plugin's folder
/// (absolute), `${ARCH}` the architecture of its executable (`bin/<arch>`
/// in a package): files a package ships, such as a config, CA bundle or
/// bundled libraries, can be named although the plugin starts in its work
/// folder.
fn expand_args(
    args: &[String],
    dir: &std::path::Path,
    exec: &std::path::Path,
) -> std::io::Result<Vec<String>> {
    if !args.iter().any(|a| a.contains("${")) {
        return Ok(args.to_vec());
    }
    let slot_dir = std::path::absolute(dir)?.to_string_lossy().into_owned();
    let mut head = [0u8; 64];
    let n = std::io::Read::read(&mut std::fs::File::open(exec)?, &mut head)?;
    let arch = crate::package::detect_arch(&head[..n]).unwrap_or("any");
    Ok(args
        .iter()
        .map(|a| a.replace("${SLOT_DIR}", &slot_dir).replace("${ARCH}", arch))
        .collect())
}

/// Landlock rules and seccomp program for one plugin; refuses a `strict`
/// plugin when the kernel cannot enforce them.
fn sandbox_for(
    env: &SpawnEnv<'_>,
    slot: &Slot,
    work: &Path,
    mounts: Option<&crate::mounts::Plan>,
) -> io::Result<crate::sandbox::Prepared> {
    use crate::sandbox::{Prepared, Rules, DEV_RW, SYSTEM_READ};
    if !env.cfg.sandbox {
        return Ok(Prepared::default());
    }
    let m = &slot.loaded.manifest;
    let support = env.isolation.sandbox;
    if let Some(missing) = support.missing().filter(|_| m.strict) {
        return Err(io::Error::other(format!("strict: kernel lacks {missing}")));
    }
    let exec = std::path::absolute(slot.loaded.exec_path())?;
    let mut read: Vec<PathBuf> = SYSTEM_READ.iter().map(PathBuf::from).collect();
    read.push(std::path::absolute(slot.loaded.dir())?);
    read.push(exec);
    read.extend(m.needs.read.iter().map(PathBuf::from));
    let mut write: Vec<PathBuf> = DEV_RW.iter().map(PathBuf::from).collect();
    write.push(work.to_path_buf());
    write.extend(m.needs.write.iter().map(PathBuf::from));
    let rules = Rules {
        list: vec!["/dev".into()],
        read,
        write,
        net: m.needs.net != Net::None,
    };
    let mut p = Prepared::build(support, &rules)?;
    if let Some(plan) = mounts {
        p.mount_rules = plan.rules(|d| rules.access_at(d));
    }
    Ok(p)
}

/// What this kernel and process can enforce, as JSON (`edgeslotd features`).
pub fn features_json() -> String {
    let s = crate::sandbox::probe();
    let (mode, why) = limits::detect(true);
    let cgroup = matches!(mode, Mode::Cgroup { .. });
    let release = rustix::system::uname()
        .release()
        .to_string_lossy()
        .into_owned();
    format!(
        "{{\"kernel\": {release:?}, \"arch\": {:?}, \"root\": {}, \"landlock_abi\": {}, \"seccomp\": {}, \"mount_namespace\": {}, \"private_dev\": {}, \"net_namespace\": {}, \"user_namespace_mount\": {}, \"userns_limits\": {:?}, \"subuid\": {:?}, \"cgroup_v2_memory\": {cgroup}, \"cgroup_note\": {:?}}}",
        std::env::consts::ARCH,
        rustix::process::getuid().is_root(),
        s.landlock_abi,
        s.seccomp,
        probe_mount_namespace(),
        probe_mount_namespace() || userns_dev_ok(),
        probe_net_namespace(),
        probe_userns_mount(),
        userns_limits(),
        subuid_note(),
        why.unwrap_or_default(),
    )
}

/// Whether plugins of this (non-root) runtime get an id each.
fn subuid_note() -> String {
    if rustix::process::geteuid().is_root() {
        return "not needed (root: a user per plugin)".into();
    }
    match crate::subids::usable() {
        Ok(ids) => format!(
            "plugins get uids {}+ / gids {}+ ({} ids, {}/newuidmap)",
            ids.uid.0,
            ids.gid.0,
            ids.uid.1.min(ids.gid.1),
            ids.tools
        ),
        Err(e) => format!("plugins run as the runtime's user: {e}"),
    }
}

/// Kernel and distribution switches that limit unprivileged user
/// namespaces (the ones present, as `name=value`).
fn userns_limits() -> String {
    [
        "/proc/sys/user/max_user_namespaces",
        "/proc/sys/kernel/unprivileged_userns_clone",
        "/proc/sys/kernel/apparmor_restrict_unprivileged_userns",
    ]
    .iter()
    .filter_map(|p| {
        let v = fs::read_to_string(p).ok()?;
        Some(format!("{}={}", p.rsplit('/').next()?, v.trim()))
    })
    .collect::<Vec<_>>()
    .join(" ")
}

/// A runtime that is not root hides /dev in each child's user namespace.
fn userns_dev_ok() -> bool {
    !rustix::process::geteuid().is_root() && userns_mount_ok()
}

/// [`probe_userns_mount`], once per process.
fn userns_mount_ok() -> bool {
    static OK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OK.get_or_init(probe_userns_mount)
}

/// Can a child of this process mount in a user namespace of its own (the
/// way a runtime that is not root applies `[[mount]]`)? AppArmor's
/// `apparmor_restrict_unprivileged_userns` allows the namespace but not
/// the capabilities, so the probe mounts a tmpfs.
#[allow(unsafe_code)]
fn probe_userns_mount() -> bool {
    const SUPPORTED: i32 = 125;
    let Ok((uid_map, gid_map)) = userns_maps() else {
        return false;
    };
    let mut cmd = Command::new("/");
    // SAFETY: same constraints as `ChildSetup::install`; only raw syscalls
    // on the maps prepared above.
    unsafe {
        cmd.pre_exec(move || {
            enter_userns(&uid_map, &gid_map)?;
            new_mount_ns()?;
            rustix::mount::mount(
                c"tmpfs",
                c"/",
                c"tmpfs",
                rustix::mount::MountFlags::NOSUID | rustix::mount::MountFlags::NODEV,
                c"size=64k",
            )?;
            Err(io::Error::from_raw_os_error(SUPPORTED))
        });
    }
    matches!(cmd.spawn(), Err(e) if e.raw_os_error() == Some(SUPPORTED))
}

/// Can this process give children an empty network namespace?
#[allow(unsafe_code)]
fn probe_net_namespace() -> bool {
    const SUPPORTED: i32 = 125;
    let mut cmd = Command::new("/");
    // SAFETY: same constraints as `ChildSetup::install`; one raw syscall.
    unsafe {
        cmd.pre_exec(|| {
            rustix::thread::unshare_unsafe(rustix::thread::UnshareFlags::NEWNET)?;
            Err(io::Error::from_raw_os_error(SUPPORTED))
        });
    }
    matches!(cmd.spawn(), Err(e) if e.raw_os_error() == Some(SUPPORTED))
}

/// Can this process give children a private /dev? Forks a child that tries
/// and reports back without exec'ing anything.
#[allow(unsafe_code)]
fn probe_mount_namespace() -> bool {
    const SUPPORTED: i32 = 125; // ECANCELED: "worked, stop before exec"
    let mut cmd = Command::new("/");
    // SAFETY: same constraints as `ChildSetup::install`; only raw syscalls.
    unsafe {
        cmd.pre_exec(|| {
            private_dev()?;
            Err(io::Error::from_raw_os_error(SUPPORTED))
        });
    }
    matches!(cmd.spawn(), Err(e) if e.raw_os_error() == Some(SUPPORTED))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::MetadataExt;

    #[test]
    fn a_state_folder_is_handed_over_without_following_links() {
        if !rustix::process::geteuid().is_root() {
            eprintln!("note: not root, cannot chown; skipped");
            return;
        }
        let d = std::env::temp_dir().join(format!("give-tree-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let (work, outside) = (d.join("work"), d.join("outside"));
        fs::create_dir_all(work.join("a/b")).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("secret"), "x").unwrap();
        fs::write(work.join("a/b/data"), "y").unwrap();
        std::os::unix::fs::symlink(outside.join("secret"), work.join("file-link")).unwrap();
        std::os::unix::fs::symlink(&outside, work.join("a/dir-link")).unwrap();
        give_tree(&work, 4242, 4343).unwrap();
        for p in ["", "a", "a/b", "a/b/data", "file-link", "a/dir-link"] {
            let md = fs::symlink_metadata(work.join(p)).unwrap();
            assert_eq!((md.uid(), md.gid()), (4242, 4343), "{p}");
        }
        for p in [outside.clone(), outside.join("secret")] {
            assert_eq!(fs::metadata(&p).unwrap().uid(), 0, "{}", p.display());
        }
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_config_file_never_blocks_on_or_writes_through_what_the_plugin_left() {
        use rustix::fs::{Mode, OFlags};
        let d = std::env::temp_dir().join(format!("work-file-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("outside"), "keep").unwrap();
        std::os::unix::fs::symlink(d.join("outside"), d.join("link.toml")).unwrap();
        rustix::fs::mknodat(
            rustix::fs::CWD,
            d.join("fifo.toml"),
            rustix::fs::FileType::Fifo,
            Mode::from_raw_mode(0o644),
            0,
        )
        .unwrap();
        fs::create_dir(d.join("dir.toml")).unwrap();
        fs::write(d.join("plain.toml"), "old and longer").unwrap();
        let dir = rustix::fs::open(&d, OFlags::DIRECTORY | OFlags::RDONLY, Mode::empty()).unwrap();
        let w = |n: &str| write_work_file(&dir, std::ffi::OsStr::new(n), b"new", None);
        assert!(w("link.toml").is_err());
        assert!(w("fifo.toml").is_err());
        assert!(w("dir.toml").is_err());
        w("plain.toml").unwrap();
        w("fresh.toml").unwrap();
        assert_eq!(fs::read_to_string(d.join("outside")).unwrap(), "keep");
        assert_eq!(fs::read_to_string(d.join("plain.toml")).unwrap(), "new");
        assert_eq!(fs::read_to_string(d.join("fresh.toml")).unwrap(), "new");
        fs::remove_dir_all(&d).unwrap();
    }
}
