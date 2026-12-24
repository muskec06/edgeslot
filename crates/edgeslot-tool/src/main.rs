//! `edgeslot`: package repositories for Edgeslot devices.
use std::path::{Path, PathBuf};
use std::process::exit;

use edgeslot_tool::agent::{self, Agent};
use edgeslot_tool::fetch::{self, Source};
use edgeslot_tool::import;
use edgeslot_tool::index::DEFAULT_CHANNEL;
use edgeslot_tool::oci;
use edgeslot_tool::repo;
use edgeslotd::sign::{Signer, Trust, DEFAULT_TRUST_DIR};
use edgeslotd::{install, package};

/// A new agent on trial must reach its fleet server within three rounds
/// and this many seconds, or it rolls back.
const AGENT_TRIAL_GRACE_SECS: u64 = 10;

/// The longest one `wait` at the fleet server lasts (its own limit is 25 s).
const WAIT_SECS: u64 = 25;

const USAGE: &str = "usage:
  edgeslot repo add <repo-folder|oci://registry/ns> <file.slot>... --sign <name.key> [--channel stable]
  edgeslot repo promote <repo-folder|oci://registry/ns> <name> <version> <channel> --sign <name.key> [--reports <dir> [--min-ok N] [--max-restarts N]]
  edgeslot repo keys <repo-folder|oci://registry/ns> [--add-key <file.pub>]... [--revoke-key <file.pub>]... --sign <name.key>... [--comment <text>]
  edgeslot list --repo <url|folder|oci://registry/ns> [--trust <dir>]
  edgeslot fetch <name>[@version] --repo <url|folder|oci://registry/ns> [--channel C] [--trust <dir>] [--cache <dir>]
  edgeslot install <name>[@version] --repo <url|folder|oci://registry/ns> [--channel C] [--trust <dir>] [--cache <dir>] [--root <slots-folder>]
  edgeslot agent --repo <url|folder|oci://registry/ns> [--channel C] [--every <s>|--once] [--want a,b] [--report <dir|url>] [--device <id>]
                 [--trust <dir>] [--cache <dir>] [--root <slots-folder>] [--runtime-root <dir>]
                 [--fleet <url> [--enroll-token <ese_...>] [--server-key <hex>] [--device-key <file.key>] [--state-dir <edgeslotd state>]]
  edgeslot import <image-ref|docker-save.tar> -o <file.slot> --sign <name.key> [--name N] [--version V]
                  [--arch a,b] [--exec <path in image>] [--arg A]... [--read P]... [--write P]... [--net none|open]
                  [--container <container-run binary>]... [--engine-socket <path>] [--split] [--lib <file.so>]...
                  [--init <command-in-the-image>] [--mounts] [--try <seconds>]
                  [--config <file>[:<path in the image>]] [--after <plugin>[,<plugin>]] [--env NAME=value] [--ready-port <port>|none]
  edgeslot import-compose <docker-compose.yml> -o <folder> --sign <name.key> [--arch a,b] [--split] [--mounts]
                  [--container <container-run> [--engine-socket <path>]]
  edgeslot push <file.slot> <registry/repository:tag>
  edgeslot pull <registry/repository:tag> [--install] [--trust <dir>] [--cache <dir>] [--root <slots-folder>]
  edgeslot cache prune [--dir <blob-cache>] [--max-mb N] [--older-than <N[s|m|h|d]>]
  edgeslot verify-events <fleet events export.jsonl> [--server-key <hex>] [--anchor <anchor.json>]...

