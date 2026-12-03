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
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rustix::process::Signal;
use rustix::process::{Pid, WaitOptions};

use crate::bus::Bus;
use crate::control::{self, Grants};
use crate::limits::{self, Mode, Prepared};
use crate::logfile::RotatingLog;
use crate::manifest::Loaded;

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
}

pub struct Supervisor {
    cfg: Config,
    mode: Mode,
    bus: Arc<Bus>,
    slots: Vec<Slot>,
}

impl Supervisor {
    /// Prepares state folders and limits; does not start anything yet.
    /// Returns the supervisor and any warnings (e.g. the limit fallback).
    pub fn new(cfg: Config, plugins: Vec<Loaded>) -> io::Result<(Self, Vec<String>)> {
        let mut warnings = Vec::new();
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
        let mut slots = Vec::new();
        for loaded in plugins {
            let name = loaded.manifest.name.clone();
            fs::create_dir_all(cfg.state_dir.join(&name).join("work"))?;
            let prepared = limits::prepare(&mode, &name, &loaded.manifest.limits)
                .map_err(|e| io::Error::other(format!("{name}: limits: {e}")))?;
            slots.push(Slot {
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
            });
        }
        Ok((
            Self {
                cfg,
                mode,
                bus,
                slots,
            },
            warnings,
        ))
    }

    pub fn limit_mode(&self) -> &Mode {
        &self.mode
    }

    /// Starts every plugin.
    pub fn start_all(&mut self) {
        for i in 0..self.slots.len() {
            self.spawn(i);
        }
    }

    /// Plugin log file.
    pub fn log_path(&self, name: &str) -> PathBuf {
        self.cfg.state_dir.join(name).join("plugin.log")
    }

    fn spawn(&mut self, i: usize) {
        let slot = &mut self.slots[i];
        match spawn_plugin(&self.cfg, slot, &self.bus) {
            Ok(pid) => {
                slot.pid = Some(pid);
                slot.started = Instant::now();
                slot.oom_before = limits::oom_kills(&slot.prepared);
                slot.state = State::Running {
                    pid: pid.as_raw_nonzero().get() as u32,
                };
            }
            Err(e) => {
                slot.pid = None;
                slot.state = State::Failed(format!("cannot start: {e}"));
            }
        }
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
            let slot = &mut self.slots[i];
            if slot.state == State::Backoff && slot.restart_at.is_some_and(|t| now >= t) {
                slot.restart_at = None;
                slot.restarts += 1;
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

const PLUGIN_PATH: &str = "/usr/local/bin:/usr/bin:/bin";

fn spawn_plugin(cfg: &Config, slot: &Slot, bus: &Arc<Bus>) -> io::Result<Pid> {
    let m = &slot.loaded.manifest;
    let dir = cfg.state_dir.join(&m.name);
    let work = dir.join("work");
    let log = RotatingLog::open(&dir.join("plugin.log"), cfg.log_max_bytes)?;
    let (rd, wr) = rustix::pipe::pipe_with(rustix::pipe::PipeFlags::CLOEXEC)?;
    let wr2 = wr.try_clone()?;
    // Control socket. Both ends stay close-on-exec in the runtime; only the
    // forked child clears the flag on its end (see `ChildSetup::run`), so a
    // concurrent spawn elsewhere can never inherit it.
    let (rt_end, plugin_end) = edgeslot_proto::wire::pair()?;
    let control_fd = std::os::fd::AsRawFd::as_raw_fd(&plugin_end).to_string();

    let mut cmd = Command::new(slot.loaded.exec_path());
    cmd.args(&m.args)
        .env_clear()
        .env("PATH", PLUGIN_PATH)
        .env("HOME", &work)
        .env(edgeslot_proto::PLUGIN_NAME_ENV, &m.name)
        .env(edgeslot_proto::CONTROL_FD_ENV, control_fd)
        .current_dir(&work)
        .stdin(Stdio::null())
        .stdout(Stdio::from(wr))
        .stderr(Stdio::from(wr2));
    let child_setup = ChildSetup {
        parent: rustix::process::getpid(),
        cgroup_procs: slot.prepared.cgroup_procs.clone(),
        data_limit: slot.prepared.data_limit,
        control: plugin_end,
    };
    child_setup.install(&mut cmd);
    let child = cmd.spawn()?;
    // `cmd` holds the pipe's write ends and the plugin's control end; drop
    // it so the logger sees EOF and the socket closes when the plugin dies.
    drop(cmd);
    let pid = Pid::from_child(&child);
    drop(child); // We reap by pid ourselves.
    let grants = Grants::from_manifest(m);
    let bus = Arc::clone(bus);
    std::thread::Builder::new()
        .name(format!("ctl-{}", m.name))
        .stack_size(64 * 1024)
        .spawn(move || {
            let name = grants.name.clone();
            if let Err(e) = control::serve(rt_end, grants, bus) {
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
}

impl ChildSetup {
    #[allow(unsafe_code)]
    fn install(self, cmd: &mut Command) {
        // SAFETY: the closure runs between fork and exec, where only
        // async-signal-safe operations are allowed. It performs raw syscalls
        // only (setsid, prctl, getppid, fcntl, open, write, close, setrlimit) on data
        // prepared before the fork; it does not allocate or take locks.
        unsafe {
            cmd.pre_exec(move || self.run());
        }
    }

    fn run(&self) -> io::Result<()> {
        use rustix::process::{Resource, Rlimit};
        rustix::process::setsid()?;
        rustix::process::set_parent_process_death_signal(Some(Signal::KILL))?;
        // The runtime may have died before PDEATHSIG was armed.
        if rustix::process::getppid() != Some(self.parent) {
            return Err(io::Error::other("runtime exited"));
        }
        rustix::io::fcntl_setfd(&self.control, rustix::io::FdFlags::empty())?;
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
        Ok(())
    }
}
