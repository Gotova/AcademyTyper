//! The runes of the Kreislehre ("Die Lehre der Manakreise", Fimblewood Academy), drawn as strokes
//! in a box from -1 to 1: the core seals of the ten disciplines with their aspect windows, the
//! aspect, form, effect and band runes, and each discipline's framing figure. The whole catalogue
//! is here, not only the runes the ranks use.
#![allow(dead_code)]

use super::pen::S::{self, A, C, D, L};

/// A discipline: its core seal sits in the middle of a circle and says what the spell does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disc {
    Projection,
    Negation,
    Animation,
    Divination,
    Alteration,
    Wards,
    Conjuration,
    Transformation,
    Illusionism,
    Medicine,
}

/// The figure spanning a circle's form layer: `n` corners, each joined to the one `k` further on
/// (1: a polygon, more: a star), the first corner `turn` degrees from the top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Figure {
    pub n: usize,
    pub k: usize,
    pub turn: f64,
}

impl Disc {
    pub const ALL: [Disc; 10] = [
        Disc::Projection,
        Disc::Negation,
        Disc::Animation,
        Disc::Divination,
        Disc::Alteration,
        Disc::Wards,
        Disc::Conjuration,
        Disc::Transformation,
        Disc::Illusionism,
        Disc::Medicine,
    ];

    /// The core seal's strokes.
    pub fn seal(self) -> &'static [S] {
        match self {
            Disc::Projection => PROJECTION,
            Disc::Negation => NEGATION,
            Disc::Animation => ANIMATION,
            Disc::Divination => DIVINATION,
            Disc::Alteration => ALTERATION,
            Disc::Wards => WARDS,
            Disc::Conjuration => CONJURATION,
            Disc::Transformation => TRANSFORMATION,
            Disc::Illusionism => ILLUSIONISM,
            Disc::Medicine => MEDICINE,
        }
    }

    /// Where the seal leaves room for the aspect rune: its middle and half its size.
    pub fn window(self) -> (f64, f64, f64) {
        match self {
            Disc::Projection => (0.0, 0.15, 0.2),
            Disc::Negation => (0.0, 0.0, 0.2),
            Disc::Animation => (0.0, 0.05, 0.2),
            Disc::Divination => (0.0, 0.0, 0.2),
            Disc::Alteration => (0.0, 0.0, 0.26),
            Disc::Wards => (0.0, 0.25, 0.28),
            Disc::Conjuration => (0.0, 0.0, 0.27),
            Disc::Transformation => (0.0, 0.08, 0.17),
            Disc::Illusionism => (0.0, 0.0, 0.18),
            Disc::Medicine => (0.0, -0.5, 0.2),
        }
    }

    /// The framing figure: up to level 2 a plain polygon, from level 3 the discipline's star.
    pub fn figure(self, level: u8) -> Figure {
        let (n, star) = match self {
            Disc::Projection => (6, 2),
            Disc::Negation => (4, 2),
            Disc::Animation => (3, 1),
            Disc::Divination => (6, 1),
            Disc::Alteration => (5, 1),
            Disc::Wards => (4, 1),
            Disc::Conjuration => (8, 3),
            Disc::Transformation => (5, 2),
            Disc::Illusionism => (7, 2),
            Disc::Medicine => (4, 1),
        };
        // The cross of the negation and the square of the wards stand on their corners.
        let turn = match self {
            Disc::Negation | Disc::Wards => 45.0,
            _ => 0.0,
        };
        Figure { n, k: if level >= 3 { star } else { 1 }, turn }
    }
}

// The core seals.

pub const PROJECTION: &[S] = &[
    C(0.0, 0.15, 0.32),
    L(0.0, -0.17, 0.0, -0.74),
    D(0.0, -0.82, 0.09),
    L(-0.277, 0.31, -0.74, 0.57),
    D(-0.8, 0.61, 0.09),
    L(0.277, 0.31, 0.74, 0.57),
    D(0.8, 0.61, 0.09),
];

pub const NEGATION: &[S] = &[C(0.0, 0.0, 0.62), C(0.0, 0.0, 0.28), L(-0.85, 0.85, 0.85, -0.85)];

pub const ANIMATION: &[S] = &[C(0.0, 0.05, 0.3), A(0.0, 0.05, 0.65, 60.0, 280.0), L(-0.22, -0.56, -0.42, -0.8)];

pub const DIVINATION: &[S] = &[
    A(0.0, 0.56, 1.06, 301.9, 116.2),
    A(0.0, -0.56, 1.06, 121.9, 116.2),
    C(0.0, 0.0, 0.3),
    L(0.0, -0.58, 0.0, -0.86),
    L(-0.32, -0.52, -0.48, -0.78),
    L(0.32, -0.52, 0.48, -0.78),
];

