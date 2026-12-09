//! An advisory lock on a file (flock): held while the process runs, gone
//! with it, even after a crash. The fleet server holds one on its data
//! folder so offline tools know it is running (faz-22/05).

use std::fs::{File, OpenOptions};
use std::io;
use std::path::Path;

/// Opens (creating) `path` and takes an exclusive lock without waiting.
/// `Ok(None)`: another process holds it. Keep the file to keep the lock.
pub fn try_lock(path: &Path) -> io::Result<Option<File>> {
    let f = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)?;
    match rustix::fs::flock(&f, rustix::fs::FlockOperation::NonBlockingLockExclusive) {
        Ok(()) => Ok(Some(f)),
        Err(rustix::io::Errno::WOULDBLOCK) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_lock_is_refused_until_the_first_is_dropped() {
        let p = std::env::temp_dir().join(format!("edgeslot-lock-{}", std::process::id()));
        let a = try_lock(&p).unwrap();
        assert!(a.is_some());
        // flock locks belong to the open file: a second open is refused.
        assert!(try_lock(&p).unwrap().is_none());
        drop(a);
        assert!(try_lock(&p).unwrap().is_some());
        let _ = std::fs::remove_file(&p);
    }
}
