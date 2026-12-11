//! The `storage` partition of the board's flash, for `desk_store`.
//!
//! esp-hal's flash driver reads and writes whole words from internal RAM (not PSRAM, where big
//! buffers often live), so everything goes through one small buffer in internal RAM.

use esp_hal::flash::{Config, Flash};
use esp_hal::peripherals::FLASH;

/// Where the partition table is (fixed by the bootloader).
const TABLE: u32 = 0x8000;
const CHUNK: usize = 1024; // words

pub struct Storage<'d> {
    flash: Flash<'d, esp_hal::Blocking>,
    base: u32,
    buf: &'static mut [u32; CHUNK],
}

#[derive(Debug)]
pub struct FlashError;

impl<'d> Storage<'d> {
    /// The whole flash (for program updates into the second slot).
    pub fn raw(&mut self) -> &mut Flash<'d, esp_hal::Blocking> {
        &mut self.flash
    }

    /// Finds the `storage` partition. Returns it with its size.
    pub fn open(flash: FLASH<'d>) -> Option<(Self, u32)> {
        let mut flash = Flash::new(flash, Config::default()).ok()?;
        // A static lives in internal RAM; a heap allocation might land in PSRAM.
        static BUF: static_cell::StaticCell<[u32; CHUNK]> = static_cell::StaticCell::new();
        let buf = BUF.init([0; CHUNK]);
        let (base, size) = find_storage(&mut flash, buf)?;
        Some((Self { flash, base, buf }, size))
    }
}

/// Looks through the partition table (32-byte entries starting 0xAA50) for "storage".
fn find_storage(flash: &mut Flash<'_, esp_hal::Blocking>, buf: &mut [u32; CHUNK]) -> Option<(u32, u32)> {
    let words = &mut buf[..3072 / 4];
    flash.read(TABLE, words).ok()?;
    for entry in words.chunks(8) {
        let bytes: [u8; 32] = core::array::from_fn(|i| entry[i / 4].to_le_bytes()[i % 4]);
        if bytes[0..2] != [0xAA, 0x50] {
            break;
        }
        let label = &bytes[12..28];
        let name = label.split(|&b| b == 0).next().unwrap_or(&[]);
        if name == b"storage" {
            let offset = u32::from_le_bytes(bytes[4..8].try_into().ok()?);
            let size = u32::from_le_bytes(bytes[8..12].try_into().ok()?);
            return Some((offset, size));
        }
    }
    None
}

impl desk_store::Flash for Storage<'_> {
    type Error = FlashError;

    fn read(&mut self, offset: u32, out: &mut [u8]) -> Result<(), FlashError> {
        for (n, part) in out.chunks_mut(CHUNK * 4).enumerate() {
            let words = &mut self.buf[..part.len().div_ceil(4)];
            self.flash.read(self.base + offset + (n * CHUNK * 4) as u32, words).map_err(|_| FlashError)?;
            for (i, b) in part.iter_mut().enumerate() {
                *b = words[i / 4].to_le_bytes()[i % 4];
            }
        }
        Ok(())
    }

    fn write(&mut self, offset: u32, data: &[u8]) -> Result<(), FlashError> {
        for (n, part) in data.chunks(CHUNK * 4).enumerate() {
            let words = &mut self.buf[..part.len().div_ceil(4)];
            // Bytes past the end stay 0xFF, which leaves the flash as it is.
            for (i, w) in words.iter_mut().enumerate() {
                let b = |k: usize| part.get(i * 4 + k).copied().unwrap_or(0xFF);
                *w = u32::from_le_bytes([b(0), b(1), b(2), b(3)]);
            }
            let at = self.base + offset + (n * CHUNK * 4) as u32;
            // SAFETY: the storage partition holds no code or read-only data.
            unsafe { self.flash.write(at, words) }.map_err(|_| FlashError)?;
        }
        Ok(())
    }

    fn erase(&mut self, offset: u32, len: u32) -> Result<(), FlashError> {
        let from = self.base + offset;
        // SAFETY: as for write.
        unsafe { self.flash.erase(from, from + len) }.map_err(|_| FlashError)
    }
}
