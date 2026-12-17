//! Each rank's own way to its card: a mana circle of the Kreislehre, of a higher order and drawn
//! more grandly the higher the rank, each in a scene of its own.
//!
//! 1. Mage: a beginner's circle (Conjuration, level 1). The front mark is drawn first as a guide;
//!    the quill draws seal, ring, capsules, octagon and degree marks as a sketch; the boundary
//!    closes, everything turns solid, and the guide fades.
//! 2. Logos: Divination, level 2. An eye opens big in the dark; the view pulls back while a
//!    reading beam turns once round and the circle appears where it passes.
//! 3. Foundation: Alteration, level 3. The boundary is laid in five heavy arcs, the saw teeth
//!    run round, the pentagon is struck in stroke by stroke, the walls slide in from the sides,
//!    and the seal drops into the middle.
//! 4. Spirit manifestation: Animation, level 4. The seal whirls itself into being, lightning
//!    strikes its window, and capsules and effect circles fly in like spirits on spirals.
//! 5. Spirit unification: Transformation, level 5. Two small circles draw themselves apart,
//!    drift together until they overlap, and rise as the linked circles of a main circle that
//!    grows out of where they met.
//! 6. Microcosm: Wards, level 6. A whole small circle draws itself, then the view falls back and
//!    it turns out to sit in a supporting circle of a great one, which builds around it.
//! 7. Oversoul: Illusionism, level 8. Layer by layer descends from above, huge and with two
//!    false echoes, and settles; then the whole circle splits into illusions and joins again.
//! 8. Pinnacle: Projection, level 9. The seals of all ten disciplines circle in the dark; nine
//!    fade, Projection's comes to the middle, and the greatest circle is built around it from the
//!    pearl string out while the view pulls back. As a sketch, until its boundary closes.

use super::circle::{self, FIG, Place, Reveal, Spell, Turns};
use super::pen::{CX, CY, Mask, P, PI, Pen, TAU, View, at, dark, ease, ease_out, exp, ln, pop, seg};
use super::runes::{self, Disc};
use crate::frame::Frame;
use crate::jsmath::{cos, sin};

/// How long a rank's circle takes before it ignites, and the ignition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Script {
    pub length: u64,
    pub ignite: u64,
}

pub fn script(level: usize) -> Script {
    const S: [(u64, u64); 9] = [
        (2800, 700),
        (2800, 700),
        (3800, 800),
        (5200, 900),
        (6400, 900),
        (7600, 1000),
        (9000, 1100),
        (10600, 1200),
        (13800, 1300),
    ];
    let (length, ignite) = S[level.min(8)];
    Script { length, ignite }
}

/// Rank `level`'s scene `t` ms in; `boost` turns its layers faster as it ignites.
pub fn draw(level: usize, t: u64, boost: f64) -> Frame {
    let mut f = dark();
    let t = t as f64;
    match level.clamp(1, 8) {
        1 => mage(&mut f, t, boost),
        2 => logos(&mut f, t, boost),
        3 => foundation(&mut f, t, boost),
        4 => manifestation(&mut f, t, boost),
        5 => unification(&mut f, t, boost),
        6 => microcosm(&mut f, t, boost),
        7 => oversoul(&mut f, t, boost),
        _ => pinnacle(&mut f, t, boost),
    }
    f
}

/// The spell each rank draws.
#[cfg(test)]
fn spell(level: usize) -> &'static Spell {
    match level.clamp(1, 8) {
        1 => &MAGE,
        2 => &LOGOS,
        3 => &FOUNDATION,
        4 => &MANIFESTATION,
        5 => &UNIFICATION,
        6 => &MICROCOSM,
        7 => &OVERSOUL,
        _ => &PINNACLE,
    }
}

const MAGE: Spell = Spell {
    level: 1,
    disc: Disc::Conjuration,
    aspect: runes::EMPTY,
    form: runes::RAY,
    place: Place::Front,
    effects: &[],
    band: None,
};

const LOGOS: Spell = Spell {
    level: 2,
    disc: Disc::Divination,
    aspect: runes::LIGHT,
    form: runes::SPHERE,
    place: Place::Round(4),
    effects: &[runes::REVEAL],
    band: Some(runes::CONCENTRATION),
};

const FOUNDATION: Spell = Spell {
    level: 3,
    disc: Disc::Alteration,
    aspect: runes::EARTH,
    form: runes::WALL,
    place: Place::Sides,
    effects: &[runes::CHANGE],
    band: None,
};

