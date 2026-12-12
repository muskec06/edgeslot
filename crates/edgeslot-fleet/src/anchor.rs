//! Signed heads of the event log, sent outward (faz-27/04).
//!
//! Whoever holds both the data folder and the server key can rewrite the
//! event log and sign it again; only a head kept somewhere else shows it.
//! With `serve --audit-anchor-every <s>` the server prints such a head
//! (`{"anchor": {count, last, time, server_key, signature}}`, the fields an
//! export's last line signs) on stdout and sends it to the
//! `--audit-anchor-url` webhooks through the alert queue. `edgeslot
//! verify-events FILE --anchor <head.json>` then checks that a later export
//! still holds the anchored line (edgeslot-tool `audit::check_anchor`).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use serde_json::{json, Value};

use crate::alerts::{Alert, Delivery};
use crate::api::App;
use crate::store;

/// The rule id of the built-in alert for anchors that could not be sent
/// (faz-28/04): no rule record, the server opens and resolves it itself.
pub const BUILTIN_RULE: &str = "builtin-audit-anchor";
/// Its kind.
pub const FAILED_KIND: &str = "audit.anchor_failed";
/// What a delivery of an anchor is called in the queue and the log.
pub const WHAT: &str = "audit anchor";

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

#[derive(Default)]
pub struct Anchors {
    /// Webhook URLs the heads go to.
    pub targets: Mutex<Vec<String>>,
    /// The head right after the last anchor's own event: when the log
    /// still ends there, nothing happened and no anchor is taken.
    quiet: Mutex<String>,
    /// `--audit-anchor-every` (0: off).
    pub every: AtomicU64,
    /// The last anchor taken: time, count, head.
    last: Mutex<Option<(u64, u64, String)>>,
    /// Anchor deliveries given up after every attempt, since the start.
    pub failed: AtomicU64,
    /// Anchor deliveries that arrived, since the start.
    pub sent: AtomicU64,
}

impl Anchors {
    /// What `/info` and the panel show (faz-28/04); `full` (an admin)
    /// adds the head and the number of webhooks.
    pub fn view(&self, full: bool) -> Value {
        let last = lock(&self.last).clone();
        let mut v = json!({
            "every": self.every.load(Ordering::Relaxed),
            "last_time": last.as_ref().map(|l| l.0),
            "failed": self.failed.load(Ordering::Relaxed),
        });
        if full {
            v["last_count"] = json!(last.as_ref().map(|l| l.1));
            v["last_head"] = json!(last.as_ref().map(|l| l.2.clone()));
            v["targets"] = json!(lock(&self.targets).len());
            v["sent"] = json!(self.sent.load(Ordering::Relaxed));
        }
        v
    }

    pub fn last_time(&self) -> u64 {
        lock(&self.last).as_ref().map_or(0, |l| l.0)
    }
}

impl App {
    /// Takes an anchor when the log changed since the last one: signs its
    /// head, queues it for the webhooks and records `audit.anchor`.
    /// `None` without a server key or with nothing new.
    pub fn anchor_tick(&self) -> Option<Value> {
        let key = self.key.as_ref()?;
        let (count, last) = self.store.event_head();
        if last.is_empty() || *lock(&self.anchors.quiet) == last {
            return None;
        }
        let time = self.now();
        let head = json!({"count": count, "last": last, "time": time,
                          "server_key": key.public_hex(),
                          "signature": key.sign_events(count, &last, time)});
        let targets = lock(&self.anchors.targets).clone();
        let body = json!({
            "text": format!("[edgeslot] audit anchor: {count} events, head {}", &last[..12]),
            "anchor": head,
        });
        {
            let mut q = self.alerts.queue.lock().unwrap_or_else(|p| p.into_inner());
            for t in &targets {
                q.push_back(Delivery {
                    target: t.clone(),
                    body: body.clone(),
                    what: format!("{WHAT} ({count} events)"),
                    attempt: 0,
                    due: time,
                });
            }
        }
        let after = self.store.update(|tx| {
            tx.event(
                "audit.anchor",
                "",
                "",
                format!(
                    "{count} events, head {}; to {} webhook(s)",
                    &last[..12],
                    targets.len()
                ),
            );
            tx.data.last_event.clone()
        });
        *lock(&self.anchors.quiet) = after;
        *lock(&self.anchors.last) = Some((time, count, last.clone()));
        Some(json!({ "anchor": head }))
    }

