//! A mana circle as the Kreislehre builds it, in layers read from the inside out: the core seal
//! with its aspect rune, the core ring, the effect circles on the diagonals, the form layer with
//! the discipline's figure and the form capsules, the storage rings between the layers, and the
//! boundary around it all. What a circle has grows with its level:
//!
//! - level 1-2: the figure as a polygon, degree marks, a filled core ring, a double boundary;
//! - level 3-5: the figure as a star, the saw-tooth ring outside, filled boundary segments;
//! - level 6-8: the battlement band in the middle, an inner frame, supporting circles;
//! - level 9: the pearl string right around the core.
//!
//! Every part can be drawn partly (`Reveal`), every layer turned (`Turns`), so the scenes can
//! build a circle any way they like. Its units are pixels at zoom 1, the boundary `r` from the
//! middle.

use alloc::vec::Vec;

use super::pen::{Mask, P, PI, Pen, S, TAU, at, pop, seg, wrap};
use super::runes::{self, Disc, Figure};

/// Where the form capsules stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Gathered at the front (a directed spell).
    Front,
    /// Evenly all around, this many.
    Round(usize),
    /// Facing each other, left and right (a spell joining two sides).
    Sides,
}

/// One spell's circle.
#[derive(Clone, Copy, Debug)]
pub struct Spell {
    pub level: u8,
    pub disc: Disc,
    pub aspect: &'static [S],
    pub form: &'static [S],
    pub place: Place,
    /// The first on the lower diagonals, a second on the upper ones.
    pub effects: &'static [&'static [S]],
    /// In the cartouches of the innermost ring.
    pub band: Option<&'static [S]>,
}

// Radii, as shares of the boundary.
pub const KERN0: f64 = 0.2;
pub const KERN1: f64 = 0.245;
pub const PERL0: f64 = 0.29;
pub const PERL1: f64 = 0.355;
pub const WIRK: f64 = 0.45;
pub const WIRK_R: f64 = 0.068;
pub const INNER: f64 = 0.53;
pub const ZIN0: f64 = 0.585;
pub const ZIN1: f64 = 0.655;
pub const FIG: f64 = 0.8;
pub const CAP_R: f64 = 0.072;
pub const STUETZ_R: f64 = 0.045;
pub const GRAD0: f64 = 0.85;
pub const GRAD1: f64 = 0.88;
pub const SAW0: f64 = 0.895;
pub const SAW1: f64 = 0.955;
pub const B_IN: f64 = 0.968;
/// The light duration ring of a low spell with a duration.
pub const LIGHT0: f64 = 0.905;
pub const LIGHT1: f64 = 0.945;

/// How much of each part is drawn, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reveal {
    pub seal: f64,
    pub aspect: f64,
    pub kern: f64,
    pub perl: f64,
    pub wirk: f64,
    pub inner: f64,
    pub zinnen: f64,
    pub figure: f64,
    pub stuetz: f64,
    pub capsules: f64,
    pub grad: f64,
    pub saw: f64,
    pub bands: f64,
    pub boundary: f64,
}

impl Reveal {
    pub const NONE: Reveal = Reveal {
        seal: 0.0,
        aspect: 0.0,
        kern: 0.0,
        perl: 0.0,
        wirk: 0.0,
        inner: 0.0,
        zinnen: 0.0,
        figure: 0.0,
        stuetz: 0.0,
        capsules: 0.0,
        grad: 0.0,
        saw: 0.0,
        bands: 0.0,
        boundary: 0.0,
    };
    #[cfg(test)]
    pub const ALL: Reveal = Reveal {
        seal: 1.0,
        aspect: 1.0,
        kern: 1.0,
        perl: 1.0,
        wirk: 1.0,
        inner: 1.0,
        zinnen: 1.0,
        figure: 1.0,
        stuetz: 1.0,
        capsules: 1.0,
        grad: 1.0,
        saw: 1.0,
        bands: 1.0,
        boundary: 1.0,
    };

