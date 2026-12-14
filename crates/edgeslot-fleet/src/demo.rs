//! Demo mode (`serve --demo N`): simulated devices that enroll and send
//! signed heartbeats through the same code paths as real ones, plus a
//! backfilled history. The panel shows a banner whenever it is on: every
//! device, number and event it shows is simulated.

use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use edgeslotd::sign::{keygen, Signer};
use serde_json::{json, Value};

use crate::api::App;
use crate::devices::{H_DEVICE, H_NONCE, H_SIGNATURE, H_TIME};
use crate::http::Request;
use crate::store::{self, Sample};

const SITES: [&str; 4] = ["izmir", "bursa", "kocaeli", "ankara"];
const ROLES: [&str; 4] = ["gw", "line", "meter", "hvac"];
/// Seconds between simulated heartbeats.
pub const EVERY: u64 = 5;

struct Sim {
    key: Signer,
    id: String,
    arch: &'static str,
    version: &'static str,
    plugins: Vec<Plug>,
    /// Updates this device rolled back after a failed health check.
    failed: Vec<(String, String)>,
    /// What it did with each configuration set, as the agent reports it.
    configs: serde_json::Map<String, Value>,
    mem_total: u64,
    booted: u64,
}

/// One simulated plugin and the update it is going through, if any.
struct Plug {
    name: String,
    version: String,
    /// Version to install and when.
    pending: Option<(String, u64)>,
    /// Version it ran before the last update, and when that update landed.
    previous: Option<(String, u64)>,
}

/// The release that crash-loops after installing: it is what the demo's
/// rollouts halt and roll back on.
pub const BAD: (&str, &str) = ("modbus-reader", "1.5.0");
/// How long a bad update crash-loops before the device rolls it back.
const BAD_FOR: u64 = 25;

impl Sim {
    /// Follows the server's pins as the agent does: installs a pinned
    /// version a few seconds later (unless it already rolled that one
    /// back), and rolls a crash-looping update back on its own.
    fn follow(&mut self, answer: &Value, t: u64, rng: &mut Lcg) {
        // Configuration: applied when the plugin is there (the demo does
        // not check signatures: the real agent does, docs/FLEET.md).
        for c in answer["configs"].as_array().into_iter().flatten() {
            let (Some(id), Some(plugin), Some(rev)) =
                (c["id"].as_str(), c["plugin"].as_str(), c["rev"].as_u64())
            else {
                continue;
            };
            if c.get("content").is_none() {
                continue;
            }
            let has = self.plugins.iter().any(|p| p.name == plugin);
            let content = c["content"].as_str().unwrap_or("");
            let (state, error) = if !has {
                ("waiting", format!("{plugin} is not installed"))
            } else if content.contains(BAD_SETTING) {
                (
                    "failed",
                    format!("{plugin} refused the file: poll_ms must be at least 100"),
                )
            } else {
                ("applied", String::new())
            };
            self.configs.insert(
                id.to_string(),
                json!({"plugin": plugin, "file": c["file"], "rev": rev,
                       "state": state, "error": error}),
            );
        }
        let pins = answer["pins"].as_object().cloned().unwrap_or_default();
        for p in self.plugins.iter_mut() {
            let Some(want) = pins.get(&p.name).and_then(|v| v.as_str()) else {
                continue;
            };
            let skip = self.failed.iter().any(|f| f.0 == p.name && f.1 == want);
            let queued = p.pending.as_ref().is_some_and(|q| q.0 == want);
            if p.version != want && !skip && !queued {
                p.pending = Some((want.to_string(), t + 3 + rng.below(8)));
            }
        }
        for p in self.plugins.iter_mut() {
            if let Some((v, at)) = p.pending.clone() {
                if t >= at {
                    p.previous = Some((std::mem::replace(&mut p.version, v), t));
                    p.pending = None;
                }
            }
            if let Some((prev, at)) = p.previous.clone() {
                if (p.name.as_str(), p.version.as_str()) == BAD && t >= at + BAD_FOR {
                    let bad = std::mem::replace(&mut p.version, prev);
                    self.failed.push((p.name.clone(), bad));
                    p.previous = None;
                }
            }
        }
    }
}

/// A small deterministic generator: the same demo every time.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
}

fn request(
    app: &App,
    method: &str,
    path: &str,
    body: &Value,
    sign: Option<(&Sim, u64)>,
) -> (u16, Value) {
    let body = body.to_string().into_bytes();
    let mut r = Request {
        method: method.into(),
        path: path.into(),
        body,
        ..Default::default()
    };
    if let Some((sim, t)) = sign {
        let nonce = store::hex(&store::random(8));
        let sig = sim.key.sign_request(method, path, t, &nonce, &r.body);
        r.headers = vec![
            (H_DEVICE.into(), sim.id.clone()),
            (H_TIME.into(), t.to_string()),
            (H_NONCE.into(), nonce),
            (H_SIGNATURE.into(), sig),
        ];
    }
    let resp = app.handle(&r);
    (
        resp.status,
        serde_json::from_slice(&resp.body).unwrap_or(Value::Null),
    )
}

