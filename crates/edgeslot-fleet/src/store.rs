//! Persistent state: one JSON file per record under `<data>/<kind>/<id>.json`
//! (D-138), loaded into memory at start, written atomically (temporary file,
//! fsync, rename) on every change, plus an append-only event log
//! (`<data>/events.jsonl`) of which the newest entries stay in memory.
//!
//! Every change goes through [`Store::update`] under one lock, so the files
//! and the memory always agree and writes never interleave.

use std::collections::{BTreeMap, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// Events kept in memory (the file keeps all of them).
pub const EVENTS_IN_MEMORY: usize = 5000;
/// The event log file; when it grows past [`EVENTS_MAX_BYTES`] it becomes
/// `events.1.jsonl` (older ones move up, the oldest past
/// [`EVENTS_KEEP`] is removed).
pub const EVENTS_FILE: &str = "events.jsonl";
pub const EVENTS_MAX_BYTES: u64 = 8 * 1024 * 1024;
pub const EVENTS_KEEP: usize = 4;

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// `n` random bytes from the kernel.
pub fn random(n: usize) -> Vec<u8> {
    let mut b = vec![0; n];
    let mut f = File::open("/dev/urandom").expect("/dev/urandom");
    std::io::Read::read_exact(&mut f, &mut b).expect("/dev/urandom");
    b
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// A record id: lower-case letters, digits, `-` and `_`, 1–64 characters
/// (it becomes a file name).
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-' || c == b'_')
}

/// An operator API token; only its SHA-256 is stored.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Token {
    pub id: String,
    pub name: String,
    pub sha256: String,
    pub created: u64,
    #[serde(default)]
    pub last_used: u64,
    /// Tokens made before roles existed are admin tokens.
    #[serde(default)]
    pub role: crate::users::Role,
    /// Devices it reaches (faz-29/03); empty: the whole fleet.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub scope: crate::scope::Scope,
    /// When it stops working (faz-30/03); 0: never.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub expires: u64,
    /// When its secret was last replaced; 0: never.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rotated: u64,
    /// The secret a rotation replaced, in its grace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous: Option<crate::tokens::Previous>,
    /// Its expiry has been logged.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub expired_noted: bool,
}

fn is_zero(v: &u64) -> bool {
    *v == 0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Event {
    pub time: u64,
    /// e.g. `server.start`, `token.create`, `device.enroll`, `device.offline`.
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub device: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub actor: String,
    pub message: String,
    /// The SHA-256 (hex) of the line before it in the log, as written
    /// (faz-26/04): a changed or removed line breaks the chain. Empty in
    /// lines from before the chain.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub prev: String,
    /// The devices of a change to many at once (`device.bulk`,
    /// faz-31/04): one line for all of them, in the chain like the rest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<String>,
    /// What an import changed on each device (faz-32/03): by device id,
    /// each changed label key and its value before and after (null: not
    /// set). In the chain like the rest.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub changes: Changes,
}

/// By device id, label key: [before, after].
pub type Changes = BTreeMap<String, BTreeMap<String, [Option<String>; 2]>>;

impl Event {
    /// Whether the event is about this device: its own, or one of a
    /// bulk change's.
    pub fn about(&self, id: &str) -> bool {
        self.device == id || self.devices.iter().any(|d| d == id)
    }
}

/// Lets devices join: made by an operator, only its SHA-256 is stored.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EnrollToken {
    pub id: String,
    pub name: String,
    pub sha256: String,
    /// Labels every device enrolled with it starts with.
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    pub created: u64,
    #[serde(default)]
    pub created_by: String,
    /// Unix time; 0: never.
    #[serde(default)]
    pub expires: u64,
    /// Enrollments left; `None`: unlimited.
    #[serde(default)]
    pub uses_left: Option<u32>,
    #[serde(default)]
    pub used: u32,
}