const MANIFESTATION: Spell = Spell {
    level: 4,
    disc: Disc::Animation,
    aspect: runes::LIGHTNING,
    form: runes::LINE,
    place: Place::Front,
    effects: &[runes::MOVE],
    band: Some(runes::DURATION),
};

const UNIFICATION: Spell = Spell {
    level: 5,
    disc: Disc::Transformation,
    aspect: runes::WATER,
    form: runes::TOUCH,
    place: Place::Sides,
    effects: &[runes::BIND, runes::HEAL],
    band: Some(runes::CONCENTRATION),
};

/// The small circles linked to the unification's main circle.
const LINKED: Spell = Spell {
    level: 1,
    disc: Disc::Transformation,
    aspect: runes::WATER,
    form: runes::SPHERE,
    place: Place::Round(0),
    effects: &[],
    band: None,
};

const MICROCOSM: Spell = Spell {
    level: 6,
    disc: Disc::Wards,
    aspect: runes::ICE,
    form: runes::CUBE,
    place: Place::Round(4),
    effects: &[runes::PROTECT],
    band: Some(runes::DURATION),
};

const OVERSOUL: Spell = Spell {
    level: 8,
    disc: Disc::Illusionism,
    aspect: runes::AIR,
    form: runes::COLUMN,
    place: Place::Round(4),
    effects: &[runes::DECEIVE, runes::WEAKEN],
    band: Some(runes::RITUAL),
};

const PINNACLE: Spell = Spell {
    level: 9,
    disc: Disc::Projection,
    aspect: runes::LIGHT,
    form: runes::AURA,
    place: Place::Round(3),
    effects: &[runes::BANISH, runes::CALL],
    band: Some(runes::CONCENTRATION),
};

const C: P = (CX, CY);
const O: P = (0.0, 0.0);

fn lerp(a: P, b: P, k: f64) -> P {
    (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)
}

/// A pen looking at the screen's middle.
fn middle(f: &mut Frame, zoom: f64) -> Pen<'_> {
    Pen::new(f, View::new(C, zoom, 0.0))
}

/// The ring of light a closing boundary sends out.
fn shock(pen: &mut Pen, r: f64, q: f64) {
    if q <= 0.0 || q >= 1.0 {
        return;
    }
    pen.with(false, 1.0 - q, Mask::All, |pen| {
        pen.circle(O, r * (1.0 + 0.45 * ease_out(q)), 2.0);
        pen.circle(O, r * (1.0 + 0.25 * ease_out(q)), 1.0);
    });
}

/// The spark on a boundary being drawn `p` of the way (as `circle::boundary` draws its outer
/// line).
fn boundary_spark(pen: &mut Pen, r: f64, p: f64) {
    let q = seg(p, 0.0, 0.7);
    if q > 0.0 && q < 1.0 {
        pen.spark(at(O, TAU * q, r), 4);
    }
}

/// Where the screen shakes to after heavy blows (each at a time, with a strength).
fn shake(t: f64, hits: &[(f64, f64)]) -> P {
    let (mut x, mut y) = (0.0, 0.0);
    for &(at, amp) in hits {
        if t >= at {
            let d = t - at;
            let k = amp * exp(-d / 90.0);
            x += k * sin(d * 0.13 + at);
            y += k * cos(d * 0.11 + at * 0.7);
        }
    }
    (x, y)
}

/// Rank 1: a beginner draws a circle, the guide first, the boundary last.
fn mage(f: &mut Frame, t: f64, boost: f64) {
    let s = &MAGE;
    let r = 100.0;
    let closed_at = 2450.0;
    let closed = t >= closed_at;
    let spin = (t - closed_at).max(0.0) * 0.0002 + boost;
    let rv = Reveal {
        seal: seg(t, 150.0, 650.0),
        aspect: seg(t, 550.0, 800.0),
        kern: seg(t, 650.0, 950.0),
        capsules: seg(t, 850.0, 1450.0),
        figure: seg(t, 1150.0, 1750.0),
        grad: seg(t, 1550.0, 1950.0),
        boundary: seg(t, 1850.0, closed_at),
        ..Reveal::NONE
    };
    let turns = Turns { figure: spin, rings: spin, ..Turns::default() };
    let mut pen = middle(f, 1.0);
    circle::front_mark(&mut pen, r, seg(t, 0.0, 300.0) * (1.0 - seg(t, closed_at, closed_at + 450.0)));
    pen.sketch = !closed;
    circle::draw(&mut pen, s, r, &rv, &turns);
    pen.sketch = false;
    // The quill's spark, where it draws.
    if rv.figure > 0.0 && rv.figure < 1.0 {
        let tip = circle::figure_tip(&s.figure(), FIG * r, spin, rv.figure);
        pen.spark(tip, 3);
    }
    boundary_spark(&mut pen, r, rv.boundary);
    shock(&mut pen, r, seg(t, closed_at, closed_at + 500.0));
}

