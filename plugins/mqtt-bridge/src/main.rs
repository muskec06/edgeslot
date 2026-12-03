//! `mqtt-bridge` plugin: forwards local topics to an MQTT broker at QoS 1.
//!
//! The broker connection is opened by the runtime (`needs.connect`), so
//! the plugin needs no network access of its own. While the broker is
//! unreachable records queue in memory and then in a bounded disk spool;
//! after reconnecting they go out in their original order (at least once:
//! anything not acked is sent again, flagged DUP).

use std::collections::VecDeque;
use std::io::Write;
use std::net::{Shutdown, TcpStream};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mqtt_bridge::config::Config;
use mqtt_bridge::format;
use mqtt_bridge::mqtt::{self, Packet};
use mqtt_bridge::outbox::{Entry, Outbox, Spool};

enum Event {
    Record(usize, Vec<u8>),
    Packet(u64, Packet),
    Closed(u64, String),
}

struct Conn {
    stream: TcpStream,
    generation: u64,
    last_sent: Instant,
    last_recv: Instant,
}

const BACKOFF_MIN: Duration = Duration::from_millis(200);
const BACKOFF_MAX: Duration = Duration::from_secs(30);

fn main() {
    if let Err(e) = run() {
        eprintln!("mqtt-bridge: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let client = edgeslot_sdk::Client::from_env().map_err(|e| format!("runtime: {e}"))?;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cfg = Config::parse(&args, client.name())?;
    let password = match &cfg.password_file {
        Some(p) => Some(std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?),
        None => None,
    };
    let password = password.map(|p| p.trim_ascii_end().to_vec());

    let (tx, rx) = mpsc::channel();
    for (i, r) in cfg.routes.iter().enumerate() {
        let mut sub = client
            .subscriber(&r.local)
            .map_err(|e| format!("subscribe {}: {e}", r.local))?;
        if let Some(f) = &r.json {
            if format::width(f) > sub.record_size() {
                return Err(format!("--json {}: fields exceed the record size", r.local));
            }
        }
        let tx = tx.clone();
        let name = r.local.clone();
        std::thread::spawn(move || {
            let mut buf = vec![0u8; sub.record_size()];
            let mut lost = 0;
            loop {
                let n = sub.recv(&mut buf);
                if sub.lost() != lost {
                    lost = sub.lost();
                    eprintln!(
                        "mqtt-bridge: {name}: {lost} records overwritten before they were read"
                    );
                }
                if tx.send(Event::Record(i, buf[..n].to_vec())).is_err() {
                    return;
                }
            }
        });
    }
    let topics: Vec<Arc<str>> = cfg
        .routes
        .iter()
        .map(|r| r.remote.as_str().into())
        .collect();
    let spool = Spool::open(&cfg.spool_dir, cfg.spool_max_bytes)
        .map_err(|e| format!("spool {}: {e}", cfg.spool_dir.display()))?;
    let mut outbox = Outbox::new(cfg.mem_records, spool);
    println!(
        "ready mqtt-bridge broker {} routes {} spooled {}",
        cfg.broker,
        cfg.routes.len(),
        outbox.spool.len()
    );

    let keepalive = Duration::from_secs(u64::from(cfg.keepalive_s.max(1)));
    let mut conn: Option<Conn> = None;
    let mut generation = 0u64;
    let mut inflight: VecDeque<(u16, Entry)> = VecDeque::new();
    let mut next_pid = 0u16;
    let mut backoff = BACKOFF_MIN;
    let mut next_attempt = Instant::now();
    let mut acked = 0u64;
    let mut reported_drop = 0u64;

    loop {
        let now = Instant::now();
        if conn.is_none() && now >= next_attempt {
            match open(&client, &cfg, password.as_deref()) {
                Ok(stream) => {
                    generation += 1;
                    let reader = stream.try_clone().map_err(|e| e.to_string())?;
                    spawn_reader(reader, generation, tx.clone());
                    let mut c = Conn {
                        stream,
                        generation,
                        last_sent: now,
                        last_recv: now,
                    };
                    println!(
                        "connected to {}: queued {}, in flight {}, spool dropped {}",
                        cfg.broker,
                        outbox.len(),
                        inflight.len(),
                        outbox.spool.dropped
                    );
                    // Unacked publishes first, in order, marked as duplicates.
                    let ok = inflight.iter().all(|(pid, e)| {
                        c.stream
                            .write_all(&mqtt::publish(&e.topic, *pid, &e.payload, true))
                            .is_ok()
                    });
                    c.last_sent = Instant::now();
                    backoff = BACKOFF_MIN;
                    if ok {
                        conn = Some(c);
                    } else {
                        let _ = c.stream.shutdown(Shutdown::Both);
                        next_attempt = Instant::now() + backoff;
                    }
                }
                Err(e) => {
                    eprintln!("mqtt-bridge: {}: {e} (retry in {backoff:?})", cfg.broker);
                    next_attempt = now + backoff;
                    backoff = (backoff * 2).min(BACKOFF_MAX);
                }
            }
        }

        if let Some(c) = &mut conn {
            let mut broken = false;
            while inflight.len() < cfg.window {
                let Some(e) = outbox.pop() else { break };
                loop {
                    next_pid = next_pid.wrapping_add(1);
                    if next_pid != 0 && !inflight.iter().any(|(p, _)| *p == next_pid) {
                        break;
                    }
                }
                let pkt = mqtt::publish(&e.topic, next_pid, &e.payload, false);
                inflight.push_back((next_pid, e));
                if c.stream.write_all(&pkt).is_err() {
                    broken = true;
                    break;
                }
                c.last_sent = Instant::now();
            }
            if broken {
                drop_conn(&mut conn, &mut next_attempt, "write failed");
            }
        }
        if outbox.spool.dropped != reported_drop {
            reported_drop = outbox.spool.dropped;
            eprintln!("mqtt-bridge: spool full, {reported_drop} oldest records dropped so far");
        }

        // Sleep until something happens or a timer is due.
        let now = Instant::now();
        let wake = match &conn {
            Some(c) => (c.last_sent + keepalive / 2).min(c.last_recv + keepalive * 3 / 2),
            None => next_attempt,
        };
        let event = match rx.recv_timeout(wake.saturating_duration_since(now)) {
            Ok(ev) => Some(ev),
            Err(mpsc::RecvTimeoutError::Timeout) => None,
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err("all inputs ended".into()),
        };
        match event {
            Some(Event::Record(i, data)) => {
                let payload = match &cfg.routes[i].json {
                    Some(f) => format::to_json(f, &data).into_bytes(),
                    None => data,
                };
                outbox.push(Entry::new(topics[i].clone(), payload));
            }
            Some(Event::Packet(g, p)) => {
                let Some(c) = conn.as_mut().filter(|c| c.generation == g) else {
                    continue;
                };
                c.last_recv = Instant::now();
                if p.kind == mqtt::PUBACK {
                    let id = mqtt::packet_id(&p.body);
                    if let Some(pos) = inflight.iter().position(|(pid, _)| Some(*pid) == id) {
                        let (_, e) = inflight.remove(pos).expect("found");
                        outbox.ack(&e);
                        acked += 1;
                    }
                }
            }
            Some(Event::Closed(g, why)) if conn.as_ref().is_some_and(|c| c.generation == g) => {
                drop_conn(&mut conn, &mut next_attempt, &why);
                println!("acked so far {acked}");
            }
            Some(Event::Closed(..)) | None => {}
        }

        // Keepalive.
        let now = Instant::now();
        if let Some(c) = &mut conn {
            if now >= c.last_recv + keepalive * 3 / 2 {
                drop_conn(&mut conn, &mut next_attempt, "broker silent");
            } else if now >= c.last_sent + keepalive / 2 {
                if c.stream.write_all(&mqtt::pingreq()).is_err() {
                    drop_conn(&mut conn, &mut next_attempt, "write failed");
                } else {
                    c.last_sent = now;
                }
            }
        }
    }
}

fn drop_conn(conn: &mut Option<Conn>, next_attempt: &mut Instant, why: &str) {
    if let Some(c) = conn.take() {
        let _ = c.stream.shutdown(Shutdown::Both);
        eprintln!("mqtt-bridge: disconnected: {why}");
        *next_attempt = Instant::now() + BACKOFF_MIN;
    }
}

fn open(
    client: &edgeslot_sdk::Client,
    cfg: &Config,
    password: Option<&[u8]>,
) -> Result<TcpStream, String> {
    let mut s = client.connect(&cfg.broker).map_err(|e| e.to_string())?;
    let timeout = Some(Duration::from_secs(5));
    s.set_read_timeout(timeout).map_err(|e| e.to_string())?;
    s.set_write_timeout(timeout).map_err(|e| e.to_string())?;
    let _ = s.set_nodelay(true);
    let hello = mqtt::connect(
        &cfg.client_id,
        cfg.keepalive_s,
        cfg.username.as_deref(),
        password,
    );
    s.write_all(&hello).map_err(|e| e.to_string())?;
    match mqtt::read_packet(&mut s) {
        Ok(Some(p)) if p.kind == mqtt::CONNACK && p.body.get(1) == Some(&0) => {}
        Ok(Some(p)) if p.kind == mqtt::CONNACK => {
            return Err(format!("broker refused: return code {:?}", p.body.get(1)))
        }
        Ok(_) => return Err("connection closed before CONNACK".into()),
        Err(e) => return Err(format!("waiting for CONNACK: {e}")),
    }
    s.set_read_timeout(None).map_err(|e| e.to_string())?;
    Ok(s)
}

fn spawn_reader(mut s: TcpStream, generation: u64, tx: mpsc::Sender<Event>) {
    std::thread::spawn(move || loop {
        match mqtt::read_packet(&mut s) {
            Ok(Some(p)) => {
                if tx.send(Event::Packet(generation, p)).is_err() {
                    return;
                }
            }
            Ok(None) => {
                let _ = tx.send(Event::Closed(
                    generation,
                    "broker closed the connection".into(),
                ));
                return;
            }
            Err(e) => {
                let _ = tx.send(Event::Closed(generation, e.to_string()));
                return;
            }
        }
    });
}
