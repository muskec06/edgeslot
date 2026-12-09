//! The fleet panel's preview (`$EDGESLOT_PREVIEW`, set by the runtime when
//! the manifest has `[fleet] preview = [...]`): the latest good value of
//! each point as one JSON object, rewritten atomically every few seconds.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How often the file is rewritten (a board's flash: not every poll).
pub const EVERY: Duration = Duration::from_secs(10);

/// `{"name": value, ...}`; points without a good value yet are left out.
pub fn render(names: &[String], values: &[f64]) -> String {
    let mut out = String::from("{");
    for (n, v) in names.iter().zip(values) {
        if !v.is_finite() {
            continue;
        }
        if out.len() > 1 {
            out.push(',');
        }
        out.push('"');
        for c in n.chars() {
            match c {
                '"' | '\\' => {
                    out.push('\\');
                    out.push(c);
                }
                c if (c as u32) < 0x20 => {}
                c => out.push(c),
            }
        }
        // Six significant digits are plenty for a panel.
        out.push_str(&format!("\":{}", (v * 1e6).round() / 1e6));
    }
    out.push('}');
    out
}

/// Writes the preview file now and then.
pub struct Preview {
    path: PathBuf,
    names: Vec<String>,
    last: Vec<f64>,
    written: Option<Instant>,
}

impl Preview {
    /// From the environment; `None` when the manifest asked for none.
    pub fn from_env(names: Vec<String>) -> Option<Self> {
        let path = PathBuf::from(std::env::var_os(edgeslot_sdk::PREVIEW_ENV)?);
        Some(Self::new(path, names))
    }

    pub fn new(path: PathBuf, names: Vec<String>) -> Self {
        let last = vec![f64::NAN; names.len()];
        Self {
            path,
            names,
            last,
            written: None,
        }
    }

    /// Point `i` read `v` (NaN: no good value this time, the last stays).
    pub fn set(&mut self, i: usize, v: f64) {
        if v.is_finite() {
            if let Some(x) = self.last.get_mut(i) {
                *x = v;
            }
        }
    }

    /// Writes the file when [`EVERY`] has passed since the last write.
    pub fn flush(&mut self, now: Instant) -> std::io::Result<()> {
        if self.written.is_some_and(|t| now.duration_since(t) < EVERY) {
            return Ok(());
        }
        self.written = Some(now);
        write_atomic(&self.path, render(&self.names, &self.last).as_bytes())
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_good_values_only() {
        let names = vec!["voltage".to_string(), "power".into(), "a\"b".into()];
        assert_eq!(
            render(&names, &[230.1, f64::NAN, 1.0 / 3.0]),
            r#"{"voltage":230.1,"a\"b":0.333333}"#
        );
    }

    #[test]
    fn keeps_the_last_good_value_and_writes_now_and_then() {
        let dir = std::env::temp_dir().join(format!("mr-preview-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.json");
        let mut p = Preview::new(path.clone(), vec!["v".into(), "w".into()]);
        let t = Instant::now();
        p.set(0, 1.5);
        p.flush(t).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), r#"{"v":1.5}"#);
        p.set(0, f64::NAN);
        p.set(1, 2.0);
        p.flush(t + Duration::from_secs(1)).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), r#"{"v":1.5}"#);
        p.flush(t + EVERY).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            r#"{"v":1.5,"w":2}"#
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
