//! Edgeslot runtime daemon.

use edgeslotd::manifest;
use edgeslotd::supervisor::{Config, Supervisor};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const USAGE: &str = "usage: edgeslotd [--version | --help]\n       edgeslotd check <folder>\n       edgeslotd run <folder> [--state-dir <dir>] [--runtime-root <dir>]\n       edgeslotd features   (what this kernel can enforce, JSON)\n       edgeslotd keygen <name> [--comment <text>]   (writes <name>.key and <name>.pub)\n       edgeslotd pack <plugin-folder> -o <file.slot> [--bin <executable>]... [--sign <name.key>]...\n       edgeslotd inspect <file.slot>\n       edgeslotd unpack <file.slot> <new-folder> [--arch <arch>] [--trust <dir> | --allow-unsigned]\n       edgeslotd install <file.slot> [--root <slots-folder>] [--trust <dir> | --allow-unsigned]";

struct RunArgs {
    dir: PathBuf,
    state_dir: Option<PathBuf>,
    runtime_root: Option<PathBuf>,
}

fn parse_run(args: &[String]) -> Option<RunArgs> {
    let (dir, mut rest) = args.split_first()?;
    let mut r = RunArgs {
        dir: dir.into(),
        state_dir: None,
        runtime_root: std::env::var_os("EDGESLOT_RUNTIME_ROOT").map(PathBuf::from),
    };
    while let [flag, value, tail @ ..] = rest {
        match flag.as_str() {
            "--state-dir" => r.state_dir = Some(value.into()),
            "--runtime-root" => r.runtime_root = Some(value.into()),
            _ => return None,
        }
        rest = tail;
    }
    rest.is_empty().then_some(r)
}

/// Replaces this process with `bin` (same arguments, same pid); returns
/// only on failure.
fn exec_runtime(bin: &Path) -> String {
    use std::os::unix::process::CommandExt;
    let e = std::process::Command::new(bin)
        .args(std::env::args_os().skip(1))
        .exec();
    e.to_string()
}

/// Runs all plugins in `dir` until SIGTERM/SIGINT.
fn run(args: RunArgs) -> ExitCode {
    let RunArgs {
        dir,
        state_dir,
        runtime_root,
    } = args;
    let dir = dir.as_path();
    let mut msgs = Vec::new();
    let mut runtime = runtime_root.map(|root| {
        let (rt, action) = edgeslotd::selfupdate::Runtime::start(&root, &mut msgs);
        for m in msgs.drain(..) {
            eprintln!("edgeslotd: {m}");
        }
        if let edgeslotd::selfupdate::Action::Exec(bin) = action {
            eprintln!("edgeslotd: exec {}: {}", bin.display(), exec_runtime(&bin));
        }
        rt
    });
    // Test hook: abort after this many ms (a runtime that fails later).
    let abort_at = std::env::var("EDGESLOT_TEST_ABORT_AFTER_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .map(|ms| Instant::now() + Duration::from_millis(ms));
    // Installed slots: finish or undo whatever a crash interrupted.
    if let Err(e) = edgeslotd::install::recover(dir) {
        eprintln!("edgeslotd: recovering {}: {e}", dir.display());
        return ExitCode::FAILURE;
    }
    let mut report = manifest::check_dir(dir);
    // A folder with no plugins yet (a device the update agent provisions):
    // start empty and pick slots up as they are installed.
    if dir.is_dir() && manifest::discover(dir).is_ok_and(|f| f.is_empty()) {
        eprintln!(
            "edgeslotd: {}: no plugins yet; waiting for installed slots",
            dir.display()
        );
        report.errors.clear();
    }
    for e in &report.errors {
        eprintln!("error: {e}");
    }
    if !report.is_ok() {
        return ExitCode::FAILURE;
    }
    let stop = Arc::new(AtomicBool::new(false));
    for sig in [signal_hook::consts::SIGTERM, signal_hook::consts::SIGINT] {
        if let Err(e) = signal_hook::flag::register(sig, Arc::clone(&stop)) {
            eprintln!("edgeslotd: cannot handle signal {sig}: {e}");
            return ExitCode::FAILURE;
        }
    }
    let mut cfg = Config::default();
    if let Some(s) = state_dir.or_else(|| std::env::var_os("EDGESLOT_STATE_DIR").map(PathBuf::from))
    {
        cfg.state_dir = s;
    }
    let (mut sup, warnings) = match Supervisor::new(cfg, report.loaded) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("edgeslotd: {e}");
            return ExitCode::FAILURE;
        }
    };
    for w in warnings {
        eprintln!("warning: {w}");
    }
    sup.start_all();
    let mut last = Vec::new();
    let mut next_sync = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        sup.tick();
        if Instant::now() >= next_sync {
            next_sync += SYNC_EVERY;
            for msg in sup.sync_installed(dir) {
                eprintln!("edgeslotd: {msg}");
            }
            sup.write_run_files();
            if let Some(rt) = runtime.as_mut() {
                let action = rt.poll(&mut msgs);
                for m in msgs.drain(..) {
                    eprintln!("edgeslotd: {m}");
                }
                if let edgeslotd::selfupdate::Action::Exec(bin) = action {
                    sup.shutdown();
                    let err = exec_runtime(&bin);
                    rt.exec_failed(&bin, &err, &mut msgs);
                    for m in msgs.drain(..) {
                        eprintln!("edgeslotd: {m}");
                    }
                    sup.start_all();
                }
            }
        }
        if abort_at.is_some_and(|t| Instant::now() >= t) {
            eprintln!("edgeslotd: test abort");
            std::process::abort();
        }
        let now = sup.status();
        if now != last {
            for s in now.iter().filter(|s| !last.contains(*s)) {
                eprintln!(
                    "edgeslotd: {} {:?} (restarts {})",
                    s.name, s.state, s.restarts
                );
            }
            last = now;
        }
        std::thread::sleep(TICK);
    }
    eprintln!("edgeslotd: stopping");
    sup.shutdown();
    ExitCode::SUCCESS
}

