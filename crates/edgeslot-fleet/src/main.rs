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
  edgeslot-fleet serve [--listen 127.0.0.1:8640] [--data DIR] [--workers 8] [--quiet] [--demo N]
                       [--repo <url|folder|oci://registry/ns> [--trust DIR] [--repo-every 30]]
  edgeslot-fleet admin token [--data DIR] [--name NAME]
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
    repo: Option<String>,
    trust: PathBuf,
    repo_every: u64,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args {
        listen: "127.0.0.1:8640".into(),
        data: PathBuf::from("/var/lib/edgeslot-fleet"),
        workers: 8,
        quiet: false,
        name: "admin".into(),
        demo: 0,
        repo: None,
        trust: PathBuf::from(edgeslotd::sign::DEFAULT_TRUST_DIR),
        repo_every: 30,
    };
    let mut it = args.iter();
    while let Some(k) = it.next() {
        let mut val = || it.next().cloned().ok_or(format!("{k}: value missing"));
        match k.as_str() {
            "--listen" => a.listen = val()?,
            "--data" => a.data = PathBuf::from(val()?),
            "--workers" => a.workers = val()?.parse().map_err(|_| "--workers: a number")?,
            "--name" => a.name = val()?,
            "--demo" => a.demo = val()?.parse().map_err(|_| "--demo: a number of devices")?,
            "--quiet" => a.quiet = true,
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
            if store.read(|d| d.tokens.is_empty()) {
                eprintln!(
                    "edgeslot-fleet: no operator token yet: edgeslot-fleet admin token --data {}",
                    a.data.display()
                );
            }
            let mut app = App::new(store);
            if let Some(url) = &a.repo {
                let trust = edgeslotd::sign::Trust::from_dir(&a.trust)?;
                app.repo = Some(edgeslot_fleet::releases::Repo::new(url, trust)?);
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
                edgeslot_fleet::demo::start(Arc::clone(&app), a.demo, &a.data)?;
                eprintln!("edgeslot-fleet: demo mode, {} simulated devices", a.demo);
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
            let (t, secret) = api::new_token(&a.name);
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
