//! Daily availability per site (faz-32/02): for each UTC day and each
//! value of the `serve --history-by` label (and the whole fleet, value
//! ""), the device-seconds counted, online and with a problem, the
//! seconds measured and how many times a device went offline. Added to at
//! every dashboard sample, kept [`DAYS_KEPT`] days in `history.bin`
//! (format 3), and read by the monthly report (`GET sites/report`).
//!
//! Only time the server was running is counted: an interval between two
//! samples longer than [`MAX_STEP`] counts as [`MAX_STEP`], so a day the
//! server was down for hours shows a low `secs` (coverage), not an outage.

use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::api::App;
use crate::devices::{OTHER, SAMPLE_EVERY};
use crate::http::{Request, Response};
use crate::metrics::{Dec, Enc};
use crate::store::{Data, Sample};

pub const DAY: u64 = 86_400;
/// Days kept.
pub const DAYS_KEPT: u32 = 400;
/// The most one sample counts for.
pub const MAX_STEP: u64 = 2 * SAMPLE_EVERY;
/// The whole fleet's row.
pub const FLEET: &str = "";

/// One day of one value.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DayCount {
    pub value: String,
    /// Seconds measured.
    pub secs: u32,
    /// Device-seconds: counted, online, online with a problem.
    pub devices: u64,
    pub online: u64,
    pub problems: u64,
    /// Devices that went offline.
    pub outages: u32,
}

/// Days by number (unix time / [`DAY`]).
pub type Daily = BTreeMap<u32, Vec<DayCount>>;

fn row<'a>(day: &'a mut Vec<DayCount>, value: &str) -> &'a mut DayCount {
    let i = match day.iter().position(|c| c.value == value) {
        Some(i) => i,
        None => {
            day.push(DayCount {
                value: value.to_string(),
                ..Default::default()
            });
            day.len() - 1
        }
    };
    &mut day[i]
}

fn prune(daily: &mut Daily, today: u32) {
    let keep = today.saturating_sub(DAYS_KEPT - 1);
    while daily.first_key_value().is_some_and(|(d, _)| *d < keep) {
        daily.pop_first();
    }
}

/// Adds a sample taken at `s.time`, `step` seconds after the one before.
pub fn add_sample(daily: &mut Daily, s: &Sample, step: u64) {
    let step = step.min(MAX_STEP);
    let today = (s.time / DAY) as u32;
    let day = daily.entry(today).or_default();
    let mut add = |value: &str, devices: u64, online: u64, problems: u64| {
        let r = row(day, value);
        r.secs += step as u32;
        r.devices += devices * step;
        r.online += online * step;
        r.problems += problems * step;
    };
    add(FLEET, s.devices, s.online, s.problems);
    for g in &s.groups {
        add(
            &g.value,
            g.devices.into(),
            g.online.into(),
            g.problems.into(),
        );
    }
    prune(daily, today);
}

/// Counts a device going offline at `time`; `value` is its label's value
/// as the last sample groups it.
pub fn add_outage(daily: &mut Daily, time: u64, value: Option<&str>) {
    let day = daily.entry((time / DAY) as u32).or_default();
    row(day, FLEET).outages += 1;
    if let Some(v) = value {
        row(day, v).outages += 1;
    }
}

/// The group a device's label value is counted under in `data`'s last
/// sample (the small values are summed as [`OTHER`]).
pub fn group_of<'a>(data: &'a Data, value: &'a str) -> &'a str {
    match data.history.back() {
        Some(s) if !s.groups.is_empty() && !s.groups.iter().any(|g| &*g.value == value) => OTHER,
        _ => value,
    }
}

pub(crate) fn put(e: &mut Enc, daily: &Daily, from: u32) {
    let days: Vec<_> = daily.range(from..).collect();
    e.u32(days.len() as u32);
    for (d, rows) in days {
        e.u32(*d);
        e.u32(rows.len() as u32);
        for r in rows {
            e.str(&r.value);
            e.u32(r.secs);
            e.u64(r.devices);
            e.u64(r.online);
            e.u64(r.problems);
            e.u32(r.outages);
        }
    }
}

pub(crate) fn read(d: &mut Dec) -> Result<Daily, String> {
    let mut out = Daily::new();
    for _ in 0..d.count(8)? {
        let day = d.u32()?;
        let mut rows = Vec::new();
        // A row: the value (u16 length + bytes), two u32 and three u64.
        for _ in 0..d.count(34)? {
            rows.push(DayCount {
                value: d.str()?,
                secs: d.u32()?,
                devices: d.u64()?,
                online: d.u64()?,
                problems: d.u64()?,
                outages: d.u32()?,
            });
        }
        out.insert(day, rows);
    }
    Ok(out)
}