/// One enrolled board. `status` is its last heartbeat body.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
    /// Ed25519 public key, hex.
    pub public_key: String,
    #[serde(default)]
    pub arch: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    pub enrolled: u64,
    #[serde(default)]
    pub enroll_token: String,
    #[serde(default)]
    pub revoked: bool,
    #[serde(default)]
    pub last_seen: u64,
    /// Seconds between heartbeats, as the device reports it.
    #[serde(default)]
    pub every: u64,
    /// Desired state: the repository channel ...
    #[serde(default = "stable")]
    pub channel: String,
    /// ... and plugin versions pinned by an operator.
    #[serde(default)]
    pub pins: BTreeMap<String, String>,
    #[serde(default)]
    pub status: serde_json::Value,
    /// Per templated config set, what the device was last given
    /// (faz-31/02).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fills: BTreeMap<String, crate::fill::Fill>,
}

fn stable() -> String {
    "stable".into()
}

/// What only memory keeps about a device between disk writes.
#[derive(Debug, Clone, Default)]
pub struct Live {
    pub last_seen: u64,
    pub online: bool,
    pub written: u64,
}

#[derive(Debug, Default)]
pub struct Data {
    /// The SHA-256 of the last event line written (the next one's `prev`).
    pub last_event: String,
    /// Lines in the kept event files (faz-27/04: the count an anchor signs).
    pub event_lines: u64,
    pub tokens: BTreeMap<String, Token>,
    pub users: BTreeMap<String, crate::users::User>,
    pub enroll: BTreeMap<String, EnrollToken>,
    pub devices: BTreeMap<String, Device>,
    pub rollouts: BTreeMap<String, crate::rollouts::Rollout>,
    pub configs: BTreeMap<String, crate::configs::ConfigSet>,
    pub alert_rules: BTreeMap<String, crate::alerts::AlertRule>,
    pub alerts: BTreeMap<String, crate::alerts::Alert>,
    pub actions: BTreeMap<String, crate::actions::Action>,
    pub bulks: BTreeMap<String, crate::actions::Bulk>,
    pub windows: BTreeMap<String, crate::windows::Window>,
    pub live: BTreeMap<String, Live>,
    /// Device request signatures seen recently (replay guard) → time.
    pub seen: BTreeMap<String, u64>,
    /// When `seen` was last pruned (once a second, not per request).
    pub seen_pruned: u64,
    pub events: VecDeque<Event>,
    /// Size at which the event log rotates; 0: [`EVENTS_MAX_BYTES`].
    pub events_max: u64,
    /// Fleet counts sampled by the server's tick, newest last (memory only).
    pub history: VecDeque<Sample>,
    /// Daily availability per site (faz-32/02).
    pub daily: crate::daily::Daily,
    /// Frozen monthly site reports by `sites-YYYY-MM` (faz-33/02).
    pub reports: BTreeMap<String, crate::monthly::Frozen>,
    /// Each device's last days (faz-33/03).
    pub dev_days: crate::devdays::DevMap,
}

/// One point of the dashboard's history.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Sample {
    pub time: u64,
    pub devices: u64,
    pub online: u64,
    pub problems: u64,
    /// The same counts per value of the label `serve --history-by` names
    /// (faz-30/01), by value; empty without it.
    #[serde(skip)]
    pub groups: Vec<GroupCount>,
}

/// One label value's counts in a [`Sample`]. The value is shared with the
/// sample before it (about 28 bytes a group).
#[derive(Debug, Clone, PartialEq)]
pub struct GroupCount {
    pub value: std::sync::Arc<str>,
    pub devices: u32,
    pub online: u32,
    pub problems: u32,
}

/// One kind of record and its folder.
pub trait Record: Serialize + DeserializeOwned {
    const KIND: &'static str;
    fn id(&self) -> &str;
    fn table(d: &mut Data) -> &mut BTreeMap<String, Self>;
}

impl Record for Token {
    const KIND: &'static str = "tokens";
    fn id(&self) -> &str {
        &self.id
    }
    fn table(d: &mut Data) -> &mut BTreeMap<String, Self> {
        &mut d.tokens
    }
}

impl Record for EnrollToken {
    const KIND: &'static str = "enroll";
    fn id(&self) -> &str {
        &self.id
    }
    fn table(d: &mut Data) -> &mut BTreeMap<String, Self> {
        &mut d.enroll
    }
}

