//! The Wi-Fi link: the same packets as over USB, inside encrypted records (SOVEREIGN_GATE.md 2, 6).
//!
//! Over USB the cable is the proof that the PC may talk to the board. Over Wi-Fi anyone on the
//! network could, so both sides hold a shared secret (given to the PC over USB, `ToBoard::Pair` /
//! `ToBoard::GetSecret`) and every byte travels in a record only a holder of the secret can make
//! or read. The settings carry private calendar links, so records are encrypted, not only signed.
//!
//! **Handshake** (TCP, right after connecting): the app sends 16 random bytes, the board answers
//! with 16 of its own. Each side derives two keys from the secret and both numbers:
//!
//! ```text
//! key(direction) = HMAC-SHA256(secret, "sovereign-gate link 1" | app nonce | board nonce | direction)[..16]
//! ```
//!
//! so every connection has its own keys and records from another connection don't fit.
//!
//! **Records:** `length:u16 BE | AES-128-GCM(key, nonce = 4 zero bytes | counter:u64 BE, data)`;
//! the counter counts the sender's records from 0, so a record replayed, dropped or reordered fails.
//! A record that fails to open ends the connection.

use aes_gcm::aead::AeadInPlace;
use aes_gcm::{Aes128Gcm, KeyInit, Nonce};
use alloc::vec::Vec;
use hmac::{Hmac, Mac};
use sha2::Sha256;

/// Random bytes each side sends at the start.
pub const NONCE_LEN: usize = 16;
/// The biggest record (its data is a packet or part of one).
pub const MAX_RECORD: usize = 32 * 1024;
const TAG_LEN: usize = 16;
const LABEL: &[u8] = b"sovereign-gate link 1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    App,
    Board,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// The record was not made with this connection's key (wrong secret, changed or replayed).
    Forged,
    TooBig,
}

/// One connection's keys and record counters.
pub struct Session {
    send: Aes128Gcm,
    recv: Aes128Gcm,
    sent: u64,
    received: u64,
    /// Bytes of a record not yet complete.
    pending: Vec<u8>,
}

impl Session {
    /// The keys for `side`, from the secret and both sides' random numbers.
    pub fn new(secret: &[u8; 32], app_nonce: &[u8; NONCE_LEN], board_nonce: &[u8; NONCE_LEN], side: Side) -> Session {
        let key = |direction: &[u8]| {
            let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(secret).expect("any key length works");
            mac.update(LABEL);
            mac.update(app_nonce);
            mac.update(board_nonce);
            mac.update(direction);
            let out = mac.finalize().into_bytes();
            Aes128Gcm::new_from_slice(&out[..16]).expect("16-byte key")
        };
        let (to_board, to_app) = (key(b"app to board"), key(b"board to app"));
        let (send, recv) = match side {
            Side::App => (to_board, to_app),
            Side::Board => (to_app, to_board),
        };
        Session { send, recv, sent: 0, received: 0, pending: Vec::new() }
    }

    /// `data` as one record, ready to send.
    pub fn seal(&mut self, data: &[u8]) -> Result<Vec<u8>, Error> {
        if data.len() + TAG_LEN > MAX_RECORD {
            return Err(Error::TooBig);
        }
        let mut out = Vec::with_capacity(2 + data.len() + TAG_LEN);
        out.extend_from_slice(&((data.len() + TAG_LEN) as u16).to_be_bytes());
        out.extend_from_slice(data);
        let mut body = out.split_off(2);
        self.send.encrypt_in_place(&nonce(self.sent), &[], &mut body).map_err(|_| Error::TooBig)?;
        self.sent += 1;
        out.extend_from_slice(&body);
        Ok(out)
    }

