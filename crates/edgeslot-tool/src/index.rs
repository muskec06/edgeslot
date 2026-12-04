//! Repository index: a small signed text file.
//!
//! ```text
//! edgeslot-index 1
//! serial 7
//! meter 1.2.0 stable aarch64,armv7,x86_64 48128 <sha256 hex> pkgs/meter-1.2.0.slot
//! ```
//!
//! One entry per line: name, version, channel, architectures, size in
//! bytes, SHA-256 of the file, path relative to the repository. `serial`
//! grows with every change, so a client that has seen serial 7 refuses an
//! older index (a replayed old index would hide newer versions). The
//! signature (`index.sig`) covers the exact text.

use std::cmp::Ordering;

pub const HEADER: &str = "edgeslot-index 1";
pub const INDEX: &str = "index";
pub const SIGNATURE: &str = "index.sig";
pub const DEFAULT_CHANNEL: &str = "stable";
const ARCHES: [&str; 5] = ["aarch64", "armv7", "x86_64", "i686", "any"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub version: String,
    pub channel: String,
    pub arches: Vec<String>,
    pub size: u64,
    pub sha256: String,
    pub path: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Index {
    pub serial: u64,
    pub entries: Vec<Entry>,
}

fn word_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.+".contains(&b))
}

/// A path inside the repository: relative, no `..`, plain characters.
fn path_ok(p: &str) -> bool {
    !p.is_empty()
        && !p.starts_with('/')
        && p.split('/')
            .all(|c| !c.is_empty() && c != "." && c != ".." && word_ok(c))
}

impl Entry {
    fn check(&self) -> Result<(), String> {
        let name_ok = self.name.len() <= 64
            && self.name.starts_with(|c: char| c.is_ascii_lowercase())
            && self
                .name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !name_ok {
            return Err(format!("bad name {:?}", self.name));
        }
        if !word_ok(&self.version) {
            return Err(format!("{}: bad version {:?}", self.name, self.version));
        }
        let channel_ok = word_ok(&self.channel) && !self.channel.contains(['.', '+']);
        if !channel_ok {
            return Err(format!("{}: bad channel {:?}", self.name, self.channel));
        }
        if self.arches.is_empty() || !self.arches.iter().all(|a| ARCHES.contains(&a.as_str())) {
            return Err(format!(
                "{}: bad architectures {:?}",
                self.name, self.arches
            ));
        }
        let sha_ok = self.sha256.len() == 64
            && self
                .sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        if !sha_ok {
            return Err(format!("{}: bad sha256", self.name));
        }
        if !path_ok(&self.path) {
            return Err(format!("{}: bad path {:?}", self.name, self.path));
        }
        Ok(())
    }
}

impl Index {
    pub fn parse(text: &str) -> Result<Index, String> {
        let mut lines = text.lines();
        if lines.next() != Some(HEADER) {
            return Err(format!(
                "not an edgeslot index (first line must be {HEADER:?})"
            ));
        }
        let serial = lines
            .next()
            .and_then(|l| l.strip_prefix("serial "))
            .and_then(|n| n.parse().ok())
            .ok_or("index: second line must be `serial <number>`")?;
        let mut entries = Vec::new();
        for (i, l) in lines.enumerate() {
            let f: Vec<&str> = l.split(' ').collect();
            let [name, version, channel, arches, size, sha256, path] = f[..] else {
                return Err(format!("index line {}: expected 7 fields", i + 3));
            };
            let e = Entry {
                name: name.into(),
                version: version.into(),
                channel: channel.into(),
                arches: arches.split(',').map(String::from).collect(),
                size: size
                    .parse()
                    .map_err(|_| format!("index line {}: bad size", i + 3))?,
                sha256: sha256.into(),
                path: path.into(),
            };
            e.check()
                .map_err(|m| format!("index line {}: {m}", i + 3))?;
            if entries
                .iter()
                .any(|x: &Entry| x.name == e.name && x.version == e.version)
            {
                return Err(format!("index: {} {} listed twice", e.name, e.version));
            }
            entries.push(e);
        }
        Ok(Index { serial, entries })
    }

    /// The canonical text (entries sorted by name, then version).
    pub fn render(&self) -> String {
        let mut entries = self.entries.clone();
        entries.sort_by(|a, b| {
            a.name
                .cmp(&b.name)
                .then_with(|| version_cmp(&a.version, &b.version))
        });
        let mut s = format!("{HEADER}\nserial {}\n", self.serial);
        for e in &entries {
            s += &format!(
                "{} {} {} {} {} {} {}\n",
                e.name,
                e.version,
                e.channel,
                e.arches.join(","),
                e.size,
                e.sha256,
                e.path
            );
        }
        s
    }

