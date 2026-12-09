//! `modbus-reader` plugin: polls configured registers over Modbus RTU (the
//! serial port the runtime passed in) or Modbus TCP and publishes one record
//! per point per cycle on `<topic>`, plus running error counters on
//! `<topic>/stats`. Read-only: it only sends function codes 3 and 4. With
//! `[fleet] preview` in its manifest it also keeps the latest values in
//! `$EDGESLOT_PREVIEW` for the fleet panel.

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use modbus_reader::config::{Config, Link};
use modbus_reader::frame::Error;
use modbus_reader::record::{self, Stats, Value};
use modbus_reader::transport::{Rtu, Tcp, Transport};

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cfg = match Config::parse(&args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("modbus-reader: {e}");
            std::process::exit(2);
        }
    };
    if let Err(e) = run(cfg) {
        eprintln!("modbus-reader: {e}");
        std::process::exit(1);
    }
}

fn run(cfg: Config) -> std::io::Result<()> {
    let mut client = edgeslot_sdk::Client::from_env()?;
    let mut values = client.publisher(&cfg.topic)?;
    let mut stats_out = client.publisher(&format!("{}/stats", cfg.topic))?;
    let mut link: Box<dyn Transport> = match &cfg.link {
        Link::Rtu(path) => Box::new(Rtu::new(client.serial(path)?, cfg.timeout)),
        // The runtime connects (the address must be under needs.connect).
        Link::Tcp(addr) => {
            let addr = addr.clone();
            let connect = Box::new(move || client.connect(&addr));
            Box::new(Tcp::with_connector(connect, cfg.timeout))
        }
    };
    println!(
        "ready modbus-reader {:?} unit {} points {}",
        cfg.link,
        cfg.unit,
        cfg.points.len()
    );

    let mut preview = modbus_reader::preview::Preview::from_env(
        cfg.points.iter().map(|p| p.name.clone()).collect(),
    );
    let mut stats = Stats::default();
    let mut next = Instant::now();
    loop {
        for (i, p) in cfg.points.iter().enumerate() {
            let count = p.kind.registers();
            let mut result = Err(Error::Timeout);
            for _ in 0..=cfg.retries {
                result = link.read(cfg.unit, p.function, p.addr, count);
                match &result {
                    Ok(_) => stats.ok += 1,
                    Err(Error::Timeout) => stats.timeouts += 1,
                    Err(Error::Exception(_)) => stats.exceptions += 1,
                    Err(Error::BadFrame(_)) | Err(Error::Io(_)) => stats.bad_frames += 1,
                }
                // Retrying an exception gets the same answer.
                if matches!(result, Ok(_) | Err(Error::Exception(_))) {
                    break;
                }
            }
            let (status, code, value) = match result {
                Ok(regs) => (record::STATUS_OK, 0, p.kind.decode(&regs) * p.scale),
                Err(e) => {
                    let (s, c) = match e {
                        Error::Timeout => (record::STATUS_TIMEOUT, 0),
                        Error::Exception(c) => (record::STATUS_EXCEPTION, u16::from(c)),
                        Error::BadFrame(_) => (record::STATUS_BAD_FRAME, 0),
                        Error::Io(_) => (record::STATUS_IO, 0),
                    };
                    (s, c, f64::NAN)
                }
            };
            let v = Value {
                unix_ms: unix_ms(),
                point: i as u32,
                status,
                code,
                value,
            };
            values.send_with(record::VALUE_RECORD as usize, |b| v.encode(b))?;
            if let Some(p) = preview.as_mut() {
                p.set(i, value);
            }
        }
        if let Some(p) = preview.as_mut() {
            if let Err(e) = p.flush(Instant::now()) {
                eprintln!("modbus-reader: preview: {e}");
            }
        }
        stats_out.send_with(record::STATS_RECORD as usize, |b| stats.encode(b))?;

        next += cfg.poll;
        let now = Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else {
            // Fell behind (slow line): start the next cycle now, don't burst.
            next = now;
        }
    }
}
