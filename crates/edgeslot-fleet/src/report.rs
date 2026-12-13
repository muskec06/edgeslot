//! The audit report (faz-29/04): who proposed what, who decided it and
//! how long it waited, read from the event log for a period, with the
//! failed sign-ins, the refused requests, the anchoring state and the
//! log's signed head, so that `edgeslot verify-events EXPORT --anchor
//! REPORT` shows that a later export still holds every line it covered.

use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::api::{App, Caller};
use crate::groups::{csv_field, utc};
use crate::http::{Request, Response};
use crate::store::Event;

/// A proposal (four eyes, faz-26/03) and what became of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Pair {
    /// `rollout`, `config` or `bulk`.
    pub kind: String,
    pub id: String,
    pub subject: String,
    /// Empty when the proposal is no longer in the kept log.
    pub by: String,
    pub proposed: Option<u64>,
    /// `approved`, `rejected`, `withdrawn` or `pending`.
    pub decision: String,
    pub decided_by: String,
    pub decided: Option<u64>,
}

impl Pair {
    /// Seconds from proposal to decision.
    pub fn wait(&self) -> Option<u64> {
        Some(self.decided?.saturating_sub(self.proposed?))
    }

    /// Approved by its own proposer: four eyes broken (the server refuses
    /// it, so this counts what slipped through some other way).
    pub fn self_approved(&self) -> bool {
        self.decision == "approved" && !self.by.is_empty() && self.by == self.decided_by
    }

    fn view(&self) -> Value {
        json!({"kind": self.kind, "id": self.id, "subject": self.subject, "by": self.by,
               "proposed": self.proposed, "decision": self.decision,
               "decided_by": self.decided_by, "decided": self.decided, "wait": self.wait(),
               "self_approved": self.self_approved()})
    }
}

const WAITING: &str = ", waiting for approval";

/// The family (`rollout`, `config`, `bulk`) and the key of a proposal or
/// decision event: the record's id, and a configuration's revision.
/// Text a line the report reads must contain (a superset of its filter).
const REPORT_NEEDLES: [&str; 5] = [
    WAITING,
    ".approve\"",
    ".reject\"",
    "\"session.failed\"",
    "\"access.denied\"",
];

fn key(e: &Event) -> Option<(String, String)> {
    let family = e.kind.split('.').next()?;
    if !matches!(family, "rollout" | "config" | "bulk") {
        return None;
    }
    let mut words = e.message.split_whitespace();
    let id = words.next()?.trim_end_matches(':').to_string();
    let mut k = id;
    if family == "config" {
        // "<id> <plugin>/<file> rev <n>[: ...| for ...]"
        let rest: Vec<&str> = words.collect();
        let n = rest.iter().position(|w| *w == "rev")?;
        let rev = rest.get(n + 1)?.trim_end_matches([':', ',']);
        k = format!("{k} rev {rev}");
    }
    Some((family.to_string(), k))
}

/// The pairs of the period `[from, to)`: a proposal made in it, or decided
/// in it, oldest proposal first.
pub fn pairs(events: &[Event], from: u64, to: u64) -> Vec<Pair> {
    let mut open: BTreeMap<(String, String), Pair> = BTreeMap::new();
    let mut out: Vec<Pair> = Vec::new();
    for e in events {
        let Some((family, k)) = key(e) else { continue };
        let action = e.kind.rsplit('.').next().unwrap_or("");
        if e.message.contains(WAITING) {
            open.insert(
                (family.clone(), k.clone()),
                Pair {
                    kind: family,
                    id: k,
                    subject: e.message.replacen(WAITING, "", 1),
                    by: e.actor.clone(),
                    proposed: Some(e.time),
                    decision: "pending".into(),
                    decided_by: String::new(),
                    decided: None,
                },
            );
        } else if matches!(action, "approve" | "reject") {
            let mut p = open.remove(&(family.clone(), k.clone())).unwrap_or(Pair {
                kind: family,
                id: k,
                subject: String::new(),
                by: String::new(),
                proposed: None,
                decision: String::new(),
                decided_by: String::new(),
                decided: None,
            });
            if p.subject.is_empty() {
                p.subject = e.message.clone();
            }
            p.decision = match action {
                "approve" => "approved",
                _ if !p.by.is_empty() && p.by == e.actor => "withdrawn",
                _ if e.message.contains("withdrawn") => "withdrawn",
                _ => "rejected",
            }
            .into();
            p.decided_by = e.actor.clone();
            p.decided = Some(e.time);
            out.push(p);
        }
    }
    out.extend(open.into_values());
    let inside = |t: Option<u64>| t.is_some_and(|t| t >= from && t < to);
    out.retain(|p| inside(p.proposed) || inside(p.decided));
    // Stable: within a second, decided ones in the log's order first.
    out.sort_by_key(|p| p.proposed.or(p.decided));
    out
}

