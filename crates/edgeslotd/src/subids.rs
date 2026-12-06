//! A user of its own for every plugin of a runtime that is not root
//! (faz-10/04, D-109). The runtime's user has a range in /etc/subuid and
//! /etc/subgid; each plugin gets one id of it, kept in
//! `<state>/<name>/subid`. The child enters a user namespace of its own,
//! the setuid helpers `newuidmap`/`newgidmap` map that id and the
//! runtime's own (so the child can still hand the runtime's folders over),
//! and the child switches to the plugin's id before exec.

use std::fs;
use std::io::{self, Read, Write};
use std::os::fd::OwnedFd;
use std::path::Path;
use std::process::Command;

/// The runtime user's ranges: (first, count) of uids and of gids.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubIds {
    pub uid: (u32, u32),
    pub gid: (u32, u32),
    /// Folder holding `newuidmap` and `newgidmap`.
    pub tools: &'static str,
}

impl SubIds {
    /// Plugin (uid, gid) for an offset from [`assign`].
    pub fn ids(&self, off: u32) -> (u32, u32) {
        (self.uid.0 + off, self.gid.0 + off)
    }

    fn slots(&self) -> u32 {
        self.uid.1.min(self.gid.1)
    }
}

const TOOL_DIRS: [&str; 4] = ["/usr/bin", "/bin", "/usr/sbin", "/usr/local/bin"];

/// The first range of `name` (or of the numeric `id`) in a subuid/subgid file.
pub fn parse(text: &str, name: Option<&str>, id: u32) -> Option<(u32, u32)> {
    text.lines().find_map(|l| {
        let mut f = l.trim().split(':');
        let (who, start, count) = (f.next()?, f.next()?, f.next()?);
        if Some(who) != name && who != id.to_string() {
            return None;
        }
        let (start, count) = (start.parse().ok()?, count.parse::<u32>().ok()?);
        (count > 0).then_some((start, count))
    })
}

fn user_name(uid: u32) -> Option<String> {
    let text = fs::read_to_string("/etc/passwd").ok()?;
    text.lines().find_map(|l| {
        let mut f = l.split(':');
        let name = f.next()?;
        (f.nth(1)? == uid.to_string()).then(|| name.to_string())
    })
}

/// The ranges of the runtime's user and the helpers, or why there are none.
pub fn find() -> Result<SubIds, String> {
    let uid = rustix::process::getuid().as_raw();
    let name = user_name(uid);
    let range = |file: &str| {
        let text = fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
        parse(&text, name.as_deref(), uid).ok_or_else(|| {
            format!(
                "no range for {} in {file}",
                name.clone().unwrap_or_else(|| uid.to_string())
            )
        })
    };
    let (u, g) = (range("/etc/subuid")?, range("/etc/subgid")?);
    let tools = TOOL_DIRS
        .into_iter()
        .find(|d| {
            Path::new(d).join("newuidmap").exists() && Path::new(d).join("newgidmap").exists()
        })
        .ok_or("newuidmap/newgidmap not installed (package uidmap)")?;
    Ok(SubIds {
        uid: u,
        gid: g,
        tools,
    })
}

/// The plugin's offset in the range: the one kept in its state folder, or
/// the lowest one no other plugin of `state_dir` holds.
pub fn assign(state_dir: &Path, name: &str, ids: &SubIds) -> io::Result<u32> {
    let file = state_dir.join(name).join("subid");
    let read = |p: &Path| -> Option<u32> { fs::read_to_string(p).ok()?.trim().parse().ok() };
    if let Some(off) = read(&file).filter(|o| *o < ids.slots()) {
        return Ok(off);
    }
    let mut taken = Vec::new();
    for e in fs::read_dir(state_dir)?.flatten() {
        if e.file_name() != name {
            taken.extend(read(&e.path().join("subid")));
        }
    }
    let off = (0..ids.slots())
        .find(|o| !taken.contains(o))
        .ok_or_else(|| io::Error::other("every id of the subuid range is in use"))?;
    fs::create_dir_all(file.parent().unwrap_or(state_dir))?;
    fs::write(&file, format!("{off}\n"))?;
    Ok(off)
}

/// The child's ends of the handshake: it writes its pid on the first,
/// then waits for one byte on the second.
pub struct ChildEnds {
    report: OwnedFd,
    go: OwnedFd,
}

