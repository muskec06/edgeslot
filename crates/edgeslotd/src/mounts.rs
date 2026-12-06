//! `[[mount]]` (faz-8/02): package files and work folders seen at the
//! absolute paths a program was built with, in the plugin's private mount
//! namespace. Everything is resolved and opened in the runtime; the forked
//! child only runs mount syscalls on the prepared data.
//!
//! A missing target is created in a tmpfs laid over its deepest existing
//! ancestor (a "shadow"); every entry the ancestor had is bound back, so
//! the plugin still sees e.g. /etc/passwd next to a new /etc/nginx.
//!
//! A runtime that is not root (faz-9/03) gives the child a user namespace
//! of its own, mapping only the runtime's user: the child has the
//! capabilities to mount there until it execs the plugin (as that user,
//! without them). Detached copies cannot be made in the runtime then, so
//! sources are opened in the child by path and checked against the inode
//! the runtime saw; shadows are owned by the runtime's user (root is not
//! mapped) and turned read-only once filled.

use std::ffi::CString;
use std::io;
use std::os::fd::{FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, Ordering};

use crate::manifest::MOUNT_DENIED_TOPS;

/// Size of a shadow tmpfs: it only holds empty placeholders.
const SHADOW_SIZE: &str = "size=1m";
/// Size of a `tmpfs = true` mount (pid, lock and socket files).
const TMPFS_SIZE: &str = "size=8m";

/// Where a mount's content comes from, as the runtime resolved it.
pub enum Source {
    /// A package file or folder (read-only).
    Package(PathBuf),
    /// A work folder, opened without following symlinks (writable).
    Work(OwnedFd),
    /// A private tmpfs owned by the plugin's user (writable).
    Tmpfs,
}

/// Mounts for one start, applied by [`Plan::apply`] in the child.
#[derive(Default)]
pub struct Plan {
    shadows: Vec<Shadow>,
    binds: Vec<Bind>,
    /// Applied in a user namespace of the child's own (runtime not root).
    userns: bool,
}

struct Shadow {
    dir: PathBuf,
    dir_c: CString,
    opts: CString,
    /// Entries bound back read-only (a shadow the plugin may write to).
    ro_entries: bool,
    /// Made read-only once filled (user namespace: the plugin's user owns it).
    seal: bool,
    entries: Vec<Entry>,
}

struct Entry {
    full: CString,
    kind: Kind,
    /// Detached copy of the entry, taken in the child before the tmpfs
    /// covers it (-1: none).
    tree: AtomicI32,
}

enum Kind {
    Dir,
    File,
    Link(CString),
}

struct Bind {
    mkdirs: Vec<CString>,
    target: CString,
    file: bool,
    what: What,
}

enum What {
    /// A detached mount (from `open_tree`), attached once at the target.
    Tree {
        tree: OwnedFd,
        ro: bool,
    },
    Tmpfs(CString),
    /// Opened in the child by path (user namespace); the copy must be the
    /// inode (dev, ino) the runtime resolved.
    Path {
        src: CString,
        dev: u64,
        ino: u64,
        ro: bool,
    },
}

fn cstr(p: &Path) -> io::Result<CString> {
    CString::new(p.as_os_str().as_bytes()).map_err(|_| io::Error::other("NUL in path"))
}

fn tmpfs_opts(mode: u32, uid: u32, gid: u32, size: &str) -> io::Result<CString> {
    CString::new(format!(
        "mode={:o},uid={uid},gid={gid},{size}",
        mode & 0o7777
    ))
    .map_err(|_| io::Error::other("tmpfs options"))
}

/// The real path of `target`'s deepest existing part and the components
/// below it that do not exist yet.
fn resolve(target: &str) -> io::Result<(PathBuf, Vec<String>)> {
    let comps: Vec<&str> = target.split('/').filter(|c| !c.is_empty()).collect();
    let mut cur = PathBuf::from("/");
    for (i, c) in comps.iter().enumerate() {
        let next = cur.join(c);
        match std::fs::symlink_metadata(&next) {
            Ok(_) => {
                let real = std::fs::canonicalize(&next)?;
                if i + 1 < comps.len() && !real.is_dir() {
                    return Err(io::Error::other(format!(
                        "{}: not a folder",
                        next.display()
                    )));
                }
                cur = real;
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return Ok((cur, comps[i..].iter().map(|s| s.to_string()).collect()));
            }
            Err(e) => return Err(e),
        }
    }
    Ok((cur, Vec::new()))
}