/// The report's numbers for a period.
pub fn summary(events: &[Event], pairs: &[Pair], from: u64, to: u64) -> Value {
    let count = |d: &str| pairs.iter().filter(|p| p.decision == d).count();
    let mut waits: Vec<u64> = pairs.iter().filter_map(Pair::wait).collect();
    waits.sort_unstable();
    let median = (!waits.is_empty()).then(|| waits[waits.len() / 2]);
    let inside = |k: &str| {
        events
            .iter()
            .filter(|e| e.kind == k && e.time >= from && e.time < to)
            .count()
    };
    json!({
        "proposals": pairs.len(),
        "approved": count("approved"),
        "rejected": count("rejected"),
        "withdrawn": count("withdrawn"),
        "pending": count("pending"),
        "wait_median": median,
        "wait_max": waits.last(),
        "four_eyes_violations": pairs.iter().filter(|p| p.self_approved()).count(),
        "logins_failed": inside("session.failed"),
        "access_denied": inside("access.denied"),
    })
}

/// Proposals as CSV, one row each; the head and the numbers go first as
/// `#` lines.
pub fn csv(report: &Value, pairs: &[Pair]) -> String {
    let mut out = String::new();
    let h = &report["head"]["export"];
    out += &format!(
        "# edgeslot-fleet audit report {} .. {}\r\n# head: {} events, last {}, signed {}\r\n",
        utc(report["from"].as_u64().unwrap_or(0)),
        utc(report["to"].as_u64().unwrap_or(0)),
        h["count"],
        h["last"].as_str().unwrap_or(""),
        if h["signature"].is_string() {
            "yes"
        } else {
            "no"
        }
    );
    if let Some(s) = report["summary"].as_object() {
        let line: Vec<String> = s.iter().map(|(k, v)| format!("{k}={v}")).collect();
        out += &format!("# {}\r\n", line.join(" "));
    }
    out +=
        "kind,id,subject,proposed_by,proposed,decision,decided_by,decided,wait_s,self_approved\r\n";
    let t = |x: Option<u64>| x.map(utc).unwrap_or_default();
    for p in pairs {
        out += &format!(
            "{},{},{},{},{},{},{},{},{},{}\r\n",
            p.kind,
            csv_field(&p.id),
            csv_field(&p.subject),
            csv_field(&p.by),
            t(p.proposed),
            p.decision,
            csv_field(&p.decided_by),
            t(p.decided),
            p.wait().map(|w| w.to_string()).unwrap_or_default(),
            p.self_approved()
        );
    }
    out
}

