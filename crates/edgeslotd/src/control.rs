//! Per-plugin control channel: handshake, then topic grants limited to what
//! the plugin's manifest declares.

use std::io;
use std::os::fd::OwnedFd;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use edgeslot_proto::msg::{ErrorCode, Kind, Msg};
use edgeslot_proto::{wire, PROTOCOL_VERSION};

use crate::bus::Bus;
use crate::devices::Opened;
use crate::manifest::Manifest;

/// What one plugin may open.
#[derive(Debug, Clone, Default)]
pub struct Grants {
    pub name: String,
    pub publish: Vec<String>,
    pub subscribe: Vec<String>,
    pub connect: Vec<String>,
    /// Set once the plugin completed Hello (its readiness, faz-2/04).
    pub ready: Arc<AtomicBool>,
}

impl Grants {
    pub fn from_manifest(m: &Manifest) -> Self {
        Self {
            name: m.name.clone(),
            publish: m.publish.iter().map(|t| t.topic.clone()).collect(),
            subscribe: m.subscribe.iter().map(|t| t.topic.clone()).collect(),
            connect: m.needs.connect.clone(),
            ready: Arc::default(),
        }
    }
}

fn error(sock: &OwnedFd, code: ErrorCode, message: String) -> io::Result<()> {
    wire::send(sock, &Msg::Error { code, message }, &[])
}

/// How long the runtime waits for a TCP peer on a plugin's behalf.
const CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// Connects to a peer declared under `needs.connect` and hands the socket over.
fn connect(sock: &OwnedFd, grants: &Grants, addr: String) -> io::Result<()> {
    if !grants.connect.contains(&addr) {
        let msg = format!(
            "connect {addr} is not declared in the manifest of {}",
            grants.name
        );
        return error(sock, ErrorCode::NotPermitted, msg);
    }
    let attempt = || -> io::Result<std::net::TcpStream> {
        let mut last = io::Error::new(io::ErrorKind::NotFound, "address did not resolve");
        for sa in std::net::ToSocketAddrs::to_socket_addrs(addr.as_str())? {
            match std::net::TcpStream::connect_timeout(&sa, CONNECT_TIMEOUT) {
                Ok(s) => return Ok(s),
                Err(e) => last = e,
            }
        }
        Err(last)
    };
    match attempt() {
        Ok(stream) => {
            let fd = OwnedFd::from(stream);
            wire::send(
                sock,
                &Msg::Connected { addr },
                &[std::os::fd::AsFd::as_fd(&fd)],
            )
        }
        Err(e) => error(sock, ErrorCode::ConnectFailed, format!("{addr}: {e}")),
    }
}

