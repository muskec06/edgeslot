//! `slot.toml` manifests: what a plugin declares before it is ever started.
//!
//! Parsing rejects unknown fields; [`validate_set`] checks a whole set of
//! manifests for conflicts (two plugins claiming the same device, two
//! publishers of one topic) and reports subscribers without a publisher.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

/// File name of a plugin manifest.
pub const MANIFEST_FILE: &str = "slot.toml";
/// Largest record a topic may carry (bytes).
pub const MAX_RECORD_SIZE: u32 = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub name: String,
    pub version: String,
    /// Executable; a relative path is resolved against the manifest's folder.
    pub exec: String,
    #[serde(default)]
    pub args: Vec<String>,
    /// Environment variables for the plugin (D-074). PATH, HOME, TMPDIR and
    /// EDGESLOT_* are the runtime's and cannot be set here.
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    /// Folders created in the plugin's work folder (its `$HOME` and current
    /// folder) before each start, e.g. an image's volumes (faz-7/02).
    #[serde(default)]
    pub work_dirs: Vec<String>,
    /// Package files (relative to the plugin's folder, `${ARCH}` allowed)
    /// installed executable besides `exec`, e.g. a bundled loader a
    /// program names as its interpreter (faz-7/05).
    #[serde(default)]
    pub exec_files: Vec<String>,
    /// Refuse to start when the kernel cannot enforce the sandbox
    /// (Landlock, seccomp) instead of running with a warning.
    #[serde(default)]
    pub strict: bool,
    #[serde(default)]
    pub limits: Limits,
    #[serde(default)]
    pub needs: Needs,
    #[serde(default)]
    pub publish: Vec<Topic>,
    #[serde(default)]
    pub subscribe: Vec<Topic>,
    #[serde(default)]
    pub health: Health,
    /// A command run once before the first start (faz-7/05c).
    #[serde(default)]
    pub init: Option<Init>,
    /// `[[mount]]`: package files or work folders seen at absolute paths
    /// in the plugin's private mount namespace (faz-8/02). Needs a root
    /// runtime.
    #[serde(default)]
    pub mount: Vec<Mount>,
    /// `[[link]]`: symbolic links made in the plugin's folder at install
    /// (faz-9/02). Listed here, so they are covered by the signature; links
    /// inside the package's tar are not accepted.
    #[serde(default)]
    pub link: Vec<Link>,
    /// Plugins that must be ready before this one starts (faz-10/02). A
    /// restart after a crash does not wait, and a crash of one of them
    /// does not restart this one.
    #[serde(default)]
    pub after: Vec<String>,
    /// TCP port on 127.0.0.1 that is open once this plugin is ready, for
    /// plugins `after` it that do not speak the protocol (an imported
    /// server). Without it: ready on Hello when `health.ready_seconds` is
    /// set, else once started.
    #[serde(default)]
    pub ready_port: Option<u16>,
    /// Seconds to wait for the plugins in `after` before starting anyway,
    /// with a warning (faz-12/02); 0 waits for ever. Default
    /// [`AFTER_TIMEOUT_DEFAULT`].
    #[serde(default)]
    pub after_timeout: Option<u32>,
    /// `[fleet]`: what the fleet panel may show of this plugin.
    #[serde(default)]
    pub fleet: Fleet,
}

/// `[fleet] preview = ["voltage", "energy"]`: the keys of the plugin's
/// preview file (`$EDGESLOT_PREVIEW`) the fleet agent may send, at most
/// [`edgeslot_proto::PREVIEW_MAX`]. Values are only read, never written to
/// the field.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fleet {
    #[serde(default)]
    pub preview: Vec<String>,
}

pub use edgeslot_proto::{PREVIEW_FILE, PREVIEW_MAX};

/// Reads a plugin's preview file (the plugin writes it, so a link is not
/// followed and a FIFO does not block): at most `max` bytes, else an error;
/// with its modification time.
pub fn read_preview_file(
    path: &Path,
    max: u64,
) -> std::io::Result<(Vec<u8>, std::time::SystemTime)> {
    use rustix::fs::{Mode, OFlags};
    use std::io::Read;
    let fd = rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let f = std::fs::File::from(fd);
    let meta = f.metadata()?;
    if !meta.is_file() {
        return Err(std::io::Error::other("not a regular file"));
    }
    let mut buf = Vec::new();
    f.take(max + 1).read_to_end(&mut buf)?;
    if buf.len() as u64 > max {
        return Err(std::io::Error::other("too large"));
    }
    Ok((buf, meta.modified()?))
}

/// A preview key: 1-32 of a-z, A-Z, 0-9, `_`, `-`, `.`.
pub fn valid_preview_key(k: &str) -> bool {
    (1..=32).contains(&k.len())
        && k.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

/// Default of `after_timeout`: a dependency that never says it is ready
/// (a port the program does not open) must not hold the rest for ever.
pub const AFTER_TIMEOUT_DEFAULT: u32 = 60;

/// One `[[link]]`: `path` (in the plugin's folder) points to `target`, a
/// relative path that stays inside the plugin's folder, or one of
/// [`LINK_ABSOLUTE`] / `/proc/self/fd/<n>` (an image's log file that is
/// really the program's stdout).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub path: String,
    pub target: String,
}

/// Absolute link targets allowed besides `/proc/self/fd/<n>`.
pub const LINK_ABSOLUTE: [&str; 3] = ["/dev/stdout", "/dev/stderr", "/dev/null"];