/// An eye, `open` of the way, with the aspect rune in its iris; `glance` moves the iris.
fn eye(pen: &mut Pen, rad: f64, open: f64, glance: f64, aspect: f64) {
    if open <= 0.0 {
        return;
    }
    pen.hole(O, rad);
    let size = rad * 0.82;
    let n = 24;
    for side in [-1.0, 1.0] {
        let lid = |i: usize| {
            let x = -0.9 + 1.8 * i as f64 / n as f64;
            let k = x / 0.9;
            (size * x, side * size * 0.5 * (1.0 - k * k) * open)
        };
        for i in 0..n {
            pen.line(lid(i), lid(i + 1), 1.0, 1.5);
        }
    }
    let iris = 0.3 * seg(open, 0.45, 1.0);
    if iris > 0.0 {
        let c = (size * 0.18 * glance, 0.0);
        pen.circle(c, size * iris, 1.5);
        pen.glyph(runes::LIGHT, c, size * iris * 0.7, 0.0, aspect, 1.0);
    }
    let lashes = seg(open, 0.8, 1.0);
    for (x0, y0, x1, y1) in [(0.0, -0.58, 0.0, -0.86), (-0.32, -0.52, -0.48, -0.78), (0.32, -0.52, 0.48, -0.78)] {
        pen.line((size * x0, size * y0), (size * x1, size * y1), lashes, 1.5);
    }
}

/// Rank 2: an eye opens and reads the circle into being.
fn logos(f: &mut Frame, t: f64, boost: f64) {
    let s = &LOGOS;
    let r = 108.0;
    let zoom = 1.0 + 1.6 * (1.0 - ease(seg(t, 900.0, 2300.0)));
    let (read0, read1) = (1100.0, 2700.0);
    let sweep = seg(t, read0, read1) * TAU;
    let spin = (t - read1).max(0.0) * 0.00025 + boost;
    let turns = Turns { figure: spin, rings: -spin, ..Turns::default() };
    let mut pen = middle(f, zoom);
    if t >= read0 {
        let rv = Reveal { kern: 1.0, wirk: 1.0, figure: 1.0, capsules: 1.0, grad: 1.0, perl: 1.0, bands: seg(t, 3100.0, 3600.0), ..Reveal::NONE };
        pen.with(false, 1.0, Mask::Sweep(sweep), |pen| circle::draw(pen, s, r, &rv, &turns));
    }
    let b = seg(t, 2500.0, 3200.0);
    circle::boundary(&mut pen, s, r, seg(b, 0.0, 0.7), seg(b, 0.15, 0.85), seg(b, 0.3, 1.0));
    boundary_spark(&mut pen, r, b);
    // The reading beam, with a fading trail.
    if t > read0 && t < read1 {
        for k in 0..8 {
            let a = sweep - k as f64 * 0.045;
            if a < 0.0 {
                break;
            }
            pen.with(false, 1.0 - k as f64 / 8.0, Mask::All, |pen| {
                pen.line(at(O, a, s.kern1() * r), at(O, a, r), 1.0, if k == 0 { 2.0 } else { 1.0 });
            });
        }
    }
    let glance = if t > 3200.0 { sin((t - 3200.0) * 0.006) } else { 0.0 };
    eye(&mut pen, s.kern0() * r, ease(seg(t, 100.0, 900.0)), glance, seg(t, 800.0, 1100.0));
}