impl Record for Device {
    const KIND: &'static str = "devices";
    fn id(&self) -> &str {
        &self.id
    }
    fn table(d: &mut Data) -> &mut BTreeMap<String, Self> {
        &mut d.devices
    }
}

impl Record for crate::rollouts::Rollout {
    const KIND: &'static str = "rollouts";
    fn id(&self) -> &str {
        &self.id
    }
    fn table(d: &mut Data) -> &mut BTreeMap<String, Self> {
        &mut d.rollouts
    }
}

impl Record for crate::windows::Window {
    const KIND: &'static str = "windows";
    fn id(&self) -> &str {
        &self.id
    }
    fn table(d: &mut Data) -> &mut BTreeMap<String, Self> {
        &mut d.windows
    }
}

impl Record for crate::configs::ConfigSet {
    const KIND: &'static str = "configs";
    fn id(&self) -> &str {
        &self.id
    }
    fn table(d: &mut Data) -> &mut BTreeMap<String, Self> {
        &mut d.configs
    }
}

/// The rotated event logs, oldest first, then the current one.
pub fn event_files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = (1..=EVENTS_KEEP)
        .rev()
        .map(|k| dir.join(format!("events.{k}.jsonl")))
        .collect();
    v.push(dir.join(EVENTS_FILE));
    v.into_iter().filter(|p| p.exists()).collect()
}

/// Rotates the event files; answers how many lines left with the oldest.
fn rotate(dir: &Path) -> std::io::Result<u64> {
    let old = dir.join(format!("events.{EVENTS_KEEP}.jsonl"));
    let gone = lines_in(&old);
    match fs::remove_file(&old) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    for k in (1..EVENTS_KEEP).rev() {
        let from = dir.join(format!("events.{k}.jsonl"));
        if from.exists() {
            fs::rename(&from, dir.join(format!("events.{}.jsonl", k + 1)))?;
        }
    }
    fs::rename(dir.join(EVENTS_FILE), dir.join("events.1.jsonl"))?;
    Ok(gone)
}

/// Non-empty lines in a file (0 when it is missing).
fn lines_in(p: &Path) -> u64 {
    fs::read(p)
        .map(|b| b.split(|c| *c == b'\n').filter(|l| !l.is_empty()).count() as u64)
        .unwrap_or(0)
}

pub struct Store {
    dir: PathBuf,
    data: Mutex<Data>,
    /// Called with (kind, id) for each record written, after the change
    /// (the lock released): the server wakes waiting devices with it.
    on_put: std::sync::OnceLock<Box<PutHook>>,
    /// When each kind was last reloaded from disk (see [`Store::reload`]).
    reloaded: Mutex<std::collections::HashMap<&'static str, std::time::Instant>>,
}

/// A kind is read from disk again at most this often: a miss on an unknown
/// token is cheap for anyone to send.
pub const RELOAD_EVERY: std::time::Duration = std::time::Duration::from_secs(1);

pub type PutHook = dyn Fn(&str, &str) + Send + Sync;

/// A change in progress: records written through it are on disk when the
/// call returns.
pub struct Tx<'a> {
    dir: &'a Path,
    pub data: MutexGuard<'a, Data>,
    touched: Vec<(&'static str, String)>,
}

pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    let r = (|| {
        let mut f = File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        fs::rename(&tmp, path)
    })();
    r.map_err(|e| format!("{}: {e}", path.display()))
}

fn load<T: Record>(dir: &Path, d: &mut Data) -> Result<(), String> {
    let kd = dir.join(T::KIND);
    fs::create_dir_all(&kd).map_err(|e| format!("{}: {e}", kd.display()))?;
    for e in fs::read_dir(&kd).map_err(|e| format!("{}: {e}", kd.display()))? {
        let p = e.map_err(|e| e.to_string())?.path();
        if p.extension().is_some_and(|x| x == "tmp") {
            // A write cut short: the record before it is still in place.
            let _ = fs::remove_file(&p);
            continue;
        }
        if p.extension().map_or(true, |x| x != "json") {
            continue;
        }
        let text = fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        let r: T = serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", p.display()))?;
        T::table(d).insert(r.id().to_string(), r);
    }
    Ok(())
}

