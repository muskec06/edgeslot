//! One request at a time over a serial line (RTU) or a TCP connection.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::os::fd::AsFd;
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec};

use crate::frame::{self, Error};

/// Something that can exchange one read request for its register values.
pub trait Transport {
    fn read(&mut self, unit: u8, function: u8, addr: u16, count: u16) -> Result<Vec<u16>, Error>;
}

/// Waits until `fd` is readable or `deadline` passes.
fn wait_readable(fd: impl AsFd, deadline: Instant) -> Result<(), Error> {
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(Error::Timeout);
        }
        let ts = Timespec::try_from(left).map_err(|_| Error::Io("bad timeout".into()))?;
        let mut fds = [PollFd::new(&fd, PollFlags::IN)];
        match rustix::event::poll(&mut fds, Some(&ts)) {
            Ok(0) => return Err(Error::Timeout),
            Ok(_) => return Ok(()),
            Err(rustix::io::Errno::INTR) => continue,
            Err(e) => return Err(Error::Io(e.to_string())),
        }
    }
}

/// Reads exactly `buf.len()` bytes before `deadline`.
fn read_full<T: Read + AsFd>(port: &mut T, buf: &mut [u8], deadline: Instant) -> Result<(), Error> {
    let mut got = 0;
    while got < buf.len() {
        wait_readable(port.as_fd(), deadline)?;
        match port.read(&mut buf[got..]) {
            Ok(0) => return Err(Error::Io("end of stream".into())),
            Ok(n) => got += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

/// Modbus RTU over a serial port (or any byte stream with an fd).
pub struct Rtu<T> {
    port: T,
    timeout: Duration,
}

impl<T: Read + Write + AsFd> Rtu<T> {
    pub fn new(port: T, timeout: Duration) -> Self {
        Self { port, timeout }
    }

    /// Discards whatever is waiting on the line (late answers, noise).
    fn drain(&mut self) {
        // Not a tty (tests may use a socket): fall back to reading what is there.
        if rustix::termios::tcflush(&self.port, rustix::termios::QueueSelector::IFlush).is_ok() {
            return;
        }
        let mut junk = [0u8; 256];
        while wait_readable(self.port.as_fd(), Instant::now() + Duration::from_millis(1)).is_ok() {
            if !matches!(self.port.read(&mut junk), Ok(n) if n > 0) {
                break;
            }
        }
    }
}

impl<T: Read + Write + AsFd> Transport for Rtu<T> {
    fn read(&mut self, unit: u8, function: u8, addr: u16, count: u16) -> Result<Vec<u16>, Error> {
        self.drain();
        let req = frame::rtu_frame(unit, &frame::read_request(function, addr, count));
        self.port.write_all(&req)?;
        let deadline = Instant::now() + self.timeout;
        let mut head = [0u8; 2];
        read_full(&mut self.port, &mut head, deadline)?;
        let mut resp = vec![0u8; frame::rtu_response_len(head[1], count)];
        resp[..2].copy_from_slice(&head);
        read_full(&mut self.port, &mut resp[2..], deadline)?;
        let (got_unit, pdu) = frame::rtu_unframe(&resp)?;
        if got_unit != unit {
            return Err(Error::BadFrame("wrong unit"));
        }
        frame::parse_read_response(function, count, pdu)
    }
}

/// Opens a new TCP connection to the device.
pub type Connector = Box<dyn FnMut() -> std::io::Result<TcpStream>>;

/// Modbus TCP; reconnects lazily after a failure.
pub struct Tcp {
    connect: Connector,
    timeout: Duration,
    stream: Option<TcpStream>,
    transaction: u16,
}

impl Tcp {
    /// Connects directly (tests, tools outside the runtime).
    pub fn new(addr: &str, timeout: Duration) -> Self {
        let addr = addr.to_string();
        Self::with_connector(
            Box::new(move || {
                let sa = std::net::ToSocketAddrs::to_socket_addrs(addr.as_str())?
                    .next()
                    .ok_or(std::io::ErrorKind::NotFound)?;
                TcpStream::connect_timeout(&sa, timeout)
            }),
            timeout,
        )
    }

    /// Uses `connect` for every (re)connection, e.g. the runtime's
    /// `Client::connect`, so the plugin needs no network access itself.
    pub fn with_connector(connect: Connector, timeout: Duration) -> Self {
        Self {
            connect,
            timeout,
            stream: None,
            transaction: 0,
        }
    }

    fn exchange(&mut self, unit: u8, function: u8, a: u16, count: u16) -> Result<Vec<u16>, Error> {
        if self.stream.is_none() {
            let s = (self.connect)().map_err(|e| Error::Io(format!("connect: {e}")))?;
            s.set_nodelay(true)?;
            self.stream = Some(s);
        }
        let s = self.stream.as_mut().expect("connected above");
        self.transaction = self.transaction.wrapping_add(1);
        let tid = self.transaction;
        s.write_all(&frame::tcp_frame(
            tid,
            unit,
            &frame::read_request(function, a, count),
        ))?;
        let deadline = Instant::now() + self.timeout;
        loop {
            let mut mbap = [0u8; 7];
            read_full(s, &mut mbap, deadline)?;
            let len = u16::from_be_bytes([mbap[4], mbap[5]]) as usize;
            if !(2..=254).contains(&len) || mbap[2..4] != [0, 0] {
                return Err(Error::BadFrame("bad MBAP header"));
            }
            let mut pdu = vec![0u8; len - 1];
            read_full(s, &mut pdu, deadline)?;
            // A late answer to an earlier (timed-out) request: skip it.
            if u16::from_be_bytes([mbap[0], mbap[1]]) != tid {
                continue;
            }
            if mbap[6] != unit {
                return Err(Error::BadFrame("wrong unit"));
            }
            return frame::parse_read_response(function, count, &pdu);
        }
    }
}

impl Transport for Tcp {
    fn read(&mut self, unit: u8, function: u8, addr: u16, count: u16) -> Result<Vec<u16>, Error> {
        let r = self.exchange(unit, function, addr, count);
        if matches!(r, Err(Error::Io(_)) | Err(Error::BadFrame(_))) {
            self.stream = None;
        }
        r
    }
}
