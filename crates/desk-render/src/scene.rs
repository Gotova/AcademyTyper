//! The room scene (256 x 144) as the app draws it: the live sky behind the window glass, the room,
//! the furniture bought with upgrades, and the student at the desk, writing (animated) or asleep
//! with z's rising.
//!
//! Not drawn here yet (see SOVEREIGN_GATE.md): the rank aura, the principal in her office.

use alloc::vec::Vec;

use crate::fonts::APP;
use crate::frame::{Bitmap, Canvas};
use crate::sky::{self, SkyTime};
use crate::sprite::Sprite;

pub const SCENE_W: i32 = 256;
pub const SCENE_H: i32 = 144;
/// The floor line the desk stands on.
const FLOOR_Y: i32 = 129;
/// Desk sprites (and their animation frames) are this wide.
pub const DESK_FRAME_W: i32 = 96;

/// A piece of furniture: `x` is its left edge, `bottom` the row it stands on.
#[derive(Clone, Debug)]
pub struct Furniture {
    pub sprite: Sprite,
    pub x: i32,
    pub bottom: i32,
    /// Drawn in front of the student (otherwise behind).
    pub front: bool,
}

/// The art for one room.
#[derive(Clone, Debug, Default)]
pub struct SceneArt {
    pub room: Option<Sprite>,
    /// Writing animation strip (frames DESK_FRAME_W wide).
    pub typing: Option<Sprite>,
    pub idle: Option<Sprite>,
    pub sleeping: Option<Sprite>,
    pub furniture: Vec<Furniture>,
    /// Where the desk stands (its left edge).
    pub desk_x: i32,
    /// Snow drifts around the student (Lilian's winter form), see [`snow`].
    pub snow: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    Writing,
    Asleep,
}

/// Draws the scene. `frame` counts animation steps (about 7 a second); the window shows the sky
/// at `time`.
pub fn draw(art: &SceneArt, pose: Pose, frame: u32, time: SkyTime) -> Bitmap {
    let mut b = Bitmap::new(SCENE_W, SCENE_H);
    if let Some(room) = &art.room {
        // The room's see-through part is its window glass: the sky shows there.
        if let Some(window) = sky::window(room) {
            sky::draw(&mut b, window, time);
        }
        room.draw(&mut b, 0, 0, 1);
    } else {
        // No room art: a floor line, so the student doesn't float.
        b.rect(0, FLOOR_Y + 1, SCENE_W, 1, true);
    }
    for p in art.furniture.iter().filter(|p| !p.front) {
        p.sprite.draw(&mut b, p.x, p.bottom - p.sprite.height, 1);
    }
    let x = art.desk_x;
    let desk_h = art.idle.as_ref().map_or(64, |s| s.height);
    let y = FLOOR_Y - desk_h + 1;
    let (sprite, f) = match pose {
        Pose::Writing => (art.typing.as_ref().or(art.idle.as_ref()), frame),
        Pose::Asleep => (art.sleeping.as_ref().or(art.idle.as_ref()), 0),
    };
    if let Some(s) = sprite {
        s.draw_halo(&mut b, f, DESK_FRAME_W.min(s.width), x, y);
        s.draw_frame(&mut b, f, DESK_FRAME_W.min(s.width), x, y, 1);
    }
    if art.snow {
        // About 7 animation steps a second.
        snow(&mut b, x, y, 1, frame as u64 * 140);
    }
    if pose == Pose::Asleep {
        // Floating z's rising from the sleeping student, like in the app (a step about every 0.7 s).
        let step = (frame / 5) as i32;
        for i in 0..3 {
            let t = (step + i * 4) % 12;
            let wobble = [0, 1, 1, 0, -1, -1][((step + i * 3) / 2 % 6) as usize];
            let (zx, zy) = (x + 44 + i * 7 + wobble, y + 14 - t * 2);
            if zy > 2 {
                APP.at(1).draw(&mut b, if i % 2 == 0 { "z" } else { "Z" }, zx, zy, true);
            }
        }
    }
    for p in art.furniture.iter().filter(|p| p.front) {
        p.sprite.draw(&mut b, p.x, p.bottom - p.sprite.height, 1);
    }
    b
}

