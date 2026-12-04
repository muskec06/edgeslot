//! Test plugin for the virtual board (faz-4/02): exercises one device kind
//! through the runtime's descriptors and prints one result line.
//!
//!   devcheck gpio <chip> <line>                 set the output line 1, 0, 1 and read it back
//!   devcheck i2c <bus> <addr> <reg> <expect>    register read with a repeated start;
//!                                               <expect> `nack`: no device must answer
//!   devcheck stats <topic> <min-ok>             a modbus-reader stats topic reaches min-ok
//!                                               successful polls with no bad frames
//!
//! Prints `devcheck <kind> PASS|FAIL <detail>` and exits 0 on PASS (done,
//! not restarted) or 1 on FAIL.
use std::process::exit;
use std::time::{Duration, Instant};

fn num(s: &str) -> u64 {
    let r = match s.strip_prefix("0x") {
        Some(h) => u64::from_str_radix(h, 16),
        None => s.parse(),
    };
    r.unwrap_or_else(|_| {
        eprintln!("devcheck: bad number {s}");
        exit(2)
    })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let kind = args.first().map(String::as_str).unwrap_or("");
    let result = run(kind, &args[1..]);
    match result {
        Ok(detail) => {
            println!("devcheck {kind} PASS {detail}");
            exit(0)
        }
        Err(detail) => {
            println!("devcheck {kind} FAIL {detail}");
            exit(1)
        }
    }
}

fn run(kind: &str, a: &[String]) -> Result<String, String> {
    let mut client = edgeslot_sdk::Client::from_env().map_err(|e| format!("hello: {e}"))?;
    match (kind, a) {
        ("gpio", [chip, line]) => {
            let line = num(line) as u32;
            let gpio = client.gpio(chip).map_err(|e| format!("open: {e}"))?;
            let mut seen = Vec::new();
            for level in [true, false, true] {
                gpio.set(line, level).map_err(|e| format!("set: {e}"))?;
                seen.push(gpio.get(line).map_err(|e| format!("get: {e}"))?);
            }
            let detail = format!("{chip} line {line} read back {seen:?}");
            if seen == [true, false, true] {
                Ok(detail)
            } else {
                Err(detail)
            }
        }
        ("i2c", [bus, addr, reg, expect]) => {
            let (addr, reg) = (num(addr) as u16, num(reg) as u8);
            let mut i2c = client
                .i2c(num(bus) as u32)
                .map_err(|e| format!("open: {e}"))?;
            let mut v = [0u8; 1];
            let r = i2c.write_read(addr, &[reg], &mut v);
            if expect == "nack" {
                // ENXIO / EREMOTEIO: the adapter saw no acknowledge.
                return match r {
                    Err(e) if matches!(e.raw_os_error(), Some(6) | Some(121)) => {
                        Ok(format!("bus {bus} 0x{addr:02x}: no device ({e})"))
                    }
                    Err(e) => Err(format!(
                        "bus {bus} 0x{addr:02x}: {e}, expected no acknowledge"
                    )),
                    Ok(()) => Err(format!("bus {bus} 0x{addr:02x} answered 0x{:02x}", v[0])),
                };
            }
            let expect = num(expect) as u8;
            r.map_err(|e| format!("0x{addr:02x} reg 0x{reg:02x}: {e}"))?;
            let detail = format!("bus {bus} 0x{addr:02x} reg 0x{reg:02x} = 0x{:02x}", v[0]);
            if v[0] == expect {
                Ok(detail)
            } else {
                Err(format!("{detail}, expected 0x{expect:02x}"))
            }
        }
        ("stats", [topic, min_ok]) => {
            let min_ok = num(min_ok);
            let mut sub = client
                .subscriber(topic)
                .map_err(|e| format!("subscribe: {e}"))?;
            let mut buf = [0u8; 32];
            let end = Instant::now() + Duration::from_secs(60);
            let mut last = [0u64; 4];
            while Instant::now() < end {
                if sub.recv_timeout(&mut buf, Duration::from_secs(1)) == Some(32) {
                    for (i, v) in last.iter_mut().enumerate() {
                        *v = u64::from_le_bytes(buf[i * 8..i * 8 + 8].try_into().unwrap());
                    }
                    if last[0] >= min_ok {
                        break;
                    }
                }
            }
            let [ok, timeouts, exceptions, bad] = last;
            let detail =
                format!("ok={ok} timeouts={timeouts} exceptions={exceptions} bad_frames={bad}");
            if ok >= min_ok && bad == 0 {
                Ok(detail)
            } else {
                Err(detail)
            }
        }
        _ => {
            eprintln!("usage: devcheck gpio <chip> <line> | i2c <bus> <addr> <reg> <expect> | stats <topic> <min-ok>");
            exit(2)
        }
    }
}