impl Plan {
    /// Resolves `mounts` (target, source); `owner` is the plugin's
    /// (uid, gid), or `None` when it runs as the runtime's user.
    /// With `userns` the plan is applied in a user namespace of the
    /// child's own (a runtime that is not root).
    pub fn build(
        mut mounts: Vec<(String, Source)>,
        owner: Option<(u32, u32)>,
        userns: bool,
    ) -> io::Result<Self> {
        let (uid, gid) = owner.unwrap_or_else(|| {
            (
                rustix::process::getuid().as_raw(),
                rustix::process::getgid().as_raw(),
            )
        });
        // Parents before children: a deeper target may sit in a folder an
        // earlier mount created.
        mounts.sort_by_key(|(t, _)| t.matches('/').count());
        let mut plan = Plan::default();
        plan.userns = userns;
        for (target, source) in mounts {
            let err = |m: String| io::Error::other(format!("mount {target}: {m}"));
            let (base, rest) = resolve(&target).map_err(|e| err(e.to_string()))?;
            let real = rest.iter().fold(base.clone(), |p, c| p.join(c));
            let top = real
                .components()
                .nth(1)
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .unwrap_or_default();
            if MOUNT_DENIED_TOPS.contains(&top.as_str()) || real == Path::new("/") {
                return Err(err(format!("resolves to {}", real.display())));
            }
            // Detached copies made here, in the runtime's namespace: a
            // mount seen through an fd from another namespace cannot be
            // copied in the child's (EINVAL).
            // In a user namespace (not root) the copy is made in the child.
            let detach = |fd: &OwnedFd, ro: bool| {
                use rustix::mount::{open_tree, OpenTreeFlags as F};
                if userns {
                    let st = rustix::fs::fstat(fd).map_err(|e| err(format!("stat: {e}")))?;
                    let path = std::fs::read_link(format!(
                        "/proc/self/fd/{}",
                        std::os::fd::AsRawFd::as_raw_fd(fd)
                    ))
                    .map_err(|e| err(format!("path: {e}")))?;
                    return Ok(What::Path {
                        src: cstr(&path)?,
                        dev: st.st_dev,
                        ino: st.st_ino,
                        ro,
                    });
                }
                let tree = open_tree(
                    fd,
                    c"",
                    F::OPEN_TREE_CLONE | F::OPEN_TREE_CLOEXEC | F::AT_RECURSIVE | F::AT_EMPTY_PATH,
                )
                .map_err(|e| err(format!("copy: {e}")))?;
                Ok::<What, io::Error>(What::Tree { tree, ro })
            };
            let (what, file) = match source {
                Source::Package(p) => {
                    let fd = rustix::fs::open(
                        &p,
                        rustix::fs::OFlags::PATH | rustix::fs::OFlags::CLOEXEC,
                        rustix::fs::Mode::empty(),
                    )
                    .map_err(|e| err(format!("{}: {e}", p.display())))?;
                    let file = !p.is_dir();
                    (Some(detach(&fd, true)?), file)
                }
                Source::Work(fd) => (Some(detach(&fd, false)?), false),
                Source::Tmpfs => (None, false),
            };
            if rest.is_empty() {
                if real.is_dir() == file {
                    return Err(err(if file {
                        "the target is a folder, the source a file".into()
                    } else {
                        "the target is a file, the source a folder".into()
                    }));
                }
                match what {
                    // A writable layer over an existing folder.
                    None => plan.shadow(&real, Some((0o755, uid, gid)))?,
                    Some(what) => plan.binds.push(Bind {
                        mkdirs: Vec::new(),
                        target: cstr(&real)?,
                        file,
                        what,
                    }),
                }
                continue;
            }
            if base == Path::new("/") {
                return Err(err(
                    "nothing of it exists: a tmpfs over / is not made; pick a target in an existing folder".into(),
                ));
            }
            plan.shadow(&base, None)?;
            let mut mkdirs = Vec::new();
            let mut p = base.clone();
            let last = rest.len() - 1;
            for (i, c) in rest.iter().enumerate() {
                p.push(c);
                if i < last || !file {
                    mkdirs.push(cstr(&p)?);
                }
            }
            let what = match what {
                Some(w) => w,
                None => What::Tmpfs(tmpfs_opts(0o755, uid, gid, TMPFS_SIZE)?),
            };
            plan.binds.push(Bind {
                mkdirs,
                target: cstr(&real)?,
                file,
                what,
            });
        }
        plan.shadows.sort_by_key(|s| s.dir.components().count());
        Ok(plan)
    }