/// A stable pseudo-random number for device `i` in time slot `slot`.
fn mix(i: usize, slot: u64) -> u64 {
    let mut x =
        (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ slot.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 31;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 29)
}

/// Which plugin of device `i` (with `plugins` plugins) is failing at `t`,
/// if any: one device has a plugin crash-looping all along, others go
/// through short rough patches in their third plugin (meter, node-red),
/// so the plugins the demo's rollouts move are only hit by a bad release.
fn failing(i: usize, plugins: usize, t: u64) -> Option<usize> {
    if i % 11 == 3 {
        return Some(0);
    }
    (plugins > 2 && mix(i + 1000, t / 600) % 12 == 0).then_some(2)
}

/// Device `i` is offline at `t`, counting the story's outage.
fn down(story: &Option<Story>, i: usize, n: usize, t: u64) -> bool {
    offline(i, n, t) || story.as_ref().is_some_and(|s| s.outage(i, t))
}

/// Device `i` is offline at `t`: the last one stays down, the others drop
/// out now and then for a few minutes (a site's network, a power cut).
fn offline(i: usize, n: usize, t: u64) -> bool {
    (i == n - 1 && n > 4) || mix(i, t / 300) % 70 == 0
}

/// Memory in use: a slow per-device wave (a 4 h triangle, 15-25 % of the
/// total), a little noise, and more while a plugin crash-loops.
fn memory(sim: &Sim, i: usize, t: u64, rng: &mut Lcg) -> u64 {
    let period = 4 * 3600;
    let phase = (t + i as u64 * 1777) % period;
    let tri = if phase < period / 2 {
        phase
    } else {
        period - phase
    };
    let base = sim.mem_total * 15 / 100 + sim.mem_total / 10 * tri / (period / 2);
    let crash = if failing(i, sim.plugins.len(), t).is_some() {
        sim.mem_total / 50
    } else {
        0
    };
    base + crash + rng.below(sim.mem_total / 200 + 1)
}

fn heartbeat(sim: &Sim, i: usize, t: u64, rng: &mut Lcg) -> Value {
    let fail = failing(i, sim.plugins.len(), t);
    let plugins: Vec<Value> = sim
        .plugins
        .iter()
        .enumerate()
        .map(|(k, p)| {
            let crash = p
                .previous
                .as_ref()
                .filter(|_| (p.name.as_str(), p.version.as_str()) == BAD);
            let bad = fail == Some(k) || crash.is_some();
            let restarts = match crash {
                Some((_, at)) => 1 + t.saturating_sub(*at) / 4,
                None if bad => 3 + (t / 60) % 20,
                None => 0,
            };
            json!({
                "name": p.name,
                "version": p.version,
                "state": if bad { "backoff" } else { "running" },
                "restarts": restarts,
                "last_exit": if bad { json!("code 1") } else { Value::Null },
                "rss_kb": 900 + rng.below(2600),
                "update": "applied",
            })
        })
        .collect();
    // The agent follows the runtime's release, older boards one behind.
    let agent = if i % 7 == 3 { "0.0.0" } else { sim.version };
    json!({
        "version": sim.version,
        "agent": agent,
        "runtime": {"edgeslotd": {"version": sim.version, "update": "ok"},
                    "edgeslot": {"version": agent, "update": "ok"}},
        "arch": sim.arch,
        "every": EVERY,
        "uptime": t.saturating_sub(sim.booted),
        "mem_kb": memory(sim, i, t, rng),
        "mem_total_kb": sim.mem_total,
        "channel": "stable",
        "plugins": plugins,
        "failed": sim.failed.iter().map(|(n, v)| json!([n, v])).collect::<Vec<_>>(),
        "configs": sim.configs,
        "preview": preview(sim, i, t, fail),
    })
}

/// What the demo's plugins measure: the meter reader's grid values (energy
/// counting up through the day) and the cabinet temperature; a plugin that
/// is failing keeps its last values, so they age in the panel.
fn preview(sim: &Sim, i: usize, t: u64, fail: Option<usize>) -> Value {
    let mut out = serde_json::Map::new();
    let wave = |period: u64, phase: u64| {
        let x = ((t + phase) % period) as f64 / period as f64 * std::f64::consts::TAU;
        x.sin()
    };
    let round = |v: f64, d: i32| (v * 10f64.powi(d)).round() / 10f64.powi(d);
    for (k, p) in sim.plugins.iter().enumerate() {
        let at = if fail == Some(k) { t - t % 900 } else { t };
        let values = match p.name.as_str() {
            "modbus-reader" => {
                let kw = 18.0 + (i % 7) as f64 * 4.0 + 6.0 * wave(3600, i as u64 * 311);
                let kwh = 120_000.0 + i as f64 * 9_731.0 + (at as f64 / 3600.0 % 10_000.0) * 22.0;
                json!({"voltage_v": round(229.0 + 3.0 * wave(600, i as u64 * 97), 1),
                       "current_a": round(kw * 1000.0 / 230.0 / 3.0, 1),
                       "power_kw": round(kw, 2),
                       "energy_kwh": round(kwh, 1)})
            }
            "meter" => {
                json!({"temperature_c": round(31.0 + (i % 5) as f64 + 4.0 * wave(7200, i as u64 * 53), 1),
                              "humidity_pct": round(42.0 + 8.0 * wave(5400, i as u64 * 7), 0)})
            }
            _ => continue,
        };
        out.insert(p.name.clone(), json!({"values": values, "time": at}));
    }
    Value::Object(out)
}

