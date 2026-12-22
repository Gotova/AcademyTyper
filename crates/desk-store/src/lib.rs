//! What the Sovereign Gate keeps on its flash, so it still knows it after a restart or without a
//! PC: its id, the time zone, the idle screens' settings, the Wi-Fi networks, the pairing secret
//! and every profile's progress (SOVEREIGN_GATE.md 8.1, 8.6).
//!
//! The storage area (the `storage` partition) is split into fixed places:
//!
//! - the **config** (everything but progress) in two 16 KB slots at the start;
//! - one **home** per profile after it, each two slots of 192 KB (about ten years of heavy writing).
//!
//! Each place has two slots and a save goes to the slot that does *not* hold the newest copy:
//! payload first, header last. A save cut off by pulling the cable leaves the older copy readable,
//! so nothing is ever half-written. Only the sectors a copy needs are erased.
//!
//! The board saves progress at most every few minutes (see the firmware): flash wears out after
//! about 100,000 erases per sector, and every PC keeps a full copy anyway.
//!
//! The format is postcard, which is not self-describing: a change to [`Config`] needs a new
//! [`MAGIC`] and a way to read the old one ([`ConfigV1`] for "SGr1"), or the board forgets its config.

#![no_std]

extern crate alloc;

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use desk_link::crc::crc32;
use desk_link::{BoardSettings, Idle, Zone};
use progress::Progress;
use serde::{Deserialize, Serialize};

/// The flash erases in sectors of this size.
pub const SECTOR: u32 = 4096;
/// Marks a slot written in this format ("SGr2", since the idle screen joined the config).
pub const MAGIC: u32 = u32::from_le_bytes(*b"SGr2");
/// The first format (2026-12-10): read, never written.
const MAGIC_V1: u32 = u32::from_le_bytes(*b"SGr1");
/// Networks the board remembers (home, a friend's place, ...); the oldest goes first.
pub const MAX_NETWORKS: usize = 8;

const HEADER: u32 = 16;
const CONFIG_SLOT: u32 = 16 * 1024;
const HOME_SLOT: u32 = 192 * 1024;
const HOMES_START: u32 = 2 * CONFIG_SLOT;

/// The storage area of the board's flash. Offsets count from the start of the area.
pub trait Flash {
    type Error: core::fmt::Debug;
    /// Reads `buf.len()` bytes; `offset` is a multiple of 4.
    fn read(&mut self, offset: u32, buf: &mut [u8]) -> Result<(), Self::Error>;
    /// Writes into erased flash; `offset` is a multiple of 4 (the length need not be).
    fn write(&mut self, offset: u32, data: &[u8]) -> Result<(), Self::Error>;
    /// Erases whole sectors: `offset` and `len` are multiples of [`SECTOR`].
    fn erase(&mut self, offset: u32, len: u32) -> Result<(), Self::Error>;
}

/// Everything but progress.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Config {
    /// Random at the first start, new after a reset (see `BoardInfo::board_id`).
    pub board_id: u64,
    pub zone: Option<Zone>,
    pub settings: Option<BoardSettings>,
    /// Newest first.
    pub networks: Vec<Network>,
    /// The Wi-Fi link's pairing secret.
    pub secret: Option<[u8; 32]>,
    /// Which profile lives in home `i` (`None`: free).
    pub homes: Vec<Option<String>>,
    /// The screen shown when nobody types.
    pub idle: Idle,
}

/// The config as the first format ("SGr1") stored it.
#[derive(Deserialize)]
struct ConfigV1 {
    board_id: u64,
    zone: Option<Zone>,
    settings: Option<BoardSettings>,
    networks: Vec<Network>,
    secret: Option<[u8; 32]>,
    homes: Vec<Option<String>>,
}

