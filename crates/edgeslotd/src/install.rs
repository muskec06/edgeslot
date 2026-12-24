//! Atomic install of `.slot` packages into versioned folders.
//!
//! Layout under the slot root (default /var/lib/edgeslot/slots):
//!
//! ```text
//! <root>/<name>/.edgeslot-slot      marker: this folder is managed here
//! <root>/<name>/<version>/          unpacked package (+ .edgeslot-sums)
//! <root>/<name>/current -> <version>
//! <root>/<name>/previous -> <version>   (the one before; for rollback)
//! ```
//!
//! A version folder appears only by `rename(2)` of a fully written and
//! fsynced temporary folder, and links change only by renaming a new link
//! over the old one, so after a crash at any point a slot is on the old or
//! the new version, never in between. [`recover`] removes leftovers
//! (temporary folders, half-made links, a first install that never got its
//! `current`) and old versions: only `current` and `previous` are kept.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::package;
use crate::sign::{self, Trust};

pub const DEFAULT_ROOT: &str = "/var/lib/edgeslot/slots";
pub const CURRENT: &str = "current";
pub const PREVIOUS: &str = "previous";
const MARKER: &str = ".edgeslot-slot";
/// The installed package's SHA256SUMS, to tell a reinstall from a clash.
const SUMS_FILE: &str = ".edgeslot-sums";
const TMP_PREFIX: &str = ".tmp-";
const NEW_SUFFIX: &str = ".new";

/// Result of an install.
#[derive(Debug)]
pub struct Installed {
    pub name: String,
    pub version: String,
    /// Architecture unpacked; `None` when the version was already there.
    pub arch: Option<String>,
    pub signer: String,
    /// The version `current` pointed to before, if any.
    pub previous: Option<String>,
}

/// Test hook: with `EDGESLOT_INSTALL_CRASH=<step>` the process SIGKILLs
/// itself at that step, to test that every step is crash safe.
fn crash_point(step: &str) {
    if std::env::var_os("EDGESLOT_INSTALL_CRASH").is_some_and(|s| s == step) {
        let _ =
            rustix::process::kill_process(rustix::process::getpid(), rustix::process::Signal::KILL);
    }
}

fn err(p: &Path, e: impl std::fmt::Display) -> String {
    format!("{}: {e}", p.display())
}

/// Space an install leaves to the plugins that are running.
pub const RESERVE: u64 = 1 << 20;
/// New files an install leaves room for, as far as it can tell.
pub const RESERVE_FILES: u64 = 32;

/// (free, total) bytes of the file system `path` is on; free is what a
/// program without privileges may use. None when it does not say.
pub fn disk_space(path: &Path) -> Option<(u64, u64)> {
    let s = rustix::fs::statvfs(path).ok()?;
    (s.f_blocks > 0).then(|| (s.f_bavail * s.f_frsize, s.f_blocks * s.f_frsize))
}

/// What else a file system says about itself: a disk with free bytes takes
/// no new file once its inodes are used up, and none at all when read-only.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DiskState {
    pub free: u64,
    pub total: u64,
    /// Inodes; 0 of 0 when the file system has no fixed number (btrfs).
    pub files_free: u64,
    pub files_total: u64,
    pub read_only: bool,
}

pub fn disk_state(path: &Path) -> Option<DiskState> {
    let s = rustix::fs::statvfs(path).ok()?;
    let ro = s.f_flag.contains(rustix::fs::StatVfsMountFlags::RDONLY) || emergency_read_only(path);
    (s.f_blocks > 0).then_some(DiskState {
        free: s.f_bavail * s.f_frsize,
        total: s.f_blocks * s.f_frsize,
        files_free: s.f_favail,
        files_total: s.f_files,
        read_only: ro,
    })
}

/// ext4 on newer kernels stops writing after an error without the
/// read-only flag `statvfs` shows; only the mount's options name it.
fn emergency_read_only(path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let (Ok(m), Ok(mounts)) = (
        fs::metadata(path),
        fs::read_to_string("/proc/self/mountinfo"),
    ) else {
        return false;
    };
    let dev = m.dev();
    let dev = format!("{}:{}", rustix::fs::major(dev), rustix::fs::minor(dev));
    mountinfo_emergency(&mounts, &dev)
}

/// `<id> <parent> <major:minor> <root> <point> <options> ... - <type>
/// <source> <options of the file system>`
fn mountinfo_emergency(mounts: &str, dev: &str) -> bool {
    mounts.lines().any(|l| {
        l.split(' ').nth(2) == Some(dev)
            && l.rsplit_once(" - ")
                .and_then(|(_, fs)| fs.split(' ').nth(2))
                .is_some_and(|o| o.split(',').any(|x| x == "emergency_ro"))
    })
}

