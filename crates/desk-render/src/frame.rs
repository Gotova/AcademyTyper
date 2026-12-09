//! The 1-bit frame buffer and the drawing primitives everything else is built from.

use alloc::vec;
use alloc::vec::Vec;

/// Anything pixels can be drawn on: the screen, or a smaller picture (the room scene, a cover).
/// Only `set` and `get` differ; every drawing primitive is written once, here.
pub trait Canvas {
    fn set(&mut self, x: i32, y: i32, ink: bool);
    fn get(&self, x: i32, y: i32) -> bool;

    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, ink: bool) {
        for j in 0..h {
            for i in 0..w {
                self.set(x + i, y + j, ink);
            }
        }
    }

    /// A one-pixel outline.
    fn frame(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.rect(x, y, w, 1, true);
        self.rect(x, y + h - 1, w, 1, true);
        self.rect(x, y, 1, h, true);
        self.rect(x + w - 1, y, 1, h, true);
    }

    /// A horizontal line; dotted lines set every other pixel.
    fn hline(&mut self, x: i32, y: i32, w: i32, dotted: bool) {
        for i in 0..w {
            if !dotted || i % 2 == 0 {
                self.set(x + i, y, true);
            }
        }
    }

    fn vline(&mut self, x: i32, y: i32, h: i32, dotted: bool) {
        for j in 0..h {
            if !dotted || j % 2 == 0 {
                self.set(x, y + j, true);
            }
        }
    }

    /// A 50 % checkerboard, the display's stand-in for grey.
    fn dither(&mut self, x: i32, y: i32, w: i32, h: i32) {
        for j in 0..h {
            for i in 0..w {
                if (x + i + y + j) % 2 == 0 {
                    self.set(x + i, y + j, true);
                }
            }
        }
    }

    /// Copies part of a bitmap (`sx, sy, w, h`) to `dx, dy`, each pixel `scale` x `scale`.
    #[allow(clippy::too_many_arguments)]
    fn blit(&mut self, b: &Bitmap, sx: i32, sy: i32, w: i32, h: i32, dx: i32, dy: i32, scale: i32) {
        for j in 0..h {
            for i in 0..w {
                self.rect(dx + i * scale, dy + j * scale, scale, scale, b.get(sx + i, sy + j));
            }
        }
    }

    /// Bounding box of all ink inside a rectangle, or `None` if it is empty (for tests).
    fn ink_bounds(&self, x: i32, y: i32, w: i32, h: i32) -> Option<(i32, i32, i32, i32)> {
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for j in y..y + h {
            for i in x..x + w {
                if self.get(i, j) {
                    x0 = x0.min(i);
                    y0 = y0.min(j);
                    x1 = x1.max(i);
                    y1 = y1.max(j);
                }
            }
        }
        (x0 <= x1).then_some((x0, y0, x1, y1))
    }
}

/// A 1-bit picture of any size (ink = `true`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bitmap {
    pub width: i32,
    pub height: i32,
    pub px: Vec<bool>,
}

impl Bitmap {
    pub fn new(width: i32, height: i32) -> Self {
        Self { width, height, px: vec![false; (width * height) as usize] }
    }
}

impl Canvas for Bitmap {
    fn set(&mut self, x: i32, y: i32, ink: bool) {
        if (0..self.width).contains(&x) && (0..self.height).contains(&y) {
            self.px[(y * self.width + x) as usize] = ink;
        }
    }
    fn get(&self, x: i32, y: i32) -> bool {
        (0..self.width).contains(&x) && (0..self.height).contains(&y) && self.px[(y * self.width + x) as usize]
    }
}

pub const WIDTH: i32 = 400;
pub const HEIGHT: i32 = 300;

/// One screen: 400 x 300 pixels, kept packed the way the display takes them: one bit per pixel,
/// rows top to bottom, leftmost pixel in the highest bit, 1 = ink. 50 bytes per row, 15,000 in all.
#[derive(Clone, PartialEq, Eq)]
pub struct Frame {
    bits: Vec<u8>,
}

impl core::fmt::Debug for Frame {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let ink = self.bits.iter().map(|b| b.count_ones()).sum::<u32>();
        write!(f, "Frame({ink} ink pixels)")
    }
}

impl Default for Frame {
    fn default() -> Self {
        Self::new()
    }
}

impl Frame {
    pub fn new() -> Self {
        Self { bits: vec![0u8; (WIDTH * HEIGHT / 8) as usize] }
    }

    /// The packed pixels, ready for the display.
    pub fn packed(&self) -> &[u8] {
        &self.bits
    }
}

impl Canvas for Frame {
    /// Sets one pixel; anything outside the screen is ignored.
    fn set(&mut self, x: i32, y: i32, ink: bool) {
        if (0..WIDTH).contains(&x) && (0..HEIGHT).contains(&y) {
            let i = (y * WIDTH + x) as usize;
            if ink {
                self.bits[i / 8] |= 0x80 >> (i % 8);
            } else {
                self.bits[i / 8] &= !(0x80 >> (i % 8));
            }
        }
    }
    fn get(&self, x: i32, y: i32) -> bool {
        if !((0..WIDTH).contains(&x) && (0..HEIGHT).contains(&y)) {
            return false;
        }
        let i = (y * WIDTH + x) as usize;
        self.bits[i / 8] & (0x80 >> (i % 8)) != 0
    }
}