impl From<ConfigV1> for Config {
    fn from(c: ConfigV1) -> Config {
        Config { board_id: c.board_id, zone: c.zone, settings: c.settings, networks: c.networks, secret: c.secret, homes: c.homes, idle: Idle::default() }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Network {
    pub ssid: String,
    pub password: String,
}

impl Config {
    /// A fresh config for a new or reset board.
    pub fn new(board_id: u64) -> Self {
        Self { board_id, ..Self::default() }
    }

    /// Remembers a network (a known name gets the new password), as the newest one.
    pub fn add_network(&mut self, ssid: String, password: String) {
        self.networks.retain(|n| n.ssid != ssid);
        self.networks.insert(0, Network { ssid, password });
        self.networks.truncate(MAX_NETWORKS);
    }

    /// The home that holds `profile`.
    pub fn home_of(&self, profile: &str) -> Option<usize> {
        self.homes.iter().position(|h| h.as_deref() == Some(profile))
    }

    /// The home for `profile`: its own, else a free one out of `count` (None: all taken).
    pub fn claim_home(&mut self, profile: &str, count: usize) -> Option<usize> {
        if let Some(i) = self.home_of(profile) {
            return Some(i);
        }
        self.homes.resize(self.homes.len().max(count), None);
        let i = self.homes.iter().take(count).position(Option::is_none)?;
        self.homes[i] = Some(profile.into());
        Some(i)
    }

    /// Gives up `profile`'s home; returns which one it was (None: it had none).
    pub fn free_home(&mut self, profile: &str) -> Option<usize> {
        let i = self.home_of(profile)?;
        self.homes[i] = None;
        Some(i)
    }
}

#[derive(Debug, PartialEq)]
pub enum Error<E> {
    Flash(E),
    /// The copy is bigger than its slot.
    TooBig,
    /// No such home (all are taken, or the area is too small).
    NoHome,
}

impl<E> From<E> for Error<E> {
    fn from(e: E) -> Self {
        Error::Flash(e)
    }
}

/// The storage area and what was read from it.
pub struct Store<F: Flash> {
    flash: F,
    size: u32,
}

impl<F: Flash> Store<F> {
    /// `size`: the area's length in bytes (a multiple of [`SECTOR`]).
    pub fn new(flash: F, size: u32) -> Self {
        Self { flash, size }
    }

    /// The flash underneath (the firmware also writes program updates through it).
    pub fn flash_mut(&mut self) -> &mut F {
        &mut self.flash
    }

    /// How many profiles fit.
    pub fn homes(&self) -> usize {
        (self.size.saturating_sub(HOMES_START) / (2 * HOME_SLOT)) as usize
    }

    pub fn load_config(&mut self) -> Result<Option<Config>, Error<F::Error>> {
        Ok(self.newest(0, CONFIG_SLOT)?.and_then(|(_, _, magic, bytes)| match magic {
            MAGIC_V1 => postcard::from_bytes::<ConfigV1>(&bytes).ok().map(Config::from),
            _ => postcard::from_bytes(&bytes).ok(),
        }))
    }

    pub fn save_config(&mut self, config: &Config) -> Result<(), Error<F::Error>> {
        let bytes = postcard::to_allocvec(config).map_err(|_| Error::TooBig)?;
        self.write(0, CONFIG_SLOT, &bytes)
    }

    /// The progress in home `home`, with the profile's name.
    pub fn load_progress(&mut self, home: usize) -> Result<Option<(String, Progress)>, Error<F::Error>> {
        let base = self.home_base(home)?;
        Ok(self.read(base, HOME_SLOT)?.and_then(|bytes| postcard::from_bytes(&bytes).ok()))
    }

    pub fn save_progress(&mut self, home: usize, profile: &str, progress: &Progress) -> Result<(), Error<F::Error>> {
        let base = self.home_base(home)?;
        let bytes = postcard::to_allocvec(&(profile, progress)).map_err(|_| Error::TooBig)?;
        self.write(base, HOME_SLOT, &bytes)
    }

    /// Forgets everything (settings → "Reset the Sovereign Gate"). Only the slot headers are
    /// erased; that is enough to make every copy unreadable and is quick.
    pub fn erase_all(&mut self) -> Result<(), Error<F::Error>> {
        for base in [0].into_iter().chain((0..self.homes()).map(|h| HOMES_START + h as u32 * 2 * HOME_SLOT)) {
            let slot = if base == 0 { CONFIG_SLOT } else { HOME_SLOT };
            self.flash.erase(base, SECTOR)?;
            self.flash.erase(base + slot, SECTOR)?;
        }
        Ok(())
    }

    /// Forgets the progress in home `home` (a deleted profile), like [`Store::erase_all`] does:
    /// only the slot headers are erased.
    pub fn erase_home(&mut self, home: usize) -> Result<(), Error<F::Error>> {
        let base = self.home_base(home)?;
        self.flash.erase(base, SECTOR)?;
        self.flash.erase(base + HOME_SLOT, SECTOR)?;
        Ok(())
    }

    fn home_base(&self, home: usize) -> Result<u32, Error<F::Error>> {
        if home >= self.homes() {
            return Err(Error::NoHome);
        }
        Ok(HOMES_START + home as u32 * 2 * HOME_SLOT)
    }

    /// The newer readable copy of the two slots at `base` (and its number).
    fn read(&mut self, base: u32, slot: u32) -> Result<Option<Vec<u8>>, Error<F::Error>> {
        Ok(self.newest(base, slot)?.map(|(_, _, _, bytes)| bytes))
    }

    /// The newer readable copy of the two slots at `base`.
    fn newest(&mut self, base: u32, slot: u32) -> Result<Option<Found>, Error<F::Error>> {
        let mut best: Option<Found> = None;
        for i in 0..2 {
            let at = base + i * slot;
            let mut header = [0u8; HEADER as usize];
            self.flash.read(at, &mut header)?;
            let word = |n: usize| u32::from_le_bytes(header[n * 4..n * 4 + 4].try_into().unwrap());
            let (magic, seq, len, crc) = (word(0), word(1), word(2), word(3));
            if !(magic == MAGIC || magic == MAGIC_V1) || len > slot - HEADER {
                continue;
            }
            if best.as_ref().is_some_and(|(_, s, _, _)| !newer(seq, *s)) {
                continue;
            }
            let mut bytes = vec![0u8; len as usize];
            self.flash.read(at + HEADER, &mut bytes)?;
            if crc32(&bytes) == crc {
                best = Some((i, seq, magic, bytes));
            }
        }
        Ok(best)
    }

    /// Saves into the slot that doesn't hold the newest copy: payload first, header last.
    fn write(&mut self, base: u32, slot: u32, bytes: &[u8]) -> Result<(), Error<F::Error>> {
        if bytes.len() as u32 > slot - HEADER {
            return Err(Error::TooBig);
        }
        let (i, seq) = match self.newest(base, slot)? {
            Some((i, seq, _, _)) => (1 - i, seq.wrapping_add(1)),
            None => (0, 1),
        };
        let at = base + i * slot;
        let used = (HEADER + bytes.len() as u32).div_ceil(SECTOR) * SECTOR;
        self.flash.erase(at, used)?;
        self.flash.write(at + HEADER, bytes)?;
        let mut header = [0u8; HEADER as usize];
        for (n, w) in [MAGIC, seq, bytes.len() as u32, crc32(bytes)].into_iter().enumerate() {
            header[n * 4..n * 4 + 4].copy_from_slice(&w.to_le_bytes());
        }
        self.flash.write(at, &header)?;
        Ok(())
    }
}

/// A readable copy: (slot index, sequence number, format, payload).
type Found = (u32, u32, u32, Vec<u8>);

/// Whether sequence number `a` comes after `b` (they wrap around).
fn newer(a: u32, b: u32) -> bool {
    a.wrapping_sub(b) as i32 > 0
}

#[cfg(test)]
mod tests;