/// Whether an error is the disk's and not the package's: it is full, or
/// `dir`'s file system went read-only. Tried again later. A read-only error
/// from a writable disk is something else (a plugin's own mounts).
pub fn disk_error(e: &str, dir: &Path) -> bool {
    no_space(e) || (e.contains("(os error 30)") && disk_state(dir).is_some_and(|d| d.read_only))
}

/// Refuses to write `need` bytes in folder `dir` when that would leave less
/// than [`RESERVE`]: an update that does not fit must not fill the disk
/// under the plugins either.
pub fn check_space(dir: &Path, need: u64) -> Result<(), String> {
    match disk_state(dir) {
        Some(d) if d.read_only => Err(format!(
            "{}: the disk is read-only (os error 30)",
            dir.display()
        )),
        Some(d) if d.free < need.saturating_add(RESERVE) => Err(format!(
            "{}: not enough space: {} KB needed, {} KB free",
            dir.display(),
            (need + RESERVE) / 1024,
            d.free / 1024
        )),
        Some(d) if d.files_total > 0 && d.files_free < RESERVE_FILES => Err(format!(
            "{}: not enough space: {} free inodes",
            dir.display(),
            d.files_free
        )),
        _ => Ok(()),
    }
}

/// Whether an error text says the disk (or a quota) is full: a state that
/// passes, unlike a broken package or configuration. Text, because most
/// errors here are strings; `(os error N)` is part of every OS error's.
pub fn no_space(e: &str) -> bool {
    ["(os error 28)", "(os error 122)", "not enough space"]
        .iter()
        .any(|m| e.contains(m))
}

/// fsyncs a folder: a file made, renamed or removed in it stays so after a
/// power cut (fsyncing the file alone does not promise its name).
pub fn sync_dir(dir: &Path) -> Result<(), String> {
    let dir = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };
    File::open(dir)
        .and_then(|f| f.sync_all())
        .map_err(|e| err(dir, e))
}

/// fsyncs every folder below and including `dir` (files are synced when
/// written), so the entries exist on disk before the folder is renamed.
fn sync_tree(dir: &Path) -> Result<(), String> {
    for e in fs::read_dir(dir).map_err(|e| err(dir, e))? {
        let e = e.map_err(|e| err(dir, e))?;
        if e.file_type().map_err(|e| err(dir, e))?.is_dir() {
            sync_tree(&e.path())?;
        }
    }
    sync_dir(dir)
}

/// A name or version used as a folder name.
fn check_component(what: &str, s: &str) -> Result<(), String> {
    if s.is_empty()
        || s.starts_with('.')
        || s.contains(['/', '\0'])
        || s == CURRENT
        || s == PREVIOUS
        || s.len() > 128
    {
        return Err(format!("{what} {s:?} cannot be used as a folder name"));
    }
    Ok(())
}

fn read_link(dir: &Path, name: &str) -> Option<String> {
    fs::read_link(dir.join(name))
        .ok()
        .and_then(|t| t.to_str().map(str::to_string))
}

/// Points `dir/name` at `target` atomically: a new link, renamed over.
fn swap_link(dir: &Path, name: &str, target: &str) -> Result<(), String> {
    let tmp = dir.join(format!("{name}{NEW_SUFFIX}"));
    let _ = fs::remove_file(&tmp);
    std::os::unix::fs::symlink(target, &tmp).map_err(|e| err(&tmp, e))?;
    fs::rename(&tmp, dir.join(name)).map_err(|e| err(&tmp, e))?;
    sync_dir(dir)
}

