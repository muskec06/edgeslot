//! Test rig shared by the gates and the field trial: a Modbus TCP device
//! behind an on/off switch and /proc helpers for the daemon's children.

use std::fs;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use modbus_reader::frame;
use modbus_reader::sim::Sim;

/// Holding register the device counts up in (`Device::bump`).
pub const COUNTER_REG: usize = 7;

pub fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// The simulator behind a switch: offline, it drops connections and
/// refuses new ones, like a meter that lost power.
pub struct Device {
    pub addr: String,
    pub sim: Arc<Mutex<Sim>>,
    pub online: Arc<AtomicBool>,
    pub conns: Arc<Mutex<Vec<TcpStream>>>,
}

impl Device {
    pub fn start() -> std::io::Result<Self> {
        let l = TcpListener::bind("127.0.0.1:0")?;
        let addr = l.local_addr()?.to_string();
        let sim = Arc::new(Mutex::new(Sim::new(1, 64)));
        let online = Arc::new(AtomicBool::new(true));
        let conns: Arc<Mutex<Vec<TcpStream>>> = Arc::default();
        let (s2, o2, c2) = (sim.clone(), online.clone(), conns.clone());
        std::thread::spawn(move || {
            for conn in l.incoming() {
                let Ok(mut s) = conn else { return };
                if !o2.load(Ordering::SeqCst) {
                    let _ = s.shutdown(Shutdown::Both);
                    continue;
                }
                if let Ok(c) = s.try_clone() {
                    c2.lock().unwrap().push(c);
                }
                let sim = s2.clone();
                std::thread::spawn(move || {
                    let mut mbap = [0u8; 7];
                    while s.read_exact(&mut mbap).is_ok() {
                        let len = u16::from_be_bytes([mbap[4], mbap[5]]) as usize;
                        let mut pdu = vec![0u8; len.saturating_sub(1)];
                        if s.read_exact(&mut pdu).is_err() {
                            return;
                        }
                        let tid = u16::from_be_bytes([mbap[0], mbap[1]]);
                        let answer = sim.lock().unwrap().respond(mbap[6], &pdu);
                        if let Some(a) = answer {
                            if s.write_all(&frame::tcp_frame(tid, mbap[6], &a)).is_err() {
                                return;
                            }
                        }
                    }
                });
            }
        });
        Ok(Self {
            addr,
            sim,
            online,
            conns,
        })
    }

    pub fn set_online(&self, on: bool) {
        self.online.store(on, Ordering::SeqCst);
        if !on {
            for c in self.conns.lock().unwrap().drain(..) {
                let _ = c.shutdown(Shutdown::Both);
            }
        }
    }

    pub fn bump(&self) {
        let mut s = self.sim.lock().unwrap();
        s.holding[COUNTER_REG] = s.holding[COUNTER_REG].wrapping_add(1);
    }
}

pub fn children(pid: u32) -> Vec<(u32, String)> {
    let mut out = Vec::new();
    let Ok(dir) = fs::read_dir("/proc") else {
        return out;
    };
    for e in dir.flatten() {
        let Ok(p) = e.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        let Ok(stat) = fs::read_to_string(format!("/proc/{p}/stat")) else {
            continue;
        };
        let fields: Vec<&str> = stat
            .rsplit(')')
            .next()
            .unwrap_or("")
            .split_whitespace()
            .collect();
        if fields.get(1).and_then(|s| s.parse().ok()) != Some(pid) || fields.first() == Some(&"Z") {
            continue;
        }
        let cmd = fs::read(format!("/proc/{p}/cmdline")).unwrap_or_default();
        let exe = cmd.split(|b| *b == 0).next().unwrap_or(&[]);
        let name = Path::new(&*String::from_utf8_lossy(exe))
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        out.push((p, name));
    }
    out
}

pub fn pid_of(daemon: u32, exe: &str) -> Option<u32> {
    children(daemon)
        .into_iter()
        .find(|(_, n)| n == exe)
        .map(|(p, _)| p)
}

/// RSS in KB from smaps_rollup (a page-table walk, exact); /proc/<pid>/status
/// can under-report on older kernels, whose RSS counters are cached per
/// thread (seen as 4 KB for an active plugin on 5.10).
pub fn rss_kb(pid: u32) -> Option<u64> {
    let field = |file: &str, key: &str| -> Option<u64> {
        let s = fs::read_to_string(format!("/proc/{pid}/{file}")).ok()?;
        s.lines()
            .find(|l| l.starts_with(key))?
            .split_whitespace()
            .nth(1)?
            .parse()
            .ok()
    };
    field("smaps_rollup", "Rss:").or_else(|| field("status", "VmRSS:"))
}

pub fn machine() -> String {
    match fs::read_to_string("/proc/device-tree/model") {
        Ok(m) if !m.contains("dummy-virt") => format!("board: {}", m.trim_end_matches('\0').trim()),
        Ok(_) => "qemu virt machine (emulated), not a board".into(),
        Err(_) => "development machine, not a board".into(),
    }
}