/// A real signed package repository for the demo (`<data>/demo-repo`,
/// release key under `<data>/demo-keys`): small packages with the plugin
/// names and versions the simulated devices report.
pub fn repo(data: &Path) -> Result<crate::releases::Repo, String> {
    let dir = data.join("demo-repo");
    let keys = data.join("demo-keys");
    let trust = keys.join("trusted");
    if !dir.join(edgeslot_tool::index::INDEX).exists() {
        std::fs::create_dir_all(&trust).map_err(|e| e.to_string())?;
        let base = keys.join("release");
        if !base.with_extension("key").exists() {
            keygen(&base, "edgeslot demo release key")?;
        }
        std::fs::copy(base.with_extension("pub"), trust.join("release.pub"))
            .map_err(|e| e.to_string())?;
        let signer = Signer::load(&base.with_extension("key"))?;
        let work = data.join("demo-build");
        let releases = [
            ("modbus-reader", "1.4.0", "stable"),
            ("modbus-reader", "1.4.1", "stable"),
            ("modbus-reader", "1.4.2", "stable"),
            ("modbus-reader", "1.5.0", "canary"),
            ("mqtt-bridge", "2.0.0", "stable"),
            ("mqtt-bridge", "2.1.0", "stable"),
            ("mqtt-bridge", "2.2.0", "canary"),
            ("meter", "1.0.0", "stable"),
            ("meter", "1.1.0", "stable"),
            ("node-red", "3.1.9", "stable"),
        ];
        for (name, version, channel) in releases {
            let src = work.join(format!("{name}-{version}"));
            std::fs::create_dir_all(&src).map_err(|e| e.to_string())?;
            std::fs::write(
                src.join("slot.toml"),
                format!("name = \"{name}\"\nversion = \"{version}\"\nexec = \"run.sh\"\n"),
            )
            .map_err(|e| e.to_string())?;
            std::fs::write(src.join("run.sh"), "#!/bin/sh\nexec sleep 3600\n")
                .map_err(|e| e.to_string())?;
            let out = work.join(format!("{name}-{version}.slot"));
            edgeslotd::package::pack(&src, &[], &out, Some(&signer))?;
            edgeslot_tool::repo::add(&dir, &[&out], channel, &signer)?;
        }
        let _ = std::fs::remove_dir_all(&work);
    }
    let r = crate::releases::Repo::new(
        dir.to_str().ok_or("demo repo path")?,
        edgeslotd::sign::Trust::from_dir(&trust)?,
    )?;
    Ok(r)
}

/// How much history the demo makes up at start (the panel's longest view).
const BACKFILL: u64 = 24 * 3600;
/// Days of daily availability made up for the monthly report.
const DAILY_BACKFILL: u64 = 62;

/// Enrolls `n` simulated devices (keys under `<data>/demo-keys`), backfills
/// a day of history and keeps them reporting from a thread.
pub fn start(app: Arc<App>, n: usize, data: &Path, story: bool) -> Result<(), String> {
    let mut fleet = prepare(&app, n, data, story)?;
    std::thread::spawn(move || {
        let mut last = app.now();
        loop {
            std::thread::sleep(Duration::from_secs(crate::logs::FOLLOW_EVERY));
            if app.now().saturating_sub(last) >= EVERY {
                last = app.now();
                fleet.beat(&app);
            }
            fleet.logs(&app);
            fleet.tell(&app);
        }
    });
    Ok(())
}

/// Enrolls the fleet, seeds the alert rules and plays the first round.
fn prepare(app: &App, n: usize, data: &Path, story: bool) -> Result<Fleet, String> {
    let mut fleet = enroll(app, n, data)?;
    if story {
        fleet.story = Some(Story {
            t0: app.now(),
            next: 0,
        });
    }
    if app.store.read(|d| d.alert_rules.is_empty()) {
        for (name, kind, minutes) in [
            ("Device offline", "device.offline", 1),
            ("Plugin not running", "plugin.problem", 1),
            ("Rollout halted", "rollout.halted", 0),
            ("Configuration refused", "config.failed", 0),
        ] {
            let r = crate::alerts::AlertRule {
                id: format!("al-demo-{}", kind.replace('.', "-")),
                name: name.into(),
                kind: kind.into(),
                minutes,
                selector: Default::default(),
                targets: vec![],
                enabled: true,
                created: app.now(),
                created_by: "demo".into(),
            };
            app.store.update(|tx| tx.put(r))?;
        }
    }
    fleet.beat(app);
    fleet.tell(app);
    Ok(fleet)
}

