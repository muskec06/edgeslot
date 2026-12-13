//! The sites side by side (faz-31/01): for each value of the label
//! `serve --history-by` names, its devices now, how much of the last day
//! they were online, a day's online share in 15-minute buckets for a
//! small chart, and its worst devices. Built from the per-value counts the
//! history keeps (faz-30/01) and the device table; nothing new is stored.

use serde_json::{json, Value};

use crate::api::App;
use crate::devices::{group_counts, has_problem, OTHER, SAMPLE_EVERY};
use crate::http::Response;

/// The period the share and the chart cover.
pub const WINDOW: u64 = 86_400;
/// Points of a site's chart (15 minutes each over [`WINDOW`]).
pub const BUCKETS: u64 = 96;
/// Worst devices listed per site.
pub const WORST: usize = 5;

impl App {
    /// `GET /api/v1/sites`: every value, or only `only` (a caller scoped
    /// to one value of the label).
    pub(crate) fn sites(&self, only: Option<&str>) -> Response {
        let Some(by) = self.history_by.get() else {
            // The panel shows how to turn it on.
            return Response::json(200, &json!({"by": null, "sites": []}));
        };
        let now = self.now();
        let from = now.saturating_sub(WINDOW);
        let step = WINDOW / BUCKETS;
        let v = self.store.read(|d| {
            let active = || {
                d.devices
                    .values()
                    .filter(|x| !x.revoked)
                    .filter_map(|x| x.labels.get(by).map(|v| (x, v.as_str())))
            };
            let state = |x: &crate::store::Device| {
                let online = self.is_online(x, d.live.get(&x.id), now);
                (online, has_problem(&x.status))
            };
            let counts = group_counts(
                active().map(|(x, v)| {
                    let (online, problem) = state(x);
                    (v, online, problem)
                }),
                &[],
            );
            let named: std::collections::BTreeSet<&str> = counts
                .iter()
                .map(|c| &*c.value)
                .filter(|v| *v != OTHER)
                .collect();
            let mut sites = Vec::new();
            for c in counts
                .iter()
                .filter(|c| only.map_or(true, |o| o == &*c.value))
            {
                let value = &*c.value;
                // The day: summed counts for the share, and the chart.
                let (mut on, mut all) = (0u64, 0u64);
                let mut bucket = vec![(0u64, 0u64); BUCKETS as usize];
                for s in d.history.iter().filter(|s| s.time >= from && s.time <= now) {
                    let Some(g) = s.groups.iter().find(|g| &*g.value == value) else {
                        continue;
                    };
                    on += u64::from(g.online);
                    all += u64::from(g.devices);
                    let k = (((s.time - from) / step) as usize).min(BUCKETS as usize - 1);
                    bucket[k].0 += u64::from(g.online);
                    bucket[k].1 += u64::from(g.devices);
                }
                let share = |on: u64, all: u64| -> Value {
                    if all == 0 {
                        Value::Null
                    } else {
                        json!(((on as f64 / all as f64) * 1000.0).round() / 10.0)
                    }
                };
                // Offline first (the longest gone first), then problems.
                let mut worst: Vec<(u8, u64, &crate::store::Device)> = active()
                    .filter(|(_, v)| {
                        if value == OTHER {
                            !named.contains(v)
                        } else {
                            *v == value
                        }
                    })
                    .filter_map(|(x, _)| match state(x) {
                        (false, _) => Some((0, x.last_seen, x)),
                        (true, true) => Some((1, x.last_seen, x)),
                        _ => None,
                    })
                    .collect();
                worst.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.id.cmp(&b.2.id)));
                // Failing: online with a failed plugin (an offline device's
                // last report is stale; it counts as offline only).
                let failing = worst.iter().filter(|w| w.0 == 1).count();
                sites.push(json!({
                    "value": value,
                    "devices": c.devices,
                    "online": c.online,
                    "offline": c.devices - c.online,
                    "problems": failing,
                    "online_share_24h": share(on, all),
                    "chart": bucket.iter().map(|(o, a)| share(*o, *a)).collect::<Vec<_>>(),
                    "worst": worst.iter().take(WORST).map(|(k, _, x)| json!({
                        "id": x.id, "name": x.name, "last_seen": x.last_seen,
                        "state": if *k == 0 { "offline" } else { "problem" },
                    })).collect::<Vec<_>>(),
                }));
            }
            // The sites that need a look first: offline, then problems,
            // then the day's share; by name last.
            sites.sort_by(|a, b| {
                let key = |s: &Value| {
                    (
                        std::cmp::Reverse(s["offline"].as_u64().unwrap_or(0)),
                        std::cmp::Reverse(s["problems"].as_u64().unwrap_or(0)),
                        (s["online_share_24h"].as_f64().unwrap_or(100.0) * 10.0) as u64,
                    )
                };
                key(a)
                    .cmp(&key(b))
                    .then_with(|| a["value"].as_str().cmp(&b["value"].as_str()))
            });
            json!({"by": by, "every": SAMPLE_EVERY, "window": WINDOW, "bucket": step, "time": now,
                   "sites": sites})
        });
        Response::json(200, &v)
    }
}
