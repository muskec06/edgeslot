//! The agent's side of the fleet server (docs/FLEET.md): a device key,
//! enrollment once, then a signed heartbeat every round whose answer is
//! the desired state (channel, pinned versions). Outgoing requests only.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use edgeslotd::sign::{self, Signer};
use serde_json::{json, Value};

use crate::fetch::write_atomic;

/// Like [`write_atomic`], but readable by the owner only:
/// files that may hold configuration content (secrets of a plugin).
pub fn write_private(path: &Path, data: &[u8]) -> Result<(), String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let tmp = path.with_extension("tmp");
    let _ = fs::remove_file(&tmp);
    let r = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)
        .and_then(|mut f| f.write_all(data).and_then(|()| f.sync_all()))
        .and_then(|()| fs::rename(&tmp, path));
    if r.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    r.map_err(|e| format!("{}: {e}", path.display()))?;
    edgeslotd::install::sync_dir(path.parent().unwrap_or(Path::new("")))
}

/// A sink that refuses more than `max` bytes.
struct Capped {
    buf: Vec<u8>,
    max: usize,
}

impl std::io::Write for Capped {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        if self.buf.len() + b.len() > self.max {
            return Err(std::io::Error::other(format!(
                "answer larger than {} bytes",
                self.max
            )));
        }
        self.buf.extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Writes one configuration file into a slot's `.config` folder: the
/// folder 0750 and the file 0640, both with the slot's owner and group,
/// so neither another plugin's user nor any other local user can read
/// it. Atomic: a temporary file, then a rename.
fn write_config(slot: &Path, file: &str, content: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
    let dir = slot.join(CONFIG_DIR);
    let owner = fs::metadata(slot)?;
    match fs::DirBuilder::new().mode(0o750).create(&dir) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    let d = fs::symlink_metadata(&dir)?;
    if !d.is_dir() {
        return Err(std::io::Error::other(format!(
            "{}: not a folder",
            dir.display()
        )));
    }
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o750))?;
    let ids = |p: &Path| std::os::unix::fs::chown(p, Some(owner.uid()), Some(owner.gid()));
    // Only root may give a file away; as the slot's own user it is ours.
    let _ = ids(&dir);
    let tmp = dir.join(format!(".{file}.tmp"));
    let _ = fs::remove_file(&tmp);
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o640)
        .custom_flags(libc_nofollow())
        .open(&tmp)?;
    f.write_all(content)?;
    f.sync_all()?;
    drop(f);
    let _ = ids(&tmp);
    fs::rename(&tmp, dir.join(file))?;
    edgeslotd::install::sync_dir(&dir).map_err(std::io::Error::other)
}

/// O_NOFOLLOW (the same value on every Linux architecture we build for,
/// asm-generic and arm).
const fn libc_nofollow() -> i32 {
    if cfg!(any(target_arch = "aarch64", target_arch = "arm")) {
        0o100000
    } else {
        0o400000
    }
}
use crate::http::{self, Url};

/// Default device key (the `.key` file; `.pub` next to it).
pub const DEFAULT_KEY: &str = "/etc/edgeslot/device.key";
/// The device id the server gave, in the agent's cache folder.
pub const ID_FILE: &str = "fleet-device";
/// The last desired state, used while the server cannot be reached.
pub const DESIRED_FILE: &str = "fleet-desired.json";
/// The server's public key (hex), kept from the first answer that named
/// it: configuration files must be signed by it (trust on first use).
pub const SERVER_KEY_FILE: &str = "fleet-server.pub";
/// What the agent did with each configuration set (id → rev, state).
pub const CONFIGS_FILE: &str = "fleet-configs.json";
/// Configuration files of a plugin, in its slot folder (a dot folder, as
/// install keeps those; edgeslotd::supervisor::CONFIG_DIR).
pub const CONFIG_DIR: &str = ".config";
/// The slot's configuration stamp: one line per applied set; edgeslotd
/// restarts the plugin when it changes.
pub const CONFIG_STAMP: &str = "config.stamp";
/// The stamp the agent writes in a plugin's slot to have edgeslotd restart
/// it (edgeslotd::supervisor::RESTART_STAMP).
pub const RESTART_STAMP: &str = "restart.stamp";
/// In the cache: results of the remote actions already carried out, so a
/// lost report is sent again instead of restarting twice.
pub const ACTIONS_FILE: &str = "fleet-actions.json";
/// How long the agent waits for edgeslotd to restart a plugin.
/// Largest fleet server answer read: a server or a
/// man in the middle cannot make the agent allocate without bound.
pub const MAX_ANSWER: usize = 16 * 1024 * 1024;

pub const RESTART_WAIT: std::time::Duration = std::time::Duration::from_secs(15);

/// A remote action from the heartbeat answer.
#[derive(Debug, Clone, PartialEq)]
pub struct ActionRequest {
    pub id: String,
    pub action: String,
    pub plugin: String,
}