    /// An anchor's delivery ended (the alert queue calls it): a give-up
    /// opens the built-in alert, a later arrival resolves it.
    pub fn anchor_delivered(&self, ok: bool, host: &str, err: &str) {
        let now = self.now();
        if ok {
            self.anchors.sent.fetch_add(1, Ordering::Relaxed);
        } else {
            self.anchors.failed.fetch_add(1, Ordering::Relaxed);
        }
        self.store.update(|tx| {
            let open = tx
                .data
                .alerts
                .values()
                .find(|a| a.rule == BUILTIN_RULE && a.closed == 0)
                .cloned();
            match (open, ok) {
                (Some(mut a), true) => {
                    a.closed = now;
                    tx.event(
                        "alert.resolved",
                        "",
                        "",
                        format!("audit anchors reach {host} again"),
                    );
                    let _ = tx.put(a);
                }
                (Some(mut a), false) => {
                    a.message = format!("an audit anchor could not be sent to {host}: {err}");
                    let _ = tx.put(a);
                }
                (None, false) => {
                    let a = Alert {
                        id: format!("a{}", store::hex(&store::random(5))),
                        rule: BUILTIN_RULE.into(),
                        kind: FAILED_KIND.into(),
                        key: "audit".into(),
                        device: String::new(),
                        subject: "Audit anchors".into(),
                        message: format!("an audit anchor could not be sent to {host}: {err}"),
                        opened: now,
                        closed: 0,
                        clear_since: 0,
                        acked_by: String::new(),
                    };
                    tx.event(
                        "alert.open",
                        "",
                        "",
                        format!("Audit anchors: {}", a.message),
                    );
                    let _ = tx.put(a);
                }
                (None, true) => {}
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;
    use edgeslot_tool::audit;

    #[test]
    fn an_anchor_sent_earlier_catches_a_log_rewritten_and_signed_again() {
        let dir = std::env::temp_dir().join(format!("es-fleet-anchor-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut app = App::new(Store::open(&dir).unwrap());
        let key = edgeslotd::sign::Signer::from_seed([3; 32]);
        app.key = Some(edgeslotd::sign::Signer::from_seed([3; 32]));
        *lock(&app.anchors.targets) = vec!["https://anchors.example.com/in".into()];
        let (n0, _) = app.store.event_head();
        for i in 0..5 {
            app.store
                .update(|tx| tx.event("device.offline", "d1", "", format!("gone {i}")));
        }
        let a = app.anchor_tick().unwrap();
        assert_eq!(a["anchor"]["count"], n0 + 5);
        // Queued for the webhook; nothing new, no second anchor.
        assert_eq!(app.alerts.queue.lock().unwrap().len(), 1);
        assert!(app.anchor_tick().is_none());
        app.store
            .update(|tx| tx.event("device.offline", "d2", "", "gone 5".to_string()));
        let a2 = app.anchor_tick().unwrap();
        assert_eq!(a2["anchor"]["count"], n0 + 7, "its anchor event + 1");

        let export = |app: &App| {
            let (mut b, count, last) = app.store.event_log();
            let k = app.key.as_ref().unwrap();
            let end = json!({"export": {"count": count, "last": last, "time": 9,
                "server_key": k.public_hex(), "signature": k.sign_events(count, &last, 9)}});
            b.extend_from_slice(format!("{end}\n").as_bytes());
            String::from_utf8(b).unwrap()
        };
        let good = export(&app);
        let at = a.to_string();
        assert!(audit::verify(&good, Some(&key.public_hex())).is_ok());
        assert_eq!(
            audit::check_anchor(&good, &at, None),
            Ok(audit::Anchored::Found(n0 + 5))
        );

        // Rewrite line 2 on disk and chain the rest again: the log checks
        // out with the server key, the anchor does not.
        let f = dir.join("events.jsonl");
        let text = std::fs::read_to_string(&f).unwrap();
        let mut prev = "0".repeat(64);
        let mut out = String::new();
        for (i, l) in text.lines().enumerate() {
            let mut v: Value = serde_json::from_str(l).unwrap();
            if i as u64 == n0 + 1 {
                v["message"] = json!("nothing happened");
            }
            v["prev"] = json!(prev);
            let l = v.to_string();
            prev = audit::line_hash(&l);
            out.push_str(&l);
            out.push('\n');
        }
        std::fs::write(&f, out).unwrap();
        drop(app);
        let mut app = App::new(Store::open(&dir).unwrap());
        app.key = Some(edgeslotd::sign::Signer::from_seed([3; 32]));
        let forged = export(&app);
        assert!(audit::verify(&forged, Some(&key.public_hex())).is_ok());
        let e = audit::check_anchor(&forged, &at, Some(&key.public_hex())).unwrap_err();
        assert!(e.contains("missing"), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
