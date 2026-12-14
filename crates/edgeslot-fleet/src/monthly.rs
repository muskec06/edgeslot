//! The monthly site report (faz-32/02) and its frozen copies (faz-33/02):
//! once a month is over, the server writes its report once, JSON and CSV
//! as served, and records both digests in the audit chain (`sites.report`
//! event); later requests for that month get the frozen copy, so a figure
//! given to a customer cannot drift. Alert rules of kind `sites.report`
//! post each frozen report to their webhooks.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::alerts::{AlertRule, Delivery};
use crate::api::App;
use crate::daily::{date, month_days, pct, DayCount, DAY};
use crate::http::{Request, Response};
use crate::store::{Data, Record};

/// A month is frozen this long after it ends: the last samples of its
/// final minute are counted by then (a sample spans at most 60 s).
pub const GRACE: u64 = 300;

/// The CSV's first line.
pub const CSV_HEAD: &str = "site,online_percent,problem_percent,outages,offline_device_hours,worst_day,worst_day_online_percent,measured_percent\n";

/// One frozen month: the report's JSON and CSV text exactly as written,
/// and their SHA-256, also in the `sites.report` event.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Frozen {
    /// `sites-YYYY-MM`.
    pub id: String,
    pub month: String,
    pub by: String,
    pub frozen: u64,
    pub json: String,
    pub csv: String,
    pub json_sha256: String,
    pub csv_sha256: String,
}

impl Record for Frozen {
    const KIND: &'static str = "reports";
    fn id(&self) -> &str {
        &self.id
    }
    fn table(d: &mut Data) -> &mut BTreeMap<String, Self> {
        &mut d.reports
    }
}

pub fn sha256_hex(b: &[u8]) -> String {
    edgeslotd::sha256::hex(&edgeslotd::sha256::digest(b))
}

impl Frozen {
    /// Do the texts still have the digests taken when it was frozen?
    pub fn intact(&self) -> bool {
        sha256_hex(self.json.as_bytes()) == self.json_sha256
            && sha256_hex(self.csv.as_bytes()) == self.csv_sha256
    }

    /// The `sites.report` event's message: the month and both digests.
    pub fn message(&self, v: &Value) -> String {
        let n = v["sites"].as_array().map_or(0, Vec::len);
        let online = v["fleet"]["online"]
            .as_f64()
            .map_or("not measured".to_string(), |x| format!("{x} %"));
        format!(
            "{}: {n} {} value(s), fleet online {online}; {}.json sha256 {}, {}.csv sha256 {}",
            self.month, self.by, self.id, self.json_sha256, self.id, self.csv_sha256
        )
    }
}

/// The report of a month from the daily counts: `{by, month, from, to,
/// sites, fleet}`; `only`: one value's row and no fleet row.
pub fn compute(d: &Data, by: &str, month: &str, today: u32, only: Option<&str>) -> Option<Value> {
    let (first, next) = month_days(month)?;
    let mut by_value: BTreeMap<&str, Vec<(u32, &DayCount)>> = BTreeMap::new();
    for (day, counts) in d.daily.range(first..next) {
        for c in counts {
            by_value.entry(&c.value).or_default().push((*day, c));
        }
    }
    let rows: Vec<Value> = by_value
        .into_iter()
        .filter(|(v, _)| only.map_or(true, |o| *v == o))
        .map(|(v, days)| {
            let sum = |f: fn(&DayCount) -> u64| days.iter().map(|(_, c)| f(c)).sum::<u64>();
            let all = sum(|c| c.devices);
            let worst = days
                .iter()
                .filter(|(_, c)| c.devices > 0)
                .min_by(|a, b| {
                    let r = |c: &DayCount| c.online as f64 / c.devices as f64;
                    r(a.1).total_cmp(&r(b.1)).then(a.0.cmp(&b.0))
                })
                .map(|(day, c)| json!({"date": date(*day), "online": pct(c.online, c.devices)}));
            // The month so far: today counts, the future does not.
            let span = u64::from(next.min(today + 1).saturating_sub(first)) * DAY;
            json!({
                "value": if v.is_empty() { Value::Null } else { json!(v) },
                "online": pct(sum(|c| c.online), all),
                "problems": pct(sum(|c| c.problems), all),
                "device_hours": all / 3600,
                "offline_device_hours": (all - sum(|c| c.online)) / 3600,
                "outages": sum(|c| c.outages.into()),
                "days": days.len(),
                "measured": pct(sum(|c| c.secs.into()), span),
                "worst_day": worst,
            })
        })
        .collect();
    let (fleet, sites): (Vec<Value>, Vec<Value>) =
        rows.into_iter().partition(|r| r["value"].is_null());
    Some(json!({
        "by": by, "month": month, "from": date(first), "to": date(next - 1),
        "sites": sites,
        "fleet": if only.is_some() { Value::Null } else { fleet.into_iter().next().unwrap_or(Value::Null) },
    }))
}