impl Store {
    pub fn open(dir: &Path) -> Result<Store, String> {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let mut d = Data::default();
        load::<Token>(dir, &mut d)?;
        load::<crate::users::User>(dir, &mut d)?;
        load::<EnrollToken>(dir, &mut d)?;
        load::<Device>(dir, &mut d)?;
        load::<crate::rollouts::Rollout>(dir, &mut d)?;
        load::<crate::configs::ConfigSet>(dir, &mut d)?;
        load::<crate::alerts::AlertRule>(dir, &mut d)?;
        load::<crate::alerts::Alert>(dir, &mut d)?;
        load::<crate::actions::Action>(dir, &mut d)?;
        load::<crate::windows::Window>(dir, &mut d)?;
        load::<crate::actions::Bulk>(dir, &mut d)?;
        load::<crate::monthly::Frozen>(dir, &mut d)?;
        d.event_lines = event_files(dir).iter().map(|f| lines_in(f)).sum();
        // The chain goes on from the last line written, in whichever file.
        if let Some(f) = event_files(dir).last() {
            let text = fs::read_to_string(f).unwrap_or_default();
            if let Some(l) = text.lines().rev().find(|l| !l.is_empty()) {
                d.last_event = edgeslot_tool::audit::line_hash(l);
            }
        }
        let ev = dir.join(EVENTS_FILE);
        if let Ok(f) = File::open(&ev) {
            for line in BufReader::new(f).lines().map_while(Result::ok) {
                if let Ok(e) = serde_json::from_str::<Event>(&line) {
                    d.events.push_back(e);
                    if d.events.len() > EVENTS_IN_MEMORY {
                        d.events.pop_front();
                    }
                }
            }
        }
        Ok(Store {
            dir: dir.to_path_buf(),
            data: Mutex::new(d),
            on_put: Default::default(),
            reloaded: Default::default(),
        })
    }

    /// Every event still on disk (rotated logs included), oldest first,
    /// that `keep` accepts.
    pub fn all_events(&self, keep: impl Fn(&Event) -> bool) -> Vec<Event> {
        self.events_where(&[], keep)
    }

    /// [`Store::all_events`], parsing only the lines that contain one of
    /// `needles` as written (none: every line), so a search for a few kinds
    /// skips the rest without decoding them (faz-30/05). The files are
    /// opened under the lock and their lengths taken there; they are read
    /// after it, so writers do not wait for the read (a rotation renames a
    /// file but an open handle keeps it).
    pub fn events_where(&self, needles: &[&str], keep: impl Fn(&Event) -> bool) -> Vec<Event> {
        let files: Vec<(File, u64)> = {
            let _g = self.data.lock().unwrap_or_else(|p| p.into_inner());
            event_files(&self.dir)
                .iter()
                .filter_map(|p| {
                    let f = File::open(p).ok()?;
                    let len = f.metadata().ok()?.len();
                    Some((f, len))
                })
                .collect()
        };
        let mut out = Vec::new();
        for (f, len) in files {
            for line in BufReader::with_capacity(1 << 16, f.take(len))
                .lines()
                .map_while(Result::ok)
            {
                if !needles.is_empty() && !needles.iter().any(|n| line.contains(n)) {
                    continue;
                }
                if let Ok(e) = serde_json::from_str::<Event>(&line) {
                    if keep(&e) {
                        out.push(e);
                    }
                }
            }
        }
        out
    }

    /// The event log as written, every kept file oldest first, and its
    /// line count and last line's SHA-256 (faz-26/04). Under the lock: no
    /// line is written or file rotated meanwhile.
    pub fn event_log(&self) -> (Vec<u8>, u64, String) {
        let d = self.data.lock().unwrap_or_else(|p| p.into_inner());
        let mut out = Vec::new();
        for f in event_files(&self.dir) {
            if let Ok(b) = fs::read(&f) {
                out.extend_from_slice(&b);
                if !out.ends_with(b"\n") && !out.is_empty() {
                    out.push(b'\n');
                }
            }
        }
        let count = out.split(|b| *b == b'\n').filter(|l| !l.is_empty()).count() as u64;
        (out, count, d.last_event.clone())
    }

