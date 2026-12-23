//! Size-bounded rotating log: `<file>` plus one previous `<file>.1`.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

pub struct RotatingLog {
    path: PathBuf,
    max_bytes: u64,
    file: File,
    written: u64,
}

impl RotatingLog {
    pub fn open(path: &Path, max_bytes: u64) -> io::Result<Self> {
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        let written = file.metadata()?.len();
        Ok(Self {
            path: path.to_path_buf(),
            max_bytes: max_bytes.max(1),
            file,
            written,
        })
    }

    pub fn write_all(&mut self, mut buf: &[u8]) -> io::Result<()> {
        while !buf.is_empty() {
            if self.written >= self.max_bytes {
                self.rotate()?;
            }
            let room = (self.max_bytes - self.written) as usize;
            let n = room.min(buf.len());
            if let Err(e) = self.file.write_all(&buf[..n]) {
                // Part of it may be in the file.
                if let Ok(m) = self.file.metadata() {
                    self.written = m.len();
                }
                return Err(e);
            }
            self.written += n as u64;
            buf = &buf[n..];
        }
        Ok(())
    }

    fn rotate(&mut self) -> io::Result<()> {
        let mut old = self.path.clone().into_os_string();
        old.push(".1");
        match fs::rename(&self.path, &old) {
            // Moved already: opening the new file failed the last time.
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            r => r?,
        }
        self.file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        self.written = 0;
        Ok(())
    }

    /// Writes `buf`, or counts it as `lost`; what was lost is noted first.
    fn feed(&mut self, buf: &[u8], lost: &mut usize) {
        if *lost > 0 {
            let note = format!("\n[edgeslotd: {lost} bytes of output not written]\n");
            if self.write_all(note.as_bytes()).is_ok() {
                *lost = 0;
            }
        }
        if *lost > 0 || self.write_all(buf).is_err() {
            *lost += buf.len();
        }
    }

    /// Copies `src` into the log until EOF. What cannot be written (a full
    /// disk) is dropped, so the plugin never blocks on a full pipe; the log
    /// goes on, with a line that says so, once writing works again.
    pub fn pump(mut self, mut src: impl Read) {
        let mut buf = [0u8; 4096];
        let mut lost = 0;
        loop {
            match src.read(&mut buf) {
                Ok(0) => return,
                Ok(n) => {
                    self.feed(&buf[..n], &mut lost);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => return,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotates_at_limit_and_keeps_one_old_file() {
        let dir = std::env::temp_dir().join(format!("edgeslot-log-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("plugin.log");
        let log = RotatingLog::open(&p, 10).unwrap();
        log.pump(&b"0123456789abcdefghijXYZ"[..]);
        assert_eq!(fs::read(&p).unwrap(), b"XYZ");
        assert_eq!(fs::read(dir.join("plugin.log.1")).unwrap(), b"abcdefghij");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn goes_on_after_writes_that_failed() {
        let dir = std::env::temp_dir().join(format!("edgeslot-log-full-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("plugin.log");
        let mut log = RotatingLog::open(&p, 1 << 20).unwrap();
        let mut lost = 0;
        log.feed(b"one\n", &mut lost);
        // /dev/full answers every write as a full disk does.
        let good = std::mem::replace(
            &mut log.file,
            OpenOptions::new().write(true).open("/dev/full").unwrap(),
        );
        log.feed(b"two\n", &mut lost);
        log.feed(b"three\n", &mut lost);
        assert_eq!(lost, 10);
        log.file = good;
        log.feed(b"four\n", &mut lost);
        assert_eq!(lost, 0);
        assert_eq!(
            fs::read_to_string(&p).unwrap(),
            "one\n\n[edgeslotd: 10 bytes of output not written]\nfour\n"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