/// A report as CSV: one line a value, then the fleet's when present.
pub fn csv(v: &Value) -> String {
    let mut out = String::from(CSV_HEAD);
    let num = |v: &Value| v.as_f64().map_or(String::new(), |x| format!("{x}"));
    let empty = Vec::new();
    let sites = v["sites"].as_array().unwrap_or(&empty);
    for r in sites
        .iter()
        .chain(Some(&v["fleet"]).filter(|f| f.is_object()))
    {
        let name = r["value"].as_str().unwrap_or("(all devices)");
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{}\n",
            crate::groups::csv_field(name),
            num(&r["online"]),
            num(&r["problems"]),
            r["outages"],
            r["offline_device_hours"],
            r["worst_day"]["date"].as_str().unwrap_or(""),
            num(&r["worst_day"]["online"]),
            num(&r["measured"]),
        ));
    }
    out
}

/// One value's part of a frozen report (a scoped caller, a rule that
/// selects one site).
fn narrowed(mut v: Value, only: &str) -> Value {
    if let Some(a) = v["sites"].as_array_mut() {
        a.retain(|r| r["value"].as_str() == Some(only));
    }
    v["fleet"] = Value::Null;
    v
}

impl App {
    /// `GET /api/v1/sites/report?month=YYYY-MM[&format=csv|frozen]`: each
    /// value's online share of the month, its worst day, outages and the
    /// share of the month measured; a month that is over comes from its
    /// frozen copy (`frozen`: when, both digests, `intact`); `format=frozen`
    /// is the frozen JSON as written (its digest is the event's). `only`: a
    /// caller scoped to one value.
    pub(crate) fn sites_report(&self, req: &Request, only: Option<&str>) -> Response {
        let Some(by) = self.history_by.get() else {
            return Response::error(
                400,
                "no_groups",
                "the server was started without --history-by",
            );
        };
        let now = self.now();
        let today = (now / DAY) as u32;
        let month = match req.query("month") {
            Some(m) => m.to_string(),
            None => date(today)[..7].to_string(),
        };
        if month_days(&month).is_none() {
            return Response::error(400, "bad_month", "month: YYYY-MM");
        }
        let format = req.query("format").unwrap_or("json");
        let (frozen, live, months) = self.store.read(|d| {
            let mut months: std::collections::BTreeSet<String> =
                d.daily.keys().map(|k| date(*k)[..7].to_string()).collect();
            months.extend(d.reports.values().map(|f| f.month.clone()));
            let frozen = d.reports.get(&format!("sites-{month}")).cloned();
            let live = match frozen {
                Some(_) => None,
                None => compute(d, by, &month, today, only),
            };
            (frozen, live, months)
        });
        let attach = |body: Vec<u8>, kind: &str, ext: &str| {
            let mut r = Response::new(200, kind, body);
            r.headers.push((
                "Content-Disposition".into(),
                format!("attachment; filename=\"sites-{month}.{ext}\""),
            ));
            r
        };
        let mut v = match &frozen {
            Some(f) => {
                if format == "frozen" || (format == "csv" && only.is_none()) {
                    if only.is_some() {
                        return Response::error(
                            403,
                            "out_of_scope",
                            "the frozen file holds every value of the label",
                        );
                    }
                    return if format == "csv" {
                        attach(f.csv.clone().into_bytes(), "text/csv; charset=utf-8", "csv")
                    } else {
                        attach(f.json.clone().into_bytes(), "application/json", "json")
                    };
                }
                let v: Value = serde_json::from_str(&f.json).unwrap_or(Value::Null);
                let mut v = match only {
                    Some(o) => narrowed(v, o),
                    None => v,
                };
                v["frozen"] = json!({"time": f.frozen, "json_sha256": f.json_sha256,
                                     "csv_sha256": f.csv_sha256, "intact": f.intact()});
                v
            }
            None => {
                if format == "frozen" {
                    return Response::error(404, "not_frozen", "a month is frozen once it is over");
                }
                let mut v = live.unwrap_or(Value::Null);
                v["frozen"] = Value::Null;
                v
            }
        };
        if format == "csv" {
            return attach(csv(&v).into_bytes(), "text/csv; charset=utf-8", "csv");
        }
        // One value's devices, worst first (faz-33/03): from each device's
        // own days, by its label now; not part of the frozen copy.
        if let Some(site) = req.query("site").filter(|x| !x.is_empty()) {
            if only.is_some_and(|o| o != site) {
                return Response::error(404, "not_found", "no such value in your scope");
            }
            let (first, next) = month_days(&month).unwrap_or((0, 0));
            let (list, total, from) = self.store.read(|d| {
                crate::devdays::worst(
                    &d.dev_days,
                    d.devices
                        .values()
                        .filter(|x| !x.revoked && x.labels.get(by).is_some_and(|l| l == site))
                        .map(|x| (x.id.as_str(), x.name.as_str())),
                    first,
                    next,
                    crate::devdays::WORST,
                )
            });
            v["site"] = json!({"value": site, "devices": list, "counted": total,
                               "from": from, "kept_days": crate::devdays::DAYS});
        }
        v["months"] = json!(months);
        Response::json(200, &v)
    }

