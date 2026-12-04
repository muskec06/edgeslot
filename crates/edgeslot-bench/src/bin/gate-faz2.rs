//! Phase 2 gate (faz-2/06): package -> signature -> atomic install ->
//! rollback -> runtime update, end to end with the real edgeslotd. A Rust
//! binary so the same gate runs on x86 and inside the ARM VMs.
//!
//! The plugin under test is this binary itself (`gate-faz2 plugin <mode>`):
//! `ok` says Hello and stays, `sleep` never says Hello, `crash` exits 3,
//! `late-crash <ms>` says Hello and exits 3 later.
//!
//! Checks: a 4-arch package unpacks this machine's binary; unsigned, wrongly
//! signed and corrupted packages are refused without writing; an installer
//! killed at random moments always leaves the old or the new version,
//! complete; bad versions roll back under the running daemon and a good one
//! is kept; the runtime updates itself in place, refuses a broken build and
//! rolls back one that dies during its trial; daemon RSS <= 5 MB. Reports
//! the plugin outage of a runtime update.
//!
//! Usage: gate-faz2 [--bin-dir DIR] [--out FILE] [--rounds N]
//! (DIR holds edgeslotd; default: this binary's folder)

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use edgeslotd::install::{self, CURRENT, STATUS_FILE};
use edgeslotd::package;
use edgeslotd::sign::{self, Signer, Trust};

fn plugin_mode(args: &[String]) -> ! {
    let mode = args.first().map_or("", String::as_str);
    let hello = || edgeslot_sdk::Client::from_env().expect("hello");
    match mode {
        "ok" => {
            let _c = hello();
            loop {
                std::thread::sleep(Duration::from_secs(3600));
            }
        }
        "late-crash" => {
            let _c = hello();
            let ms = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1000);
            std::thread::sleep(Duration::from_millis(ms));
            std::process::exit(3);
        }
        "crash" => std::process::exit(3),
        _ => loop {
            std::thread::sleep(Duration::from_secs(3600));
        },
    }
}

struct Gate {
    checks: Vec<(String, bool, String)>,
}

impl Gate {
    fn check(&mut self, name: &str, ok: bool, detail: String) {
        eprintln!("{} {name}: {detail}", if ok { "PASS" } else { "FAIL" });
        self.checks.push((name.into(), ok, detail));
    }
}

fn machine() -> String {
    match fs::read_to_string("/proc/device-tree/model") {
        Ok(m) if !m.contains("dummy-virt") => format!("board: {}", m.trim_end_matches('\0').trim()),
        Ok(_) => "qemu virt machine (emulated), not a board".into(),
        Err(_) => "development machine, not a board".into(),
    }
}

fn rss_kb(pid: u32) -> Option<u64> {
    let s = fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).ok()?;
    s.lines()
        .find(|l| l.starts_with("Rss:"))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

/// Non-zombie children of `pid` whose command line contains `needle`.
fn children(pid: u32, needle: &str) -> Vec<u32> {
    let mut out = Vec::new();
    for e in fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Ok(p) = e.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        let Ok(stat) = fs::read_to_string(format!("/proc/{p}/stat")) else {
            continue;
        };
        let f: Vec<&str> = stat
            .rsplit_once(')')
            .map_or("", |x| x.1)
            .split_whitespace()
            .collect();
        if f.get(1) != Some(&pid.to_string().as_str()) || f.first() == Some(&"Z") {
            continue;
        }
        let cmd = fs::read(format!("/proc/{p}/cmdline")).unwrap_or_default();
        if String::from_utf8_lossy(&cmd).contains(needle) {
            out.push(p);
        }
    }
    out
}

/// A fake executable of `arch` (only the ELF header matters for packing).
fn fake_elf(path: &Path, arch: &str) {
    let (class, machine): (u8, u16) = match arch {
        "x86_64" => (2, 0x3E),
        "i686" => (1, 3),
        "aarch64" => (2, 0xB7),
        _ => (1, 0x28),
    };
    let mut h = vec![0u8; 128];
    h[..4].copy_from_slice(b"\x7fELF");
    h[4] = class;
    h[5] = 1;
    h[18..20].copy_from_slice(&machine.to_le_bytes());
    fs::write(path, h).unwrap();
}

