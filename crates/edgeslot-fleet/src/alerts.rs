//! Alerts: rules watch the fleet (a device offline, a plugin in trouble,
//! a halted rollout, a configuration a device refused) and post to
//! webhooks when an alert opens and when it resolves (docs/FLEET.md,
//! "Alerts").

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::api::{App, Caller};
use crate::http::{Request, Response};
use crate::rollouts::State;
use crate::store::{self, Data, Record};
use crate::users::Role;

pub const KINDS: [&str; 7] = [
    "device.offline",
    "plugin.problem",
    "rollout.halted",
    "config.failed",
    "config.halted",
    "approval.pending",
    "sites.report",
];
/// An alert resolves once its condition has been gone this long, so a
/// device that flaps does not page twice.
pub const RESOLVE_AFTER: u64 = 120;
/// How long a condition stays gone before its alert resolves: a decided
/// proposal does not come back, so at once.
fn resolve_after(kind: &str) -> u64 {
    if kind == "approval.pending" {
        0
    } else {
        RESOLVE_AFTER
    }
}
/// A halted rollout alerts for this long (or until a newer rollout of
/// the package starts).
pub const ROLLOUT_WINDOW: u64 = 24 * 3600;
/// Closed alerts kept on disk.
pub const KEEP_CLOSED: usize = 500;
pub const MAX_TARGETS: usize = 8;
/// Delivery attempts per webhook and message; waits 5, 10, 20 s between.
pub const ATTEMPTS: u32 = 4;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AlertRule {
    pub id: String,
    pub name: String,
    pub kind: String,
    /// How long the condition must hold before the alert opens.
    pub minutes: u64,
    /// Labels a device must all have (empty: every device).
    #[serde(default)]
    pub selector: BTreeMap<String, String>,
    /// Webhook URLs (http or https); none: the panel only.
    pub targets: Vec<String>,
    pub enabled: bool,
    pub created: u64,
    pub created_by: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Alert {
    pub id: String,
    pub rule: String,
    pub kind: String,
    /// What it is about: a device id, a rollout id, `<config>:<device>`.
    pub key: String,
    #[serde(default)]
    pub device: String,
    pub subject: String,
    pub message: String,
    pub opened: u64,
    /// 0 while open.
    #[serde(default)]
    pub closed: u64,
    /// When the condition went away (0: still there).
    #[serde(default)]
    pub clear_since: u64,
    /// Who silenced it (no more notifications until it resolves).
    #[serde(default)]
    pub acked_by: String,
}

impl Record for AlertRule {
    const KIND: &'static str = "alert-rules";
    fn id(&self) -> &str {
        &self.id
    }
    fn table(d: &mut Data) -> &mut BTreeMap<String, Self> {
        &mut d.alert_rules
    }
}

impl Record for Alert {
    const KIND: &'static str = "alerts";
    fn id(&self) -> &str {
        &self.id
    }
    fn table(d: &mut Data) -> &mut BTreeMap<String, Self> {
        &mut d.alerts
    }
}

/// One condition that holds now.
struct Hit {
    key: String,
    device: String,
    subject: String,
    message: String,
    /// Since when it holds, when known (else: first seen by the server).
    since: Option<u64>,
}

/// A webhook message waiting to be sent.
#[derive(Debug, Clone)]
pub struct Delivery {
    pub target: String,
    pub body: Value,
    pub what: String,
    pub attempt: u32,
    pub due: u64,
}

/// Memory-only alert state: when conditions were first seen, and the
/// outgoing webhook queue.
#[derive(Default)]
pub struct Alerts {
    first_seen: Mutex<HashMap<(String, String), u64>>,
    pub queue: Mutex<VecDeque<Delivery>>,
    /// Webhooks may go to this machine or link-local addresses
    /// (`serve --allow-local-webhooks`); off by default (faz-22/07).
    pub allow_local: std::sync::atomic::AtomicBool,
}

/// Refuses a webhook host that resolves to this machine (loopback,
/// unspecified), a link-local address (cloud metadata at 169.254.169.254)
/// or a multicast/broadcast one: an operator must not reach the server's
/// own services through it. Private networks (10/8, 192.168/16, ...) stay
/// allowed: chat and automation servers live there. A name that does not
/// resolve now is checked again when the message is sent.
pub fn check_target(t: &str, allow_local: bool) -> Result<(), String> {
    checked_addrs(t, allow_local, &system_lookup).map(|_| ())
}

/// The system resolver.
fn system_lookup(host: &str, port: u16) -> std::io::Result<Vec<std::net::SocketAddr>> {
    use std::net::ToSocketAddrs;
    Ok((host, port).to_socket_addrs()?.collect())
}

type Lookup<'a> = dyn Fn(&str, u16) -> std::io::Result<Vec<std::net::SocketAddr>> + 'a;

/// Resolves the target's host once with `lookup` and checks every
/// address ([`check_target`]); returns them (empty: it does not resolve,
/// or `allow_local` makes the check moot). The message then goes to one
/// of exactly these addresses (faz-25/02): a name that answers a public
/// address to the check and a local one to the connection (DNS
/// rebinding) cannot reach this machine.
fn checked_addrs(
    t: &str,
    allow_local: bool,
    lookup: &Lookup<'_>,
) -> Result<Vec<std::net::SocketAddr>, String> {
    use std::net::IpAddr;
    let url = edgeslot_tool::http::Url::parse(target(t).1)?;
    if allow_local {
        return Ok(vec![]);
    }
    let host = url.host.trim_start_matches('[').trim_end_matches(']');
    let Ok(addrs) = lookup(host, url.port) else {
        return Ok(vec![]);
    };
    for a in &addrs {
        let ip = match a.ip() {
            IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(IpAddr::V6(v6), IpAddr::V4),
            ip => ip,
        };
        let local = ip.is_loopback()
            || ip.is_unspecified()
            || ip.is_multicast()
            || match ip {
                IpAddr::V4(v4) => v4.is_link_local() || v4.is_broadcast(),
                IpAddr::V6(v6) => (v6.segments()[0] & 0xffc0) == 0xfe80,
            };
        if local {
            return Err(format!(
                "{} resolves to {ip}, a local or link-local address \
                 (allowed only with serve --allow-local-webhooks)",
                url.host
            ));
        }
    }
    Ok(addrs)
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn label_match(labels: &BTreeMap<String, String>, sel: &BTreeMap<String, String>) -> bool {
    sel.iter().all(|(k, v)| labels.get(k) == Some(v))
}

fn ago(s: u64) -> String {
    match s {
        0..=119 => format!("{s} s"),
        120..=7199 => format!("{} min", s / 60),
        _ => format!("{} h", s / 3600),
    }
}

/// The webhook URL as a viewer sees it: scheme and host only.
/// How a webhook wants its message (faz-21/03).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Format {
    /// The JSON object as is (`text`, `message`, `state`, `url`, `rule`, `alert`).
    Generic,
    /// A Slack incoming webhook: `{"text"}` with a link.
    Slack,
    /// A Teams channel webhook (Workflows or connector): an Adaptive Card.
    Teams,
}

/// A target is a URL, optionally after `slack:`, `teams:` or `generic:`;
/// without a prefix Slack and Teams webhook hosts are recognised.
pub fn target(t: &str) -> (Format, &str) {
    for (p, f) in [
        ("slack:", Format::Slack),
        ("teams:", Format::Teams),
        ("generic:", Format::Generic),
    ] {
        if let Some(u) = t.strip_prefix(p) {
            return (f, u);
        }
    }
    let host = t
        .split_once("://")
        .map_or("", |(_, r)| r.split(['/', '?', ':']).next().unwrap_or(""));
    let f = if host == "hooks.slack.com" {
        Format::Slack
    } else if host == "outlook.office.com"
        || host.ends_with(".webhook.office.com")
        || host.ends_with(".logic.azure.com")
        || host.ends_with(".powerplatform.com")
    {
        Format::Teams
    } else {
        Format::Generic
    };
    (f, t)
}

/// The message a target gets, from the generic one.
pub fn render(f: Format, b: &Value) -> Value {
    let url = b["url"].as_str();
    match f {
        Format::Generic => b.clone(),
        Format::Slack => {
            let mut text = b["text"].as_str().unwrap_or("").to_string();
            if let Some(u) = url {
                text += &format!("\n<{u}|Open in Edgeslot>");
            }
            json!({ "text": text })
        }
        Format::Teams => {
            let open = b["state"] == "open";
            let title = format!(
                "{} {}",
                if open { "FIRING" } else { "RESOLVED" },
                b["rule"]["name"].as_str().unwrap_or("")
            );
            let mut card = json!({
                "$schema": "http://adaptivecards.io/schemas/adaptive-card.json",
                "type": "AdaptiveCard",
                "version": "1.4",
                "body": [
                    {"type": "TextBlock", "text": title, "weight": "Bolder", "size": "Medium",
                     "color": if open { "Attention" } else { "Good" }, "wrap": true},
                    {"type": "TextBlock", "text": b["message"], "wrap": true},
                    {"type": "FactSet", "facts": [
                        {"title": "Kind", "value": b["rule"]["kind"]},
                        {"title": "Subject", "value": b["alert"]["subject"]},
                    ]},
                ],
            });
            if let Some(u) = url {
                card["actions"] =
                    json!([{"type": "Action.OpenUrl", "title": "Open in Edgeslot", "url": u}]);
            }
            json!({
                "type": "message",
                "attachments": [{"contentType": "application/vnd.microsoft.card.adaptive", "content": card}],
            })
        }
    }
}

/// What a resolved alert says: its subject is fine again.
fn resolved_message(a: &Alert, now: u64) -> String {
    let open = crate::devices::span(now.saturating_sub(a.opened));
    match a.kind.as_str() {
        "device.offline" => format!("{} is back online (alert open {open})", a.subject),
        "plugin.problem" => format!("{}: every plugin runs again (alert open {open})", a.subject),
        "rollout.halted" => format!(
            "{}: no longer needs attention (alert open {open})",
            a.subject
        ),
        "config.failed" => format!(
            "{}: no failed configuration left (alert open {open})",
            a.subject
        ),
        "config.halted" => format!(
            "{}: the staged rollout runs again or was replaced (alert open {open})",
            a.subject
        ),
        _ => format!("{}: resolved (alert open {open})", a.subject),
    }
}

fn masked(t: &str) -> String {
    let (_, url) = target(t);
    let prefix = &t[..t.len() - url.len()];
    format!("{prefix}{}", masked_url(url))
}

fn masked_url(url: &str) -> String {
    match url.split_once("://") {
        Some((scheme, rest)) => {
            let host = rest.split(['/', '?']).next().unwrap_or("");
            format!("{scheme}://{host}/…")
        }
        None => "…".into(),
    }
}

impl App {
    /// The panel page of an alert's subject, when `--public-url` is set.
    pub fn alert_link(&self, a: &Alert) -> Option<String> {
        let base = self.public_url.as_ref()?;
        let page = match a.kind.as_str() {
            "rollout.halted" => format!("#/rollouts/{}", a.key),
            "config.failed" => format!("#/configs/{}", a.key.split(':').next().unwrap_or("")),
            "config.halted" => format!("#/configs/{}", a.key),
            // `<kind>:<id>` (faz-28/03).
            "approval.pending" => match a.key.split_once(':') {
                Some(("rollout", id)) => format!("#/rollouts/{id}"),
                Some(("config", id)) => format!("#/configs/{id}"),
                Some((_, id)) => format!("#/actions/{id}"),
                None => "#/approvals".to_string(),
            },
            _ if !a.device.is_empty() => format!("#/devices/{}", a.device),
            _ => "#/alerts".to_string(),
        };
        Some(format!("{base}/{page}"))
    }

    fn hits(&self, d: &Data, rule: &AlertRule, now: u64) -> Vec<Hit> {
        let devices = d
            .devices
            .values()
            .filter(|x| !x.revoked && label_match(&x.labels, &rule.selector));
        match rule.kind.as_str() {
            "device.offline" => devices
                .filter(|x| !self.is_online(x, d.live.get(&x.id), now))
                .filter_map(|x| {
                    let seen = d
                        .live
                        .get(&x.id)
                        .map_or(x.last_seen, |l| l.last_seen.max(x.last_seen));
                    (seen > 0).then(|| Hit {
                        key: x.id.clone(),
                        device: x.id.clone(),
                        subject: x.name.clone(),
                        message: format!(
                            "{} is offline (last heartbeat {} ago)",
                            x.name,
                            ago(now.saturating_sub(seen))
                        ),
                        since: Some(seen),
                    })
                })
                .collect(),
            "plugin.problem" => devices
                .filter(|x| self.is_online(x, d.live.get(&x.id), now))
                .filter_map(|x| {
                    let p = crate::devices::problems(&x.status);
                    (!p.is_empty()).then(|| Hit {
                        key: x.id.clone(),
                        device: x.id.clone(),
                        subject: x.name.clone(),
                        message: format!("{}: {} not running", x.name, p.join(", ")),
                        since: None,
                    })
                })
                .collect(),
            "rollout.halted" => d
                .rollouts
                .values()
                .filter(|r| {
                    r.state == State::RolledBack
                        && !r.reason.starts_with("rolled back by")
                        && now.saturating_sub(r.updated) < ROLLOUT_WINDOW
                        && label_match(&r.selector, &rule.selector)
                        && !d
                            .rollouts
                            .values()
                            .any(|o| o.package == r.package && o.created > r.created)
                })
                .map(|r| Hit {
                    key: r.id.clone(),
                    device: String::new(),
                    subject: format!("{} {}", r.package, r.version),
                    message: format!(
                        "rollout of {} {} halted and rolled back: {}",
                        r.package, r.version, r.reason
                    ),
                    since: Some(r.updated),
                })
                .collect(),
            "config.failed" => {
                let mut v = vec![];
                for s in d.configs.values() {
                    let keys = crate::configs::label_keys(s);
                    for x in d
                        .devices
                        .values()
                        .filter(|x| !x.revoked && label_match(&x.labels, &rule.selector))
                    {
                        let (st, rev, err) = crate::configs::device_state(d, s, &keys, x);
                        if st == "failed" {
                            v.push(Hit {
                                key: format!("{}:{}", s.id, x.id),
                                device: x.id.clone(),
                                subject: x.name.clone(),
                                message: format!(
                                    "{} refused {}/{} rev {}: {err}",
                                    x.name,
                                    s.plugin,
                                    s.file,
                                    rev.unwrap_or(0)
                                ),
                                since: None,
                            });
                        }
                    }
                }
                v
            }
            // A staged configuration rollout halted (faz-32/01).
            "config.halted" => d
                .configs
                .values()
                .filter(|s| label_match(&s.selector, &rule.selector))
                .filter_map(|s| {
                    let r = s
                        .staged()
                        .filter(|r| r.state == crate::configs::Stage::Halted)?;
                    Some(Hit {
                        key: s.id.clone(),
                        device: String::new(),
                        subject: format!("{}/{} rev {}", s.plugin, s.file, r.rev),
                        message: format!(
                            "rollout of {}/{} rev {} halted in wave {}/{}: {}",
                            s.plugin,
                            s.file,
                            r.rev,
                            r.wave + 1,
                            r.plan.waves.len(),
                            r.reason
                        ),
                        since: Some(r.updated),
                    })
                })
                .collect(),
            // A proposal waiting `minutes` for a second admin (faz-28/03);
            // the selector must be among the proposal's own labels.
            "approval.pending" => crate::approval::pending(d)
                .into_iter()
                .filter(|p| label_match(&p.selector, &rule.selector))
                .map(|p| Hit {
                    key: format!("{}:{}", p.kind, p.id),
                    device: String::new(),
                    subject: p.subject.clone(),
                    message: format!(
                        "{} by {} waits for an admin's approval ({} so far)",
                        p.subject,
                        p.by,
                        ago(now.saturating_sub(p.since))
                    ),
                    since: Some(p.since),
                })
                .collect(),
            _ => vec![],
        }
    }

    /// Opens and resolves alerts; the server's tick calls it.
    pub fn alerts_tick(&self) {
        self.tokens_tick();
        let now = self.now();
        let mut notify: Vec<(AlertRule, Alert, &'static str)> = vec![];
        let rules: Vec<AlertRule> = self.store.read(|d| {
            d.alert_rules
                .values()
                .filter(|r| r.enabled)
                .cloned()
                .collect()
        });
        let mut seen_keys: Vec<(String, String)> = vec![];
        for rule in &rules {
            let hits = self.store.read(|d| self.hits(d, rule, now));
            let mut first = lock(&self.alerts.first_seen);
            self.store.update(|tx| {
                let mut active = std::collections::BTreeSet::new();
                for h in hits {
                    active.insert(h.key.clone());
                    let k = (rule.id.clone(), h.key.clone());
                    seen_keys.push(k.clone());
                    let since = h.since.unwrap_or_else(|| *first.entry(k).or_insert(now));
                    let open = tx
                        .data
                        .alerts
                        .values()
                        .find(|a| a.rule == rule.id && a.key == h.key && a.closed == 0)
                        .cloned();
                    match open {
                        Some(mut a) => {
                            if a.clear_since != 0 || a.message != h.message {
                                a.clear_since = 0;
                                a.message = h.message;
                                let _ = tx.put(a);
                            }
                        }
                        None if now.saturating_sub(since) >= rule.minutes * 60 => {
                            let a = Alert {
                                id: format!("a{}", store::hex(&store::random(5))),
                                rule: rule.id.clone(),
                                kind: rule.kind.clone(),
                                key: h.key,
                                device: h.device,
                                subject: h.subject,
                                message: h.message,
                                opened: now,
                                closed: 0,
                                clear_since: 0,
                                acked_by: String::new(),
                            };
                            tx.event(
                                "alert.open",
                                &a.device,
                                "",
                                format!("{}: {}", rule.name, a.message),
                            );
                            if tx.put(a.clone()).is_ok() {
                                notify.push((rule.clone(), a, "open"));
                            }
                        }
                        None => {}
                    }
                }
                let open: Vec<Alert> = tx
                    .data
                    .alerts
                    .values()
                    .filter(|a| a.rule == rule.id && a.closed == 0 && !active.contains(&a.key))
                    .cloned()
                    .collect();
                for mut a in open {
                    if a.clear_since == 0 {
                        a.clear_since = now;
                        let _ = tx.put(a);
                    } else if now.saturating_sub(a.clear_since) >= resolve_after(&rule.kind) {
                        a.closed = now;
                        tx.event(
                            "alert.resolved",
                            &a.device,
                            "",
                            format!("{}: {} resolved", rule.name, a.subject),
                        );
                        if tx.put(a.clone()).is_ok() {
                            notify.push((rule.clone(), a, "resolved"));
                        }
                    }
                }
            });
        }
        // Alerts of deleted or disabled rules close quietly.
        self.store.update(|tx| {
            let orphans: Vec<Alert> = tx
                .data
                .alerts
                .values()
                .filter(|a| {
                    a.closed == 0
                        && a.rule != crate::anchor::BUILTIN_RULE
                        && a.rule != crate::tokens::EXPIRY_RULE
                        && !rules.iter().any(|r| r.id == a.rule)
                })
                .cloned()
                .collect();
            for mut a in orphans {
                a.closed = now;
                let _ = tx.put(a);
            }
            prune(tx);
        });
        lock(&self.alerts.first_seen).retain(|k, _| seen_keys.contains(k));
        for (rule, a, state) in notify {
            self.enqueue(&rule, &a, state, now);
        }
    }

    fn enqueue(&self, rule: &AlertRule, a: &Alert, state: &str, now: u64) {
        let mark = if state == "open" {
            "FIRING"
        } else {
            "RESOLVED"
        };
        let message = if state == "open" {
            a.message.clone()
        } else {
            resolved_message(a, now)
        };
        let text = format!("[edgeslot] {mark} {}: {message}", rule.name);
        let body = json!({
            "text": text,
            "message": message,
            "url": self.alert_link(a),
            "state": state,
            "rule": {"id": rule.id, "name": rule.name, "kind": rule.kind},
            "alert": a,
        });
        let mut q = lock(&self.alerts.queue);
        for t in &rule.targets {
            q.push_back(Delivery {
                target: t.clone(),
                body: body.clone(),
                what: format!("{} {state} ({})", a.id, rule.name),
                attempt: 0,
                due: now,
            });
        }
    }

    /// Sends the webhook messages that are due; the server calls it from
    /// its own thread (a slow receiver must not hold up the tick).
    pub fn deliver_due(&self) {
        let now = self.now();
        let due: Vec<Delivery> = {
            let mut q = lock(&self.alerts.queue);
            let (d, rest): (Vec<_>, Vec<_>) = q.drain(..).partition(|x| x.due <= now);
            q.extend(rest);
            d
        };
        let allow_local = self
            .alerts
            .allow_local
            .load(std::sync::atomic::Ordering::Relaxed);
        for mut d in due {
            // Checked again: the name may resolve elsewhere by now; the
            // message goes to the address just checked.
            let r = send(&d.target, allow_local, &system_lookup, &d.body);
            let host = masked(&d.target);
            let anchor = d.what.starts_with(crate::anchor::WHAT);
            match &r {
                Ok(()) if anchor => self.anchor_delivered(true, &host, ""),
                Err(e) if anchor && d.attempt + 1 >= ATTEMPTS => {
                    self.anchor_delivered(false, &host, e)
                }
                _ => {}
            }
            match r {
                Ok(()) => self
                    .store
                    .update(|tx| tx.event("alert.sent", "", "", format!("{} → {host}", d.what))),
                Err(e) if d.attempt + 1 >= ATTEMPTS => self.store.update(|tx| {
                    tx.event(
                        "alert.failed",
                        "",
                        "",
                        format!(
                            "{} → {host}: {e} (gave up after {ATTEMPTS} attempts)",
                            d.what
                        ),
                    )
                }),
                Err(_) => {
                    d.due = now + 5 * (1 << d.attempt);
                    d.attempt += 1;
                    lock(&self.alerts.queue).push_back(d);
                }
            }
        }
    }

    /// `/api/v1/alerts...` and `/api/v1/alert-rules...`.
    pub(crate) fn alert_api(
        &self,
        m: &str,
        rest: &[&str],
        req: &Request,
        caller: &Caller,
    ) -> Option<Response> {
        let r = match (m, rest) {
            ("GET", ["alerts"]) => {
                let full = caller.role >= Role::Operator;
                let v = self.store.read(|d| {
                    let mut open: Vec<&Alert> =
                        d.alerts.values().filter(|a| a.closed == 0).collect();
                    open.sort_by_key(|a| std::cmp::Reverse(a.opened));
                    let mut closed: Vec<&Alert> =
                        d.alerts.values().filter(|a| a.closed != 0).collect();
                    closed.sort_by_key(|a| std::cmp::Reverse(a.closed));
                    closed.truncate(100);
                    let rules: Vec<Value> = d
                        .alert_rules
                        .values()
                        .map(|r| {
                            let mut v = json!(r);
                            if !full {
                                v["targets"] =
                                    json!(r.targets.iter().map(|t| masked(t)).collect::<Vec<_>>());
                            }
                            v["open"] = json!(open.iter().filter(|a| a.rule == r.id).count());
                            v
                        })
                        .collect();
                    // Device names, so the panel needs no device list.
                    let named = |list: Vec<&Alert>| -> Vec<Value> {
                        list.into_iter()
                            .map(|a| {
                                let mut v = json!(a);
                                if let Some(dev) = d.devices.get(&a.device) {
                                    v["device_name"] = json!(dev.name);
                                }
                                v
                            })
                            .collect()
                    };
                    json!({"open": named(open), "closed": named(closed), "rules": rules, "kinds": KINDS})
                });
                Response::json(200, &v)
            }
            ("POST", ["alerts", id, "ack"]) => {
                let r = self.store.update(|tx| {
                    let mut a = tx.data.alerts.get(*id).cloned().filter(|a| a.closed == 0)?;
                    a.acked_by = caller.name().to_string();
                    tx.event(
                        "alert.ack",
                        &a.device,
                        caller.name(),
                        format!("silenced: {}", a.message),
                    );
                    tx.put(a.clone()).ok()?;
                    Some(a)
                });
                match r {
                    Some(a) => Response::json(200, &json!(a)),
                    None => Response::error(404, "not_found", "no such open alert"),
                }
            }
            ("POST", ["alert-rules"]) => match self.make_rule(req, caller) {
                Ok(rule) => {
                    let v = json!(rule);
                    let name = rule.name.clone();
                    match self.store.update(|tx| {
                        tx.put(rule)?;
                        tx.event(
                            "alert.rule",
                            "",
                            caller.name(),
                            format!("alert rule {name} created"),
                        );
                        Ok::<_, String>(())
                    }) {
                        Ok(()) => Response::json(201, &v),
                        Err(e) => Response::error(500, "store", &e),
                    }
                }
                Err(r) => r,
            },
            ("PATCH", ["alert-rules", id]) => {
                let b: Value = serde_json::from_slice(&req.body).unwrap_or_default();
                let r = self.store.update(|tx| {
                    let mut r = tx.data.alert_rules.get(*id).cloned()?;
                    if let Some(e) = b["enabled"].as_bool() {
                        r.enabled = e;
                    }
                    tx.event(
                        "alert.rule",
                        "",
                        caller.name(),
                        format!(
                            "alert rule {} {}",
                            r.name,
                            if r.enabled { "enabled" } else { "disabled" }
                        ),
                    );
                    tx.put(r.clone()).ok()?;
                    Some(r)
                });
                match r {
                    Some(r) => Response::json(200, &json!(r)),
                    None => Response::error(404, "not_found", "no such rule"),
                }
            }
            ("DELETE", ["alert-rules", id]) => {
                let r = self.store.update(|tx| {
                    let r = tx.remove::<AlertRule>(id).ok()??;
                    tx.event(
                        "alert.rule",
                        "",
                        caller.name(),
                        format!("alert rule {} deleted", r.name),
                    );
                    Some(())
                });
                match r {
                    Some(()) => Response::new(204, "text/plain", ""),
                    None => Response::error(404, "not_found", "no such rule"),
                }
            }
            ("POST", ["alert-rules", id, "test"]) => {
                let Some(rule) = self.store.read(|d| d.alert_rules.get(*id).cloned()) else {
                    return Some(Response::error(404, "not_found", "no such rule"));
                };
                let a = Alert {
                    id: "test".into(),
                    rule: rule.id.clone(),
                    kind: rule.kind.clone(),
                    key: "test".into(),
                    device: String::new(),
                    subject: "test".into(),
                    message: format!(
                        "test message from edgeslot fleet, sent by {}",
                        caller.name()
                    ),
                    opened: self.now(),
                    closed: 0,
                    clear_since: 0,
                    acked_by: String::new(),
                };
                self.enqueue(&rule, &a, "open", self.now());
                Response::json(202, &json!({"queued": rule.targets.len()}))
            }
            (_, ["alerts" | "alert-rules", ..]) => {
                Response::error(405, "method_not_allowed", "method not allowed")
            }
            _ => return None,
        };
        Some(r)
    }

    fn make_rule(&self, req: &Request, caller: &Caller) -> Result<AlertRule, Response> {
        let bad = |c: &str, m: &str| Response::error(400, c, m);
        let b: Value =
            serde_json::from_slice(&req.body).map_err(|e| bad("bad_json", &e.to_string()))?;
        let name = b["name"].as_str().unwrap_or("").trim();
        if name.is_empty() || name.chars().count() > 80 {
            return Err(bad("bad_name", "name: 1-80 characters"));
        }
        let kind = b["kind"].as_str().unwrap_or("");
        if !KINDS.contains(&kind) {
            return Err(bad(
                "bad_kind",
                &format!("kind: one of {}", KINDS.join(", ")),
            ));
        }
        let minutes = match &b["minutes"] {
            Value::Null => {
                if kind == "device.offline" {
                    5
                } else {
                    0
                }
            }
            v => v
                .as_u64()
                .filter(|m| *m <= 7 * 24 * 60)
                .ok_or_else(|| bad("bad_minutes", "minutes: 0-10080"))?,
        };
        let selector = crate::devices::labels(&b["selector"])?;
        // A monthly report (faz-33/02) goes out whole or for one value of
        // the report's label: no other selector could narrow it.
        if kind == "sites.report" {
            let Some(by) = self.history_by.get() else {
                return Err(bad(
                    "no_groups",
                    "the server was started without --history-by",
                ));
            };
            if selector.keys().any(|k| k != by) {
                return Err(bad(
                    "bad_selector",
                    &format!("a sites.report rule selects at most one value of {by}"),
                ));
            }
        }
        let targets: Vec<String> = match b["targets"].as_array() {
            Some(a) => a
                .iter()
                .map(|t| t.as_str().unwrap_or("").trim().to_string())
                .collect(),
            None => vec![],
        };
        // No target: the alert shows in the panel only.
        if targets.len() > MAX_TARGETS {
            return Err(bad(
                "bad_targets",
                &format!("targets: at most {MAX_TARGETS} webhook URLs"),
            ));
        }
        let allow_local = self
            .alerts
            .allow_local
            .load(std::sync::atomic::Ordering::Relaxed);
        for t in &targets {
            if t.len() > 1024 || edgeslot_tool::http::Url::parse(target(t).1).is_err() {
                return Err(bad(
                    "bad_targets",
                    &format!("not an http(s) URL: {}", masked(t)),
                ));
            }
            check_target(t, allow_local).map_err(|e| bad("bad_targets", &e))?;
        }
        Ok(AlertRule {
            id: format!("al{}", store::hex(&store::random(5))),
            name: name.to_string(),
            kind: kind.to_string(),
            minutes,
            selector,
            targets,
            enabled: true,
            created: self.now(),
            created_by: caller.name().to_string(),
        })
    }
}

/// Drops the oldest closed alerts beyond [`KEEP_CLOSED`].
fn prune(tx: &mut store::Tx) {
    let mut closed: Vec<(u64, String)> = tx
        .data
        .alerts
        .values()
        .filter(|a| a.closed != 0)
        .map(|a| (a.closed, a.id.clone()))
        .collect();
    if closed.len() <= KEEP_CLOSED {
        return;
    }
    closed.sort();
    for (_, id) in &closed[..closed.len() - KEEP_CLOSED] {
        let _ = tx.remove::<Alert>(id);
    }
}

/// Checks the target and POSTs the rendered body to an address the check
/// passed (or by name, with `allow_local`).
fn send(t: &str, allow_local: bool, lookup: &Lookup<'_>, body: &Value) -> Result<(), String> {
    let addrs = checked_addrs(t, allow_local, lookup)?;
    if addrs.is_empty() && !allow_local {
        let host = edgeslot_tool::http::Url::parse(target(t).1)?.host;
        return Err(format!("{host} does not resolve"));
    }
    post(t, addrs.first().copied(), &render(target(t).0, body))
}

/// POSTs a JSON body, to `addr` when given; any 2xx is success.
fn post(t: &str, addr: Option<std::net::SocketAddr>, body: &Value) -> Result<(), String> {
    let url = edgeslot_tool::http::Url::parse(target(t).1)?;
    let headers = vec![
        ("Content-Type".to_string(), "application/json".to_string()),
        (
            "User-Agent".to_string(),
            format!("edgeslot-fleet/{}", crate::api::VERSION),
        ),
    ];
    let text = body.to_string();
    let r = match addr {
        Some(a) => edgeslot_tool::http::request_to(
            "POST",
            &url,
            a,
            &headers,
            Some(text.as_bytes()),
            &mut std::io::sink(),
        ),
        None => edgeslot_tool::http::request(
            "POST",
            &url,
            &headers,
            Some(text.as_bytes()),
            &mut std::io::sink(),
        ),
    }
    .map_err(|e| e.to_string())?;
    if (200..300).contains(&r.status) {
        Ok(())
    } else {
        Err(format!("HTTP {}", r.status))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Device, Live, Store};
    use std::io::{BufRead, BufReader, Read, Write};
    use std::sync::atomic::Ordering;
    use std::sync::{Arc, Mutex as M};

    /// A webhook receiver: answers `status` and keeps the JSON bodies.
    fn receiver(status: u16) -> (String, Arc<M<Vec<Value>>>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/hook/secret-part", l.local_addr().unwrap());
        let got = Arc::new(M::new(vec![]));
        let g = Arc::clone(&got);
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let mut r = BufReader::new(s);
                let mut len = 0;
                loop {
                    let mut line = String::new();
                    if r.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        len = v.trim().parse().unwrap_or(0);
                    }
                }
                let mut b = vec![0; len];
                let _ = r.read_exact(&mut b);
                if let Ok(v) = serde_json::from_slice(&b) {
                    g.lock().unwrap().push(v);
                }
                let _ = r.get_mut().write_all(
                    format!(
                        "HTTP/1.1 {status} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    )
                    .as_bytes(),
                );
            }
        });
        (url, got)
    }

    fn app(name: &str) -> (App, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("es-fleet-al-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let app = App::new(Store::open(&dir).unwrap());
        // The tests' receivers listen on 127.0.0.1.
        app.alerts.allow_local.store(true, Ordering::Relaxed);
        app.clock.store(10_000, Ordering::Relaxed);
        app.store.update(|tx| {
            for i in 0..3 {
                let mut d: Device = serde_json::from_value(json!({
                    "id": format!("d{i}"), "name": format!("gw-{i}"), "public_key": "",
                    "enrolled": 0, "labels": {"site": if i == 2 { "bursa" } else { "izmir" }}, "every": 10,
                }))
                .unwrap();
                d.status = json!({"plugins": [{"name": "meter", "state": "running"}]});
                tx.put(d).unwrap();
                tx.data.live.insert(format!("d{i}"), Live { last_seen: 10_000, online: true, written: 0 });
            }
        });
        (app, dir)
    }

    fn call(app: &App, m: &str, path: &str, body: Value) -> Response {
        let caller = Caller::test("ops");
        let req = Request {
            method: m.into(),
            path: path.into(),
            body: body.to_string().into_bytes(),
            ..Default::default()
        };
        let seg: Vec<&str> = path.trim_start_matches('/').split('/').collect();
        app.alert_api(m, &seg, &req, &caller).unwrap()
    }

    /// Moves the clock to `t`; devices marked online have just been heard from.
    fn at(app: &App, t: u64) {
        app.clock.store(t, Ordering::Relaxed);
        app.store.update(|tx| {
            tx.data
                .live
                .values_mut()
                .filter(|l| l.online)
                .for_each(|l| l.last_seen = t)
        });
        app.alerts_tick();
        app.deliver_due();
    }

    /// DNS rebinding (faz-25/02): the name is resolved once; the message
    /// goes to the address that was checked, never to what the name
    /// answers next.
    #[test]
    fn a_webhook_goes_to_the_address_that_was_checked() {
        use std::cell::Cell;
        use std::net::SocketAddr;
        let public: SocketAddr = "203.0.113.9:80".parse().unwrap();
        let local: SocketAddr = "127.0.0.1:80".parse().unwrap();
        // A rebinding name: public to the first question, local after.
        let asked = Cell::new(0);
        let rebinding = |_: &str, _: u16| {
            asked.set(asked.get() + 1);
            Ok(vec![if asked.get() == 1 { public } else { local }])
        };
        let t = "http://rebind.invalid/hook";
        assert_eq!(checked_addrs(t, false, &rebinding).unwrap(), vec![public]);
        assert!(
            checked_addrs(t, false, &rebinding).is_err(),
            "the local answer is refused"
        );

        // A name that answers local is refused before anything is sent.
        let (url, got) = receiver(200);
        let port: u16 = url
            .split(':')
            .nth(2)
            .unwrap()
            .split('/')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        let to_local = |_: &str, _: u16| Ok(vec![SocketAddr::from(([127, 0, 0, 1], port))]);
        let hook = format!("http://rebind.invalid:{port}/hook");
        let body = json!({"text": "x"});
        let e = send(&hook, false, &to_local, &body).unwrap_err();
        assert!(e.contains("local"), "{e}");
        // Sent, it connects to the address given, not to the name (which
        // does not resolve at all): nothing resolves it a second time.
        let once = Cell::new(0);
        let lookup = |_: &str, _: u16| {
            once.set(once.get() + 1);
            Ok(vec![SocketAddr::from(([127, 0, 0, 1], port))])
        };
        let _ = send(&hook, true, &lookup, &body); // allow_local: by name
        assert_eq!(once.get(), 0, "allow_local skips the check");
        post(&hook, Some(SocketAddr::from(([127, 0, 0, 1], port))), &body).unwrap();
        let mut waited = 0;
        while got.lock().unwrap().is_empty() && waited < 50 {
            std::thread::sleep(std::time::Duration::from_millis(20));
            waited += 1;
        }
        assert_eq!(
            got.lock().unwrap().len(),
            1,
            "delivered to the pinned address only"
        );
        // A name that does not resolve at send time is an error (retried).
        let nothing = |_: &str, _: u16| Err(std::io::Error::other("no such host"));
        assert!(send(&hook, false, &nothing, &body)
            .unwrap_err()
            .contains("does not resolve"));
    }

    #[test]
    fn webhooks_to_this_machine_or_link_local_are_refused() {
        for t in [
            "http://127.0.0.1:8640/api/v1/devices",
            "http://localhost/x",
            "http://169.254.169.254/latest/meta-data",
            "http://[::1]/x",
            "http://0.0.0.0/x",
            "http://[::ffff:127.0.0.1]/x",
            "http://[fe80::1]/x",
            "slack:http://127.0.0.2/x",
        ] {
            assert!(check_target(t, false).is_err(), "{t}");
            assert!(check_target(t, true).is_ok(), "{t}");
        }
        for t in [
            "http://10.0.0.5/hook",
            "https://192.168.1.2:8443/hook",
            "teams:https://203.0.113.9/x",
        ] {
            assert!(check_target(t, false).is_ok(), "{t}");
        }
        let (app, dir) = app("ssrf");
        app.alerts.allow_local.store(false, Ordering::Relaxed);
        let caller = crate::api::Caller {
            token: "t".into(),
            name: "ops".into(),
            role: crate::users::Role::Operator,
            scope: Default::default(),
        };
        let body = json!({"name": "x", "kind": "device.offline", "minutes": 5,
                          "targets": ["http://169.254.169.254/latest"]});
        let req = Request {
            method: "POST".into(),
            path: "/api/v1/alert-rules".into(),
            body: body.to_string().into_bytes(),
            ..Default::default()
        };
        let r = app.make_rule(&req, &caller).unwrap_err();
        assert_eq!(r.status, 400);
        assert!(String::from_utf8_lossy(&r.body).contains("link-local"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn targets_name_their_format_or_are_recognised() {
        assert_eq!(
            target("slack:http://relay/x"),
            (Format::Slack, "http://relay/x")
        );
        assert_eq!(target("teams:https://a/b"), (Format::Teams, "https://a/b"));
        assert_eq!(
            target("generic:https://hooks.slack.com/x"),
            (Format::Generic, "https://hooks.slack.com/x")
        );
        assert_eq!(
            target("https://hooks.slack.com/services/T/B/C").0,
            Format::Slack
        );
        assert_eq!(
            target("https://acme.webhook.office.com/webhookb2/x").0,
            Format::Teams
        );
        assert_eq!(
            target("https://prod-1.westeurope.logic.azure.com:443/workflows/x").0,
            Format::Teams
        );
        assert_eq!(target("https://example.com/hook").0, Format::Generic);
        assert_eq!(
            masked("slack:https://hooks.slack.com/services/secret"),
            "slack:https://hooks.slack.com/…"
        );
    }

    #[test]
    fn an_offline_device_opens_an_alert_once_and_it_resolves_after_a_quiet_spell() {
        let (mut app, dir) = app("offline");
        app.public_url = Some("https://fleet.example".into());
        let (url, got) = receiver(200);
        let targets = [url.clone(), format!("slack:{url}"), format!("teams:{url}")];
        let r = call(
            &app,
            "POST",
            "/alert-rules",
            json!({"name": "Izmir offline", "kind": "device.offline", "minutes": 5, "selector": {"site": "izmir"}, "targets": targets}),
        );
        assert_eq!(r.status, 201);
        // d1 stops at 10 000; d2 (bursa) too, but the selector skips it.
        let stop = |a: &App, id: &str| {
            a.store
                .update(|tx| tx.data.live.get_mut(id).unwrap().online = false)
        };
        stop(&app, "d1");
        stop(&app, "d2");
        at(&app, 10_200);
        assert!(
            app.store.read(|d| d.alerts.is_empty()),
            "opened before 5 minutes"
        );
        at(&app, 10_301);
        at(&app, 10_330);
        let open = app
            .store
            .read(|d| d.alerts.values().cloned().collect::<Vec<_>>());
        assert_eq!(open.len(), 1);
        assert_eq!((open[0].device.as_str(), open[0].closed), ("d1", 0));
        // Back for a moment, then gone again: no second page.
        let start = |a: &App, id: &str| {
            a.store
                .update(|tx| tx.data.live.get_mut(id).unwrap().online = true)
        };
        start(&app, "d1");
        at(&app, 10_340);
        stop(&app, "d1");
        at(&app, 10_400);
        // Back for good: resolves after RESOLVE_AFTER.
        start(&app, "d1");
        at(&app, 10_500);
        at(&app, 10_500 + RESOLVE_AFTER - 1);
        assert_eq!(
            app.store
                .read(|d| d.alerts.values().filter(|a| a.closed == 0).count()),
            1
        );
        at(&app, 10_500 + RESOLVE_AFTER);
        std::thread::sleep(std::time::Duration::from_millis(200));
        let all = got.lock().unwrap().clone();
        assert_eq!(all.len(), 6, "{all:?}");
        // Generic: the whole object, with the panel link.
        let msgs: Vec<&Value> = all.iter().filter(|m| m.get("state").is_some()).collect();
        let states: Vec<&str> = msgs.iter().map(|m| m["state"].as_str().unwrap()).collect();
        assert_eq!(states, ["open", "resolved"]);
        assert!(msgs[0]["text"]
            .as_str()
            .unwrap()
            .contains("FIRING Izmir offline: gw-1 is offline"));
        assert!(msgs[1]["text"]
            .as_str()
            .unwrap()
            .contains("RESOLVED Izmir offline: gw-1 is back online"));
        assert_eq!(msgs[0]["url"], "https://fleet.example/#/devices/d1");
        // Slack: text with a link.
        let slack: Vec<&str> = all
            .iter()
            .filter(|m| m.as_object().unwrap().len() == 1 && m.get("text").is_some())
            .map(|m| m["text"].as_str().unwrap())
            .collect();
        assert_eq!(slack.len(), 2);
        assert!(slack
            .iter()
            .all(|t| t.ends_with("<https://fleet.example/#/devices/d1|Open in Edgeslot>")));
        // Teams: an Adaptive Card, red then green, with the link.
        let teams: Vec<&Value> = all
            .iter()
            .filter_map(|m| m.get("attachments"))
            .map(|a| &a[0]["content"])
            .collect();
        assert_eq!(teams.len(), 2);
        let colors: Vec<&str> = teams
            .iter()
            .map(|c| c["body"][0]["color"].as_str().unwrap())
            .collect();
        assert_eq!(colors, ["Attention", "Good"]);
        assert_eq!(
            teams[0]["actions"][0]["url"],
            "https://fleet.example/#/devices/d1"
        );
        let kinds = app
            .store
            .read(|d| d.events.iter().map(|e| e.kind.clone()).collect::<Vec<_>>());
        assert_eq!(kinds.iter().filter(|k| *k == "alert.sent").count(), 6);
        assert!(kinds.contains(&"alert.resolved".to_string()));
        // A viewer does not see the webhook's path.
        let v: Value = serde_json::from_slice(&{
            let req = Request {
                method: "GET".into(),
                path: "/alerts".into(),
                ..Default::default()
            };
            let viewer = Caller {
                role: Role::Viewer,
                ..Caller::test("v")
            };
            app.alert_api("GET", &["alerts"], &req, &viewer)
                .unwrap()
                .body
        })
        .unwrap();
        assert!(!v.to_string().contains("secret-part"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn plugin_problems_wait_their_minutes_and_failed_webhooks_are_retried_then_given_up() {
        let (app, dir) = app("plugin");
        let (url, got) = receiver(500);
        call(
            &app,
            "POST",
            "/alert-rules",
            json!({"name": "Plugins", "kind": "plugin.problem", "minutes": 1, "targets": [url]}),
        );
        assert_eq!(
            call(
                &app,
                "POST",
                "/alert-rules",
                json!({"name": "x", "kind": "nope", "targets": [url]})
            )
            .status,
            400
        );
        assert_eq!(
            call(
                &app,
                "POST",
                "/alert-rules",
                json!({"name": "x", "kind": "plugin.problem", "targets": ["ftp://x"]})
            )
            .status,
            400
        );
        app.store.update(|tx| {
            let mut d = tx.data.devices["d0"].clone();
            d.status = json!({"plugins": [{"name": "meter", "state": "backoff"}]});
            tx.put(d).unwrap();
        });
        at(&app, 10_000);
        assert!(app.store.read(|d| d.alerts.is_empty()));
        at(&app, 10_060);
        let a = app
            .store
            .read(|d| d.alerts.values().next().cloned())
            .unwrap();
        assert_eq!(a.message, "gw-0: meter not running");
        // Silencing records who; the 500s are retried 4 times in all.
        assert_eq!(
            call(&app, "POST", &format!("/alerts/{}/ack", a.id), Value::Null).status,
            200
        );
        for t in [10_065, 10_075, 10_095, 10_200] {
            at(&app, t);
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert_eq!(got.lock().unwrap().len(), ATTEMPTS as usize);
        let failed = app
            .store
            .read(|d| d.events.iter().filter(|e| e.kind == "alert.failed").count());
        assert_eq!(failed, 1);
        assert!(app.alerts.queue.lock().unwrap().is_empty());
        assert_eq!(app.store.read(|d| d.alerts[&a.id].acked_by.clone()), "ops");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A proposal waiting for a second admin pages after the rule's
    /// minutes and resolves as soon as it is decided (faz-28/03).
    #[test]
    fn a_proposal_left_waiting_pages_and_resolves_once_decided() {
        let (app, dir) = app("approval");
        let (url, got) = receiver(200);
        app.require_approval.store(true, Ordering::Relaxed);
        let r = call(
            &app,
            "POST",
            "/alert-rules",
            json!({"name": "Waiting", "kind": "approval.pending", "minutes": 5,
                   "selector": {"site": "izmir"}, "targets": [url]}),
        );
        assert_eq!(r.status, 201);
        let bulk = |path: &[&str], body: Value, name: &str, role: Role| {
            let caller = Caller {
                role,
                ..Caller::test(name)
            };
            let req = Request {
                method: "POST".into(),
                body: body.to_string().into_bytes(),
                ..Default::default()
            };
            let r = app.bulk_api("POST", path, &req, &caller).unwrap();
            serde_json::from_slice::<Value>(&r.body).unwrap()
        };
        let b = bulk(
            &["actions"],
            json!({"action": "restart-plugin", "plugin": "meter", "selector": {"site": "izmir"}}),
            "olga",
            Role::Operator,
        );
        assert_eq!(b["state"], "proposed", "{b}");
        // Another, outside the rule's selector: never pages.
        bulk(
            &["actions"],
            json!({"action": "restart-plugin", "plugin": "meter", "selector": {"site": "bursa"}}),
            "olga",
            Role::Operator,
        );
        assert_eq!(app.summary()["approvals_pending"], 2);
        at(&app, 10_060);
        assert!(app.store.read(|d| d.alerts.is_empty()));
        at(&app, 10_300);
        let a = app
            .store
            .read(|d| d.alerts.values().next().cloned())
            .unwrap();
        assert_eq!(a.key, format!("bulk:{}", b["id"].as_str().unwrap()));
        assert!(
            a.message.contains("by olga waits for an admin's approval"),
            "{}",
            a.message
        );
        let id = b["id"].as_str().unwrap().to_string();
        let d = bulk(
            &["actions", id.as_str(), "approve"],
            json!({}),
            "ada",
            Role::Admin,
        );
        assert_eq!(d["state"], "sent", "{d}");
        at(&app, 10_301);
        at(&app, 10_302);
        assert!(app.store.read(|d| d.alerts[&a.id].closed) > 0);
        std::thread::sleep(std::time::Duration::from_millis(200));
        let got = got.lock().unwrap();
        let states: Vec<&str> = got.iter().filter_map(|m| m["state"].as_str()).collect();
        assert_eq!(states, vec!["open", "resolved"], "{got:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// An anchor that cannot be sent opens the built-in alert, which no
    /// rule tick closes; one that arrives later resolves it (faz-28/04).
    #[test]
    fn an_anchor_given_up_opens_the_built_in_alert_until_one_arrives() {
        let (mut app, dir) = app("anchor");
        app.key = Some(edgeslotd::sign::Signer::from_seed([4; 32]));
        let (bad, _) = receiver(500);
        let (good, got) = receiver(200);
        *app.anchors.targets.lock().unwrap() = vec![bad];
        app.store
            .update(|tx| tx.event("test.event", "", "", "x".to_string()));
        assert!(app.anchor_tick().is_some());
        for t in [10_000, 10_005, 10_015, 10_035] {
            at(&app, t);
        }
        let open = |app: &App| {
            app.store.read(|d| {
                d.alerts
                    .values()
                    .filter(|a| a.rule == crate::anchor::BUILTIN_RULE && a.closed == 0)
                    .count()
            })
        };
        assert_eq!(open(&app), 1);
        assert_eq!(app.anchors.view(true)["failed"], 1);
        assert_eq!(app.summary()["alerts_open"], 1);
        // Rule ticks leave it alone.
        at(&app, 10_100);
        assert_eq!(open(&app), 1);
        *app.anchors.targets.lock().unwrap() = vec![good];
        app.store
            .update(|tx| tx.event("test.event", "", "", "y".to_string()));
        assert!(app.anchor_tick().is_some());
        at(&app, 10_110);
        assert_eq!(open(&app), 0);
        let v = app.anchors.view(true);
        assert_eq!(
            (v["sent"].as_u64(), v["targets"].as_u64()),
            (Some(1), Some(1))
        );
        assert!(v["last_head"].as_str().is_some_and(|h| h.len() == 64));
        assert!(app.anchors.view(false).get("last_head").is_none());
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(got.lock().unwrap()[0]["anchor"]["signature"].is_string());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