    /// The log's line count and last line's SHA-256, without reading it
    /// (faz-27/04).
    pub fn event_head(&self) -> (u64, String) {
        let d = self.data.lock().unwrap_or_else(|p| p.into_inner());
        (d.event_lines, d.last_event.clone())
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Loads one kind of record from disk again (records another process
    /// wrote, e.g. `edgeslot-fleet admin token` while the server runs).
    /// Reads one kind from disk again (records another process wrote, such
    /// as `admin token`), at most once per [`RELOAD_EVERY`]: `Ok(false)`
    /// when it was too soon. The read is under the lock, so a change made
    /// meanwhile (a token revoked) is never undone by an older read.
    pub fn reload<T: Record>(&self) -> Result<bool, String> {
        {
            let now = std::time::Instant::now();
            let mut r = self.reloaded.lock().unwrap_or_else(|p| p.into_inner());
            if r.get(T::KIND)
                .is_some_and(|t| now.duration_since(*t) < RELOAD_EVERY)
            {
                return Ok(false);
            }
            r.insert(T::KIND, now);
        }
        let mut d = self.data.lock().unwrap_or_else(|p| p.into_inner());
        let mut fresh = Data::default();
        load::<T>(&self.dir, &mut fresh)?;
        *T::table(&mut d) = std::mem::take(T::table(&mut fresh));
        Ok(true)
    }

    /// Reads under the lock.
    pub fn read<R>(&self, f: impl FnOnce(&Data) -> R) -> R {
        f(&self.data.lock().unwrap_or_else(|p| p.into_inner()))
    }

    /// Changes under the lock; `f` writes through the [`Tx`].
    pub fn update<R>(&self, f: impl FnOnce(&mut Tx) -> R) -> R {
        let mut tx = Tx {
            dir: &self.dir,
            data: self.data.lock().unwrap_or_else(|p| p.into_inner()),
            touched: Vec::new(),
        };
        let r = f(&mut tx);
        let touched = std::mem::take(&mut tx.touched);
        drop(tx);
        if let Some(hook) = self.on_put.get() {
            for (kind, id) in touched {
                hook(kind, &id);
            }
        }
        r
    }

    /// Sets the hook told about every record written (once).
    pub fn on_put(&self, hook: Box<PutHook>) {
        let _ = self.on_put.set(hook);
    }
}

/// The record kinds, as folder names.
pub const KINDS: [&str; 12] = [
    "tokens",
    "users",
    "enroll",
    "devices",
    "rollouts",
    "configs",
    "alert-rules",
    "alerts",
    "actions",
    "windows",
    "bulk-actions",
    "reports",
];

/// One member of a backup written to a spool file (faz-29/01): its name,
/// length and mode, and for a kind's records their count.
pub struct Spooled {
    pub name: String,
    pub len: u64,
    pub mode: u32,
    pub count: Option<usize>,
}

/// Counts what goes through to `w`.
struct Counted<'a> {
    w: &'a mut dyn Write,
    n: u64,
}

impl Write for Counted<'_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        let k = self.w.write(b)?;
        self.n += k as u64;
        Ok(k)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.w.flush()
    }
}

fn table_json<T: Record>(
    d: &mut Data,
    w: &mut dyn Write,
    out: &mut Vec<Spooled>,
) -> Result<(), String> {
    let mut c = Counted { w, n: 0 };
    serde_json::to_writer(&mut c, &*T::table(d)).map_err(|e| e.to_string())?;
    c.write_all(b"\n").map_err(|e| e.to_string())?;
    out.push(Spooled {
        name: format!("records/{}.json", T::KIND),
        len: c.n,
        mode: 0o600,
        count: Some(T::table(d).len()),
    });
    Ok(())
}