    /// Takes bytes as they arrive and hands out the data of each complete record.
    pub fn open(&mut self, bytes: &[u8], mut on_data: impl FnMut(&[u8])) -> Result<(), Error> {
        self.pending.extend_from_slice(bytes);
        loop {
            if self.pending.len() < 2 {
                return Ok(());
            }
            let len = u16::from_be_bytes([self.pending[0], self.pending[1]]) as usize;
            if !(TAG_LEN..=MAX_RECORD).contains(&len) {
                return Err(Error::Forged);
            }
            if self.pending.len() < 2 + len {
                return Ok(());
            }
            let mut body: Vec<u8> = self.pending[2..2 + len].to_vec();
            self.pending.drain(..2 + len);
            self.recv.decrypt_in_place(&nonce(self.received), &[], &mut body).map_err(|_| Error::Forged)?;
            self.received += 1;
            on_data(&body);
        }
    }
}

fn nonce(counter: u64) -> Nonce<aes_gcm::aead::consts::U12> {
    let mut n = [0u8; 12];
    n[4..].copy_from_slice(&counter.to_be_bytes());
    Nonce::from(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    const SECRET: [u8; 32] = [7; 32];
    const A: [u8; NONCE_LEN] = [1; NONCE_LEN];
    const B: [u8; NONCE_LEN] = [2; NONCE_LEN];

    fn pair() -> (Session, Session) {
        (Session::new(&SECRET, &A, &B, Side::App), Session::new(&SECRET, &A, &B, Side::Board))
    }

    fn open_all(s: &mut Session, bytes: &[u8]) -> Result<Vec<Vec<u8>>, Error> {
        let mut out = Vec::new();
        s.open(bytes, |d| out.push(d.to_vec()))?;
        Ok(out)
    }

    #[test]
    fn records_go_both_ways() {
        let (mut app, mut board) = pair();
        let r = app.seal(b"hello board").unwrap();
        assert!(!r.windows(5).any(|w| w == b"hello"), "the data is encrypted");
        assert_eq!(open_all(&mut board, &r).unwrap(), vec![b"hello board".to_vec()]);
        let r = board.seal(b"hello app").unwrap();
        assert_eq!(open_all(&mut app, &r).unwrap(), vec![b"hello app".to_vec()]);
    }

    #[test]
    fn records_arrive_in_pieces_and_together() {
        let (mut app, mut board) = pair();
        let mut stream = app.seal(b"one").unwrap();
        stream.extend(app.seal(&[9u8; 15_000]).unwrap());
        let mut got = Vec::new();
        for piece in stream.chunks(1000) {
            board.open(piece, |d| got.push(d.len())).unwrap();
        }
        assert_eq!(got, vec![3, 15_000]);
    }

    #[test]
    fn a_wrong_secret_fails() {
        let mut app = Session::new(&SECRET, &A, &B, Side::App);
        let mut board = Session::new(&[8; 32], &A, &B, Side::Board);
        let r = app.seal(b"x").unwrap();
        assert_eq!(open_all(&mut board, &r), Err(Error::Forged));
    }

    #[test]
    fn another_connection_does_not_fit() {
        let mut app = Session::new(&SECRET, &A, &B, Side::App);
        let mut board = Session::new(&SECRET, &A, &[3; NONCE_LEN], Side::Board);
        let r = app.seal(b"x").unwrap();
        assert_eq!(open_all(&mut board, &r), Err(Error::Forged));
    }

    #[test]
    fn replayed_or_changed_records_fail() {
        let (mut app, mut board) = pair();
        let r = app.seal(b"pay attention").unwrap();
        open_all(&mut board, &r).unwrap();
        assert_eq!(open_all(&mut board, &r), Err(Error::Forged), "the same record twice");
        let (mut app, mut board) = pair();
        let mut r = app.seal(b"pay attention").unwrap();
        r[5] ^= 1;
        assert_eq!(open_all(&mut board, &r), Err(Error::Forged), "one bit changed");
    }

    #[test]
    fn a_record_can_not_answer_itself() {
        // A record from the app sent back to the app (reflected) must not open.
        let (mut app, _) = pair();
        let r = app.seal(b"x").unwrap();
        assert_eq!(open_all(&mut app, &r), Err(Error::Forged));
    }

    #[test]
    fn too_big_is_refused() {
        let (mut app, _) = pair();
        assert_eq!(app.seal(&vec![0u8; MAX_RECORD]), Err(Error::TooBig));
    }
}