/// Characters with snow drifting around them (Lilian's winter form), as in the app.
pub fn snows(character: &str) -> bool {
    character == "lilian"
}

/// Snowflakes drifting down around a desk sprite whose top left is at `x, y` (drawn at `scale`),
/// exactly as the app draws them (src/scene.ts): seven flakes, driven by the clock so they fall
/// steadily, in inverted pixels so they show on light and dark alike.
pub fn snow(f: &mut impl Canvas, x: i32, y: i32, scale: i32, ms: u64) {
    // The flakes' falls repeat every 62 / 3, 62 / 4 and 62 / 5 seconds; within 3720 s all of
    // them do, so the clock can wrap there without a jump (and stays precise as an f32).
    let t = (ms % 3_720_000) as f32 / 1000.0;
    let (top, height) = (-4.0, 62.0);
    let mut invert = |px: i32, py: i32| {
        let (sx, sy) = (x + px * scale, y + py * scale);
        let ink = !f.get(sx, sy);
        f.rect(sx, sy, scale, scale, ink);
    };
    for i in 0..7 {
        let speed = (3 + i % 3) as f32;
        let fall = (t * speed + (i * 23) as f32) % height;
        let fx = round(4.0 + ((i * 37) % 62) as f32 + sin(t * 0.6 + i as f32 * 1.7) * 3.0);
        let fy = round(top + fall);
        if i % 2 == 1 {
            invert(fx, fy);
        } else {
            for (dx, dy) in [(0, -1), (-1, 0), (1, 0), (0, 1)] {
                invert(fx + dx, fy + dy);
            }
        }
    }
}

/// Rounds to the nearest whole number (no float helpers without the standard library).
fn round(v: f32) -> i32 {
    if v >= 0.0 { (v + 0.5) as i32 } else { (v - 0.5) as i32 }
}

/// Sine, close enough for drifting snow (Bhaskara's approximation, within 0.2 %).
fn sin(x: f32) -> f32 {
    const PI: f32 = core::f32::consts::PI;
    let mut x = x % (2.0 * PI);
    if x < 0.0 {
        x += 2.0 * PI;
    }
    let (x, sign) = if x > PI { (x - PI, -1.0) } else { (x, 1.0) };
    sign * 16.0 * x * (PI - x) / (5.0 * PI * PI - 4.0 * x * (PI - x))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sine_is_close() {
        for i in -40..40 {
            let x = i as f32 * 0.37;
            // Compared with the Taylor series: good enough for a few pixels of drift.
            let mut term = x % (2.0 * core::f32::consts::PI);
            let r = term;
            let mut sum = term;
            for n in 1..12 {
                term *= -r * r / ((2 * n) as f32 * (2 * n + 1) as f32);
                sum += term;
            }
            assert!((sin(x) - sum).abs() < 0.01, "{x}: {} vs {sum}", sin(x));
        }
    }

    #[test]
    fn snow_falls_around_the_desk_and_moves() {
        let mut a = crate::frame::Bitmap::new(140, 100);
        let mut b = a.clone();
        snow(&mut a, 20, 20, 1, 1_000);
        snow(&mut b, 20, 20, 1, 1_600);
        assert!(a.px.iter().filter(|p| **p).count() >= 7 * 2, "seven flakes, some of them crosses");
        assert_ne!(a, b, "the flakes move");
        let (x0, y0, x1, y1) = a.ink_bounds(0, 0, 140, 100).unwrap();
        assert!(x0 >= 20 && x1 < 20 + 72 && y0 >= 20 - 6 && y1 < 20 + 62, "near the desk sprite");
        // Twice the size: the same flakes as 2 x 2 blocks.
        let mut big = crate::frame::Bitmap::new(280, 200);
        snow(&mut big, 0, 20, 2, 1_000);
        assert_eq!(big.px.iter().filter(|p| **p).count(), a.px.iter().filter(|p| **p).count() * 4);
    }
}