impl Store {
    /// A consistent copy of the state (faz-22/05), taken under the lock:
    /// each kind's records from memory as one `records/<kind>.json` (an
    /// object by id), the event logs and the server key, written one
    /// after another to `w` (faz-29/01: a spool file, not memory; some
    /// 100 MB at 20 000 devices). Devices appear with their latest
    /// heartbeat even when its record was not written yet (D-151).
    pub fn backup_spool(&self, w: &mut dyn Write) -> Result<Vec<Spooled>, String> {
        let mut out = Vec::new();
        // faz-30/05: one hold writes the small tables, takes the device
        // ids and opens the event files (their lengths fixed there; an
        // open handle survives a rotation's rename). The devices, most of
        // the bytes, follow a chunk a hold, so a heartbeat waits for one
        // chunk at most (whole: ~100 ms at 10 000 devices, x86).
        let mut small = Vec::new();
        let (ids, events) = {
            let mut g = self.data.lock().unwrap_or_else(|p| p.into_inner());
            let d = &mut *g;
            table_json::<Token>(d, &mut small, &mut out)?;
            table_json::<crate::users::User>(d, &mut small, &mut out)?;
            table_json::<EnrollToken>(d, &mut small, &mut out)?;
            let ids: Vec<String> = d.devices.keys().cloned().collect();
            out.push(Spooled {
                name: format!("records/{}.json", Device::KIND),
                len: 0,
                mode: 0o600,
                count: None,
            });
            table_json::<crate::rollouts::Rollout>(d, &mut small, &mut out)?;
            table_json::<crate::configs::ConfigSet>(d, &mut small, &mut out)?;
            table_json::<crate::alerts::AlertRule>(d, &mut small, &mut out)?;
            table_json::<crate::alerts::Alert>(d, &mut small, &mut out)?;
            table_json::<crate::actions::Action>(d, &mut small, &mut out)?;
            table_json::<crate::windows::Window>(d, &mut small, &mut out)?;
            table_json::<crate::actions::Bulk>(d, &mut small, &mut out)?;
            table_json::<crate::monthly::Frozen>(d, &mut small, &mut out)?;
            let mut events = Vec::new();
            for p in event_files(&self.dir) {
                let f = File::open(&p).map_err(|e| format!("{}: {e}", p.display()))?;
                let len = f
                    .metadata()
                    .map_err(|e| format!("{}: {e}", p.display()))?
                    .len();
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                events.push((name.to_string(), f, len));
            }
            (ids, events)
        };
        // The tables in their order, the devices in their place: the same
        // `{"id":{...},...}` as one `serde_json::to_writer` of the table.
        let mut at = 0usize;
        for s in out.iter_mut() {
            if s.name == format!("records/{}.json", Device::KIND) {
                let (len, count) = self.devices_json(&ids, w)?;
                s.len = len;
                s.count = Some(count);
            } else {
                let n = s.len as usize;
                w.write_all(&small[at..at + n]).map_err(|e| e.to_string())?;
                at += n;
            }
        }
        // The event logs as they were under the lock: later lines are
        // appended past `len` and not copied.
        for (name, f, len) in events {
            let got = std::io::copy(&mut (&f).take(len), w).map_err(|e| format!("{name}: {e}"))?;
            if got != len {
                return Err(format!("{name}: {got} of {len} bytes"));
            }
            out.push(Spooled {
                name,
                len,
                mode: 0o600,
                count: None,
            });
        }
        for (name, mode) in [("server.key", 0o600), ("server.pub", 0o644)] {
            match fs::read(self.dir.join(name)) {
                Ok(b) => {
                    w.write_all(&b).map_err(|e| format!("{name}: {e}"))?;
                    out.push(Spooled {
                        name: name.to_string(),
                        len: b.len() as u64,
                        mode,
                        count: None,
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("{name}: {e}")),
            }
        }
        Ok(out)
    }
}

impl Store {
    /// The devices of `ids` still enrolled, as a JSON object by id, a
    /// [`BACKUP_CHUNK`] a lock hold; answers its length and count.
    fn devices_json(&self, ids: &[String], w: &mut dyn Write) -> Result<(u64, usize), String> {
        let mut c = Counted { w, n: 0 };
        let mut count = 0;
        let mut buf = Vec::with_capacity(1 << 20);
        c.write_all(b"{").map_err(|e| e.to_string())?;
        for chunk in ids.chunks(BACKUP_CHUNK) {
            buf.clear();
            {
                let g = self.data.lock().unwrap_or_else(|p| p.into_inner());
                for id in chunk {
                    let Some(dev) = g.devices.get(id) else {
                        continue;
                    };
                    if count > 0 {
                        buf.push(b',');
                    }
                    serde_json::to_writer(&mut buf, id).map_err(|e| e.to_string())?;
                    buf.push(b':');
                    serde_json::to_writer(&mut buf, dev).map_err(|e| e.to_string())?;
                    count += 1;
                }
            }
            c.write_all(&buf).map_err(|e| e.to_string())?;
        }
        c.write_all(b"}\n").map_err(|e| e.to_string())?;
        Ok((c.n, count))
    }
}

/// Devices a backup writes under one hold of the store lock (faz-30/05):
/// ~2.5 ms at 256 (x86).
pub const BACKUP_CHUNK: usize = 256;

impl Tx<'_> {
    /// Writes a record to disk, then to memory.
    pub fn put<T: Record>(&mut self, r: T) -> Result<(), String> {
        let id = r.id().to_string();
        if !valid_id(&id) {
            return Err(format!("bad id {id:?}"));
        }
        let mut bytes = serde_json::to_vec_pretty(&r).map_err(|e| e.to_string())?;
        bytes.push(b'\n');
        write_atomic(&self.dir.join(T::KIND).join(format!("{id}.json")), &bytes)?;
        self.touched.push((T::KIND, id.clone()));
        T::table(&mut self.data).insert(id, r);
        Ok(())
    }

    pub fn remove<T: Record>(&mut self, id: &str) -> Result<Option<T>, String> {
        if !valid_id(id) {
            return Ok(None);
        }
        let p = self.dir.join(T::KIND).join(format!("{id}.json"));
        match fs::remove_file(&p) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{}: {e}", p.display())),
        }
        Ok(T::table(&mut self.data).remove(id))
    }

