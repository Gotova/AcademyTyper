//! Character, room and furniture art: pictures with see-through, ink and paper pixels.

use alloc::vec::Vec;

use crate::frame::Canvas;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Px {
    Clear,
    Ink,
    Paper,
}

#[derive(Clone, Debug)]
pub struct Sprite {
    pub width: i32,
    pub height: i32,
    /// Row by row, `width * height` pixels. Animation strips hold their frames side by side.
    pub px: Vec<Px>,
}

impl Sprite {
    /// From RGBA pixels (as a PNG decodes): see-through below half alpha, dark pixels ink, light
    /// ones paper.
    pub fn from_rgba(width: i32, height: i32, rgba: &[u8]) -> Sprite {
        let px = rgba
            .chunks_exact(4)
            .take((width * height) as usize)
            .map(|p| {
                let lum = p[0] as u32 * 30 + p[1] as u32 * 59 + p[2] as u32 * 11;
                if p[3] < 128 { Px::Clear } else if lum < 12_800 { Px::Ink } else { Px::Paper }
            })
            .collect();
        Sprite { width, height, px }
    }

    pub fn draw(&self, f: &mut impl Canvas, x: i32, y: i32, scale: i32) {
        self.draw_frame(f, 0, self.width, x, y, scale);
    }

    /// Frame `frame` of a strip whose frames are `frame_w` pixels wide (wraps around).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_frame(&self, f: &mut impl Canvas, frame: u32, frame_w: i32, x: i32, y: i32, scale: i32) {
        let frames = (self.width / frame_w.max(1)).max(1);
        // Wrap in unsigned arithmetic: large frame counters must not turn negative.
        let ox = (frame % frames as u32) as i32 * frame_w;
        for j in 0..self.height {
            for i in 0..frame_w.min(self.width) {
                match self.px[(j * self.width + ox + i) as usize] {
                    Px::Ink => f.rect(x + i * scale, y + j * scale, scale, scale, true),
                    Px::Paper => f.rect(x + i * scale, y + j * scale, scale, scale, false),
                    Px::Clear => {}
                }
            }
        }
    }

    /// A one-pixel paper rim around a frame, so it reads over a busy background (as in the app).
    pub fn draw_halo(&self, f: &mut impl Canvas, frame: u32, frame_w: i32, x: i32, y: i32) {
        let frames = (self.width / frame_w.max(1)).max(1);
        // Wrap in unsigned arithmetic: large frame counters must not turn negative.
        let ox = (frame % frames as u32) as i32 * frame_w;
        let solid = |i: i32, j: i32| (0..frame_w).contains(&i) && (0..self.height).contains(&j) && self.px[(j * self.width + ox + i) as usize] != Px::Clear;
        for j in -1..=self.height {
            for i in -1..=frame_w {
                if solid(i, j) {
                    continue;
                }
                if [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().any(|&(di, dj)| solid(i + di, j + dj)) {
                    f.set(x + i, y + j, false);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::Bitmap;
    use alloc::vec;

    #[test]
    fn any_frame_number_is_safe() {
        // A 2-frame strip, 2 x 1 pixels per frame.
        let s = Sprite { width: 4, height: 1, px: vec![Px::Ink, Px::Clear, Px::Clear, Px::Ink] };
        let mut b = Bitmap::new(4, 3);
        for frame in [0, 1, 2, i32::MAX as u32, i32::MAX as u32 + 1, u32::MAX] {
            s.draw_frame(&mut b, frame, 2, 1, 1, 1);
            s.draw_halo(&mut b, frame, 2, 1, 1);
        }
        // Frame 3 (odd) shows the second frame: ink on the right.
        let mut b = Bitmap::new(2, 1);
        s.draw_frame(&mut b, 3, 2, 0, 0, 1);
        assert!(!b.get(0, 0) && b.get(1, 0));
    }
}