A repository is a folder (served by any static HTTP server, or read
directly) holding pkgs/*.slot, an index and its signature. Downloads are
checked against the signed index and the package's own signature.
push/pull store packages in OCI registries (https unless http:// is
written; login from EDGESLOT_REGISTRY_AUTH=user:password).
--sign may be given several times: every key signs (a release key handover;
`repo keys` publishes the key list the agents apply to their --trust folder).
Defaults: --trust /etc/edgeslot/trusted, --cache /var/cache/edgeslot,
--root /var/lib/edgeslot/slots, --channel stable.";

struct Opts {
    pos: Vec<String>,
    repo: Option<String>,
    sign: Vec<PathBuf>,
    add_keys: Vec<PathBuf>,
    revoke_keys: Vec<PathBuf>,
    comment: String,
    trust: PathBuf,
    cache: PathBuf,
    root: PathBuf,
    channel: String,
    install: bool,
    every: u64,
    once: bool,
    want: Vec<String>,
    report: Option<String>,
    device: Option<String>,
    runtime_root: Option<PathBuf>,
    state_dir: PathBuf,
    fleet: Option<String>,
    enroll_token: Option<String>,
    server_key: Option<String>,
    anchors: Vec<String>,
    device_key: PathBuf,
    reports: Option<PathBuf>,
    min_ok: usize,
    max_restarts: Option<u64>,
    out: Option<PathBuf>,
    name: Option<String>,
    version: Option<String>,
    arch: Vec<String>,
    exec: Option<String>,
    args: Option<Vec<String>>,
    read: Vec<String>,
    write: Vec<String>,
    net: Option<String>,
    container: Vec<PathBuf>,
    engine_socket: Option<String>,
    split: bool,
    libs: Vec<String>,
    init: Option<Vec<String>>,
    mounts: bool,
    try_secs: Option<u64>,
    config: Option<(PathBuf, Option<String>)>,
    after: Vec<String>,
    /// `--ready-port`: Some(None) is `none`.
    ready_port: Option<Option<u16>>,
    env: Vec<(String, String)>,
}

fn parse(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts {
        pos: Vec::new(),
        repo: None,
        sign: Vec::new(),
        add_keys: Vec::new(),
        revoke_keys: Vec::new(),
        comment: String::new(),
        trust: PathBuf::from(DEFAULT_TRUST_DIR),
        cache: PathBuf::from(fetch::DEFAULT_CACHE),
        root: PathBuf::from("/var/lib/edgeslot/slots"),
        channel: DEFAULT_CHANNEL.to_string(),
        install: false,
        every: 300,
        once: false,
        want: Vec::new(),
        report: None,
        device: None,
        runtime_root: None,
        state_dir: std::env::var_os("EDGESLOT_STATE_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/var/lib/edgeslot")),
        fleet: None,
        enroll_token: None,
        server_key: None,
        anchors: Vec::new(),
        device_key: PathBuf::from(edgeslot_tool::fleet::DEFAULT_KEY),
        reports: None,
        min_ok: 1,
        max_restarts: None,
        out: None,
        name: None,
        version: None,
        arch: Vec::new(),
        exec: None,
        args: None,
        read: Vec::new(),
        write: Vec::new(),
        net: None,
        container: Vec::new(),
        engine_socket: None,
        split: false,
        libs: Vec::new(),
        init: None,
        mounts: false,
        try_secs: None,
        config: None,
        after: Vec::new(),
        ready_port: None,
        env: Vec::new(),
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--repo" => o.repo = Some(val()?),
            "--sign" => o.sign.push(val()?.into()),
            "--add-key" => o.add_keys.push(val()?.into()),
            "--revoke-key" => o.revoke_keys.push(val()?.into()),
            "--comment" => o.comment = val()?,
            "--trust" => o.trust = val()?.into(),
            "--cache" => o.cache = val()?.into(),
            "--root" => o.root = val()?.into(),
            "--channel" => o.channel = val()?,
            "--install" => o.install = true,
            "--once" => o.once = true,
            "-o" | "--out" => o.out = Some(val()?.into()),
            "--name" => o.name = Some(val()?),
            "--version" => o.version = Some(val()?),
            "--arch" => {
                o.arch = val()?
                    .split(',')
                    .filter(|s| !s.is_empty())
                    .map(String::from)
                    .collect()
            }
            "--exec" => o.exec = Some(val()?),
            "--arg" => o.args.get_or_insert_with(Vec::new).push(val()?),
            "--read" => o.read.push(val()?),
            "--write" => o.write.push(val()?),
            "--net" => o.net = Some(val()?),
            "--container" => o.container.push(PathBuf::from(val()?)),
            "--engine-socket" => o.engine_socket = Some(val()?),
            "--split" => o.split = true,
            "--lib" => o.libs.push(val()?),
            "--mounts" => o.mounts = true,
            "--after" => o.after.extend(val()?.split(',').map(String::from)),
            "--ready-port" => {
                let v = val()?;
                o.ready_port = Some(if v == "none" {
                    None
                } else {
                    Some(v.parse().map_err(|_| "--ready-port: a port or none")?)
                });
            }
            "--env" => {
                let v = val()?;
                let (k, x) = v.split_once('=').ok_or("--env: NAME=value")?;
                o.env.push((k.to_string(), x.to_string()));
            }
            "--config" => {
                let v = val()?;
                o.config = Some(match v.split_once(':') {
                    Some((f, at)) => (PathBuf::from(f), Some(at.to_string())),
                    None => (PathBuf::from(v), None),
                });
            }
            "--try" => o.try_secs = Some(val()?.parse().map_err(|_| "--try: seconds".to_string())?),
            "--init" => o.init = Some(val()?.split_whitespace().map(String::from).collect()),
            "--fleet" => o.fleet = Some(val()?),
            "--enroll-token" => o.enroll_token = Some(val()?),
            "--server-key" => o.server_key = Some(val()?),
            "--anchor" => o.anchors.push(val()?),
            "--device-key" => o.device_key = PathBuf::from(val()?),
            "--every" => o.every = val()?.parse().map_err(|_| "--every needs seconds")?,
            "--want" => {
                o.want = val()?
                    .split(',')
                    .filter(|s| !s.is_empty())
                    .map(String::from)
                    .collect()
            }
            "--report" => o.report = Some(val()?),
            "--device" => o.device = Some(val()?),
            "--runtime-root" => o.runtime_root = Some(val()?.into()),
            "--state-dir" => o.state_dir = val()?.into(),
            "--reports" => o.reports = Some(val()?.into()),
            "--min-ok" => o.min_ok = val()?.parse().map_err(|_| "--min-ok needs a number")?,
            "--max-restarts" => {
                o.max_restarts = Some(
                    val()?
                        .parse()
                        .map_err(|_| "--max-restarts needs a number")?,
                )
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                exit(0)
            }
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            s => o.pos.push(s.to_string()),
        }
    }
    Ok(o)
}

fn signer(o: &Opts) -> Result<Signer, String> {
    if o.sign.is_empty() {
        return Err("--sign <name.key> is required".into());
    }
    // Several --sign: one signature line per key (key handover).
    Signer::load_all(&o.sign)
}

fn source(o: &Opts) -> Result<Source, String> {
    Source::parse(
        o.repo
            .as_deref()
            .ok_or("--repo <url|folder|oci://registry/ns> is required")?,
    )
}

fn name_version(s: &str) -> (&str, Option<&str>) {
    match s.split_once('@') {
        Some((n, v)) => (n, Some(v)),
        None => (s, None),
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let cmd: Vec<&str> = args.iter().take(2).map(String::as_str).collect();
    match cmd[..] {
        ["repo", "add", ..] => {
            let o = parse(&args[2..])?;
            let [dir, pkgs @ ..] = &o.pos[..] else {
                return Err(USAGE.into());
            };
            if pkgs.is_empty() {
                return Err(USAGE.into());
            }
            let paths: Vec<&Path> = pkgs.iter().map(Path::new).collect();
            for e in repo::add_to(&repo::Store::parse(dir)?, &paths, &o.channel, &signer(&o)?)? {
                println!(
                    "{} {} {} ({})",
                    e.name,
                    e.version,
                    e.channel,
                    e.arches.join(",")
                );
            }
            Ok(())
        }
        ["repo", "keys", ..] => {
            let o = parse(&args[2..])?;
            let [dir] = &o.pos[..] else {
                return Err(USAGE.into());
            };
            let load = |v: &[PathBuf]| -> Result<Vec<_>, String> {
                v.iter().map(|p| edgeslotd::sign::load_public(p)).collect()
            };
            let list = edgeslot_tool::keys::publish_to(
                &repo::Store::parse(dir)?,
                &load(&o.add_keys)?,
                &load(&o.revoke_keys)?,
                &o.comment,
                &signer(&o)?,
            )?;
            println!("{}", list.render().trim_end());
            Ok(())
        }
        ["repo", "promote", ..] => {
            let o = parse(&args[2..])?;
            let [dir, name, version, channel] = &o.pos[..] else {
                return Err(USAGE.into());
            };
            if let Some(reports) = &o.reports {
                let ok =
                    agent::check_reports_with(reports, name, version, o.min_ok, o.max_restarts)?;
                eprintln!("{name} {version}: healthy on {ok} device(s), none rolled back");
            }
            repo::promote_in(
                &repo::Store::parse(dir)?,
                name,
                version,
                channel,
                &signer(&o)?,
            )?;
            println!("{name} {version} -> {channel}");
            Ok(())
        }
        ["verify-events", ..] => {
            let o = parse(&args[1..])?;
            let [file] = &o.pos[..] else {
                return Err(USAGE.into());
            };
            let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
            let r = edgeslot_tool::audit::verify(&text, o.server_key.as_deref())
                .map_err(|e| format!("{file}: {e}"))?;
            println!(
                "{file}: {} events, chain intact{}, signed at {} by server key {}{}",
                r.events,
                if r.unchained > 0 {
                    format!(" (the first {} from before the chain)", r.unchained)
                } else {
                    String::new()
                },
                r.time,
                r.server_key,
                if o.server_key.is_some() {
                    " (as given)"
                } else {
                    " (named by the file: compare it with server.pub)"
                }
            );
            // Signed heads kept elsewhere: a rewrite shows.
            let mut checked = 0;
            for a in &o.anchors {
                let at = std::fs::read_to_string(a).map_err(|e| format!("{a}: {e}"))?;
                match edgeslot_tool::audit::check_anchor(&text, &at, o.server_key.as_deref())
                    .map_err(|e| format!("{file}: anchor {a}: {e}"))?
                {
                    edgeslot_tool::audit::Anchored::Found(n) => {
                        checked += 1;
                        println!("{a}: anchored line found at line {n}");
                    }
                    edgeslot_tool::audit::Anchored::RotatedOut => {
                        println!("{a}: older than every kept line (rotated out), not checked");
                    }
                }
            }
            if !o.anchors.is_empty() && checked == 0 {
                return Err(format!("{file}: no anchor covers the kept lines"));
            }
            Ok(())
        }
        ["list", ..] => {
            let o = parse(&args[1..])?;
            let idx = fetch::read_index(&source(&o)?, &Trust::from_dir(&o.trust)?, None)?;
            println!("serial {}", idx.serial);
            for e in &idx.entries {
                println!(
                    "{} {} {} {} {} bytes",
                    e.name,
                    e.version,
                    e.channel,
                    e.arches.join(","),
                    e.size
                );
            }
            Ok(())
        }
        ["fetch", ..] | ["install", ..] => {
            let o = parse(&args[1..])?;
            let [spec] = &o.pos[..] else {
                return Err(USAGE.into());
            };
            let (name, version) = name_version(spec);
            let trust = Trust::from_dir(&o.trust)?;
            let src = source(&o)?;
            let idx = fetch::read_index(&src, &trust, Some(&o.cache))?;
            let e = idx.resolve(name, version, &o.channel, &package::runnable_arches())?;
            let f = fetch::fetch(&src, e, &o.cache, &trust)?;
            eprintln!(
                "{} {}: {}",
                e.name,
                e.version,
                match (f.transferred, f.resumed) {
                    (0, _) => "in cache".to_string(),
                    (n, true) => format!("resumed, {n} bytes"),
                    (n, false) => format!("{n} bytes"),
                }
            );
            if args[0] == "fetch" {
                println!("{}", f.path.display());
                return Ok(());
            }
            install_file(&f.path, &o.root, &trust)
        }
        ["agent", ..] => {
            let o = parse(&args[1..])?;
            if !o.pos.is_empty() || o.every == 0 {
                return Err(USAGE.into());
            }
            // One agent per cache: a second one (a manual
            // `--once` next to the service) would install into the same
            // slots at the same time. A record lock: no child has it.
            std::fs::create_dir_all(&o.cache).map_err(|e| format!("{}: {e}", o.cache.display()))?;
            let lock_path = o.cache.join("agent.lock");
            let _lock = match edgeslotd::lockfile::try_lock(&lock_path) {
                Ok(Some(l)) => Some(l),
                Ok(None) => {
                    return Err(format!(
                        "another agent is running with this cache ({}); stop it first",
                        lock_path.display()
                    ))
                }
                // Read-only after an error: nothing can be installed, but
                // the fleet server must hear of it.
                Err(e) if edgeslotd::install::disk_error(&e.to_string(), &o.cache) => {
                    eprintln!("edgeslot: {}: {e}; going on without", lock_path.display());
                    None
                }
                Err(e) => return Err(format!("{}: {e}", lock_path.display())),
            };
            let mut roots = vec![o.root.clone()];
            roots.extend(o.runtime_root.clone());
            let device = o.device.clone().unwrap_or_else(|| {
                std::fs::read_to_string("/proc/sys/kernel/hostname")
                    .map(|s| s.trim().to_string())
                    .unwrap_or_else(|_| "device".into())
            });
            let a = Agent {
                device,
                source: source(&o)?,
                channel: o.channel.clone(),
                trust: Trust::from_dir(&o.trust)?,
                cache: o.cache.clone(),
                roots,
                want: o.want.clone(),
                report_to: o.report.clone(),
                pins: Default::default(),
                key_error: None,
            };
            let mut a = a;
            if let Some(k) = &o.server_key {
                edgeslot_tool::fleet::pin_server_key(&o.cache, k)?;
            }
            if let Some(url) = &o.fleet {
                if let Some(w) =
                    edgeslot_tool::fleet::plain_http_warning(url, o.server_key.is_some())
                {
                    eprintln!("agent: {w}");
                }
            }
            let mut fleet = match &o.fleet {
                Some(url) => Some(edgeslot_tool::fleet::Fleet::new(
                    url,
                    &o.device_key,
                    &o.cache,
                    o.enroll_token
                        .clone()
                        .or_else(|| std::env::var("EDGESLOT_ENROLL_TOKEN").ok()),
                    &a.device,
                )?),
                None => None,
            };
            // The agent updates itself like the runtime: its
            // slot `edgeslot` under --runtime-root; a new version stays
            // only after it reached the fleet server.
            let mut me = match (&o.runtime_root, o.once) {
                (Some(root), false) if root.join(agent::AGENT_SLOT).is_dir() => {
                    let need = fleet.is_some().then(|| {
                        std::time::Duration::from_secs(3 * o.every + AGENT_TRIAL_GRACE_SECS)
                    });
                    let mut log = Vec::new();
                    let (rt, action) = edgeslotd::selfupdate::Runtime::start_named(
                        root,
                        agent::AGENT_SLOT,
                        need,
                        &mut log,
                    );
                    for m in log {
                        eprintln!("agent: {m}");
                    }
                    if let edgeslotd::selfupdate::Action::Exec(bin) = action {
                        eprintln!("agent: exec {}: {}", bin.display(), exec_self(&bin));
                    }
                    Some(rt)
                }
                _ => None,
            };
            // Test hook: this agent version never counts as having reached
            // its server (a new version that cannot talk to it).
            let broken = std::env::var("EDGESLOT_TEST_BROKEN_AGENT").ok();
            // One said line an error and hour, not one a round.
            let mut quiet = edgeslot_tool::quiet::Quiet::default();
            let mut say = |source: &'static str, errors: &[String]| {
                for m in quiet.round(source, errors, std::time::Instant::now()) {
                    eprintln!("agent: {m}");
                }
            };
            loop {
                let started = std::time::Instant::now();
                let mut logs = Vec::new();
                if let Some(f) = fleet.as_mut() {
                    // The server's desired state for this round: its
                    // channel (else --channel) and pinned versions.
                    let mut body = a.heartbeat_body(o.every);
                    let preview = edgeslot_tool::fleet::previews(&a.roots, &o.state_dir);
                    if !preview.is_empty() {
                        body["preview"] = preview.into();
                    }
                    let (want, err) = f.heartbeat(&body);
                    let failed: Vec<String> = err.iter().map(|e| format!("fleet: {e}")).collect();
                    say("fleet", &failed);
                    match err {
                        Some(_) => {}
                        None => {
                            if let Some(rt) = me.as_mut() {
                                if rt.running() != broken.as_deref() {
                                    rt.healthy();
                                }
                            }
                        }
                    }
                    if let Some(root) = a.roots.first() {
                        for m in edgeslot_tool::fleet::apply_configs(&o.cache, root, &want) {
                            eprintln!("agent: {m}");
                        }
                    }
                    if let Some(root) = a.roots.first() {
                        for m in f.run_actions(&want.actions, root, &o.cache) {
                            eprintln!("agent: {m}");
                        }
                    }
                    logs = want.logs.clone();
                    a.channel = want.channel.unwrap_or_else(|| o.channel.clone());
                    a.pins = want.pins;
                }
                // The repository's key list first: a new release key is
                // trusted before packages signed by it arrive.
                // An error is one of the round's.
                let before = a.key_error.clone();
                let changed = a.refresh_keys(&o.trust);
                for m in &changed {
                    eprintln!("agent: {m}");
                }
                let keys_news = !changed.is_empty() || a.key_error != before;
                let r = a.round();
                for (n, v) in &r.installed {
                    eprintln!("agent: installed {n} {v}");
                }
                say("repository", &r.errors);
                if let Some(rt) = me.as_mut() {
                    let mut log = Vec::new();
                    let action = rt.poll(&mut log);
                    for m in log.drain(..) {
                        eprintln!("agent: {m}");
                    }
                    if let edgeslotd::selfupdate::Action::Exec(bin) = action {
                        let err = exec_self(&bin);
                        rt.exec_failed(&bin, &err, &mut log);
                        for m in log {
                            eprintln!("agent: {m}");
                        }
                    }
                }
                let next =
                    std::time::Instant::now() + std::time::Duration::from_millis(jitter(o.every));
                // Someone is watching a plugin's log: send what is new
                // every couple of seconds until the next round.
                if let Some(f) = fleet.as_ref() {
                    let sent = f.follow_logs(logs, &o.state_dir, next);
                    let failed: Vec<String> = sent
                        .err()
                        .iter()
                        .map(|e| format!("fleet logs: {e}"))
                        .collect();
                    say("fleet logs", &failed);
                }
                if o.once {
                    return if r.errors.is_empty() {
                        Ok(())
                    } else {
                        Err("round had errors".into())
                    };
                }
                // Until the next round, wait at the fleet server: it answers
                // early when an operator asks for something.
                // Something was installed, or the trusted keys (or an error
                // with them) changed: report it now, not a whole
                // interval later (the panel acts on what is installed).
                let mut woken = (!r.installed.is_empty() || keys_news) && fleet.is_some();
                if let (Some(f), false) = (fleet.as_ref(), woken) {
                    loop {
                        let left = next.saturating_duration_since(std::time::Instant::now());
                        if left < std::time::Duration::from_secs(1) {
                            break;
                        }
                        let r = f.wait(left.as_secs().min(WAIT_SECS));
                        let failed: Vec<String> = r
                            .as_ref()
                            .err()
                            .iter()
                            .map(|e| format!("fleet wait: {e}"))
                            .collect();
                        say("fleet wait", &failed);
                        match r {
                            Ok(Some(true)) => {
                                woken = true;
                                break;
                            }
                            Ok(Some(false)) => {}
                            Ok(None) => break,
                            Err(_) => break,
                        }
                    }
                }
                if woken {
                    // At most one round every 2 s, whatever the server says.
                    std::thread::sleep(
                        std::time::Duration::from_secs(2).saturating_sub(started.elapsed()),
                    );
                } else {
                    std::thread::sleep(next.saturating_duration_since(std::time::Instant::now()));
                }
            }
        }
        ["import-compose", ..] => {
            let o = parse(&args[1..])?;
            let [file] = &o.pos[..] else {
                return Err(USAGE.into());
            };
            let out = o.out.clone().ok_or("-o <folder> is required")?;
            let base = import::Options {
                arches: o.arch.clone(),
                split: o.split,
                mounts: o.mounts,
                container: o.container.clone(),
                engine_socket: o.engine_socket.clone(),
                ..import::Options::default()
            };
            let key = signer(&o)?;
            let all = edgeslot_tool::compose::import_each(Path::new(file), &out, &key, &base)?;
            let mut failed = Vec::new();
            let mut done = Vec::new();
            for (sv, r) in all {
                match r {
                    Ok(r) => done.push((sv, r)),
                    Err(e) => {
                        for n in &sv.notes {
                            eprintln!("note: {}: {n}", sv.name);
                        }
                        failed.push(e);
                    }
                }
            }
            for (sv, r) in &done {
                for n in sv.notes.iter().chain(&r.notes) {
                    eprintln!("note: {}: {n}", sv.name);
                }
                println!(
                    "{} {} ({}, {}) -> {}",
                    r.name,
                    r.version,
                    r.kind,
                    r.arches.join(","),
                    r.files
                        .iter()
                        .map(|f| f.display().to_string())
                        .collect::<Vec<_>>()
                        .join(" ")
                );
            }
            for e in &failed {
                eprintln!("edgeslot: {e}");
            }
            if !failed.is_empty() {
                return Err(format!(
                    "{} of {} services not imported",
                    failed.len(),
                    failed.len() + done.len()
                ));
            }
            Ok(())
        }
        ["import", ..] => {
            let o = parse(&args[1..])?;
            let [src] = &o.pos[..] else {
                return Err(USAGE.into());
            };
            let out = o.out.clone().ok_or("-o <file.slot> is required")?;
            let opts = import::Options {
                name: o.name.clone(),
                version: o.version.clone(),
                arches: o.arch.clone(),
                exec: o.exec.clone(),
                args: o.args.clone(),
                read: o.read.clone(),
                write: o.write.clone(),
                net: o.net.clone(),
                container: o.container.clone(),
                engine_socket: o.engine_socket.clone(),
                split: o.split,
                libs: o.libs.clone(),
                init: o.init.clone(),
                mounts: o.mounts,
                config: o.config.clone(),
                after: o.after.clone(),
                env: o.env.clone(),
                volumes: Vec::new(),
                ports: Vec::new(),
                entrypoint: None,
                cmd: None,
                hosts: Vec::new(),
                ready_port: o.ready_port.flatten(),
                no_image_ready_port: o.ready_port.is_some(),
                script_paths: false,
                serial: Vec::new(),
                binds: Vec::new(),
                user: None,
                memory: None,
                cpus: None,
            };
            let key = signer(&o)?;
            let r = import::import(src, &out, &key, &opts)?;
            for n in &r.notes {
                eprintln!("note: {n}");
            }
            eprint!("{}", r.manifest);
            if let Some(secs) = o.try_secs {
                try_import(&r, &key, secs, o.mounts);
            }
            println!(
                "{} {} ({}, {}) -> {}",
                r.name,
                r.version,
                r.kind,
                r.arches.join(","),
                r.files
                    .iter()
                    .map(|f| f.display().to_string())
                    .collect::<Vec<_>>()
                    .join(" ")
            );
            Ok(())
        }
        ["cache", "prune", ..] => {
            let mut dir = std::env::var_os("EDGESLOT_BLOB_CACHE")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from);
            let (mut max, mut older) = (None, None);
            let mut it = args[2..].iter();
            while let Some(a) = it.next() {
                let mut val = || it.next().ok_or(format!("{a} needs a value"));
                match a.as_str() {
                    "--dir" => dir = Some(PathBuf::from(val()?)),
                    "--max-mb" => {
                        let v = val()?;
                        let mb: u64 = v
                            .parse()
                            .map_err(|_| format!("--max-mb {v}: not a number"))?;
                        max = Some(mb * 1024 * 1024);
                    }
                    "--older-than" => older = Some(age(val()?)?),
                    _ => return Err(USAGE.into()),
                }
            }
            let dir = dir.ok_or("no cache: give --dir or set EDGESLOT_BLOB_CACHE")?;
            if max.is_none() && older.is_none() {
                return Err("give --max-mb and/or --older-than".into());
            }
            let (n, b) = import::prune_cache(&dir, max, older)?;
            println!("{}: removed {n} entries, {} KB", dir.display(), b / 1024);
            Ok(())
        }
        ["push", ..] => {
            let o = parse(&args[1..])?;
            let [file, r] = &o.pos[..] else {
                return Err(USAGE.into());
            };
            let mut c = oci::Client::new(oci::Reference::parse(r)?);
            let digest = c.push(Path::new(file))?;
            println!("{r} {digest}");
            Ok(())
        }
        ["pull", ..] => {
            let o = parse(&args[1..])?;
            let [r] = &o.pos[..] else {
                return Err(USAGE.into());
            };
            let trust = Trust::from_dir(&o.trust)?;
            let mut c = oci::Client::new(oci::Reference::parse(r)?);
            let (e, f) = c.pull(&o.cache, &trust)?;
            eprintln!(
                "{} {}: {}",
                e.name,
                e.version,
                match f.transferred {
                    0 => "in cache".to_string(),
                    n if f.delta => format!("{n} bytes (delta)"),
                    n if f.resumed => format!("{n} bytes (resumed)"),
                    n => format!("{n} bytes"),
                }
            );
            if !o.install {
                println!("{}", f.path.display());
                return Ok(());
            }
            install_file(&f.path, &o.root, &trust)
        }
        _ => Err(USAGE.into()),
    }
}

/// `every` seconds plus up to 10 % more, so devices that started together
/// do not all ask the server at the same moment.
fn jitter(every: u64) -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos() as u64);
    every * 1000 + nanos % (every * 100 + 1)
}

fn install_file(path: &Path, root: &Path, trust: &Trust) -> Result<(), String> {
    let i = install::install(path, root, trust)?;
    println!(
        "{} {} installed ({}, signed: {}){}",
        i.name,
        i.version,
        i.arch.as_deref().unwrap_or("already unpacked"),
        i.signer,
        i.previous
            .map(|p| format!("; previous {p}"))
            .unwrap_or_default()
    );
    Ok(())
}

/// `30`, `30s`, `10m`, `2h`, `7d`.
fn age(v: &str) -> Result<std::time::Duration, String> {
    let (n, unit) = match v.char_indices().last() {
        Some((i, c)) if c.is_ascii_alphabetic() => (&v[..i], c),
        _ => (v, 's'),
    };
    let n: u64 = n.parse().map_err(|_| format!("{v}: not an age"))?;
    let secs = match unit {
        's' => 1,
        'm' => 60,
        'h' => 3600,
        'd' => 86400,
        _ => return Err(format!("{v}: unit is s, m, h or d")),
    };
    Ok(std::time::Duration::from_secs(n * secs))
}

/// Replaces this process with `bin` (same arguments, same pid); returns
/// only on failure.
fn exec_self(bin: &Path) -> String {
    use std::os::unix::process::CommandExt;
    std::process::Command::new(bin)
        .args(std::env::args_os().skip(1))
        .exec()
        .to_string()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if matches!(args.first().map(String::as_str), Some("-h" | "--help")) {
        println!("{USAGE}");
        return;
    }
    // Answered before an update is applied (edgeslotd::selfupdate).
    if args == ["--version"] {
        println!("edgeslot {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if let Err(e) = run(&args) {
        eprintln!("edgeslot: {e}");
        exit(1);
    }
}

/// `import --try`: run the package briefly and print what to change.
fn try_import(r: &import::Imported, key: &edgeslotd::sign::Signer, secs: u64, mounts: bool) {
    use edgeslot_tool::trial;
    let Some(pkg) = trial::native_package(&r.files) else {
        eprintln!(
            "try: no package for {} in this import",
            std::env::consts::ARCH
        );
        return;
    };
    let port = trial::first_port(&r.manifest);
    match trial::run(pkg, key, secs, port) {
        Ok(t) => {
            let port = t
                .port
                .map(|(p, open)| format!(", port {p} {}", if open { "open" } else { "closed" }))
                .unwrap_or_default();
            eprintln!(
                "try: {} for {secs} s: {}, {} restarts{port}",
                r.name, t.state, t.restarts
            );
            if !t.healthy() {
                for l in t
                    .log
                    .lines()
                    .rev()
                    .take(6)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                {
                    eprintln!("try: | {l}");
                }
            }
            let ctx = trial::Context {
                net: trial::net_of(&r.manifest),
                mounts,
                init_candidates: r.init_candidates.clone(),
                script_env: r.script_env.clone(),
                volumes: trial::volumes_of(&r.manifest),
            };
            for s in trial::suggest(&t, &ctx) {
                eprintln!("suggest: {s}");
            }
        }
        Err(e) => eprintln!("try: {e}"),
    }
}