    /// Appends an event to the log file and to memory. A failed append is
    /// reported on stderr only: events must never block a change.
    pub fn event(&mut self, kind: &str, device: &str, actor: &str, message: impl Into<String>) {
        self.event_on(kind, device, actor, message, Vec::new());
    }

    /// An event about many devices at once (faz-31/04).
    pub fn event_on(
        &mut self,
        kind: &str,
        device: &str,
        actor: &str,
        message: impl Into<String>,
        devices: Vec<String>,
    ) {
        self.event_with(kind, device, actor, message, devices, Changes::new())
    }

    /// [`Tx::event_on`] with each device's label changes (faz-32/03).
    pub fn event_with(
        &mut self,
        kind: &str,
        device: &str,
        actor: &str,
        message: impl Into<String>,
        devices: Vec<String>,
        changes: Changes,
    ) {
        let e = Event {
            devices,
            changes,
            time: now(),
            kind: kind.into(),
            device: device.into(),
            actor: actor.into(),
            message: message.into(),
            // The first line of a new log starts the chain from zeros.
            prev: if self.data.last_event.is_empty() {
                "0".repeat(64)
            } else {
                self.data.last_event.clone()
            },
        };
        let p = self.dir.join(EVENTS_FILE);
        let line = serde_json::to_string(&e).unwrap_or_default();
        self.data.last_event = edgeslot_tool::audit::line_hash(&line);
        self.data.event_lines += 1;
        let line = line + "\n";
        let max = match self.data.events_max {
            0 => EVENTS_MAX_BYTES,
            m => m,
        };
        let r = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&p)
            .and_then(|mut f| {
                f.write_all(line.as_bytes())?;
                f.metadata()
            })
            .and_then(|m| {
                if m.len() > max {
                    let gone = rotate(self.dir)?;
                    self.data.event_lines = self.data.event_lines.saturating_sub(gone);
                    Ok(())
                } else {
                    Ok(())
                }
            });
        if let Err(err) = r {
            eprintln!("edgeslot-fleet: {}: {err}", p.display());
        }
        self.data.events.push_back(e);
        if self.data.events.len() > EVENTS_IN_MEMORY {
            self.data.events.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("es-fleet-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn records_and_events_survive_a_restart() {
        let d = tmp("reload");
        let s = Store::open(&d).unwrap();
        let t = Token {
            id: "t1".into(),
            name: "ops".into(),
            sha256: "ab".into(),
            created: 1,
            last_used: 0,
            role: Default::default(),
            scope: Default::default(),
            expires: 0,
            rotated: 0,
            previous: None,
            expired_noted: false,
        };
        s.update(|tx| {
            tx.put(t.clone()).unwrap();
            tx.put(Token {
                id: "t2".into(),
                ..t.clone()
            })
            .unwrap();
            tx.remove::<Token>("t2").unwrap();
            tx.event("token.create", "", "test", "made t1");
        });
        fs::write(d.join("tokens").join("t3.tmp"), "{half").unwrap();
        drop(s);
        let s = Store::open(&d).unwrap();
        s.read(|data| {
            assert_eq!(data.tokens.len(), 1);
            assert_eq!(data.tokens["t1"], t);
            assert_eq!(data.events.len(), 1);
            assert_eq!(data.events[0].kind, "token.create");
        });
        assert!(!d.join("tokens").join("t3.tmp").exists());
        fs::remove_dir_all(&d).unwrap();
    }

    /// Another process's token is picked up from disk, but a flood of
    /// misses reads the disk at most once per [`RELOAD_EVERY`], and a
    /// reload never brings back a token revoked meanwhile.
    #[test]
    fn reloads_are_throttled_and_never_undo_a_revoke() {
        let d = tmp("throttle");
        let s = Store::open(&d).unwrap();
        let other = Store::open(&d).unwrap();
        let t = Token {
            id: "t1".into(),
            name: "ops".into(),
            sha256: "ab".into(),
            created: 1,
            last_used: 0,
            role: Default::default(),
            scope: Default::default(),
            expires: 0,
            rotated: 0,
            previous: None,
            expired_noted: false,
        };
        other.update(|tx| tx.put(t.clone())).unwrap();
        assert_eq!(s.reload::<Token>(), Ok(true));
        assert!(s.read(|d| d.tokens.contains_key("t1")));
        assert_eq!(s.reload::<Token>(), Ok(false));
        // Revoked here while reloads keep coming: it stays revoked.
        let flood = std::thread::scope(|sc| {
            let h = sc.spawn(|| {
                let mut n = 0;
                for _ in 0..2000 {
                    n += usize::from(s.reload::<Token>().unwrap());
                }
                n
            });
            s.update(|tx| tx.remove::<Token>("t1")).unwrap();
            h.join().unwrap()
        });
        assert!(flood <= 1, "{flood} reloads");
        std::thread::sleep(RELOAD_EVERY);
        assert_eq!(s.reload::<Token>(), Ok(true));
        assert!(!s.read(|d| d.tokens.contains_key("t1")));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn ids_become_file_names_only_when_safe() {
        for ok in ["a", "dev-01", "x_9"] {
            assert!(valid_id(ok), "{ok}");
        }
        for bad in ["", "../x", "A", "a/b", ".", &"a".repeat(65)] {
            assert!(!valid_id(bad), "{bad}");
        }
        let d = tmp("ids");
        let s = Store::open(&d).unwrap();
        let r = s.update(|tx| {
            tx.put(Token {
                id: "../evil".into(),
                name: String::new(),
                sha256: String::new(),
                created: 0,
                last_used: 0,
                role: Default::default(),
                scope: Default::default(),
                expires: 0,
                rotated: 0,
                previous: None,
                expired_noted: false,
            })
        });
        assert!(r.is_err());
        fs::remove_dir_all(&d).unwrap();
    }
}