fn run_state(slot: &Path) -> (Option<u64>, String) {
    let v: Value = fs::read(slot.join("run.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null);
    (
        v["pid"].as_u64(),
        v["state"].as_str().unwrap_or("").to_string(),
    )
}

/// Restarts `plugin` under `root` through edgeslotd: writes the restart
/// stamp and waits for the run file to show another process.
pub fn restart_plugin(
    root: &Path,
    plugin: &str,
    id: &str,
    wait: std::time::Duration,
) -> (bool, String) {
    if !safe_name(plugin, false) {
        return (false, "bad plugin name".into());
    }
    let slot = root.join(plugin);
    if !slot.is_dir() {
        return (false, format!("{plugin} is not installed"));
    }
    let (before, _) = run_state(&slot);
    let tmp = slot.join(format!("{RESTART_STAMP}.new"));
    if let Err(e) =
        fs::write(&tmp, format!("{id}\n")).and_then(|_| fs::rename(&tmp, slot.join(RESTART_STAMP)))
    {
        return (false, format!("{}: {e}", slot.display()));
    }
    let end = std::time::Instant::now() + wait;
    loop {
        let (pid, state) = run_state(&slot);
        if pid.is_some() && pid != before {
            let was = before.map_or("none".to_string(), |p| p.to_string());
            let now = pid.map_or(String::new(), |p| p.to_string());
            return (true, format!("restarted (pid {was} → {now}, {state})"));
        }
        if std::time::Instant::now() >= end {
            return (
                false,
                format!("edgeslotd did not restart it within {} s", wait.as_secs()),
            );
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

/// One configuration file the server wants on the device.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ConfigItem {
    pub id: String,
    pub plugin: String,
    pub file: String,
    pub rev: u64,
    pub sha256: String,
    pub signature: String,
    /// Only when the device does not report this revision yet.
    pub content: Option<String>,
}

/// A plugin log someone watches in the panel: the next bytes from
/// `offset`, or the last `lines` lines when it is the first upload.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LogRequest {
    pub plugin: String,
    pub offset: Option<u64>,
    pub lines: u64,
}

/// Most bytes of one plugin's log in one upload.
pub const LOG_CHUNK: u64 = 64 * 1024;

fn log_requests(v: &Value) -> Vec<LogRequest> {
    v.as_array()
        .into_iter()
        .flatten()
        .map(|l| LogRequest {
            plugin: l["plugin"].as_str().unwrap_or("").into(),
            offset: l["offset"].as_u64(),
            lines: l["lines"].as_u64().unwrap_or(200).min(2000),
        })
        .filter(|l| safe_name(&l.plugin, true) && !l.plugin.starts_with('.'))
        .take(8)
        .collect()
}

/// Reads what a log request asks for from edgeslotd's
/// `<state-dir>/<plugin>/plugin.log`: `{plugin, offset, data, reset?,
/// error?}`. A log shorter than the offset was rotated: it is read from
/// its start and `reset` says so.
pub fn read_log(state_dir: &Path, r: &LogRequest) -> Value {
    use std::io::{Read, Seek, SeekFrom};
    use std::os::unix::fs::OpenOptionsExt;
    let path = state_dir.join(&r.plugin).join("plugin.log");
    // A runtime that is not root shares its user with the plugins: a link
    // or a FIFO left there must not make the agent (root) upload another
    // file or block.
    let opened = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc_nofollow() | 0o4000)
        .open(&path)
        .and_then(|f| {
            if f.metadata()?.is_file() {
                Ok(f)
            } else {
                Err(std::io::Error::other("not a regular file"))
            }
        });
    let mut f = match opened {
        Ok(f) => f,
        Err(e) => {
            return json!({"plugin": r.plugin, "error": format!("{}: {e}", path.display())});
        }
    };
    let len = f.metadata().map_or(0, |m| m.len());
    let (from, reset) = match r.offset {
        None => (len.saturating_sub(LOG_CHUNK), false),
        Some(o) if o > len => (0, true),
        Some(o) => (o, false),
    };
    let mut buf = Vec::new();
    let read = f
        .seek(SeekFrom::Start(from))
        .and_then(|_| (&mut f).take(LOG_CHUNK).read_to_end(&mut buf));
    if let Err(e) = read {
        return json!({"plugin": r.plugin, "error": format!("{}: {e}", path.display())});
    }
    let offset = from + buf.len() as u64;
    let mut text = String::from_utf8_lossy(&buf).into_owned();
    if r.offset.is_none() {
        // The first upload: whole lines only, the last `lines` of them.
        if from > 0 {
            text = text
                .split_once('\n')
                .map_or(String::new(), |(_, t)| t.to_string());
        }
        let lines: Vec<&str> = text.split_inclusive('\n').collect();
        let keep = lines.len().saturating_sub(r.lines as usize);
        text = lines[keep..].concat();
    }
    let mut v = json!({"plugin": r.plugin, "offset": offset, "data": text});
    if reset {
        v["reset"] = json!(true);
    }
    v
}

/// The longest preview file read, and the longest string value sent.
pub const PREVIEW_READ_MAX: u64 = 8 * 1024;
pub const PREVIEW_STRING_MAX: usize = 64;

/// The latest values of the plugins that declare `[fleet] preview`:
/// `{plugin: {"values": {key: value}, "time": <file mtime>}}`. Only the
/// declared keys, at most 16, numbers, booleans and strings up to 64
/// characters. The file is the plugin's (`<state-dir>/<plugin>/work/
/// .edgeslot-preview.json`), so it is opened without following a link and
/// read only up to 8 KiB.
pub fn previews(roots: &[PathBuf], state_dir: &Path) -> serde_json::Map<String, Value> {
    let mut out = serde_json::Map::new();
    for root in roots {
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        let mut slots: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        slots.sort();
        for slot in slots {
            let Some(cur) = edgeslotd::install::current_dir(&slot) else {
                continue;
            };
            let file = cur.join(edgeslotd::manifest::MANIFEST_FILE);
            let Ok(text) = fs::read_to_string(&file) else {
                continue;
            };
            let Ok(m) = edgeslotd::manifest::parse(&file, &text) else {
                continue;
            };
            if m.fleet.preview.is_empty() || !safe_name(&m.name, false) {
                continue;
            }
            let path = state_dir
                .join(&m.name)
                .join("work")
                .join(edgeslotd::manifest::PREVIEW_FILE);
            if let Some(v) = read_preview(&path, &m.fleet.preview) {
                out.insert(m.name.clone(), v);
            }
        }
    }
    out
}

fn read_preview(path: &Path, keys: &[String]) -> Option<Value> {
    let (buf, modified) = edgeslotd::manifest::read_preview_file(path, PREVIEW_READ_MAX).ok()?;
    let all: serde_json::Map<String, Value> = serde_json::from_slice(&buf).ok()?;
    let mut values = serde_json::Map::new();
    for k in keys.iter().take(edgeslotd::manifest::PREVIEW_MAX) {
        let v = match all.get(k) {
            Some(v @ (Value::Number(_) | Value::Bool(_))) => v.clone(),
            Some(Value::String(t)) => json!(t.chars().take(PREVIEW_STRING_MAX).collect::<String>()),
            _ => continue,
        };
        values.insert(k.clone(), v);
    }
    let time = modified
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map_or(0, |d| d.as_secs());
    Some(json!({"values": values, "time": time}))
}

/// What the server wants this device to run.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Desired {
    pub channel: Option<String>,
    pub pins: BTreeMap<String, String>,
    pub configs: Vec<ConfigItem>,
    pub server_key: Option<String>,
    /// Plugin logs to upload (someone is watching).
    pub logs: Vec<LogRequest>,
    /// Remote actions to carry out.
    pub actions: Vec<ActionRequest>,
}

impl Desired {
    fn from_answer(v: &Value) -> Desired {
        Desired {
            channel: v["channel"].as_str().map(String::from),
            pins: v["pins"]
                .as_object()
                .map(|m| {
                    m.iter()
                        .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                        .collect()
                })
                .unwrap_or_default(),
            configs: v["configs"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| ConfigItem {
                    id: c["id"].as_str().unwrap_or("").into(),
                    plugin: c["plugin"].as_str().unwrap_or("").into(),
                    file: c["file"].as_str().unwrap_or("").into(),
                    rev: c["rev"].as_u64().unwrap_or(0),
                    sha256: c["sha256"].as_str().unwrap_or("").into(),
                    signature: c["signature"].as_str().unwrap_or("").into(),
                    content: c["content"].as_str().map(String::from),
                })
                .collect(),
            server_key: v["server_key"].as_str().map(String::from),
            logs: log_requests(&v["logs"]),
            actions: v["actions"]
                .as_array()
                .into_iter()
                .flatten()
                .take(16)
                .map(|a| ActionRequest {
                    id: a["id"].as_str().unwrap_or("").into(),
                    action: a["action"].as_str().unwrap_or("").into(),
                    plugin: a["plugin"].as_str().unwrap_or("").into(),
                })
                .filter(|a| safe_name(&a.id, false))
                .collect(),
        }
    }
}

fn safe_name(s: &str, dot_ok: bool) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && !s.starts_with('.')
        && s.bytes().all(|c| {
            c.is_ascii_lowercase()
                || c.is_ascii_digit()
                || matches!(c, b'-' | b'_')
                || (dot_ok && (c.is_ascii_uppercase() || c == b'.'))
        })
}