/// Installs the package at `pkg` under `root` and points `current` at it.
/// The signature is checked against `trust` before anything is written.
/// Installing the version that is already there with the same content
/// only moves the links; with other content it is refused.
pub fn install(pkg: &Path, root: &Path, trust: &Trust) -> Result<Installed, String> {
    let p = package::inspect(pkg)?;
    let signer = sign::verify(&p.sums, p.signature.as_deref(), trust)?;
    let (name, version) = (p.manifest.name.clone(), p.manifest.version.clone());
    check_component("name", &name)?;
    check_component("version", &version)?;
    fs::create_dir_all(root).map_err(|e| err(root, e))?;
    let dir = root.join(&name);
    if !dir.exists() {
        fs::create_dir(&dir).map_err(|e| err(&dir, e))?;
        File::create(dir.join(MARKER))
            .and_then(|f| f.sync_all())
            .map_err(|e| err(&dir, e))?;
        sync_dir(&dir)?;
        sync_dir(root)?;
    } else if !dir.join(MARKER).is_file() {
        // A crash right after creating the folder leaves it empty.
        let empty = fs::read_dir(&dir)
            .map_err(|e| err(&dir, e))?
            .next()
            .is_none();
        if empty {
            File::create(dir.join(MARKER))
                .and_then(|f| f.sync_all())
                .map_err(|e| err(&dir, e))?;
            sync_dir(&dir)?;
        } else {
            return Err(format!(
                "{} exists and is not an installed slot",
                dir.display()
            ));
        }
    }
    recover_slot(&dir)?;

    let vdir = dir.join(&version);
    let mut arch = None;
    if vdir.exists() {
        let have = fs::read_to_string(vdir.join(SUMS_FILE)).unwrap_or_default();
        if have != p.sums {
            return Err(format!(
                "{name} {version} is already installed with other content; give the new build a new version"
            ));
        }
    } else {
        let tmp = dir.join(format!("{TMP_PREFIX}{version}-{}", std::process::id()));
        let res = (|| {
            // At least every member of this machine's architecture and the
            // shared ones; counting all of them would refuse too much.
            let need = p
                .members
                .iter()
                .filter(|(n, _)| {
                    n.strip_prefix("bin/").map_or(true, |r| {
                        r.starts_with(&format!("{}/", package::native_arch()))
                    })
                })
                .map(|(_, size)| size)
                .sum();
            check_space(&dir, need)?;
            let (q, a, _) = package::extract(pkg, &tmp, None, trust)?;
            if q.sums != p.sums {
                return Err("package changed during install".to_string());
            }
            let sums = tmp.join(SUMS_FILE);
            let mut f = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&sums)
                .map_err(|e| err(&sums, e))?;
            f.write_all(p.sums.as_bytes())
                .and_then(|()| f.sync_all())
                .map_err(|e| err(&sums, e))?;
            crash_point("extracted");
            sync_tree(&tmp)?;
            crash_point("synced");
            fs::rename(&tmp, &vdir).map_err(|e| err(&vdir, e))?;
            sync_dir(&dir)?;
            crash_point("renamed");
            Ok(a)
        })();
        match res {
            Ok(a) => arch = Some(a),
            Err(e) => {
                let _ = fs::remove_dir_all(&tmp);
                return Err(e);
            }
        }
    }

    let old = read_link(&dir, CURRENT);
    if old.as_deref() != Some(version.as_str()) {
        if let Some(old) = &old {
            swap_link(&dir, PREVIOUS, old)?;
            crash_point("previous");
        }
        swap_link(&dir, CURRENT, &version)?;
        crash_point("linked");
    }
    prune(&dir)?;
    let previous = old.filter(|o| *o != version);
    Ok(Installed {
        name,
        version,
        arch,
        signer,
        previous,
    })
}

/// Cleans up one slot folder after a crash; see the module docs.
fn recover_slot(dir: &Path) -> Result<(), String> {
    let mut changed = false;
    for e in fs::read_dir(dir).map_err(|e| err(dir, e))? {
        let e = e.map_err(|e| err(dir, e))?;
        let n = e.file_name();
        let n = n.to_string_lossy();
        if n.starts_with(TMP_PREFIX) {
            fs::remove_dir_all(e.path()).map_err(|x| err(&e.path(), x))?;
            changed = true;
        } else if n.ends_with(NEW_SUFFIX) {
            fs::remove_file(e.path()).map_err(|x| err(&e.path(), x))?;
            changed = true;
        }
    }
    if changed {
        sync_dir(dir)?;
    }
    prune(dir)
}

/// Removes version folders that neither `current` nor `previous` names.
/// Without `current` nothing was ever committed: every version goes.
fn prune(dir: &Path) -> Result<(), String> {
    let current = read_link(dir, CURRENT);
    let mut previous = read_link(dir, PREVIOUS);
    if current.is_none() && previous.is_some() {
        fs::remove_file(dir.join(PREVIOUS)).map_err(|e| err(dir, e))?;
        previous = None;
    }
    let keep = [current, previous];
    let mut changed = false;
    for e in fs::read_dir(dir).map_err(|e| err(dir, e))? {
        let e = e.map_err(|e| err(dir, e))?;
        let n = e.file_name().to_string_lossy().into_owned();
        let is_dir = e.file_type().map_err(|x| err(dir, x))?.is_dir();
        if is_dir && !n.starts_with('.') && !keep.iter().any(|k| k.as_deref() == Some(&n)) {
            fs::remove_dir_all(e.path()).map_err(|x| err(&e.path(), x))?;
            changed = true;
        }
    }
    if changed {
        sync_dir(dir)?;
    }
    Ok(())
}

