//! The Sovereign Gate over Wi-Fi: finding it on the network and the encrypted link to it
//! (`desk_link::sealed`, `desk_link::discovery`). The packets are the same as over USB, so
//! [`super::link::Link`] runs on top of [`Sealed`] like on a serial port.

use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::time::{Duration, Instant};

use desk_link::discovery;
use desk_link::sealed::{NONCE_LEN, Session, Side};

/// How long the app listens for answers to its search.
const SEARCH_WAIT: Duration = Duration::from_millis(800);

/// The boards among `known` that answer on the network: (board id, address).
pub fn find(known: &[u64]) -> Vec<(u64, IpAddr)> {
    let Ok(socket) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) else { return Vec::new() };
    if socket.set_broadcast(true).is_err() || socket.set_read_timeout(Some(Duration::from_millis(100))).is_err() {
        return Vec::new();
    }
    if socket.send_to(discovery::ASK, (Ipv4Addr::BROADCAST, discovery::PORT)).is_err() {
        return Vec::new();
    }
    let mut found = Vec::new();
    let until = Instant::now() + SEARCH_WAIT;
    let mut buf = [0u8; 64];
    while Instant::now() < until {
        if let Ok((n, from)) = socket.recv_from(&mut buf)
            && let Some(id) = discovery::read_answer(&buf[..n])
            && known.contains(&id)
            && !found.iter().any(|(f, _)| *f == id)
        {
            found.push((id, from.ip()));
        }
    }
    found
}

/// An encrypted link to a board: reads return what arrived within 50 ms (possibly nothing),
/// like the serial port.
pub struct Sealed {
    stream: TcpStream,
    session: Session,
    plain: VecDeque<u8>,
}

/// Connects and does the handshake (the board checks the secret on the first record).
pub fn connect(address: IpAddr, secret: &[u8; 32]) -> io::Result<Sealed> {
    let mut stream = TcpStream::connect_timeout(&SocketAddr::new(address, discovery::LINK_PORT), Duration::from_secs(3))?;
    stream.set_nodelay(true)?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    let mut app_nonce = [0u8; NONCE_LEN];
    getrandom::fill(&mut app_nonce).map_err(|e| io::Error::other(e.to_string()))?;
    stream.write_all(&app_nonce)?;
    let mut board_nonce = [0u8; NONCE_LEN];
    stream.read_exact(&mut board_nonce)?;
    stream.set_read_timeout(Some(Duration::from_millis(50)))?;
    Ok(Sealed { stream, session: Session::new(secret, &app_nonce, &board_nonce, Side::App), plain: VecDeque::new() })
}

impl Read for Sealed {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.plain.is_empty() {
            let mut raw = [0u8; 8192];
            let n = match self.stream.read(&mut raw) {
                Ok(0) => return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the display closed the link")),
                Ok(n) => n,
                Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => return Ok(0),
                Err(e) => return Err(e),
            };
            let plain = &mut self.plain;
            self.session
                .open(&raw[..n], |data| plain.extend(data))
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("the display's record didn't open: {e:?}")))?;
        }
        let n = buf.len().min(self.plain.len());
        for (b, p) in buf.iter_mut().zip(self.plain.drain(..n)) {
            *b = p;
        }
        Ok(n)
    }
}

impl Write for Sealed {
    /// Each write becomes one record (the link writes one packet at a time).
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let record = self.session.seal(buf).map_err(|e| io::Error::other(format!("{e:?}")))?;
        self.stream.write_all(&record)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

/// A new secret for pairing a board.
pub fn new_secret() -> io::Result<[u8; 32]> {
    let mut s = [0u8; 32];
    getrandom::fill(&mut s).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(s)
}