    /// The newest entry of `name` that this machine can run, in `channel`
    /// (an entry in `canary` is not offered to `stable`; `stable` entries
    /// are offered to every channel), or exactly `version` if given.
    pub fn resolve(
        &self,
        name: &str,
        version: Option<&str>,
        channel: &str,
        runnable: &[&str],
    ) -> Result<&Entry, String> {
        let of_name: Vec<&Entry> = self.entries.iter().filter(|e| e.name == name).collect();
        if of_name.is_empty() {
            return Err(format!("{name}: not in the repository"));
        }
        let fits = |e: &&Entry| {
            (e.channel == channel || e.channel == DEFAULT_CHANNEL)
                && e.arches.iter().any(|a| runnable.contains(&a.as_str()))
        };
        if let Some(v) = version {
            let e = of_name
                .iter()
                .find(|e| e.version == v)
                .ok_or(format!("{name} {v}: not in the repository"))?;
            return if e.arches.iter().any(|a| runnable.contains(&a.as_str())) {
                Ok(e)
            } else {
                Err(format!(
                    "{name} {v}: no binary for this machine ({})",
                    e.arches.join(",")
                ))
            };
        }
        of_name
            .iter()
            .copied()
            .filter(fits)
            .max_by(|a, b| version_cmp(&a.version, &b.version))
            .ok_or(format!(
                "{name}: no version for channel {channel} and this machine ({})",
                runnable.join(",")
            ))
    }
}

/// Orders versions by their `.`/`-`/`+` separated parts: numbers
/// numerically, other parts as text, a number before text; when one is a
/// prefix of the other, the longer one is newer (`1.0-r2` > `1.0`).
pub fn version_cmp(a: &str, b: &str) -> Ordering {
    let parts = |s: &str| -> Vec<String> {
        s.split(['.', '-', '+'])
            .map(String::from)
            .collect::<Vec<_>>()
    };
    let (pa, pb) = (parts(a), parts(b));
    for (x, y) in pa.iter().zip(&pb) {
        let o = match (x.parse::<u64>(), y.parse::<u64>()) {
            (Ok(m), Ok(n)) => m.cmp(&n),
            (Ok(_), Err(_)) => Ordering::Less,
            (Err(_), Ok(_)) => Ordering::Greater,
            _ => x.cmp(y),
        };
        if o != Ordering::Equal {
            return o;
        }
    }
    pa.len().cmp(&pb.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, version: &str, channel: &str, arches: &str) -> Entry {
        Entry {
            name: name.into(),
            version: version.into(),
            channel: channel.into(),
            arches: arches.split(',').map(String::from).collect(),
            size: 10,
            sha256: "ab".repeat(32),
            path: format!("pkgs/{name}-{version}.slot"),
        }
    }

    #[test]
    fn versions_order_numerically() {
        assert_eq!(version_cmp("1.10.0", "1.9.3"), Ordering::Greater);
        assert_eq!(version_cmp("1.0.0", "1.0.0"), Ordering::Equal);
        assert_eq!(version_cmp("1.0.0-g2", "1.0.0"), Ordering::Greater);
        assert_eq!(version_cmp("2", "10"), Ordering::Less);
    }

    #[test]
    fn render_parse_round_trip() {
        let idx = Index {
            serial: 3,
            entries: vec![
                entry("uplink", "1.0.0", "stable", "x86_64"),
                entry("meter", "2", "canary", "armv7,x86_64"),
            ],
        };
        let text = idx.render();
        assert!(text.starts_with("edgeslot-index 1\nserial 3\nmeter 2 canary"));
        let back = Index::parse(&text).unwrap();
        assert_eq!(back.serial, 3);
        assert_eq!(back.render(), text);
    }

    #[test]
    fn bad_indexes_are_refused() {
        let ok = format!(
            "{HEADER}\nserial 1\nmeter 1 stable x86_64 10 {} pkgs/m.slot\n",
            "ab".repeat(32)
        );
        assert!(Index::parse(&ok).is_ok());
        for bad in [
            ok.replace("pkgs/m.slot", "../m.slot"),
            ok.replace("pkgs/m.slot", "/etc/passwd"),
            ok.replace("x86_64", "sparc"),
            ok.replace("serial 1", "serial x"),
            ok.replace("meter 1", "Meter 1"),
            ok.replace(&"ab".repeat(32), "zz"),
            format!("{ok}{}", ok.lines().nth(2).unwrap()),
            ok.replace(HEADER, "edgeslot-index 2"),
        ] {
            assert!(Index::parse(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn resolve_picks_newest_runnable_in_channel() {
        let idx = Index {
            serial: 1,
            entries: vec![
                entry("meter", "1.0.0", "stable", "x86_64,armv7"),
                entry("meter", "1.1.0", "stable", "armv7"),
                entry("meter", "1.2.0", "canary", "x86_64"),
            ],
        };
        let x86 = ["x86_64", "i686", "any"];
        assert_eq!(
            idx.resolve("meter", None, "stable", &x86).unwrap().version,
            "1.0.0"
        );
        assert_eq!(
            idx.resolve("meter", None, "canary", &x86).unwrap().version,
            "1.2.0"
        );
        assert_eq!(
            idx.resolve("meter", None, "stable", &["armv7", "any"])
                .unwrap()
                .version,
            "1.1.0"
        );
        assert!(idx.resolve("meter", Some("1.1.0"), "stable", &x86).is_err());
        assert!(idx.resolve("nope", None, "stable", &x86).is_err());
    }
}
