//! The board's panel (Waveshare ESP32-S3-RLCD-4.2, ST7305 controller) keeps its pixels in its
//! own order. A [`crate::frame::Frame`] is rows of pixels, 1 = ink; the panel wants this
//! (from Waveshare's demo, `display_bsp.cpp`, `RLCD_SetLandscapePixel`):
//!
//! - The panel is portrait (300 wide, 400 tall) and the board shows it turned, so screen column x
//!   is panel row x and screen row y is panel column 299 - y.
//! - 200 RAM rows of 75 bytes. Byte `(x / 2) * 75 + (299 - y) / 4` holds a block of 2 x 4 pixels:
//!   bit `7 - (((299 - y) % 4) * 2 + x % 2)`.
//! - 1 = white, 0 = black (the reverse of a Frame).
//!
//! The whole 15,000 bytes go out after the window commands 2A (12 2A), 2B (00 C7) and 2C.

/// Bytes in a panel image (the same count as a packed Frame).
pub const PANEL_BYTES: usize = 15_000;

const W: usize = 400;
const H: usize = 300;
const ROW: usize = W / 8;
/// Bytes per panel RAM row.
const RAM_ROW: usize = H / 4;

fn ink(frame: &[u8], x: usize, y: usize) -> bool {
    let i = y * ROW + x / 8;
    frame[i] & (0x80 >> (x % 8)) != 0
}

/// A packed Frame (rows, 1 = ink) in the panel's order. Both slices are [`PANEL_BYTES`] long.
pub fn to_panel(frame: &[u8], panel: &mut [u8]) {
    assert!(frame.len() == PANEL_BYTES && panel.len() == PANEL_BYTES);
    for bx in 0..W / 2 {
        for by in 0..RAM_ROW {
            let mut byte = 0u8;
            for ly in 0..4 {
                let y = H - 1 - (by * 4 + ly);
                for lx in 0..2 {
                    if !ink(frame, bx * 2 + lx, y) {
                        byte |= 1 << (7 - (ly * 2 + lx));
                    }
                }
            }
            panel[bx * RAM_ROW + by] = byte;
        }
    }
}

/// The reverse: what the panel shows, as a packed Frame (for screenshots).
pub fn from_panel(panel: &[u8], frame: &mut [u8]) {
    assert!(frame.len() == PANEL_BYTES && panel.len() == PANEL_BYTES);
    frame.fill(0);
    for x in 0..W {
        for y in 0..H {
            let inv = H - 1 - y;
            let byte = panel[(x / 2) * RAM_ROW + inv / 4];
            let white = byte & (1 << (7 - ((inv % 4) * 2 + x % 2))) != 0;
            if !white {
                frame[y * ROW + x / 8] |= 0x80 >> (x % 8);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{Canvas, Frame};
    use alloc::vec;

    /// The demo's formula, pixel by pixel (`RLCD_SetLandscapePixel`, white = 1).
    fn demo_set(buf: &mut [u8], x: usize, y: usize, white: bool) {
        let inv_y = 299 - y;
        let index = (x >> 1) * 75 + (inv_y >> 2);
        let bit = 7 - (((inv_y & 3) << 1) | (x & 1));
        if white {
            buf[index] |= 1 << bit;
        } else {
            buf[index] &= !(1 << bit);
        }
    }

    #[test]
    fn matches_the_demo_and_reverses() {
        let mut f = Frame::new();
        // Corners, a diagonal and a few odd pixels, so a swapped axis or bit shows.
        for (x, y) in [(0, 0), (399, 0), (0, 299), (399, 299), (1, 2), (3, 1), (200, 150)] {
            f.set(x, y, true);
        }
        for i in 0..300 {
            f.set(i, i, true);
        }
        let mut expected = vec![0xFFu8; PANEL_BYTES];
        for y in 0..300 {
            for x in 0..400 {
                if f.get(x as i32, y as i32) {
                    demo_set(&mut expected, x, y, false);
                }
            }
        }
        let mut panel = vec![0u8; PANEL_BYTES];
        to_panel(f.packed(), &mut panel);
        assert_eq!(panel, expected);

        let mut back = vec![0u8; PANEL_BYTES];
        from_panel(&panel, &mut back);
        assert_eq!(back, f.packed());
    }

    #[test]
    fn blank_frame_is_all_white() {
        let mut panel = vec![0u8; PANEL_BYTES];
        to_panel(Frame::new().packed(), &mut panel);
        assert!(panel.iter().all(|&b| b == 0xFF));
    }
}
