//! A tiny MQTT 3.1.1 broker for tests: accepts QoS 0/1 publishes and
//! records them; it never forwards. `set_online(false)` cuts every
//! connection and turns new ones away, simulating an outage.

use std::io::{self, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use crate::mqtt;

#[derive(Default)]
struct State {
    online: bool,
    received: Vec<(String, Vec<u8>)>,
    conns: Vec<TcpStream>,
    connects: u32,
}

pub struct Broker {
    addr: String,
    state: Arc<Mutex<State>>,
}

fn handle(mut s: TcpStream, state: Arc<Mutex<State>>) -> io::Result<()> {
    let Some(p) = mqtt::read_packet(&mut s)? else {
        return Ok(());
    };
    if p.kind != mqtt::CONNECT || mqtt::parse_connect(&p).is_none() {
        return Ok(());
    }
    {
        let mut st = state.lock().unwrap();
        if !st.online {
            return Ok(());
        }
        st.connects += 1;
    }
    s.write_all(&mqtt::connack(0))?;
    while let Some(p) = mqtt::read_packet(&mut s)? {
        match p.kind {
            mqtt::PUBLISH => {
                let Some((topic, id, payload)) = mqtt::parse_publish(&p) else {
                    return Ok(());
                };
                {
                    // Offline: neither stored nor acked, so the client resends.
                    let mut st = state.lock().unwrap();
                    if !st.online {
                        return Ok(());
                    }
                    st.received.push((topic, payload));
                }
                if let Some(id) = id {
                    s.write_all(&mqtt::puback(id))?;
                }
            }
            mqtt::PINGREQ => s.write_all(&mqtt::pingresp())?,
            mqtt::DISCONNECT => return Ok(()),
            _ => {}
        }
    }
    Ok(())
}

impl Broker {
    /// Listens on 127.0.0.1 (random port), online.
    pub fn start() -> io::Result<Self> {
        let l = TcpListener::bind("127.0.0.1:0")?;
        let addr = l.local_addr()?.to_string();
        let state = Arc::new(Mutex::new(State {
            online: true,
            ..State::default()
        }));
        let st = state.clone();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let Ok(s) = s else { return };
                let mut g = st.lock().unwrap();
                if !g.online {
                    let _ = s.shutdown(Shutdown::Both);
                    continue;
                }
                if let Ok(c) = s.try_clone() {
                    g.conns.push(c);
                }
                let st = st.clone();
                std::thread::spawn(move || {
                    let _ = handle(s, st);
                });
            }
        });
        Ok(Self { addr, state })
    }

    pub fn addr(&self) -> &str {
        &self.addr
    }

    pub fn set_online(&self, online: bool) {
        let mut st = self.state.lock().unwrap();
        st.online = online;
        if !online {
            for c in st.conns.drain(..) {
                let _ = c.shutdown(Shutdown::Both);
            }
        }
    }

    pub fn received(&self) -> Vec<(String, Vec<u8>)> {
        self.state.lock().unwrap().received.clone()
    }

    /// Removes and returns what was received so far (long runs: keeps the
    /// broker's memory flat).
    pub fn take(&self) -> Vec<(String, Vec<u8>)> {
        std::mem::take(&mut self.state.lock().unwrap().received)
    }

    /// Accepted CONNECTs so far.
    pub fn connects(&self) -> u32 {
        self.state.lock().unwrap().connects
    }
}
