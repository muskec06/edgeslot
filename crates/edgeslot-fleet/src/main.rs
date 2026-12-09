//! `edgeslot-fleet`: the fleet server.

use std::net::TcpListener;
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
  edgeslot-fleet admin token [--data DIR] [--name NAME] [--role admin|operator|viewer]
  edgeslot-fleet admin user NAME [--data DIR] [--role admin|operator|viewer]
                       (reads the password from stdin; sets it again if the user exists)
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
    dist: Option<PathBuf>,
    dist_repo: Option<String>,
    dist_channel: String,
    public_url: Option<String>,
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
        dist: None,
        dist_repo: None,
        dist_channel: "stable".into(),
        public_url: None,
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
            "--dist" => a.dist = Some(PathBuf::from(val()?)),
            "--dist-repo" => a.dist_repo = Some(val()?),
            "--dist-channel" => a.dist_channel = val()?,
            "--public-url" => a.public_url = Some(val()?),
            "--role" => {
                a.role = edgeslot_fleet::users::Role::parse(&val()?)
                    .ok_or("--role: admin, operator or viewer")?;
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
            println!("edgeslot-fleet {}", api::VERSION);
            Ok(())
        }
        Some("serve") => {
            let a = parse(&args[1..])?;
            let store = Store::open(&a.data)?;
            if store.read(|d| d.tokens.is_empty() && d.users.is_empty()) {
                eprintln!(
                    "edgeslot-fleet: nobody can sign in yet: edgeslot-fleet admin user NAME --data {}",
                    a.data.display()
                );
            }
            let mut app = App::new(store);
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
            let store = Store::open(&a.data)?;
            let (t, secret) = api::new_token(&a.name, a.role);
            let id = t.id.clone();
            store.update(|tx| {
                tx.put(t)?;
                tx.event(
                    "token.create",
                    "",
                    "cli",
                    format!("token {id} ({})", a.name),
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
            let store = Store::open(&a.data)?;
            let old = store.read(|d| d.users.get(&name).cloned());
            let u = edgeslot_fleet::users::User {
                id: name.clone(),
                role: a.role,
                password: edgeslot_fleet::users::hash_password(password),
                created: old
                    .as_ref()
                    .map_or_else(edgeslot_fleet::store::now, |u| u.created),
                last_login: old.as_ref().map_or(0, |u| u.last_login),
            };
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
        _ => Err(USAGE.into()),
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
