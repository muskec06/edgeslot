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
    plugins: Vec<(&'static str, &'static str)>,
    mem_total: u64,
    booted: u64,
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

/// Which plugin of device `i` is failing at `t`, if any: one device has
/// a plugin crash-looping all along, others go through short rough patches.
fn failing(i: usize, t: u64) -> Option<usize> {
    if i % 11 == 3 {
        return Some(0);
    }
    (mix(i + 1000, t / 600) % 30 == 0).then_some(1)
}

/// Device `i` is offline at `t`: the last one stays down, the others drop
/// out now and then for a few minutes (a site's network, a power cut).
fn offline(i: usize, n: usize, t: u64) -> bool {
    (i == n - 1 && n > 4) || mix(i, t / 300) % 70 == 0
}

fn heartbeat(sim: &Sim, i: usize, t: u64, rng: &mut Lcg) -> Value {
    let fail = failing(i, t);
    let plugins: Vec<Value> = sim
        .plugins
        .iter()
        .enumerate()
        .map(|(k, (name, version))| {
            let bad = fail == Some(k);
            json!({
                "name": name,
                "version": version,
                "state": if bad { "backoff" } else { "running" },
                "restarts": if bad { 3 + (t / 60) % 20 } else { 0 },
                "last_exit": if bad { json!("code 1") } else { Value::Null },
                "rss_kb": 900 + rng.below(2600),
                "update": "applied",
            })
        })
        .collect();
    json!({
        "version": sim.version,
        "arch": sim.arch,
        "every": EVERY,
        "uptime": t.saturating_sub(sim.booted),
        "mem_kb": sim.mem_total / 5 + rng.below(sim.mem_total / 10),
        "mem_total_kb": sim.mem_total,
        "channel": "stable",
        "plugins": plugins,
        "failed": [],
    })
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

/// Enrolls `n` simulated devices (keys under `<data>/demo-keys`), backfills
/// six hours of history and keeps them reporting from a thread.
pub fn start(app: Arc<App>, n: usize, data: &Path) -> Result<(), String> {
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
        let (s, v) = request(&app, "POST", "/api/v1/enroll", &body, None);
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
            plugins,
            mem_total: [1_015_000, 497_000, 3_900_000, 2_010_000][i % 4],
            booted: now - 3600 * (2 + rng.below(300)),
        });
    }
    // Six hours of history from the same model, every 30 s.
    app.store.update(|tx| {
        let steps = 6 * 3600 / crate::devices::SAMPLE_EVERY;
        for k in (1..=steps).rev() {
            let t = now - k * crate::devices::SAMPLE_EVERY;
            let off = (0..n).filter(|&i| offline(i, n, t)).count() as u64;
            let prob = (0..n)
                .filter(|&i| !offline(i, n, t) && failing(i, t).is_some())
                .count() as u64;
            tx.data.history.push_back(Sample {
                time: t,
                devices: n as u64,
                online: n as u64 - off,
                problems: prob,
            });
        }
    });
    let beat = move |app: &App, rng: &mut Lcg| {
        let t = app.now();
        for (i, sim) in sims.iter().enumerate() {
            if offline(i, n, t) {
                continue;
            }
            let path = format!("/api/v1/devices/{}/heartbeat", sim.id);
            request(
                app,
                "POST",
                &path,
                &heartbeat(sim, i, t, rng),
                Some((sim, t)),
            );
        }
    };
    beat(&app, &mut rng);
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(EVERY));
        beat(&app, &mut rng);
    });
    Ok(())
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
        start(Arc::clone(&app), 12, &d.join("data")).unwrap();
        let s = app.summary();
        assert_eq!(s["devices"], 12, "{s}");
        assert_eq!(s["online"], 11, "{s}");
        assert!(s["problem_devices"].as_u64().unwrap() >= 1, "{s}");
        assert!(app.info()["demo"] == true);
        assert!(app.store.read(|d| d.history.len()) > 700);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