    /// A circle drawn the way a student draws one, `p` of the way: from the seal outwards, the
    /// boundary last.
    pub fn staged(p: f64) -> Reveal {
        Reveal {
            seal: seg(p, 0.0, 0.12),
            aspect: seg(p, 0.08, 0.18),
            kern: seg(p, 0.12, 0.24),
            perl: seg(p, 0.2, 0.32),
            wirk: seg(p, 0.26, 0.38),
            inner: seg(p, 0.32, 0.46),
            zinnen: seg(p, 0.4, 0.52),
            figure: seg(p, 0.46, 0.62),
            stuetz: seg(p, 0.58, 0.66),
            capsules: seg(p, 0.6, 0.74),
            grad: seg(p, 0.7, 0.8),
            saw: seg(p, 0.76, 0.9),
            bands: seg(p, 0.88, 0.96),
            boundary: seg(p, 0.86, 1.0),
        }
    }
}

/// How far each layer is turned (radians, clockwise).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Turns {
    /// The figure and its supporting circles.
    pub figure: f64,
    /// The inner frame (it turns against the figure).
    pub inner: f64,
    /// The storage rings, each the other way round than its neighbour.
    pub rings: f64,
    /// The core seal.
    pub core: f64,
}

impl Spell {
    pub fn figure(&self) -> Figure {
        self.disc.figure(self.level)
    }

    /// The cartouches per ring: as many as the figure has corners (twice as many for fewer than
    /// four).
    pub fn carts(&self) -> usize {
        let n = self.figure().n;
        if n < 4 { 2 * n } else { n }
    }

    pub fn capsule_angles(&self) -> Vec<f64> {
        match self.place {
            Place::Front => [-40.0f64, 0.0, 40.0].iter().map(|d| d.to_radians()).collect(),
            Place::Round(n) => (0..n).map(|i| TAU * i as f64 / n as f64).collect(),
            Place::Sides => [PI / 2.0, 1.5 * PI].to_vec(),
        }
    }

    /// The effect circles: angle and rune.
    pub fn effect_angles(&self) -> Vec<(f64, &'static [S])> {
        let mut out = Vec::new();
        for (i, rune) in self.effects.iter().enumerate().take(2) {
            let (a, b) = if i == 0 { (135.0f64, 225.0f64) } else { (45.0, 315.0) };
            out.push((a.to_radians(), *rune));
            out.push((b.to_radians(), *rune));
        }
        out
    }

    /// Low circles have room to spare: their core and capsules are drawn bigger.
    fn roomy(&self) -> f64 {
        match self.level {
            0..=2 => 1.4,
            3..=5 => 1.2,
            _ => 1.0,
        }
    }
    pub fn kern0(&self) -> f64 {
        KERN0 * self.roomy()
    }
    pub fn kern1(&self) -> f64 {
        KERN1 * self.roomy()
    }
    pub fn cap_r(&self) -> f64 {
        CAP_R * self.roomy()
    }
    pub fn wirk_r(&self) -> f64 {
        WIRK_R * self.roomy()
    }

    pub fn has_saw(&self) -> bool {
        self.level >= 3
    }
    pub fn has_zinnen(&self) -> bool {
        self.level >= 6
    }
    pub fn has_perl(&self) -> bool {
        self.level >= 9
    }
    pub fn has_light_ring(&self) -> bool {
        self.band.is_some() && self.level < 3
    }

