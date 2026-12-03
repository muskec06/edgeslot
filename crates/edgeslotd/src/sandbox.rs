//! Restrictions applied to every plugin right before `exec`:
//!
//! - **Landlock** (files): read/execute under the system directories, the
//!   plugin's own folder and executable and `needs.read`; full access only
//!   in its work dir and `needs.write`. On ABI 4+ TCP bind/connect is also
//!   denied unless `net = "open"`/`"local"`; on ABI 6+ signals to processes
//!   outside the plugin are blocked.
//! - **seccomp** (system calls): a deny list of calls a plugin never needs
//!   (mounts, namespaces, module loading, ptrace, bpf, io_uring, clock
//!   setting, ...) answering EPERM; with `net = "none"` also IPv4/IPv6 and
//!   packet sockets. Everything else is allowed.
//! - `no_new_privs`, so set-uid programs cannot regain privileges.
//!
//! Everything is prepared in the runtime (ruleset fd, BPF program); the
//! forked child only issues three system calls ([`Prepared::apply`]).

use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::path::{Path, PathBuf};

/// What the kernel offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Support {
    /// Landlock ABI version, 0 = unavailable.
    pub landlock_abi: u32,
    pub seccomp: bool,
}

impl Support {
    /// The first missing feature, if any (a `strict` plugin will not start).
    pub fn missing(self) -> Option<&'static str> {
        if self.landlock_abi == 0 {
            Some("Landlock")
        } else if !self.seccomp {
            Some("seccomp")
        } else {
            None
        }
    }
}

/// One plugin's file and network allowances.
#[derive(Debug, Clone, Default)]
pub struct Rules {
    /// Directories that may only be listed (no file in them opened).
    pub list: Vec<PathBuf>,
    pub read: Vec<PathBuf>,
    pub write: Vec<PathBuf>,
    /// Allow creating IPv4/IPv6 sockets and TCP bind/connect.
    pub net: bool,
}

/// System locations every program may read and execute from.
pub const SYSTEM_READ: [&str; 9] = [
    "/usr", "/lib", "/lib64", "/lib32", "/bin", "/sbin", "/etc", "/opt", "/proc",
];

/// Device nodes a plugin may read and write by path (see also `private_dev`).
pub const DEV_RW: [&str; 6] = [
    "/dev/null",
    "/dev/zero",
    "/dev/full",
    "/dev/random",
    "/dev/urandom",
    "/dev/shm",
];

// ---- Landlock ----------------------------------------------------------

const LL_CREATE_RULESET_VERSION: u32 = 1;
const LL_RULE_PATH_BENEATH: libc::c_int = 1;

const FS_EXECUTE: u64 = 1 << 0;
const FS_WRITE_FILE: u64 = 1 << 1;
const FS_READ_FILE: u64 = 1 << 2;
const FS_READ_DIR: u64 = 1 << 3;
const FS_V1_ALL: u64 = (1 << 13) - 1;
const FS_REFER: u64 = 1 << 13;
const FS_TRUNCATE: u64 = 1 << 14;
/// Rights that apply to regular files (others are for directories only).
const FS_FILE_RIGHTS: u64 = FS_EXECUTE | FS_WRITE_FILE | FS_READ_FILE | FS_TRUNCATE;
const NET_BIND_TCP: u64 = 1;
const NET_CONNECT_TCP: u64 = 2;
const SCOPE_ABSTRACT_UNIX: u64 = 1;
const SCOPE_SIGNAL: u64 = 2;

#[repr(C)]
struct RulesetAttr {
    handled_access_fs: u64,
    handled_access_net: u64,
    scoped: u64,
}

#[repr(C, packed)]
struct PathBeneathAttr {
    allowed_access: u64,
    parent_fd: i32,
}

#[allow(unsafe_code)]
fn landlock_abi() -> u32 {
    // SAFETY: with the VERSION flag the kernel reads no memory (null attr,
    // size 0) and only returns an integer.
    let r = unsafe {
        libc::syscall(
            libc::SYS_landlock_create_ruleset,
            std::ptr::null::<RulesetAttr>(),
            0usize,
            LL_CREATE_RULESET_VERSION,
        )
    };
    u32::try_from(r).unwrap_or(0)
}

fn handled_fs(abi: u32) -> u64 {
    // IOCTL_DEV (ABI 5) is left unhandled: device fds are opened by the
    // runtime anyway, and ioctls on /dev/null and friends stay harmless.
    let mut fs = FS_V1_ALL;
    if abi >= 2 {
        fs |= FS_REFER;
    }
    if abi >= 3 {
        fs |= FS_TRUNCATE;
    }
    fs
}