/// Rank 3: the foundation is laid with heavy blows.
fn foundation(f: &mut Frame, t: f64, boost: f64) {
    let s = &FOUNDATION;
    let r = 116.0;
    const HITS: [(f64, f64); 11] = [
        (200.0, 3.0),
        (420.0, 3.0),
        (640.0, 3.0),
        (860.0, 3.0),
        (1080.0, 3.0),
        (3000.0, 2.0),
        (3180.0, 2.0),
        (3360.0, 2.0),
        (3540.0, 2.0),
        (3720.0, 2.0),
        (4700.0, 5.0),
    ];
    let (dx, dy) = shake(t, &HITS);
    let mut pen = Pen::new(f, View::new((CX + dx, CY + dy), 1.0, 0.0));
    let spin = boost;
    let turns = Turns { figure: spin, rings: spin, ..Turns::default() };
    let stroke = |k: f64| seg(t, 2950.0 + 180.0 * k, 3050.0 + 180.0 * k);
    let rv = Reveal {
        saw: seg(t, 1700.0, 2800.0),
        figure: (stroke(0.0) + stroke(1.0) + stroke(2.0) + stroke(3.0) + stroke(4.0)) / 5.0,
        grad: seg(t, 3700.0, 4100.0),
        wirk: seg(t, 4250.0, 4650.0),
        kern: seg(t, 4700.0, 4950.0),
        ..Reveal::NONE
    };
    circle::draw(&mut pen, s, r, &rv, &turns);

    // The boundary, laid in five arcs, each raising dust.
    let laid = HITS[..5].iter().filter(|h| t >= h.0).count();
    circle::boundary(&mut pen, s, r, laid as f64 / 5.0, laid as f64 / 5.0, seg(t, 1300.0, 1800.0));
    for (k, h) in HITS[..laid].iter().enumerate() {
        let q = seg(t, h.0, h.0 + 450.0);
        if q < 1.0 {
            pen.with(true, 1.0 - q, Mask::All, |pen| {
                pen.arc(O, r * (1.0 + 0.1 * ease_out(q)), TAU * k as f64 / 5.0, TAU / 5.0, 1.0);
            });
        }
    }

    // The walls slide in from the sides, then the spokes reach them.
    for (i, a) in s.capsule_angles().into_iter().enumerate() {
        let start = 3900.0 + 140.0 * i as f64;
        if t < start {
            continue;
        }
        let q = ease_out(seg(t, start, start + 500.0));
        pen.line(at(O, a, s.kern1() * r), at(O, a, (FIG - s.cap_r()) * r), seg(t, 4450.0, 4700.0), 1.0);
        circle::medallion(&mut pen, at(O, a, 330.0 + (FIG * r - 330.0) * q), s.cap_r() * r, s.form, a, 1.0, false);
    }

    // The seal drops into the middle; dust flies where it lands.
    if t >= 4450.0 {
        let q = seg(t, 4450.0, 4700.0);
        let k = 1.0 + 2.4 * (1.0 - q * q);
        let view = pen.view.inner(O, k, 0.0);
        let landed = q >= 1.0;
        let rad = s.kern0() * r;
        pen.within(view, |pen| circle::seal_of(pen, s.disc, s.aspect, rad, 1.0, seg(t, 4850.0, 5150.0), spin, landed));
        let d = seg(t, 4700.0, 5150.0);
        if d > 0.0 && d < 1.0 {
            pen.with(true, 1.0 - d, Mask::All, |pen| pen.circle(O, s.kern1() * r * (1.0 + 1.6 * ease_out(d)), 1.0));
        }
    }
}

/// A jagged lightning bolt from `from` to `to`.
fn bolt(pen: &mut Pen, from: P, to: P, seed: f64) {
    let n = 9;
    let mut prev = from;
    for i in 1..=n {
        let k = i as f64 / n as f64;
        let side = if i == n { 0.0 } else { 14.0 * sin(seed + i as f64 * 2.7) };
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let len = super::pen::sqrt(dx * dx + dy * dy).max(1.0);
        let p = (from.0 + dx * k - dy / len * side, from.1 + dy * k + dx / len * side);
        pen.line(prev, p, 1.0, 2.0);
        prev = p;
    }
}

