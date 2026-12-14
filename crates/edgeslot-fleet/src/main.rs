//! `edgeslot-fleet`: the fleet server.

use std::net::TcpListener;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use edgeslot_fleet::api::{self, App};
use edgeslot_fleet::http;
use edgeslot_fleet::store::Store;

const USAGE: &str = "usage:
  edgeslot-fleet serve [--listen 127.0.0.1:8640] [--data DIR] [--workers 8] [--quiet] [--demo N [--story]]
                       [--repo <url|folder|oci://registry/ns> [--trust DIR] [--repo-every 30]]
                       [--dist DIR [--dist-repo URL] [--dist-channel stable]] [--public-url URL]
                       [--allow-local-webhooks] [--require-2fa] [--require-approval]
                       [--audit-anchor-every <s> [--audit-anchor-url <webhook>]...] [--metrics-listen 127.0.0.1:9640]
                       [--history-every 300 (0: only when stopping)] [--history-by LABEL (e.g. site)]
                       [--oidc-issuer URL --oidc-client-id ID [--oidc-secret-file F] --oidc-map F.json [--oidc-label NAME] [--oidc-session-hours N]]
  edgeslot-fleet admin token [--data DIR] [--name NAME] [--role admin|operator|viewer] [--scope label=value,...] [--expires-days N]
  edgeslot-fleet admin user NAME [--data DIR] [--role admin|operator|viewer] [--scope label=value,...] [--reset-2fa]
                       (--scope: only devices with these labels; not for admins; an empty one: all)
                       (reads the password from stdin; sets it again if the user exists,
                        keeping its two-factor sign-in unless --reset-2fa)
  edgeslot-fleet admin backup -o FILE (--url URL | --data DIR) [--no-history]
                       (--url: from the running server, admin token in $EDGESLOT_FLEET_TOKEN;
                        --data: from a stopped server's folder;
                        --no-history: without the field data and metrics history)
  edgeslot-fleet admin restore FILE --data DIR   (DIR must be empty or missing)
  edgeslot-fleet --version

The server speaks plain HTTP: put it behind a TLS reverse proxy (docs/FLEET.md).
DIR defaults to /var/lib/edgeslot-fleet.";

struct Args {
    listen: String,
    data: PathBuf,
    workers: usize,
    quiet: bool,
    name: String,
    demo: usize,
    story: bool,
    repo: Option<String>,
    trust: PathBuf,
    repo_every: u64,
    role: edgeslot_fleet::users::Role,
    /// `--scope site=izmir` (faz-29/03); `--scope ""`: the whole fleet.
    scope: Option<edgeslot_fleet::scope::Scope>,
    expires_days: Option<u64>,
    dist: Option<PathBuf>,
    dist_repo: Option<String>,
    dist_channel: String,
    public_url: Option<String>,
    allow_local_webhooks: bool,
    require_2fa: bool,
    require_approval: bool,
    history_by: Option<String>,
    oidc_issuer: Option<String>,
    oidc_client_id: Option<String>,
    oidc_secret_file: Option<PathBuf>,
    oidc_map: Option<PathBuf>,
    oidc_label: Option<String>,
    oidc_session_hours: Option<u64>,
    anchor_every: u64,
    anchor_urls: Vec<String>,
    metrics_listen: Option<String>,
    no_history: bool,
    history_every: u64,
    reset_2fa: bool,
    out: Option<PathBuf>,
    url: Option<String>,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args {
        listen: "127.0.0.1:8640".into(),
        data: PathBuf::from("/var/lib/edgeslot-fleet"),
        workers: 8,
        quiet: false,
        name: "admin".into(),
        demo: 0,
        story: false,
        repo: None,
        trust: PathBuf::from(edgeslotd::sign::DEFAULT_TRUST_DIR),
        repo_every: 30,
        role: edgeslot_fleet::users::Role::Admin,
        scope: None,
        expires_days: None,
        dist: None,
        dist_repo: None,
        dist_channel: "stable".into(),
        public_url: None,
        allow_local_webhooks: false,
        require_2fa: false,
        require_approval: false,
        history_by: None,
        oidc_issuer: None,
        oidc_client_id: None,
        oidc_secret_file: None,
        oidc_map: None,
        oidc_label: None,
        oidc_session_hours: None,
        anchor_every: 0,
        anchor_urls: Vec::new(),
        metrics_listen: None,
        no_history: false,
        history_every: 300,
        reset_2fa: false,
        out: None,
        url: None,
    };
    let mut it = args.iter();
    while let Some(k) = it.next() {
        let mut val = || it.next().cloned().ok_or(format!("{k}: value missing"));
        match k.as_str() {
            "--listen" => a.listen = val()?,
            "--data" => a.data = PathBuf::from(val()?),
            "--workers" => a.workers = val()?.parse().map_err(|_| "--workers: a number")?,
            "--name" => a.name = val()?,
            "--story" => a.story = true,
            "--demo" => a.demo = val()?.parse().map_err(|_| "--demo: a number of devices")?,
            "--quiet" => a.quiet = true,
            "--allow-local-webhooks" => a.allow_local_webhooks = true,
            "--require-2fa" => a.require_2fa = true,
            "--require-approval" => a.require_approval = true,
            "--history-by" => a.history_by = Some(val()?),
            "--oidc-issuer" => a.oidc_issuer = Some(val()?),
            "--oidc-client-id" => a.oidc_client_id = Some(val()?),
            "--oidc-secret-file" => a.oidc_secret_file = Some(val()?.into()),
            "--oidc-map" => a.oidc_map = Some(val()?.into()),
            "--oidc-label" => a.oidc_label = Some(val()?),
            "--oidc-session-hours" => {
                a.oidc_session_hours = Some(
                    val()?
                        .parse()
                        .ok()
                        .filter(|h| (1..=168).contains(h))
                        .ok_or("--oidc-session-hours: 1–168")?,
                )
            }
            "--audit-anchor-every" => {
                a.anchor_every = val()?
                    .parse()
                    .map_err(|_| "--audit-anchor-every: seconds")?;
            }
            "--audit-anchor-url" => a.anchor_urls.push(val()?),
            "--metrics-listen" => a.metrics_listen = Some(val()?),
            "--no-history" => a.no_history = true,
            "--history-every" => {
                a.history_every = val()?.parse().map_err(|_| "--history-every: seconds")?;
            }
            "--reset-2fa" => a.reset_2fa = true,
            "--dist" => a.dist = Some(PathBuf::from(val()?)),
            "--dist-repo" => a.dist_repo = Some(val()?),
            "--dist-channel" => a.dist_channel = val()?,
            "--public-url" => a.public_url = Some(val()?),
            "-o" | "--out" => a.out = Some(PathBuf::from(val()?)),
            "--url" => a.url = Some(val()?),
            "--role" => {
                a.role = edgeslot_fleet::users::Role::parse(&val()?)
                    .ok_or("--role: admin, operator or viewer")?;
            }
            "--scope" => a.scope = Some(edgeslot_fleet::scope::parse_text(&val()?)?),
            "--expires-days" => {
                a.expires_days = Some(
                    val()?
                        .parse()
                        .ok()
                        .filter(|d| (1..=edgeslot_fleet::tokens::MAX_DAYS).contains(d))
                        .ok_or("--expires-days: 1 to 3650")?,
                );
            }
            "--repo" => a.repo = Some(val()?),
            "--trust" => a.trust = PathBuf::from(val()?),
            "--repo-every" => {
                a.repo_every = val()?.parse().map_err(|_| "--repo-every: seconds")?;
            }
            _ => return Err(format!("unknown argument {k}")),
        }
    }
    Ok(a)
}

fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("--version") => {
            println!("edgeslot-fleet {} (commit {})", api::VERSION, api::COMMIT);
            Ok(())
        }
        Some("serve") => {
            let a = parse(&args[1..])?;
            let store = open_data(&a.data)?;
            // One server a data folder; offline backups check it too.
            let lock = edgeslot_fleet::observe::Lock::take(&a.data)?.ok_or(format!(
                "{}: another edgeslot-fleet serves this folder",
                a.data.display()
            ))?;
            if store.read(|d| d.tokens.is_empty() && d.users.is_empty()) {
                eprintln!(
                    "edgeslot-fleet: nobody can sign in yet: edgeslot-fleet admin user NAME --data {}",
                    a.data.display()
                );
            }
            let mut app = App::new(store);
            let _ = app.lock.set(lock);
            // Field data and metrics history from the last run (faz-23/05).
            match app.load_history() {
                Ok(line) => {
                    if !a.quiet {
                        eprintln!("edgeslot-fleet: {line}");
                    }
                }
                Err(e) => eprintln!("edgeslot-fleet: {e}"),
            }
            if let Some(url) = &a.repo {
                let trust = edgeslotd::sign::Trust::from_dir(&a.trust)?;
                app.repo = Some(edgeslot_fleet::releases::Repo::new(url, trust)?);
            }
            if let Some(dir) = &a.dist {
                if !dir.join("SHA256SUMS").is_file() {
                    return Err(format!(
                        "--dist {}: no SHA256SUMS (scripts/release.sh output expected)",
                        dir.display()
                    ));
                }
                app.dist = Some(edgeslot_fleet::dist::Dist {
                    dir: dir.clone(),
                    // Devices pull from the server's own repository unless
                    // they reach it under another address.
                    repo: a.dist_repo.clone().or_else(|| a.repo.clone()),
                    channel: a.dist_channel.clone(),
                    trust: a.repo.as_ref().map(|_| a.trust.clone()),
                });
            }
            if let Some(u) = &a.public_url {
                let u = u.trim_end_matches('/');
                edgeslot_tool::http::Url::parse(u)
                    .map_err(|_| format!("--public-url {u}: an http(s) URL"))?;
                app.public_url = Some(u.to_string());
            }
            if let Some(k) = &a.history_by {
                if !edgeslot_fleet::devices::valid_label(k) {
                    return Err(format!("--history-by {k}: a label key"));
                }
                let _ = app.history_by.set(k.clone());
            }
            if let Some(issuer) = &a.oidc_issuer {
                app.oidc = Some(oidc_config(&a, issuer, app.public_url.as_deref())?);
            }
            if a.require_approval {
                app.require_approval
                    .store(true, std::sync::atomic::Ordering::Relaxed);
            }
            if a.require_2fa {
                app.require_2fa
                    .store(true, std::sync::atomic::Ordering::Relaxed);
            }
            if a.allow_local_webhooks {
                app.alerts
                    .allow_local
                    .store(true, std::sync::atomic::Ordering::Relaxed);
            }
            if !a.anchor_urls.is_empty() && a.anchor_every == 0 {
                return Err("--audit-anchor-url needs --audit-anchor-every".into());
            }
            for u in &a.anchor_urls {
                edgeslot_fleet::alerts::check_target(u, a.allow_local_webhooks)
                    .map_err(|e| format!("--audit-anchor-url: {e}"))?;
            }
            *app.anchors.targets.lock().unwrap() = a.anchor_urls.clone();
            app.anchors
                .every
                .store(a.anchor_every, std::sync::atomic::Ordering::Relaxed);
            if a.demo > 0 && app.repo.is_none() {
                app.repo = Some(edgeslot_fleet::demo::repo(&a.data)?);
            }
            let app = Arc::new(app);
            if app.repo.is_some() {
                let r = Arc::clone(&app);
                let every = a.repo_every.max(5);
                std::thread::spawn(move || loop {
                    if let Some(repo) = &r.repo {
                        repo.refresh(r.now());
                    }
                    std::thread::sleep(std::time::Duration::from_secs(every));
                });
            }
            if a.demo > 0 {
                edgeslot_fleet::demo::start(Arc::clone(&app), a.demo, &a.data, a.story)?;
                eprintln!("edgeslot-fleet: demo mode, {} simulated devices", a.demo);
            }
            // Webhooks go out on their own thread: a slow receiver must not
            // hold up the tick.
            let sender = Arc::clone(&app);
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(1));
                sender.deliver_due();
            });
            // Signed log heads go out (faz-27/04): on stdout, one JSON line
            // each, and to the --audit-anchor-url webhooks.
            if a.anchor_every > 0 {
                let anchorer = Arc::clone(&app);
                let every = a.anchor_every.max(10);
                std::thread::spawn(move || loop {
                    std::thread::sleep(std::time::Duration::from_secs(every));
                    if let Some(v) = anchorer.anchor_tick() {
                        use std::io::Write;
                        let mut out = std::io::stdout().lock();
                        let _ = writeln!(out, "{v}");
                        let _ = out.flush();
                    }
                });
            }
            let ticker = Arc::clone(&app);
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(1));
                ticker.tick();
            });
            let listener =
                TcpListener::bind(&a.listen).map_err(|e| format!("listen {}: {e}", a.listen))?;
            let addr = listener.local_addr().map_err(|e| e.to_string())?;
            // The first line on stdout names the address (port 0 picks one).
            println!("edgeslot-fleet {} listening on http://{addr}", api::VERSION);
            {
                // History to disk every five minutes, and on SIGTERM/SIGINT
                // before the process ends.
                let stop = Arc::new(AtomicBool::new(false));
                for sig in [signal_hook::consts::SIGTERM, signal_hook::consts::SIGINT] {
                    signal_hook::flag::register(sig, Arc::clone(&stop))
                        .map_err(|e| format!("signal {sig}: {e}"))?;
                }
                let h = Arc::clone(&app);
                let quiet = a.quiet;
                let every = a.history_every;
                let spawn = std::thread::Builder::new().name("history".into());
                spawn.spawn(move || {
                    if let Err(e) = edgeslot_fleet::history::writer_priority(true) {
                        eprintln!("edgeslot-fleet: history writer at normal priority: {e}");
                    }
                    let mut last = std::time::Instant::now();
                    loop {
                        std::thread::sleep(std::time::Duration::from_millis(200));
                        let stopping = stop.load(std::sync::atomic::Ordering::Relaxed);
                        let due = every > 0 && last.elapsed().as_secs() >= every;
                        if stopping || due {
                            let t0 = std::time::Instant::now();
                            // A journal record while running; a snapshot
                            // when stopping (the next start reads one file).
                            let r = if stopping {
                                let _ = edgeslot_fleet::history::writer_priority(false);
                                h.save_history()
                            } else {
                                h.write_history()
                            };
                            match r {
                                Ok(w) if !quiet || stopping => eprintln!(
                                    "edgeslot-fleet: history saved ({}, {} bytes, {} ms, lock held at most {} ms)",
                                    if w.snapshot { "snapshot" } else { "journal" },
                                    w.bytes,
                                    t0.elapsed().as_millis(),
                                    w.hold.as_millis()
                                ),
                                Ok(_) => {}
                                Err(e) => eprintln!("edgeslot-fleet: history: {e}"),
                            }
                            last = std::time::Instant::now();
                        }
                        if stopping {
                            std::process::exit(0);
                        }
                    }
                })
                .map_err(|e| format!("history thread: {e}"))?;
            }
            {
                // The last backup on record, for /metrics; off the start path.
                let a = Arc::clone(&app);
                std::thread::spawn(move || a.find_last_backup());
            }
            if let Some(addr) = &a.metrics_listen {
                // /metrics and the probes without a token: a local address
                // for a Prometheus on the same host or network.
                let l =
                    TcpListener::bind(addr).map_err(|e| format!("metrics listen {addr}: {e}"))?;
                let local = l.local_addr().map_err(|e| e.to_string())?;
                eprintln!("edgeslot-fleet: metrics on http://{local}/metrics");
                let m = Arc::clone(&app);
                let h: Arc<http::Handler> =
                    Arc::new(
                        move |r: &http::Request| match (r.method.as_str(), r.path.as_str()) {
                            ("GET", "/metrics") => m.metrics_response(),
                            ("GET", "/healthz" | "/readyz") => m.handle(r),
                            _ => http::Response::error(404, "not_found", "only /metrics here"),
                        },
                    );
                let quiet = a.quiet;
                std::thread::spawn(move || {
                    http::serve(l, 1, h, Arc::new(AtomicBool::new(false)), quiet)
                });
            }
            let handler: Arc<http::Handler> = Arc::new(move |r: &http::Request| app.handle(r));
            http::serve(
                listener,
                a.workers,
                handler,
                Arc::new(AtomicBool::new(false)),
                a.quiet,
            );
            Ok(())
        }
        Some("admin") if args.get(1).map(String::as_str) == Some("token") => {
            let a = parse(&args[2..])?;
            let scope = a.scope.clone().unwrap_or_default();
            if a.role == edgeslot_fleet::users::Role::Admin && !scope.is_empty() {
                return Err(
                    "--scope: not for an admin token (use --role operator or viewer)".into(),
                );
            }
            let store = open_data(&a.data)?;
            let (mut t, secret) = api::new_token(&a.name, a.role);
            t.scope = scope.clone();
            t.expires = a
                .expires_days
                .map_or(0, |d| edgeslot_fleet::store::now() + d * 86_400);
            let id = t.id.clone();
            let within = if scope.is_empty() {
                String::new()
            } else {
                format!(", scope {}", edgeslot_fleet::scope::text(&scope))
            };
            store.update(|tx| {
                tx.put(t)?;
                tx.event(
                    "token.create",
                    "",
                    "cli",
                    format!("token {id} ({}{within})", a.name),
                );
                Ok::<_, String>(())
            })?;
            eprintln!("token {id} ({}); shown once:", a.name);
            println!("{secret}");
            Ok(())
        }
        Some("admin") if args.get(1).map(String::as_str) == Some("user") => {
            let name = args.get(2).ok_or(USAGE)?.clone();
            if !edgeslot_fleet::users::valid_name(&name) {
                return Err("user name: 1-32 of a-z 0-9 _ - (not \"me\")".into());
            }
            let a = parse(&args[3..])?;
            let mut password = String::new();
            std::io::stdin()
                .read_line(&mut password)
                .map_err(|e| format!("stdin: {e}"))?;
            let password = password.trim_end_matches(['\r', '\n']);
            let n = password.chars().count();
            if !(edgeslot_fleet::users::MIN_PASSWORD..=edgeslot_fleet::users::MAX_PASSWORD)
                .contains(&n)
            {
                return Err(format!(
                    "password: {}-{} characters",
                    edgeslot_fleet::users::MIN_PASSWORD,
                    edgeslot_fleet::users::MAX_PASSWORD
                ));
            }
            let store = open_data(&a.data)?;
            let old = store.read(|d| d.users.get(&name).cloned());
            // A password set here keeps the user's second factor unless
            // --reset-2fa (the way back for a lost phone and no admin).
            let mut u = old.clone().unwrap_or_else(|| {
                edgeslot_fleet::users::User::new(
                    &name,
                    a.role,
                    password,
                    edgeslot_fleet::store::now(),
                )
            });
            u.role = a.role;
            if let Some(s) = &a.scope {
                u.scope = s.clone();
            }
            if u.role == edgeslot_fleet::users::Role::Admin && !u.scope.is_empty() {
                return Err(
                    "--scope: an admin cannot have a scope (--scope \"\" clears it)".into(),
                );
            }
            u.password = edgeslot_fleet::users::hash_password(password);
            if a.reset_2fa {
                u.totp = None;
                u.totp_pending = None;
                u.recovery.clear();
            }
            let kind = if old.is_some() {
                "user.update"
            } else {
                "user.create"
            };
            store.update(|tx| {
                tx.put(u)?;
                tx.event(
                    kind,
                    "",
                    "cli",
                    format!("user {name} ({})", a.role.as_str()),
                );
                Ok::<_, String>(())
            })?;
            eprintln!("user {name} ({}) saved", a.role.as_str());
            Ok(())
        }
        Some("admin") if args.get(1).map(String::as_str) == Some("backup") => backup(&args[2..]),
        Some("admin") if args.get(1).map(String::as_str) == Some("restore") => {
            let file = PathBuf::from(args.get(2).ok_or(USAGE)?);
            let a = parse(&args[3..])?;
            if !args[3..].iter().any(|x| x == "--data") {
                return Err("admin restore: --data DIR needed (an empty or new folder)".into());
            }
            let info = edgeslot_fleet::backup::restore(&file, &a.data)?;
            edgeslot_fleet::upgrade::mark(&a.data)?;
            eprintln!(
                "restored a backup of edgeslot-fleet {} into {}: {}",
                info["version"].as_str().unwrap_or("?"),
                a.data.display(),
                info["records"]
            );
            Ok(())
        }
        _ => Err(USAGE.into()),
    }
}