/// Keeps `key` (64 hex digits) as the server key this device trusts,
/// before it ever talks to the server (`--server-key`): the
/// first answer then cannot plant another one. A different key already
/// kept is an error.
pub fn pin_server_key(cache: &Path, key: &str) -> Result<(), String> {
    let key = key.trim().to_ascii_lowercase();
    if key.len() != 64 || !key.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("--server-key: 64 hex digits (the server's server.pub)".into());
    }
    let path = cache.join(SERVER_KEY_FILE);
    match fs::read_to_string(&path) {
        Ok(k) if k.trim().eq_ignore_ascii_case(&key) => Ok(()),
        Ok(_) => Err(format!(
            "--server-key: {} already trusts another server key",
            path.display()
        )),
        Err(_) => {
            fs::create_dir_all(cache).map_err(|e| format!("{}: {e}", cache.display()))?;
            write_atomic(&path, format!("{key}\n").as_bytes())
        }
    }
}

/// A warning for a fleet URL in plain `http://` to another machine: the
/// answers are not signed, so whoever is on the path chooses pins (among
/// signed versions), restarts and, at the first contact, the server key
/// (unless `--server-key` pinned it).
pub fn plain_http_warning(url: &str, pinned: bool) -> Option<String> {
    let rest = url.strip_prefix("http://")?;
    let host = rest.split(['/', '?']).next().unwrap_or("");
    let host = host.rsplit_once(':').map_or(host, |(h, p)| {
        if p.bytes().all(|c| c.is_ascii_digit()) {
            h
        } else {
            host
        }
    });
    let local =
        host == "localhost" || host.trim_matches(['[', ']']) == "::1" || host.starts_with("127.");
    (!local).then(|| {
        format!(
            "{url} is plain http: use https (a TLS proxy in front of the server){}",
            if pinned {
                ""
            } else {
                "; without --server-key the first answer decides which server key this device trusts"
            }
        )
    })
}

/// The server key this device trusts: the one it kept, else `offered`
/// (kept from now on). None when neither is known.
pub fn trusted_server_key(cache: &Path, offered: Option<&str>) -> Option<String> {
    let path = cache.join(SERVER_KEY_FILE);
    if let Ok(k) = fs::read_to_string(&path) {
        return Some(k.trim().to_string());
    }
    let k = offered.filter(|k| k.len() == 64 && k.bytes().all(|c| c.is_ascii_hexdigit()))?;
    let _ = fs::create_dir_all(cache);
    write_atomic(&path, format!("{k}\n").as_bytes()).ok()?;
    Some(k.to_string())
}

