//! Test plugin used by the runtime's own tests. Not part of a deployment.
//!
//! Modes: `sleep`, `crash <ms>`, `exit0`, `alloc <mb>`, `env`,
//! `ignore-term`, `orphan <pidfile>`, `orphan-crash <pidfile>`,
//! `pub <topic> <interval_us>` (publishes a counter forever),
//! `sub <topic> <count> <outfile>` (checks `count` consecutive records),
//! `sub-crash <topic> <count>` (exits with 5 after `count` records),
//! `open <pub|sub> <topic>` (prints whether the runtime allowed it).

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
            // Open fds, minus the one read_dir itself uses.
            let mut fds: Vec<i32> = std::fs::read_dir("/proc/self/fd")
                .unwrap()
                .filter_map(|e| {
                    let e = e.ok()?;
                    let target = std::fs::read_link(e.path()).ok()?;
                    if target.ends_with("fd") && target.starts_with("/proc") {
                        return None;
                    }
                    e.file_name().to_str()?.parse().ok()
                })
                .collect();
            fds.sort();
            let fds: Vec<String> = fds.iter().map(i32::to_string).collect();
            println!("fds {}", fds.join(" "));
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
        "pub" => {
            let c = edgeslot_sdk::Client::from_env().unwrap();
            let mut p = c.publisher(&arg(1)).unwrap();
            let interval = Duration::from_micros(arg(2).parse().unwrap());
            for i in 0u64.. {
                p.send(&i.to_le_bytes()).unwrap();
                std::thread::sleep(interval);
            }
        }
        "sub" | "sub-crash" => {
            let c = edgeslot_sdk::Client::from_env().unwrap();
            let mut s = c.subscriber(&arg(1)).unwrap();
            let count: u64 = arg(2).parse().unwrap();
            let mut buf = vec![0u8; s.record_size()];
            let mut first = None;
            let mut prev = None;
            let mut gaps = 0;
            for _ in 0..count {
                s.recv(&mut buf);
                let v = u64::from_le_bytes(buf[..8].try_into().unwrap());
                first.get_or_insert(v);
                if prev.is_some_and(|p| p + 1 != v) {
                    gaps += 1;
                }
                prev = Some(v);
            }
            if arg(0) == "sub-crash" {
                std::process::exit(5);
            }
            let report = format!(
                "first {} last {} gaps {gaps} lost {}\n",
                first.unwrap(),
                prev.unwrap(),
                s.lost()
            );
            std::fs::write(arg(3), report).unwrap();
            forever();
        }
        "open" => {
            let c = edgeslot_sdk::Client::from_env().unwrap();
            let r = match arg(1).as_str() {
                "pub" => c.publisher(&arg(2)).map(|_| ()),
                _ => c.subscriber(&arg(2)).map(|_| ()),
            };
            println!("open {} {}: {:?}", arg(1), arg(2), r.map_err(|e| e.kind()));
            forever();
        }
        other => {
            eprintln!("unknown mode {other}");
            std::process::exit(2);
        }
    }
}
