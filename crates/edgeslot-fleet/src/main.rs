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
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args {
        listen: "127.0.0.1:8640".into(),
        data: PathBuf::from("/var/lib/edgeslot-fleet"),
        workers: 8,
        quiet: false,
        name: "admin".into(),
        demo: 0,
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
            let app = Arc::new(App::new(store));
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
