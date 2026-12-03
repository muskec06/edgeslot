//! Fake-sensor reader: parses `T=<celsius>` lines from its serial port and
//! publishes `sensor/raw` records (u64 sequence, f64 value; little-endian).

use std::io::{BufRead, BufReader};

fn main() -> std::io::Result<()> {
    let mut client = edgeslot_sdk::Client::from_env()?;
    let port_path = client
        .devices()
        .next()
        .map(|d| d.name.clone())
        .expect("manifest declares a serial port");
    let port = client.serial(&port_path)?;
    let mut out = client.publisher("sensor/raw")?;
    println!("ready sensor on {port_path}");
    let mut seq = 0u64;
    for line in BufReader::new(port).lines() {
        let line = line?;
        let Some(v) = line
            .trim()
            .strip_prefix("T=")
            .and_then(|v| v.parse::<f64>().ok())
        else {
            eprintln!("sensor: ignoring {line:?}");
            continue;
        };
        out.send_with(16, |buf| {
            buf[..8].copy_from_slice(&seq.to_le_bytes());
            buf[8..].copy_from_slice(&v.to_le_bytes());
        })?;
        seq += 1;
    }
    Ok(())
}
