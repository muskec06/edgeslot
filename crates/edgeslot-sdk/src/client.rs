//! Connection to the runtime over the inherited control socket.

use std::io;
use std::os::fd::OwnedFd;

use edgeslot_proto::msg::{Kind, Msg};
use edgeslot_proto::{wire, CONTROL_FD_ENV, PROTOCOL_VERSION};

use crate::map::inherited_fd;
use crate::ring::{Publisher, Subscriber, TopicInfo};

/// A plugin's session with the runtime.
pub struct Client {
    sock: OwnedFd,
    name: String,
}

impl Client {
    /// Connects using the socket named by `EDGESLOT_CONTROL_FD`. Call once.
    pub fn from_env() -> io::Result<Self> {
        let raw = std::env::var(CONTROL_FD_ENV)
            .map_err(|_| io::Error::new(io::ErrorKind::NotFound, "not started by edgeslotd"))?
            .parse()
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "bad control fd"))?;
        Self::from_fd(inherited_fd(raw)?)
    }

    /// Performs the version handshake on an already connected socket.
    pub fn from_fd(sock: OwnedFd) -> io::Result<Self> {
        wire::send(
            &sock,
            &Msg::Hello {
                version: PROTOCOL_VERSION,
            },
            &[],
        )?;
        match request_reply(&sock)? {
            (Msg::Welcome { version, name }, _) if version == PROTOCOL_VERSION => {
                Ok(Self { sock, name })
            }
            (other, _) => Err(unexpected(other)),
        }
    }

    /// Plugin name as known to the runtime.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn publisher(&self, topic: &str) -> io::Result<Publisher> {
        let (ring, signal, info) = self.open(Kind::Publish, topic)?;
        Publisher::from_fds(ring, signal, info)
    }

    pub fn subscriber(&self, topic: &str) -> io::Result<Subscriber> {
        let (ring, signal, info) = self.open(Kind::Subscribe, topic)?;
        Subscriber::from_fds(ring, signal, info)
    }

    fn open(&self, kind: Kind, topic: &str) -> io::Result<(OwnedFd, OwnedFd, TopicInfo)> {
        wire::send(
            &self.sock,
            &Msg::Open {
                kind,
                topic: topic.into(),
            },
            &[],
        )?;
        match request_reply(&self.sock)? {
            (
                Msg::Granted {
                    record_size,
                    capacity,
                    ring_len,
                    signal_len,
                    ..
                },
                fds,
            ) if fds.len() == 2 => {
                let mut fds = fds.into_iter();
                let (ring, signal) = (fds.next().unwrap(), fds.next().unwrap());
                let info = TopicInfo {
                    record_size,
                    capacity,
                    ring_len,
                    signal_len,
                };
                Ok((ring, signal, info))
            }
            (other, _) => Err(unexpected(other)),
        }
    }
}

fn request_reply(sock: &OwnedFd) -> io::Result<(Msg, Vec<OwnedFd>)> {
    wire::recv(sock)?.ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "runtime closed"))
}

fn unexpected(m: Msg) -> io::Error {
    match m {
        Msg::Error { code, message } => match code {
            edgeslot_proto::msg::ErrorCode::NotPermitted => {
                io::Error::new(io::ErrorKind::PermissionDenied, message)
            }
            edgeslot_proto::msg::ErrorCode::UnknownTopic => {
                io::Error::new(io::ErrorKind::NotFound, message)
            }
            _ => io::Error::other(format!("{code:?}: {message}")),
        },
        other => io::Error::other(format!("unexpected reply: {other:?}")),
    }
}
