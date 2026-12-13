//! Label variables in configuration files (faz-31/02): `${label:KEY}` in
//! a set's content is replaced, per device, by the value of the device's
//! label KEY; `$${label:` writes a literal `${label:`. Any other `${` is
//! left as it is, so files that use `${...}` for something else keep
//! working.
//!
//! The text a device gets is signed for that device. Its revision is the
//! set's revision plus the device's own count of refills
//! ([`Fill::bump`]): when a label the file uses changes, the count goes
//! up, so the agent sees a higher revision and takes the new text without
//! a new revision of the set (and without any change to the agent).

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

/// What a device was last given for one templated set.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Fill {
    /// The set's revision it was filled for.
    pub rev: u64,
    /// The label values used, `KEY=value` lines.
    pub vals: String,
    /// Refills of the same set revision so far (the device's revision is
    /// `rev + bump`); never goes down.
    pub bump: u64,
}

#[derive(Debug, Clone, PartialEq)]
enum Part {
    Text(String),
    Label(String),
}

/// A set's content, split at its label variables.
#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    parts: Vec<Part>,
    /// The label keys used, sorted, once each.
    pub keys: Vec<String>,
}

const OPEN: &str = "${label:";

impl Template {
    /// Splits content; an error names the line of a variable that is not
    /// `${label:KEY}` with a valid label key.
    pub fn parse(content: &str) -> Result<Template, String> {
        let mut parts = Vec::new();
        let mut text = String::new();
        let mut keys = Vec::new();
        let mut rest = content;
        while let Some(i) = rest.find(OPEN) {
            let escaped = i > 0 && rest.as_bytes()[i - 1] == b'$';
            if escaped {
                text.push_str(&rest[..i - 1]);
                text.push_str(OPEN);
                rest = &rest[i + OPEN.len()..];
                continue;
            }
            text.push_str(&rest[..i]);
            let after = &rest[i + OPEN.len()..];
            let line = content.len() - rest.len() + i;
            let line = content[..line].matches('\n').count() + 1;
            let Some(end) = after.find('}') else {
                return Err(format!("line {line}: ${{label: without a closing }}"));
            };
            let key = &after[..end];
            if !crate::devices::valid_label(key) {
                return Err(format!(
                    "line {line}: ${{label:{}}}: a label key is 1-63 of a-z A-Z 0-9 . _ - /",
                    key.chars().take(40).collect::<String>()
                ));
            }
            if !text.is_empty() {
                parts.push(Part::Text(std::mem::take(&mut text)));
            }
            parts.push(Part::Label(key.to_string()));
            keys.push(key.to_string());
            rest = &after[end + 1..];
        }
        text.push_str(rest);
        if !text.is_empty() {
            parts.push(Part::Text(text));
        }
        keys.sort();
        keys.dedup();
        Ok(Template { parts, keys })
    }

    /// No variable and no escape: every device gets the content as it is.
    pub fn plain(&self, content: &str) -> bool {
        self.keys.is_empty() && !content.contains(OPEN)
    }

    /// The label values the file uses (`KEY=value` lines), or the first
    /// key the device has no label for.
    pub fn values(&self, labels: &BTreeMap<String, String>) -> Result<String, String> {
        values(&self.keys, labels)
    }

    /// The text for a device, or the first key it has no label for.
    pub fn fill(&self, labels: &BTreeMap<String, String>) -> Result<String, String> {
        let mut out = String::new();
        for p in &self.parts {
            match p {
                Part::Text(t) => out.push_str(t),
                Part::Label(k) => out.push_str(labels.get(k).ok_or_else(|| k.clone())?),
            }
        }
        Ok(out)
    }
}

/// `KEY=value` lines of `keys`, or the first key `labels` lacks.
pub fn values(keys: &[String], labels: &BTreeMap<String, String>) -> Result<String, String> {
    let mut out = String::new();
    for k in keys {
        let v = labels.get(k).ok_or_else(|| k.clone())?;
        out.push_str(k);
        out.push('=');
        out.push_str(v);
        out.push('\n');
    }
    Ok(out)
}

/// A device's signed text: (set, device revision, label values) →
/// (sha256, signature).
type Signed = HashMap<(String, u64, String), (String, String)>;

/// Parsed templates and per-device signatures, kept in memory: a
/// heartbeat of a device whose labels did not change signs nothing.
#[derive(Default)]
pub struct Cache {
    templates: Mutex<HashMap<String, Arc<Template>>>,
    sigs: Mutex<Signed>,
}

/// Entries kept before a cache starts over.
const CACHE_MAX: usize = 50_000;

impl Cache {
    /// The template of a revision (by its content's sha256). Content
    /// that does not parse (saved before faz-31/02) counts as plain.
    pub fn template(&self, sha256: &str, content: &str) -> Arc<Template> {
        let mut m = self.templates.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(t) = m.get(sha256) {
            return t.clone();
        }
        if m.len() >= CACHE_MAX {
            m.clear();
        }
        let t = Arc::new(Template::parse(content).unwrap_or(Template {
            parts: vec![Part::Text(content.to_string())],
            keys: Vec::new(),
        }));
        m.insert(sha256.to_string(), t.clone());
        t
    }

    /// The digest and signature of a device's text, signing it on a miss.
    pub fn signed(
        &self,
        key: (String, u64, String),
        make: impl FnOnce() -> (String, String),
    ) -> (String, String) {
        if let Some(v) = self
            .sigs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&key)
        {
            return v.clone();
        }
        let v = make();
        let mut m = self.sigs.lock().unwrap_or_else(|e| e.into_inner());
        if m.len() >= CACHE_MAX {
            m.clear();
        }
        m.insert(key, v.clone());
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(v: &[(&str, &str)]) -> BTreeMap<String, String> {
        v.iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn variables_are_filled_escaped_and_checked() {
        let t = Template::parse("unit = ${label:unit}\nline = \"${label:line}-${label:unit}\"\n")
            .unwrap();
        assert_eq!(t.keys, ["line", "unit"]);
        let l = labels(&[("unit", "7"), ("line", "a")]);
        assert_eq!(t.fill(&l).unwrap(), "unit = 7\nline = \"a-7\"\n");
        assert_eq!(t.values(&l).unwrap(), "line=a\nunit=7\n");
        assert_eq!(t.fill(&labels(&[("unit", "7")])), Err("line".into()));
        // The escape, other ${...} and a lone $ stay text.
        let raw = "a = \"$${label:site}\"\nb = ${HOME} $ ${label:site}";
        let t = Template::parse(raw).unwrap();
        assert_eq!(
            t.fill(&labels(&[("site", "izmir")])).unwrap(),
            "a = \"${label:site}\"\nb = ${HOME} $ izmir"
        );
        assert!(!t.plain(raw));
        let t = Template::parse("x = ${HOME}").unwrap();
        assert!(t.plain("x = ${HOME}"));
        assert_eq!(t.fill(&BTreeMap::new()).unwrap(), "x = ${HOME}");
        let t = Template::parse("$${label:x}").unwrap();
        assert!(t.keys.is_empty() && !t.plain("$${label:x}"));
        assert_eq!(t.fill(&BTreeMap::new()).unwrap(), "${label:x}");
        for (bad, line) in [
            ("a\nb ${label:site", 2),
            ("${label:}", 1),
            ("a\n\nx = ${label:bad key}", 3),
            ("${label:a{b}", 1),
        ] {
            let e = Template::parse(bad).unwrap_err();
            assert!(e.starts_with(&format!("line {line}:")), "{bad}: {e}");
        }
    }
}