/// The simulated devices.
struct Fleet {
    sims: Vec<Sim>,
    rng: Lcg,
    story: Option<Story>,
}

impl Fleet {
    /// One round: every device that is up sends a signed heartbeat and
    /// follows the answer.
    fn beat(&mut self, app: &App) {
        let t = app.now();
        let n = self.sims.len();
        for (i, sim) in self.sims.iter_mut().enumerate() {
            if down(&self.story, i, n, t) {
                continue;
            }
            let path = format!("/api/v1/devices/{}/heartbeat", sim.id);
            let body = heartbeat(sim, i, t, &mut self.rng);
            let (s, answer) = request(app, "POST", &path, &body, Some((sim, t)));
            if s == 200 {
                sim.follow(&answer, t, &mut self.rng);
                // Remote restarts: done at once, as the agent reports them.
                let results: Vec<Value> = answer["actions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|a| {
                        let pid = 400 + self.rng.below(30_000);
                        json!({"id": a["id"], "state": "done",
                               "result": format!("restarted (pid {pid} → {}, running)", pid + 1 + self.rng.below(40))})
                    })
                    .collect();
                if !results.is_empty() {
                    let path = format!("/api/v1/devices/{}/actions/result", sim.id);
                    request(
                        app,
                        "POST",
                        &path,
                        &json!({ "results": results }),
                        Some((sim, t)),
                    );
                }
            }
        }
    }
}

/// A made-up log line of a demo plugin at time `t`.
fn log_line(plugin: &str, t: u64, rng: &mut Lcg) -> String {
    let ts = crate::groups::utc(t);
    let r = rng.next();
    let ms = 4 + r % 40;
    match plugin {
        "modbus-reader" => match r % 9 {
            0 => format!("{ts} WARN  unit 3: timeout after 250 ms, retrying"),
            _ => format!(
                "{ts} INFO  poll unit {} regs 40001..40016 ok in {ms} ms",
                1 + r % 4
            ),
        },
        "mqtt-bridge" => match r % 11 {
            0 => format!("{ts} INFO  broker keepalive ok (rtt {ms} ms)"),
            _ => format!(
                "{ts} INFO  published {} values to plant/line-{}/telemetry",
                8 + r % 9,
                1 + r % 3
            ),
        },
        _ => match r % 7 {
            0 => format!("{ts} DEBUG flow tick, queue depth {}", r % 5),
            _ => format!(
                "{ts} INFO  {plugin}: processed batch of {} records in {ms} ms",
                10 + r % 90
            ),
        },
    }
}

impl Fleet {
    /// Answers the panel's log watches like an agent would.
    fn logs(&mut self, app: &App) {
        let t = app.now();
        let n = self.sims.len();
        for (i, sim) in self.sims.iter().enumerate() {
            let reqs = app.logs.requests(&sim.id, t);
            if reqs.is_empty() || down(&self.story, i, n, t) {
                continue;
            }
            let items: Vec<Value> = reqs
                .iter()
                .map(|r| {
                    let plugin = r["plugin"].as_str().unwrap_or("");
                    if !sim.plugins.iter().any(|p| p.name == plugin) {
                        return json!({"plugin": plugin, "error": format!("/var/lib/edgeslot/{plugin}/plugin.log: No such file or directory (os error 2)")});
                    }
                    let (from, count) = match r["offset"].as_u64() {
                        Some(o) => (t - EVERY.min(2), o),
                        None => (t - 120, 0),
                    };
                    let lines = if count == 0 { 40 } else { 1 + self.rng.next() % 2 };
                    let data: String = (0..lines)
                        .map(|k| log_line(plugin, from + k * (t - from) / lines, &mut self.rng) + "\n")
                        .collect();
                    json!({"plugin": plugin, "offset": count + data.len() as u64, "data": data})
                })
                .collect();
            let path = format!("/api/v1/devices/{}/logs/upload", sim.id);
            request(
                app,
                "POST",
                &path,
                &json!({ "logs": items }),
                Some((sim, t)),
            );
        }
    }
}

/// The setting the story's configuration change gets wrong: the demo
/// devices refuse a file that carries it.
const BAD_SETTING: &str = "poll_ms = 0";

/// The story's site outage: devices of `SITES[OUTAGE_SITE]` are offline
/// from `OUTAGE.0` to `OUTAGE.1` seconds after the start.
const OUTAGE_SITE: usize = 2;
const OUTAGE: (u64, u64) = (110, 220);

/// The investor story (`serve --demo N --story`): chapters at seconds from
/// the start. Every action goes through the same API an operator uses.
const CHAPTERS: [(u64, &str); 8] = [
    (0, "A quiet fleet: four sites, one Modbus configuration for every reader"),
    (10, "Routine update: mqtt-bridge 2.2.0 goes out in waves, two canaries first"),
    (100, "A bad release: modbus-reader 1.5.0 crash-loops on the canaries, the rollout stops and rolls back"),
    (110, "Kocaeli loses its network: its devices go offline and an alert opens"),
    (160, "A wrong setting: poll_ms = 0 is pushed; the devices refuse it and keep the old file"),
    (190, "One click back: the configuration returns to revision 1"),
    (220, "Kocaeli is back online"),
    (350, "Recovered: Kocaeli's and the configuration's alerts closed on their own; the halted rollout waits for a person"),
];