/// Whether a link at `path` (relative, checked) may point to `target`.
pub fn link_target_ok(path: &str, target: &str) -> bool {
    if target.starts_with('/') {
        return LINK_ABSOLUTE.contains(&target)
            || target.strip_prefix("/proc/self/fd/").is_some_and(|n| {
                !n.is_empty() && n.len() <= 4 && n.bytes().all(|b| b.is_ascii_digit())
            });
    }
    // Resolved against the link's folder, it must never leave the plugin's.
    let mut depth = path.matches('/').count() as i64;
    for c in target.split('/') {
        match c {
            "" | "." => {}
            ".." => depth -= 1,
            c if c
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b)) =>
            {
                depth += 1
            }
            _ => return false,
        }
        if depth < 0 {
            return false;
        }
    }
    !target.is_empty()
}

/// One `[[mount]]`: `target` (absolute) shows exactly one of
/// - `source`: a package path, read-only;
/// - `work`: a folder in the work folder (created like `work_dirs`), writable;
/// - `tmpfs = true`: a private, writable (by the plugin's user) tmpfs over
///   `target` that keeps the folder's entries, for files a program writes
///   straight into a shared folder like /run.
///
/// A missing target is created inside a tmpfs laid over its deepest existing
/// ancestor, whose entries stay visible.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mount {
    pub target: String,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub work: Option<String>,
    #[serde(default)]
    pub tmpfs: bool,
}

/// Top folders a mount may not cover: the kernel's and the runtime's own.
pub const MOUNT_DENIED_TOPS: [&str; 3] = ["proc", "sys", "dev"];

/// A relative path of `[A-Za-z0-9._+-]` components, none `.` or `..`.
fn rel_path_ok(p: &str) -> bool {
    !p.is_empty()
        && !p.starts_with('/')
        && p.split('/').all(|c| {
            !c.is_empty()
                && c != "."
                && c != ".."
                && c.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b))
        })
}

/// `[init]`: what an image's entrypoint did on the first start (an empty
/// data folder initialised). Run in the plugin's sandbox, as its user, in
/// its work folder, with its env, until it exits 0 once; then the plugin
/// starts. Done is recorded in the runtime's state folder.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Init {
    /// As `exec`: a path in the plugin's folder (`${ARCH}` allowed).
    pub exec: String,
    #[serde(default)]
    pub args: Vec<String>,
}

/// When a newly installed version counts as healthy (faz-2/04); if it
/// does not, the runtime goes back to the previous version.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Health {
    /// The plugin must complete Hello on its control socket within this
    /// many seconds; 0: not required (plugins that do not use the protocol).
    pub ready_seconds: u32,
    /// The plugin must run this many seconds without a crash.
    pub stable_seconds: u32,
}

impl Default for Health {
    fn default() -> Self {
        Self {
            ready_seconds: 0,
            stable_seconds: 30,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    pub memory_mb: Option<u32>,
    /// Share of one CPU core, 1..=100.
    pub cpu_percent: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Needs {
    #[serde(default)]
    pub serial: Vec<Serial>,
    #[serde(default)]
    pub i2c: Vec<I2c>,
    #[serde(default)]
    pub gpio: Vec<Gpio>,
    #[serde(default)]
    pub net: Net,
    /// TCP peers (`host:port`) the runtime connects to on the plugin's
    /// behalf; the socket is handed over as an fd.
    #[serde(default)]
    pub connect: Vec<String>,
    /// Extra paths the plugin may read (absolute).
    #[serde(default)]
    pub read: Vec<String>,
    /// Extra paths the plugin may write (absolute).
    #[serde(default)]
    pub write: Vec<String>,
    /// Bind TCP/UDP ports below 1024: the plugin keeps CAP_NET_BIND_SERVICE
    /// (and nothing else) after the uid change. Only with `net = "open"`.
    #[serde(default)]
    pub bind_low_ports: bool,
    /// A container engine's API socket (container-run, faz-14/02, D-124).
    /// With a private /dev the runtime binds it at [`ENGINE_AT`], so the
    /// plugin reaches it whatever the modes of its folders (podman keeps
    /// /run/podman 0700); the plugin finds it in `EDGESLOT_ENGINE_SOCKET`.
    #[serde(default)]
    pub engine: Option<String>,
}

/// Where a declared engine socket appears in the plugin's private /dev.
pub const ENGINE_AT: &str = "/dev/engine.sock";
/// The variable that tells the plugin where its engine socket is.
pub const ENGINE_ENV: &str = "EDGESLOT_ENGINE_SOCKET";

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Serial {
    pub path: String,
    /// Speed of the configured fd; 0 (or left out) only with `at`.
    #[serde(default)]
    pub baud: u32,
    /// The port also appears at this path in the plugin's private /dev,
    /// for a program that opens it by name (an imported image): the
    /// runtime then passes no fd and does not configure it (faz-13/04).
    #[serde(default)]
    pub at: Option<String>,
}

/// At most this many `serial` entries with `at` per plugin.
pub const MAX_SERIAL_AT: usize = 8;

/// Paths of the private /dev the runtime makes itself (not for `at`).
const DEV_OWN: [&str; 10] = [
    ENGINE_AT,
    "/dev/null",
    "/dev/zero",
    "/dev/full",
    "/dev/random",
    "/dev/urandom",
    "/dev/shm",
    "/dev/fd",
    "/dev/stdin",
    "/dev/stdout",
];

/// A path for `serial.at`: under /dev/, plain components, not one the
/// runtime makes.
pub fn serial_at_ok(p: &str) -> bool {
    let Some(rest) = p.strip_prefix("/dev/") else {
        return false;
    };
    let plain = rest.split('/').all(|c| {
        !c.is_empty()
            && c != "."
            && c != ".."
            && c.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-:".contains(&b))
    });
    plain
        && p != "/dev/stderr"
        && !DEV_OWN
            .iter()
            .any(|o| p == *o || p.starts_with(&format!("{o}/")))
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct I2c {
    pub bus: u32,
    pub addresses: Vec<u16>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gpio {
    pub chip: String,
    pub lines: Vec<u32>,
    #[serde(default)]
    pub direction: Direction,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    #[default]
    Input,
    Output,
}

/// Network access of the plugin's own sockets. `None` (default): no IPv4/
/// IPv6 sockets (seccomp), TCP bind/connect denied (Landlock ABI 4+), empty
/// network namespace when root. `Local` is currently the same as `Open`:
/// loopback-only cannot be enforced yet; prefer `needs.connect`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Net {
    #[default]
    None,
    Local,
    Open,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Topic {
    pub topic: String,
    pub record_size: u32,
}

/// A manifest together with the file it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    pub file: PathBuf,
    pub manifest: Manifest,
}

impl Loaded {
    /// Folder holding the manifest.
    pub fn dir(&self) -> &Path {
        self.file.parent().unwrap_or(Path::new("."))
    }

    /// Absolute or manifest-relative executable path.
    /// The executable; `${ARCH}` in `exec` is the architecture installed
    /// (the first runnable one whose file is there).
    pub fn exec_path(&self) -> PathBuf {
        self.path_of(&self.manifest.exec)
    }

    /// A path in the plugin's folder as `exec` names one.
    pub fn path_of(&self, e: &str) -> PathBuf {
        if !e.contains(crate::package::ARCH_VAR) {
            return self.dir().join(e);
        }
        let at = |a: &str| self.dir().join(e.replace(crate::package::ARCH_VAR, a));
        crate::package::runnable_arches()
            .into_iter()
            .map(at)
            .find(|p| p.is_file())
            .unwrap_or_else(|| at(crate::package::native_arch()))
    }
}

/// An error or warning tied to a file and (when known) a field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diag {
    pub file: PathBuf,
    pub field: String,
    pub message: String,
}

impl fmt::Display for Diag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.field.is_empty() {
            write!(f, "{}: {}", self.file.display(), self.message)
        } else {
            write!(
                f,
                "{}: {}: {}",
                self.file.display(),
                self.field,
                self.message
            )
        }
    }
}

fn diag(file: &Path, field: impl Into<String>, message: impl Into<String>) -> Diag {
    Diag {
        file: file.to_path_buf(),
        field: field.into(),
        message: message.into(),
    }
}

/// Result of checking a set of manifests.
#[derive(Debug, Default)]
pub struct Report {
    pub loaded: Vec<Loaded>,
    pub errors: Vec<Diag>,
    pub warnings: Vec<Diag>,
}

impl Report {
    pub fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }
}