/// Rank 4: the circle comes alive.
fn manifestation(f: &mut Frame, t: f64, boost: f64) {
    let s = &MANIFESTATION;
    let r = 122.0;
    let alive = (t - 5200.0).max(0.0) * 0.0005 + boost;
    let strike = 760.0;
    let turns = Turns { figure: alive, rings: -0.6 * alive, core: 4.0 * (1.0 - ease_out(seg(t, 0.0, 1400.0))), ..Turns::default() };
    let rv = Reveal {
        seal: seg(t, 0.0, 500.0),
        aspect: if t >= strike { 1.0 } else { 0.0 },
        kern: seg(t, strike, strike + 350.0),
        saw: seg(t, 3300.0, 4400.0),
        grad: seg(t, 4400.0, 5000.0),
        bands: seg(t, 5200.0, 5800.0),
        ..Reveal::NONE
    };
    let mut pen = middle(f, 1.0);

    // The triangle whirls in and settles.
    let q = seg(t, 1900.0, 3300.0);
    if q > 0.0 {
        let rest = 1.0 - ease_out(q);
        let view = pen.view.inner(O, 1.0 + 0.8 * rest, 5.0 * rest * rest);
        pen.within(view, |pen| circle::figure_lines(pen, &s.figure(), FIG * r, alive, seg(q, 0.0, 0.4), 1.0));
    }
    circle::draw(&mut pen, s, r, &rv, &turns);
    let b = seg(t, 4400.0, 5200.0);
    if b > 0.0 {
        circle::boundary_masked(&mut pen, s, r, Mask::Both(TAU * b));
        if b < 1.0 {
            pen.spark(at(O, PI * b, r), 4);
            pen.spark(at(O, -PI * b, r), 4);
        }
    }

    // The spirits: capsules and effect circles fly in on spirals, trailing light.
    let mut spirits: alloc::vec::Vec<(f64, f64, &[super::pen::S], f64, f64)> = alloc::vec::Vec::new();
    for a in s.capsule_angles() {
        spirits.push((a, FIG * r, s.form, a, s.cap_r() * r));
    }
    for (a, rune) in s.effect_angles() {
        spirits.push((a, circle::WIRK * r, rune, 0.0, s.wirk_r() * r));
    }
    let spokes = seg(t, 3000.0, 3400.0);
    for &(a, _, _, _, size) in &spirits[..3] {
        pen.line(at(O, a, s.kern1() * r), at(O, a, FIG * r - size), spokes, 1.0);
    }
    for &(a, _, _, _, size) in &spirits[3..] {
        pen.line(at(O, a, s.kern1() * r), at(O, a, circle::WIRK * r - size), spokes, 1.0);
    }
    for (i, &(a, rad, rune, angle, size)) in spirits.iter().enumerate() {
        let start = 1000.0 + 300.0 * i as f64;
        let u = seg(t, start, start + 1300.0);
        if u <= 0.0 {
            continue;
        }
        let pos = |u: f64| {
            let e = ease_out(u);
            at(O, a + (1.0 - e) * 2.6, rad + (290.0 - rad) * (1.0 - e))
        };
        if u < 1.0 {
            for k in 1..=8 {
                let uk = u - k as f64 * 0.025;
                if uk > 0.0 {
                    pen.with(false, 1.0 - k as f64 / 9.0, Mask::All, |pen| pen.spot(pos(uk), if k < 3 { 2 } else { 1 }));
                }
            }
        }
        circle::medallion(&mut pen, pos(u), size, rune, angle, 1.0, false);
    }

    // The lightning strikes the seal's window.
    if (600.0..1000.0).contains(&t) && (t < strike || ((t - strike) / 45.0) as i32 % 2 == 0) {
        let k = seg(t, 600.0, strike);
        let top = (40.0, -170.0);
        let end = lerp(top, (0.0, -s.kern0() * r * 0.2), k);
        bolt(&mut pen, top, end, (t / 90.0) as i32 as f64);
    }
    let flash = seg(t, strike, strike + 250.0);
    if flash > 0.0 && flash < 1.0 {
        pen.with(false, 0.25 * (1.0 - flash), Mask::All, |pen| pen.disc(O, 260.0));
    }
}