/// What the agent last did with each configuration set (for the
/// heartbeat): id → {plugin, file, rev, state, error}.
pub fn config_states(cache: &Path) -> serde_json::Map<String, Value> {
    fs::read(cache.join(CONFIGS_FILE))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

/// Applies the configuration files of a desired state: each new revision
/// is checked against the trusted server key and its digest, written
/// atomically to `<root>/<plugin>/.config/<file>`, and the slot's
/// [`CONFIG_STAMP`] is rewritten so edgeslotd restarts the plugin. A lower
/// revision than the one applied is ignored (a rollback is a new
/// revision). Returns what changed, for the log.
pub fn apply_configs(cache: &Path, root: &Path, want: &Desired) -> Vec<String> {
    let mut states = config_states(cache);
    let mut out = Vec::new();
    let key = trusted_server_key(cache, want.server_key.as_deref());
    let mut touched = std::collections::BTreeSet::new();
    for c in &want.configs {
        let prev = states.get(&c.id).cloned().unwrap_or(Value::Null);
        let prev_rev = prev["rev"].as_u64().unwrap_or(0);
        let done = matches!(prev["state"].as_str(), Some("applied" | "failed"));
        if c.rev < prev_rev || (c.rev == prev_rev && done) {
            continue;
        }
        let Some(content) = &c.content else { continue };
        let mut set = |state: &str, error: String| {
            states.insert(
                c.id.clone(),
                json!({"plugin": c.plugin, "file": c.file, "rev": c.rev,
                       "state": state, "error": error}),
            );
        };
        if !safe_name(&c.plugin, false) || !safe_name(&c.file, true) || !safe_name(&c.id, false) {
            set("failed", "bad plugin or file name".into());
            out.push(format!("config {}: bad plugin or file name", c.id));
            continue;
        }
        let digest = edgeslotd::sha256::hex(&edgeslotd::sha256::digest(content.as_bytes()));
        let signed = key.as_deref().is_some_and(|k| {
            sign::verify_config(
                k,
                &c.signature,
                &c.id,
                &c.plugin,
                &c.file,
                c.rev,
                content.as_bytes(),
            )
        });
        if want.server_key.is_some() && key.as_deref() != want.server_key.as_deref() {
            set("failed", "the server key changed: not trusted".into());
            out.push(format!("config {}: refused, the server key changed", c.id));
            continue;
        }
        if !signed || digest != c.sha256 {
            set("failed", "bad signature".into());
            out.push(format!(
                "config {} rev {}: refused, bad signature",
                c.id, c.rev
            ));
            continue;
        }
        let slot = root.join(&c.plugin);
        if !slot.is_dir() {
            set("waiting", format!("{} is not installed", c.plugin));
            continue;
        }
        match write_config(&slot, &c.file, content.as_bytes()) {
            Ok(()) => {
                set("applied", String::new());
                touched.insert(c.plugin.clone());
                out.push(format!(
                    "config {}/{} rev {} applied",
                    c.plugin, c.file, c.rev
                ));
            }
            Err(e) => {
                // A full or read-only disk passes: tried again each round.
                let full = edgeslotd::install::disk_error(&e.to_string(), &slot);
                set(if full { "waiting" } else { "failed" }, e.to_string());
                out.push(format!("config {}/{}: {e}", c.plugin, c.file));
            }
        }
    }
    for plugin in &touched {
        let mut lines: Vec<String> = states
            .iter()
            .filter(|(_, v)| v["plugin"] == plugin.as_str() && v["state"] == "applied")
            .map(|(id, v)| format!("{id} {} {}\n", v["file"].as_str().unwrap_or(""), v["rev"]))
            .collect();
        lines.sort();
        if let Err(e) = write_atomic(
            &root.join(plugin).join(CONFIG_STAMP),
            lines.concat().as_bytes(),
        ) {
            // Without the stamp the plugin is not restarted with the new
            // files: not applied yet, so it is all done again next round.
            for (_, v) in states
                .iter_mut()
                .filter(|(_, v)| v["plugin"] == plugin.as_str() && v["state"] == "applied")
            {
                v["state"] = json!("waiting");
                v["error"] = json!(e);
            }
            out.push(e);
        }
    }
    let _ = fs::create_dir_all(cache);
    if let Err(e) = write_private(
        &cache.join(CONFIGS_FILE),
        serde_json::to_vec_pretty(&states)
            .unwrap_or_default()
            .as_slice(),
    ) {
        out.push(e);
    }
    out
}

pub struct Fleet {
    base: Url,
    key: Signer,
    cache: PathBuf,
    enroll_token: Option<String>,
    name: String,
    pub id: Option<String>,
    /// The server's time and when it was learned, once this device's clock
    /// was found wrong: a board without a battery clock and without NTP.
    clock: std::sync::Mutex<Option<(u64, std::time::Instant)>>,
}

fn unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// 24 random hex digits, unique per request (the server's replay guard).
fn nonce() -> String {
    let mut b = [0u8; 12];
    if let Ok(mut f) = fs::File::open("/dev/urandom") {
        let _ = std::io::Read::read_exact(&mut f, &mut b);
    }
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Loads the device key, making it on the first run (mode 600).
pub fn device_key(path: &Path) -> Result<Signer, String> {
    if !path.exists() {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        sign::keygen(&path.with_extension(""), "edgeslot device key")?;
    }
    Signer::load(path)
}

impl Fleet {
    pub fn new(
        url: &str,
        key: &Path,
        cache: &Path,
        enroll_token: Option<String>,
        name: &str,
    ) -> Result<Fleet, String> {
        let base = Url::parse(&if url.ends_with('/') {
            url.to_string()
        } else {
            format!("{url}/")
        })?;
        let key = device_key(key)?;
        let id = fs::read_to_string(cache.join(ID_FILE))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        Ok(Fleet {
            base,
            key,
            cache: cache.to_path_buf(),
            enroll_token,
            name: name.to_string(),
            id,
            clock: Default::default(),
        })
    }

    /// The time to put on a request: the system's, or the server's once it
    /// refused the system's. The system clock itself is left alone.
    fn time(&self) -> u64 {
        match *self.clock.lock().unwrap_or_else(|p| p.into_inner()) {
            Some((t, at)) => t + at.elapsed().as_secs(),
            None => unix(),
        }
    }

    /// A signed request the server refuses for its time (401 `clock`) is
    /// sent once more with the server's: its answer names it, signed for
    /// this device and this request by the key pinned at enrollment.
    fn post(&self, path: &str, body: &[u8], signed: bool) -> Result<(u16, Value), String> {
        let url = self.base.join(path.trim_start_matches('/'))?;
        let mut again = signed;
        loop {
            let mut h = vec![("Content-Type".to_string(), "application/json".to_string())];
            let nonce = nonce();
            if let (true, Some(id)) = (signed, &self.id) {
                let t = self.time();
                // The server signs over the path it sees: the base URL's path
                // (a reverse proxy prefix) is part of it.
                let sig = self.key.sign_request("POST", &url.path, t, &nonce, body);
                h.push(("X-Edgeslot-Device".into(), id.clone()));
                h.push(("X-Edgeslot-Time".into(), t.to_string()));
                h.push(("X-Edgeslot-Nonce".into(), nonce.clone()));
                h.push(("X-Edgeslot-Signature".into(), sig));
            }
            let mut out = Capped {
                buf: Vec::new(),
                max: MAX_ANSWER,
            };
            let reply = http::request("POST", &url, &h, Some(body), &mut out)
                .map_err(|e| format!("{}: {e}", url.to_url_string()))?;
            if reply.status == 401 && again {
                again = false;
                if self.learn_time(&reply, &nonce) {
                    continue;
                }
            }
            let v = serde_json::from_slice(&out.buf).unwrap_or(Value::Null);
            return Ok((reply.status, v));
        }
    }

    /// The heartbeat with its previews' times (file times, so this device's
    /// clock) moved to the server's when that is known to differ.
    fn in_server_time(&self, body: &Value) -> Value {
        let mut body = body.clone();
        let (mine, theirs) = (unix(), self.time());
        if mine != theirs {
            for p in body["preview"].as_object_mut().into_iter().flatten() {
                if let Some(t) = p.1["time"].as_u64() {
                    p.1["time"] = json!((theirs + t).saturating_sub(mine).min(theirs));
                }
            }
        }
        body
    }

    /// Takes the server's time from a refusal, if its signature holds.
    fn learn_time(&self, reply: &http::Reply, nonce: &str) -> bool {
        let (Some(id), Some(t), Some(sig)) = (
            &self.id,
            reply
                .header("x-edgeslot-time")
                .and_then(|t| t.parse::<u64>().ok()),
            reply.header("x-edgeslot-time-signature"),
        ) else {
            return false;
        };
        let known = trusted_server_key(&self.cache, None)
            .is_some_and(|k| sign::verify_time(&k, sig, id, nonce, t));
        if !known {
            eprintln!("agent: fleet: the server's time is not signed by its known key: not used");
            return false;
        }
        let mine = unix();
        eprintln!(
            "agent: fleet: this device's clock is {} s {} the server's: requests carry the server's time",
            mine.abs_diff(t),
            if mine < t { "behind" } else { "ahead of" },
        );
        *self.clock.lock().unwrap_or_else(|p| p.into_inner()) =
            Some((t, std::time::Instant::now()));
        true
    }

    /// Carries out the remote actions (once each: results are kept in the
    /// cache) and reports them, signed. Returns lines for the log.
    pub fn run_actions(&self, reqs: &[ActionRequest], root: &Path, cache: &Path) -> Vec<String> {
        let Some(id) = &self.id else { return vec![] };
        if reqs.is_empty() {
            return vec![];
        }
        let file = cache.join(ACTIONS_FILE);
        let mut done: Vec<Value> = fs::read(&file)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let mut out = Vec::new();
        let mut results = Vec::new();
        for r in reqs {
            if let Some(prev) = done.iter().find(|d| d["id"] == r.id.as_str()) {
                results.push(prev.clone());
                continue;
            }
            let (ok, text) = match r.action.as_str() {
                "restart-plugin" => restart_plugin(root, &r.plugin, &r.id, RESTART_WAIT),
                other => (false, format!("unknown action {other}")),
            };
            out.push(format!("action {} {} {}: {text}", r.id, r.action, r.plugin));
            let v =
                json!({"id": r.id, "state": if ok { "done" } else { "failed" }, "result": text});
            done.push(v.clone());
            results.push(v);
        }
        let keep = done.len().saturating_sub(50);
        done.drain(..keep);
        if let Err(e) = write_atomic(&file, &serde_json::to_vec(&done).unwrap_or_default()) {
            out.push(e);
        }
        let body = json!({ "results": results }).to_string();
        match self.post(
            &format!("api/v1/devices/{id}/actions/result"),
            body.as_bytes(),
            true,
        ) {
            Ok((200, _)) => {}
            Ok((s, _)) => out.push(format!("action report: http {s}")),
            Err(e) => out.push(format!("action report: {e}")),
        }
        out
    }

    /// Uploads the asked-for plugin logs, again every few seconds while
    /// the server keeps asking, until `until`.
    pub fn follow_logs(
        &self,
        mut reqs: Vec<LogRequest>,
        state_dir: &Path,
        until: std::time::Instant,
    ) -> Result<(), String> {
        let Some(id) = &self.id else { return Ok(()) };
        let path = format!("api/v1/devices/{id}/logs/upload");
        while !reqs.is_empty() {
            let items: Vec<Value> = reqs.iter().map(|r| read_log(state_dir, r)).collect();
            let body = json!({ "logs": items }).to_string();
            let (status, v) = self.post(&path, body.as_bytes(), true)?;
            if status != 200 {
                return Err(format!("upload: http {status}"));
            }
            reqs = log_requests(&v["logs"]);
            let wait =
                std::time::Duration::from_secs(v["every"].as_u64().unwrap_or(2).clamp(1, 10));
            if reqs.is_empty() || std::time::Instant::now() + wait >= until {
                break;
            }
            std::thread::sleep(wait);
        }
        Ok(())
    }

    /// Waits up to `secs` seconds for the server to have work for this
    /// device (`POST .../wait`): `Some(true)` woken, `Some(false)` nothing
    /// came, `None` the server has no such endpoint (an older one).
    pub fn wait(&self, secs: u64) -> Result<Option<bool>, String> {
        let Some(id) = &self.id else { return Ok(None) };
        let body = json!({ "timeout": secs }).to_string();
        let (status, v) = self.post(&format!("api/v1/devices/{id}/wait"), body.as_bytes(), true)?;
        match status {
            200 => Ok(Some(v["wake"] == true)),
            404 | 405 => Ok(None),
            s => Err(format!("wait: http {s}")),
        }
    }

    /// Enrolls with the enrollment token; keeps the id.
    pub fn enroll(&mut self, arch: &str, version: &str) -> Result<String, String> {
        let Some(token) = &self.enroll_token else {
            return Err("not enrolled: --enroll-token needed once".into());
        };
        let body = json!({"token": token, "public_key": self.key.public_hex(),
                          "name": self.name, "arch": arch, "version": version});
        let (status, v) = self.post("api/v1/enroll", body.to_string().as_bytes(), false)?;
        if !(200..300).contains(&status) {
            return Err(format!("enroll: http {status} {}", v["error"]["message"]));
        }
        let id = v["device"]
            .as_str()
            .ok_or("enroll: no device id")?
            .to_string();
        fs::create_dir_all(&self.cache).map_err(|e| e.to_string())?;
        write_atomic(&self.cache.join(ID_FILE), format!("{id}\n").as_bytes())?;
        trusted_server_key(&self.cache, v["server_key"].as_str());
        self.id = Some(id.clone());
        Ok(id)
    }

    /// Sends one heartbeat (enrolling first when needed, and again when
    /// the server forgot the device) and returns the desired state. When
    /// the server cannot be reached the last desired state is returned
    /// with the error.
    pub fn heartbeat(&mut self, body: &Value) -> (Desired, Option<String>) {
        let cache = self.cache.clone();
        let last = move || {
            let v: Value = fs::read(cache.join(DESIRED_FILE))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or(Value::Null);
            Desired::from_answer(&v)
        };
        let arch = body["arch"].as_str().unwrap_or("").to_string();
        let version = body["version"].as_str().unwrap_or("").to_string();
        let r = (|| {
            if self.id.is_none() {
                self.enroll(&arch, &version)?;
            }
            let id = self.id.clone().unwrap_or_default();
            let text = self.in_server_time(body).to_string();
            let path = format!("api/v1/devices/{id}/heartbeat");
            // Only 2xx bodies come back (http::request): a 404 here is
            // the server not knowing this device (docs/FLEET.md).
            let (mut status, mut v) = self.post(&path, text.as_bytes(), true)?;
            if status == 404 && self.enroll_token.is_some() {
                self.id = None;
                let id = self.enroll(&arch, &version)?;
                let path = format!("api/v1/devices/{id}/heartbeat");
                (status, v) = self.post(&path, text.as_bytes(), true)?;
            }
            if status != 200 {
                return Err(format!(
                    "heartbeat: http {status} {}",
                    v["error"]["message"].as_str().unwrap_or("")
                ));
            }
            // It holds configuration content: owner only.
            let _ = write_private(
                &self.cache.join(DESIRED_FILE),
                serde_json::to_vec(&v).unwrap_or_default().as_slice(),
            );
            Ok(Desired::from_answer(&v))
        })();
        match r {
            Ok(d) => (d, None),
            Err(e) => (last(), Some(e)),
        }
    }
}

/// Seconds since boot.
pub fn uptime() -> u64 {
    fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split('.').next()?.parse().ok())
        .unwrap_or(0)
}

/// (total, available) memory in kB.
pub fn memory() -> (u64, u64) {
    let text = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let get = |k: &str| {
        text.lines()
            .find(|l| l.starts_with(k))
            .and_then(|l| l.split_whitespace().nth(1)?.parse().ok())
            .unwrap_or(0)
    };
    (get("MemTotal:"), get("MemAvailable:"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn dir(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("es-agent-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Dir(d)
    }
    fn mode(p: &Path) -> u32 {
        fs::symlink_metadata(p).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn configuration_content_is_kept_from_other_users() {
        let d = dir("private");
        let slot = d.0.join("meter");
        fs::create_dir_all(slot.join(CONFIG_DIR)).unwrap();
        // A folder from an older agent, open to everyone, is tightened.
        fs::set_permissions(slot.join(CONFIG_DIR), fs::Permissions::from_mode(0o755)).unwrap();
        write_config(&slot, "meter.toml", b"password = \"x\"\n").unwrap();
        assert_eq!(mode(&slot.join(CONFIG_DIR)), 0o750);
        assert_eq!(mode(&slot.join(CONFIG_DIR).join("meter.toml")), 0o640);
        assert_eq!(
            fs::read(slot.join(CONFIG_DIR).join("meter.toml")).unwrap(),
            b"password = \"x\"\n"
        );
        // A link in place of the folder is not written through.
        let other = d.0.join("other");
        fs::create_dir_all(other.join("elsewhere")).unwrap();
        std::os::unix::fs::symlink(other.join("elsewhere"), other.join(CONFIG_DIR)).unwrap();
        assert!(write_config(&other, "a.toml", b"x").is_err());
        assert!(!other.join("elsewhere").join("a.toml").exists());
        // The cache files that may hold content are the owner's alone.
        write_private(&d.0.join(DESIRED_FILE), b"{}").unwrap();
        assert_eq!(mode(&d.0.join(DESIRED_FILE)), 0o600);
    }

    #[test]
    fn a_huge_answer_is_cut_off() {
        use std::io::Write;
        let mut c = Capped {
            buf: Vec::new(),
            max: 10,
        };
        assert!(c.write_all(b"12345").is_ok());
        assert!(c.write_all(b"123456").is_err());
        assert_eq!(c.buf.len(), 5);
    }

    #[test]
    fn a_plugin_log_that_is_a_link_or_a_fifo_is_not_read() {
        let d = dir("log");
        let secret = d.0.join("secret");
        fs::write(&secret, "root only\n").unwrap();
        fs::create_dir_all(d.0.join("meter")).unwrap();
        std::os::unix::fs::symlink(&secret, d.0.join("meter/plugin.log")).unwrap();
        let r = LogRequest {
            plugin: "meter".into(),
            offset: None,
            lines: 10,
        };
        let v = read_log(&d.0, &r);
        assert!(v["error"].is_string() && v["data"].is_null(), "{v}");
        fs::create_dir_all(d.0.join("pump")).unwrap();
        let ok = std::process::Command::new("mkfifo")
            .arg(d.0.join("pump/plugin.log"))
            .status()
            .is_ok_and(|s| s.success());
        if ok {
            let r = LogRequest {
                plugin: "pump".into(),
                ..r
            };
            // Returns at once (O_NONBLOCK), with an error.
            assert!(read_log(&d.0, &r)["error"].is_string());
        }
        fs::create_dir_all(d.0.join("ok")).unwrap();
        fs::write(d.0.join("ok/plugin.log"), "a\nb\n").unwrap();
        let r = LogRequest {
            plugin: "ok".into(),
            offset: None,
            lines: 10,
        };
        assert_eq!(read_log(&d.0, &r)["data"], "a\nb\n");
    }

    #[test]
    fn a_pinned_server_key_is_not_replaced_by_the_first_answer() {
        let d = dir("pin");
        let (a, b) = ("a".repeat(64), "b".repeat(64));
        assert!(pin_server_key(&d.0, "short").is_err());
        pin_server_key(&d.0, &a).unwrap();
        pin_server_key(&d.0, &a.to_uppercase()).unwrap();
        assert!(pin_server_key(&d.0, &b).is_err());
        assert_eq!(trusted_server_key(&d.0, Some(&b)), Some(a));
    }

    #[test]
    fn plain_http_to_another_machine_is_warned_about() {
        assert!(plain_http_warning("https://fleet.example", false).is_none());
        assert!(plain_http_warning("http://127.0.0.1:8640", false).is_none());
        assert!(plain_http_warning("http://localhost/", false).is_none());
        assert!(plain_http_warning("http://[::1]:8640", false).is_none());
        let w = plain_http_warning("http://10.0.0.5:8640/", false).unwrap();
        assert!(w.contains("--server-key"), "{w}");
        assert!(!plain_http_warning("http://fleet:8640", true)
            .unwrap()
            .contains("--server-key"));
    }

    /// Random answers from a hostile server: no panic, nothing written
    /// outside the slots and the cache, no action but the known one.
    /// A server that refuses the first request of each round for its time,
    /// naming `ahead` seconds more than ours, signed by `signer`. Answers
    /// the times and the preview times it saw.
    fn clock_server(signer: Signer, ahead: u64, requests: usize) -> (String, SeenTimes) {
        use std::io::{BufRead, BufReader, Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let t = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for _ in 0..requests {
                let (s, _) = l.accept().unwrap();
                let mut r = BufReader::new(s.try_clone().unwrap());
                let (mut time, mut nonce, mut len) = (0u64, String::new(), 0usize);
                loop {
                    let mut line = String::new();
                    r.read_line(&mut line).unwrap();
                    let Some((k, v)) = line.trim().split_once(": ") else {
                        if line.trim().is_empty() {
                            break;
                        }
                        continue;
                    };
                    match k.to_ascii_lowercase().as_str() {
                        "x-edgeslot-time" => time = v.parse().unwrap(),
                        "x-edgeslot-nonce" => nonce = v.to_string(),
                        "content-length" => len = v.parse().unwrap(),
                        _ => {}
                    }
                }
                let mut body = vec![0; len];
                r.read_exact(&mut body).unwrap();
                let v: Value = serde_json::from_slice(&body).unwrap();
                seen.push((time, v["preview"]["m"]["time"].as_u64().unwrap_or(0)));
                let now = unix() + ahead;
                let answer = if time.abs_diff(now) > 300 {
                    let sig = signer.sign_time("d1", &nonce, now);
                    format!("HTTP/1.1 401 x\r\nX-Edgeslot-Time: {now}\r\nX-Edgeslot-Time-Signature: {sig}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                } else {
                    "HTTP/1.1 200 x\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}".to_string()
                };
                (&s).write_all(answer.as_bytes()).unwrap();
            }
            seen
        });
        (url, t)
    }

    type SeenTimes = std::thread::JoinHandle<Vec<(u64, u64)>>;

    #[test]
    fn a_wrong_clock_takes_the_servers_signed_time() {
        const AHEAD: u64 = 1_000_000_000; // the board woke in the past
        let d = dir("clock");
        let key = |n: &str| Signer::load(&sign::keygen(&d.0.join(n), "").unwrap().0).unwrap();
        let server = key("server");
        pin_server_key(&d.0, &server.public_hex()).unwrap();
        fs::write(d.0.join(ID_FILE), "d1\n").unwrap();
        let open = |url: &str| Fleet::new(url, &d.0.join("device.key"), &d.0, None, "x").unwrap();
        let written = unix() - 5;
        let body = json!({"preview": {"m": {"values": {"v": 1}, "time": written}}});

        let (url, seen) = clock_server(server, AHEAD, 3);
        let mut f = open(&url);
        assert_eq!(f.heartbeat(&body).1, None, "refused, then sent again");
        assert_eq!(f.heartbeat(&body).1, None, "at once with the right time");
        let seen = seen.join().unwrap();
        assert!(
            seen[0].0 < seen[1].0 && seen[1].0.abs_diff(seen[2].0) < 30,
            "{seen:?}"
        );
        assert!(seen[2].1.abs_diff(written + AHEAD) <= 2, "{seen:?}");

        // Another key's time is not believed: one refusal, no second try.
        let (url, seen) = clock_server(key("other"), AHEAD, 1);
        let mut f = open(&url);
        assert!(f.heartbeat(&body).1.unwrap().contains("401"));
        assert_eq!(seen.join().unwrap().len(), 1);
        assert!(f.clock.lock().unwrap().is_none());
    }

    #[test]
    fn hostile_answers_do_no_harm() {
        let d = dir("fuzz");
        let (root, cache) = (d.0.join("slots"), d.0.join("cache"));
        fs::create_dir_all(root.join("meter")).unwrap();
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut rnd = move |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n.max(1)
        };
        const WORDS: [&str; 12] = [
            "meter",
            "..",
            "../x",
            "/etc/passwd",
            ".config",
            "a/b",
            "",
            "restart-plugin",
            "meter.toml",
            "x\u{0}y",
            "ÿ",
            "plugin.log",
        ];
        fn value(r: &mut dyn FnMut(u64) -> u64, depth: u32) -> Value {
            match r(if depth > 3 { 5 } else { 7 }) {
                0 => Value::Null,
                1 => json!(r(3) == 0),
                2 => json!(r(u64::MAX) as i64 - (1 << 40)),
                3 | 4 => json!(WORDS[r(WORDS.len() as u64) as usize].repeat(1 + r(3) as usize)),
                5 => Value::Array((0..r(5)).map(|_| value(r, depth + 1)).collect()),
                _ => {
                    let keys = [
                        "id",
                        "plugin",
                        "file",
                        "rev",
                        "content",
                        "sha256",
                        "signature",
                        "action",
                        "offset",
                        "lines",
                    ];
                    let mut m = serde_json::Map::new();
                    for _ in 0..r(6) {
                        m.insert(
                            keys[r(keys.len() as u64) as usize].into(),
                            value(r, depth + 1),
                        );
                    }
                    Value::Object(m)
                }
            }
        }
        for _ in 0..3000 {
            let mut v = json!({});
            for k in [
                "channel",
                "pins",
                "configs",
                "server_key",
                "logs",
                "actions",
            ] {
                if rnd(2) == 0 {
                    v[k] = value(&mut rnd, 0);
                }
            }
            let want = Desired::from_answer(&v);
            assert!(want.logs.len() <= 8 && want.actions.len() <= 16);
            assert!(want.actions.iter().all(|a| safe_name(&a.id, false)));
            for l in &want.logs {
                let _ = read_log(&root, l);
            }
            apply_configs(&cache, &root, &want);
        }
        // Now signed by the trusted key, with hostile names: only safe
        // names land, and only in the slot's own .config folder.
        fs::create_dir_all(d.0.join("keys")).unwrap();
        let (k, _) = sign::keygen(&d.0.join("keys").join("server"), "t").unwrap();
        let key = Signer::load(&k).unwrap();
        fs::remove_dir_all(d.0.join("keys")).unwrap();
        pin_server_key(&cache, &key.public_hex()).unwrap();
        for i in 0..2000u64 {
            let pick = |r: &mut dyn FnMut(u64) -> u64| {
                WORDS[r(WORDS.len() as u64) as usize].repeat(1 + r(2) as usize)
            };
            let (id, plugin, file) = if i % 4 == 0 {
                // Every fourth one is good: the folder must take it.
                (
                    "meter".to_string(),
                    "meter".to_string(),
                    "meter.toml".to_string(),
                )
            } else {
                (pick(&mut rnd), pick(&mut rnd), pick(&mut rnd))
            };
            let content = format!("rev {i}\n");
            let item = ConfigItem {
                sha256: edgeslotd::sha256::hex(&edgeslotd::sha256::digest(content.as_bytes())),
                signature: key.sign_config(&id, &plugin, &file, i + 1, content.as_bytes()),
                content: Some(content),
                id,
                plugin,
                file,
                rev: i + 1,
            };
            let want = Desired {
                configs: vec![item],
                server_key: Some(key.public_hex()),
                ..Default::default()
            };
            apply_configs(&cache, &root, &want);
        }
        for e in fs::read_dir(root.join("meter").join(CONFIG_DIR))
            .unwrap()
            .flatten()
        {
            let n = e.file_name().to_string_lossy().into_owned();
            assert!(safe_name(&n, true), "{n}");
            assert_eq!(mode(&e.path()), 0o640);
        }
        assert!(root
            .join("meter")
            .join(CONFIG_DIR)
            .join("meter.toml")
            .exists());
        // Nothing but the cache's own files appeared.
        let mut seen = Vec::new();
        for e in fs::read_dir(&d.0).unwrap().flatten() {
            seen.push(e.file_name().to_string_lossy().into_owned());
        }
        seen.sort();
        assert_eq!(seen, ["cache", "slots"]);
        let slot: Vec<String> = fs::read_dir(root.join("meter"))
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert!(
            slot.iter().all(|n| n == CONFIG_DIR || n == CONFIG_STAMP),
            "{slot:?}"
        );
    }
}
