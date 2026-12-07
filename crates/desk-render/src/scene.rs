//! The room scene (256 x 144) as the app draws it: the room, the furniture bought with upgrades,
//! and the student at the desk, writing (animated) or asleep with z's rising.
//!
//! Not drawn here yet (see DESK_DISPLAY.md): the live sky behind the window glass, the rank aura,
//! the principal in her office, Lilian's snow.

use alloc::vec::Vec;

use crate::fonts::APP;
use crate::frame::{Bitmap, Canvas};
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    Writing,
    Asleep,
}

/// Draws the scene. `frame` counts animation steps (about 7 a second).
pub fn draw(art: &SceneArt, pose: Pose, frame: u32) -> Bitmap {
    let mut b = Bitmap::new(SCENE_W, SCENE_H);
    if let Some(room) = &art.room {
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
