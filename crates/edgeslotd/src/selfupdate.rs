//! The runtime's own update.
//!
//! The runtime is installed like a plugin, with `edgeslotd install
//! edgeslotd.slot --root <runtime-root>`: `<runtime-root>/edgeslotd/
//! <version>/edgeslotd` plus `current`/`previous`, and the service starts
//! `<runtime-root>/edgeslotd/current/edgeslotd run ... --runtime-root
//! <runtime-root>`.
//!
//! A running daemon notices that `current` names another version. It runs
//! `<new> --version` (must answer `edgeslotd ...`); if that fails, `current`
//! goes back and nothing stops. Otherwise it writes a trial file, stops its
//! plugins and `execve`s the new binary (same pid, same arguments). Every
//! start counts an attempt in the trial file: a version that starts a
//! second time while on trial crashed (the service manager restarted it),
//! so it points `current` back at `previous` and execs that. A version that
//! runs `health.stable_seconds` of its runtime manifest ends the trial.
//! Plugins are not handed over: they are stopped and started again.
//!
//! The update agent (`edgeslot agent --runtime-root`) updates itself the
//! same way under the slot name `edgeslot`, with one more
//! condition: its trial ends only after it reached the fleet server
//! ([`Runtime::healthy`]); one that does not within [`Runtime::require_ok`]
//! rolls back like one that crashed.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::install::{self, CURRENT, PREVIOUS};

/// Slot name of the runtime under the runtime root.
pub const NAME: &str = "edgeslotd";
const TRIAL: &str = "trial";

fn read_link(dir: &Path, name: &str) -> Option<String> {
    fs::read_link(dir.join(name))
        .ok()
        .and_then(|t| t.to_str().map(str::to_string))
}

/// What the caller must do after [`Runtime::start`] or [`Runtime::poll`].
#[derive(Debug, PartialEq)]
pub enum Action {
    Continue,
    /// Stop plugins and exec this binary with the same arguments.
    Exec(PathBuf),
}

/// The runtime's own slot, as seen by the running daemon.
pub struct Runtime {
    name: String,
    /// How log lines name it: `runtime` for edgeslotd, else its name.
    label: String,
    slot: PathBuf,
    /// The version `current` named when this process started.
    running: Option<String>,
    /// End of this version's trial, if it is on one.
    trial_until: Option<Instant>,
    /// A version that was refused; not tried again until `current` changes.
    refused: Option<String>,
    /// When a version refused only because its trial could not be written
    /// down (a full disk) is tried again.
    retry_at: Option<Instant>,
    /// Since this start, when the trial needs [`Runtime::healthy`]: (deadline, seen).
    ok: Option<(Instant, bool)>,
}

fn write_trial(slot: &Path, version: &str, attempts: u32) -> Result<(), String> {
    let tmp = slot.join("trial.new");
    fs::write(&tmp, format!("{version} {attempts}\n"))
        .and_then(|()| fs::File::open(&tmp)?.sync_all())
        .and_then(|()| fs::rename(&tmp, slot.join(TRIAL)))
        .and_then(|()| fs::File::open(slot)?.sync_all())
        .map_err(|e| format!("{}: {e}", tmp.display()))
}

fn read_trial(slot: &Path) -> Option<(String, u32)> {
    let t = fs::read_to_string(slot.join(TRIAL)).ok()?;
    let (v, n) = t.trim().split_once(' ')?;
    Some((v.to_string(), n.parse().ok()?))
}

fn stable_seconds(slot: &Path, version: &str) -> u64 {
    let file = slot.join(version).join(crate::manifest::MANIFEST_FILE);
    crate::manifest::load(&file).map_or(30, |l| l.manifest.health.stable_seconds.into())
}

impl Runtime {
    /// Call first thing in `run`. Handles a trial in progress: counts this
    /// start and rolls back if the version already failed once.
    pub fn start(root: &Path, log: &mut Vec<String>) -> (Self, Action) {
        Self::start_named(root, NAME, None, log)
    }