pub const ALTERATION: &[S] = &[
    L(0.0, -0.5, 0.5, 0.0),
    L(0.5, 0.0, 0.0, 0.5),
    L(0.0, 0.5, -0.5, 0.0),
    L(-0.5, 0.0, 0.0, -0.5),
    A(0.0, 0.0, 0.85, 30.0, 120.0),
    A(0.0, 0.0, 0.85, 210.0, 120.0),
];

pub const WARDS: &[S] = &[
    L(-0.5, 0.72, -0.5, -0.1),
    A(0.0, -0.1, 0.5, 270.0, 180.0),
    L(0.5, -0.1, 0.5, 0.72),
    L(-0.8, 0.72, 0.8, 0.72),
    D(0.0, -0.82, 0.08),
];

pub const CONJURATION: &[S] = &[
    L(0.0, -0.8, 0.5, 0.0),
    L(0.5, 0.0, 0.0, 0.8),
    L(0.0, 0.8, -0.5, 0.0),
    L(-0.5, 0.0, 0.0, -0.8),
    L(-0.5, 0.0, -0.8, 0.0),
    D(-0.86, 0.0, 0.08),
    L(0.5, 0.0, 0.8, 0.0),
    D(0.86, 0.0, 0.08),
];

pub const TRANSFORMATION: &[S] = &[A(0.578, 0.0, 1.028, 214.2, 111.6), A(-0.578, 0.0, 1.028, 34.2, 111.6), C(0.0, 0.08, 0.24)];

pub const ILLUSIONISM: &[S] = &[
    C(0.0, 0.0, 0.28),
    L(0.0, -0.9, 0.0, -0.28),
    L(0.0, 0.28, 0.0, 0.9),
    A(0.0, 0.0, 0.8, 35.0, 110.0),
    A(0.0, 0.0, 0.8, 215.0, 110.0),
];

pub const MEDICINE: &[S] = &[
    C(0.0, -0.5, 0.3),
    L(0.0, -0.2, 0.0, 0.9),
    L(0.0, 0.3, -0.35, 0.05),
    L(0.0, 0.3, 0.35, 0.05),
    L(0.0, 0.6, -0.35, 0.35),
    L(0.0, 0.6, 0.35, 0.35),
];

// The aspect runes: what a spell is made of.

pub const FIRE: &[S] = &[
    A(0.0, 0.25, 0.5, 90.0, 180.0),
    L(-0.5, 0.25, 0.5, 0.25),
    L(0.0, 0.15, 0.0, -0.8),
    L(-0.25, 0.15, -0.45, -0.6),
    L(0.25, 0.15, 0.45, -0.6),
];

pub const ICE: &[S] = &[
    L(0.0, -0.85, 0.0, 0.85),
    L(-0.74, -0.43, 0.74, 0.43),
    L(-0.74, 0.43, 0.74, -0.43),
    L(-0.22, -0.82, 0.0, -0.6),
    L(0.22, -0.82, 0.0, -0.6),
    L(-0.22, 0.82, 0.0, 0.6),
    L(0.22, 0.82, 0.0, 0.6),
];

pub const LIGHTNING: &[S] = &[L(-0.15, -0.9, 0.25, -0.2), L(0.25, -0.2, -0.2, 0.05), L(-0.2, 0.05, 0.2, 0.9)];

pub const AIR: &[S] = &[L(-0.6, -0.4, 0.65, -0.4), L(-0.85, 0.0, 0.85, 0.0), L(-0.6, 0.4, 0.3, 0.4)];

pub const EARTH: &[S] = &[
    L(0.0, -0.8, 0.761, -0.247),
    L(0.761, -0.247, 0.47, 0.647),
    L(0.47, 0.647, -0.47, 0.647),
    L(-0.47, 0.647, -0.761, -0.247),
    L(-0.761, -0.247, 0.0, -0.8),
    D(0.0, 0.0, 0.1),
];

pub const WATER: &[S] = &[A(0.0, 0.25, 0.55, 60.0, 240.0), L(0.476, -0.025, 0.0, -0.85), L(-0.476, -0.025, 0.0, -0.85)];

pub const LIGHT: &[S] = &[
    C(0.0, 0.0, 0.35),
    L(0.0, -0.55, 0.0, -0.9),
    L(0.55, 0.0, 0.9, 0.0),
    L(0.0, 0.55, 0.0, 0.9),
    L(-0.55, 0.0, -0.9, 0.0),
];