/// Rank 5: two circles become one.
fn unification(f: &mut Frame, t: f64, boost: f64) {
    let main_at: P = (CX, 178.0);
    let main_r = 100.0;
    let small_r = 28.0;
    let starts = [(105.0, 150.0), (295.0, 150.0)];
    let meets = [(CX - 15.0, 150.0), (CX + 15.0, 150.0)];
    let finals = [(CX - 46.0, 42.0), (CX + 46.0, 42.0)];
    let place = |i: usize| {
        if t < 2800.0 { lerp(starts[i], meets[i], ease(seg(t, 1600.0, 2600.0))) } else { lerp(meets[i], finals[i], ease(seg(t, 2800.0, 3800.0))) }
    };
    let scale = 1.0 + 1.0 * (1.0 - ease(seg(t, 1600.0, 3800.0)));
    let mut pen = Pen::new(f, View::new(O, 1.0, 0.0));

    // The main circle grows out of where they met.
    let grow = ease(seg(t, 2800.0, 3800.0));
    if grow > 0.0 {
        let c = lerp((CX, 150.0), main_at, grow);
        let spin = (t - 6800.0).max(0.0) * 0.0003 + boost;
        let mut rv = Reveal::staged(seg(t, 3800.0, 6300.0));
        rv.boundary = 1.0;
        let turns = Turns { figure: spin, rings: spin, core: 0.0, inner: 0.0 };
        pen.within(View::new(c, grow, 0.0), |pen| circle::draw(pen, &UNIFICATION, main_r, &rv, &turns));
        // The links: double lines down to the boundary, an arc between the small circles.
        for &l in &finals {
            let (dx, dy) = (main_at.0 - l.0, main_at.1 - l.1);
            let len = super::pen::sqrt(dx * dx + dy * dy);
            let (ux, uy) = (dx / len, dy / len);
            for side in [-2.5, 2.5] {
                let a = (l.0 + ux * small_r - uy * side, l.1 + uy * small_r + ux * side);
                let b = (main_at.0 - ux * main_r - uy * side, main_at.1 - uy * main_r + ux * side);
                pen.line(a, b, seg(t, 6000.0, 6500.0), 1.0);
            }
        }
        let reach = {
            let (dx, dy) = (finals[0].0 - main_at.0, finals[0].1 - main_at.1);
            super::pen::sqrt(dx * dx + dy * dy)
        };
        let from = super::pen::angle_of(finals[0].0 - main_at.0, finals[0].1 - main_at.1);
        let to = super::pen::angle_of(finals[1].0 - main_at.0, finals[1].1 - main_at.1);
        let span = super::pen::wrap(to - from);
        pen.within(View::new(main_at, 1.0, 0.0), |pen| pen.arc(O, reach, from, span * seg(t, 6300.0, 6800.0), 1.0));
    }

    // Where they overlap the binding shows; light breaks out when they part.
    let bind = seg(t, 2300.0, 2800.0);
    if bind > 0.0 && t < 3100.0 {
        pen.within(View::new((CX, 150.0), 1.0, 0.0), |pen| {
            pen.with(false, 1.0 - seg(t, 2800.0, 3100.0), Mask::All, |pen| pen.glyph(runes::BIND, O, 22.0 * pop(bind), 0.0, 1.0, 1.0));
        });
    }
    let burst = seg(t, 2750.0, 3400.0);
    if burst > 0.0 && burst < 1.0 {
        pen.within(View::new((CX, 150.0), 1.0, 0.0), |pen| shock(pen, 60.0, burst));
    }

    // The two small circles: each a whole spell of its own, turning against the other.
    for i in 0..2 {
        let side = if i == 0 { 1.0 } else { -1.0 };
        let spin = side * t * 0.0006 + boost;
        let rv = Reveal::staged(seg(t, 150.0 * i as f64, 1500.0 + 150.0 * i as f64));
        let turns = Turns { figure: spin, rings: -spin, ..Turns::default() };
        pen.within(View::new(place(i), scale, 0.0), |pen| circle::draw(pen, &LINKED, small_r, &rv, &turns));
    }
}

/// Rank 6: a small circle turns out to sit inside a great one.
fn microcosm(f: &mut Frame, t: f64, boost: f64) {
    let s = &MICROCOSM;
    let r = 132.0;
    let support = 0.1 * r;
    let mini = 0.85 * support / r;
    let deep = 1.0 / mini;
    let u = ease(seg(t, 2400.0, 6400.0));
    let zoom = exp(ln(deep) * (1.0 - u));
    let corners = circle::corners(&s.figure(), FIG * r, 0.0);
    let q = corners[0];
    // The small circle starts in the middle of the screen and glides to its place as the view
    // pulls back: the view is centred on `focus`.
    let held = 1.0 - u;
    let k = 1.0 - (1.0 - held) / zoom;
    let focus = (q.0 * k, q.1 * k);
    let mut pen = Pen::new(f, View::new((CX - zoom * focus.0, CY - zoom * focus.1), zoom, 0.0));
    let closed_at = 7700.0;
    let closed = t >= closed_at;
    let spin = (t - 6400.0).max(0.0) * 0.0004 + boost;
    let rv = Reveal {
        figure: seg(u, 0.0, 0.3),
        zinnen: seg(u, 0.25, 0.55),
        inner: seg(u, 0.35, 0.6),
        wirk: seg(u, 0.45, 0.65),
        kern: seg(u, 0.5, 0.7),
        seal: seg(u, 0.5, 0.72),
        aspect: seg(u, 0.6, 0.8),
        capsules: seg(u, 0.6, 0.85),
        grad: seg(u, 0.7, 0.9),
        saw: seg(u, 0.75, 1.0),
        bands: seg(t, closed_at, closed_at + 700.0),
        ..Reveal::NONE
    };
    let turns = Turns { inner: spin, rings: 0.5 * spin, ..Turns::default() };
    pen.sketch = !closed;
    circle::draw(&mut pen, s, r, &rv, &turns);
    pen.sketch = false;
    let b = seg(t, 6500.0, closed_at);
    circle::boundary(&mut pen, s, r, seg(b, 0.0, 0.7), seg(b, 0.15, 0.85), seg(b, 0.3, 1.0));
    boundary_spark(&mut pen, r, b);
    shock(&mut pen, r, seg(t, closed_at, closed_at + 600.0));

    // The supporting circles, each holding a whole small circle; the first is where it began.
    for (i, &c) in corners.iter().enumerate() {
        let start = if i == 0 { -400.0 } else { 2300.0 + 500.0 * i as f64 };
        let k = pop(seg(t, start, start + 350.0));
        if k <= 0.0 {
            continue;
        }
        pen.hole(c, support * k + 0.5);
        pen.circle(c, support * k, 1.0);
        let rv = Reveal::staged(seg(t, start + 500.0, start + 2600.0));
        let spin = t * 0.0003 * if i % 2 == 0 { 1.0 } else { -1.0 };
        let turns = Turns { figure: spin, inner: spin, rings: spin, core: 0.0 };
        let view = pen.view.inner(c, mini * k, 0.0);
        pen.within(view, |pen| circle::draw(pen, s, r, &rv, &turns));
    }
}

