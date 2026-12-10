//! The view through the room's window, following the clock, exactly as the app draws it
//! (src/sky.ts). Sun and moon ride opposite ends of one circle around the bottom middle of the
//! window: the sun is up from about 06:00 to 18:00, the moon the rest of the time. Daytime: light
//! sky with drifting clouds. Night: dark sky with stars. Dawn and dusk are dithered half-tones.

use crate::frame::{Bitmap, Canvas};
use crate::jsmath::{cos, sin};
use crate::sprite::{Px, Sprite};

/// The time the sky shows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SkyTime {
    /// Minutes past midnight, local time, with the seconds as a fraction (sun, moon, darkness).
    pub minutes: f64,
    /// The clock in whole seconds since 1970 (clouds drift and stars twinkle by it).
    pub secs: u64,
}

impl SkyTime {
    /// From a local hour, minute and second, and the clock in seconds since 1970.
    pub fn at(hour: u8, minute: u8, second: u8, secs: u64) -> SkyTime {
        SkyTime { minutes: hour as f64 * 60.0 + minute as f64 + second as f64 / 60.0, secs }
    }
}

/// A rectangle in scene pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// The bounding box of a room's see-through pixels (its window glass), as the app finds it.
pub fn window(room: &Sprite) -> Option<Rect> {
    let (mut x0, mut y0, mut x1, mut y1) = (room.width, room.height, -1, -1);
    for y in 0..room.height {
        for x in 0..room.width {
            if room.px[(y * room.width + x) as usize] == Px::Clear {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
        }
    }
    (x1 >= 0).then_some(Rect { x: x0, y: y0, w: x1 - x0 + 1, h: y1 - y0 + 1 })
}

/// Draws the sky into `r`, behind where the room goes.
pub fn draw(b: &mut Bitmap, r: Rect, t: SkyTime) {
    let theta = (t.minutes - 720.0) / 1440.0 * TAU; // 0 at noon
    let (sin_t, cos_t) = (sin(theta), cos(theta));
    let sun_height = cos_t; // 1 at noon, -1 at midnight

    // Sky fill: day light, night dark, twilight dithered (denser as the sun sinks).
    let darkness = (0.5 - sun_height * 2.5).clamp(0.0, 1.0); // 0 by day, 1 by night
    for y in r.y..r.y + r.h {
        for x in r.x..r.x + r.w {
            let threshold = (BAYER4[((y & 3) * 4 + (x & 3)) as usize] as f64 + 0.5) / 16.0;
            b.set(x, y, threshold < darkness);
        }
    }

    // Stars (only where the sky is dark), a few twinkle.
    if darkness > 0.5 {
        for (k, &(u, v)) in STARS.iter().enumerate() {
            let twinkle = (k as u64 * 7 + t.secs / 2).is_multiple_of(9);
            if !twinkle {
                b.set(r.x + floor(u * r.w as f64), r.y + floor(v * r.h as f64), false);
            }
        }
    }

    let mut sky = Clip { b, r };

    // Sun and moon on the circle, an ellipse stretched to the window: narrow windows still get
    // a high noon sun.
    let cx = r.x as f64 + r.w as f64 / 2.0;
    let cy = (r.y + r.h - 2) as f64;
    let rx = r.w as f64 * 0.45;
    let ry = (r.h - 9) as f64;
    let sx = round(cx + sin_t * rx);
    let sy = round(cy - cos_t * ry);
    let mx = round(cx - sin_t * rx);
    let my = round(cy + cos_t * ry);
    if darkness < 1.0 {
        sun(&mut sky, sx, sy, darkness);
    }
    if darkness > 0.0 {
        moon(&mut sky, mx, my);
    }

    // Clouds drift slowly across the day sky (one pixel every few seconds).
    if darkness < 0.5 {
        let span = (r.w + 24) as u64;
        for &(offset, v, big) in CLOUDS {
            let x = r.x - 12 + ((t.secs / 4 + offset) % span) as i32;
            cloud(&mut sky, x, r.y + floor(v * r.h as f64), big);
        }
    }
}

/// Draws only inside the window rectangle.
struct Clip<'a> {
    b: &'a mut Bitmap,
    r: Rect,
}

impl Canvas for Clip<'_> {
    fn set(&mut self, x: i32, y: i32, ink: bool) {
        let r = self.r;
        if (r.x..r.x + r.w).contains(&x) && (r.y..r.y + r.h).contains(&y) {
            self.b.set(x, y, ink);
        }
    }
    fn get(&self, x: i32, y: i32) -> bool {
        self.b.get(x, y)
    }
}

const BAYER4: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

const STARS: [(f64, f64); 12] = [
    (0.12, 0.12), (0.7, 0.08), (0.42, 0.22), (0.86, 0.3), (0.22, 0.42), (0.6, 0.4),
    (0.1, 0.62), (0.9, 0.6), (0.35, 0.7), (0.75, 0.75), (0.5, 0.1), (0.28, 0.9),
];

/// (start offset, height (0..1), big)
const CLOUDS: &[(u64, f64, bool)] = &[(0, 0.22, true), (27, 0.5, false)];

fn disc(c: &mut impl Canvas, cx: i32, cy: i32, rad: i32, ink: bool) {
    for y in -rad..=rad {
        for x in -rad..=rad {
            if (x * x + y * y) as f64 <= (rad * rad) as f64 + rad as f64 * 0.8 {
                c.set(cx + x, cy + y, ink);
            }
        }
    }
}