    /// [`Runtime::start`] for the slot `name` (whose binary is `name` and
    /// answers `--version` with `name ...`). With `require_ok`, a trial
    /// ends only after [`Runtime::healthy`] was called; without that call
    /// by `require_ok` after start, the version rolls back.
    pub fn start_named(
        root: &Path,
        name: &str,
        require_ok: Option<Duration>,
        log: &mut Vec<String>,
    ) -> (Self, Action) {
        let slot = root.join(name);
        let running = read_link(&slot, CURRENT);
        let label = if name == NAME { "runtime" } else { name };
        let mut rt = Self {
            name: name.to_string(),
            label: label.to_string(),
            slot: slot.clone(),
            running: running.clone(),
            trial_until: None,
            refused: None,
            retry_at: None,
            ok: None,
        };
        let Some(v) = running else {
            return (rt, Action::Continue);
        };
        match read_trial(&slot) {
            Some((tv, attempts)) if tv == v => {
                if attempts >= 1 {
                    let prev = read_link(&slot, PREVIOUS).filter(|p| *p != v);
                    let _ = fs::remove_file(slot.join(TRIAL));
                    if let Some(prev) = prev {
                        let why = format!("the new {label} stopped during its trial");
                        if let Some(a) = rt.roll_back(&v, &prev, &why, log) {
                            return (rt, a);
                        }
                    }
                } else if let Err(e) = write_trial(&slot, &v, attempts + 1) {
                    log.push(format!("runtime trial: {e}"));
                }
                let secs = stable_seconds(&slot, &v);
                rt.trial_until = Some(Instant::now() + Duration::from_secs(secs));
                rt.ok = require_ok.map(|d| (Instant::now() + d, false));
                log.push(format!("{label} {v}: on trial for {secs} s"));
            }
            Some(_) => {
                let _ = fs::remove_file(slot.join(TRIAL));
            }
            None => {}
        }
        (rt, Action::Continue)
    }

    /// Points `current` back at `prev`, records why and returns the exec
    /// of `prev`; `None` (logged) when that failed.
    fn roll_back(
        &mut self,
        v: &str,
        prev: &str,
        why: &str,
        log: &mut Vec<String>,
    ) -> Option<Action> {
        let (name, label) = (&self.name, &self.label);
        log.push(format!("{label} {v}: {why}; rolling back to {prev}"));
        let _ = fs::remove_file(self.slot.join(TRIAL));
        let res = install::rollback(&self.slot, prev);
        if res.is_ok() {
            // The way back counts, not the note about it (a full disk).
            if let Err(e) = install::write_status(&self.slot, "rolled_back", v, prev, why) {
                log.push(format!("{label} rollback not recorded: {e}"));
            }
        }
        match res {
            Ok(()) => {
                self.running = Some(prev.to_string());
                self.trial_until = None;
                self.ok = None;
                Some(Action::Exec(self.slot.join(prev).join(name)))
            }
            Err(e) => {
                log.push(format!("{label} rollback failed: {e}"));
                None
            }
        }
    }

    /// The caller's own health check passed (the agent reached its fleet
    /// server); see [`Runtime::start_named`].
    pub fn healthy(&mut self) {
        if let Some((_, seen)) = self.ok.as_mut() {
            *seen = true;
        }
    }

    /// The version this process runs (its slot's `current` at start).
    pub fn running(&self) -> Option<&str> {
        self.running.as_deref()
    }

    /// Whether this version is on trial.
    pub fn on_trial(&self) -> bool {
        self.trial_until.is_some()
    }

