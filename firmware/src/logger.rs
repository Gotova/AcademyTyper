//! The firmware's log. Until the USB link runs, lines go out as plain text (readable in any serial
//! monitor). After that they must not land between the bytes of a protocol packet, so they are
//! queued and the USB task sends them as `FromBoard::Log` packets.

use alloc::format;
use alloc::string::String;
use core::sync::atomic::{AtomicBool, Ordering};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;

/// Lines waiting to go out as packets (more are dropped).
pub static LINES: Channel<CriticalSectionRawMutex, String, 16> = Channel::new();
static AS_PACKETS: AtomicBool = AtomicBool::new(false);

struct Logger;

impl log::Log for Logger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        if AS_PACKETS.load(Ordering::Relaxed) {
            let _ = LINES.try_send(format!("{} {}", record.level(), record.args()));
        } else {
            esp_println::println!("{} - {}", record.level(), record.args());
        }
    }

    fn flush(&self) {}
}

pub fn init() {
    static LOGGER: Logger = Logger;
    let _ = log::set_logger(&LOGGER);
    log::set_max_level(log::LevelFilter::Info);
}

/// From now on lines go out as packets.
pub fn switch_to_packets() {
    AS_PACKETS.store(true, Ordering::Relaxed);
}