/// The lock file `serve` holds in its data folder.
const LOCK: &str = edgeslot_fleet::observe::LOCK_FILE;

/// `admin backup`: from the running server (`--url`, consistent under its
/// lock) or from the folder of a stopped one (`--data`).
fn backup(args: &[String]) -> Result<(), String> {
    let a = parse(args)?;
    let out = a.out.clone().ok_or("admin backup: -o FILE needed")?;
    let tmp = out.with_extension("partial");
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)
        .map_err(|e| format!("{}: {e}", tmp.display()))?;
    let r = match &a.url {
        Some(url) => {
            let token = std::env::var("EDGESLOT_FLEET_TOKEN")
                .map_err(|_| "admin backup --url: an admin token in $EDGESLOT_FLEET_TOKEN")?;
            let url = edgeslot_tool::http::Url::parse(&format!(
                "{}/api/v1/backup{}",
                url.trim_end_matches('/'),
                if a.no_history { "?history=0" } else { "" }
            ))?;
            let headers = [("Authorization".to_string(), format!("Bearer {token}"))];
            edgeslot_tool::http::request("GET", &url, &headers, None, &mut f)
                .map_err(|e| e.to_string())
                .and_then(|r| match r.status {
                    200 => Ok(()),
                    s => Err(format!("backup request: HTTP {s}")),
                })
        }
        None => folder_backup(&a.data, a.no_history, &mut f),
    };
    let r = r.and_then(|()| f.sync_all().map_err(|e| e.to_string()));
    if let Err(e) = r {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    std::fs::rename(&tmp, &out).map_err(|e| format!("{}: {e}", out.display()))?;
    let size = std::fs::metadata(&out).map_or(0, |m| m.len());
    eprintln!(
        "backup written to {} ({size} bytes); it holds the server key: keep it like the data folder",
        out.display()
    );
    Ok(())
}