/// The parts of the oversoul's layers, from the core out.
fn layer(rv: &mut Reveal, i: usize, v: f64) {
    match i {
        0 => {
            rv.seal = v;
            rv.aspect = v;
            rv.kern = v;
        }
        1 => rv.wirk = v,
        2 => rv.inner = v,
        3 => rv.zinnen = v,
        4 => {
            rv.figure = v;
            rv.stuetz = v;
        }
        5 => rv.capsules = v,
        6 => {
            rv.grad = v;
            rv.saw = v;
        }
        _ => rv.boundary = v,
    }
}

/// Rank 7: layer after layer descends, and the circle deceives the eye.
fn oversoul(f: &mut Frame, t: f64, boost: f64) {
    let s = &OVERSOUL;
    let r = 136.0;
    let landed = 8200.0;
    let wind = seg(t, 9600.0, 10600.0);
    let spin = wind * wind * 1.5 + boost;
    let turns = Turns { figure: 0.4 * spin, inner: spin, rings: 1.2 * spin, core: 0.0 };
    let mut pen = middle(f, 1.0);

    let mut settled = Reveal::NONE;
    let mut falling = alloc::vec::Vec::new();
    for i in 0..8 {
        let q = seg(t, 1000.0 * i as f64, 1000.0 * i as f64 + 1200.0);
        if q >= 1.0 {
            layer(&mut settled, i, 1.0);
        } else if q > 0.0 {
            falling.push((i, q));
        }
    }
    settled.bands = seg(t, landed, landed + 600.0);

    // The deception: false copies of the whole circle circle round it and join it again.
    let lie = seg(t, landed, 9600.0);
    if lie > 0.0 && lie < 1.0 {
        let d = 12.0 * sin(PI * lie);
        for k in 0..3 {
            let c = at(O, lie * TAU + TAU * k as f64 / 3.0, d);
            let view = pen.view.inner(c, 1.0, 0.0);
            pen.with(true, 0.4, Mask::All, |pen| pen.within(view, |pen| circle::draw(pen, s, r, &settled, &turns)));
        }
    }
    circle::draw(&mut pen, s, r, &settled, &turns);

    for (i, q) in falling {
        let rest = 1.0 - ease_out(q);
        let k = 1.0 + 3.0 * rest * rest;
        let turn = rest * 1.6 * if i % 2 == 0 { 1.0 } else { -1.0 };
        let mut rv = Reveal::NONE;
        layer(&mut rv, i, 1.0);
        // Two false echoes, turned away, joining it as it lands.
        for g in [-1.0, 1.0] {
            let view = pen.view.inner(O, k * (1.0 + 0.08 * rest), turn + g * 0.35 * rest);
            pen.with(true, 0.3 * rest, Mask::All, |pen| pen.within(view, |pen| circle::draw(pen, s, r, &rv, &turns)));
        }
        let view = pen.view.inner(O, k, turn);
        pen.with(false, 0.2 + 0.8 * seg(q, 0.0, 0.5), Mask::All, |pen| pen.within(view, |pen| circle::draw(pen, s, r, &rv, &turns)));
    }
}