/// Starts a thread that maps the plugin's ids (and the runtime's own) into
/// the user namespace of the child that reports its pid on the returned
/// ends. The thread ends when the child's ends are closed.
pub fn map_helper(ids: SubIds, off: u32) -> io::Result<ChildEnds> {
    use rustix::pipe::{pipe_with, PipeFlags};
    let (report_rd, report) = pipe_with(PipeFlags::CLOEXEC)?;
    let (go, go_wr) = pipe_with(PipeFlags::CLOEXEC)?;
    std::thread::Builder::new()
        .name("idmap".into())
        .stack_size(64 * 1024)
        .spawn(move || {
            let mut pid = [0u8; 4];
            if fs::File::from(report_rd).read_exact(&mut pid).is_err() {
                return; // The child did not get that far.
            }
            match write_maps(&ids, off, i32::from_ne_bytes(pid)) {
                Ok(()) => {
                    let _ = fs::File::from(go_wr).write_all(b"1");
                }
                Err(e) => eprintln!("edgeslotd: {e}"),
            }
        })?;
    Ok(ChildEnds { report, go })
}

fn write_maps(ids: &SubIds, off: u32, pid: i32) -> Result<(), String> {
    let (u, g) = ids.ids(off);
    let (ru, rg) = (
        rustix::process::getuid().as_raw(),
        rustix::process::getgid().as_raw(),
    );
    for (tool, id, own) in [("newuidmap", u, ru), ("newgidmap", g, rg)] {
        let out = Command::new(Path::new(ids.tools).join(tool))
            .args([pid.to_string(), id.to_string(), id.to_string(), "1".into()])
            .args([own.to_string(), own.to_string(), "1".into()])
            .output()
            .map_err(|e| format!("{tool}: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "{tool}: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
    }
    Ok(())
}

/// In the forked child: a user namespace of its own, mapped by the helper
/// thread of [`map_helper`]. Raw syscalls only.
#[allow(unsafe_code)]
pub fn enter(ends: &ChildEnds) -> io::Result<()> {
    // SAFETY: the child is single-threaded (a requirement of NEWUSER too).
    unsafe { rustix::thread::unshare_unsafe(rustix::thread::UnshareFlags::NEWUSER)? };
    let pid = rustix::process::getpid().as_raw_nonzero().get();
    rustix::io::write(&ends.report, &pid.to_ne_bytes())?;
    let mut b = [0u8; 1];
    match rustix::io::read(&ends.go, &mut b)? {
        1 if b[0] == b'1' => Ok(()),
        _ => Err(io::Error::other("the uid/gid maps were not written")),
    }
}

/// Can a child get the first id of the range? Runs the whole handshake
/// and the switch, then stops before exec.
#[allow(unsafe_code)]
pub fn probe(ids: SubIds) -> Result<(), String> {
    const SUPPORTED: i32 = 125;
    let ends = map_helper(ids, 0).map_err(|e| e.to_string())?;
    let (u, g) = ids.ids(0);
    let mut cmd = Command::new("/");
    // SAFETY: same constraints as `ChildSetup::install`: raw syscalls on
    // descriptors and integers prepared before the fork.
    unsafe {
        use std::os::unix::process::CommandExt;
        cmd.pre_exec(move || {
            enter(&ends)?;
            rustix::thread::set_thread_groups(&[])?;
            rustix::thread::set_thread_gid(rustix::process::Gid::from_raw(g))?;
            rustix::thread::set_thread_uid(rustix::process::Uid::from_raw(u))?;
            Err(io::Error::from_raw_os_error(SUPPORTED))
        });
    }
    match cmd.spawn() {
        Err(e) if e.raw_os_error() == Some(SUPPORTED) => Ok(()),
        Err(e) => Err(format!("a child cannot take uid {u}: {e}")),
        Ok(_) => Err("probe exec'd".into()),
    }
}

/// [`find`] and [`probe`], once per process.
pub fn usable() -> Result<SubIds, String> {
    static IDS: std::sync::OnceLock<Result<SubIds, String>> = std::sync::OnceLock::new();
    IDS.get_or_init(|| {
        let ids = find()?;
        probe(ids)?;
        Ok(ids)
    })
    .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_are_found_by_name_or_uid() {
        let t = "# x\nalice:100000:65536\n1001:200000:10\nbob:300000:0\n";
        assert_eq!(parse(t, Some("alice"), 1000), Some((100000, 65536)));
        assert_eq!(parse(t, Some("carol"), 1001), Some((200000, 10)));
        assert_eq!(parse(t, Some("bob"), 7), None);
        assert_eq!(parse(t, None, 5), None);
    }

    #[test]
    fn offsets_stay_with_their_plugin() {
        let d = std::env::temp_dir().join(format!("edgeslot-subid-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let ids = SubIds {
            uid: (100000, 3),
            gid: (200000, 2),
            tools: "/usr/bin",
        };
        assert_eq!(assign(&d, "a", &ids).unwrap(), 0);
        assert_eq!(assign(&d, "b", &ids).unwrap(), 1);
        assert_eq!(assign(&d, "a", &ids).unwrap(), 0);
        assert_eq!(ids.ids(1), (100001, 200001));
        // Two slots (the smaller of the ranges): a third plugin has none.
        assert!(assign(&d, "c", &ids).is_err());
        let _ = fs::remove_dir_all(&d);
    }
}