impl App {
    /// `GET /api/v1/audit/report?from=&to=&format=csv` (admin).
    pub(crate) fn audit_report(&self, req: &Request, caller: &Caller) -> Response {
        let now = self.now();
        let num = |k: &str| {
            req.query(k)
                .filter(|v| !v.is_empty())
                .map(str::parse::<u64>)
        };
        let (from, to) = match (num("from"), num("to")) {
            (Some(Err(_)), _) | (_, Some(Err(_))) => {
                return Response::error(400, "bad_request", "from and to are Unix seconds")
            }
            (f, t) => (
                f.and_then(Result::ok).unwrap_or(0),
                t.and_then(Result::ok).unwrap_or(now + 1),
            ),
        };
        if from >= to {
            return Response::error(400, "bad_request", "from must be before to");
        }
        // The head first: every event the report read is at or before it.
        let (count, last) = self.store.event_head();
        let mut head = json!({"count": count, "last": last, "time": now});
        if let Some(key) = &self.key {
            head["server_key"] = json!(key.public_hex());
            head["signature"] = json!(key.sign_events(count, &last, now));
        }
        // Only lines that can match are decoded: the kinds as written in
        // the JSON line (`"kind":"…"`) and the proposal text.
        let events = self.store.events_where(&REPORT_NEEDLES, |e| {
            e.message.contains(WAITING)
                || e.kind.ends_with(".approve")
                || e.kind.ends_with(".reject")
                || e.kind == "session.failed"
                || e.kind == "access.denied"
        });
        let pairs = pairs(&events, from, to);
        let report = json!({
            "from": from,
            "to": to,
            "generated": now,
            "summary": summary(&events, &pairs, from, to),
            "proposals": pairs.iter().map(Pair::view).collect::<Vec<_>>(),
            "anchor": self.anchors.view(true),
            "head": {"export": head},
        });
        self.store.update(|tx| {
            tx.event(
                "audit.report",
                "",
                caller.name(),
                format!(
                    "{} .. {}: {} proposals",
                    if from == 0 {
                        "start".to_string()
                    } else {
                        utc(from)
                    },
                    utc(to.min(now)),
                    pairs.len()
                ),
            )
        });
        let name = format!("edgeslot-fleet-audit-{now}");
        if req.query("format") == Some("csv") {
            Response::new(
                200,
                "text/csv; charset=utf-8",
                csv(&report, &pairs).into_bytes(),
            )
            .with_header(
                "Content-Disposition",
                &format!("attachment; filename=\"{name}.csv\""),
            )
        } else {
            Response::json(200, &report).with_header(
                "Content-Disposition",
                &format!("attachment; filename=\"{name}.json\""),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(time: u64, kind: &str, actor: &str, message: &str) -> Event {
        Event {
            time,
            kind: kind.into(),
            device: String::new(),
            actor: actor.into(),
            message: message.into(),
            prev: String::new(),
            devices: Vec::new(),
            changes: Default::default(),
        }
    }

    #[test]
    fn proposals_are_paired_with_their_decisions() {
        let w = WAITING;
        let events = vec![
            ev(
                100,
                "rollout.create",
                "olga",
                &format!("r1 app 1.2 on 3 device(s) in 1 wave(s){w}"),
            ),
            ev(
                110,
                "config.create",
                "olga",
                &format!("c1 app/app.toml rev 1 for site=izmir{w}"),
            ),
            ev(
                120,
                "bulk.request",
                "ali",
                &format!("b1 restart of app on 4 devices (site=izmir){w}"),
            ),
            ev(
                130,
                "session.failed",
                "",
                "login failed for \"x\" from 1.2.3.4: password",
            ),
            ev(
                160,
                "rollout.approve",
                "ada",
                "r1 app 1.2: approve: change 42",
            ),
            ev(
                170,
                "config.update",
                "olga",
                &format!("c1 app/app.toml rev 2{w}"),
            ),
            ev(
                200,
                "config.approve",
                "ada",
                "c1 app/app.toml rev 1: approved",
            ),
            ev(210, "bulk.reject", "ali", "b1: withdrawn"),
            ev(
                300,
                "config.reject",
                "ada",
                "c1 app/app.toml rev 2: rejected: wrong port",
            ),
            // Not a proposal: made without four eyes.
            ev(
                310,
                "rollout.create",
                "olga",
                "r2 app 1.3 on 3 device(s) in 1 wave(s)",
            ),
            ev(320, "access.denied", "ida", "GET /api/v1/history"),
            // Slipped through: approved by its proposer.
            ev(
                400,
                "rollout.create",
                "ada",
                &format!("r3 app 1.4 on 1 device(s) in 1 wave(s){w}"),
            ),
            ev(405, "rollout.approve", "ada", "r3 app 1.4: approve"),
            ev(
                500,
                "bulk.request",
                "ali",
                &format!("b2 stop of app on 1 devices (site=izmir){w}"),
            ),
        ];
        let p = pairs(&events, 0, 1000);
        let got: Vec<(&str, &str, &str, &str, Option<u64>)> = p
            .iter()
            .map(|p| {
                (
                    p.kind.as_str(),
                    p.id.as_str(),
                    p.decision.as_str(),
                    p.decided_by.as_str(),
                    p.wait(),
                )
            })
            .collect();
        assert_eq!(
            got,
            vec![
                ("rollout", "r1", "approved", "ada", Some(60)),
                ("config", "c1 rev 1", "approved", "ada", Some(90)),
                ("bulk", "b1", "withdrawn", "ali", Some(90)),
                ("config", "c1 rev 2", "rejected", "ada", Some(130)),
                ("rollout", "r3", "approved", "ada", Some(5)),
                ("bulk", "b2", "pending", "", None),
            ]
        );
        assert_eq!(p[0].by, "olga");
        assert_eq!(p[0].subject, "r1 app 1.2 on 3 device(s) in 1 wave(s)");
        let s = summary(&events, &p, 0, 1000);
        assert_eq!(s["proposals"], 6);
        assert_eq!(s["approved"], 3);
        assert_eq!(s["rejected"], 1);
        assert_eq!(s["withdrawn"], 1);
        assert_eq!(s["pending"], 1);
        assert_eq!(s["wait_median"], 90);
        assert_eq!(s["wait_max"], 130);
        assert_eq!(s["four_eyes_violations"], 1);
        assert_eq!(s["logins_failed"], 1);
        assert_eq!(s["access_denied"], 1);
        // A period: proposed or decided in it.
        let ids: Vec<String> = pairs(&events, 150, 250).into_iter().map(|p| p.id).collect();
        assert_eq!(ids, ["r1", "c1 rev 1", "b1", "c1 rev 2"]);
        let s = summary(&events, &pairs(&events, 150, 250), 150, 250);
        assert_eq!(s["logins_failed"], 0);
        // A decision whose proposal was rotated out.
        let p = pairs(&events[4..5], 0, 1000);
        assert_eq!(
            (p[0].by.as_str(), p[0].proposed, p[0].wait()),
            ("", None, None)
        );
    }

    #[test]
    fn the_report_is_admin_only_and_its_head_anchors_a_later_export() {
        use crate::api::new_token;
        use crate::users::Role;
        let d = std::env::temp_dir().join(format!("es-fleet-report-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let store = crate::store::Store::open(&d).unwrap();
        let (a, admin) = new_token("ada", Role::Admin);
        let (o, op) = new_token("olga", Role::Operator);
        store
            .update(|tx| {
                tx.put(a)?;
                tx.put(o)?;
                tx.event(
                    "rollout.create",
                    "",
                    "olga",
                    format!("r1 app 1.2 on 1 device(s) in 1 wave(s){WAITING}"),
                );
                tx.event("rollout.approve", "", "ada", "r1 app 1.2: approve");
                tx.event(
                    "bulk.request",
                    "",
                    "olga",
                    format!("b1 restart of app on 2 devices (site=a){WAITING}"),
                );
                Ok::<_, String>(())
            })
            .unwrap();
        let app = App::new(store);
        let get = |path: &str, tok: &str| {
            let (p, q) = path.split_once('?').unwrap_or((path, ""));
            let r = Request {
                method: "GET".into(),
                path: p.into(),
                query: crate::http::parse_query(q),
                headers: vec![("authorization".into(), format!("Bearer {tok}"))],
                ..Default::default()
            };
            app.handle(&r)
        };
        assert_eq!(get("/api/v1/audit/report", &op).status, 403);
        assert_eq!(get("/api/v1/audit/report?from=x", &admin).status, 400);
        assert_eq!(get("/api/v1/audit/report?from=9&to=9", &admin).status, 400);
        let r = get("/api/v1/audit/report", &admin);
        assert_eq!(r.status, 200);
        let v: Value = serde_json::from_slice(&r.body_bytes()).unwrap();
        assert_eq!(v["summary"]["proposals"], 2);
        assert_eq!(v["summary"]["approved"], 1);
        assert_eq!(v["summary"]["pending"], 1);
        assert_eq!(v["summary"]["four_eyes_violations"], 0);
        assert_eq!(v["proposals"][0]["by"], "olga");
        assert_eq!(v["proposals"][0]["decided_by"], "ada");
        // The head is the log's, signed: an export taken now holds it at
        // its place (the report's own event comes after it).
        let head = &v["head"]["export"];
        let (count, _) = app.store.event_head();
        assert_eq!(head["count"].as_u64().unwrap() + 1, count);
        let x = get("/api/v1/events/export", &admin);
        assert_eq!(x.status, 200);
        let export = String::from_utf8(x.body_bytes().to_vec()).unwrap();
        let key = app.key.as_ref().unwrap().public_hex();
        assert!(edgeslot_tool::audit::verify(&export, Some(&key)).is_ok());
        let anchor = serde_json::to_string(&v["head"]).unwrap();
        assert_eq!(
            edgeslot_tool::audit::check_anchor(&export, &anchor, Some(&key)),
            Ok(edgeslot_tool::audit::Anchored::Found(
                head["count"].as_u64().unwrap()
            ))
        );
        // The CSV: the head and one row per proposal; the report is logged.
        let c = get("/api/v1/audit/report?format=csv", &admin);
        let text = String::from_utf8(c.body_bytes().to_vec()).unwrap();
        assert!(text.contains("signed yes"), "{text}");
        assert_eq!(text.lines().filter(|l| !l.starts_with('#')).count(), 3);
        assert!(text.contains("rollout,r1,"));
        let logged = app
            .store
            .all_events(|e| e.kind == "audit.report" && e.actor == "ada");
        assert_eq!(logged.len(), 2);
        // The line pre-filter keeps every event the report's filter wants.
        let want = |e: &Event| {
            e.message.contains(WAITING)
                || e.kind.ends_with(".approve")
                || e.kind.ends_with(".reject")
                || e.kind == "session.failed"
                || e.kind == "access.denied"
        };
        let all = app.store.all_events(want);
        assert!(all.len() >= 3, "{}", all.len());
        assert_eq!(app.store.events_where(&REPORT_NEEDLES, want), all);
        let _ = std::fs::remove_dir_all(&d);
    }
}