/// Rank 8: all disciplines, one seal, the greatest circle.
fn pinnacle(f: &mut Frame, t: f64, boost: f64) {
    let s = &PINNACLE;
    let r = 140.0;
    let core_zoom = 3.0;

    // The seals of the ten disciplines circle in the dark; nine fade, one comes to the middle.
    if t < 3000.0 {
        let mut pen = middle(f, 1.0);
        let spin = t * 0.0003;
        let leave = seg(t, 2200.0, 3000.0);
        for (i, &d) in Disc::ALL.iter().enumerate().rev() {
            let appear = seg(t, 150.0 * i as f64, 150.0 * i as f64 + 500.0);
            if appear <= 0.0 {
                continue;
            }
            let a = spin * (1.0 + 2.0 * leave * leave) + TAU * i as f64 / 10.0;
            if i == 0 {
                let go = ease(leave);
                let c = lerp(at(O, a, 100.0), O, go);
                let rad = 19.0 + (s.kern0() * r * core_zoom - 19.0) * go;
                pen.within(View::new((CX + c.0, CY + c.1), 1.0, 0.0), |pen| {
                    circle::seal_of(pen, d, &[], rad, appear, 0.0, 0.0, true);
                    pen.with(false, 1.0 - go, Mask::All, |pen| pen.circle(O, rad + 2.0, 1.0));
                });
            } else {
                let fade = 1.0 - seg(t, 2200.0, 2900.0);
                if fade <= 0.0 {
                    continue;
                }
                let c = at(O, a, 100.0 - 60.0 * ease(leave));
                pen.within(View::new((CX + c.0, CY + c.1), 1.0, 0.0), |pen| {
                    pen.with(false, fade, Mask::All, |pen| {
                        circle::seal_of(pen, d, &[], 19.0, appear, 0.0, 0.0, true);
                        pen.circle(O, 21.0, 1.0);
                    });
                });
            }
        }
        return;
    }

    // From the core out, as the view pulls back.
    let zoom = core_zoom - (core_zoom - 1.0) * ease(seg(t, 5000.0, 10000.0));
    let mut pen = middle(f, zoom);
    let closed_at = 11500.0;
    let closed = t >= closed_at;
    let wind = (t - 12000.0).max(0.0) / 1000.0;
    let spin = wind * wind * 0.8 + boost;
    let turns = Turns { figure: 0.5 * spin, inner: spin, rings: 1.2 * spin, core: 0.0 };
    let outer = Reveal {
        wirk: seg(t, 5000.0, 5700.0),
        inner: seg(t, 5600.0, 6500.0),
        zinnen: seg(t, 6300.0, 7300.0),
        figure: seg(t, 7100.0, 8100.0),
        stuetz: seg(t, 8000.0, 8500.0),
        capsules: seg(t, 8300.0, 9100.0),
        grad: seg(t, 8900.0, 9500.0),
        saw: seg(t, 9300.0, 10400.0),
        bands: 1.0,
        ..Reveal::NONE
    };
    pen.sketch = !closed;
    circle::draw(&mut pen, s, r, &outer, &turns);
    pen.sketch = false;
    let core = Reveal {
        seal: 1.0,
        aspect: seg(t, 3200.0, 3600.0),
        kern: seg(t, 3400.0, 3900.0),
        perl: seg(t, 3800.0, 4700.0),
        bands: seg(t, 4500.0, 5000.0),
        ..Reveal::NONE
    };
    circle::draw(&mut pen, s, r, &core, &turns);

    // The boundary closes from the front both ways; the sketch becomes the spell.
    let b = seg(t, 10400.0, closed_at);
    if b > 0.0 {
        circle::boundary_masked(&mut pen, s, r, Mask::Both(TAU * b));
        if b < 1.0 {
            pen.spark(at(O, PI * b, r), 5);
            pen.spark(at(O, -PI * b, r), 5);
        }
    }
    shock(&mut pen, r, seg(t, closed_at, closed_at + 800.0));
    let flash = seg(t, closed_at, closed_at + 400.0);
    if closed && flash < 1.0 {
        pen.with(false, 0.7 * (1.0 - flash), Mask::All, |pen| pen.disc(O, 300.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rank_draws_its_own_discipline_of_a_higher_order() {
        let mut seen = alloc::vec::Vec::new();
        for level in 1..=8 {
            let s = spell(level);
            assert!(!seen.contains(&s.disc), "{level}");
            seen.push(s.disc);
            if level > 1 {
                assert!(s.level > spell(level - 1).level, "{level}");
            }
        }
        assert_eq!(spell(8).level, 9);
    }

    #[test]
    fn longer_the_higher() {
        for level in 2..=8 {
            assert!(script(level).length > script(level - 1).length);
        }
    }
}