    /// Call periodically: ends a passed trial; returns `Exec` when a new
    /// version was installed and answers `--version`, or when a trial that
    /// needs [`Runtime::healthy`] did not get it in time (rollback).
    pub fn poll(&mut self, log: &mut Vec<String>) -> Action {
        let now = Instant::now();
        let ok = !matches!(self.ok, Some((_, false)));
        if self.trial_until.is_some_and(|t| now >= t) && ok {
            self.trial_until = None;
            self.ok = None;
            let _ = fs::remove_file(self.slot.join(TRIAL));
            let v = self.running.clone().unwrap_or_default();
            let _ = install::write_status(&self.slot, "ok", &v, &v, "healthy");
            log.push(format!("{} {v}: healthy, kept", self.label));
        }
        if let (Some((deadline, false)), Some(v)) = (self.ok, self.running.clone()) {
            if now >= deadline {
                let prev = read_link(&self.slot, PREVIOUS).filter(|p| *p != v);
                if let Some(prev) = prev {
                    let why = format!(
                        "the new {} did not reach its server during its trial",
                        self.name
                    );
                    if let Some(a) = self.roll_back(&v, &prev, &why, log) {
                        return a;
                    }
                }
                self.ok = None;
            }
        }
        let Some(cur) = read_link(&self.slot, CURRENT) else {
            return Action::Continue;
        };
        if self.retry_at.is_some_and(|t| now >= t) {
            self.retry_at = None;
            self.refused = None;
        }
        if Some(&cur) == self.running.as_ref() || Some(&cur) == self.refused.as_ref() {
            return Action::Continue;
        }
        let bin = self.slot.join(&cur).join(&self.name);
        match preflight(&bin, &self.name) {
            Ok(line) => match write_trial(&self.slot, &cur, 0) {
                Ok(()) => {
                    log.push(format!(
                        "{} {} -> {cur} ({line}): restarting",
                        self.label,
                        self.running.as_deref().unwrap_or("?")
                    ));
                    Action::Exec(bin)
                }
                Err(e) => {
                    log.push(format!("{} {cur}: not applied: {e}", self.label));
                    self.retry_at =
                        install::disk_error(&e, &self.slot).then(|| now + Duration::from_secs(30));
                    self.refused = Some(cur);
                    Action::Continue
                }
            },
            Err(why) => {
                log.push(format!("{} {cur}: not applied: {why}", self.label));
                if let Some(run) = &self.running {
                    let res = install::rollback(&self.slot, run).and_then(|()| {
                        install::write_status(&self.slot, "not_applied", &cur, run, &why)
                    });
                    if let Err(e) = res {
                        log.push(format!("{}: cannot restore current: {e}", self.label));
                    }
                }
                self.refused = Some(cur);
                Action::Continue
            }
        }
    }

    /// The exec failed: the old process goes on; `current` goes back.
    pub fn exec_failed(&mut self, bin: &Path, err: &str, log: &mut Vec<String>) {
        let tried = bin
            .parent()
            .and_then(Path::file_name)
            .map(|v| v.to_string_lossy().into_owned())
            .unwrap_or_default();
        log.push(format!("{} {tried}: exec failed: {err}", self.label));
        let _ = fs::remove_file(self.slot.join(TRIAL));
        if let Some(run) = &self.running {
            let _ = install::rollback(&self.slot, run);
            let _ = install::write_status(&self.slot, "not_applied", &tried, run, err);
        }
        self.refused = Some(tried);
    }
}

/// `<bin> --version` must exit 0 within 10 s and print `<name> ...`.
fn preflight(bin: &Path, name: &str) -> Result<String, String> {
    let mut child = Command::new(bin)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("{}: {e}", bin.display()))?;
    let end = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
            break s;
        }
        if Instant::now() >= end {
            let _ = child.kill();
            let _ = child.wait();
            return Err("--version did not answer within 10 s".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let mut out = String::new();
    if let Some(mut o) = child.stdout.take() {
        use std::io::Read;
        let _ = o.read_to_string(&mut out);
    }
    let line = out.lines().next().unwrap_or("").to_string();
    if !status.success() || !line.starts_with(&format!("{name} ")) {
        return Err(format!("--version answered {line:?} ({status})"));
    }
    Ok(line)
}
