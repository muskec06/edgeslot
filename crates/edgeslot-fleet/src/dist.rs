//! Device installation from the fleet server itself (docs/FLEET.md,
//! "Installing a device"): `GET /install.sh` is scripts/install.sh, and
//! with `serve --dist DIR` the release files (scripts/release.sh output)
//! are served under `/dist/`, with `/dist/fleet.env` telling the installer
//! the package repository, its channel and the keys to trust. Public, like
//! any download: the files are checked against SHA256SUMS and the runtime
//! slot against the release signature on the device.

use std::path::{Path, PathBuf};

use crate::api::App;
use crate::http::Response;

pub const INSTALL_SH: &str = include_str!("../../../scripts/install.sh");

/// Where `/dist/` comes from.
#[derive(Debug, Clone, Default)]
pub struct Dist {
    pub dir: PathBuf,
    /// The repository devices pull from, as they reach it.
    pub repo: Option<String>,
    pub channel: String,
    /// Public keys (`*.pub`) devices should trust for the repository.
    pub trust: Option<PathBuf>,
}

fn safe_file(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.+".contains(&b))
}

/// A value for `fleet.env`: one line, no shell or line tricks.
fn env_value(v: &str) -> Option<&str> {
    (!v.is_empty()
        && v.len() <= 1024
        && v.bytes()
            .all(|b| b.is_ascii_graphic() && !b"'\"`$\\;&|<>".contains(&b)))
    .then_some(v)
}

fn keys(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.ends_with(".pub") && safe_file(n))
        .collect();
    v.sort();
    v
}

impl Dist {
    /// `fleet.env`: `repo=`, `channel=` and one `key=` line per key.
    pub fn env(&self) -> String {
        let mut s = String::from("# edgeslot fleet: what install.sh --fleet needs\n");
        if let Some(r) = self.repo.as_deref().and_then(env_value) {
            s.push_str(&format!("repo={r}\n"));
        }
        if let Some(c) = env_value(&self.channel) {
            s.push_str(&format!("channel={c}\n"));
        }
        for k in self.trust.as_deref().map(keys).unwrap_or_default() {
            s.push_str(&format!("key={k}\n"));
        }
        s
    }

    pub fn file(&self, path: &[&str]) -> Response {
        let (dir, name) = match path {
            ["fleet.env"] => return Response::new(200, "text/plain; charset=utf-8", self.env()),
            ["keys", name] => match &self.trust {
                Some(t) if name.ends_with(".pub") => (t.as_path(), *name),
                _ => return Response::error(404, "not_found", "no such file"),
            },
            [name] => (self.dir.as_path(), *name),
            _ => return Response::error(404, "not_found", "no such file"),
        };
        if !safe_file(name) {
            return Response::error(404, "not_found", "no such file");
        }
        match std::fs::read(dir.join(name)) {
            Ok(b) => Response::new(200, "application/octet-stream", b)
                .with_header("Cache-Control", "no-cache"),
            Err(_) => Response::error(404, "not_found", "no such file"),
        }
    }
}

impl App {
    pub(crate) fn install_sh(&self) -> Response {
        Response::new(200, "text/x-shellscript; charset=utf-8", INSTALL_SH)
            .with_header("Cache-Control", "no-cache")
    }

    pub(crate) fn dist_file(&self, path: &[&str]) -> Response {
        match &self.dist {
            Some(d) => d.file(path),
            None => Response::error(404, "no_dist", "the server was started without --dist"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dist_serves_release_files_keys_and_a_safe_env() {
        let d = std::env::temp_dir().join(format!("es-dist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("rel")).unwrap();
        std::fs::create_dir_all(d.join("trust")).unwrap();
        std::fs::write(d.join("rel/SHA256SUMS"), "x\n").unwrap();
        std::fs::write(d.join("trust/repo.pub"), "key\n").unwrap();
        std::fs::write(d.join("secret"), "no\n").unwrap();
        let dist = Dist {
            dir: d.join("rel"),
            repo: Some("https://repo.example/edge/".into()),
            channel: "stable".into(),
            trust: Some(d.join("trust")),
        };
        assert_eq!(
            dist.env(),
            "# edgeslot fleet: what install.sh --fleet needs\nrepo=https://repo.example/edge/\nchannel=stable\nkey=repo.pub\n"
        );
        assert_eq!(dist.file(&["SHA256SUMS"]).body, b"x\n");
        assert_eq!(dist.file(&["keys", "repo.pub"]).body, b"key\n");
        assert_eq!(dist.file(&["..", "secret"]).status, 404);
        assert_eq!(dist.file(&[".."]).status, 404);
        assert_eq!(dist.file(&["keys", "SHA256SUMS"]).status, 404);
        let evil = Dist {
            repo: Some("http://x/$(reboot)".into()),
            ..dist.clone()
        };
        assert!(!evil.env().contains("repo="));
        assert!(INSTALL_SH.starts_with("#!/bin/sh"));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