/// Days from a month, `YYYY-MM` (UTC): its first day and the next
/// month's.
pub fn month_days(m: &str) -> Option<(u32, u32)> {
    let (y, mo) = m.split_once('-')?;
    if y.len() != 4 || mo.len() != 2 {
        return None;
    }
    let y: i64 = y.parse().ok()?;
    let mo: u32 = mo.parse().ok()?;
    if !(1970..=9999).contains(&y) || !(1..=12).contains(&mo) {
        return None;
    }
    let first = days_from_civil(y, mo, 1);
    let next = if mo == 12 {
        days_from_civil(y + 1, 1, 1)
    } else {
        days_from_civil(y, mo + 1, 1)
    };
    Some((first as u32, next as u32))
}

/// Days since 1970-01-01 of a date (proleptic Gregorian).
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (i64::from(m) + 9) % 12;
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `YYYY-MM-DD` of a day number.
pub fn date(day: u32) -> String {
    let z = i64::from(day) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

fn pct(part: u64, all: u64) -> Value {
    if all == 0 {
        Value::Null
    } else {
        json!(((part as f64 / all as f64) * 10_000.0).round() / 100.0)
    }
}

impl App {
    /// `GET /api/v1/sites/report?month=YYYY-MM[&format=csv]`: each value's
    /// online share of the month, its worst day, outages and the share
    /// of the month measured; `only`: a caller scoped to one value.
    pub(crate) fn sites_report(&self, req: &Request, only: Option<&str>) -> Response {
        let Some(by) = self.history_by.get() else {
            return Response::error(
                400,
                "no_groups",
                "the server was started without --history-by",
            );
        };
        let now = self.now();
        let month = match req.query("month") {
            Some(m) => m.to_string(),
            None => date((now / DAY) as u32)[..7].to_string(),
        };
        let Some((first, next)) = month_days(&month) else {
            return Response::error(400, "bad_month", "month: YYYY-MM");
        };
        let today = (now / DAY) as u32;
        let (rows, months) = self.store.read(|d| {
            let mut by_value: BTreeMap<&str, Vec<(u32, &DayCount)>> = BTreeMap::new();
            for (day, counts) in d.daily.range(first..next) {
                for c in counts {
                    by_value.entry(&c.value).or_default().push((*day, c));
                }
            }
            let months: std::collections::BTreeSet<String> =
                d.daily.keys().map(|k| date(*k)[..7].to_string()).collect();
            let rows: Vec<Value> = by_value
                .into_iter()
                .filter(|(v, _)| match only {
                    Some(o) => *v == o,
                    None => true,
                })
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
            (rows, months)
        });
        let (fleet, sites): (Vec<Value>, Vec<Value>) =
            rows.into_iter().partition(|r| r["value"].is_null());
        if req.query("format") == Some("csv") {
            let mut out = String::from(
                "site,online_percent,problem_percent,outages,offline_device_hours,worst_day,worst_day_online_percent,measured_percent\n",
            );
            let num = |v: &Value| v.as_f64().map_or(String::new(), |x| format!("{x}"));
            for r in sites.iter().chain(fleet.iter().filter(|_| only.is_none())) {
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
            let mut resp = Response::new(200, "text/csv; charset=utf-8", out.into_bytes());
            resp.headers.push((
                "Content-Disposition".into(),
                format!("attachment; filename=\"sites-{month}.csv\""),
            ));
            return resp;
        }
        Response::json(
            200,
            &json!({
                "by": by, "month": month, "from": date(first), "to": date(next - 1),
                "sites": sites,
                "fleet": if only.is_some() { Value::Null } else { fleet.into_iter().next().unwrap_or(Value::Null) },
                "months": months,
            }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_months() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(20_454), "2026-01-01");
        assert_eq!(month_days("2026-12"), Some((20_788, 20_819)));
        assert_eq!(month_days("2024-02").map(|(a, b)| b - a), Some(29));
        for d in [0u32, 59, 365, 11_016, 20_799, 40_000] {
            let s = date(d);
            let (first, _) = month_days(&s[..7]).unwrap();
            assert_eq!(first + s[8..].parse::<u32>().unwrap() - 1, d, "{s}");
        }
        for bad in ["2026-13", "2026-1", "26-01", "x", "2026-00"] {
            assert_eq!(month_days(bad), None, "{bad}");
        }
    }
}
