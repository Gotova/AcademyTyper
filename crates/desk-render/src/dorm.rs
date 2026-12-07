//! The furniture that appears in the dorm as upgrades are bought: the one table the app's windows
//! (through the app), the preview and the board all use. Each upgrade track furnishes its own part
//! of the room: the Quill the writing corner, Insight the study wall, Arcane Capacity the floor.

/// Upgrade tracks, in the order of a `[quill, insight, capacity]` level list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Track {
    Quill,
    Insight,
    Capacity,
}

/// One piece. Positions are in scene pixels: `x` is its left edge, `bottom` the row it stands on.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    /// File name in public/sprites/furniture (without .png).
    pub art: &'static str,
    /// What it is called when you hover it in the app.
    pub name: &'static str,
    pub x: i32,
    pub bottom: i32,
    /// Drawn in front of the student (otherwise behind).
    pub front: bool,
    pub track: Track,
    /// Appears at this level of its track...
    pub from: u32,
    /// ...and disappears at this one (the short shelf when the tall one arrives).
    pub until: Option<u32>,
}

impl Piece {
    /// Whether the piece stands in the room at these `[quill, insight, capacity]` levels.
    pub fn shows_at(&self, levels: [u32; 3]) -> bool {
        let level = levels[self.track as usize];
        level >= self.from && self.until.is_none_or(|u| level < u)
    }
}

#[allow(clippy::too_many_arguments)]
const fn piece(art: &'static str, name: &'static str, x: i32, bottom: i32, front: bool, track: Track, from: u32, until: Option<u32>) -> Piece {
    Piece { art, name, x, bottom, front, track, from, until }
}

use Track::{Capacity, Insight, Quill};

pub const PIECES: [Piece; 17] = [
    // Enchanted Quill: the writing corner
    piece("inkwell", "INKWELL", 139, 104, true, Quill, 1, None),
    piece("parchment", "STACK OF PARCHMENT", 138, 131, true, Quill, 3, None),
    // The sill slopes: its surface is around row 92 on the right and row 95 on the left.
    piece("plant", "POTTED PLANT", 11, 96, false, Quill, 5, None),
    piece("hourglass", "HOURGLASS", 24, 93, false, Quill, 5, None),
    piece("candelabra", "CANDELABRA", 174, 101, false, Quill, 7, None),
    piece("lantern", "WALL LANTERN", 77, 76, false, Quill, 10, None),
    // Insight: the study wall
    piece("shelf_short", "SMALL BOOKSHELF", 146, 112, false, Insight, 1, Some(5)),
    piece("owl", "OWL", 150, 88, false, Insight, 3, Some(5)),
    piece("shelf_tall", "TALL BOOKSHELF", 134, 112, false, Insight, 5, None),
    piece("owl", "OWL", 140, 69, false, Insight, 5, None),
    piece("starchart", "STAR CHART", 108, 70, false, Insight, 7, None),
    piece("portrait", "PORTRAIT", 96, 58, false, Insight, 10, None),
    // Arcane Capacity: the floor
    piece("rug", "RUG", 92, 131, false, Capacity, 1, None),
    piece("globe", "GLOBE", 56, 131, true, Capacity, 2, None),
    piece("lectern", "LECTERN", 18, 131, true, Capacity, 3, None),
    piece("cauldron", "CAULDRON", 40, 131, true, Capacity, 4, None),
    piece("crystalball", "CRYSTAL BALL", 152, 131, true, Capacity, 5, None),
];

/// The pieces standing in the dorm at these `[quill, insight, capacity]` levels, back to front
/// in table order.
pub fn pieces_at(levels: [u32; 3]) -> impl Iterator<Item = &'static Piece> {
    PIECES.iter().filter(move |p| p.shows_at(levels))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tall_shelf_replaces_the_short_one() {
        let arts = |levels| pieces_at(levels).map(|p| p.art).collect::<alloc::vec::Vec<_>>();
        assert!(arts([0, 0, 0]).is_empty());
        assert_eq!(arts([0, 4, 0]), ["shelf_short", "owl"]);
        assert_eq!(arts([0, 5, 0]), ["shelf_tall", "owl"]);
        assert_eq!(pieces_at([10, 10, 5]).count(), 15);
    }
}