/// Serves one plugin until it closes the socket or misbehaves. `devices`
/// are handed over right after the handshake and closed on our side.
pub fn serve(sock: OwnedFd, grants: Grants, bus: Arc<Bus>, devices: Vec<Opened>) -> io::Result<()> {
    match wire::recv(&sock)? {
        None => return Ok(()),
        Some((Msg::Hello { version }, _)) if version == PROTOCOL_VERSION => {
            wire::send(
                &sock,
                &Msg::Welcome {
                    version: PROTOCOL_VERSION,
                    name: grants.name.clone(),
                    devices: devices.len() as u16,
                },
                &[],
            )?;
            for d in devices {
                wire::send(
                    &sock,
                    &Msg::Device {
                        kind: d.kind,
                        backend: d.backend,
                        name: d.name,
                        items: d.items,
                    },
                    &[std::os::fd::AsFd::as_fd(&d.fd)],
                )?;
            }
            grants.ready.store(true, Ordering::Relaxed);
        }
        Some((Msg::Hello { version }, _)) => {
            return error(
                &sock,
                ErrorCode::VersionMismatch,
                format!("runtime speaks protocol {PROTOCOL_VERSION}, plugin {version}"),
            );
        }
        Some(_) => return error(&sock, ErrorCode::BadMessage, "expected Hello".into()),
    }
    while let Some((msg, _fds)) = wire::recv(&sock)? {
        let (kind, topic) = match msg {
            Msg::Open { kind, topic } => (kind, topic),
            Msg::Connect { addr } => {
                connect(&sock, &grants, addr)?;
                continue;
            }
            _ => {
                error(&sock, ErrorCode::BadMessage, "expected Open".into())?;
                continue;
            }
        };
        let allowed = match kind {
            Kind::Publish => &grants.publish,
            Kind::Subscribe => &grants.subscribe,
        };
        if !allowed.contains(&topic) {
            error(
                &sock,
                ErrorCode::NotPermitted,
                format!(
                    "{kind:?} {topic} is not declared in the manifest of {}",
                    grants.name
                ),
            )?;
            continue;
        }
        let Some(t) = bus.get(&topic) else {
            error(&sock, ErrorCode::UnknownTopic, topic)?;
            continue;
        };
        let ring = match kind {
            Kind::Publish => t.ring_fd(),
            Kind::Subscribe => t.ring_ro_fd(),
        };
        wire::send(
            &sock,
            &Msg::Granted {
                kind,
                topic: topic.clone(),
                record_size: t.record_size,
                capacity: t.capacity,
                ring_len: t.ring_len,
                signal_len: t.signal_len,
            },
            &[ring, t.signal_fd()],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::parse;
    use std::path::Path;

    fn setup() -> (
        edgeslot_sdk::Client,
        std::thread::JoinHandle<io::Result<()>>,
    ) {
        let text = "name='p'\nversion='1'\nexec='x'\npublish=[{topic='a',record_size=16}]\nsubscribe=[{topic='b',record_size=8}]\n[needs]\nconnect=['127.0.0.1:1']\n";
        let m = parse(Path::new("p/slot.toml"), text).unwrap();
        let loaded = crate::manifest::Loaded {
            file: "p/slot.toml".into(),
            manifest: m.clone(),
        };
        let bus = Arc::new(Bus::from_manifests(&[loaded]).unwrap());
        let (rt, plugin) = wire::pair().unwrap();
        let h = std::thread::spawn(move || serve(rt, Grants::from_manifest(&m), bus, vec![]));
        (edgeslot_sdk::Client::from_fd(plugin).unwrap(), h)
    }

    #[test]
    fn grants_declared_topics_only() {
        let (c, h) = setup();
        assert_eq!(c.name(), "p");
        let mut p = c.publisher("a").unwrap();
        assert_eq!(p.record_size(), 16);
        p.send(b"hi").unwrap();
        assert_eq!(c.subscriber("b").unwrap().record_size(), 8);
        let e = c.subscriber("a").err().unwrap();
        assert_eq!(e.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(
            c.publisher("zzz").err().unwrap().kind(),
            io::ErrorKind::PermissionDenied
        );
        drop(c);
        h.join().unwrap().unwrap();
    }

    #[test]
    fn connects_only_to_declared_peers() {
        let (c, h) = setup();
        // Declared, nothing listening: the error says so.
        let e = c.connect("127.0.0.1:1").err().unwrap();
        assert_eq!(e.kind(), io::ErrorKind::ConnectionRefused, "{e}");
        let e = c.connect("127.0.0.1:2").err().unwrap();
        assert_eq!(e.kind(), io::ErrorKind::PermissionDenied, "{e}");
        drop(c);
        h.join().unwrap().unwrap();

        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap().to_string();
        let grants = Grants {
            name: "p".into(),
            connect: vec![addr.clone()],
            ..Grants::default()
        };
        let (rt, plugin) = wire::pair().unwrap();
        let bus = Arc::new(Bus::default());
        let h = std::thread::spawn(move || serve(rt, grants, bus, vec![]));
        let c = edgeslot_sdk::Client::from_fd(plugin).unwrap();
        let mut s = c.connect(&addr).unwrap();
        let (mut peer, _) = l.accept().unwrap();
        std::io::Write::write_all(&mut s, b"ping").unwrap();
        let mut b = [0u8; 4];
        std::io::Read::read_exact(&mut peer, &mut b).unwrap();
        assert_eq!(&b, b"ping");
        drop(c);
        h.join().unwrap().unwrap();
    }

    #[test]
    fn version_mismatch_is_refused() {
        let bus = Arc::new(Bus::default());
        let (rt, plugin) = wire::pair().unwrap();
        let h = std::thread::spawn(move || serve(rt, Grants::default(), bus, vec![]));
        wire::send(&plugin, &Msg::Hello { version: 999 }, &[]).unwrap();
        let (m, _) = wire::recv(&plugin).unwrap().unwrap();
        assert!(matches!(
            m,
            Msg::Error {
                code: ErrorCode::VersionMismatch,
                ..
            }
        ));
        h.join().unwrap().unwrap();
    }
}
