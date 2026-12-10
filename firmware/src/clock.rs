//! The board's clock chip (PCF85063A, I2C 0x51) and room climate sensor (SHTC3, I2C 0x70), both on
//! the I2C bus at SDA 13 / SCL 14 (SOVEREIGN_GATE.md 1.1).
//!
//! The clock chip keeps UTC; the time zone is applied when something is shown. It runs on while
//! the board is off as long as its backup supply lasts.

use desk_render::date::{Date, DateTime, local_from_unix, unix_from_local};
use esp_hal::Blocking;
use esp_hal::delay::Delay;
use esp_hal::i2c::master::I2c;

const RTC: u8 = 0x51;
const SENSOR: u8 = 0x70;
/// First time register (seconds); minutes, hours, day, weekday, month and year follow.
const SECONDS: u8 = 0x04;
/// Set in the seconds register when the clock stopped: the time can't be trusted.
const STOPPED: u8 = 0x80;

fn bcd(v: u8) -> u8 {
    ((v / 10) << 4) | (v % 10)
}

fn from_bcd(v: u8) -> u8 {
    (v >> 4) * 10 + (v & 0x0F)
}

/// Sets the clock chip to `unix` (seconds, UTC).
pub fn set(i2c: &mut I2c<'_, Blocking>, unix: i64) -> Result<(), esp_hal::i2c::master::Error> {
    let t = local_from_unix(unix, 0);
    let regs = [
        SECONDS,
        bcd(unix.rem_euclid(60) as u8), // clears STOPPED as well
        bcd(t.minute),
        bcd(t.hour),
        bcd(t.date.day),
        t.date.weekday(),
        bcd(t.date.month),
        bcd((t.date.year - 2000).clamp(0, 99) as u8),
    ];
    i2c.write(RTC, &regs)
}

/// The time in the clock chip (seconds, UTC), or None if it stopped since it was last set.
pub fn read(i2c: &mut I2c<'_, Blocking>) -> Result<Option<i64>, esp_hal::i2c::master::Error> {
    let mut r = [0u8; 7];
    i2c.write_read(RTC, &[SECONDS], &mut r)?;
    if r[0] & STOPPED != 0 {
        return Ok(None);
    }
    let date = Date::new(2000 + from_bcd(r[6]) as i32, from_bcd(r[5] & 0x1F), from_bcd(r[3] & 0x3F));
    let dt = DateTime { date, hour: from_bcd(r[2] & 0x3F), minute: from_bcd(r[1] & 0x7F) };
    Ok(Some(unix_from_local(dt) + from_bcd(r[0] & 0x7F) as i64))
}

/// Room climate: (hundredths of a °C, tenths of a percent humidity).
pub fn climate(i2c: &mut I2c<'_, Blocking>) -> Result<(i16, u16), esp_hal::i2c::master::Error> {
    let delay = Delay::new();
    i2c.write(SENSOR, &[0x35, 0x17])?; // wake up
    delay.delay_micros(300);
    i2c.write(SENSOR, &[0x78, 0x66])?; // measure, temperature first, normal mode
    delay.delay_millis(15);
    let mut r = [0u8; 6];
    let read = i2c.read(SENSOR, &mut r);
    let _ = i2c.write(SENSOR, &[0xB0, 0x98]); // sleep again
    read?;
    if crc8(&r[0..2]) != r[2] || crc8(&r[3..5]) != r[5] {
        return Err(esp_hal::i2c::master::Error::Timeout);
    }
    let t = u16::from_be_bytes([r[0], r[1]]) as i32;
    let h = u16::from_be_bytes([r[3], r[4]]) as u32;
    let centi = -4500 + 17500 * t / 65536;
    let permille = 1000 * h / 65536;
    Ok((centi as i16, permille as u16))
}

/// The sensor's checksum (polynomial 0x31, start 0xFF).
fn crc8(data: &[u8]) -> u8 {
    let mut crc = 0xFFu8;
    for &b in data {
        crc ^= b;
        for _ in 0..8 {
            crc = if crc & 0x80 != 0 { (crc << 1) ^ 0x31 } else { crc << 1 };
        }
    }
    crc
}
