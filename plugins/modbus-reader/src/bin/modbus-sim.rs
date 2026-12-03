//! Stand-alone Modbus simulator: `modbus-sim tcp <addr> [unit]` or
//! `modbus-sim rtu <tty-path> [unit]` (the tty must already be raw).

use std::fs::OpenOptions;
use std::net::TcpListener;

use modbus_reader::sim::Sim;

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let unit = args.get(2).and_then(|u| u.parse().ok()).unwrap_or(1);
    let sim = Sim::new(unit, 1000);
    match (args.first().map(String::as_str), args.get(1)) {
        (Some("tcp"), Some(addr)) => {
            let l = TcpListener::bind(addr)?;
            println!("modbus-sim: unit {unit} on tcp {}", l.local_addr()?);
            sim.serve_tcp(l);
        }
        (Some("rtu"), Some(path)) => {
            let port = OpenOptions::new().read(true).write(true).open(path)?;
            println!("modbus-sim: unit {unit} on {path}");
            sim.serve_rtu(port);
        }
        _ => {
            eprintln!("usage: modbus-sim tcp <addr> [unit] | rtu <tty-path> [unit]");
            std::process::exit(2);
        }
    }
    Ok(())
}