    /// A shadow of `dir`: with `owner` the plugin's writable layer
    /// (mode, uid, gid), else as `dir` itself is.
    fn shadow(&mut self, dir: &Path, owner: Option<(u32, u32, u32)>) -> io::Result<()> {
        if let Some(s) = self.shadows.iter_mut().find(|s| s.dir == dir) {
            if let Some((mode, uid, gid)) = owner {
                s.opts = tmpfs_opts(mode, uid, gid, TMPFS_SIZE)?;
                s.ro_entries = true;
                s.seal = false;
            }
            return Ok(());
        }
        let meta = std::fs::metadata(dir)?;
        let opts = match owner {
            Some((mode, uid, gid)) => tmpfs_opts(mode, uid, gid, TMPFS_SIZE)?,
            // Only the runtime's user is mapped in the user namespace.
            None if self.userns => tmpfs_opts(
                meta.permissions().mode(),
                rustix::process::getuid().as_raw(),
                rustix::process::getgid().as_raw(),
                SHADOW_SIZE,
            )?,
            None => tmpfs_opts(
                meta.permissions().mode(),
                meta.uid(),
                meta.gid(),
                SHADOW_SIZE,
            )?,
        };
        let mut entries = Vec::new();
        for e in std::fs::read_dir(dir)? {
            let e = e?;
            let full = e.path();
            let ft = e.file_type()?;
            let kind = if ft.is_symlink() {
                Kind::Link(cstr(&std::fs::read_link(&full)?)?)
            } else if ft.is_dir() {
                Kind::Dir
            } else {
                Kind::File
            };
            entries.push(Entry {
                full: cstr(&full)?,
                kind,
                tree: AtomicI32::new(-1),
            });
        }
        self.shadows.push(Shadow {
            dir: dir.to_path_buf(),
            dir_c: cstr(dir)?,
            opts,
            ro_entries: owner.is_some(),
            seal: self.userns && owner.is_none(),
            entries,
        });
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.shadows.is_empty() && self.binds.is_empty()
    }

    /// In the forked child, inside its own mount namespace: raw syscalls on
    /// the prepared paths only (no allocation).
    #[allow(unsafe_code)]
    pub fn apply(&self) -> io::Result<()> {
        use rustix::fs::{Mode, OFlags, CWD};
        use rustix::mount::*;
        let clone = OpenTreeFlags::OPEN_TREE_CLONE
            | OpenTreeFlags::OPEN_TREE_CLOEXEC
            | OpenTreeFlags::AT_RECURSIVE;
        for s in &self.shadows {
            // Copies of the entries first: the tmpfs is about to hide them.
            for e in &s.entries {
                if !matches!(e.kind, Kind::Link(_)) {
                    match open_tree(
                        CWD,
                        e.full.as_c_str(),
                        clone | OpenTreeFlags::AT_SYMLINK_NOFOLLOW,
                    ) {
                        Ok(fd) => {
                            // Kept as a raw number: the plan is shared, the
                            // slot was sized in the runtime.
                            let raw = std::os::fd::IntoRawFd::into_raw_fd(fd);
                            e.tree.store(raw, Ordering::Relaxed);
                        }
                        // Gone since it was listed: leave it out.
                        Err(rustix::io::Errno::NOENT) => {}
                        Err(err) => return Err(err.into()),
                    }
                }
            }
            mount(
                c"tmpfs",
                s.dir_c.as_c_str(),
                c"tmpfs",
                MountFlags::NOSUID | MountFlags::NODEV,
                s.opts.as_c_str(),
            )?;
            for e in &s.entries {
                let raw = e.tree.swap(-1, Ordering::Relaxed);
                match &e.kind {
                    Kind::Link(to) => rustix::fs::symlink(to.as_c_str(), e.full.as_c_str())?,
                    _ if raw < 0 => continue,
                    Kind::Dir => rustix::fs::mkdir(e.full.as_c_str(), Mode::from_raw_mode(0o755))?,
                    Kind::File => drop(rustix::fs::open(
                        e.full.as_c_str(),
                        OFlags::CREATE | OFlags::WRONLY | OFlags::CLOEXEC,
                        Mode::from_raw_mode(0o644),
                    )?),
                }
                if raw >= 0 {
                    // SAFETY: `raw` came from `open_tree` above and was
                    // swapped out of the slot, so this is its only owner.
                    let tree = unsafe { OwnedFd::from_raw_fd(raw) };
                    move_mount(
                        &tree,
                        c"",
                        CWD,
                        e.full.as_c_str(),
                        MoveMountFlags::MOVE_MOUNT_F_EMPTY_PATH,
                    )?;
                    if s.ro_entries {
                        remount_ro(e.full.as_c_str())?;
                    }
                }
            }
        }
        for b in &self.binds {
            for d in &b.mkdirs {
                match rustix::fs::mkdir(d.as_c_str(), Mode::from_raw_mode(0o755)) {
                    Ok(()) | Err(rustix::io::Errno::EXIST) => {}
                    Err(e) => return Err(e.into()),
                }
            }
            if b.file {
                drop(rustix::fs::open(
                    b.target.as_c_str(),
                    OFlags::CREATE | OFlags::WRONLY | OFlags::CLOEXEC,
                    Mode::from_raw_mode(0o644),
                )?);
            }
            match &b.what {
                What::Tree { tree, ro } => {
                    move_mount(
                        tree,
                        c"",
                        CWD,
                        b.target.as_c_str(),
                        MoveMountFlags::MOVE_MOUNT_F_EMPTY_PATH,
                    )?;
                    if *ro {
                        remount_ro(b.target.as_c_str())?;
                    }
                }
                What::Path { src, dev, ino, ro } => {
                    let tree = open_tree(
                        CWD,
                        src.as_c_str(),
                        clone | OpenTreeFlags::AT_SYMLINK_NOFOLLOW,
                    )?;
                    let st = rustix::fs::fstat(&tree)?;
                    if st.st_dev != *dev || st.st_ino != *ino {
                        // Replaced since the runtime resolved it (a work
                        // folder is the plugin's own).
                        return Err(io::Error::other("mount source changed"));
                    }
                    move_mount(
                        &tree,
                        c"",
                        CWD,
                        b.target.as_c_str(),
                        MoveMountFlags::MOVE_MOUNT_F_EMPTY_PATH,
                    )?;
                    if *ro {
                        remount_ro(b.target.as_c_str())?;
                    }
                }
                What::Tmpfs(opts) => mount(
                    c"tmpfs",
                    b.target.as_c_str(),
                    c"tmpfs",
                    MountFlags::NOSUID | MountFlags::NODEV,
                    opts.as_c_str(),
                )?,
            }
        }
        for s in self.shadows.iter().filter(|s| s.seal) {
            mount_remount(
                s.dir_c.as_c_str(),
                MountFlags::RDONLY | MountFlags::NOSUID | MountFlags::NODEV,
                c"",
            )?;
        }
        Ok(())
    }