/// Parses manifest text; `file` is used only for messages.
pub fn parse(file: &Path, text: &str) -> Result<Manifest, Diag> {
    toml::from_str::<Manifest>(text).map_err(|e| {
        let line = e
            .span()
            .map(|s| {
                let before = &text.as_bytes()[..s.start.min(text.len())];
                format!(
                    "line {}",
                    before.iter().filter(|&&b| b == b'\n').count() + 1
                )
            })
            .unwrap_or_default();
        diag(file, line, e.message().trim().to_string())
    })
}

/// Field-level checks inside one manifest.
pub fn validate(file: &Path, m: &Manifest) -> Vec<Diag> {
    let mut out = Vec::new();
    if !valid_ident(&m.name) {
        out.push(diag(
            file,
            "name",
            "must be 1-64 chars of a-z, 0-9, '-', starting with a letter",
        ));
    }
    if m.version.trim().is_empty() {
        out.push(diag(file, "version", "must not be empty"));
    }
    if m.exec.trim().is_empty() {
        out.push(diag(file, "exec", "must not be empty"));
    }
    if m.fleet.preview.len() > edgeslot_proto::PREVIEW_MAX {
        out.push(diag(
            file,
            "fleet.preview",
            format!("at most {} keys", edgeslot_proto::PREVIEW_MAX),
        ));
    }
    for k in &m.fleet.preview {
        if !valid_preview_key(k) {
            out.push(diag(
                file,
                "fleet.preview",
                format!("{k:?}: 1-32 of letters, digits, '_', '-', '.'"),
            ));
        }
    }
    for (k, v) in &m.env {
        let name_ok = k
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
            && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
        if !name_ok {
            out.push(diag(
                file,
                format!("env.{k}"),
                "name must be letters, digits and '_', not starting with a digit",
            ));
        } else if matches!(k.as_str(), "PATH" | "HOME" | "TMPDIR") || k.starts_with("EDGESLOT_") {
            out.push(diag(file, format!("env.{k}"), "is set by the runtime"));
        }
        if v.contains('\0') {
            out.push(diag(file, format!("env.{k}"), "value must not contain NUL"));
        }
    }
    for (i, d) in m.work_dirs.iter().enumerate() {
        let ok = !d.is_empty()
            && !d.starts_with('/')
            && d.split('/').all(|c| {
                !c.is_empty()
                    && c != "."
                    && c != ".."
                    && c.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            });
        if !ok {
            out.push(diag(
                file,
                format!("work_dirs[{i}]"),
                format!("{d:?} must be a relative path of letters, digits, '.', '_', '-'"),
            ));
        }
    }
    if m.needs.bind_low_ports && m.needs.net != Net::Open {
        out.push(diag(file, "needs.bind_low_ports", "needs net = \"open\""));
    }
    for (i, f) in m.exec_files.iter().enumerate() {
        let x = f.replace("${ARCH}", "x86_64");
        let ok = !x.is_empty()
            && !x.starts_with('/')
            && x.split('/').all(|c| {
                !c.is_empty()
                    && c != "."
                    && c != ".."
                    && c.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b))
            });
        if !ok {
            out.push(diag(
                file,
                format!("exec_files[{i}]"),
                format!("{f:?} must be a relative path in the package (letters, digits, '.', '_', '-', '+', ${{ARCH}})"),
            ));
        }
    }
    for (i, mt) in m.mount.iter().enumerate() {
        let key = format!("mount[{i}]");
        let t = mt.target.strip_prefix('/').unwrap_or("");
        if !mt.target.starts_with('/') || !rel_path_ok(t) {
            out.push(diag(
                file,
                format!("{key}.target"),
                format!(
                    "{:?} must be an absolute path (letters, digits, '.', '_', '-', '+'), not /",
                    mt.target
                ),
            ));
        } else if MOUNT_DENIED_TOPS.contains(&t.split('/').next().unwrap_or("")) {
            out.push(diag(
                file,
                format!("{key}.target"),
                "must not be under /proc, /sys or /dev",
            ));
        } else if m.mount[..i].iter().any(|o| o.target == mt.target) {
            out.push(diag(file, format!("{key}.target"), "is mounted twice"));
        }
        let kinds = usize::from(mt.source.is_some())
            + usize::from(mt.work.is_some())
            + usize::from(mt.tmpfs);
        if kinds != 1 {
            out.push(diag(
                file,
                key.clone(),
                "needs exactly one of source, work, tmpfs = true",
            ));
        }
        if let Some(src) = &mt.source {
            if !rel_path_ok(src) || src == "slot.toml" {
                out.push(diag(
                    file,
                    format!("{key}.source"),
                    format!("{src:?} must be a relative path in the package"),
                ));
            }
        }
        if let Some(w) = &mt.work {
            if !rel_path_ok(w) {
                out.push(diag(
                    file,
                    format!("{key}.work"),
                    format!("{w:?} must be a relative path in the work folder"),
                ));
            }
        }
    }
    for (i, a) in m.after.iter().enumerate() {
        if *a == m.name {
            out.push(diag(
                file,
                format!("after[{i}]"),
                "a plugin cannot wait for itself",
            ));
        }
    }
    match m.ready_port {
        Some(0) => out.push(diag(file, "ready_port", "must be 1-65535")),
        Some(_) if m.needs.net == Net::None => out.push(diag(
            file,
            "ready_port",
            "needs net = \"local\" or \"open\" (with net = \"none\" the port is in a network of its own)",
        )),
        _ => {}
    }
    for (i, l) in m.link.iter().enumerate() {
        let key = format!("link[{i}]");
        if !rel_path_ok(&l.path) || l.path == "slot.toml" {
            out.push(diag(
                file,
                format!("{key}.path"),
                format!("{:?} must be a relative path in the package", l.path),
            ));
        } else if !link_target_ok(&l.path, &l.target) {
            out.push(diag(
                file,
                format!("{key}.target"),
                format!(
                    "{:?} must stay inside the plugin's folder or be /dev/stdout, /dev/stderr, /dev/null, /proc/self/fd/<n>",
                    l.target
                ),
            ));
        }
        if m.link[..i].iter().any(|o| o.path == l.path) {
            out.push(diag(file, format!("{key}.path"), "is linked twice"));
        }
        if m.link
            .iter()
            .any(|o| l.path.starts_with(&format!("{}/", o.path)))
        {
            out.push(diag(file, format!("{key}.path"), "is inside another link"));
        }
    }
    if let Some(i) = &m.init {
        if i.exec.trim().is_empty() {
            out.push(diag(file, "init.exec", "must not be empty"));
        }
    }
    if m.health.ready_seconds > 3600 || m.health.stable_seconds > 3600 {
        out.push(diag(file, "health", "seconds must be <= 3600"));
    }
    if m.limits.memory_mb == Some(0) {
        out.push(diag(file, "limits.memory_mb", "must be > 0"));
    }
    if let Some(c) = m.limits.cpu_percent {
        if !(1..=100).contains(&c) {
            out.push(diag(file, "limits.cpu_percent", "must be 1..=100"));
        }
    }
    for (key, list) in [("read", &m.needs.read), ("write", &m.needs.write)] {
        for (i, p) in list.iter().enumerate() {
            if !p.starts_with('/') || p.split('/').any(|c| c == "..") {
                out.push(diag(
                    file,
                    format!("needs.{key}[{i}]"),
                    format!("{p:?} must be an absolute path without '..'"),
                ));
            }
        }
    }
    for (i, a) in m.needs.connect.iter().enumerate() {
        let ok = a
            .rsplit_once(':')
            .is_some_and(|(h, p)| !h.is_empty() && p.parse::<u16>().is_ok_and(|p| p > 0));
        if !ok {
            out.push(diag(
                file,
                format!("needs.connect[{i}]"),
                format!("{a:?} must be host:port"),
            ));
        }
    }
    let mut seen = Vec::new();
    for (i, s) in m.needs.serial.iter().enumerate() {
        let f = format!("needs.serial[{i}]");
        if !s.path.starts_with("/dev/") {
            out.push(diag(file, format!("{f}.path"), "must be under /dev/"));
        }
        if s.baud == 0 && s.at.is_none() {
            out.push(diag(file, format!("{f}.baud"), "must be > 0"));
        }
        if let Some(at) = &s.at {
            if !serial_at_ok(at) {
                out.push(diag(
                    file,
                    format!("{f}.at"),
                    "must be a path under /dev/ (plain names) other than the runtime's own nodes",
                ));
            }
            if m.needs.serial[..i]
                .iter()
                .any(|x| x.at.as_ref() == Some(at))
            {
                out.push(diag(file, format!("{f}.at"), format!("{at} listed twice")));
            }
        }
        if seen.contains(&&s.path) {
            out.push(diag(
                file,
                format!("{f}.path"),
                format!("{} listed twice", s.path),
            ));
        }
        seen.push(&s.path);
    }
    if let Some(e) = &m.needs.engine {
        let plain = e.starts_with('/')
            && !e.starts_with("/dev/")
            && e[1..]
                .split('/')
                .all(|c| !c.is_empty() && c != "." && c != "..");
        if !plain {
            out.push(diag(
                file,
                "needs.engine",
                format!("{e}: an absolute path outside /dev, without `.` or `..`"),
            ));
        }
    }
    if m.needs.serial.iter().filter(|s| s.at.is_some()).count() > MAX_SERIAL_AT {
        out.push(diag(
            file,
            "needs.serial",
            format!("at most {MAX_SERIAL_AT} entries with `at`"),
        ));
    }
    for (i, b) in m.needs.i2c.iter().enumerate() {
        let f = format!("needs.i2c[{i}]");
        if b.addresses.is_empty() {
            out.push(diag(file, format!("{f}.addresses"), "must not be empty"));
        }
        for a in &b.addresses {
            if *a > 0x7f {
                out.push(diag(
                    file,
                    format!("{f}.addresses"),
                    format!("0x{a:x} is not a 7-bit address"),
                ));
            }
        }
    }
    for (i, g) in m.needs.gpio.iter().enumerate() {
        let f = format!("needs.gpio[{i}]");
        if g.chip.is_empty() || g.chip.contains('/') {
            out.push(diag(
                file,
                format!("{f}.chip"),
                "must be a chip name like gpiochip0",
            ));
        }
        if g.lines.is_empty() {
            out.push(diag(file, format!("{f}.lines"), "must not be empty"));
        }
    }
    for (kind, topics) in [("publish", &m.publish), ("subscribe", &m.subscribe)] {
        let mut names = Vec::new();
        for (i, t) in topics.iter().enumerate() {
            let f = format!("{kind}[{i}]");
            if !valid_topic(&t.topic) {
                out.push(diag(
                    file,
                    format!("{f}.topic"),
                    "must be 1-128 chars of a-z, 0-9, '-', '_', '/'",
                ));
            }
            if t.record_size == 0 || t.record_size > MAX_RECORD_SIZE {
                out.push(diag(
                    file,
                    format!("{f}.record_size"),
                    format!("must be 1..={MAX_RECORD_SIZE}"),
                ));
            }
            if names.contains(&&t.topic) {
                out.push(diag(
                    file,
                    format!("{f}.topic"),
                    format!("{} listed twice", t.topic),
                ));
            }
            names.push(&t.topic);
        }
    }
    out
}