/// Builds a Landlock ruleset fd for `rules` (in the runtime, not the child).
#[allow(unsafe_code)]
pub fn landlock_ruleset(abi: u32, rules: &Rules) -> io::Result<OwnedFd> {
    let fs = handled_fs(abi);
    HANDLED_FS.store(fs, std::sync::atomic::Ordering::Relaxed);
    let attr = RulesetAttr {
        handled_access_fs: fs,
        handled_access_net: if abi >= 4 && !rules.net {
            NET_BIND_TCP | NET_CONNECT_TCP
        } else {
            0
        },
        scoped: if abi >= 6 {
            SCOPE_ABSTRACT_UNIX | SCOPE_SIGNAL
        } else {
            0
        },
    };
    let size = match abi {
        0..=3 => 8,
        4 | 5 => 16,
        _ => 24,
    };
    // SAFETY: `attr` is a live repr(C) struct of at least `size` bytes.
    let fd = unsafe {
        libc::syscall(
            libc::SYS_landlock_create_ruleset,
            &attr as *const RulesetAttr,
            size as libc::size_t,
            0u32,
        )
    };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the kernel just returned this fd to us; nothing else owns it.
    let ruleset = unsafe { OwnedFd::from_raw_fd(fd as i32) };
    let read = FS_EXECUTE | FS_READ_FILE | FS_READ_DIR;
    for (paths, access) in [
        (&rules.list, FS_READ_DIR),
        (&rules.read, read),
        (&rules.write, fs),
    ] {
        for p in paths {
            add_path(&ruleset, p, access)?;
        }
    }
    Ok(ruleset)
}

/// Paths whose rules are (re)added in the child, after its private /dev
/// exists: a tmpfs mounted there is a different inode than the runtime's.
const CHILD_RULES: [(&std::ffi::CStr, u64); 2] = [(c"/dev", FS_READ_DIR), (c"/dev/shm", u64::MAX)];

fn add_path(ruleset: &OwnedFd, path: &Path, access: u64) -> io::Result<()> {
    add_path_raw(ruleset, path, access)
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", path.display())))
}