/// A light disc with an ink ring and short rays; on a dusky sky it reads as a plain disc.
fn sun(c: &mut impl Canvas, x: i32, y: i32, darkness: f64) {
    disc(c, x, y, 4, true);
    disc(c, x, y, 3, false);
    if darkness < 0.3 {
        for (dx, dy) in [(0, -7), (0, 6), (-7, 0), (6, 0)] {
            c.rect(x + dx, y + dy, if dx != 0 { 2 } else { 1 }, if dy != 0 { 2 } else { 1 }, true);
        }
        for (dx, dy) in [(-5, -5), (5, -5), (-5, 5), (5, 5)] {
            c.set(x + dx, y + dy, true);
        }
    }
}

/// A crescent: a light disc with a dark disc bitten out of it.
fn moon(c: &mut impl Canvas, x: i32, y: i32) {
    disc(c, x, y, 4, false);
    disc(c, x + 2, y - 1, 3, true);
}

fn cloud(c: &mut impl Canvas, x: i32, y: i32, big: bool) {
    let w = if big { 14 } else { 10 };
    c.rect(x, y, w, 4, false);
    c.rect(x + 3, y - 3, w - 7, 3, false);
    // outline
    c.rect(x, y + 4, w, 1, true);
    c.rect(x - 1, y + 1, 1, 3, true);
    c.rect(x + w, y + 1, 1, 3, true);
    c.rect(x, y, 3, 1, true);
    c.rect(x + w - 4, y, 4, 1, true);
    c.rect(x + 2, y - 3, 1, 3, true);
    c.rect(x + w - 4, y - 3, 1, 3, true);
    c.rect(x + 3, y - 4, w - 7, 1, true);
}

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = 2.0 * PI;

/// Rounds like JavaScript's Math.round (halves go up), so pixels land where the app puts them.
fn round(v: f64) -> i32 {
    floor(v + 0.5)
}

/// Rounds down (no float helpers without the standard library).
fn floor(v: f64) -> i32 {
    let t = v as i32;
    if (t as f64) > v { t - 1 } else { t }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    const R: Rect = Rect { x: 10, y: 10, w: 80, h: 50 };

    fn sky(hour: u8, minute: u8, secs: u64) -> Bitmap {
        let mut b = Bitmap::new(100, 70);
        draw(&mut b, R, SkyTime::at(hour, minute, 0, secs));
        b
    }

    fn ink_share(b: &Bitmap) -> f64 {
        let ink = (R.y..R.y + R.h).flat_map(|y| (R.x..R.x + R.w).map(move |x| (x, y))).filter(|&(x, y)| b.get(x, y)).count();
        ink as f64 / (R.w * R.h) as f64
    }

    #[test]
    fn rounds_like_javascript() {
        assert_eq!((round(2.5), round(-2.5), round(-2.6), floor(-0.1), floor(3.0)), (3, -2, -3, -1, 3));
    }

    #[test]
    fn noon_shows_the_sun_high_on_a_light_sky() {
        let b = sky(12, 0, 0);
        assert!(ink_share(&b) < 0.1, "a light sky: {}", ink_share(&b));
        // The sun at the top middle: an ink ring around a light middle, rays above it.
        let (sx, sy) = (R.x + R.w / 2, R.y + R.h - 2 - (R.h - 9));
        assert!(b.get(sx - 4, sy) && b.get(sx + 4, sy) && !b.get(sx, sy), "sun ring");
        assert!(b.get(sx, sy - 7), "a ray");
        // Nothing outside the window.
        assert!(b.ink_bounds(0, 0, 100, R.y).is_none() && b.ink_bounds(0, R.y + R.h, 100, 10).is_none());
    }

    #[test]
    fn midnight_shows_the_moon_and_stars_on_a_dark_sky() {
        let secs = 4;
        let b = sky(0, 0, secs);
        assert!(ink_share(&b) > 0.9, "a dark sky: {}", ink_share(&b));
        let (mx, my) = (R.x + R.w / 2, R.y + R.h - 2 - (R.h - 9));
        // The crescent: light on its left edge, bitten out on the right.
        assert!(!b.get(mx - 4, my) && !b.get(mx - 3, my), "moon's lit edge");
        assert!(b.get(mx + 2, my - 1), "the bite");
        let mut stars = 0;
        for (k, (u, v)) in STARS.into_iter().enumerate() {
            let (x, y) = (R.x + floor(u * R.w as f64), R.y + floor(v * R.h as f64));
            let behind_moon = (x - mx).abs() <= 5 && (y - my).abs() <= 5;
            if !(k as u64 * 7 + secs / 2).is_multiple_of(9) && !behind_moon {
                assert!(!b.get(x, y), "star at {u},{v}");
                stars += 1;
            }
        }
        assert!(stars >= 9);
        // Some star twinkles out at other seconds.
        assert!((0..18).any(|s| sky(0, 0, s * 2) != b));
    }

    #[test]
    fn dusk_is_a_half_tone_and_clouds_drift() {
        let dusk = sky(18, 0, 0);
        let share = ink_share(&dusk);
        assert!((0.3..0.7).contains(&share), "dithered: {share}");
        // Clouds move a pixel every 4 seconds.
        assert_ne!(sky(10, 0, 0), sky(10, 0, 4));
        assert_eq!(sky(10, 0, 0), sky(10, 0, 3));
    }

    #[test]
    fn the_window_is_the_see_through_part() {
        let mut px = vec![Px::Paper; 6 * 4];
        px[6 + 2] = Px::Clear;
        px[2 * 6 + 4] = Px::Clear;
        let s = Sprite { width: 6, height: 4, px };
        assert_eq!(window(&s), Some(Rect { x: 2, y: 1, w: 3, h: 2 }));
        assert_eq!(window(&Sprite { width: 1, height: 1, px: vec![Px::Ink] }), None);
    }
}