/// A plugin source folder: manifest `name`/`version`, running this binary
/// in `mode`, with `extra` manifest text.
fn plugin_src(work: &Path, name: &str, version: &str, mode: &str, extra: &str) -> PathBuf {
    let src = work.join(format!("src-{name}-{version}"));
    let _ = fs::remove_dir_all(&src);
    fs::create_dir_all(&src).unwrap();
    fs::write(
        src.join("slot.toml"),
        format!("name = \"{name}\"\nversion = \"{version}\"\nexec = \"{name}\"\nargs = [\"plugin\", {mode}]\n{extra}"),
    )
    .unwrap();
    fs::write(src.join("version.txt"), version).unwrap();
    src
}

/// Packs `src` with this binary, signed by `signer`.
fn pack(src: &Path, out: &Path, signer: &Signer) -> package::Package {
    let me = std::env::current_exe().unwrap();
    package::pack(src, &[me], out, Some(signer)).unwrap()
}

/// The current version of `<root>/<name>` if it is complete and consistent.
fn consistent(root: &Path, name: &str, me: &[u8]) -> Result<Option<String>, String> {
    let slot = root.join(name);
    let Ok(v) = fs::read_link(slot.join(CURRENT)) else {
        return Ok(None);
    };
    let v = v.to_string_lossy().into_owned();
    let dir = slot.join(&v);
    let text = fs::read_to_string(dir.join("slot.toml")).map_err(|e| format!("{v}: {e}"))?;
    if !text.contains(&format!("version = \"{v}\"")) {
        return Err(format!("{v}: manifest of another version"));
    }
    if fs::read_to_string(dir.join("version.txt")).ok().as_deref() != Some(v.as_str()) {
        return Err(format!("{v}: data file wrong"));
    }
    if fs::read(dir.join(name)).ok().as_deref() != Some(me) {
        return Err(format!("{v}: binary wrong"));
    }
    Ok(Some(v))
}

struct Daemon {
    child: Child,
    log: PathBuf,
    cmd: Vec<String>,
    restarts: u32,
}

impl Daemon {
    fn start(cmd: Vec<String>, log: PathBuf) -> Self {
        let child = Self::spawn(&cmd, &log);
        Self {
            child,
            log,
            cmd,
            restarts: 0,
        }
    }

    fn spawn(cmd: &[String], log: &Path) -> Child {
        Command::new(&cmd[0])
            .args(&cmd[1..])
            .stdout(Stdio::null())
            .stderr(
                fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(log)
                    .unwrap(),
            )
            .spawn()
            .unwrap()
    }

    /// Like systemd's Restart=always.
    fn keep_running(&mut self) {
        if matches!(self.child.try_wait(), Ok(Some(_))) {
            std::thread::sleep(Duration::from_millis(200));
            self.child = Self::spawn(&self.cmd, &self.log);
            self.restarts += 1;
        }
    }