fn valid_ident(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.starts_with(|c: char| c.is_ascii_lowercase())
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn valid_topic(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '/'))
}

/// Cross-manifest checks: names, device claims and topics.
/// A cycle in the set's `after` lists (names, first repeated at the end).
fn after_cycle(set: &[Loaded]) -> Option<Vec<String>> {
    fn visit<'a>(
        set: &'a [Loaded],
        name: &'a str,
        path: &mut Vec<&'a str>,
        done: &mut Vec<&'a str>,
    ) -> Option<Vec<String>> {
        if let Some(at) = path.iter().position(|n| *n == name) {
            let mut c: Vec<String> = path[at..].iter().map(|s| s.to_string()).collect();
            c.push(name.to_string());
            return Some(c);
        }
        if done.contains(&name) {
            return None;
        }
        path.push(name);
        if let Some(l) = set.iter().find(|l| l.manifest.name == name) {
            for a in &l.manifest.after {
                if let Some(c) = visit(set, a, path, done) {
                    return Some(c);
                }
            }
        }
        path.pop();
        done.push(name);
        None
    }
    let mut done = Vec::new();
    set.iter()
        .find_map(|l| visit(set, &l.manifest.name, &mut Vec::new(), &mut done))
}

pub fn validate_set(set: &[Loaded]) -> (Vec<Diag>, Vec<Diag>) {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    // Claimed resource -> (file, field) of the first claimant.
    let mut claims: BTreeMap<String, (PathBuf, String)> = BTreeMap::new();
    let mut claim = |key: String, file: &Path, field: String, errors: &mut Vec<Diag>| {
        if let Some((first, _)) = claims.get(&key) {
            errors.push(diag(
                file,
                field,
                format!("{key} already claimed by {}", first.display()),
            ));
        } else {
            claims.insert(key, (file.to_path_buf(), field));
        }
    };
    for l in set {
        let (f, m) = (l.file.as_path(), &l.manifest);
        claim(
            format!("plugin name '{}'", m.name),
            f,
            "name".into(),
            &mut errors,
        );
        for (i, s) in m.needs.serial.iter().enumerate() {
            claim(
                format!("serial port {}", s.path),
                f,
                format!("needs.serial[{i}].path"),
                &mut errors,
            );
        }
        for (i, b) in m.needs.i2c.iter().enumerate() {
            for a in &b.addresses {
                claim(
                    format!("i2c bus {} address 0x{a:02x}", b.bus),
                    f,
                    format!("needs.i2c[{i}].addresses"),
                    &mut errors,
                );
            }
        }
        for (i, g) in m.needs.gpio.iter().enumerate() {
            for line in &g.lines {
                claim(
                    format!("gpio {} line {line}", g.chip),
                    f,
                    format!("needs.gpio[{i}].lines"),
                    &mut errors,
                );
            }
        }
        for (i, t) in m.publish.iter().enumerate() {
            claim(
                format!("publisher of topic {}", t.topic),
                f,
                format!("publish[{i}].topic"),
                &mut errors,
            );
        }
    }
    for l in set {
        for (i, s) in l.manifest.subscribe.iter().enumerate() {
            let field = format!("subscribe[{i}]");
            match publisher(set, &s.topic) {
                None => warnings.push(diag(
                    &l.file,
                    format!("{field}.topic"),
                    format!("no plugin publishes {}", s.topic),
                )),
                Some((p, size)) if size != s.record_size => errors.push(diag(
                    &l.file,
                    format!("{field}.record_size"),
                    format!(
                        "{} but publisher {} uses {size}",
                        s.record_size,
                        p.file.display()
                    ),
                )),
                Some(_) => {}
            }
        }
    }
    // `after`: every name a plugin of the set; no cycle.
    let names: Vec<&str> = set.iter().map(|l| l.manifest.name.as_str()).collect();
    for l in set {
        for (k, a) in l.manifest.after.iter().enumerate() {
            if !names.contains(&a.as_str()) {
                errors.push(diag(
                    &l.file,
                    format!("after[{k}]"),
                    format!("no plugin named '{a}' in this set"),
                ));
            }
        }
    }
    if let Some(cycle) = after_cycle(set) {
        let l = set
            .iter()
            .find(|l| l.manifest.name == cycle[0])
            .expect("in the set");
        errors.push(diag(
            &l.file,
            "after",
            format!("plugins wait for each other: {}", cycle.join(" -> ")),
        ));
    }
    (errors, warnings)
}