/// Where the story is.
struct Story {
    t0: u64,
    /// The next chapter to act.
    next: usize,
}

impl Story {
    fn outage(&self, i: usize, t: u64) -> bool {
        let at = t.saturating_sub(self.t0);
        i % SITES.len() == OUTAGE_SITE && (OUTAGE.0..OUTAGE.1).contains(&at)
    }
}

/// Calls an operator endpoint as the story's actor.
fn operate(app: &App, method: &str, rest: &[&str], body: Value) -> Result<Value, String> {
    let req = Request {
        method: method.into(),
        path: format!("/api/v1/{}", rest.join("/")),
        body: body.to_string().into_bytes(),
        ..Default::default()
    };
    let who = crate::api::Caller {
        token: String::new(),
        name: "demo".into(),
        role: crate::users::Role::Operator,
        scope: Default::default(),
    };
    let r = app
        .rollout_api(method, rest, &req, &who)
        .or_else(|| app.config_api(method, rest, &req, &who))
        .ok_or_else(|| format!("{method} {}: no route", req.path))?;
    let v: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
    if r.status >= 300 {
        return Err(format!("{method} {}: {} {v}", req.path, r.status));
    }
    Ok(v)
}

/// The story's configuration set.
const STORY_CONFIG: &str = "Modbus polling";

/// What chapter `k` does.
fn act(app: &App, k: usize) -> Result<(), String> {
    let config = || {
        app.store
            .read(|d| {
                d.configs
                    .values()
                    .find(|c| c.name == STORY_CONFIG)
                    .map(|c| c.id.clone())
            })
            .ok_or("the story's configuration set is gone")
    };
    match k {
        0 => {
            operate(
                app,
                "POST",
                &["configs"],
                json!({
                "plugin": "modbus-reader", "file": "modbus.toml", "name": STORY_CONFIG,
                "content": "poll_ms = 1000\ntimeout_ms = 500\nunits = [1, 2, 3]\n",
                "note": "baseline"}),
            )?;
        }
        1 => {
            operate(
                app,
                "POST",
                &["rollouts"],
                json!({
                "package": "mqtt-bridge", "version": "2.2.0", "canary": 2,
                "steps": [50, 100], "soak": 10, "timeout": 60, "max_failures": 6}),
            )?;
        }
        2 => {
            operate(
                app,
                "POST",
                &["rollouts"],
                json!({
                "package": BAD.0, "version": BAD.1, "canary": 2,
                "soak": 20, "timeout": 60}),
            )?;
        }
        4 => {
            let id = config()?;
            operate(
                app,
                "POST",
                &["configs", &id, "revisions"],
                json!({
                "content": format!("{BAD_SETTING}\ntimeout_ms = 500\nunits = [1, 2, 3]\n"),
                "note": "faster polling"}),
            )?;
        }
        5 => {
            let id = config()?;
            operate(
                app,
                "POST",
                &["configs", &id, "rollback"],
                json!({"rev": 1}),
            )?;
        }
        _ => {}
    }
    Ok(())
}

impl Fleet {
    /// Moves the story on and tells the panel where it is.
    fn tell(&mut self, app: &App) {
        let Some(story) = self.story.as_mut() else {
            return;
        };
        let at = app.now().saturating_sub(story.t0);
        while story.next < CHAPTERS.len() && at >= CHAPTERS[story.next].0 {
            if let Err(e) = act(app, story.next) {
                eprintln!("edgeslot-fleet: demo story: {e}");
            }
            story.next += 1;
        }
        let k = story.next.max(1) - 1;
        let next = CHAPTERS.get(story.next);
        let v = json!({
            "chapter": k + 1,
            "chapters": CHAPTERS.len(),
            "title": CHAPTERS[k].1,
            "elapsed": at,
            "next_in": next.map(|c| c.0 - at),
            "next": next.map(|c| c.1),
        });
        if let Ok(mut s) = app.story.lock() {
            *s = Some(v);
        }
    }
}