    /// The innermost ring, which holds the band runes.
    fn band_ring(&self) -> Ring {
        if self.has_perl() {
            Ring::Perl
        } else if self.has_zinnen() {
            Ring::Zinnen
        } else if self.has_saw() {
            Ring::Saw
        } else {
            Ring::Light
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ring {
    Light,
    Perl,
    Zinnen,
    Saw,
}

const O: P = (0.0, 0.0);

/// The whole circle, as far as `rv` says, its boundary `r` from the middle.
pub fn draw(pen: &mut Pen, s: &Spell, r: f64, rv: &Reveal, t: &Turns) {
    // Behind everything: the lines of the figures and the spokes.
    figure_lines(pen, &s.figure(), FIG * r, t.figure, rv.figure, 1.0);
    if s.level >= 6 {
        let f = s.figure();
        let half = PI / f.n as f64;
        figure_lines(pen, &f, INNER * r, -t.inner + half, rv.inner, 1.0);
    }
    spokes(pen, s, r, rv.capsules);
    wirk_lines(pen, s, r, rv.wirk, t.core);
    grad(pen, s, r, rv.grad, t.figure);

    // The rings, each covering what lies behind it.
    if s.has_saw() {
        saw(pen, s, r, rv.saw, t.rings, rv.bands);
    }
    if s.has_zinnen() {
        zinnen(pen, s, r, rv.zinnen, -0.7 * t.rings, rv.bands);
    }
    if s.has_perl() {
        perl(pen, s, PERL0 * r, PERL1 * r, rv.perl, 1.3 * t.rings, Ring::Perl, rv.bands);
    }
    if s.has_light_ring() {
        perl(pen, s, LIGHT0 * r, LIGHT1 * r, rv.perl, t.rings, Ring::Light, rv.bands);
    }

    wirk_circles(pen, s, r, rv.wirk, t.core);
    if s.level >= 6 {
        stuetz(pen, s, r, rv.stuetz, t.figure);
    }
    capsules(pen, s, r, rv.capsules);
    kern(pen, s, r, rv.kern, -t.rings);
    seal(pen, s, r, rv.seal, rv.aspect, t.core);
    let p = rv.boundary;
    pen.with(false, pen.share, pen.mask, |pen| boundary(pen, s, r, seg(p, 0.0, 0.7), seg(p, 0.15, 0.85), seg(p, 0.3, 1.0)));
}

/// The corners of a figure `rad` from the middle.
pub fn corners(f: &Figure, rad: f64, turn: f64) -> Vec<P> {
    (0..f.n).map(|i| at(O, turn + f.turn.to_radians() + TAU * i as f64 / f.n as f64, rad)).collect()
}

/// A figure's lines, `p` of them, in the order a pen would draw them.
pub fn figure_lines(pen: &mut Pen, f: &Figure, rad: f64, turn: f64, p: f64, w: f64) {
    if p <= 0.0 {
        return;
    }
    let c = corners(f, rad, turn);
    let mut order = Vec::new();
    let mut seen = alloc::vec![false; f.n];
    for start in 0..f.n {
        if seen[start] {
            continue;
        }
        let mut v = start;
        loop {
            seen[v] = true;
            let w = (v + f.k) % f.n;
            order.push((v, w));
            v = w;
            if v == start {
                break;
            }
        }
    }
    let done = p * order.len() as f64;
    for (i, &(a, b)) in order.iter().enumerate() {
        let q = (done - i as f64).clamp(0.0, 1.0);
        if q <= 0.0 {
            break;
        }
        pen.line(c[a], c[b], q, w);
    }
}

/// Where the tip of a figure being drawn `p` of the way is (for a spark on it).
pub fn figure_tip(f: &Figure, rad: f64, turn: f64, p: f64) -> P {
    let c = corners(f, rad, turn);
    let edges = f.n;
    let done = (p.clamp(0.0, 1.0) * edges as f64).min(edges as f64 - 1e-9);
    let i = done as usize;
    // Follow the same walk as `figure_lines` (good enough for stars of one stroke and polygons).
    let mut v = 0;
    let mut start = 0;
    let mut seen = alloc::vec![false; f.n];
    for _ in 0..i {
        seen[v] = true;
        v = (v + f.k) % f.n;
        if v == start {
            start = (0..f.n).find(|&j| !seen[j]).unwrap_or(0);
            v = start;
        }
    }
    let a = c[v];
    let b = c[(v + f.k) % f.n];
    let q = done - i as f64;
    (a.0 + (b.0 - a.0) * q, a.1 + (b.1 - a.1) * q)
}

/// The spokes from the core ring to the form capsules.
fn spokes(pen: &mut Pen, s: &Spell, r: f64, p: f64) {
    let angles = s.capsule_angles();
    let n = angles.len();
    for (i, &a) in angles.iter().enumerate() {
        let q = stagger(p, i, n);
        pen.line(at(O, a, s.kern1() * r), at(O, a, (FIG - s.cap_r()) * r), seg(q, 0.0, 0.5), 1.0);
    }
}

/// The form capsules: each holds the form rune, its tip pointing outwards.
fn capsules(pen: &mut Pen, s: &Spell, r: f64, p: f64) {
    let angles = s.capsule_angles();
    let n = angles.len();
    for (i, &a) in angles.iter().enumerate() {
        let q = seg(stagger(p, i, n), 0.4, 1.0);
        medallion(pen, at(O, a, FIG * r), s.cap_r() * r, s.form, a, q, s.level >= 6);
    }
}

/// `p` for the `i`th of `n` things that come one after the other but overlapping.
pub fn stagger(p: f64, i: usize, n: usize) -> f64 {
    if n <= 1 {
        return p;
    }
    let lead = 0.4 * i as f64 / (n - 1) as f64;
    seg(p, lead, lead + 0.6)
}

fn wirk_lines(pen: &mut Pen, s: &Spell, r: f64, p: f64, turn: f64) {
    for (a, _) in s.effect_angles() {
        pen.line(at(O, a + turn, s.kern1() * r), at(O, a + turn, (WIRK - s.wirk_r()) * r), seg(p, 0.0, 0.5), 1.0);
    }
}

fn wirk_circles(pen: &mut Pen, s: &Spell, r: f64, p: f64, turn: f64) {
    for (a, rune) in s.effect_angles() {
        medallion(pen, at(O, a + turn, WIRK * r), s.wirk_r() * r, rune, 0.0, seg(p, 0.4, 1.0), false);
    }
}

/// The supporting circles on the figure's corners (where no form capsule stands).
fn stuetz(pen: &mut Pen, s: &Spell, r: f64, p: f64, turn: f64) {
    let c = corners(&s.figure(), FIG * r, turn);
    let caps = s.capsule_angles();
    let n = c.len();
    for (i, &at) in c.iter().enumerate() {
        let a = super::pen::angle_of(at.0, at.1);
        if off_carts(&caps, a) < 0.2 {
            continue;
        }
        medallion(pen, at, STUETZ_R * r, runes::SUPPORT, 0.0, stagger(p, i, n), false);
    }
}

/// A small closed circle holding a rune (turned to `angle`), popping in as `p` grows.
pub fn medallion(pen: &mut Pen, c: P, rad: f64, rune: &[S], angle: f64, p: f64, double: bool) {
    let k = pop(p);
    if k <= 0.0 {
        return;
    }
    let rr = rad * k;
    pen.hole(c, rr + 0.5);
    pen.circle(c, rr, 1.0);
    if double {
        pen.circle(c, rr * 0.8, 1.0);
    }
    pen.glyph(rune, c, rr * if double { 0.52 } else { 0.62 }, angle, seg(p, 0.3, 1.0), 1.0);
}

/// The degree marks at the edge of the form layer.
fn grad(pen: &mut Pen, s: &Spell, r: f64, p: f64, turn: f64) {
    if s.level < 1 || p <= 0.0 {
        return;
    }
    pen.arc(O, GRAD1 * r, 0.0, TAU * p, 1.0);
    let n = 72;
    for i in 0..n {
        if (i as f64) >= p * n as f64 {
            break;
        }
        let a = turn + TAU * i as f64 / n as f64;
        let inner = if i % 6 == 0 { GRAD0 } else { GRAD1 - 0.014 };
        pen.line(at(O, a, inner * r), at(O, a, GRAD1 * r), 1.0, 1.0);
    }
}

/// The angles of the cartouches of a ring; neighbouring rings stand half a step apart.
fn cart_angles(s: &Spell, ring: Ring, turn: f64) -> Vec<f64> {
    let n = s.carts();
    let offset = match ring {
        Ring::Saw | Ring::Perl | Ring::Light => 0.5,
        Ring::Zinnen => 0.0,
    };
    (0..n).map(|i| turn + TAU * (i as f64 + offset) / n as f64).collect()
}

/// How far (radians) angle `a` is from the nearest cartouche.
fn off_carts(carts: &[f64], a: f64) -> f64 {
    carts
        .iter()
        .map(|&c| {
            let d = wrap(a - c);
            d.min(TAU - d)
        })
        .fold(TAU, f64::min)
}

/// A ring's cartouches: the band runes if it is the innermost ring, else diamonds.
#[allow(clippy::too_many_arguments)]
fn cartouches(pen: &mut Pen, s: &Spell, ring: Ring, rad: f64, size: f64, turn: f64, p: f64, bands: f64) {
    let carts = cart_angles(s, ring, turn);
    let n = carts.len();
    let band = if ring == s.band_ring() { s.band } else { None };
    for (i, &a) in carts.iter().enumerate() {
        let q = seg(p * n as f64 - i as f64, 0.0, 1.0);
        if q <= 0.0 {
            continue;
        }
        let c = at(O, a, rad);
        match band {
            Some(rune) => {
                medallion(pen, c, size, &[], 0.0, q, false);
                pen.glyph(rune, c, size * 0.62, 0.0, stagger(bands, i, n), 1.0);
            }
            None => medallion(pen, c, size, runes::DIAMOND, a, q, false),
        }
    }
}

/// The saw-tooth ring: big filled teeth and small open ones in turn, pointing out.
fn saw(pen: &mut Pen, s: &Spell, r: f64, p: f64, turn: f64, bands: f64) {
    if p <= 0.0 {
        return;
    }
    let (r0, r1) = (SAW0 * r, SAW1 * r);
    let carts = cart_angles(s, Ring::Saw, turn);
    let size = 0.048 * r;
    let gap = (size + 2.0) / ((r0 + r1) / 2.0);
    let n = 64;
    let shown = p * n as f64;
    // Clear the band first, as far as it is drawn.
    pen.ring(O, r0, r1, |a| (a <= TAU * p).then_some(false));
    pen.arc(O, r0, 0.0, TAU * p, 1.0);
    for i in 0..n {
        if i as f64 >= shown {
            break;
        }
        let a = turn + TAU * (i as f64 + 0.5) / n as f64;
        let half = TAU / n as f64 * 0.48;
        if off_carts(&carts, a) < gap + half {
            continue;
        }
        if i % 2 == 0 {
            pen.tri(at(O, a - half, r0), at(O, a + half, r0), at(O, a, r1));
        } else {
            let tip = at(O, a, r0 + (r1 - r0) * 0.55);
            pen.line(at(O, a - half * 0.8, r0), tip, 1.0, 1.0);
            pen.line(at(O, a + half * 0.8, r0), tip, 1.0, 1.0);
        }
    }
    cartouches(pen, s, Ring::Saw, (r0 + r1) / 2.0, size, turn, p, bands);
}

/// The battlement band: a wall of merlons between two lines, every other one filled.
fn zinnen(pen: &mut Pen, s: &Spell, r: f64, p: f64, turn: f64, bands: f64) {
    if p <= 0.0 {
        return;
    }
    let (r0, r1) = (ZIN0 * r, ZIN1 * r);
    let carts = cart_angles(s, Ring::Zinnen, turn);
    let size = 0.05 * r;
    let gap = (size + 1.5) / ((r0 + r1) / 2.0);
    let n = 72;
    let slot = TAU / n as f64;
    let (m0, m1) = (r0 + 0.012 * r, r1 - 0.012 * r);
    pen.ring(O, r0, r1, |a| {
        if a > TAU * p {
            return None;
        }
        let rel = wrap(a - turn) / slot;
        let i = rel as usize;
        let filled = i.is_multiple_of(2) && rel - i as f64 > 0.18 && rel - (i as f64) < 0.82 && off_carts(&carts, turn + (i as f64 + 0.5) * slot) > gap;
        Some(filled)
    });
    // The filled merlons do not reach the lines: clear their ends again.
    pen.ring(O, r0, m0, |a| (a <= TAU * p).then_some(false));
    pen.ring(O, m1, r1, |a| (a <= TAU * p).then_some(false));
    pen.arc(O, r0, 0.0, TAU * p, 1.0);
    pen.arc(O, r1, 0.0, TAU * p, 1.0);
    // The open merlons: two sides and a top.
    for i in (1..n).step_by(2) {
        let a0 = turn + (i as f64 + 0.18) * slot;
        let a1 = turn + (i as f64 + 0.82) * slot;
        if wrap(a1) > TAU * p || off_carts(&carts, turn + (i as f64 + 0.5) * slot) <= gap {
            continue;
        }
        pen.line(at(O, a0, m0), at(O, a0, m1), 1.0, 1.0);
        pen.line(at(O, a1, m0), at(O, a1, m1), 1.0, 1.0);
        pen.arc(O, m1, a0, a1 - a0, 1.0);
    }
    cartouches(pen, s, Ring::Zinnen, (r0 + r1) / 2.0, size, turn, p, bands);
}

/// The pearl string: filled and open pearls in turn with fine strokes between, between two thin
/// lines (also the light duration ring of a low spell).
#[allow(clippy::too_many_arguments)]
fn perl(pen: &mut Pen, s: &Spell, r0: f64, r1: f64, p: f64, turn: f64, ring: Ring, bands: f64) {
    if p <= 0.0 {
        return;
    }
    let carts = cart_angles(s, ring, turn);
    let mid = (r0 + r1) / 2.0;
    let size = (r1 - r0) * 0.75;
    let gap = (size + 2.0) / mid;
    pen.ring(O, r0, r1, |a| (a <= TAU * p).then_some(false));
    pen.arc(O, r0, 0.0, TAU * p, 1.0);
    pen.arc(O, r1, 0.0, TAU * p, 1.0);
    let n = ((TAU * mid / 9.0) as usize).max(12);
    let bead = (r1 - r0) * 0.22;
    for i in 0..n {
        if i as f64 >= p * n as f64 {
            break;
        }
        let a = turn + TAU * (i as f64 + 0.5) / n as f64;
        if off_carts(&carts, a) < gap {
            continue;
        }
        let c = at(O, a, mid);
        match i % 3 {
            0 => pen.disc(c, bead),
            1 => pen.circle(c, bead, 1.0),
            _ => pen.line(at(O, a, r0 + (r1 - r0) * 0.2), at(O, a, r1 - (r1 - r0) * 0.2), 1.0, 1.0),
        }
    }
    cartouches(pen, s, ring, mid, size, turn, p, bands);
}

/// The core ring around the seal: from level 1 with filled segments.
fn kern(pen: &mut Pen, s: &Spell, r: f64, p: f64, turn: f64) {
    if p <= 0.0 {
        return;
    }
    let (r0, r1) = (s.kern0() * r, s.kern1() * r);
    if s.level >= 1 {
        let n = 20;
        pen.ring(O, r0, r1, |a| {
            if a > TAU * p {
                return None;
            }
            let i = (wrap(a - turn) / (TAU / n as f64)) as usize;
            Some(i.is_multiple_of(2))
        });
        pen.arc(O, r0, 0.0, TAU * p, 1.0);
    }
    pen.arc(O, r1, 0.0, TAU * p, 1.0);
}

/// The core seal and the aspect rune in its window.
pub fn seal(pen: &mut Pen, s: &Spell, r: f64, p: f64, aspect: f64, turn: f64) {
    seal_of(pen, s.disc, s.aspect, s.kern0() * r, p, aspect, turn, true);
}

/// A discipline's seal with an aspect, filling a disc of radius `rad` (`hole`: on a dark disc
/// that covers what is under it).
#[allow(clippy::too_many_arguments)]
pub fn seal_of(pen: &mut Pen, disc: Disc, aspect: &[S], rad: f64, p: f64, q: f64, turn: f64, hole: bool) {
    if p <= 0.0 {
        return;
    }
    if hole {
        pen.hole(O, rad);
    }
    let size = rad * 0.82;
    pen.glyph(disc.seal(), O, size, turn, p, 1.5);
    let (wx, wy, ws) = disc.window();
    let c = super::pen::View::new(O, size, turn).map((wx, wy));
    pen.glyph(aspect, c, size * ws, turn, q, 1.0);
}

/// The boundary: its outer line, from level 1 a second inside it, from level 3 filled segments
/// between them; each drawn `p` of the way round from the front.
pub fn boundary(pen: &mut Pen, s: &Spell, r: f64, outer: f64, inner: f64, segs: f64) {
    pen.arc(O, r, 0.0, TAU * outer, 1.0);
    if s.level >= 1 {
        pen.arc(O, B_IN * r, 0.0, TAU * inner, 1.0);
    }
    if s.level >= 3 && segs > 0.0 {
        let n = 48;
        pen.ring(O, B_IN * r, r, |a| (a <= TAU * segs && ((a / (TAU / n as f64)) as usize).is_multiple_of(3)).then_some(true));
    }
}

/// The boundary drawn by a mask instead (both ways from the front, say).
pub fn boundary_masked(pen: &mut Pen, s: &Spell, r: f64, mask: Mask) {
    pen.with(false, pen.share, mask, |pen| boundary(pen, s, r, 1.0, 1.0, 1.0));
}

/// The front mark: a small triangle above the boundary, a guide for beginners, not part of the
/// spell.
pub fn front_mark(pen: &mut Pen, r: f64, share: f64) {
    if share <= 0.0 {
        return;
    }
    pen.with(false, share, Mask::All, |pen| {
        let (a, b, c) = ((0.0, -r - 13.0), (-6.0, -r - 3.0), (6.0, -r - 3.0));
        pen.line(a, b, 1.0, 1.0);
        pen.line(b, c, 1.0, 1.0);
        pen.line(c, a, 1.0, 1.0);
    });
}

#[cfg(test)]
mod tests {
    use super::super::pen::{CX, CY, View, dark};
    use super::*;
    use crate::frame::Canvas;

    const NINE: Spell = Spell {
        level: 9,
        disc: Disc::Projection,
        aspect: runes::LIGHT,
        form: runes::AURA,
        place: Place::Round(6),
        effects: &[runes::BANISH, runes::CALL],
        band: Some(runes::CONCENTRATION),
    };

    fn light(f: &crate::frame::Frame) -> usize {
        f.packed().iter().map(|b| b.count_zeros() as usize).sum()
    }

    #[test]
    fn a_whole_circle_draws_and_a_bigger_level_has_more() {
        let mut lit = Vec::new();
        for level in [1u8, 3, 6, 9] {
            let mut f = dark();
            let s = Spell { level, ..NINE };
            draw(&mut Pen::new(&mut f, View::new((CX, CY), 1.0, 0.0)), &s, 130.0, &Reveal::ALL, &Turns::default());
            lit.push(light(&f));
            // Nothing outside the boundary.
            assert!(f.get(5, 5) && f.get(395, 295));
        }
        assert!(lit.windows(2).all(|w| w[0] < w[1]), "{lit:?}");
    }

    #[test]
    fn nothing_is_drawn_before_anything_is_revealed() {
        let mut f = dark();
        draw(&mut Pen::new(&mut f, View::new((CX, CY), 1.0, 0.0)), &NINE, 130.0, &Reveal::NONE, &Turns::default());
        assert_eq!(light(&f), 0);
    }

    #[test]
    fn places_follow_the_law_of_alignment() {
        let s = |place| Spell { place, ..NINE };
        assert_eq!(s(Place::Front).capsule_angles().len(), 3);
        assert_eq!(s(Place::Sides).capsule_angles(), [PI / 2.0, 1.5 * PI]);
        // The first effect on the lower diagonals, the second on the upper ones.
        let e = NINE.effect_angles();
        assert!((e[0].0 - 0.75 * PI).abs() < 1e-9 && (e[2].0 - 0.25 * PI).abs() < 1e-9);
        assert_eq!(NINE.carts(), 6);
        assert_eq!(Spell { disc: Disc::Animation, ..NINE }.carts(), 6);
    }
}