/// A backup of a data folder no server holds, into `f` (`admin backup
/// --data` and the backup taken before an upgrade).
fn folder_backup(
    data: &std::path::Path,
    no_history: bool,
    f: &mut std::fs::File,
) -> Result<(), String> {
    let lock = edgeslotd::lockfile::try_lock(&data.join(LOCK))
        .map_err(|e| format!("{}: {e}", data.display()))?;
    if lock.is_none() {
        return Err(format!(
            "{}: a server is running on this folder: use --url (consistent under its lock)",
            data.display()
        ));
    }
    // Checked and then streamed from the file (faz-30/05); a damaged one
    // stays out: restore would refuse it.
    let mut history = (!no_history)
        .then(|| std::fs::File::open(data.join(edgeslot_fleet::history::FILE)).ok())
        .flatten()
        .and_then(|mut f| {
            let len = edgeslot_fleet::history::check_file(&mut f).ok()?;
            Some((f, len))
        });
    // The journal goes with its snapshot (read leniently on start).
    let journal = history
        .as_ref()
        .and_then(|_| std::fs::read(data.join(edgeslot_fleet::history::JOURNAL)).ok());
    // Read as it is: a backup marks nothing.
    edgeslot_fleet::upgrade::state(data)?;
    let s = Store::open(data)?;
    let h = history
        .as_mut()
        .map(|(hf, len)| (hf as &mut dyn std::io::Read, *len));
    edgeslot_fleet::backup::create(&s, h, journal, f).map(|_| ())
}