fn publisher<'a>(set: &'a [Loaded], topic: &str) -> Option<(&'a Loaded, u32)> {
    set.iter().find_map(|l| {
        l.manifest
            .publish
            .iter()
            .find(|t| t.topic == topic)
            .map(|t| (l, t.record_size))
    })
}

/// Manifest files in `dir`: `dir/slot.toml` and `dir/*/slot.toml`, and for
/// installed slots (crate::install) the one of the `current` version, with
/// the link resolved so a later link change cannot swap files under a
/// running plugin. Sorted.
pub fn discover(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let top = dir.join(MANIFEST_FILE);
    if top.is_file() {
        files.push(top);
    }
    for entry in std::fs::read_dir(dir)? {
        let sub = entry?.path();
        if let Some(cur) = crate::install::current_dir(&sub) {
            files.push(std::fs::canonicalize(cur.join(MANIFEST_FILE))?);
            continue;
        }
        let p = sub.join(MANIFEST_FILE);
        if p.is_file() {
            files.push(p);
        }
    }
    files.sort();
    Ok(files)
}

/// Reads, parses and validates one manifest (no cross-manifest checks).
pub fn load(file: &Path) -> Result<Loaded, Vec<Diag>> {
    let text = std::fs::read_to_string(file)
        .map_err(|e| vec![diag(file, "", format!("cannot read: {e}"))])?;
    let manifest = parse(file, &text).map_err(|d| vec![d])?;
    let errs = validate(file, &manifest);
    if !errs.is_empty() {
        return Err(errs);
    }
    Ok(Loaded {
        file: file.to_path_buf(),
        manifest,
    })
}