    /// Freezes every month that is over and has daily counts but no frozen
    /// copy yet (the server's tick); returns the months frozen.
    pub fn reports_tick(&self) -> Vec<String> {
        let Some(by) = self.history_by.get() else {
            return Vec::new();
        };
        let now = self.now();
        let today = (now / DAY) as u32;
        let Some((this, _)) = month_days(&date(today)[..7]) else {
            return Vec::new();
        };
        if now < u64::from(this) * DAY + GRACE {
            return Vec::new();
        }
        let due: Vec<String> = self.store.read(|d| {
            let mut m: Vec<String> = d
                .daily
                .range(..this)
                .map(|(k, _)| date(*k)[..7].to_string())
                .collect();
            m.dedup();
            m.retain(|x| !d.reports.contains_key(&format!("sites-{x}")));
            m
        });
        let rules: Vec<AlertRule> = self.store.read(|d| {
            d.alert_rules
                .values()
                .filter(|r| r.enabled && r.kind == "sites.report")
                .cloned()
                .collect()
        });
        for month in &due {
            let Some(v) = self.store.read(|d| compute(d, by, month, today, None)) else {
                continue;
            };
            let json = serde_json::to_string_pretty(&v).unwrap_or_default() + "\n";
            let csv = csv(&v);
            let f = Frozen {
                id: format!("sites-{month}"),
                month: month.clone(),
                by: by.clone(),
                frozen: now,
                json_sha256: sha256_hex(json.as_bytes()),
                csv_sha256: sha256_hex(csv.as_bytes()),
                json,
                csv,
            };
            let msg = f.message(&v);
            let ok = self.store.update(|tx| {
                let ok = tx.put(f.clone()).is_ok();
                if ok {
                    tx.event("sites.report", "", "", msg.clone());
                }
                ok
            });
            if ok {
                for r in &rules {
                    self.post_report(r, &f, &v, now);
                }
            }
        }
        due
    }

    /// Queues a frozen report for a `sites.report` rule's webhooks; a rule
    /// that selects one value gets that value's row alone.
    fn post_report(&self, rule: &AlertRule, f: &Frozen, v: &Value, now: u64) {
        let v = match rule.selector.get(&f.by) {
            Some(only) => narrowed(v.clone(), only),
            None => v.clone(),
        };
        let lowest = v["sites"]
            .as_array()
            .and_then(|a| {
                a.iter().filter(|r| r["online"].is_number()).min_by(|a, b| {
                    a["online"]
                        .as_f64()
                        .unwrap_or(0.0)
                        .total_cmp(&b["online"].as_f64().unwrap_or(0.0))
                })
            })
            .map(|r| format!("{} {} %", r["value"].as_str().unwrap_or("?"), r["online"]));
        let message = match (&v["fleet"]["online"], lowest) {
            (Value::Number(n), Some(l)) => format!("fleet online {n} %, lowest {l}"),
            (_, Some(l)) => format!("online {l}"),
            _ => "nothing measured".to_string(),
        };
        let text = format!("[edgeslot] Monthly report {}: {message}", f.month);
        let body = json!({
            "text": text,
            "message": message,
            "url": self.public_url.as_ref().map(|b| format!("{b}/#/sites/report/{}", f.month)),
            "state": "report",
            "rule": {"id": rule.id, "name": rule.name, "kind": rule.kind},
            "report": v,
            "json_sha256": f.json_sha256,
            "csv_sha256": f.csv_sha256,
        });
        let mut q = self.alerts.queue.lock().unwrap_or_else(|p| p.into_inner());
        for t in &rule.targets {
            q.push_back(Delivery {
                target: t.clone(),
                body: body.clone(),
                what: format!("report {} ({})", f.month, rule.name),
                attempt: 0,
                due: now,
            });
        }
    }
}
