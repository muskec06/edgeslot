//! Topic registry: one shared-memory ring per topic, created by the runtime
//! at startup or when a plugin installed later declares it, and kept for the
//! runtime's lifetime (a restarted publisher continues the same ring,
//! sequence numbers included). Rings are never removed while running: a
//! topic nobody uses any more keeps its memory until edgeslotd restarts.

use std::collections::BTreeMap;
use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::sync::{Arc, RwLock};

use edgeslot_proto::layout::{self, *};
use rustix::fs::{MemfdFlags, OFlags, SealFlags};

use crate::manifest::Loaded;

/// One topic's shared memory.
pub struct Topic {
    pub name: String,
    pub record_size: u32,
    pub capacity: u32,
    pub ring_len: u64,
    pub signal_len: u64,
    ring: OwnedFd,
    ring_ro: OwnedFd,
    signal: OwnedFd,
}

fn round_to_page(v: usize) -> u64 {
    let p = rustix::param::page_size();
    (v.div_ceil(p) * p) as u64
}

fn sealed_memfd(name: &str, len: u64) -> io::Result<OwnedFd> {
    let fd = rustix::fs::memfd_create(
        format!("edgeslot:{name}"),
        MemfdFlags::CLOEXEC | MemfdFlags::ALLOW_SEALING,
    )?;
    rustix::fs::ftruncate(&fd, len)?;
    // Fixed size: nobody can shrink it under a mapping (SIGBUS) or grow it.
    rustix::fs::fcntl_add_seals(&fd, SealFlags::SHRINK | SealFlags::GROW | SealFlags::SEAL)?;
    Ok(fd)
}

impl Topic {
    pub fn create(name: &str, record_size: u32) -> io::Result<Self> {
        let capacity = layout::default_capacity(record_size);
        let ring_len = round_to_page(layout::ring_len(record_size, capacity));
        let signal_len = round_to_page(SIGNAL_LEN);
        let ring = sealed_memfd(name, ring_len)?;
        let mut header = [0u8; 16];
        header[OFF_MAGIC..OFF_MAGIC + 4].copy_from_slice(&RING_MAGIC.to_le_bytes());
        header[OFF_LAYOUT..OFF_LAYOUT + 4].copy_from_slice(&LAYOUT_VERSION.to_le_bytes());
        header[OFF_RECORD_SIZE..OFF_RECORD_SIZE + 4].copy_from_slice(&record_size.to_le_bytes());
        header[OFF_CAPACITY..OFF_CAPACITY + 4].copy_from_slice(&capacity.to_le_bytes());
        rustix::io::pwrite(&ring, &header, 0)?;
        // Subscribers get a read-only descriptor: they cannot map the ring
        // writable, so they cannot corrupt what other subscribers read.
        // The memfd's own mode is 0777, so a subscriber could otherwise
        // reopen that descriptor writable through /proc/self/fd/N: drop the
        // mode to owner-read. Open descriptors keep their access; a reopen
        // needs write permission (or CAP_DAC_OVERRIDE, which plugins lack).
        rustix::fs::fchmod(&ring, rustix::fs::Mode::RUSR)?;
        let ring_ro = rustix::fs::open(
            format!("/proc/self/fd/{}", std::os::fd::AsRawFd::as_raw_fd(&ring)),
            OFlags::RDONLY | OFlags::CLOEXEC,
            rustix::fs::Mode::empty(),
        )?;
        let signal = sealed_memfd(&format!("{name}.signal"), signal_len)?;
        Ok(Self {
            name: name.into(),
            record_size,
            capacity,
            ring_len,
            signal_len,
            ring,
            ring_ro,
            signal,
        })
    }

    /// Writable ring fd (publisher).
    pub fn ring_fd(&self) -> BorrowedFd<'_> {
        self.ring.as_fd()
    }

    /// Read-only ring fd (subscribers).
    pub fn ring_ro_fd(&self) -> BorrowedFd<'_> {
        self.ring_ro.as_fd()
    }

    pub fn signal_fd(&self) -> BorrowedFd<'_> {
        self.signal.as_fd()
    }

    /// A publisher inside the runtime (tests, injected data). The ring has a
    /// single writer: only use it on a topic no plugin publishes.
    pub fn publisher(&self) -> io::Result<edgeslot_sdk::Publisher> {
        edgeslot_sdk::Publisher::from_fds(
            self.ring.try_clone()?,
            self.signal.try_clone()?,
            edgeslot_sdk::TopicInfo {
                record_size: self.record_size,
                capacity: self.capacity,
                ring_len: self.ring_len,
                signal_len: self.signal_len,
            },
        )
    }

    /// A read-only subscriber inside the runtime (diagnostics, tests).
    pub fn subscriber(&self) -> io::Result<edgeslot_sdk::Subscriber> {
        edgeslot_sdk::Subscriber::from_fds(
            self.ring_ro.try_clone()?,
            self.signal.try_clone()?,
            edgeslot_sdk::TopicInfo {
                record_size: self.record_size,
                capacity: self.capacity,
                ring_len: self.ring_len,
                signal_len: self.signal_len,
            },
        )
    }
}

