//! Program updates from the app (SOVEREIGN_GATE.md 8.5): the new firmware goes into the second
//! program slot (`ota_0` / `ota_1` in partitions.csv) while the old one keeps running, and only a
//! complete image with the right SHA-256 is switched to.
//!
//! A new image starts on trial: it counts its starts in RTC memory (kept across resets, not across
//! power cuts) and confirms itself after running for [`CONFIRM_AFTER`]. A trial image that started
//! [`MAX_TRIES`] times without confirming is marked invalid and the old slot is started again.
//! (An image that fails before `main` can't do this; the bootloader then still starts it, and USB
//! with espflash is the way back.)

use embassy_time::Duration;
use esp_bootloader_esp_idf::ota::OtaImageState;
use esp_bootloader_esp_idf::ota_updater::OtaUpdater;
use esp_bootloader_esp_idf::partitions::PARTITION_TABLE_MAX_LEN;
use esp_hal::Blocking;
use esp_hal::flash::Flash;
use log::{info, warn};
use sha2::{Digest, Sha256};

/// A trial image confirms itself after running this long.
pub const CONFIRM_AFTER: Duration = Duration::from_secs(60);
/// Starts allowed to a trial image before the old one comes back.
const MAX_TRIES: u32 = 3;
/// Marks the trial counter as ours (RTC memory holds noise after a power cut).
const TRIES_MAGIC: u32 = 0x5347_7472;

/// [magic, starts] of the image on trial, kept across resets.
#[esp_hal::ram(unstable(rtc_fast, persistent))]
static mut TRIES: [u32; 2] = [0; 2];

/// Room to read the partition table into (in internal RAM, as the flash driver wants).
static mut TABLE: [u8; PARTITION_TABLE_MAX_LEN] = [0; PARTITION_TABLE_MAX_LEN];

fn table() -> &'static mut [u8; PARTITION_TABLE_MAX_LEN] {
    // SAFETY: only the main task updates, one call at a time; nothing keeps the reference.
    unsafe { &mut *core::ptr::addr_of_mut!(TABLE) }
}

/// At start: counts a trial start, and goes back to the old image after too many. Returns
/// whether this image still has to confirm itself.
pub fn on_start(flash: &mut Flash<'_, Blocking>) -> bool {
    let Ok(mut ota) = OtaUpdater::new(flash, table()) else { return false };
    let state = ota.current_ota_state().ok();
    if !matches!(state, Some(OtaImageState::New | OtaImageState::PendingVerify)) {
        unsafe { TRIES = [0; 2] };
        return false;
    }
    let tries = unsafe { if TRIES[0] == TRIES_MAGIC { TRIES[1] + 1 } else { 1 } };
    unsafe { TRIES = [TRIES_MAGIC, tries] };
    info!("new firmware on trial, start {tries} of {MAX_TRIES}");
    if tries > MAX_TRIES {
        warn!("the new firmware didn't settle: back to the old one");
        let _ = ota.set_current_ota_state(OtaImageState::Invalid);
        if ota.activate_next_partition().is_ok() {
            let _ = ota.set_current_ota_state(OtaImageState::Valid);
            unsafe { TRIES = [0; 2] };
            esp_hal::system::software_reset();
        }
    }
    true
}

/// The trial image has run long enough: it stays.
pub fn confirm(flash: &mut Flash<'_, Blocking>) {
    if let Ok(mut ota) = OtaUpdater::new(flash, table())
        && ota.set_current_ota_state(OtaImageState::Valid).is_ok()
    {
        unsafe { TRIES = [0; 2] };
        info!("new firmware confirmed");
    }
}

/// Erases the OTA data partition (both entries): the bootloader then starts the first slot.
fn clear_slot_choice(flash: &mut Flash<'_, Blocking>) -> Result<(), &'static str> {
    use esp_bootloader_esp_idf::partitions::{DataPartitionSubType, PartitionType, read_partition_table};
    let pt = read_partition_table(flash, table()).map_err(|_| "no partition table")?;
    let entry = pt.find_partition(PartitionType::Data(DataPartitionSubType::Ota)).ok().flatten().ok_or("no slot choice")?;
    let mut region = entry.as_flash_region(flash).map_err(|_| "no slot choice")?;
    let size = region.partition_size() as u32;
    region.erase(0, size).map_err(|_| "erase failed")
}

/// An update being received.
pub struct Update {
    size: u32,
    sha256: [u8; 32],
    hasher: Sha256,
    /// Bytes written so far (parts come in order).
    written: u32,
    /// Erased up to here (sectors are erased just before they are written, so no part waits long).
    erased: u32,
}

const SECTOR: u32 = 4096;

impl Update {
    pub fn begin(flash: &mut Flash<'_, Blocking>, size: u32, sha256: [u8; 32]) -> Result<Update, &'static str> {
        // Unreadable slot choice (what was there before this firmware, for example the factory
        // program's data): start it afresh, the running program stays the one started.
        let readable = OtaUpdater::new(flash, table()).is_ok_and(|mut ota| ota.selected_partition().is_ok());
        if !readable {
            warn!("the program slot choice is unreadable: clearing it");
            clear_slot_choice(flash)?;
        }
        let mut ota = OtaUpdater::new(flash, table()).map_err(|_| "no program slots")?;
        let (region, slot) = ota.next_partition().map_err(|_| "no free slot")?;
        if size as usize > region.partition_size() || size < 1024 {
            return Err("wrong size");
        }
        info!("update: {size} bytes into {slot:?}");
        Ok(Update { size, sha256, hasher: Sha256::new(), written: 0, erased: 0 })
    }

    /// How far it got, 0..=1.
    pub fn progress(&self) -> f32 {
        self.written as f32 / self.size as f32
    }

    pub fn part(&mut self, flash: &mut Flash<'_, Blocking>, offset: u32, bytes: &[u8]) -> Result<(), &'static str> {
        if offset != self.written || offset + bytes.len() as u32 > self.size {
            return Err("part out of order");
        }
        let mut ota = OtaUpdater::new(flash, table()).map_err(|_| "no program slots")?;
        let (mut region, _) = ota.next_partition().map_err(|_| "no free slot")?;
        let end = offset + bytes.len() as u32;
        let erase_to = end.div_ceil(SECTOR) * SECTOR;
        if erase_to > self.erased {
            region.erase(self.erased, erase_to).map_err(|_| "erase failed")?;
            self.erased = erase_to;
        }
        // Whole words: the last part is padded with 0xFF (erased flash), which the image ignores.
        let mut data = alloc::vec::Vec::from(bytes);
        while data.len() % 4 != 0 {
            data.push(0xFF);
        }
        region.write(offset, &data).map_err(|_| "write failed")?;
        self.hasher.update(bytes);
        self.written = end;
        Ok(())
    }

    /// Checks the image and makes it the one started next (on trial).
    pub fn finish(self, flash: &mut Flash<'_, Blocking>) -> Result<(), &'static str> {
        if self.written != self.size {
            return Err("image incomplete");
        }
        if self.hasher.finalize().as_slice() != self.sha256 {
            return Err("checksum wrong");
        }
        let mut ota = OtaUpdater::new(flash, table()).map_err(|_| "no program slots")?;
        ota.activate_next_partition().map_err(|_| "switching failed")?;
        ota.set_current_ota_state(OtaImageState::New).map_err(|_| "switching failed")?;
        unsafe { TRIES = [0; 2] };
        info!("update complete: restarting into the new firmware");
        Ok(())
    }
}