/// Recovers every installed slot under `root` (folders with the marker;
/// anything else is left alone). Run at start-up and before installing.
pub fn recover(root: &Path) -> Result<(), String> {
    let Ok(entries) = fs::read_dir(root) else {
        return Ok(());
    };
    for e in entries {
        let p = e.map_err(|e| err(root, e))?.path();
        if p.join(MARKER).is_file() {
            recover_slot(&p)?;
        }
    }
    Ok(())
}

/// The version folder `current` names, for a managed slot folder.
pub fn current_dir(slot: &Path) -> Option<PathBuf> {
    slot.join(MARKER).is_file().then_some(())?;
    read_link(slot, CURRENT).map(|v| slot.join(v))
}

/// Points `current` (and `previous`) of a slot at `version`, which must be
/// on disk, and removes other versions: used when a new version failed.
pub fn rollback(slot: &Path, version: &str) -> Result<(), String> {
    check_component("version", version)?;
    if !slot.join(version).is_dir() {
        return Err(format!(
            "{}: version {version} is not on disk",
            slot.display()
        ));
    }
    swap_link(slot, PREVIOUS, version)?;
    swap_link(slot, CURRENT, version)?;
    prune(slot)
}

/// Status file of a slot: the last update event, as one JSON object.
pub const STATUS_FILE: &str = "update.json";
/// What the running plugin is doing, written by `edgeslotd run` into each
/// installed slot: one JSON object, see [`write_run`].
pub const RUN_FILE: &str = "run.json";

/// Writes `text` (one JSON object) as the slot's run file, atomically but
/// without fsync: it is rewritten often and losing it in a power cut
/// costs nothing (flash wear matters more).
pub fn write_run(slot: &Path, text: &str) -> Result<(), String> {
    let tmp = slot.join(format!("{RUN_FILE}{NEW_SUFFIX}"));
    fs::write(&tmp, text).map_err(|e| err(&tmp, e))?;
    fs::rename(&tmp, slot.join(RUN_FILE)).map_err(|e| err(&tmp, e))
}

pub(crate) fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o += "\\\"",
            '\\' => o += "\\\\",
            c if (c as u32) < 0x20 => o += &format!("\\u{:04x}", c as u32),
            c => o.push(c),
        }
    }
    o + "\""
}

/// Writes the slot's status file atomically: `event` is "ok",
/// "rolled_back" or "not_applied"; `tried` the new version, `running`
/// the one in use.
pub fn write_status(
    slot: &Path,
    event: &str,
    tried: &str,
    running: &str,
    reason: &str,
) -> Result<(), String> {
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let text = format!(
        "{{\"event\": {}, \"tried\": {}, \"running\": {}, \"reason\": {}, \"unix_time\": {at}}}\n",
        json_str(event),
        json_str(tried),
        json_str(running),
        json_str(reason)
    );
    let tmp = slot.join(format!("{STATUS_FILE}{NEW_SUFFIX}"));
    fs::write(&tmp, text)
        .and_then(|()| File::open(&tmp)?.sync_all())
        .map_err(|e| err(&tmp, e))?;
    fs::rename(&tmp, slot.join(STATUS_FILE)).map_err(|e| err(&tmp, e))?;
    sync_dir(slot)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_disk_is_told_from_other_errors() {
        let dir = std::env::temp_dir();
        let (free, total) = disk_space(&dir).unwrap();
        assert!(free <= total && total > 0);
        assert!(check_space(&dir, 0).is_ok() || free < RESERVE);
        let e = check_space(&dir, u64::MAX / 2).unwrap_err();
        assert!(no_space(&e), "{e}");
        let os = std::io::Error::from_raw_os_error;
        assert!(no_space(&os(28).to_string()));
        assert!(no_space(&format!("x: {}", rustix::io::Errno::NOSPC)));
        assert!(!no_space(&os(2).to_string()));
        assert!(disk_space(Path::new("/nowhere/at/all")).is_none());
        assert!(!disk_error(&os(30).to_string(), &dir), "the disk is fine");
        assert!(disk_error(&os(28).to_string(), &dir));
        // A file system that is read-only by its options alone.
        let mounts = "28 1 254:0 / / rw - ext4 /dev/vda rw\n\
            56 28 7:0 / /data rw,relatime - ext4 /dev/loop0 rw,errors=remount-ro,emergency_ro\n";
        assert!(mountinfo_emergency(mounts, "7:0"));
        assert!(!mountinfo_emergency(mounts, "254:0") && !mountinfo_emergency(mounts, "7:1"));
    }
}