/// Supervisor poll interval.
const TICK: Duration = Duration::from_millis(50);
/// How often installed slots are checked for a new `current` version.
const SYNC_EVERY: Duration = Duration::from_secs(1);

/// Validates every manifest in `dir`; exit 1 on any error.
/// `keygen`, `pack`, `inspect`, `unpack` (see edgeslotd::package, ::sign).
fn package_cmd(args: &[String]) -> ExitCode {
    use edgeslotd::package;
    use edgeslotd::sign::{self, Signer, Trust};
    let mut pos = Vec::new();
    let (mut out, mut arch, mut bins) = (None, None, Vec::new());
    let (mut keys, mut trust_dir, mut allow_unsigned, mut comment) =
        (Vec::new(), None, false, None);
    let mut root: Option<PathBuf> = None;
    let mut it = args[1..].iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-o" => out = it.next().map(PathBuf::from),
            "--arch" => arch = it.next().cloned(),
            "--bin" => bins.extend(it.next().map(PathBuf::from)),
            "--sign" => keys.extend(it.next().map(PathBuf::from)),
            "--trust" => trust_dir = it.next().map(PathBuf::from),
            "--allow-unsigned" => allow_unsigned = true,
            "--comment" => comment = it.next().cloned(),
            "--root" => root = it.next().map(PathBuf::from),
            _ => pos.push(PathBuf::from(a)),
        }
    }
    let trust = || {
        if allow_unsigned {
            Ok(Trust::AllowUnsigned)
        } else {
            let dir = trust_dir
                .clone()
                .unwrap_or_else(|| PathBuf::from(sign::DEFAULT_TRUST_DIR));
            Trust::from_dir(&dir)
        }
    };
    let res = match (args[0].as_str(), pos.as_slice(), out) {
        ("keygen", [base], None) => {
            sign::keygen(base, comment.as_deref().unwrap_or("")).map(|(k, p)| {
                format!(
                    "secret key {} (keep private)\npublic key {} (copy to {}/ on devices)",
                    k.display(),
                    p.display(),
                    sign::DEFAULT_TRUST_DIR
                )
            })
        }
        // Several --sign: one signature line per key (key handover, faz-36/02).
        ("pack", [dir], Some(out)) => (!keys.is_empty())
            .then(|| Signer::load_all(&keys))
            .transpose()
            .and_then(|s| package::pack(dir, &bins, &out, s.as_ref()))
            .map(|p| format!("{}wrote {}", package::describe(&p), out.display())),
        ("inspect", [file], None) => package::inspect(file).map(|p| package::describe(&p)),
        ("install", [file], None) if !(allow_unsigned && trust_dir.is_some()) => trust()
            .and_then(|t| {
                let root = root.unwrap_or_else(|| PathBuf::from(edgeslotd::install::DEFAULT_ROOT));
                edgeslotd::install::install(file, &root, &t)
            })
            .map(|i| {
                format!(
                    "{} {} installed ({}, signed: {}){}",
                    i.name,
                    i.version,
                    i.arch.as_deref().unwrap_or("already unpacked"),
                    i.signer,
                    i.previous
                        .map(|p| format!("; previous {p}"))
                        .unwrap_or_default()
                )
            }),
        ("unpack", [file, dest], None) if !(allow_unsigned && trust_dir.is_some()) => trust()
            .and_then(|t| package::extract(file, dest, arch.as_deref(), &t))
            .map(|(p, a, by)| {
                format!(
                    "{} {} ({a}, signed: {by}) -> {}",
                    p.manifest.name,
                    p.manifest.version,
                    dest.display()
                )
            }),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match res {
        Ok(text) => {
            println!("{}", text.trim_end());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("edgeslotd {}: {e}", args[0]);
            ExitCode::FAILURE
        }
    }
}

fn check(dir: &Path) -> ExitCode {
    let report = manifest::check_dir(dir);
    for l in &report.loaded {
        print!("{}", manifest::summary(l));
    }
    for w in &report.warnings {
        eprintln!("warning: {w}");
    }
    for e in &report.errors {
        eprintln!("error: {e}");
    }
    println!(
        "{} manifest(s), {} error(s), {} warning(s)",
        report.loaded.len(),
        report.errors.len(),
        report.warnings.len()
    );
    if report.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn version_line() -> String {
    format!(
        "edgeslotd {} (protocol {})",
        env!("CARGO_PKG_VERSION"),
        edgeslot_proto::PROTOCOL_VERSION
    )
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version") | Some("-V") => {
            println!("{}", version_line());
            ExitCode::SUCCESS
        }
        Some("--help") | Some("-h") | None => {
            println!("{}\n{USAGE}", version_line());
            ExitCode::SUCCESS
        }
        Some("features") => {
            println!("{}", edgeslotd::supervisor::features_json());
            ExitCode::SUCCESS
        }
        Some("run") => match parse_run(&args[1..]) {
            Some(r) => run(r),
            None => {
                eprintln!("{USAGE}");
                ExitCode::from(2)
            }
        },
        Some("check") => match args.get(1) {
            Some(dir) if args.len() == 2 => check(Path::new(dir)),
            _ => {
                eprintln!("{USAGE}");
                ExitCode::from(2)
            }
        },
        Some("keygen") | Some("pack") | Some("inspect") | Some("unpack") | Some("install") => {
            package_cmd(&args)
        }
        Some(other) => {
            eprintln!("edgeslotd: unknown argument: {other}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_line_names_binary() {
        assert!(super::version_line().starts_with("edgeslotd "));
    }
}
