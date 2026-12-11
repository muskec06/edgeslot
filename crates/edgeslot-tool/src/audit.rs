//! Checks a fleet server's event log export (faz-26/04).
//!
//! Every event line carries `prev`, the SHA-256 (hex) of the line before
//! it, as the server wrote it; the export ends with a line
//! `{"export": {"count", "last", "time", "server_key", "signature"}}`
//! signed by the server key. A changed, removed or inserted line breaks the
//! chain; a cut end no longer matches the signed count and last digest.
//! Lines from before the chain existed (no `prev`) may only come first;
//! the oldest kept line starts the chain (older files are rotated out).

use serde_json::Value;

/// The SHA-256 (hex) of one event line, without its newline.
pub fn line_hash(line: &str) -> String {
    edgeslotd::sha256::hex(&edgeslotd::sha256::digest(line.as_bytes()))
}

/// What a valid export holds.
#[derive(Debug, PartialEq)]
pub struct Report {
    /// Event lines.
    pub events: u64,
    /// Lines from before the chain (no `prev`), all at the start.
    pub unchained: u64,
    /// The SHA-256 of the last line.
    pub last: String,
    /// The export's time, as signed.
    pub time: u64,
    /// The key that signed it (hex).
    pub server_key: String,
}

/// Checks an export's text; with `key`, the signature must be by that
/// server key (hex), otherwise by the key the export names.
pub fn verify(text: &str, key: Option<&str>) -> Result<Report, String> {
    let mut events = 0u64;
    let mut unchained = 0u64;
    let mut last = String::new();
    let mut head: Option<Value> = None;
    for (i, line) in text.lines().enumerate() {
        let n = i + 1;
        if line.is_empty() {
            continue;
        }
        if head.is_some() {
            return Err(format!("line {n}: after the signed end"));
        }
        let v: Value = serde_json::from_str(line).map_err(|_| format!("line {n}: not JSON"))?;
        if v.get("export").is_some() {
            head = Some(v["export"].clone());
            continue;
        }
        if !v["time"].is_u64() || !v["kind"].is_string() {
            return Err(format!("line {n}: not an event"));
        }
        match v["prev"].as_str() {
            None | Some("") if events == unchained => unchained += 1,
            None | Some("") => {
                return Err(format!("line {n}: not chained, after chained lines"));
            }
            // The first line kept: the chain starts here.
            Some(_) if events == 0 => {}
            Some(p) if p == last => {}
            Some(_) => {
                return Err(format!(
                "line {n}: the chain breaks (the line before it was changed, removed or inserted)"
            ))
            }
        }
        last = line_hash(line);
        events += 1;
    }
    let h = head.ok_or("no signed end: the export may be cut short")?;
    let count = h["count"].as_u64().ok_or("signed end: no count")?;
    let time = h["time"].as_u64().ok_or("signed end: no time")?;
    let signed_last = h["last"].as_str().unwrap_or("");
    let sig = h["signature"].as_str().unwrap_or("");
    let named = h["server_key"].as_str().unwrap_or("");
    let pk = key.unwrap_or(named).to_ascii_lowercase();
    if !edgeslotd::sign::verify_events(&pk, sig, count, signed_last, time) {
        return Err(if key.is_some_and(|k| !k.eq_ignore_ascii_case(named)) {
            "signed end: not signed by the given server key".into()
        } else {
            "signed end: bad signature".into()
        });
    }
    if count != events || signed_last != last {
        return Err(format!(
            "signed end: {count} events ending in {signed_last}, the file has {events} ending in {last}"
        ));
    }
    Ok(Report {
        events,
        unchained,
        last,
        time,
        server_key: pk,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// An export of `n` chained events after `legacy` unchained ones.
    fn export(legacy: usize, n: usize, key: &edgeslotd::sign::Signer) -> Vec<String> {
        let mut lines = Vec::new();
        let mut prev = String::new();
        for i in 0..legacy + n {
            let mut v = json!({"time": 1000 + i, "kind": "x", "message": format!("event {i}")});
            if i >= legacy {
                v["prev"] = json!(prev);
            }
            let l = v.to_string();
            prev = line_hash(&l);
            lines.push(l);
        }
        lines.push(end(&lines, key));
        lines
    }

    fn end(events: &[String], key: &edgeslotd::sign::Signer) -> String {
        let last = events.last().map(|l| line_hash(l)).unwrap_or_default();
        let n = events.len() as u64;
        json!({"export": {"count": n, "last": last, "time": 5000,
                          "server_key": key.public_hex(),
                          "signature": key.sign_events(n, &last, 5000)}})
        .to_string()
    }

    #[test]
    fn a_changed_removed_or_cut_event_is_caught() {
        let key = edgeslotd::sign::Signer::from_seed([7; 32]);
        let other = edgeslotd::sign::Signer::from_seed([8; 32]);
        let good = export(2, 6, &key);
        let r = verify(&good.join("\n"), Some(&key.public_hex())).unwrap();
        assert_eq!((r.events, r.unchained, r.time), (8, 2, 5000));
        assert!(verify(&good.join("\n"), None).is_ok());

        let fails = |lines: Vec<String>, k: Option<&str>| verify(&lines.join("\n"), k).unwrap_err();
        // A changed message.
        let mut l = good.clone();
        l[4] = l[4].replace("event 4", "event four");
        assert!(fails(l, None).contains("line 6: the chain breaks"));
        // A removed line in the middle.
        let mut l = good.clone();
        l.remove(5);
        assert!(fails(l, None).contains("the chain breaks"));
        // The last event removed: the signed end no longer matches, and a
        // new end needs the server key.
        let mut l = good.clone();
        l.remove(7);
        assert!(fails(l.clone(), None).contains("signed end: 8 events"));
        let n = l.len() - 1;
        l[n] = end(&l[..n], &other);
        assert!(fails(l.clone(), Some(&key.public_hex()))
            .contains("not signed by the given server key"));
        // No signed end at all.
        let mut l = good.clone();
        l.pop();
        assert!(fails(l, None).contains("no signed end"));
        // An unchained line slipped in after chained ones.
        let mut l = good.clone();
        l.insert(
            5,
            json!({"time": 1, "kind": "x", "message": "forged"}).to_string(),
        );
        assert!(fails(l, None).contains("not chained"));
        // Anything after the end.
        let mut l = good;
        l.push(json!({"time": 1, "kind": "x", "message": "late"}).to_string());
        assert!(fails(l, None).contains("after the signed end"));
    }
}
