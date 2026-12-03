//! Test plugin used by the runtime's own tests. Not part of a deployment.
//!
//! Modes: `sleep`, `crash <ms>`, `exit0`, `alloc <mb>`, `env`,
//! `ignore-term`, `orphan <pidfile>`, `orphan-crash <pidfile>`.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

fn forever() -> ! {
    loop {
        std::thread::sleep(Duration::from_secs(3600));
    }
}

// The child is meant to outlive us: the runtime must clean it up.
#[allow(clippy::zombie_processes)]
fn spawn_orphan(pidfile: &str) {
    let me = std::env::current_exe().unwrap();
    let child = std::process::Command::new(me).arg("sleep").spawn().unwrap();
    std::fs::write(pidfile, child.id().to_string()).unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).cloned().unwrap_or_default();
    println!("testee up: {}", args.join(" "));
    match arg(0).as_str() {
        "sleep" => forever(),
        "crash" => {
            std::thread::sleep(Duration::from_millis(arg(1).parse().unwrap_or(0)));
            eprintln!("testee crashing");
            std::process::exit(3);
        }
        "exit0" => {}
        "alloc" => {
            let mb: usize = arg(1).parse().unwrap();
            let mut v: Vec<Vec<u8>> = Vec::new();
            for _ in 0..mb {
                v.push(vec![1u8; 1024 * 1024]);
            }
            println!("allocated {mb} MB");
            forever();
        }
        "env" => {
            for (k, v) in std::env::vars() {
                println!("env {k}={v}");
            }
            println!("cwd {}", std::env::current_dir().unwrap().display());
            forever();
        }
        "ignore-term" => {
            let flag = Arc::new(AtomicBool::new(false));
            signal_hook::flag::register(signal_hook::consts::SIGTERM, flag).unwrap();
            println!("ignoring SIGTERM");
            forever();
        }
        "orphan" => {
            spawn_orphan(&arg(1));
            forever();
        }
        "orphan-crash" => {
            spawn_orphan(&arg(1));
            std::thread::sleep(Duration::from_millis(50));
            std::process::exit(4);
        }
        other => {
            eprintln!("unknown mode {other}");
            std::process::exit(2);
        }
    }
}