/// Opens a data folder for `serve` and the admin commands (faz-34/02): a
/// new one is marked with this server's format; an older one is backed up
/// into `upgrade-backups/` first; a newer one is refused before anything
/// is written.
fn open_data(data: &std::path::Path) -> Result<Store, String> {
    use edgeslot_fleet::upgrade::{self, State};
    match upgrade::state(data)? {
        State::Current => Store::open(data),
        State::New => {
            let s = Store::open(data)?;
            upgrade::mark(data)?;
            Ok(s)
        }
        State::Older(from) => {
            let out = upgrade::backup_path(data, from)?;
            let tmp = out.with_extension("partial");
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&tmp)
                .map_err(|e| format!("{}: {e}", tmp.display()))?;
            let r = folder_backup(data, false, &mut f)
                .and_then(|()| f.sync_all().map_err(|e| e.to_string()));
            if let Err(e) = r {
                let _ = std::fs::remove_file(&tmp);
                return Err(format!(
                    "backup before the upgrade: {e} (nothing was changed)"
                ));
            }
            std::fs::rename(&tmp, &out).map_err(|e| format!("{}: {e}", out.display()))?;
            upgrade::mark(data)?;
            eprintln!(
                "edgeslot-fleet: data folder upgraded from format {from} to {}; the backup before it: {}",
                upgrade::DATA_FORMAT,
                out.display()
            );
            Store::open(data)
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("edgeslot-fleet: {e}");
            ExitCode::FAILURE
        }
    }
}

