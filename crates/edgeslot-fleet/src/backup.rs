//! Backups of the server's state (faz-22/05): a plain archive
//! (`edgeslotd::package::write_archive`: ustar, every member's SHA-256 in
//! `SHA256SUMS`) holding `BACKUP.json`, each kind's records from memory,
//! the event logs and the server key. Taken by the running server under
//! its lock (`GET /api/v1/backup`, admin), or from a stopped server's data
//! folder; restored into an empty folder by `admin restore`.

use std::fs;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use serde_json::{json, Map, Value};

use crate::store::{valid_id, Store, EVENTS_KEEP, KINDS};

/// The archive layout this server writes and reads.
pub const FORMAT: u64 = 1;
/// The member that says what the archive is.
pub const INFO: &str = "BACKUP.json";

/// Writes a backup of `store` to `w`, with `history` (a `history.bin`'s
/// bytes, faz-23/05, and their length) when given; returns its
/// `BACKUP.json`. `journal` is a stopped server's `history.log`, if it
/// has one. Nothing large is held in memory (faz-29/01): the records go
/// to an unlinked spool file in the data folder under the lock, then are
/// streamed into the archive with the history.
pub fn create(
    store: &Store,
    history: Option<(&mut dyn std::io::Read, u64)>,
    journal: Option<Vec<u8>>,
    w: impl Write,
) -> Result<Value, String> {
    let path = store.dir().join(format!(
        ".backup-spool-{}.tmp",
        crate::store::hex(&crate::store::random(6))
    ));
    let spool = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let _ = fs::remove_file(&path);
    let mut list = {
        let mut bw = std::io::BufWriter::with_capacity(1 << 16, &spool);
        let mut list = store.backup_spool(&mut bw)?;
        if let Some(j) = journal {
            bw.write_all(&j).map_err(|e| e.to_string())?;
            list.push(crate::store::Spooled {
                name: crate::history::JOURNAL.to_string(),
                len: j.len() as u64,
                mode: 0o600,
                count: None,
            });
        }
        bw.flush().map_err(|e| e.to_string())?;
        list
    };
    let mut counts = Map::new();
    for m in &list {
        if let (Some(kind), Some(n)) = (
            m.name
                .strip_prefix("records/")
                .and_then(|n| n.strip_suffix(".json")),
            m.count,
        ) {
            counts.insert(kind.to_string(), json!(n));
        }
    }
    let has_history = history.is_some();
    let info = json!({
        "format": FORMAT,
        "version": crate::api::VERSION,
        "created": crate::store::now(),
        "records": counts,
        "server_key": list.iter().any(|m| m.name == "server.key"),
        "history": has_history,
    });
    let mut text = serde_json::to_vec_pretty(&info).map_err(|e| e.to_string())?;
    text.push(b'\n');
    // Read back in the order written: each member takes its length from
    // where the last one stopped.
    std::io::Seek::rewind(&mut &spool).map_err(|e| e.to_string())?;
    let mut parts: Vec<(crate::store::Spooled, std::io::Take<&fs::File>)> = list
        .drain(..)
        .map(|m| {
            let t = std::io::Read::take(&spool, m.len);
            (m, t)
        })
        .collect();
    let mut streamed: Vec<edgeslotd::package::Streamed<'_>> = parts
        .iter_mut()
        .map(|(m, t)| edgeslotd::package::Streamed {
            name: m.name.clone(),
            len: m.len,
            mode: m.mode,
            r: t,
        })
        .collect();
    if let Some((r, len)) = history {
        streamed.push(edgeslotd::package::Streamed {
            name: crate::history::FILE.to_string(),
            len,
            mode: 0o600,
            r,
        });
    }
    edgeslotd::package::write_archive_with(w, &[(INFO.to_string(), text, 0o644)], streamed)
        .map_err(|e| e.to_string())?;
    Ok(info)
}

/// `1.2.3` → (1, 2, 3); anything after a `-` is ignored.
fn version(v: &str) -> Option<(u64, u64, u64)> {
    let mut it = v
        .split('-')
        .next()?
        .split('.')
        .map(|p| p.parse::<u64>().ok());
    Some((it.next()??, it.next()??, it.next()??))
}