pub const SHARPNESS: &[S] = &[L(0.0, -0.9, 0.18, 0.55), L(0.0, -0.9, -0.18, 0.55), L(-0.18, 0.55, 0.18, 0.55), L(-0.45, 0.75, 0.45, 0.75)];

/// The empty window: pure mana.
pub const EMPTY: &[S] = &[
    D(0.0, -0.7, 0.06),
    D(0.35, -0.606, 0.06),
    D(0.606, -0.35, 0.06),
    D(0.7, 0.0, 0.06),
    D(0.606, 0.35, 0.06),
    D(0.35, 0.606, 0.06),
    D(0.0, 0.7, 0.06),
    D(-0.35, 0.606, 0.06),
    D(-0.606, 0.35, 0.06),
    D(-0.7, 0.0, 0.06),
    D(-0.606, -0.35, 0.06),
    D(-0.35, -0.606, 0.06),
];

// The form runes: shape and reach. Their tip points where the spell goes.

pub const RAY: &[S] = &[L(0.0, 0.62, 0.0, -0.85), L(-0.3, -0.55, 0.0, -0.85), L(0.3, -0.55, 0.0, -0.85), C(0.0, 0.75, 0.13)];

pub const TOUCH: &[S] = &[A(-0.95, 0.0, 0.6, 45.0, 90.0), A(0.95, 0.0, 0.6, 225.0, 90.0), D(0.0, 0.0, 0.09)];

pub const SELF: &[S] = &[C(0.0, -0.72, 0.14), L(0.0, -0.58, 0.0, 0.85), L(-0.3, 0.55, 0.0, 0.85), L(0.3, 0.55, 0.0, 0.85)];

pub const CONE: &[S] = &[L(-0.6, -0.55, 0.0, 0.85), L(0.6, -0.55, 0.0, 0.85), A(0.0, 0.575, 1.275, 331.9, 56.1)];

pub const LINE: &[S] = &[
    L(0.0, -0.55, 0.0, 0.85),
    L(0.0, -0.9, 0.15, -0.72),
    L(0.15, -0.72, 0.0, -0.55),
    L(0.0, -0.55, -0.15, -0.72),
    L(-0.15, -0.72, 0.0, -0.9),
];

pub const SPHERE: &[S] = &[C(0.0, 0.0, 0.72), D(0.0, 0.0, 0.12)];

pub const CUBE: &[S] = &[
    L(-0.68, -0.68, 0.68, -0.68),
    L(0.68, -0.68, 0.68, 0.68),
    L(0.68, 0.68, -0.68, 0.68),
    L(-0.68, 0.68, -0.68, -0.68),
    D(0.0, 0.0, 0.11),
];

pub const COLUMN: &[S] = &[
    L(-0.32, -0.85, 0.32, -0.85),
    L(0.32, -0.85, 0.32, 0.85),
    L(0.32, 0.85, -0.32, 0.85),
    L(-0.32, 0.85, -0.32, -0.85),
    L(-0.32, -0.5, 0.32, -0.5),
];

pub const WALL: &[S] = &[L(-0.9, 0.45, 0.9, 0.45), L(-0.55, 0.45, -0.55, -0.35), L(0.0, 0.45, 0.0, -0.35), L(0.55, 0.45, 0.55, -0.35)];

pub const AURA: &[S] = &[D(0.0, 0.45, 0.1), A(0.0, 0.45, 0.45, 300.0, 120.0), A(0.0, 0.45, 0.85, 305.0, 110.0)];

// The effect runes: what happens to the target.

pub const HEAL: &[S] = &[C(0.0, 0.0, 0.78), L(-0.5, 0.0, 0.5, 0.0), L(0.0, -0.5, 0.0, 0.5)];

pub const PROTECT: &[S] = &[L(-0.6, -0.7, -0.6, 0.0), A(0.0, 0.0, 0.6, 90.0, 180.0), L(0.6, 0.0, 0.6, -0.7), D(0.0, -0.05, 0.09)];

pub const BIND: &[S] = &[C(-0.3, 0.0, 0.45), C(0.3, 0.0, 0.45)];

pub const WEAKEN: &[S] = &[L(-0.75, -0.45, 0.0, 0.15), L(0.0, 0.15, 0.75, -0.45), L(-0.35, 0.3, 0.0, 0.6), L(0.0, 0.6, 0.35, 0.3)];

pub const MOVE: &[S] = &[
    L(-0.9, -0.25, -0.5, -0.25),
    L(-0.9, 0.25, -0.5, 0.25),
    L(-0.35, 0.0, 0.85, 0.0),
    L(0.55, -0.3, 0.85, 0.0),
    L(0.55, 0.3, 0.85, 0.0),
];