    fn wait_log(&mut self, text: &str, secs: u64) -> bool {
        let end = Instant::now() + Duration::from_secs(secs);
        while Instant::now() < end {
            self.keep_running();
            if fs::read_to_string(&self.log)
                .unwrap_or_default()
                .contains(text)
            {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    fn wait_plugin(&mut self, needle: &str, secs: u64) -> Option<u32> {
        let end = Instant::now() + Duration::from_secs(secs);
        while Instant::now() < end {
            self.keep_running();
            if let Some(p) = children(self.child.id(), needle).first() {
                return Some(*p);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        None
    }

    fn stop(mut self) -> bool {
        let pid = rustix::process::Pid::from_raw(self.child.id() as i32).unwrap();
        let _ = rustix::process::kill_process(pid, rustix::process::Signal::TERM);
        let end = Instant::now() + Duration::from_secs(15);
        while Instant::now() < end {
            if let Ok(Some(s)) = self.child.try_wait() {
                return s.success();
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        false
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("plugin") {
        plugin_mode(&args[1..]);
    }
    let opt = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1).cloned())
    };
    let me = std::env::current_exe().unwrap();
    let bins = opt("--bin-dir")
        .map(PathBuf::from)
        .unwrap_or_else(|| me.parent().unwrap().to_path_buf());
    let edgeslotd = bins.join("edgeslotd");
    let rounds: u32 = opt("--rounds").and_then(|s| s.parse().ok()).unwrap_or(30);
    let work = std::env::temp_dir().join(format!("edgeslot-gate2-{}", std::process::id()));
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(work.join("trusted")).unwrap();
    let me_bytes = fs::read(&me).unwrap();
    let mut g = Gate { checks: Vec::new() };

    let (key, _) = sign::keygen(&work.join("trusted/release"), "gate").unwrap();
    let signer = Signer::load(&key).unwrap();
    let trust = Trust::from_dir(&work.join("trusted")).unwrap();
    fs::create_dir_all(work.join("other")).unwrap();
    let (other_key, _) = sign::keygen(&work.join("other/x"), "").unwrap();

    // 1. A package for four architectures unpacks this machine's binary.
    {
        let native = package::native_arch();
        let src = plugin_src(&work, "meter", "1", "\"ok\"", "");
        let mut bins4 = vec![me.clone()];
        for a in ["aarch64", "armv7", "x86_64", "i686"] {
            if a != native {
                let p = work.join(format!("fake-{a}"));
                fake_elf(&p, a);
                bins4.push(p);
            }
        }
        let out = work.join("four.slot");
        let p = package::pack(&src, &bins4, &out, Some(&signer)).unwrap();
        let dest = work.join("four-out");
        let r = package::extract(&out, &dest, None, &trust);
        let ok = p.arches.len() == 4
            && r.as_ref().is_ok_and(|(_, a, _)| a == native)
            && fs::read(dest.join("meter")).ok().as_deref() == Some(&me_bytes[..]);
        g.check(
            "package_four_arches",
            ok,
            format!("arches {:?}, unpacked {:?}", p.arches, r.map(|x| x.1)),
        );
    }

    // 2. Unsigned, wrongly signed and corrupted packages are refused.
    {
        let src = plugin_src(&work, "meter", "1", "\"ok\"", "");
        let unsigned = work.join("unsigned.slot");
        package::pack(&src, std::slice::from_ref(&me), &unsigned, None).unwrap();
        let wrong = work.join("wrong.slot");
        pack(&src, &wrong, &Signer::load(&other_key).unwrap());
        let good = work.join("good.slot");
        pack(&src, &good, &signer);
        let mut bytes = fs::read(&good).unwrap();
        let at = bytes.len() / 2;
        bytes[at] ^= 0x40;
        let corrupt = work.join("corrupt.slot");
        fs::write(&corrupt, &bytes).unwrap();
        let mut detail = Vec::new();
        let mut ok = true;
        for (what, f) in [
            ("unsigned", &unsigned),
            ("wrong key", &wrong),
            ("corrupt", &corrupt),
        ] {
            let root = work.join(format!("refuse-{}", what.replace(' ', "-")));
            let e = install::install(f, &root, &trust);
            let wrote = root.join("meter").exists();
            ok &= e.is_err() && !wrote;
            detail.push(format!(
                "{what}: {}",
                e.err().unwrap_or_else(|| "ACCEPTED".into())
            ));
        }
        let accepted = install::install(&good, &work.join("refuse-good"), &trust).is_ok();
        ok &= accepted;
        detail.push(format!("signed: accepted={accepted}"));
        g.check("bad_packages_refused", ok, detail.join("; "));
    }

    // 3. The installer killed at random moments: old or new, complete.
    {
        let v1 = work.join("k1.slot");
        pack(&plugin_src(&work, "meter", "1", "\"ok\"", ""), &v1, &signer);
        let v2 = work.join("k2.slot");
        pack(&plugin_src(&work, "meter", "2", "\"ok\"", ""), &v2, &signer);
        let install_cmd = |root: &Path| {
            let mut c = Command::new(&edgeslotd);
            c.args([
                "install",
                v2.to_str().unwrap(),
                "--root",
                root.to_str().unwrap(),
            ])
            .args(["--trust", work.join("trusted").to_str().unwrap()])
            .stdout(Stdio::null())
            .stderr(Stdio::null());
            c
        };
        // How long one install takes, to spread the kills over it.
        let root = work.join("kill-probe");
        install::install(&v1, &root, &trust).unwrap();
        let t0 = Instant::now();
        let full = install_cmd(&root).status().unwrap().success();
        let span = t0.elapsed().max(Duration::from_millis(5));
        let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
        let (mut old, mut new, mut bad) = (0, 0, Vec::new());
        for i in 0..rounds {
            let root = work.join(format!("kill-{i}"));
            install::install(&v1, &root, &trust).unwrap();
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let delay = span.mul_f64((x % 1000) as f64 / 1000.0 * 1.2);
            let mut c = install_cmd(&root).spawn().unwrap();
            std::thread::sleep(delay);
            let _ = c.kill();
            let _ = c.wait();
            let res = install::recover(&root).and_then(|()| consistent(&root, "meter", &me_bytes));
            match res {
                Ok(Some(v)) if v == "1" => old += 1,
                Ok(Some(v)) if v == "2" => new += 1,
                other => bad.push(format!("round {i}: {other:?}")),
            }
            let leftovers: Vec<String> = fs::read_dir(root.join("meter"))
                .unwrap()
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.starts_with(".tmp-") || n.ends_with(".new"))
                .collect();
            if !leftovers.is_empty() {
                bad.push(format!("round {i}: leftovers {leftovers:?}"));
            }
            let _ = fs::remove_dir_all(&root);
        }
        g.check(
            "install_survives_random_kill",
            full && bad.is_empty(),
            format!(
                "{rounds} kills over {} ms: {old} old, {new} new, {} inconsistent {bad:?}",
                span.as_millis(),
                bad.len()
            ),
        );
    }

    // 4. Under the running daemon: good version kept, bad ones rolled back.
    let daemon_rss;
    {
        let root = work.join("slots");
        let health = "[health]\nready_seconds = 10\nstable_seconds = 2\n";
        let v = |ver: &str, mode: &str, h: &str| {
            let out = work.join(format!("rb-{ver}.slot"));
            pack(&plugin_src(&work, "meter", ver, mode, h), &out, &signer);
            out
        };
        install::install(&v("1", "\"ok\"", health), &root, &trust).unwrap();
        let cmd = vec![
            edgeslotd.to_string_lossy().into_owned(),
            "run".into(),
            root.to_string_lossy().into_owned(),
            "--state-dir".into(),
            work.join("state").to_string_lossy().into_owned(),
        ];
        let mut d = Daemon::start(cmd, work.join("rb.log"));
        let mut detail = Vec::new();
        let mut ok = d.wait_plugin("/meter/1/meter", 20).is_some();
        let cur = || {
            fs::read_link(root.join("meter").join(CURRENT))
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        install::install(&v("2", "\"ok\"", health), &root, &trust).unwrap();
        let kept = d.wait_log("meter: 2 healthy, kept", 30);
        ok &= kept && cur() == "2";
        detail.push(format!("good 2 kept={kept}"));
        for (ver, mode, h, why) in [
            ("3", "\"crash\"", health, "crashed"),
            (
                "4",
                "\"sleep\"",
                "[health]\nready_seconds = 3\n",
                "no Hello",
            ),
            (
                "5",
                "\"late-crash\", \"1500\"",
                "[health]\nready_seconds = 10\nstable_seconds = 8\n",
                "crashed",
            ),
        ] {
            install::install(&v(ver, mode, h), &root, &trust).unwrap();
            let back =
                d.wait_log(&format!("meter: {ver} {why}"), 30) && d.wait_log("rolled back to 2", 5);
            let st = fs::read_to_string(root.join("meter").join(STATUS_FILE)).unwrap_or_default();
            let fine = back
                && cur() == "2"
                && st.contains("rolled_back")
                && !root.join("meter").join(ver).exists();
            ok &= fine;
            detail.push(format!("bad {ver} ({why}) rolled back={fine}"));
        }
        ok &= d.wait_plugin("/meter/2/meter", 20).is_some();
        daemon_rss = rss_kb(d.child.id());
        let clean = d.stop();
        ok &= clean;
        g.check(
            "rollback_under_daemon",
            ok,
            format!("{}; clean stop={clean}", detail.join("; ")),
        );
    }

    // 5. The runtime updates itself.
    let outage_ms;
    {
        let root = work.join("runtime");
        let rt = |ver: &str, body: &str, stable: u32| {
            let src = work.join(format!("rt-{ver}"));
            fs::create_dir_all(&src).unwrap();
            fs::write(
                src.join("slot.toml"),
                format!("name = \"edgeslotd\"\nversion = \"{ver}\"\nexec = \"edgeslotd\"\n[health]\nstable_seconds = {stable}\n"),
            )
            .unwrap();
            fs::write(
                src.join("edgeslotd"),
                format!(
                    "#!/bin/sh\nunset EDGESLOT_TEST_ABORT_AFTER_MS\n{body}\nexec \"{}\" \"$@\"\n",
                    edgeslotd.display()
                ),
            )
            .unwrap();
            let out = work.join(format!("rt-{ver}.slot"));
            package::pack(&src, &[], &out, Some(&signer)).unwrap();
            out
        };
        let plugins = work.join("rt-plugins/p");
        fs::create_dir_all(&plugins).unwrap();
        fs::write(
            plugins.join("slot.toml"),
            format!(
                "name = \"p\"\nversion = \"1\"\nexec = {:?}\nargs = [\"plugin\", \"ok\"]\n",
                me.display().to_string()
            ),
        )
        .unwrap();
        install::install(&rt("1", "", 1), &root, &trust).unwrap();
        let slot = root.join("edgeslotd");
        let cmd = vec![
            slot.join(CURRENT)
                .join("edgeslotd")
                .to_string_lossy()
                .into_owned(),
            "run".into(),
            work.join("rt-plugins").to_string_lossy().into_owned(),
            "--state-dir".into(),
            work.join("rt-state").to_string_lossy().into_owned(),
            "--runtime-root".into(),
            root.to_string_lossy().into_owned(),
        ];
        let needle = "plugin\0ok";
        let mut d = Daemon::start(cmd, work.join("rt.log"));
        let mut detail = Vec::new();
        let p1 = d.wait_plugin(needle, 20);
        let pid = d.child.id();
        let cur = || {
            fs::read_link(slot.join(CURRENT))
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        // Broken build: refused, plugin untouched.
        install::install(&rt("2", "echo broken; exit 1", 1), &root, &trust).unwrap();
        let refused = d.wait_log("runtime 2: not applied", 20) && cur() == "1";
        let untouched = children(d.child.id(), needle).first().copied() == p1;
        detail.push(format!(
            "broken refused={refused} plugin untouched={untouched}"
        ));
        let mut ok = p1.is_some() && refused && untouched;
        // Good build: exec in place; measure the plugin gap.
        install::install(&rt("3", "", 2), &root, &trust).unwrap();
        let end = Instant::now() + Duration::from_secs(20);
        while children(d.child.id(), needle).first().copied() == p1 && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(1));
        }
        let gone = Instant::now();
        let p3 = d.wait_plugin(needle, 20);
        outage_ms = p3.map(|_| gone.elapsed().as_millis());
        let kept = d.wait_log("runtime 3: healthy, kept", 30) && cur() == "3";
        let same_pid = d.child.id() == pid && d.restarts == 0;
        detail.push(format!(
            "good kept={kept} same pid={same_pid} outage={outage_ms:?} ms"
        ));
        ok &= kept && same_pid && p3.is_some();
        // Dies during its trial: back to 3 after the restart.
        install::install(
            &rt("4", "export EDGESLOT_TEST_ABORT_AFTER_MS=1500", 10),
            &root,
            &trust,
        )
        .unwrap();
        let back = d.wait_log("rolling back to 3", 40) && cur() == "3";
        let up = d.wait_plugin(needle, 20).is_some();
        detail.push(format!(
            "dying build rolled back={back} restarts={} plugin up={up}",
            d.restarts
        ));
        ok &= back && up;
        let clean = d.stop();
        ok &= clean;
        g.check("runtime_self_update", ok, detail.join("; "));
    }

    g.check(
        "daemon_rss_at_most_5mb",
        daemon_rss.is_some_and(|r| r <= 5 * 1024),
        format!("edgeslotd {daemon_rss:?} KB (RSS, one plugin)"),
    );

    let passed = g.checks.iter().all(|c| c.1);
    let checks: Vec<String> = g
        .checks
        .iter()
        .map(|(n, ok, d)| {
            format!(
                "{{\"name\":{n:?},\"ok\":{ok},\"detail\":{:?}}}",
                d.replace('"', "'")
            )
        })
        .collect();
    let kernel = fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    let json = format!(
        "{{\"bench\":\"gate-faz2\",\"machine\":{:?},\"arch\":{:?},\"kernel\":{:?},\"passed\":{passed},\
         \"checks\":[{}],\"runtime_update_outage_ms\":{},\"daemon_rss_kb\":{}}}",
        machine(),
        std::env::consts::ARCH,
        kernel.trim(),
        checks.join(","),
        outage_ms.map_or("null".into(), |v| v.to_string()),
        daemon_rss.map_or("null".into(), |v| v.to_string()),
    );
    println!("{json}");
    if let Some(out) = opt("--out") {
        fs::write(out, format!("{json}\n")).unwrap();
    }
    let _ = fs::remove_dir_all(&work);
    std::process::exit(if passed { 0 } else { 1 });
}