/// Restores the archive at `file` into `dir`, which must not exist or be
/// empty. Refused, with nothing written, when the archive is damaged, of
/// a newer format, or from a newer server version than this one.
pub fn restore(file: &Path, dir: &Path) -> Result<Value, String> {
    let f = fs::File::open(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let members = edgeslotd::package::read_archive(f)?;
    let info: Value = members
        .iter()
        .find(|(n, _)| n == INFO)
        .map(|(_, b)| serde_json::from_slice(b).map_err(|e| format!("{INFO}: {e}")))
        .ok_or(format!("{INFO} missing: not an edgeslot-fleet backup"))??;
    let format = info["format"].as_u64().unwrap_or(0);
    if format == 0 || format > FORMAT {
        return Err(format!(
            "backup format {format}: this server reads format {FORMAT} (upgrade edgeslot-fleet)"
        ));
    }
    let theirs = info["version"].as_str().unwrap_or("");
    match (version(theirs), version(crate::api::VERSION)) {
        (Some(t), Some(o)) if t <= o => {}
        _ => {
            return Err(format!(
                "backup from edgeslot-fleet {theirs}, this is {}: restore it with the same or a newer version",
                crate::api::VERSION
            ))
        }
    }
    // Everything checked before anything is written.
    let events: Vec<String> = std::iter::once(crate::store::EVENTS_FILE.to_string())
        .chain((1..=EVENTS_KEEP).map(|k| format!("events.{k}.jsonl")))
        .collect();
    let mut files: Vec<(String, Vec<u8>, u32)> = Vec::new();
    for (name, bytes) in &members {
        if name == INFO {
            continue;
        }
        if let Some(kind) = name
            .strip_prefix("records/")
            .and_then(|n| n.strip_suffix(".json"))
        {
            if !KINDS.contains(&kind) {
                return Err(format!("{name}: unknown kind"));
            }
            let records: Map<String, Value> =
                serde_json::from_slice(bytes).map_err(|e| format!("{name}: {e}"))?;
            for (id, r) in records {
                if !valid_id(&id) {
                    return Err(format!("{name}: bad id {id:?}"));
                }
                let mut b = serde_json::to_vec_pretty(&r).map_err(|e| e.to_string())?;
                b.push(b'\n');
                files.push((format!("{kind}/{id}.json"), b, 0o600));
            }
        } else if events.contains(name) || name == "server.pub" {
            files.push((name.clone(), bytes.clone(), 0o644));
        } else if name == crate::history::JOURNAL {
            // Read leniently on start: a damaged tail is left out there.
            files.push((name.clone(), bytes.clone(), 0o600));
        } else if name == crate::history::FILE {
            crate::history::check(bytes).map_err(|e| format!("{name}: {e}"))?;
            files.push((name.clone(), bytes.clone(), 0o600));
        } else if name == "server.key" {
            files.push((name.clone(), bytes.clone(), 0o600));
        } else {
            return Err(format!("{name}: not expected in a backup"));
        }
    }
    match fs::read_dir(dir) {
        Ok(mut it) => {
            if it.next().is_some() {
                return Err(format!("{}: not empty", dir.display()));
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("{}: {e}", dir.display())),
    }
    for kind in KINDS {
        fs::create_dir_all(dir.join(kind)).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    for (name, bytes, mode) in &files {
        let p = dir.join(name);
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(*mode)
            .open(&p)
            .map_err(|e| format!("{}: {e}", p.display()))?;
        f.write_all(bytes)
            .and_then(|()| f.sync_all())
            .map_err(|e| format!("{}: {e}", p.display()))?;
    }
    // What was written opens as a store with the same records.
    let store = Store::open(dir)?;
    let have = store.read(|d| {
        json!({"tokens": d.tokens.len(), "users": d.users.len(), "enroll": d.enroll.len(),
               "devices": d.devices.len(), "rollouts": d.rollouts.len(), "configs": d.configs.len(),
               "alert-rules": d.alert_rules.len(), "alerts": d.alerts.len(), "actions": d.actions.len(), "windows": d.windows.len(),
               "bulk-actions": d.bulks.len(), "reports": d.reports.len()})
    });
    for (kind, n) in info["records"].as_object().into_iter().flatten() {
        if have[kind] != *n {
            return Err(format!(
                "{kind}: {} in the backup, {} restored",
                n, have[kind]
            ));
        }
    }
    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_in_chunks_read_like_one_table() {
        let d = tmp("chunks");
        let store = crate::store::Store::open(&d).unwrap();
        store
            .update(|tx| {
                for i in 0..(crate::store::BACKUP_CHUNK * 2 + 88) {
                    let dev: crate::store::Device = serde_json::from_value(serde_json::json!({
                        "id": format!("d{i:04}"), "name": format!("n{i}"), "public_key": "k",
                        "enrolled": 1, "last_seen": 2, "version": "0.0.1", "arch": "x86_64",
                        "every": 30, "status": {}, "labels": {"site": format!("s{}", i % 5)}
                    }))
                    .unwrap();
                    tx.put(dev)?;
                }
                tx.event("x.y", "", "", "one");
                Ok::<(), String>(())
            })
            .unwrap();
        let mut buf = Vec::new();
        let list = store.backup_spool(&mut buf).unwrap();
        let mut at = 0;
        let mut seen = 0;
        for s in &list {
            let part = &buf[at..at + s.len as usize];
            at += s.len as usize;
            if s.name == "records/devices.json" {
                let whole = store.read(|d| serde_json::to_vec(&d.devices).unwrap());
                assert_eq!(&part[..part.len() - 1], &whole[..]);
                assert_eq!(s.count, Some(600));
                seen += 1;
            } else if s.name.starts_with("records/") {
                let v: serde_json::Value = serde_json::from_slice(part).unwrap();
                assert!(v.is_object(), "{}", s.name);
            }
        }
        assert_eq!((seen, at), (1, buf.len()));
        assert!(list.iter().any(|s| s.name == "events.jsonl" && s.len > 0));
        let _ = fs::remove_dir_all(&d);
    }

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("es-fleet-backup-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn a_backup_restores_into_an_empty_folder_only() {
        let d = tmp("round");
        let store = Store::open(&d.join("a")).unwrap();
        let (t, _) = crate::api::new_token("ops", crate::users::Role::Admin);
        store
            .update(|tx| {
                tx.put(t)?;
                tx.event("token.create", "", "test", "token");
                Ok::<_, String>(())
            })
            .unwrap();
        crate::api::server_key(store.dir()).unwrap();
        let file = d.join("b.tar");
        let info = create(&store, None, None, fs::File::create(&file).unwrap()).unwrap();
        assert_eq!(info["records"]["tokens"], 1);
        assert_eq!(info["server_key"], true);
        assert_eq!(info["history"], false);

        let back = restore(&file, &d.join("b")).unwrap();
        assert_eq!(back["records"]["tokens"], 1);
        let b = Store::open(&d.join("b")).unwrap();
        assert_eq!(b.read(|x| x.tokens.len()), 1);
        assert!(b.read(|x| x.events.iter().any(|e| e.kind == "token.create")));
        assert_eq!(
            fs::read(d.join("a/server.key")).unwrap(),
            fs::read(d.join("b/server.key")).unwrap()
        );
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(d.join("b/server.key"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o077, 0, "server key readable by others: {mode:o}");

        // Not into a folder in use; not a damaged archive.
        assert!(restore(&file, &d.join("a"))
            .unwrap_err()
            .contains("not empty"));
        let mut bytes = fs::read(&file).unwrap();
        let at = bytes.windows(5).position(|w| w == b"token").unwrap();
        bytes[at] = b'T';
        fs::write(d.join("bad.tar"), &bytes).unwrap();
        let e = restore(&d.join("bad.tar"), &d.join("c")).unwrap_err();
        assert!(e.contains("SHA256SUMS"), "{e}");
        assert!(!d.join("c").exists());

        // With the field data history (faz-23/05): restored as it was.
        let app = crate::api::App::new(Store::open(&d.join("h")).unwrap());
        let history = app.history_bytes();
        // Streamed from its own file (faz-29/01): the same bytes.
        let (mut hf, len) = app.history_file().unwrap();
        assert_eq!(len, history.len() as u64);
        let file = d.join("h.tar");
        let info = create(
            &app.store,
            Some((&mut hf, len)),
            Some(b"journal".to_vec()),
            fs::File::create(&file).unwrap(),
        );
        assert_eq!(info.unwrap()["history"], true);
        let left: Vec<_> = fs::read_dir(d.join("h"))
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(left.is_empty(), "{left:?}");
        restore(&file, &d.join("hb")).unwrap();
        assert_eq!(
            fs::read(d.join("hb").join(crate::history::FILE)).unwrap(),
            history
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_newer_backup_is_refused() {
        let d = tmp("newer");
        let info = json!({"format": 1, "version": "999.0.0", "records": {}});
        let file = d.join("n.tar");
        fs::create_dir_all(&d).unwrap();
        edgeslotd::package::write_archive(
            fs::File::create(&file).unwrap(),
            &[(INFO.to_string(), info.to_string().into_bytes(), 0o644)],
        )
        .unwrap();
        let e = restore(&file, &d.join("x")).unwrap_err();
        assert!(e.contains("999.0.0"), "{e}");
        let info = json!({"format": 2, "version": "0.0.1", "records": {}});
        edgeslotd::package::write_archive(
            fs::File::create(&file).unwrap(),
            &[(INFO.to_string(), info.to_string().into_bytes(), 0o644)],
        )
        .unwrap();
        assert!(restore(&file, &d.join("x"))
            .unwrap_err()
            .contains("format 2"));
        assert_eq!(version("1.2.3-rc1"), Some((1, 2, 3)));
        let _ = fs::remove_dir_all(&d);
    }
}