/// `--oidc-issuer` and its companions: single sign-on (faz-30/04a).
fn oidc_config(
    a: &Args,
    issuer: &str,
    public_url: Option<&str>,
) -> Result<edgeslot_fleet::oidc::Oidc, String> {
    use edgeslot_fleet::oidc::{Mapping, Oidc};
    Oidc::check_issuer(issuer)?;
    let public = public_url
        .ok_or("--oidc-issuer needs --public-url (the provider sends the browser back there)")?;
    let id = a
        .oidc_client_id
        .as_deref()
        .ok_or("--oidc-issuer needs --oidc-client-id")?;
    let secret = match &a.oidc_secret_file {
        Some(p) => std::fs::read_to_string(p)
            .map_err(|e| format!("--oidc-secret-file {}: {e}", p.display()))?
            .trim()
            .to_string(),
        None => String::new(),
    };
    let map = a
        .oidc_map
        .as_ref()
        .ok_or("--oidc-issuer needs --oidc-map")?;
    let map = std::fs::read_to_string(map)
        .map_err(|e| format!("--oidc-map {}: {e}", map.display()))
        .and_then(|t| Mapping::parse(&t))?;
    let mut o = Oidc::new(issuer, id, &secret, public, map);
    if let Some(l) = &a.oidc_label {
        if l.trim().is_empty() || l.len() > 40 {
            return Err("--oidc-label: 1–40 characters".into());
        }
        o.label = l.trim().to_string();
    }
    if let Some(h) = a.oidc_session_hours {
        o.session_secs = h * 3600;
    }
    Ok(o)
}
