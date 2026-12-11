//! OTA rollouts (faz-19/02): one package version moves through the devices
//! a label selector picks, in waves (canary devices first, then growing
//! percentages). A device takes part by the version being pinned for it
//! (the agent installs a pin even when older); its heartbeats tell the
//! engine how it went. Too many failures halt the rollout and pin every
//! touched device back to the version it ran before (automatic rollback).
//!
//! The engine runs in the server's tick; every change is an event.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::api::{App, Caller};
use crate::http::{Request, Response};
use crate::store::{self, Device, Tx};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TargetState {
    /// Its wave has not started.
    Pending,
    /// Pinned; waiting for the device to run the version for `soak` seconds.
    Updating,
    Healthy,
    /// Rolled back by the device, crashing, or not installed in time.
    Failed,
    /// Offline for the whole timeout: left out, not a failure.
    Skipped,
    /// Still updating at the rollout's deadline (on trial forever, ...):
    /// counts as a failure (faz-24/01).
    TimedOut,
    /// Pinned back to its previous version by a halt or a manual rollback.
    RolledBack,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Target {
    pub wave: usize,
    pub state: TargetState,
    /// The version it ran when the rollout was made (None: not installed).
    pub previous: Option<String>,
    /// The pin it had before (restored by a rollback).
    #[serde(default)]
    pub previous_pin: Option<String>,
    /// When it was pinned, and when the new version was first seen running.
    #[serde(default)]
    pub since: u64,
    #[serde(default)]
    pub seen: u64,
    #[serde(default)]
    pub detail: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Waiting for a second person's approval (`serve --require-approval`,
    /// faz-26/03): nothing is pinned yet.
    Proposed,
    Running,
    Paused,
    Done,
    /// Halted by failures and rolled back.
    RolledBack,
    Aborted,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Rollout {
    pub id: String,
    pub package: String,
    pub version: String,
    /// Labels a device must all have (empty: every device).
    pub selector: BTreeMap<String, String>,
    /// Devices in the first wave.
    pub canary: u32,
    /// Cumulative percentages of the targets for the following waves.
    pub steps: Vec<u32>,
    /// Seconds a device must run the version to count as healthy.
    pub soak: u64,
    /// Restarts of the new version allowed during the soak.
    pub max_restarts: u64,
    /// Failed devices that halt the rollout.
    pub max_failures: u32,
    /// Seconds a device has to install the version.
    pub timeout: u64,
    /// Seconds after its pin by which a device must be healthy (0: the
    /// default, [`Rollout::deadline`]).
    #[serde(default)]
    pub deadline: u64,
    /// Pins devices outside their maintenance window too (an urgent fix;
    /// admins only).
    #[serde(default)]
    pub ignore_windows: bool,
    /// Seconds a target may wait for its maintenance window before it is
    /// skipped (not a failure); 0: as long as it takes (faz-25/04).
    #[serde(default)]
    pub window_wait: u64,
    /// Who approved a proposed rollout, and when (faz-26/03).
    #[serde(default)]
    pub approved_by: String,
    #[serde(default)]
    pub approved: u64,
    pub state: State,
    pub wave: usize,
    pub waves: usize,
    pub created: u64,
    pub created_by: String,
    pub updated: u64,
    #[serde(default)]
    pub reason: String,
    pub targets: BTreeMap<String, Target>,
}

impl Rollout {
    /// Seconds a target may stay updating: `deadline`, or by default the
    /// install timeout, three soaks and ten minutes.
    pub fn deadline(&self) -> u64 {
        if self.deadline > 0 {
            self.deadline
        } else {
            self.timeout + 3 * self.soak + 600
        }
    }
}

/// A pending target's detail while its maintenance window is closed.
pub const WAITING: &str = "waiting for its maintenance window";

fn label_match(d: &Device, sel: &BTreeMap<String, String>) -> bool {
    sel.iter().all(|(k, v)| d.labels.get(k) == Some(v))
}

/// The version of `package` a device's last heartbeat shows, and its
/// state and restarts.
fn running(d: &Device, package: &str) -> Option<(String, String, u64)> {
    crate::devices::installed(&d.status, package)
}

fn rolled_back_on(d: &Device, package: &str, version: &str) -> bool {
    d.status["failed"]
        .as_array()
        .is_some_and(|f| f.iter().any(|x| x[0] == package && x[1] == version))
}

/// Wave of each of `n` targets: `canary` first, then up to each step's
/// percentage (rounded up). Returns the waves and their count.
pub fn plan(n: usize, canary: u32, steps: &[u32]) -> (Vec<usize>, usize) {
    let mut bounds = vec![(canary as usize).clamp(1, n.max(1))];
    for s in steps {
        let b = ((n * (*s).min(100) as usize).div_ceil(100)).max(*bounds.last().unwrap_or(&0));
        if b > *bounds.last().unwrap_or(&0) {
            bounds.push(b);
        }
    }
    if *bounds.last().unwrap_or(&0) < n {
        bounds.push(n);
    }
    let wave_of = (0..n)
        .map(|i| {
            bounds
                .iter()
                .position(|b| i < *b)
                .unwrap_or(bounds.len() - 1)
        })
        .collect();
    (wave_of, bounds.len())
}

fn set_pin(tx: &mut Tx, id: &str, package: &str, version: Option<&str>) {
    if let Some(mut d) = tx.data.devices.get(id).cloned() {
        match version {
            Some(v) => d.pins.insert(package.to_string(), v.to_string()),
            None => d.pins.remove(package),
        };
        let _ = tx.put(d);
    }
}

impl App {
    /// The devices a selector picks, canary-labelled ones (`ring=canary`) first.
    fn targets_for(&self, sel: &BTreeMap<String, String>) -> Vec<Device> {
        let mut v: Vec<Device> = self.store.read(|d| {
            d.devices
                .values()
                .filter(|x| !x.revoked && label_match(x, sel))
                .cloned()
                .collect()
        });
        v.sort_by_key(|d| {
            (
                d.labels.get("ring").map(String::as_str) != Some("canary"),
                d.name.clone(),
            )
        });
        v
    }

    pub fn create_rollout(&self, body: &Value, who: &str) -> Result<Rollout, Response> {
        let bad = |c: &str, m: &str| Response::error(400, c, m);
        let package = body["package"].as_str().unwrap_or("").to_string();
        let version = body["version"].as_str().unwrap_or("").to_string();
        if package.is_empty() || version.is_empty() {
            return Err(bad("bad_rollout", "package and version needed"));
        }
        if let Some(repo) = &self.repo {
            let known = repo.snapshot().index.is_some_and(|i| {
                i.entries
                    .iter()
                    .any(|e| e.name == package && e.version == version)
            });
            if !known {
                return Err(bad(
                    "unknown_version",
                    &format!("{package} {version} is not in the repository"),
                ));
            }
        }
        let selector: BTreeMap<String, String> = match body.get("selector") {
            None | Some(Value::Null) => BTreeMap::new(),
            Some(v) => serde_json::from_value(v.clone())
                .map_err(|_| bad("bad_selector", "selector: {label: value}"))?,
        };
        let steps: Vec<u32> = match body.get("steps") {
            None | Some(Value::Null) => vec![25, 50, 100],
            Some(v) => serde_json::from_value(v.clone())
                .map_err(|_| bad("bad_steps", "steps: percentages"))?,
        };
        let num = |k: &str, d: u64| body[k].as_u64().unwrap_or(d);
        let busy = self.store.read(|d| {
            d.rollouts.values().any(|r| {
                r.package == package
                    && matches!(r.state, State::Proposed | State::Running | State::Paused)
            })
        });
        if busy {
            return Err(Response::error(
                409,
                "busy",
                &format!("a rollout of {package} is already active"),
            ));
        }
        let mut devices = self.targets_for(&selector);
        if devices.is_empty() {
            return Err(bad("no_devices", "the selector matches no device"));
        }
        // The runtime and the agent update only where they are slots
        // (installed with `--runtime-root`, as install.sh does).
        if crate::devices::RUNTIME_PACKAGES.contains(&package.as_str()) {
            devices.retain(|d| running(d, &package).is_some());
            if devices.is_empty() {
                return Err(bad(
                    "no_devices",
                    &format!("no selected device reports {package} as a slot (--runtime-root)"),
                ));
            }
        }
        let canary = num("canary", 1) as u32;
        let (wave_of, waves) = plan(devices.len(), canary, &steps);
        let now = self.now();
        let targets = devices
            .iter()
            .zip(wave_of)
            .map(|(d, w)| {
                (
                    d.id.clone(),
                    Target {
                        wave: w,
                        state: TargetState::Pending,
                        previous: running(d, &package).map(|r| r.0),
                        previous_pin: d.pins.get(&package).cloned(),
                        since: 0,
                        seen: 0,
                        detail: String::new(),
                    },
                )
            })
            .collect();
        Ok(Rollout {
            id: format!("r{}", store::hex(&store::random(5))),
            package,
            version,
            selector,
            canary,
            steps,
            soak: num("soak", 60),
            max_restarts: num("max_restarts", 0),
            max_failures: num("max_failures", 1).max(1) as u32,
            timeout: num("timeout", 600),
            deadline: num("deadline", 0),
            ignore_windows: body["ignore_windows"].as_bool().unwrap_or(false),
            window_wait: num("window_wait", 0),
            approved_by: String::new(),
            approved: 0,
            state: if self
                .require_approval
                .load(std::sync::atomic::Ordering::Relaxed)
            {
                State::Proposed
            } else {
                State::Running
            },
            wave: 0,
            waves,
            created: now,
            created_by: who.to_string(),
            updated: now,
            reason: String::new(),
            targets,
        })
    }

    /// Pins every touched device back to what it had; marks them.
    fn roll_back(tx: &mut Tx, r: &mut Rollout, now: u64) {
        for (id, t) in r.targets.iter_mut() {
            if matches!(
                t.state,
                TargetState::Updating
                    | TargetState::Healthy
                    | TargetState::Failed
                    | TargetState::TimedOut
            ) {
                // The previous version as a pin brings back an older one;
                // a device that had none goes back to its old pin (or none).
                let back = t.previous.as_deref().or(t.previous_pin.as_deref());
                set_pin(tx, id, &r.package, back);
                t.state = TargetState::RolledBack;
                t.since = now;
            }
        }
    }

    /// One engine step for every active rollout.
    pub fn rollouts_tick(&self) {
        let now = self.now();
        self.store.update(|tx| {
            let ids: Vec<String> = tx
                .data
                .rollouts
                .values()
                .filter(|r| r.state == State::Running)
                .map(|r| r.id.clone())
                .collect();
            for id in ids {
                let Some(mut r) = tx.data.rollouts.get(&id).cloned() else {
                    continue;
                };
                let before = r.clone();
                self.step(tx, &mut r, now);
                if r != before {
                    r.updated = now;
                    let _ = tx.put(r);
                }
            }
        });
    }

    fn step(&self, tx: &mut Tx, r: &mut Rollout, now: u64) {
        let pkg = r.package.clone();
        let ver = r.version.clone();
        // Start the current wave; a device outside its maintenance window
        // waits for it (not a failure, and the wave waits too).
        let mut started = 0;
        let mut waiting = 0;
        for (id, t) in r.targets.iter_mut() {
            if t.wave <= r.wave && t.state == TargetState::Pending {
                let open = r.ignore_windows
                    || tx
                        .data
                        .devices
                        .get(id)
                        .map_or(true, |d| crate::windows::allowed(&tx.data, d, now));
                if !open {
                    if t.detail.is_empty() {
                        t.detail = WAITING.into();
                        // While pending, `since` is when the wait began.
                        t.since = now;
                        waiting += 1;
                    } else if r.window_wait > 0 && now.saturating_sub(t.since) > r.window_wait {
                        t.state = TargetState::Skipped;
                        t.detail = format!(
                            "its maintenance window did not open within {} s",
                            r.window_wait
                        );
                        tx.event(
                            "rollout.window_skipped",
                            id,
                            "",
                            format!("{} {pkg} {ver}: {}", r.id, t.detail),
                        );
                    }
                    continue;
                }
                t.detail.clear();
                set_pin(tx, id, &pkg, Some(&ver));
                t.state = TargetState::Updating;
                t.since = now;
                started += 1;
            }
        }
        if waiting > 0 {
            tx.event(
                "rollout.waiting",
                "",
                "",
                format!(
                    "{} {pkg} {ver}: {waiting} device(s) wait for their maintenance window",
                    r.id
                ),
            );
        }
        if started > 0 {
            tx.event(
                "rollout.wave",
                "",
                "",
                format!(
                    "{} {pkg} {ver}: wave {} of {} started on {started} device(s)",
                    r.id,
                    r.wave + 1,
                    r.waves
                ),
            );
        }
        // Follow the devices.
        let deadline = r.deadline();
        for (id, t) in r.targets.iter_mut() {
            if t.state != TargetState::Updating {
                continue;
            }
            let Some(d) = tx.data.devices.get(id).cloned() else {
                t.state = TargetState::Skipped;
                t.detail = "device removed".into();
                continue;
            };
            let online = tx.data.live.get(id).is_some_and(|l| l.online);
            let run = running(&d, &pkg);
            let fail = |t: &mut Target, why: String| {
                t.state = TargetState::Failed;
                t.detail = why;
            };
            if rolled_back_on(&d, &pkg, &ver) {
                fail(t, "rolled back on the device (health check failed)".into());
            } else if let Some((v, state, restarts)) = run.filter(|r| r.0 == ver) {
                if state == "trial" {
                    // The runtime or the agent: the device decides first
                    // whether it keeps the version; the soak starts after.
                    t.detail = format!("{v} on trial on the device");
                } else if matches!(state.as_str(), "failed" | "backoff") {
                    fail(t, format!("{state} after the update"));
                } else if restarts > r.max_restarts {
                    fail(
                        t,
                        format!("{restarts} restarts (allowed {})", r.max_restarts),
                    );
                } else {
                    if t.seen == 0 {
                        t.seen = now;
                        t.detail = format!("running {v}");
                    }
                    if now.saturating_sub(t.seen) >= r.soak {
                        t.state = TargetState::Healthy;
                        t.detail = format!("healthy on {v}");
                    }
                }
            } else if now.saturating_sub(t.since) > r.timeout {
                if online {
                    fail(t, "not installed in time".into());
                } else {
                    t.state = TargetState::Skipped;
                    t.detail = "offline".into();
                }
            }
            if t.state == TargetState::Updating && now.saturating_sub(t.since) > deadline {
                t.state = TargetState::TimedOut;
                t.detail = format!(
                    "not healthy {deadline} s after its update ({})",
                    if t.detail.is_empty() {
                        "no news"
                    } else {
                        t.detail.as_str()
                    }
                );
            }
            if matches!(t.state, TargetState::Failed | TargetState::TimedOut) {
                tx.event(
                    "rollout.device_failed",
                    id,
                    "",
                    format!("{} {pkg} {ver}: {}", r.id, t.detail),
                );
            }
        }
        let failed = r
            .targets
            .values()
            .filter(|t| matches!(t.state, TargetState::Failed | TargetState::TimedOut))
            .count() as u32;
        if failed >= r.max_failures {
            Self::roll_back(tx, r, now);
            r.state = State::RolledBack;
            r.reason = format!("{failed} device(s) failed (limit {})", r.max_failures);
            tx.event(
                "rollout.halted",
                "",
                "",
                format!("{} {pkg} {ver} halted: {}; rolled back", r.id, r.reason),
            );
            return;
        }
        let wave_done = r
            .targets
            .values()
            .filter(|t| t.wave <= r.wave)
            // A failure under the limit does not hold the rollout up.
            .all(|t| {
                matches!(
                    t.state,
                    TargetState::Healthy
                        | TargetState::Skipped
                        | TargetState::Failed
                        | TargetState::TimedOut
                )
            });
        if wave_done {
            if r.wave + 1 >= r.waves {
                r.state = State::Done;
                // Devices that failed under the limit go back to what they ran.
                for (id, t) in r.targets.iter() {
                    if matches!(t.state, TargetState::Failed | TargetState::TimedOut) {
                        let back = t.previous.as_deref().or(t.previous_pin.as_deref());
                        set_pin(tx, id, &pkg, back);
                    }
                }
                let healthy = r
                    .targets
                    .values()
                    .filter(|t| t.state == TargetState::Healthy)
                    .count();
                tx.event(
                    "rollout.done",
                    "",
                    "",
                    format!(
                        "{} {pkg} {ver} done: healthy on {healthy} of {} device(s)",
                        r.id,
                        r.targets.len()
                    ),
                );
            } else {
                r.wave += 1;
            }
        }
    }

    fn rollout_view(&self, r: &Rollout, full: bool) -> Value {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for t in r.targets.values() {
            let k = match t.state {
                TargetState::Pending if t.detail == WAITING => "waiting_window",
                TargetState::Pending => "pending",
                TargetState::Updating => "updating",
                TargetState::Healthy => "healthy",
                TargetState::Failed => "failed",
                TargetState::Skipped => "skipped",
                TargetState::TimedOut => "timed_out",
                TargetState::RolledBack => "rolled_back",
            };
            *counts.entry(k).or_default() += 1;
        }
        let mut v = serde_json::to_value(r).unwrap_or(Value::Null);
        v["counts"] = json!(counts);
        v["total"] = json!(r.targets.len());
        if full {
            let names: BTreeMap<String, String> = self.store.read(|d| {
                r.targets
                    .keys()
                    .map(|id| {
                        (
                            id.clone(),
                            d.devices.get(id).map_or(id.clone(), |x| x.name.clone()),
                        )
                    })
                    .collect()
            });
            for (id, t) in v["targets"].as_object_mut().into_iter().flatten() {
                t["name"] = json!(names.get(id));
            }
        } else if let Some(o) = v.as_object_mut() {
            o.remove("targets");
        }
        v
    }

    /// Approves or rejects a proposed rollout (faz-26/03). Approving takes
    /// an admin other than the one who proposed it; rejecting, any admin,
    /// or the proposer (who withdraws it). A note in the body goes to the
    /// event and the rollout's reason.
    fn decide(&self, id: &str, action: &str, req: &Request, caller: &Caller) -> Response {
        use crate::users::Role;
        let who = caller.name().to_string();
        let note: String = serde_json::from_slice::<Value>(&req.body)
            .ok()
            .and_then(|v| {
                v["note"]
                    .as_str()
                    .map(|n| n.trim().chars().take(200).collect())
            })
            .unwrap_or_default();
        let now = self.now();
        let r = self.store.update(|tx| {
            let Some(mut r) = tx.data.rollouts.get(id).cloned() else {
                return Err(Response::error(404, "not_found", "no such rollout"));
            };
            if r.state != State::Proposed {
                return Err(Response::error(
                    409,
                    "state",
                    &format!("cannot {action} a {:?} rollout", r.state),
                ));
            }
            let own = r.created_by == who;
            if action == "approve" && caller.role < Role::Admin {
                return Err(Response::error(
                    403,
                    "forbidden",
                    "only an admin may approve",
                ));
            }
            if action == "approve" && own {
                return Err(Response::error(
                    403,
                    "own_proposal",
                    "another admin must approve a rollout you proposed",
                ));
            }
            if action == "reject" && caller.role < Role::Admin && !own {
                return Err(Response::error(
                    403,
                    "forbidden",
                    "only an admin or the proposer may reject",
                ));
            }
            let with = if note.is_empty() {
                String::new()
            } else {
                format!(": {note}")
            };
            if action == "approve" {
                r.state = State::Running;
                r.approved_by = who.clone();
                r.approved = now;
                // What the targets run and are pinned to may have changed
                // while the proposal waited: a rollback restores this.
                for (did, t) in r.targets.iter_mut() {
                    if let Some(d) = tx.data.devices.get(did) {
                        t.previous = running(d, &r.package).map(|x| x.0);
                        t.previous_pin = d.pins.get(&r.package).cloned();
                    }
                }
            } else {
                r.state = State::Aborted;
                r.reason = if own {
                    format!("withdrawn by {who}{with}")
                } else {
                    format!("rejected by {who}{with}")
                };
            }
            r.updated = now;
            let msg = format!("{} {} {}: {action}{with}", r.id, r.package, r.version);
            tx.put(r.clone())
                .map_err(|e| Response::error(500, "store", &e))?;
            tx.event(&format!("rollout.{action}"), "", &who, msg);
            Ok(r)
        });
        match r {
            Ok(r) => {
                if r.state == State::Running {
                    self.rollouts_tick();
                }
                let r = self
                    .store
                    .read(|d| d.rollouts.get(id).cloned())
                    .unwrap_or(r);
                Response::json(200, &self.rollout_view(&r, true))
            }
            Err(e) => e,
        }
    }

    pub fn rollout_api(
        &self,
        m: &str,
        rest: &[&str],
        req: &Request,
        caller: &Caller,
    ) -> Option<Response> {
        let who = caller.name().to_string();
        let body = || serde_json::from_slice::<Value>(&req.body).unwrap_or(Value::Null);
        Some(match (m, rest) {
            ("GET", ["rollouts"]) => {
                let mut list: Vec<Rollout> =
                    self.store.read(|d| d.rollouts.values().cloned().collect());
                list.sort_by_key(|r| std::cmp::Reverse(r.created));
                let list: Vec<Value> = list.iter().map(|r| self.rollout_view(r, false)).collect();
                Response::json(200, &json!({ "rollouts": list }))
            }
            ("POST", ["rollouts", "preview"]) => {
                let sel: BTreeMap<String, String> =
                    serde_json::from_value(body()["selector"].clone()).unwrap_or_default();
                let pkg = body()["package"].as_str().unwrap_or("").to_string();
                let devs = self.targets_for(&sel);
                let canary = body()["canary"].as_u64().unwrap_or(1) as u32;
                let steps: Vec<u32> =
                    serde_json::from_value(body()["steps"].clone()).unwrap_or(vec![25, 50, 100]);
                let (wave_of, waves) = plan(devs.len(), canary, &steps);
                let mut sizes = vec![0; waves];
                for w in &wave_of {
                    sizes[*w] += 1;
                }
                let mut versions: BTreeMap<String, usize> = BTreeMap::new();
                for d in &devs {
                    *versions
                        .entry(running(d, &pkg).map_or("not installed".into(), |r| r.0))
                        .or_default() += 1;
                }
                Response::json(
                    200,
                    &json!({"devices": devs.len(), "waves": sizes, "versions": versions}),
                )
            }
            ("POST", ["rollouts"])
                if body()["ignore_windows"] == json!(true)
                    && caller.role < crate::users::Role::Admin =>
            {
                Response::error(
                    403,
                    "forbidden",
                    "only an admin may roll out outside maintenance windows",
                )
            }
            ("POST", ["rollouts"]) => match self.create_rollout(&body(), &who) {
                Ok(r) => {
                    let v = self.rollout_view(&r, true);
                    let msg = format!(
                        "{} {} {} on {} device(s) in {} wave(s){}",
                        r.id,
                        r.package,
                        r.version,
                        r.targets.len(),
                        r.waves,
                        if r.state == State::Proposed {
                            ", waiting for approval"
                        } else {
                            ""
                        }
                    );
                    let res = self.store.update(|tx| {
                        tx.put(r)?;
                        tx.event("rollout.create", "", &who, msg);
                        Ok::<_, String>(())
                    });
                    match res {
                        Ok(()) => {
                            self.rollouts_tick();
                            Response::json(201, &v)
                        }
                        Err(e) => Response::error(500, "store", &e),
                    }
                }
                Err(r) => r,
            },
            ("GET", ["rollouts", id]) => match self.store.read(|d| d.rollouts.get(*id).cloned()) {
                Some(r) => Response::json(200, &self.rollout_view(&r, true)),
                None => Response::error(404, "not_found", "no such rollout"),
            },
            ("POST", ["rollouts", id, action @ ("approve" | "reject")]) => {
                self.decide(id, action, req, caller)
            }
            ("POST", ["rollouts", id, action @ ("pause" | "resume" | "abort" | "rollback")]) => {
                let now = self.now();
                let r = self.store.update(|tx| {
                    let Some(mut r) = tx.data.rollouts.get(*id).cloned() else {
                        return Err(Response::error(404, "not_found", "no such rollout"));
                    };
                    let ok = match (*action, r.state) {
                        ("pause", State::Running) => {
                            r.state = State::Paused;
                            true
                        }
                        ("resume", State::Paused) => {
                            r.state = State::Running;
                            // The pause does not count against the
                            // install timeout or the deadline.
                            let paused = now.saturating_sub(r.updated);
                            for t in r.targets.values_mut() {
                                if t.state == TargetState::Updating {
                                    t.since += paused;
                                }
                            }
                            true
                        }
                        ("abort", State::Proposed | State::Running | State::Paused) => {
                            r.state = State::Aborted;
                            true
                        }
                        (
                            "rollback",
                            State::Running | State::Paused | State::Done | State::Aborted,
                        ) => {
                            Self::roll_back(tx, &mut r, now);
                            r.state = State::RolledBack;
                            r.reason = format!("rolled back by {who}");
                            true
                        }
                        _ => false,
                    };
                    if !ok {
                        return Err(Response::error(
                            409,
                            "state",
                            &format!("cannot {action} a {:?} rollout", r.state),
                        ));
                    }
                    r.updated = now;
                    let msg = format!("{} {} {}: {action}", r.id, r.package, r.version);
                    tx.put(r.clone())
                        .map_err(|e| Response::error(500, "store", &e))?;
                    tx.event(&format!("rollout.{action}"), "", &who, msg);
                    Ok(r)
                });
                match r {
                    Ok(r) => Response::json(200, &self.rollout_view(&r, true)),
                    Err(e) => e,
                }
            }
            (_, ["rollouts", ..]) => {
                Response::error(405, "method_not_allowed", "method not allowed")
            }
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;
    use std::sync::atomic::Ordering;

    #[test]
    fn waves_grow_from_the_canary() {
        assert_eq!(
            plan(10, 1, &[25, 50, 100]),
            (vec![0, 1, 1, 2, 2, 3, 3, 3, 3, 3], 4)
        );
        assert_eq!(plan(1, 1, &[25, 50, 100]).1, 1);
        assert_eq!(plan(4, 2, &[100]), (vec![0, 0, 1, 1], 2));
        assert_eq!(plan(3, 5, &[]), (vec![0, 0, 0], 1));
    }

    struct T {
        app: App,
        dir: std::path::PathBuf,
    }
    impl Drop for T {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    /// `n` devices running meter 1.0.0, heartbeats written straight to the
    /// store (the signing path has its own tests).
    fn fleet(name: &str, n: usize) -> T {
        let dir = std::env::temp_dir().join(format!("es-fleet-ro-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = App::new(Store::open(&dir).unwrap());
        app.clock.store(1000, Ordering::Relaxed);
        app.store.update(|tx| {
            for i in 0..n {
                let mut d: Device = serde_json::from_value(json!({
                    "id": format!("d{i:02}"), "name": format!("gw-{i:02}"), "public_key": "", "enrolled": 0,
                    "labels": if i == 3 { json!({"ring": "canary", "site": "a"}) } else { json!({"site": "a"}) },
                }))
                .unwrap();
                d.status = json!({"plugins": [{"name": "meter", "version": "1.0.0", "state": "running", "restarts": 0}]});
                tx.put(d).unwrap();
                tx.data.live.insert(format!("d{i:02}"), crate::store::Live { last_seen: 1000, online: true, written: 0 });
            }
        });
        T { app, dir }
    }

    impl T {
        fn at(&self, t: u64) {
            self.app.clock.store(t, Ordering::Relaxed);
        }
        /// Every device pinned to a version "installs" it with this state.
        fn devices_follow_pins(&self, state: &str, restarts: u64) {
            self.app.store.update(|tx| {
                let ids: Vec<String> = tx.data.devices.keys().cloned().collect();
                for id in ids {
                    let mut d = tx.data.devices[&id].clone();
                    if let Some(v) = d.pins.get("meter").cloned() {
                        let bad = v == "1.2.0";
                        d.status["plugins"][0]["version"] = json!(v);
                        d.status["plugins"][0]["state"] =
                            json!(if bad { state } else { "running" });
                        d.status["plugins"][0]["restarts"] = json!(if bad { restarts } else { 0 });
                    }
                    tx.put(d).unwrap();
                }
            });
        }
        fn create(&self, body: Value) -> Rollout {
            let r = self
                .app
                .create_rollout(&body, "ops")
                .map_err(|r| String::from_utf8(r.body).unwrap())
                .unwrap();
            let id = r.id.clone();
            self.app.store.update(|tx| tx.put(r)).unwrap();
            self.get(&id)
        }
        fn get(&self, id: &str) -> Rollout {
            self.app.store.read(|d| d.rollouts[id].clone())
        }
        fn pin(&self, dev: &str) -> Option<String> {
            self.app
                .store
                .read(|d| d.devices[dev].pins.get("meter").cloned())
        }
    }

    #[test]
    fn a_good_version_goes_through_every_wave() {
        let t = fleet("good", 8);
        let r = t.create(
            json!({"package": "meter", "version": "1.1.0", "soak": 10, "steps": [50, 100]}),
        );
        assert_eq!(r.waves, 3);
        // The ring=canary device goes first.
        assert_eq!(r.targets["d03"].wave, 0);
        let mut now = 1000;
        for _ in 0..20 {
            t.app.rollouts_tick();
            t.devices_follow_pins("running", 0);
            now += 6;
            t.at(now);
        }
        let r = t.get(&r.id);
        assert_eq!(r.state, State::Done, "{r:?}");
        assert!(r.targets.values().all(|x| x.state == TargetState::Healthy));
        assert_eq!(t.pin("d07").as_deref(), Some("1.1.0"));
        let kinds: Vec<String> = t
            .app
            .store
            .read(|d| d.events.iter().map(|e| e.kind.clone()).collect());
        assert_eq!(kinds.iter().filter(|k| *k == "rollout.wave").count(), 3);
        assert!(kinds.contains(&"rollout.done".to_string()));
    }

    #[test]
    fn a_device_outside_its_window_waits_and_an_admin_may_skip_the_wait() {
        let t = fleet("window", 4);
        // 1970-01-01 was a Thursday; the clock starts at 00:16 UTC.
        let w = crate::windows::from_body(
            &json!({"name": "night", "selector": {"site": "a"},
                    "slots": [{"days": ["thu"], "start": "01:00", "end": "02:00"}]}),
            "ops",
            1000,
        )
        .unwrap();
        t.app.store.update(|tx| tx.put(w)).unwrap();
        let r =
            t.create(json!({"package": "meter", "version": "1.1.0", "soak": 10, "timeout": 30}));
        t.app.rollouts_tick();
        let got = t.get(&r.id);
        assert_eq!(t.pin("d03"), None, "the window is closed");
        assert_eq!(got.targets["d03"].state, TargetState::Pending);
        assert_eq!(got.targets["d03"].detail, WAITING);
        let v = t.app.rollout_view(&got, false);
        assert_eq!(v["counts"]["waiting_window"], 1, "{v}");
        // Long after the timeout, still no failure: it only waits.
        t.at(3000);
        t.app.rollouts_tick();
        assert_eq!(t.get(&r.id).state, State::Running);
        assert_eq!(t.get(&r.id).targets["d03"].state, TargetState::Pending);
        t.at(3600 + 60);
        t.app.rollouts_tick();
        assert_eq!(t.pin("d03").as_deref(), Some("1.1.0"), "open at 01:01");
        assert_eq!(t.get(&r.id).targets["d03"].detail, "");
        let waits = t.app.store.read(|d| {
            d.events
                .iter()
                .filter(|e| e.kind == "rollout.waiting")
                .count()
        });
        assert_eq!(waits, 1, "one event, not one per tick");

        // An urgent rollout: only an admin may ignore the windows.
        t.at(8000);
        let body = json!({"package": "meter", "version": "1.2.0", "ignore_windows": true});
        let req = |b: &Value| Request {
            method: "POST".into(),
            path: "/api/v1/rollouts".into(),
            body: serde_json::to_vec(b).unwrap(),
            ..Default::default()
        };
        let mut op = Caller::test("op");
        op.role = crate::users::Role::Operator;
        t.app
            .store
            .update(|tx| {
                let mut x = tx.data.rollouts[&r.id].clone();
                x.state = State::Aborted;
                tx.put(x)
            })
            .unwrap();
        let res = t
            .app
            .rollout_api("POST", &["rollouts"], &req(&body), &op)
            .unwrap();
        assert_eq!(res.status, 403);
        let res = t
            .app
            .rollout_api("POST", &["rollouts"], &req(&body), &Caller::test("admin"))
            .unwrap();
        assert_eq!(res.status, 201, "{}", String::from_utf8_lossy(&res.body));
        assert_eq!(t.pin("d03").as_deref(), Some("1.2.0"), "pinned at once");
    }

    #[test]
    fn a_proposed_rollout_waits_for_another_admin() {
        use crate::users::Role;
        let t = fleet("approval", 3);
        t.app.require_approval.store(true, Ordering::Relaxed);
        let call = |path: &[&str], body: &str, name: &str, role: Role| {
            let caller = crate::api::Caller {
                role,
                ..crate::api::Caller::test(name)
            };
            let req = Request {
                method: "POST".into(),
                body: body.as_bytes().to_vec(),
                ..Default::default()
            };
            let r = t.app.rollout_api("POST", path, &req, &caller).unwrap();
            let v: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
            (r.status, v)
        };
        let (s, v) = call(
            &["rollouts"],
            r#"{"package": "meter", "version": "1.1.0", "steps": [100]}"#,
            "olga",
            Role::Operator,
        );
        assert_eq!(s, 201, "{v}");
        assert_eq!(v["state"], "proposed");
        let id = v["id"].as_str().unwrap().to_string();
        // Nothing moves while it waits, and the package takes no other.
        for _ in 0..3 {
            t.app.rollouts_tick();
        }
        assert!((0..3).all(|i| t.pin(&format!("d{i:02}")).is_none()));
        let (s, _) = call(
            &["rollouts"],
            r#"{"package": "meter", "version": "1.2.0"}"#,
            "olga",
            Role::Operator,
        );
        assert_eq!(s, 409);
        let path = ["rollouts", id.as_str(), "approve"];
        // Not an operator, not the proposer herself as an admin.
        assert_eq!(call(&path, "", "otto", Role::Operator).0, 403);
        let (s, v) = call(&path, "", "olga", Role::Admin);
        assert_eq!(
            (s, v["error"]["code"].as_str()),
            (403, Some("own_proposal"))
        );
        // Another operator may not reject it either.
        let reject = ["rollouts", id.as_str(), "reject"];
        assert_eq!(call(&reject, "", "otto", Role::Operator).0, 403);
        let (s, v) = call(&path, r#"{"note": "change 42"}"#, "ada", Role::Admin);
        assert_eq!(s, 200, "{v}");
        assert_eq!(v["state"], "running");
        assert_eq!(v["approved_by"], "ada");
        assert_eq!(t.pin("d00").as_deref(), Some("1.1.0"));
        assert_eq!(call(&path, "", "ada", Role::Admin).0, 409);
        let ev = t.app.store.read(|d| {
            d.events.iter().any(|e| {
                e.kind == "rollout.approve" && e.actor == "ada" && e.message.contains("change 42")
            })
        });
        assert!(ev);

        // A proposal its author withdraws, and one an admin rejects.
        let mut ids = Vec::new();
        for pkg in ["other", "third"] {
            let (s, v) = call(
                &["rollouts"],
                &format!(r#"{{"package": "{pkg}", "version": "2.0.0"}}"#),
                "olga",
                Role::Operator,
            );
            assert_eq!(s, 201, "{v}");
            ids.push(v["id"].as_str().unwrap().to_string());
        }
        let (s, v) = call(&["rollouts", &ids[0], "reject"], "", "olga", Role::Operator);
        assert_eq!((s, v["state"].as_str()), (200, Some("aborted")));
        assert!(v["reason"]
            .as_str()
            .unwrap()
            .starts_with("withdrawn by olga"));
        let (s, v) = call(
            &["rollouts", &ids[1], "reject"],
            r#"{"note":"not this week"}"#,
            "ada",
            Role::Admin,
        );
        assert_eq!(s, 200);
        assert_eq!(v["reason"], "rejected by ada: not this week");
    }

    #[test]
    fn a_window_that_never_opens_skips_its_targets_after_window_wait() {
        let t = fleet("window-wait", 4);
        let w = crate::windows::from_body(
            &json!({"name": "never now", "slots": [{"days": ["mon"], "start": "01:00", "end": "02:00"}]}),
            "ops",
            1000,
        )
        .unwrap();
        t.app.store.update(|tx| tx.put(w)).unwrap();
        let r = t.create(json!({"package": "meter", "version": "1.1.0", "soak": 10,
                                "window_wait": 100, "steps": [100]}));
        let mut now = 1000;
        for _ in 0..20 {
            t.app.rollouts_tick();
            now += 60;
            t.at(now);
        }
        let r = t.get(&r.id);
        assert_eq!(r.state, State::Done, "{r:?}");
        assert!(
            r.targets.values().all(|x| x.state == TargetState::Skipped
                && x.detail.contains("did not open within 100 s")),
            "{r:?}"
        );
        assert!(
            (0..4).all(|i| t.pin(&format!("d{i:02}")).is_none()),
            "nothing pinned"
        );
        let skipped = t.app.store.read(|d| {
            d.events
                .iter()
                .filter(|e| e.kind == "rollout.window_skipped")
                .count()
        });
        assert_eq!(skipped, 4);
    }

    #[test]
    fn a_bad_version_halts_at_the_canary_and_is_rolled_back() {
        let t = fleet("bad", 8);
        let r = t.create(json!({"package": "meter", "version": "1.2.0", "soak": 10}));
        t.app.rollouts_tick();
        assert_eq!(t.pin("d03").as_deref(), Some("1.2.0"));
        assert_eq!(t.pin("d00"), None, "only the canary is pinned");
        t.devices_follow_pins("backoff", 4);
        t.at(1005);
        t.app.rollouts_tick();
        let r = t.get(&r.id);
        assert_eq!(r.state, State::RolledBack, "{r:?}");
        assert_eq!(r.targets["d03"].state, TargetState::RolledBack);
        assert_eq!(r.targets["d00"].state, TargetState::Pending);
        // Pinned back to the version it ran.
        assert_eq!(t.pin("d03").as_deref(), Some("1.0.0"));
        assert!(t
            .app
            .store
            .read(|d| d.events.iter().any(|e| e.kind == "rollout.halted")));
        // Nothing moves after the halt.
        t.at(2000);
        t.app.rollouts_tick();
        assert_eq!(t.pin("d00"), None);
    }

    #[test]
    fn the_agent_rolls_out_like_a_package_and_halts_where_it_rolled_back() {
        let t = fleet("agent", 6);
        // d05 was installed without --runtime-root: not a target.
        t.app.store.update(|tx| {
            let ids: Vec<String> = tx.data.devices.keys().cloned().collect();
            for id in ids {
                let mut d = tx.data.devices[&id].clone();
                if id != "d05" {
                    d.status["runtime"] = json!({"edgeslotd": {"version": "1.0.0"},
                                                 "edgeslot": {"version": "1.0.0", "update": "ok",
                                                              "tried": "1.0.0"}});
                }
                tx.put(d).unwrap();
            }
        });
        // Devices follow their `edgeslot` pin; 3.0.0 rolls back on the device.
        let follow = || {
            t.app.store.update(|tx| {
                let ids: Vec<String> = tx.data.devices.keys().cloned().collect();
                for id in ids {
                    let mut d = tx.data.devices[&id].clone();
                    match d.pins.get("edgeslot").map(String::as_str) {
                        Some("3.0.0") => d.status["failed"] = json!([["edgeslot", "3.0.0"]]),
                        Some(v) => {
                            d.status["runtime"]["edgeslot"] =
                                json!({"version": v, "update": "ok", "tried": v});
                        }
                        None => {}
                    }
                    tx.put(d).unwrap();
                }
            })
        };
        let r =
            t.create(json!({"package": "edgeslot", "version": "2.0.0", "soak": 5, "steps": [100]}));
        assert_eq!(r.targets.len(), 5, "d05 has no agent slot");
        assert!(!r.targets.contains_key("d05"));
        let mut now = 1000;
        for _ in 0..10 {
            t.app.rollouts_tick();
            follow();
            now += 6;
            t.at(now);
        }
        let r = t.get(&r.id);
        assert_eq!(r.state, State::Done, "{r:?}");
        let v = t
            .app
            .store
            .read(|d| d.devices["d00"].status["runtime"]["edgeslot"]["version"].clone());
        assert_eq!(v, "2.0.0");

        let r = t.create(json!({"package": "edgeslot", "version": "3.0.0", "soak": 5}));
        t.app.rollouts_tick();
        follow();
        t.at(now + 6);
        t.app.rollouts_tick();
        let r = t.get(&r.id);
        assert_eq!(r.state, State::RolledBack, "{r:?}");
        assert_eq!(r.targets["d03"].state, TargetState::RolledBack);
        let pin = t
            .app
            .store
            .read(|d| d.devices["d03"].pins.get("edgeslot").cloned());
        assert_eq!(pin.as_deref(), Some("2.0.0"), "pinned back");

        // Only devices with the slot: none here.
        let err = t
            .app
            .create_rollout(
                &json!({"package": "edgeslotd", "version": "2.0.0", "selector": {"ring": "x"}}),
                "ops",
            )
            .unwrap_err();
        assert_eq!(err.status, 400);
        t.app.store.update(|tx| {
            let mut d = tx.data.devices["d05"].clone();
            d.labels.insert("ring".into(), "x".into());
            tx.put(d).unwrap();
        });
        let err = t
            .app
            .create_rollout(
                &json!({"package": "edgeslotd", "version": "2.0.0", "selector": {"ring": "x"}}),
                "ops",
            )
            .unwrap_err();
        assert!(String::from_utf8_lossy(&err.body).contains("--runtime-root"));
    }

    #[test]
    fn a_device_stuck_on_trial_times_out_and_counts_as_a_failure() {
        let t = fleet("stuck", 3);
        // Every device has the agent slot; d00 keeps the new version on
        // trial forever (its heartbeat never reaches the end of the trial).
        t.app.store.update(|tx| {
            let ids: Vec<String> = tx.data.devices.keys().cloned().collect();
            for id in ids {
                let mut d = tx.data.devices[&id].clone();
                d.status["runtime"] =
                    json!({"edgeslot": {"version": "1.0.0", "update": "ok", "tried": "1.0.0"}});
                tx.put(d).unwrap();
            }
        });
        let follow = || {
            t.app.store.update(|tx| {
                let ids: Vec<String> = tx.data.devices.keys().cloned().collect();
                for id in ids {
                    let mut d = tx.data.devices[&id].clone();
                    if let Some(v) = d.pins.get("edgeslot").cloned() {
                        let update = if id == "d00" { "" } else { "ok" };
                        d.status["runtime"]["edgeslot"] =
                            json!({"version": v, "update": update, "tried": v});
                    }
                    tx.put(d).unwrap();
                }
            })
        };
        let r = t.create(
            json!({"package": "edgeslot", "version": "2.0.0", "canary": 1,
                                "steps": [100], "soak": 10, "timeout": 60, "max_failures": 1}),
        );
        assert_eq!(r.deadline(), 60 + 30 + 600);
        t.app.rollouts_tick();
        follow();
        t.at(1100);
        t.app.rollouts_tick();
        let r = t.get(&r.id);
        assert_eq!(r.targets["d00"].state, TargetState::Updating);
        assert!(r.targets["d00"].detail.contains("on trial"), "{r:?}");
        // A pause of an hour does not count.
        let post = |what: &str| {
            let caller = crate::api::Caller::test("ops");
            let req = Request {
                method: "POST".into(),
                ..Default::default()
            };
            let path = ["rollouts", r.id.as_str(), what];
            t.app
                .rollout_api("POST", &path, &req, &caller)
                .unwrap()
                .status
        };
        assert_eq!(post("pause"), 200);
        t.at(4700);
        assert_eq!(post("resume"), 200);
        t.app.rollouts_tick();
        assert_eq!(t.get(&r.id).targets["d00"].state, TargetState::Updating);
        // Past the deadline: timed out, a failure; the limit of 1 halts.
        t.at(4700 + 691);
        t.app.rollouts_tick();
        let r = t.get(&r.id);
        assert_eq!(r.state, State::RolledBack, "{r:?}");
        assert!(r.reason.contains("1 device(s) failed"), "{}", r.reason);
        let v = t.app.rollout_view(&r, true);
        assert_eq!(v["counts"]["rolled_back"], 1);
        let ev = t.app.store.read(|d| {
            d.events.iter().any(|e| {
                e.kind == "rollout.device_failed" && e.message.contains("not healthy 690 s")
            })
        });
        assert!(ev);
        // An explicit deadline is kept.
        let r = t.create(json!({"package": "meter", "version": "1.1.0", "deadline": 120}));
        assert_eq!(r.deadline(), 120);
    }

    #[test]
    fn a_device_that_rolls_back_itself_fails_and_offline_ones_are_skipped() {
        let t = fleet("skip", 3);
        // d01 is offline and never installs; d00 rolls back on the device.
        t.app.store.update(|tx| {
            tx.data.live.get_mut("d01").unwrap().online = false;
        });
        let r = t.create(
            json!({"package": "meter", "version": "1.1.0", "canary": 2, "steps": [100],
                                "soak": 0, "timeout": 30, "max_failures": 2}),
        );
        t.app.rollouts_tick();
        t.app.store.update(|tx| {
            let mut d = tx.data.devices["d00"].clone();
            d.status["failed"] = json!([["meter", "1.1.0"]]);
            tx.put(d).unwrap();
        });
        t.at(1040);
        t.app.rollouts_tick();
        let r = t.get(&r.id);
        assert_eq!(r.targets["d00"].state, TargetState::Failed);
        assert_eq!(r.targets["d01"].state, TargetState::Skipped);
        assert_eq!(
            r.state,
            State::Running,
            "one failure is under the limit of 2"
        );
        // The last wave: d02 follows and the rollout is done.
        t.app.rollouts_tick();
        t.devices_follow_pins("running", 0);
        t.app.rollouts_tick();
        let r = t.get(&r.id);
        assert_eq!(r.targets["d02"].state, TargetState::Healthy);
        assert_eq!(r.state, State::Done);
        assert_eq!(
            t.pin("d00").as_deref(),
            Some("1.0.0"),
            "failed device pinned back"
        );
    }

    #[test]
    fn rollouts_are_checked_paused_and_rolled_back_by_hand() {
        let t = fleet("api", 4);
        assert!(t
            .app
            .create_rollout(&json!({"package": "meter"}), "ops")
            .is_err());
        assert!(t
            .app
            .create_rollout(
                &json!({"package": "meter", "version": "1", "selector": {"site": "b"}}),
                "ops"
            )
            .is_err());
        let r = t.create(json!({"package": "meter", "version": "1.1.0"}));
        let again = t
            .app
            .create_rollout(&json!({"package": "meter", "version": "1.1.1"}), "ops");
        assert_eq!(again.unwrap_err().status, 409);
        let caller = Caller::test("ops");
        let post = |a: &str| {
            let req = Request {
                method: "POST".into(),
                ..Default::default()
            };
            t.app
                .rollout_api("POST", &["rollouts", &r.id, a], &req, &caller)
                .unwrap()
                .status
        };
        t.app.rollouts_tick();
        assert_eq!(post("resume"), 409);
        assert_eq!(post("pause"), 200);
        assert_eq!(post("rollback"), 200);
        assert_eq!(t.get(&r.id).state, State::RolledBack);
        assert_eq!(t.pin("d03").as_deref(), Some("1.0.0"));
        assert_eq!(post("pause"), 409);
    }
}
