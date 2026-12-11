//! The battery voltage at GPIO 4 (ADC1, behind a 1:3 divider, SOVEREIGN_GATE.md 1.1).
//!
//! The charger has no status pin and without a battery the pin reads a steady ~3.74 V, so a
//! missing battery can't be told apart from a half-full one: the level is always shown (the
//! user's choice, 2026-12-11). Whether it charges is told by [`charging`].

use esp_hal::Blocking;
use esp_hal::analog::adc::{Adc, AdcCalCurve, AdcConfig, AdcPin, Attenuation};
use esp_hal::peripherals::{ADC1, GPIO4};

type Cal = AdcCalCurve<ADC1<'static>>;

pub struct Battery {
    adc: Adc<'static, ADC1<'static>, Blocking>,
    pin: AdcPin<GPIO4<'static>, ADC1<'static>, Cal>,
}

impl Battery {
    pub fn new(adc: ADC1<'static>, pin: GPIO4<'static>) -> Option<Battery> {
        let mut config = AdcConfig::new();
        let pin = config.enable_pin_with_cal::<_, Cal>(pin, Attenuation::_11dB).ok()?;
        let adc = Adc::new(adc, config).ok()?;
        Some(Battery { adc, pin })
    }

    /// The battery's voltage in mV (the average of 16 readings).
    pub fn millivolts(&mut self) -> Option<u32> {
        let mut sum = 0u32;
        for _ in 0..16 {
            let reading = loop {
                match self.adc.read_oneshot(&mut self.pin) {
                    Ok(mv) => break mv,
                    Err(nb::Error::WouldBlock) => {}
                    Err(nb::Error::Other(_)) => return None,
                }
            };
            sum += reading as u32;
        }
        // Calibrated readings are mV at the pin; the divider takes a third of the battery's.
        Some(sum / 16 * 3)
    }
}

/// The level to show.
pub fn level(millivolts: u32) -> u8 {
    desk_render::battery::percent(millivolts)
}

/// Whether a PC is on the USB port: its frame counter moves every millisecond while one is.
pub fn usb_host() -> bool {
    // USB_SERIAL_JTAG FRAM_NUM (0x6003_8024): the number of the last start-of-frame from the host.
    const FRAM_NUM: *const u32 = 0x6003_8024 as *const u32;
    let first = unsafe { FRAM_NUM.read_volatile() } & 0x7FF;
    esp_hal::delay::Delay::new().delay_millis(3);
    let second = unsafe { FRAM_NUM.read_volatile() } & 0x7FF;
    first != second
}

/// The voltage over the last minutes, to see a charger without a PC (USB power without data):
/// while one charges the battery, its voltage rises.
#[derive(Default)]
pub struct Trend {
    readings: alloc::collections::VecDeque<u32>,
}

/// Readings kept (one every 30 s: 5 minutes).
const TREND_LEN: usize = 10;
/// A rise this big over the window counts as charging.
const RISE_MV: u32 = 25;

impl Trend {
    pub fn push(&mut self, millivolts: u32) {
        if self.readings.len() == TREND_LEN {
            self.readings.pop_front();
        }
        self.readings.push_back(millivolts);
    }

    /// The newest reading is clearly above the lowest one in the window.
    pub fn rising(&self) -> bool {
        match (self.readings.back(), self.readings.iter().min()) {
            (Some(&last), Some(&low)) => last >= low + RISE_MV,
            _ => false,
        }
    }
}

/// Charging: on a PC's USB port, or the voltage rises (a charger without data).
pub fn charging(trend: &Trend) -> bool {
    usb_host() || trend.rising()
}