    /// Landlock rules added in the child after [`Plan::apply`]. A path walk
    /// skips a mount point: it leaves a mount's root for the mount point's
    /// parent, so the rules on what a mount covers are not seen. Hence
    /// rules on each target, and on each shadow the rights the runtime's
    /// rules gave the folder it covers (`access_at`).
    pub fn rules(&self, access_at: impl Fn(&Path) -> u64) -> Vec<(CString, u64)> {
        use crate::sandbox::READ_RIGHTS;
        let mut out: Vec<(CString, u64)> = self
            .binds
            .iter()
            .map(|b| {
                let a = match b.what {
                    What::Tree { ro: true, .. } | What::Path { ro: true, .. } => READ_RIGHTS,
                    _ => u64::MAX,
                };
                (b.target.clone(), a)
            })
            .collect();
        for s in &self.shadows {
            let a = if s.ro_entries {
                u64::MAX
            } else {
                access_at(&s.dir)
            };
            if a != 0 {
                out.push((s.dir_c.clone(), a));
            }
        }
        out
    }
}

/// Makes the bind mount at `target` read-only, keeping the flags it has:
/// in a user namespace the source's nosuid/nodev/noexec are locked, and a
/// remount that drops one is refused.
fn remount_ro(target: &std::ffi::CStr) -> io::Result<()> {
    use rustix::fs::StatVfsMountFlags as V;
    use rustix::mount::{mount_remount, MountFlags as M};
    let have = rustix::fs::statvfs(target)?.f_flag;
    let mut flags = M::BIND | M::RDONLY;
    for (v, m) in [
        (V::NOSUID, M::NOSUID),
        (V::NODEV, M::NODEV),
        (V::NOEXEC, M::NOEXEC),
        (V::NOATIME, M::NOATIME),
        (V::NODIRATIME, M::NODIRATIME),
        (V::RELATIME, M::RELATIME),
    ] {
        if have.contains(v) {
            flags |= m;
        }
    }
    mount_remount(target, flags, c"")?;
    Ok(())
}

impl Drop for Plan {
    fn drop(&mut self) {
        // Only set in a child that failed half-way; the runtime never has any.
        for s in &self.shadows {
            for e in &s.entries {
                let raw = e.tree.swap(-1, Ordering::Relaxed);
                if raw >= 0 {
                    #[allow(unsafe_code)]
                    // SAFETY: as in `apply`: swapped out, so the only owner.
                    drop(unsafe { OwnedFd::from_raw_fd(raw) });
                }
            }
        }
    }
}