/// All topics of a plugin set. Shared with the control threads, so a topic
/// added while running is visible to every plugin that asks for it.
#[derive(Default)]
pub struct Bus {
    topics: RwLock<BTreeMap<String, Arc<Topic>>>,
}

impl Bus {
    /// Creates a ring for every topic any manifest publishes or subscribes.
    pub fn from_manifests(plugins: &[Loaded]) -> io::Result<Self> {
        let bus = Self::default();
        for l in plugins {
            bus.add_manifest(l).map_err(io::Error::other)?;
        }
        Ok(bus)
    }

    /// Whether `l`'s topics fit the rings that exist: a topic that exists
    /// must have the same record size (a ring cannot be resized under its
    /// readers); a new topic is fine.
    pub fn check(&self, l: &Loaded) -> Result<(), String> {
        let topics = self.topics.read().unwrap_or_else(|e| e.into_inner());
        for t in l.manifest.publish.iter().chain(&l.manifest.subscribe) {
            if let Some(have) = topics.get(&t.topic) {
                if have.record_size != t.record_size {
                    return Err(format!(
                        "topic {} has record_size {} here, {} in the new version; restart edgeslotd to apply",
                        t.topic, have.record_size, t.record_size
                    ));
                }
            }
        }
        Ok(())
    }

    /// Creates the rings of `l`'s topics that do not exist yet. Returns the
    /// names of the topics it created.
    pub fn add_manifest(&self, l: &Loaded) -> Result<Vec<String>, String> {
        self.check(l)?;
        let mut topics = self.topics.write().unwrap_or_else(|e| e.into_inner());
        let mut created = Vec::new();
        for t in l.manifest.publish.iter().chain(&l.manifest.subscribe) {
            if topics.contains_key(&t.topic) {
                continue;
            }
            let topic = Topic::create(&t.topic, t.record_size)
                .map_err(|e| format!("topic {}: {e}", t.topic))?;
            topics.insert(t.topic.clone(), Arc::new(topic));
            created.push(t.topic.clone());
        }
        Ok(created)
    }

    pub fn get(&self, name: &str) -> Option<Arc<Topic>> {
        let topics = self.topics.read().unwrap_or_else(|e| e.into_inner());
        topics.get(name).cloned()
    }

    pub fn len(&self) -> usize {
        self.topics.read().unwrap_or_else(|e| e.into_inner()).len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readonly_fd_cannot_be_mapped_writable() {
        let t = Topic::create("x", 64).unwrap();
        assert!(
            edgeslot_sdk::map::Mapping::new(t.ring_ro_fd(), t.ring_len as usize, true).is_err()
        );
        assert!(
            edgeslot_sdk::map::Mapping::new(t.ring_ro_fd(), t.ring_len as usize, false).is_ok()
        );
        assert!(
            rustix::fs::ftruncate(t.ring_fd(), 1).is_err(),
            "ring must be sealed"
        );
    }

    fn loaded(text: &str) -> Loaded {
        let file = std::path::PathBuf::from("/x/slot.toml");
        let text = format!("name = \"p\"\nversion = \"1\"\nexec = \"p\"\n{text}");
        Loaded {
            manifest: crate::manifest::parse(&file, &text).unwrap(),
            file,
        }
    }

    #[test]
    fn topics_are_added_once_and_never_resized() {
        let bus = Bus::default();
        let a = loaded("[[publish]]\ntopic = \"a\"\nrecord_size = 16\n");
        assert_eq!(bus.add_manifest(&a).unwrap(), vec!["a".to_string()]);
        assert!(bus.add_manifest(&a).unwrap().is_empty());
        let ring = bus.get("a").unwrap();
        let wide = loaded("[[subscribe]]\ntopic = \"a\"\nrecord_size = 32\n");
        let e = bus.add_manifest(&wide).unwrap_err();
        assert!(e.contains("record_size 16 here, 32"), "{e}");
        assert!(Arc::ptr_eq(&ring, &bus.get("a").unwrap()));
        assert_eq!(bus.len(), 1);
    }
}
