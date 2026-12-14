//! The data folder's format (faz-34/02). `data-format.json` names the
//! format the folder was last written in and the server that wrote it. A
//! newer server takes a backup of an older folder, then marks it; an older
//! server refuses a newer folder before it writes anything, so going back
//! to an old binary cannot damage what a newer one wrote.
//!
//! Bump [`DATA_FORMAT`] when a file changes so that an older server would
//! misread it (records, the event log, `history.bin`, `reports/`), and
//! convert what needs it between the backup and the mark in [`open`]'s
//! caller. Folders from before this file existed are format 0: every
//! server since reads them as they are.

use std::fs;
use std::path::Path;

use serde_json::{json, Value};

/// The format this server writes.
pub const DATA_FORMAT: u32 = 1;
/// The marker in the data folder.
pub const FILE: &str = "data-format.json";
/// Where the backups taken before an upgrade go, inside the data folder.
pub const BACKUPS: &str = "upgrade-backups";
/// Upgrade backups kept (the oldest go first).
pub const KEEP: usize = 2;

/// What a data folder is to this server.
#[derive(Debug, PartialEq, Eq)]
pub enum State {
    /// Missing or empty: nothing to keep.
    New,
    /// Written in this server's format.
    Current,
    /// Written in an older format (0: before the marker existed).
    Older(u32),
}

/// Reads the folder's format. A newer one is an error that names the
/// server that wrote it; nothing is written either way.
pub fn state(dir: &Path) -> Result<State, String> {
    let p = dir.join(FILE);
    match fs::read(&p) {
        Ok(b) => {
            let v: Value =
                serde_json::from_slice(&b).map_err(|e| format!("{}: {e}", p.display()))?;
            let f = v["data_format"]
                .as_u64()
                .ok_or(format!("{}: no data_format", p.display()))?;
            let f = u32::try_from(f).map_err(|_| format!("{}: bad data_format", p.display()))?;
            if f > DATA_FORMAT {
                return Err(format!(
                    "{}: data format {f}, written by edgeslot-fleet {}; this is {} (data format {DATA_FORMAT}): \
                     run that version or a newer one (nothing was changed)",
                    dir.display(),
                    v["written_by"].as_str().unwrap_or("?"),
                    crate::api::VERSION
                ));
            }
            Ok(if f == DATA_FORMAT {
                State::Current
            } else {
                State::Older(f)
            })
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let empty = match fs::read_dir(dir) {
                Ok(mut it) => it.next().is_none(),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => true,
                Err(e) => return Err(format!("{}: {e}", dir.display())),
            };
            Ok(if empty { State::New } else { State::Older(0) })
        }
        Err(e) => Err(format!("{}: {e}", p.display())),
    }
}

/// Marks the folder as written in this server's format.
pub fn mark(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let v = json!({
        "data_format": DATA_FORMAT,
        "written_by": format!("{} (commit {})", crate::api::VERSION, crate::api::COMMIT),
        "time": crate::store::now(),
    });
    let mut b = serde_json::to_vec_pretty(&v).map_err(|e| e.to_string())?;
    b.push(b'\n');
    crate::store::write_atomic(&dir.join(FILE), &b)
}

/// The path of a new upgrade backup from `from`, keeping the last
/// [`KEEP`] - 1 older ones.
pub fn backup_path(dir: &Path, from: u32) -> Result<std::path::PathBuf, String> {
    let d = dir.join(BACKUPS);
    fs::create_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?;
    let mut old: Vec<_> = fs::read_dir(&d)
        .map_err(|e| format!("{}: {e}", d.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "esfb"))
        .collect();
    old.sort();
    while old.len() >= KEEP {
        let p = old.remove(0);
        fs::remove_file(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    Ok(d.join(format!("{}-from-format-{from}.esfb", crate::store::now())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_new_older_current_or_refused_when_newer() {
        let d = std::env::temp_dir().join(format!("es-fleet-upgrade-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        assert_eq!(state(&d), Ok(State::New));
        fs::create_dir_all(&d).unwrap();
        assert_eq!(state(&d), Ok(State::New));
        fs::write(d.join("server.key"), b"k").unwrap();
        assert_eq!(state(&d), Ok(State::Older(0)));
        mark(&d).unwrap();
        assert_eq!(state(&d), Ok(State::Current));
        fs::write(
            d.join(FILE),
            br#"{"data_format": 99, "written_by": "9.9.9 (commit abc)"}"#,
        )
        .unwrap();
        let e = state(&d).unwrap_err();
        assert!(
            e.contains("data format 99, written by edgeslot-fleet 9.9.9 (commit abc)"),
            "{e}"
        );
        assert!(e.contains("nothing was changed"), "{e}");
        // Two backups kept: a third takes the oldest's place.
        for k in 0..3 {
            let p = backup_path(&d, 0).unwrap();
            let p = p.with_file_name(format!("{k}-{}", p.file_name().unwrap().to_string_lossy()));
            fs::write(p, b"b").unwrap();
        }
        let _ = backup_path(&d, 0).unwrap();
        assert_eq!(fs::read_dir(d.join(BACKUPS)).unwrap().count(), KEEP - 1);
        let _ = fs::remove_dir_all(&d);
    }
}
