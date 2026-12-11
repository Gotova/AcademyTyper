//! The messages between the AcademyTyper PC app and the Sovereign Gate, and how they travel.
//!
//! **On the wire** every message is one packet:
//!
//! ```text
//! COBS( version:u8 | seq:u16 LE | postcard(message) | crc32:u32 LE ) 0x00
//! ```
//!
//! - COBS removes every zero byte from the packet, so a single 0x00 marks where it ends. A reader
//!   that starts in the middle of a packet (a board plugged in while the PC sends) drops bytes up to
//!   the next 0x00 and is in step again.
//! - `version` is [`PROTOCOL`]; packets of another version are reported, not guessed at.
//! - `seq` numbers the sender's packets; answers name the packet they answer.
//! - The message itself is encoded with postcard (compact, `no_std`).
//! - CRC-32 (the common IEEE one) over version, seq and message catches damaged packets.
//!
//! USB (the board's own USB serial port) delivers bytes in order and doesn't lose any, but a cable
//! pulled mid-packet or a board that restarts can cut one off; the CRC and the 0x00 cover that.
//! Over Wi-Fi (TCP) the same packets travel inside encrypted records ([`sealed`]).

#![no_std]

extern crate alloc;

mod cobs;
pub mod crc;
pub mod firmware;
mod messages;
pub mod sealed;
#[cfg(test)]
mod tests;

use alloc::vec::Vec;

pub use messages::*;

/// Protocol version. Raise it when a message changes in a way older builds can't read.
pub const PROTOCOL: u8 = 1;

/// Largest packet accepted (before COBS): a full frame with room to spare.
pub const MAX_PACKET: usize = 24 * 1024;

/// A packet that came in.
#[derive(Debug, Clone, PartialEq)]
pub struct Packet<M> {
    pub seq: u16,
    pub message: M,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Longer than [`MAX_PACKET`]; the bytes up to the next 0x00 were dropped.
    TooLong,
    /// Not valid COBS, too short, or the checksum doesn't match.
    Damaged,
    /// Sent with another protocol version.
    Version(u8),
    /// The checksum is right but the message can't be read (an unknown message from a newer build).
    Unreadable,
}

/// Turns a message into the bytes to send, ending with the 0x00 marker.
pub fn encode<M: serde::Serialize>(seq: u16, message: &M) -> Vec<u8> {
    let mut raw = Vec::with_capacity(64);
    raw.push(PROTOCOL);
    raw.extend_from_slice(&seq.to_le_bytes());
    raw = postcard::to_extend(message, raw).expect("messages always encode");
    let crc = crc::crc32(&raw);
    raw.extend_from_slice(&crc.to_le_bytes());
    let mut out = cobs::encode(&raw);
    out.push(0);
    out
}

/// Reads one packet (without its 0x00 marker).
pub fn decode<M: serde::de::DeserializeOwned>(encoded: &[u8]) -> Result<Packet<M>, Error> {
    let raw = cobs::decode(encoded).ok_or(Error::Damaged)?;
    if raw.len() < 1 + 2 + 4 {
        return Err(Error::Damaged);
    }
    let (body, tail) = raw.split_at(raw.len() - 4);
    if crc::crc32(body) != u32::from_le_bytes([tail[0], tail[1], tail[2], tail[3]]) {
        return Err(Error::Damaged);
    }
    if body[0] != PROTOCOL {
        return Err(Error::Version(body[0]));
    }
    let seq = u16::from_le_bytes([body[1], body[2]]);
    let message = postcard::from_bytes(&body[3..]).map_err(|_| Error::Unreadable)?;
    Ok(Packet { seq, message })
}

/// Collects incoming bytes and hands out whole packets, however the bytes arrive in pieces.
pub struct Reader {
    buf: Vec<u8>,
    /// Dropping bytes until the next 0x00 (after an overlong packet).
    skipping: bool,
}

impl Default for Reader {
    fn default() -> Self {
        Self::new()
    }
}

impl Reader {
    pub const fn new() -> Self {
        Self { buf: Vec::new(), skipping: false }
    }

    /// Feeds bytes in; calls `on_packet` for every packet they complete.
    pub fn push<M: serde::de::DeserializeOwned>(&mut self, bytes: &[u8], mut on_packet: impl FnMut(Result<Packet<M>, Error>)) {
        for &b in bytes {
            if b == 0 {
                if self.skipping {
                    self.skipping = false;
                } else if !self.buf.is_empty() {
                    on_packet(decode(&self.buf));
                }
                self.buf.clear();
            } else if !self.skipping {
                // COBS adds about one byte per 254.
                if self.buf.len() >= MAX_PACKET + MAX_PACKET / 254 + 2 {
                    self.buf.clear();
                    self.skipping = true;
                    on_packet(Err(Error::TooLong));
                } else {
                    self.buf.push(b);
                }
            }
        }
    }
}

/// Numbers outgoing packets.
#[derive(Default)]
pub struct Sender {
    next: u16,
}

impl Sender {
    pub fn encode<M: serde::Serialize>(&mut self, message: &M) -> (u16, Vec<u8>) {
        let seq = self.next;
        self.next = self.next.wrapping_add(1);
        (seq, encode(seq, message))
    }
}

/// Finding the board on the network: the app sends [`discovery::ASK`] as a UDP broadcast to
/// [`discovery::PORT`]; each board answers the sender with its id. The link itself is TCP on
/// [`discovery::LINK_PORT`], with [`sealed`] records.
pub mod discovery {
    pub const PORT: u16 = 45_170;
    pub const LINK_PORT: u16 = 45_171;
    pub const ASK: &[u8] = b"sovereign-gate?";
    const ANSWER: &[u8] = b"sovereign-gate!";

    /// The board's answer: the prefix and its id.
    pub fn answer(board_id: u64) -> [u8; 23] {
        let mut out = [0u8; 23];
        out[..15].copy_from_slice(ANSWER);
        out[15..].copy_from_slice(&board_id.to_le_bytes());
        out
    }

    /// The board id in an answer.
    pub fn read_answer(bytes: &[u8]) -> Option<u64> {
        let id = bytes.strip_prefix(ANSWER)?;
        Some(u64::from_le_bytes(id.try_into().ok()?))
    }
}
