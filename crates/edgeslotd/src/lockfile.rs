//! An advisory lock on a file: held while the process runs, gone with it,
//! even after a crash. The fleet server holds one on its data folder so
//! offline tools know it is running (faz-22/05); the agent one on its
//! cache (faz-25/01).
//!
//! A POSIX record lock (`fcntl(F_SETLK)`), not `flock` (faz-29/02): a
//! `flock` lock belongs to the open file, and every child forked while it
//! is open shares it until its exec closes the descriptor. With other
//! threads starting processes, a lock just released stayed taken 13-40 %
//! of the time (x86; the test below fails with `flock`). A record lock belongs to the
//! process: a child never has it. It does not exclude the same process,
//! so a table of the paths this process holds does; and closing any
//! descriptor of the file drops it, so the file is opened here only.

use std::collections::HashSet;
use std::fs::{File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The lock files this process holds (canonical paths).
static HELD: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);

/// A lock this process holds; dropping it releases the lock.
#[derive(Debug)]
pub struct Held {
    file: File,
    key: PathBuf,
}

impl Held {
    /// The lock file, open (its metadata; do not open it again: closing
    /// another descriptor of it would release the lock).
    pub fn file(&self) -> &File {
        &self.file
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        // The descriptor closes after this: the lock goes with it.
        let mut g = HELD.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(s) = g.as_mut() {
            s.remove(&self.key);
        }
    }
}

/// Opens (creating) `path` and takes an exclusive lock without waiting.
/// `Ok(None)`: another process, or this one, holds it. Keep the [`Held`]
/// to keep the lock.
pub fn try_lock(path: &Path) -> io::Result<Option<Held>> {
    let dir = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::other("a lock file needs a name"))?;
    let key = dir.canonicalize()?.join(name);
    let mut g = HELD.lock().unwrap_or_else(|p| p.into_inner());
    let held = g.get_or_insert_with(HashSet::new);
    // Checked before opening: an open and close here would release it.
    if held.contains(&key) {
        return Ok(None);
    }
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&key)?;
    match rustix::fs::fcntl_lock(&file, rustix::fs::FlockOperation::NonBlockingLockExclusive) {
        Ok(()) => {
            held.insert(key.clone());
            Ok(Some(Held { file, key }))
        }
        Err(rustix::io::Errno::AGAIN | rustix::io::Errno::ACCESS) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Arc;

    fn tmp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("edgeslot-{name}-{}", std::process::id()))
    }

    #[test]
    fn a_second_lock_is_refused_until_the_first_is_dropped() {
        let p = tmp("lock");
        let a = try_lock(&p).unwrap();
        assert!(a.is_some());
        // Within the process too, and the refusal does not release it.
        assert!(try_lock(&p).unwrap().is_none());
        assert!(try_lock(&p).unwrap().is_none());
        // Another process is refused: crates/edgeslot-tool/tests/fleet.rs
        // `a_second_agent_on_the_same_cache_refuses_to_start`.
        drop(a);
        assert!(try_lock(&p).unwrap().is_some());
        let _ = std::fs::remove_file(&p);
    }

    /// The cause found in faz-29/02: with other threads starting
    /// processes, a released lock must come free at once, every time.
    #[test]
    fn a_released_lock_is_free_while_other_threads_start_processes() {
        let p = tmp("fork");
        let stop = Arc::new(AtomicBool::new(false));
        let started = Arc::new(AtomicUsize::new(0));
        let spawners: Vec<_> = (0..4)
            .map(|_| {
                let (s, n) = (stop.clone(), started.clone());
                std::thread::spawn(move || {
                    while !s.load(Ordering::Relaxed) {
                        let _ = std::process::Command::new("true").status();
                        n.fetch_add(1, Ordering::Relaxed);
                    }
                })
            })
            .collect();
        while started.load(Ordering::Relaxed) < 8 {
            std::thread::yield_now();
        }
        let before = started.load(Ordering::Relaxed);
        let mut busy = 0;
        let t0 = std::time::Instant::now();
        while t0.elapsed() < std::time::Duration::from_secs(1) {
            let a = try_lock(&p).unwrap();
            busy += usize::from(a.is_none());
            drop(a);
        }
        let during = started.load(Ordering::Relaxed) - before;
        stop.store(true, Ordering::Relaxed);
        for t in spawners {
            t.join().unwrap();
        }
        let _ = std::fs::remove_file(&p);
        assert!(during > 10, "only {during} processes started meanwhile");
        assert_eq!(busy, 0, "taken while free {busy} times");
    }
}