/// Allocation-free (usable between fork and exec). `access` is clipped to
/// what the ruleset handles and, for files, to file rights.
#[allow(unsafe_code)]
fn add_path_raw<P: rustix::path::Arg>(ruleset: &OwnedFd, path: P, access: u64) -> io::Result<()> {
    let target = match rustix::fs::open(
        path,
        rustix::fs::OFlags::PATH | rustix::fs::OFlags::CLOEXEC,
        rustix::fs::Mode::empty(),
    ) {
        Ok(fd) => fd,
        // Not on this system (e.g. /lib64 on ARM): nothing to allow.
        Err(rustix::io::Errno::NOENT) => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    let is_dir = rustix::fs::fstat(&target)
        .map(|st| {
            rustix::fs::FileType::from_raw_mode(st.st_mode) == rustix::fs::FileType::Directory
        })
        .unwrap_or(false);
    let access = access & HANDLED_FS.load(std::sync::atomic::Ordering::Relaxed);
    let attr = PathBeneathAttr {
        allowed_access: if is_dir {
            access
        } else {
            access & FS_FILE_RIGHTS
        },
        parent_fd: target.as_raw_fd(),
    };
    // SAFETY: `attr` is a live packed struct as the kernel ABI requires; both
    // fds are open for the duration of the call.
    let r = unsafe {
        libc::syscall(
            libc::SYS_landlock_add_rule,
            ruleset.as_raw_fd(),
            LL_RULE_PATH_BENEATH,
            &attr as *const PathBeneathAttr,
            0u32,
        )
    };
    if r < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Rights the rulesets of this process handle (set by `landlock_ruleset`).
static HANDLED_FS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

// ---- seccomp -------------------------------------------------------------

#[cfg(target_arch = "x86_64")]
const AUDIT_ARCH: u32 = 0xC000_003E;
#[cfg(target_arch = "aarch64")]
const AUDIT_ARCH: u32 = 0xC000_00B7;
#[cfg(target_arch = "arm")]
const AUDIT_ARCH: u32 = 0x4000_0028;

const RET_ALLOW: u32 = 0x7fff_0000;
const RET_ERRNO: u32 = 0x0005_0000;

/// System calls no plugin needs; they fail with EPERM.
fn denied_syscalls() -> Vec<libc::c_long> {
    #[cfg_attr(target_arch = "arm", allow(unused_mut))]
    let mut v = vec![
        libc::SYS_mount,
        libc::SYS_umount2,
        libc::SYS_pivot_root,
        libc::SYS_chroot,
        libc::SYS_ptrace,
        libc::SYS_kexec_load,
        libc::SYS_init_module,
        libc::SYS_finit_module,
        libc::SYS_delete_module,
        libc::SYS_reboot,
        libc::SYS_swapon,
        libc::SYS_swapoff,
        libc::SYS_bpf,
        libc::SYS_perf_event_open,
        libc::SYS_keyctl,
        libc::SYS_add_key,
        libc::SYS_request_key,
        libc::SYS_unshare,
        libc::SYS_setns,
        libc::SYS_acct,
        libc::SYS_quotactl,
        libc::SYS_syslog,
        libc::SYS_open_by_handle_at,
        libc::SYS_name_to_handle_at,
        libc::SYS_userfaultfd,
        libc::SYS_process_vm_readv,
        libc::SYS_process_vm_writev,
        libc::SYS_settimeofday,
        libc::SYS_clock_settime,
        libc::SYS_clock_adjtime,
        libc::SYS_adjtimex,
        libc::SYS_io_uring_setup,
        libc::SYS_io_uring_enter,
        libc::SYS_io_uring_register,
        libc::SYS_fsopen,
        libc::SYS_fsmount,
        libc::SYS_fsconfig,
        libc::SYS_fspick,
        libc::SYS_move_mount,
        libc::SYS_open_tree,
        libc::SYS_mount_setattr,
        libc::SYS_sethostname,
        libc::SYS_setdomainname,
        libc::SYS_vhangup,
    ];
    #[cfg(target_arch = "x86_64")]
    v.extend([libc::SYS_iopl, libc::SYS_ioperm, libc::SYS_kexec_file_load]);
    // kexec_file_load is 294 on aarch64 (missing from libc's musl table).
    #[cfg(target_arch = "aarch64")]
    v.push(294);
    v
}

/// One classic-BPF instruction (`struct sock_filter`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Insn {
    code: u16,
    jt: u8,
    jf: u8,
    k: u32,
}

const LD_W_ABS: u16 = 0x20; // BPF_LD | BPF_W | BPF_ABS
const JEQ_K: u16 = 0x15; // BPF_JMP | BPF_JEQ | BPF_K
const JSET_K: u16 = 0x45; // BPF_JMP | BPF_JSET | BPF_K
const RET_K: u16 = 0x06; // BPF_RET | BPF_K

fn stmt(code: u16, k: u32) -> Insn {
    Insn {
        code,
        jt: 0,
        jf: 0,
        k,
    }
}

fn jump(code: u16, k: u32, jt: u8, jf: u8) -> Insn {
    Insn { code, jt, jf, k }
}

const OFF_NR: u32 = 0;
const OFF_ARCH: u32 = 4;
/// Low 32 bits of the first argument (all supported targets are little-endian).
const OFF_ARG0: u32 = 16;

/// Namespace flags a plugin may not pass to clone().
const CLONE_NS_FLAGS: u32 = (libc::CLONE_NEWNS
    | libc::CLONE_NEWUTS
    | libc::CLONE_NEWIPC
    | libc::CLONE_NEWUSER
    | libc::CLONE_NEWPID
    | libc::CLONE_NEWNET
    | libc::CLONE_NEWCGROUP) as u32;

/// The seccomp program for one plugin.
pub fn seccomp_filter(allow_net: bool) -> Vec<Insn> {
    let eperm = RET_ERRNO | libc::EPERM as u32;
    let enosys = RET_ERRNO | libc::ENOSYS as u32;
    let mut p = vec![
        stmt(LD_W_ABS, OFF_ARCH),
        // Another ABI (e.g. 32-bit compat): not covered by this list, refuse.
        jump(JEQ_K, AUDIT_ARCH, 1, 0),
        stmt(RET_K, eperm),
        stmt(LD_W_ABS, OFF_NR),
    ];
    #[cfg(target_arch = "x86_64")]
    {
        // x32 system calls share the arch value; refuse them too.
        p.push(jump(JSET_K, 0x4000_0000, 0, 1));
        p.push(stmt(RET_K, eperm));
    }
    for nr in denied_syscalls() {
        p.push(jump(JEQ_K, nr as u32, 0, 1));
        p.push(stmt(RET_K, eperm));
    }
    // clone3 passes flags in memory BPF cannot read: make libc fall back
    // to clone, whose flags we check.
    p.push(jump(JEQ_K, libc::SYS_clone3 as u32, 0, 1));
    p.push(stmt(RET_K, enosys));
    p.push(jump(JEQ_K, libc::SYS_clone as u32, 0, 3));
    p.push(stmt(LD_W_ABS, OFF_ARG0));
    p.push(jump(JSET_K, CLONE_NS_FLAGS, 0, 1));
    p.push(stmt(RET_K, eperm));
    if !allow_net {
        // Reload nr (the clone branch may have loaded arg0).
        p.push(stmt(LD_W_ABS, OFF_NR));
        p.push(jump(JEQ_K, libc::SYS_socket as u32, 0, 5));
        p.push(stmt(LD_W_ABS, OFF_ARG0));
        p.push(jump(JEQ_K, libc::AF_INET as u32, 2, 0));
        p.push(jump(JEQ_K, libc::AF_INET6 as u32, 1, 0));
        p.push(jump(JEQ_K, libc::AF_PACKET as u32, 0, 1));
        p.push(stmt(RET_K, eperm));
    }
    p.push(stmt(RET_K, RET_ALLOW));
    p
}

// ---- probing and applying --------------------------------------------------

/// Everything a child applies before exec, built in the runtime.
#[derive(Debug, Default)]
pub struct Prepared {
    pub ruleset: Option<OwnedFd>,
    pub filter: Option<Vec<Insn>>,
}

impl Prepared {
    pub fn build(support: Support, rules: &Rules) -> io::Result<Self> {
        Ok(Self {
            ruleset: if support.landlock_abi > 0 {
                Some(landlock_ruleset(support.landlock_abi, rules)?)
            } else {
                None
            },
            filter: support.seccomp.then(|| seccomp_filter(rules.net)),
        })
    }

    /// In the forked child: no_new_privs, Landlock, seccomp (in that order;
    /// the filter would otherwise have to allow the Landlock calls).
    #[allow(unsafe_code)]
    pub fn apply(&self) -> io::Result<()> {
        // SAFETY: plain prctl/syscall invocations with integer arguments or
        // pointers to data owned by `self`, valid for the call. No allocation.
        unsafe {
            if libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0 {
                return Err(io::Error::last_os_error());
            }
            if let Some(rs) = &self.ruleset {
                for (path, access) in CHILD_RULES {
                    add_path_raw(rs, path, access)?;
                }
                if libc::syscall(libc::SYS_landlock_restrict_self, rs.as_raw_fd(), 0u32) != 0 {
                    return Err(io::Error::last_os_error());
                }
            }
            if let Some(f) = &self.filter {
                let prog = libc::sock_fprog {
                    len: f.len() as u16,
                    filter: f.as_ptr() as *mut libc::sock_filter,
                };
                if libc::prctl(
                    libc::PR_SET_SECCOMP,
                    libc::SECCOMP_MODE_FILTER,
                    &prog as *const libc::sock_fprog,
                    0,
                    0,
                ) != 0
                {
                    return Err(io::Error::last_os_error());
                }
            }
        }
        Ok(())
    }
}

/// Finds out what this kernel (or emulator) supports by applying a
/// harmless sandbox in a throwaway child.
#[allow(unsafe_code)]
pub fn probe() -> Support {
    const OK: i32 = 125; // ECANCELED: "worked, stop before exec"
    let abi = landlock_abi();
    let try_it = |prepared: Prepared| {
        let mut cmd = std::process::Command::new("/");
        // SAFETY: the closure only performs the syscalls in `apply`.
        unsafe {
            std::os::unix::process::CommandExt::pre_exec(&mut cmd, move || {
                prepared.apply()?;
                Err(io::Error::from_raw_os_error(OK))
            });
        }
        matches!(cmd.spawn(), Err(e) if e.raw_os_error() == Some(OK))
    };
    let seccomp = try_it(Prepared {
        ruleset: None,
        filter: Some(seccomp_filter(true)),
    });
    let landlock_abi = if abi > 0 {
        let rules = Rules {
            list: vec![],
            read: vec!["/".into()],
            write: vec![],
            net: true,
        };
        let works = landlock_ruleset(abi, &rules).is_ok_and(|rs| {
            try_it(Prepared {
                ruleset: Some(rs),
                filter: None,
            })
        });
        if works {
            abi
        } else {
            0
        }
    } else {
        0
    };
    Support {
        landlock_abi,
        seccomp,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_jumps_stay_inside_the_program() {
        for net in [false, true] {
            let p = seccomp_filter(net);
            for (i, insn) in p.iter().enumerate() {
                if insn.code & 0x07 == 0x05 {
                    assert!(i + 1 + (insn.jt.max(insn.jf) as usize) < p.len());
                }
            }
            assert_eq!(p.last().unwrap(), &stmt(RET_K, RET_ALLOW));
            assert!(p.len() < 4096);
        }
    }

    #[test]
    fn strict_needs_both_features() {
        let full = Support {
            landlock_abi: 1,
            seccomp: true,
        };
        assert_eq!(full.missing(), None);
        assert_eq!(
            Support {
                landlock_abi: 0,
                ..full
            }
            .missing(),
            Some("Landlock")
        );
        assert_eq!(
            Support {
                seccomp: false,
                ..full
            }
            .missing(),
            Some("seccomp")
        );
    }

    #[test]
    fn handled_rights_grow_with_abi() {
        assert_eq!(handled_fs(1), FS_V1_ALL);
        assert!(handled_fs(3) & FS_TRUNCATE != 0);
        assert!(FS_FILE_RIGHTS & !handled_fs(3) == 0);
    }
}