fn enroll(app: &App, n: usize, data: &Path) -> Result<Fleet, String> {
    app.demo.store(true, Ordering::Relaxed);
    let keys = data.join("demo-keys");
    std::fs::create_dir_all(&keys).map_err(|e| format!("{}: {e}", keys.display()))?;
    let now = app.now();
    let mut rng = Lcg(7);
    let mut sims = Vec::new();
    // The enrollment token is made through the store: demo mode has no
    // operator session to make it with.
    let secret = format!("ese_{}", store::hex(&store::random(24)));
    let token = store::EnrollToken {
        id: "edemo".into(),
        name: "Demo fleet".into(),
        sha256: crate::api::token_digest(&secret),
        labels: Default::default(),
        created: now,
        created_by: "demo".into(),
        expires: 0,
        uses_left: None,
        used: 0,
    };
    app.store.update(|tx| tx.put(token))?;
    for i in 0..n {
        let site = SITES[i % SITES.len()];
        let name = format!(
            "{site}-{}-{:02}",
            ROLES[(i / SITES.len()) % ROLES.len()],
            i + 1
        );
        let base = keys.join(&name);
        if !base.with_extension("key").exists() {
            keygen(&base, "edgeslot demo device")?;
        }
        let key = Signer::load(&base.with_extension("key"))?;
        let arch = ["aarch64", "armv7", "aarch64", "x86_64"][i % 4];
        let version = if i % 6 == 1 { "0.0.2" } else { "0.0.1" };
        let mut plugins = vec![("modbus-reader", "1.4.2"), ("mqtt-bridge", "2.1.0")];
        if i % 3 == 0 {
            plugins.push(("meter", "1.1.0"));
        }
        if i % 5 == 2 {
            plugins.push(("node-red", "3.1.9"));
        }
        let body = json!({"token": secret, "public_key": key.public_hex(), "name": name,
                          "arch": arch, "version": version});
        let (s, v) = request(app, "POST", "/api/v1/enroll", &body, None);
        if !(200..300).contains(&s) {
            return Err(format!("demo enroll {name}: {v}"));
        }
        let id = v["device"].as_str().unwrap_or_default().to_string();
        let mut labels = json!({"site": site, "env": "demo"});
        if i % 6 == 1 {
            labels["ring"] = json!("canary");
        }
        app.store.update(|tx| {
            if let Some(mut d) = tx.data.devices.get(&id).cloned() {
                d.labels = serde_json::from_value(labels).unwrap_or_default();
                d.channel = if i % 6 == 1 {
                    "canary".into()
                } else {
                    "stable".into()
                };
                d.enrolled = now - 86400 * (3 + rng.below(40));
                if i == n - 1 && n > 4 {
                    // The device that stays down was last heard of hours ago.
                    d.last_seen = now - 3 * 3600 - rng.below(3600);
                }
                let _ = tx.put(d);
            }
        });
        sims.push(Sim {
            key,
            id,
            arch,
            version,
            plugins: plugins
                .into_iter()
                .map(|(name, version)| Plug {
                    name: name.into(),
                    version: version.into(),
                    pending: None,
                    previous: None,
                })
                .collect(),
            failed: Vec::new(),
            configs: Default::default(),
            mem_total: [1_015_000, 497_000, 3_900_000, 2_010_000][i % 4],
            booted: now - 3600 * (2 + rng.below(300)),
        });
    }
    // A day of history from the same model, every 30 s; per value of the
    // `--history-by` label too (faz-30/01).
    let by: Vec<Option<String>> = app.store.read(|d| {
        sims.iter()
            .map(|s| {
                let key = app.history_by.get()?;
                d.devices.get(&s.id)?.labels.get(key).cloned()
            })
            .collect()
    });
    app.store.update(|tx| {
        let steps = BACKFILL / crate::devices::SAMPLE_EVERY;
        for k in (1..=steps).rev() {
            let t = now - k * crate::devices::SAMPLE_EVERY;
            let off = (0..n).filter(|&i| offline(i, n, t)).count() as u64;
            let prob = (0..n)
                .filter(|&i| !offline(i, n, t) && failing(i, sims[i].plugins.len(), t).is_some())
                .count() as u64;
            let groups = if app.history_by.get().is_some() {
                let prev = tx
                    .data
                    .history
                    .back()
                    .map_or(&[][..], |s| s.groups.as_slice());
                crate::devices::group_counts(
                    (0..n).filter_map(|i| {
                        let on = !offline(i, n, t);
                        let bad = on && failing(i, sims[i].plugins.len(), t).is_some();
                        by[i].as_deref().map(|v| (v, on, bad))
                    }),
                    prev,
                )
            } else {
                Vec::new()
            };
            tx.data.history.push_back(Sample {
                time: t,
                devices: n as u64,
                online: n as u64 - off,
                problems: prob,
                groups,
            });
        }
    });
    // Two months of daily availability per site (faz-32/02), from the
    // same model on coarser steps, with now and then a site down for a
    // few hours; up to now: the live samples go on from here.
    if app.history_by.get().is_some() {
        let step: u64 = if n <= 500 { 600 } else { 3600 };
        let today = now / crate::daily::DAY;
        let values: Vec<String> = {
            let mut v: Vec<String> = by.iter().flatten().cloned().collect();
            v.sort();
            v.dedup();
            v
        };
        let mut daily = crate::daily::Daily::new();
        let mut devs = vec![crate::devdays::DevDays::default(); n];
        // Online or not at the step before, across days: an outage is
        // counted when a device goes, not again each midnight.
        let mut was = vec![true; n];
        for day in today.saturating_sub(DAILY_BACKFILL)..=today {
            let start = day * crate::daily::DAY;
            // A site down (by its position) for 2–6 hours this day.
            let site_down = |v: &str| -> Option<(u64, u64)> {
                let k = values.iter().position(|x| x == v)?;
                (mix(k + 1000, day) % 13 == 0).then(|| {
                    let from = start + (mix(k, day) % 16 + 2) * 3600;
                    (from, from + (mix(k + 7, day) % 5 + 2) * 3600)
                })
            };
            // Each device's own days too (faz-33/03), the last 35 of them.
            let own = day + crate::devdays::DAYS as u64 > today;
            let rows = daily.entry(day as u32).or_default();
            let mut t = start;
            while t < (start + crate::daily::DAY).min(now) {
                let mut acc: std::collections::BTreeMap<&str, [u64; 4]> =
                    std::collections::BTreeMap::new();
                for i in 0..n {
                    let down = by[i]
                        .as_deref()
                        .and_then(site_down)
                        .is_some_and(|(a, b)| (a..b).contains(&t));
                    let on = !down && !offline(i, n, t);
                    let bad = on && failing(i, sims[i].plugins.len(), t).is_some();
                    let gone = u64::from(was[i] && !on);
                    was[i] = on;
                    if own {
                        let d = &mut devs[i];
                        if gone == 1 {
                            crate::devdays::add_outage(d, t);
                        }
                        crate::devdays::add_span(d, t, step.min(now - t), on);
                    }
                    for key in [Some(crate::daily::FLEET), by[i].as_deref()]
                        .into_iter()
                        .flatten()
                    {
                        let c = acc.entry(key).or_default();
                        c[0] += 1;
                        c[1] += u64::from(on);
                        c[2] += u64::from(bad);
                        c[3] += gone;
                    }
                }
                for (v, c) in acc {
                    let r = match rows.iter_mut().find(|r| r.value == v) {
                        Some(r) => r,
                        None => {
                            rows.push(crate::daily::DayCount {
                                value: v.to_string(),
                                ..Default::default()
                            });
                            rows.last_mut().unwrap()
                        }
                    };
                    r.secs += step as u32;
                    r.devices += c[0] * step;
                    r.online += c[1] * step;
                    r.problems += c[2] * step;
                    r.outages += c[3] as u32;
                }
                t += step;
            }
        }
        app.store.update(|tx| {
            tx.data.daily = daily;
            tx.data.dev_days = sims
                .iter()
                .map(|s| s.id.clone())
                .zip(devs.into_iter().map(Box::new))
                .collect();
        });
    }
    // And each device's metrics, a heartbeat a minute.
    for k in (1..=BACKFILL / 60).rev() {
        let t = now - k * 60;
        for (i, sim) in sims.iter().enumerate() {
            if !offline(i, n, t) {
                let hb = heartbeat(sim, i, t, &mut rng);
                app.metrics.record(&sim.id, t, &hb);
                // And the field data the plugins wrote (faz-22/04).
                if let Some(p) = crate::devices::clean_preview(&hb["preview"]) {
                    app.metrics.record_preview(&sim.id, t, &p);
                }
            }
        }
    }
    Ok(Fleet {
        sims,
        rng,
        story: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_demo_fleet_reports_through_the_real_paths() {
        let d = std::env::temp_dir().join(format!("es-fleet-demo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let app = Arc::new(App::new(
            crate::store::Store::open(&d.join("data")).unwrap(),
        ));
        // A fixed clock: the model drops devices now and then.
        let t = 1_800_000_000;
        app.clock.store(t, Ordering::Relaxed);
        start(Arc::clone(&app), 12, &d.join("data"), false).unwrap();
        let s = app.summary();
        assert_eq!(s["devices"], 12, "{s}");
        let down = (0..12).filter(|&i| offline(i, 12, t)).count();
        assert!(down >= 1);
        assert_eq!(s["online"], 12 - down as u64, "{s}");
        assert!(s["problem_devices"].as_u64().unwrap() >= 1, "{s}");
        assert!(app.info()["demo"] == true);
        assert!(app.store.read(|d| d.history.len()) > 700);
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Runs the demo fleet with a manual clock: beats and rollout ticks
    /// every 5 s until the rollout settles or `limit` seconds pass.
    fn run(app: &App, fleet: &mut Fleet, id: &str, limit: u64) -> crate::rollouts::Rollout {
        let start = app.now();
        loop {
            let t = app.now() + EVERY;
            app.clock.store(t, Ordering::Relaxed);
            fleet.beat(app);
            app.rollouts_tick();
            let r = app.store.read(|d| d.rollouts[id].clone());
            if r.state != crate::rollouts::State::Running || t - start > limit {
                return r;
            }
        }
    }

    #[test]
    fn demo_devices_take_a_good_update_and_roll_back_the_bad_one() {
        use crate::rollouts::{State, TargetState};
        let d = std::env::temp_dir().join(format!("es-fleet-demo-ro-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let app = App::new(crate::store::Store::open(&d.join("data")).unwrap());
        app.clock.store(1_800_000_000, Ordering::Relaxed);
        let mut fleet = enroll(&app, 12, &d.join("data")).unwrap();
        fleet.beat(&app);
        let create = |body: Value| {
            let r = app
                .create_rollout(&body, "ops")
                .map_err(|r| String::from_utf8(r.body).unwrap())
                .unwrap();
            let id = r.id.clone();
            app.store.update(|tx| tx.put(r)).unwrap();
            id
        };
        // The bad release crash-loops on the canaries and the rollout halts.
        let bad = create(json!({"package": BAD.0, "version": BAD.1, "canary": 2,
                                "soak": 20, "timeout": 60}));
        let r = run(&app, &mut fleet, &bad, 600);
        assert_eq!(r.state, State::RolledBack, "{r:?}");
        assert!(r
            .targets
            .values()
            .all(|t| t.wave == 0 || t.state == TargetState::Pending));
        // Back on the old version once the pin is restored.
        for _ in 0..6 {
            app.clock.store(app.now() + EVERY, Ordering::Relaxed);
            fleet.beat(&app);
        }
        let canaries: Vec<&Sim> = fleet
            .sims
            .iter()
            .filter(|s| r.targets[&s.id].wave == 0)
            .collect();
        assert_eq!(canaries.len(), 2);
        for s in canaries {
            assert_eq!(s.plugins[0].version, "1.4.2");
        }
        // A good release goes through every wave.
        let good = create(
            json!({"package": "mqtt-bridge", "version": "2.2.0", "canary": 2,
                                 "soak": 20, "timeout": 60, "max_failures": 4}),
        );
        let r = run(&app, &mut fleet, &good, 3600);
        assert_eq!(r.state, State::Done, "{r:?}");
        let healthy = r
            .targets
            .values()
            .filter(|t| t.state == TargetState::Healthy)
            .count();
        assert!(healthy >= 9, "{r:?}");
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn the_story_plays_out_through_the_real_paths() {
        use crate::rollouts::State;
        let d = std::env::temp_dir().join(format!("es-fleet-story-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let app = Arc::new(App::new(
            crate::store::Store::open(&d.join("data")).unwrap(),
        ));
        let t0 = 1_800_000_000;
        app.clock.store(t0, Ordering::Relaxed);
        let mut fleet = prepare(&app, 48, &d.join("data"), true).unwrap();
        let mut seen = Vec::new();
        let mut t = t0;
        while t < t0 + CHAPTERS[7].0 + 10 {
            t += 1;
            app.clock.store(t, Ordering::Relaxed);
            if t % EVERY == 0 {
                fleet.beat(&app);
            }
            fleet.tell(&app);
            app.tick();
            let s = app.info()["story"].clone();
            if seen.last() != Some(&s["chapter"]) {
                seen.push(s["chapter"].clone());
            }
            if t == t0 + 205 {
                // Mid-outage, after the bad setting was rolled back.
                let off = app.summary()["offline"].as_u64().unwrap();
                assert!(off >= 12, "{off}");
            }
        }
        assert_eq!(seen.len(), 8, "{seen:?}");
        let (good, bad) = app.store.read(|d| {
            let find = |p: &str| {
                d.rollouts
                    .values()
                    .find(|r| r.package == p)
                    .cloned()
                    .unwrap()
            };
            (find("mqtt-bridge"), find(BAD.0))
        });
        assert_eq!(good.state, State::Done, "{good:?}");
        assert_eq!(bad.state, State::RolledBack, "{bad:?}");
        let set = app
            .store
            .read(|d| d.configs.values().next().cloned().unwrap());
        assert_eq!(set.revisions.len(), 3);
        assert!(!set.current().unwrap().content.contains(BAD_SETTING));
        let alerts = app
            .store
            .read(|d| d.alerts.values().cloned().collect::<Vec<_>>());
        for kind in ["device.offline", "rollout.halted", "config.failed"] {
            assert!(alerts.iter().any(|a| a.kind == kind), "{kind}: {alerts:?}");
        }
        // The outage's and the setting's alerts closed on their own; the
        // halted rollout stays open until someone acknowledges it.
        let kocaeli: Vec<String> = app.store.read(|d| {
            d.devices
                .values()
                .filter(|x| x.name.starts_with(SITES[OUTAGE_SITE]))
                .map(|x| x.id.clone())
                .collect()
        });
        let open: Vec<_> = alerts.iter().filter(|a| a.closed == 0).collect();
        assert!(open.iter().all(|a| a.kind != "config.failed"), "{open:?}");
        assert!(
            open.iter()
                .all(|a| !kocaeli.contains(&a.device) || a.kind != "device.offline"),
            "{open:?}"
        );
        assert!(open.iter().any(|a| a.kind == "rollout.halted"), "{open:?}");
        let closed = alerts
            .iter()
            .filter(|a| a.kind == "device.offline" && kocaeli.contains(&a.device) && a.closed > 0)
            .count();
        assert!(closed >= 10, "{closed}");
        let day = &app.summary()["last_24h"];
        assert_eq!(day["rollouts"], 2, "{day}");
        assert_eq!(day["rolled_back"], 1, "{day}");
        assert_eq!(day["config_changes"], 3, "{day}");
        assert_eq!(day["config_rollbacks"], 1, "{day}");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
