//! The agent's repeated errors. A device out of reach of its server for
//! days fails several requests every round; each one on its own line would
//! fill the journal of a small disk. An error is said when it is new and
//! then once an hour with how often it came, and so is its end.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// How long a repeated error stays unsaid.
const EVERY: Duration = Duration::from_secs(3600);
/// Different texts kept for one source; more are said as they come.
const TEXTS: usize = 32;

#[derive(Default)]
pub struct Quiet {
    sources: BTreeMap<&'static str, Source>,
}

struct Source {
    since: Instant,
    /// Rounds that failed.
    failed: u64,
    /// Each text: when it was said, and how often it came since.
    said: BTreeMap<String, (Instant, u64)>,
}

impl Quiet {
    /// What to say about a round of `source` that ended with `errors`
    /// (none: it worked).
    pub fn round(&mut self, source: &'static str, errors: &[String], now: Instant) -> Vec<String> {
        if errors.is_empty() {
            return match self.sources.remove(source) {
                Some(s) if s.failed > 1 => vec![format!(
                    "{source}: works again after {} failed tries in {} s",
                    s.failed,
                    now.saturating_duration_since(s.since).as_secs()
                )],
                _ => vec![],
            };
        }
        let s = self.sources.entry(source).or_insert(Source {
            since: now,
            failed: 0,
            said: BTreeMap::new(),
        });
        s.failed += 1;
        let mut out = Vec::new();
        for e in errors {
            match s.said.get_mut(e) {
                Some((at, times)) => {
                    *times += 1;
                    if now.saturating_duration_since(*at) >= EVERY {
                        out.push(format!("{e} ({times} times since the last line)"));
                        (*at, *times) = (now, 0);
                    }
                }
                None => {
                    out.push(e.clone());
                    if s.said.len() < TEXTS {
                        s.said.insert(e.clone(), (now, 0));
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repeated_error_is_said_once_an_hour_and_so_is_its_end() {
        let (mut q, t0) = (Quiet::default(), Instant::now());
        let at = |s: u64| t0 + Duration::from_secs(s);
        let (a, b) = (
            ["fleet: refused".to_string()],
            ["index: refused".to_string()],
        );
        let both = [a[0].clone(), b[0].clone()];
        assert!(q.round("fleet", &[], at(0)).is_empty());
        assert_eq!(q.round("fleet", &a, at(0)), a);
        assert!(q.round("fleet", &a, at(30)).is_empty());
        // Another source, another text: said.
        assert_eq!(q.round("round", &b, at(30)), b);
        assert_eq!(q.round("fleet", &b, at(60)), b);
        assert!(q.round("fleet", &both, at(90)).is_empty());
        // Three days, a round every 30 s.
        let lines: usize = (4..8640)
            .map(|i| q.round("fleet", &a, at(i * 30)).len())
            .sum();
        assert!((71..=72).contains(&lines), "{lines}");
        let end = q.round("fleet", &[], at(259_200));
        assert_eq!(
            end,
            ["fleet: works again after 8640 failed tries in 259200 s"]
        );
        // From the start; one failure alone has no end to tell.
        assert_eq!(q.round("fleet", &a, at(259_230)), a);
        assert!(q.round("fleet", &[], at(259_260)).is_empty());
    }
}