pub const REVEAL: &[S] = &[C(0.0, -0.45, 0.28), L(-0.15, -0.2, -0.32, 0.8), L(0.15, -0.2, 0.32, 0.8), L(-0.32, 0.8, 0.32, 0.8)];

pub const DECEIVE: &[S] = &[A(0.554, 0.0, 0.854, 220.4, 99.2), A(-0.554, 0.0, 0.854, 40.4, 99.2), D(-0.8, 0.0, 0.08), D(0.8, 0.0, 0.08)];

pub const CALL: &[S] = &[D(-0.65, -0.6, 0.08), L(-0.1, 0.85, -0.1, -0.25), A(0.22, -0.25, 0.32, 270.0, 180.0), L(0.54, -0.25, 0.54, 0.1)];

pub const CHANGE: &[S] = &[
    A(0.0, 0.0, 0.62, 330.0, 150.0),
    L(0.818, 0.184, 0.537, 0.31),
    L(0.506, 0.004, 0.537, 0.31),
    A(0.0, 0.0, 0.62, 150.0, 150.0),
    L(-0.818, -0.184, -0.537, -0.31),
    L(-0.506, -0.004, -0.537, -0.31),
];

pub const BANISH: &[S] = &[L(-0.75, -0.75, 0.75, 0.75), L(0.75, -0.75, -0.75, 0.75)];

// The band runes, in the cartouches of the innermost ring: how long a spell holds.

pub const DURATION: &[S] = &[L(-0.5, -0.7, 0.5, -0.7), L(-0.5, 0.7, 0.5, 0.7), L(-0.38, -0.7, 0.38, 0.7), L(0.38, -0.7, -0.38, 0.7)];

pub const CONCENTRATION: &[S] = &[C(0.0, 0.0, 0.62), D(0.0, 0.0, 0.2)];

pub const RITUAL: &[S] = &[A(0.0, 0.0, 0.62, 135.0, 270.0), D(0.05, 0.0, 0.16)];

/// What the cartouches of the other rings hold: a diamond.
pub const DIAMOND: &[S] = &[L(0.0, -0.7, 0.7, 0.0), L(0.7, 0.0, 0.0, 0.7), L(0.0, 0.7, -0.7, 0.0), L(-0.7, 0.0, 0.0, -0.7), D(0.0, 0.0, 0.3)];

/// What a supporting circle holds: a dot in a ring.
pub const SUPPORT: &[S] = &[C(0.0, 0.0, 0.55), D(0.0, 0.0, 0.25)];

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [&[S]; 41] = [
        PROJECTION, NEGATION, ANIMATION, DIVINATION, ALTERATION, WARDS, CONJURATION, TRANSFORMATION, ILLUSIONISM, MEDICINE, FIRE, ICE, LIGHTNING, AIR,
        EARTH, WATER, LIGHT, SHARPNESS, EMPTY, RAY, TOUCH, SELF, CONE, LINE, SPHERE, CUBE, COLUMN, WALL, AURA, HEAL, PROTECT, BIND, WEAKEN, MOVE, REVEAL,
        DECEIVE, CALL, CHANGE, BANISH, DURATION, CONCENTRATION,
    ];

    /// Every point a stroke passes stays in the rune's box (with a little room for arcs' ends).
    #[test]
    fn every_rune_stays_in_its_box() {
        let inside = |x: f64, y: f64| x.abs() <= 1.0 && y.abs() <= 1.0;
        for (i, g) in ALL.iter().chain([RITUAL, DIAMOND, SUPPORT].iter()).enumerate() {
            for s in g.iter() {
                match *s {
                    L(x0, y0, x1, y1) => assert!(inside(x0, y0) && inside(x1, y1), "rune {i}: {s:?}"),
                    A(x, y, r, start, sweep) => {
                        for k in 0..=16 {
                            let a = (start + sweep * k as f64 / 16.0).to_radians();
                            let (px, py) = (x + r * a.sin(), y - r * a.cos());
                            assert!(px.abs() <= 1.0 && py.abs() <= 1.0, "rune {i}: {s:?} at {k}");
                        }
                    }
                    C(x, y, r) | D(x, y, r) => assert!(x.abs() + r <= 1.0 && y.abs() + r <= 1.0, "rune {i}: {s:?}"),
                }
            }
        }
    }

    #[test]
    fn stars_come_from_level_three() {
        assert_eq!(Disc::Projection.figure(2).k, 1);
        assert_eq!(Disc::Projection.figure(3), Figure { n: 6, k: 2, turn: 0.0 });
        assert_eq!(Disc::Conjuration.figure(9).k, 3);
        assert_eq!(Disc::Wards.figure(6), Figure { n: 4, k: 1, turn: 45.0 });
    }
}