/// Loads and checks every manifest in `dir`.
pub fn check_dir(dir: &Path) -> Report {
    let mut report = Report::default();
    let files = match discover(dir) {
        Ok(f) => f,
        Err(e) => {
            report
                .errors
                .push(diag(dir, "", format!("cannot read folder: {e}")));
            return report;
        }
    };
    if files.is_empty() {
        report
            .errors
            .push(diag(dir, "", format!("no {MANIFEST_FILE} found")));
    }
    for file in files {
        match load(&file) {
            Ok(l) => report.loaded.push(l),
            Err(errs) => report.errors.extend(errs),
        }
    }
    let (errors, warnings) = validate_set(&report.loaded);
    report.errors.extend(errors);
    report.warnings.extend(warnings);
    for l in &report.loaded {
        if !l.exec_path().is_file() {
            report.warnings.push(diag(
                &l.file,
                "exec",
                format!("{} does not exist yet", l.exec_path().display()),
            ));
        }
    }
    report
}

/// Human-readable one-block summary of a manifest.
pub fn summary(l: &Loaded) -> String {
    let m = &l.manifest;
    let mut s = format!("{} {}  ({})\n", m.name, m.version, l.file.display());
    s += &format!("  exec     {}", m.exec);
    for a in &m.args {
        s += &format!(" {a}");
    }
    s += "\n";
    let mem = m.limits.memory_mb.map_or("-".into(), |v| format!("{v} MB"));
    let cpu = m.limits.cpu_percent.map_or("-".into(), |v| format!("{v}%"));
    s += &format!("  limits   memory {mem}, cpu {cpu}\n");
    let mut needs = Vec::new();
    for x in &m.needs.serial {
        needs.push(match &x.at {
            Some(at) => format!("serial {} at {at}", x.path),
            None => format!("serial {}@{}", x.path, x.baud),
        });
    }
    if let Some(e) = &m.needs.engine {
        needs.push(format!("engine {e}"));
    }
    for x in &m.needs.i2c {
        let addrs: Vec<String> = x.addresses.iter().map(|a| format!("0x{a:02x}")).collect();
        needs.push(format!("i2c-{} [{}]", x.bus, addrs.join(",")));
    }
    for x in &m.needs.gpio {
        let lines: Vec<String> = x.lines.iter().map(u32::to_string).collect();
        needs.push(format!("gpio {} [{}]", x.chip, lines.join(",")));
    }
    for a in &m.needs.connect {
        needs.push(format!("connect {a}"));
    }
    for p in &m.needs.read {
        needs.push(format!("read {p}"));
    }
    for p in &m.needs.write {
        needs.push(format!("write {p}"));
    }
    needs.push(format!("net {:?}", m.needs.net).to_lowercase());
    if m.needs.bind_low_ports {
        needs.push("bind low ports".into());
    }
    s += &format!("  needs    {}\n", needs.join("; "));
    let topics = |v: &[Topic]| {
        if v.is_empty() {
            "-".to_string()
        } else {
            v.iter()
                .map(|t| format!("{} ({} B)", t.topic, t.record_size))
                .collect::<Vec<_>>()
                .join(", ")
        }
    };
    s += &format!("  publish  {}\n", topics(&m.publish));
    s += &format!("  subscribe {}\n", topics(&m.subscribe));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"
name = "meter"
version = "0.1.0"
exec = "bin/meter"
args = ["--fast"]

[limits]
memory_mb = 16
cpu_percent = 20

[needs]
net = "local"
serial = [{ path = "/dev/ttyUSB0", baud = 9600 }]
i2c = [{ bus = 1, addresses = [0x48, 0x49] }]
gpio = [{ chip = "gpiochip0", lines = [17], direction = "output" }]

[[publish]]
topic = "meter/raw"
record_size = 64
"#;

    fn p() -> &'static Path {
        Path::new("a/slot.toml")
    }

    fn loaded(file: &str, text: &str) -> Loaded {
        Loaded {
            file: file.into(),
            manifest: parse(Path::new(file), text).unwrap(),
        }
    }

    #[test]
    fn parses_full_manifest() {
        let m = parse(p(), GOOD).unwrap();
        assert_eq!(m.name, "meter");
        assert_eq!(m.needs.net, Net::Local);
        assert_eq!(m.needs.i2c[0].addresses, vec![0x48, 0x49]);
        assert_eq!(m.publish[0].record_size, 64);
        assert_eq!(m.needs.gpio[0].direction, Direction::Output);
        assert!(validate(p(), &m).is_empty());
    }

    #[test]
    fn minimal_manifest_defaults() {
        let m = parse(p(), "name='x'\nversion='1'\nexec='x'\n").unwrap();
        assert_eq!(m.needs.net, Net::None);
        assert!(m.needs.serial.is_empty() && m.publish.is_empty());
    }

    #[test]
    fn unknown_field_names_file_and_field() {
        let e = parse(p(), "name='x'\nversion='1'\nexec='x'\ncolour='red'\n").unwrap_err();
        let s = e.to_string();
        assert!(s.contains("a/slot.toml"), "{s}");
        assert!(s.contains("colour"), "{s}");
        assert!(s.contains("line 4"), "{s}");
    }

    #[test]
    fn env_names_are_checked_and_runtime_ones_refused() {
        let t = "name='x'\nversion='1'\nexec='x'\n[env]\nMQTT_HOST='b'\n_X1='y'\n";
        let m = parse(p(), t).unwrap();
        assert_eq!(m.env["MQTT_HOST"], "b");
        assert!(validate(p(), &m).is_empty());
        for bad in ["PATH", "HOME", "EDGESLOT_PLUGIN", "1X", "A-B"] {
            let t = format!("name='x'\nversion='1'\nexec='x'\n[env]\n\"{bad}\"='v'\n");
            let m = parse(p(), &t).unwrap();
            let errs = validate(p(), &m);
            assert_eq!(errs.len(), 1, "{bad}: {errs:?}");
            assert!(
                errs[0].to_string().contains(&format!("env.{bad}")),
                "{}",
                errs[0]
            );
        }
    }

    #[test]
    fn unknown_nested_field_is_error() {
        let t = "name='x'\nversion='1'\nexec='x'\n[needs]\nusb = true\n";
        assert!(parse(p(), t).unwrap_err().to_string().contains("usb"));
    }

    #[test]
    fn connect_entries_must_be_host_port() {
        let t = "name='x'\nversion='1'\nexec='x'\n[needs]\nconnect=['broker:1883','nope','h:0']\n";
        let d = validate(p(), &parse(p(), t).unwrap());
        let s: String = d.iter().map(ToString::to_string).collect();
        assert!(s.contains("connect[1]") && s.contains("connect[2]"), "{s}");
        assert!(!s.contains("connect[0]"), "{s}");
    }

    #[test]
    fn bad_net_value_is_error() {
        let t = "name='x'\nversion='1'\nexec='x'\n[needs]\nnet='wifi'\n";
        assert!(parse(p(), t).unwrap_err().to_string().contains("wifi"));
    }

    #[test]
    fn links_stay_inside_or_go_to_stdout() {
        for (path, target, ok) in [
            ("files/var/log/nginx/access.log", "/dev/stdout", true),
            ("files/log/e", "/proc/self/fd/2", true),
            ("files/a/b", "../c", true),
            ("files/a/b", "../../lib/x.so", true),
            ("files/a/b", "../../../outside", false),
            ("x", "../x", false),
            ("files/a", "/etc/passwd", false),
            ("files/a", "/proc/1/root", false),
            ("files/a", "/proc/self/fd/", false),
            ("files/a", "", false),
        ] {
            assert_eq!(link_target_ok(path, target), ok, "{path} -> {target}");
        }
        let t = "name='x'\nversion='1'\nexec='x'\n\
                 [[link]]\npath='../up'\ntarget='/dev/null'\n\
                 [[link]]\npath='a'\ntarget='/etc/shadow'\n\
                 [[link]]\npath='a'\ntarget='/dev/null'\n\
                 [[link]]\npath='a/b'\ntarget='/dev/null'\n";
        let fields: Vec<String> = validate(p(), &parse(p(), t).unwrap())
            .into_iter()
            .map(|d| d.field)
            .collect();
        for f in [
            "link[0].path",
            "link[1].target",
            "link[2].path",
            "link[3].path",
        ] {
            assert!(fields.iter().any(|x| x == f), "missing {f} in {fields:?}");
        }
    }

    #[test]
    fn field_errors_name_the_field() {
        let t = r#"
name = "Bad Name"
version = ""
exec = "x"
[limits]
cpu_percent = 150
[needs]
serial = [{ path = "ttyS0", baud = 0 }]
i2c = [{ bus = 1, addresses = [0x80] }]
[[publish]]
topic = "A B"
record_size = 0
"#;
        let fields: Vec<String> = validate(p(), &parse(p(), t).unwrap())
            .into_iter()
            .map(|d| d.field)
            .collect();
        for f in [
            "name",
            "version",
            "limits.cpu_percent",
            "needs.serial[0].path",
            "needs.serial[0].baud",
            "needs.i2c[0].addresses",
            "publish[0].topic",
            "publish[0].record_size",
        ] {
            assert!(fields.iter().any(|x| x == f), "missing {f} in {fields:?}");
        }
    }

    #[test]
    fn same_serial_port_twice_is_error() {
        let a = loaded("a/slot.toml", GOOD);
        let b = loaded(
            "b/slot.toml",
            "name='other'\nversion='1'\nexec='x'\n[needs]\nserial=[{path='/dev/ttyUSB0',baud=115200}]\n",
        );
        let (errors, _) = validate_set(&[a, b]);
        assert_eq!(errors.len(), 1, "{errors:?}");
        let s = errors[0].to_string();
        assert!(s.starts_with("b/slot.toml: needs.serial[0].path"), "{s}");
        assert!(s.contains("a/slot.toml"), "{s}");
    }

    #[test]
    fn i2c_gpio_and_name_conflicts() {
        let a = loaded("a/slot.toml", GOOD);
        let b = loaded(
            "b/slot.toml",
            "name='meter'\nversion='1'\nexec='x'\n[needs]\ni2c=[{bus=1,addresses=[0x49]}]\ngpio=[{chip='gpiochip0',lines=[17]}]\n",
        );
        let (errors, _) = validate_set(&[a, b]);
        let fields: Vec<&str> = errors.iter().map(|d| d.field.as_str()).collect();
        assert_eq!(
            fields,
            ["name", "needs.i2c[0].addresses", "needs.gpio[0].lines"]
        );
    }

    #[test]
    fn different_i2c_bus_is_fine() {
        let a = loaded("a/slot.toml", GOOD);
        let b = loaded(
            "b/slot.toml",
            "name='b'\nversion='1'\nexec='x'\n[needs]\ni2c=[{bus=2,addresses=[0x48]}]\n",
        );
        assert!(validate_set(&[a, b]).0.is_empty());
    }

    #[test]
    fn two_publishers_is_error_subscriber_without_publisher_warns() {
        let a = loaded("a/slot.toml", GOOD);
        let b = loaded(
            "b/slot.toml",
            "name='b'\nversion='1'\nexec='x'\npublish=[{topic='meter/raw',record_size=64}]\nsubscribe=[{topic='nobody',record_size=8}]\n",
        );
        let (errors, warnings) = validate_set(&[a, b]);
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].field, "publish[0].topic");
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].field, "subscribe[0].topic");
    }

    #[test]
    fn record_size_mismatch_is_error() {
        let a = loaded("a/slot.toml", GOOD);
        let b = loaded(
            "b/slot.toml",
            "name='b'\nversion='1'\nexec='x'\nsubscribe=[{topic='meter/raw',record_size=32}]\n",
        );
        let (errors, warnings) = validate_set(&[a, b]);
        assert!(warnings.is_empty());
        assert_eq!(errors[0].field, "subscribe[0].record_size");
    }

    #[test]
    fn summary_mentions_devices() {
        let s = summary(&loaded("a/slot.toml", GOOD));
        assert!(s.contains("serial /dev/ttyUSB0@9600"), "{s}");
        assert!(s.contains("i2c-1 [0x48,0x49]"), "{s}");
        assert!(s.contains("net local"), "{s}");
    }

    #[test]
    fn serial_at_takes_plain_paths_under_dev() {
        let t = "name='a'\nversion='1'\nexec='x'\n[needs]\nserial=[\
                 {path='/dev/ttyUSB0', at='/dev/ttyACM0'},\
                 {path='/dev/ttyUSB1', at='/dev/null'},\
                 {path='/dev/ttyUSB2', at='/dev/../etc/x'},\
                 {path='/dev/ttyUSB3', at='/dev/ttyACM0'},\
                 {path='/dev/ttyUSB4'}]\n";
        let m = parse(p(), t).unwrap();
        let fields: Vec<String> = validate(p(), &m).into_iter().map(|d| d.field).collect();
        assert!(
            !fields.iter().any(|f| f.starts_with("needs.serial[0]")),
            "{fields:?}"
        );
        for f in [
            "needs.serial[1].at",
            "needs.serial[2].at",
            "needs.serial[3].at",
            "needs.serial[4].baud",
        ] {
            assert!(fields.iter().any(|x| x == f), "missing {f} in {fields:?}");
        }
        assert!(serial_at_ok(
            "/dev/serial/by-id/usb-1a86_USB_Serial-if00-port0"
        ));
        assert!(!serial_at_ok("/dev/shm/x") && !serial_at_ok("/dev/fd") && !serial_at_ok("/tmp/x"));
    }

    #[test]
    fn engine_is_an_absolute_path_outside_dev() {
        let fields = |e: &str| -> Vec<String> {
            let t = format!("name='a'\nversion='1'\nexec='x'\n[needs]\nengine={e:?}\n");
            validate(p(), &parse(p(), &t).unwrap())
                .into_iter()
                .map(|d| d.field)
                .collect()
        };
        assert!(fields("/run/podman/podman.sock").is_empty());
        for bad in ["run/x.sock", "/dev/engine.sock", "/run/../etc/x", "/run//x"] {
            assert_eq!(fields(bad), ["needs.engine"], "{bad}");
        }
    }
}
