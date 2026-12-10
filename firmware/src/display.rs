//! The ST7305 reflective LCD (400 x 300, black and white) over SPI.
//!
//! Pins, timings and the start-up commands are Waveshare's (demo `display_bsp.cpp`, `RLCD_Init`
//! and `RLCD_Display`; see SOVEREIGN_GATE.md 1.1). The pixel order the panel wants is worked out
//! in `desk_render::panel`, which is tested on the PC.

use desk_render::panel::{PANEL_BYTES, to_panel};
use esp_hal::delay::Delay;
use esp_hal::gpio::Output;
use esp_hal::spi::master::Spi;
use esp_hal::Blocking;

/// Start-up commands: (command, data). Copied from the demo, in its order.
const INIT: &[(u8, &[u8])] = &[
    (0xD6, &[0x17, 0x02]), // NVM load control
    (0xD1, &[0x01]),       // booster on
    (0xC0, &[0x11, 0x04]), // gate voltage
    (0xC1, &[0x41, 0x41, 0x41, 0x41]),
    (0xC2, &[0x19, 0x19, 0x19, 0x19]),
    (0xC4, &[0x41, 0x41, 0x41, 0x41]),
    (0xC5, &[0x19, 0x19, 0x19, 0x19]),
    (0xD8, &[0xA6, 0xE9]),
    (0xB2, &[0x05]),
    (0xB3, &[0xE5, 0xF6, 0x05, 0x46, 0x77, 0x77, 0x77, 0x77, 0x76, 0x45]),
    (0xB4, &[0x05, 0x46, 0x77, 0x77, 0x77, 0x77, 0x76, 0x45]),
    (0x62, &[0x32, 0x03, 0x1F]),
    (0xB7, &[0x13]),
    (0xB0, &[0x64]),
];

/// After sleep-out (0x11) and a 200 ms wait.
const INIT_AFTER_WAKE: &[(u8, &[u8])] = &[
    (0xC9, &[0x00]),
    (0x36, &[0x48]), // memory access: the demo's orientation (turning is done in software)
    (0x3A, &[0x11]),
    (0xB9, &[0x20]),
    (0xB8, &[0x29]),
    (0x21, &[]),     // inversion on
    (0x2A, &[0x12, 0x2A]),
    (0x2B, &[0x00, 0xC7]),
    (0x35, &[0x00]), // tearing signal on
    (0xD0, &[0xFF]),
    (0x38, &[]),
    (0x29, &[]),     // display on
];

pub struct Display<'d> {
    spi: Spi<'d, Blocking>,
    dc: Output<'d>,
    rst: Output<'d>,
    /// The picture in the panel's order, reused for every frame.
    panel: alloc::vec::Vec<u8>,
}

impl<'d> Display<'d> {
    /// `spi` has SCK, MOSI and CS set; `dc` and `rst` start high.
    pub fn new(spi: Spi<'d, Blocking>, dc: Output<'d>, rst: Output<'d>) -> Self {
        Self { spi, dc, rst, panel: alloc::vec![0xFF; PANEL_BYTES] }
    }

    pub fn init(&mut self) {
        let delay = Delay::new();
        self.rst.set_high();
        delay.delay_millis(50);
        self.rst.set_low();
        delay.delay_millis(20);
        self.rst.set_high();
        delay.delay_millis(50);
        for (cmd, data) in INIT {
            self.command(*cmd, data);
        }
        self.command(0x11, &[]); // sleep out
        delay.delay_millis(200);
        for (cmd, data) in INIT_AFTER_WAKE {
            self.command(*cmd, data);
        }
    }

    /// Shows a packed Frame (rows, 1 = ink, 15,000 bytes).
    pub fn show(&mut self, frame: &[u8]) {
        to_panel(frame, &mut self.panel);
        self.command(0x2A, &[0x12, 0x2A]);
        self.command(0x2B, &[0x00, 0xC7]);
        self.command(0x2C, &[]);
        self.dc.set_high();
        // The demo sends it in one go (with DMA); blocking chunks do the same, a bit slower.
        for chunk in self.panel.chunks(4096) {
            let _ = self.spi.write(chunk);
        }
    }

    fn command(&mut self, cmd: u8, data: &[u8]) {
        self.dc.set_low();
        let _ = self.spi.write(&[cmd]);
        if !data.is_empty() {
            self.dc.set_high();
            let _ = self.spi.write(data);
        }
    }
}
