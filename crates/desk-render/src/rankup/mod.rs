//! A new rank: the screen dissolves into the dark, a mana circle of the Kreislehre draws itself
//! (each rank its own spell and its own scene, grander the higher the rank), ignites and bursts
//! into light, and a card says "New Rank:" and the rank's name in big Cinzel letters, one letter
//! after the other, with stars twinkling around it. Everything is a function of the milliseconds
//! since the rank was reached, so the PC can draw any moment of it.

mod circle;
mod pen;
mod runes;
mod scenes;

use alloc::string::String;
use alloc::vec::Vec;

use crate::cinzel::{CINZEL_L, CINZEL_M, CINZEL_S};
use crate::frame::{Canvas, Frame, HEIGHT, WIDTH};
use crate::jsmath::{cos, sin};
use crate::text::Lang;
use crate::title::TitleFont;
use pen::{bayer, ease, px};

/// The screen before goes dark.
pub const DISSOLVE_MS: u64 = 1000;
/// The scenes play this much slower than they are written (3 / 2: half again as long).
const SLOW_NUM: u64 = 3;
const SLOW_DEN: u64 = 2;
/// One letter of the name after the other.
const LETTER_MS: u64 = 140;
/// The first letter comes this long after the light.
const FIRST_LETTER_MS: u64 = 600;

/// Why the animation plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Occasion {
    /// A new rank was reached: "New Rank:".
    NewRank,
    /// The display starts (from the second rank on): "Your Rank:", the card stays shorter.
    Start,
}

impl Occasion {
    /// How long the card stays (KEY closes it earlier).
    fn card_stays(self) -> u64 {
        match self {
            Occasion::NewRank => 20_000,
            Occasion::Start => 8_000,
        }
    }
}

const CX: i32 = WIDTH / 2;
const CY: i32 = HEIGHT / 2;
/// Farther than the middle is from a corner.
const REACH: f64 = 252.0;
const TAU: f64 = core::f64::consts::TAU;

/// When a rank's animation does what.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timing {
    /// When the card shows (light everywhere).
    pub card_at: u64,
    /// The whole animation, the card's letters included; the board gets frames quickly until then.
    pub animation_ms: u64,
    /// When the card goes.
    pub total_ms: u64,
}

/// The timing of rank `level` (its place in the ranks: 1 is the first after the start).
pub fn timing(level: usize, why: Occasion) -> Timing {
    let (length, ignite) = slowed(level);
    let card_at = DISSOLVE_MS + length + ignite;
    Timing { card_at, animation_ms: card_at + 4500, total_ms: card_at + why.card_stays() }
}

/// A rank's scene and ignition as they play (slower than written).
fn slowed(level: usize) -> (u64, u64) {
    let s = scenes::script(level);
    (s.length * SLOW_NUM / SLOW_DEN, s.ignite * SLOW_NUM / SLOW_DEN)
}

/// The frame `ms` after rank `level` (`rank` is its name) was reached or the display started;
/// `before` is what the screen showed. The higher the rank, the longer and grander the way to its
/// card.
pub fn rank_up(before: &Frame, lang: Lang, level: usize, rank: &str, ms: u64, why: Occasion) -> Frame {
    let (length, ignite_ms) = slowed(level);
    if ms < DISSOLVE_MS {
        return dissolve(before, ms as f64 / DISSOLVE_MS as f64);
    }
    let t = ms - DISSOLVE_MS;
    // The scene's own clock.
    let scene = |t: u64| t * SLOW_DEN / SLOW_NUM;
    if t < length {
        return scenes::draw(level, scene(t), 0.0);
    }
    if t < length + ignite_ms {
        let p = (t - length) as f64 / ignite_ms as f64;
        // The circle turns faster as it ignites.
        let boost = p * p * 1.5;
        let mut f = scenes::draw(level, scene(t), boost);
        ignite(&mut f, p, scene(t) as f64 * 0.0004 + boost, level);
        return f;
    }
    let heading = match why {
        Occasion::NewRank => lang.texts().new_rank,
        Occasion::Start => lang.texts().your_rank,
    };
    card(heading, level, rank, t - length - ignite_ms)
}

/// "Logos mage" -> "Logos Mage": Cinzel's capitals start each word, its small capitals follow.
pub fn title_case(name: &str) -> String {
    let mut out = String::new();
    let mut start = true;
    for c in name.chars() {
        if start {
            out.extend(c.to_uppercase());
        } else {
            out.push(c);
        }
        start = c == ' ' || c == '-';
    }
    out
}

/// The screen sinks into black, darker towards the middle first.
fn dissolve(before: &Frame, p: f64) -> Frame {
    let mut f = Frame::new();
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let (dx, dy) = ((x - CX) as f64, (y - CY) as f64);
            // 0 in the middle, 1 in the corners.
            let far = (dx * dx + dy * dy) / (REACH * REACH);
            let share = (p * 1.6 - far * 0.6).clamp(0.0, 1.0);
            f.set(x, y, before.get(x, y) || bayer(x, y, share));
        }
    }
    f
}

/// A screen line of light from `a` to `a + part * (b - a)`.
fn ray(f: &mut Frame, a: (f64, f64), b: (f64, f64), part: f64, t: i32) {
    let part = part.clamp(0.0, 1.0);
    if part <= 0.0 {
        return;
    }
    let (dx, dy) = ((b.0 - a.0) * part, (b.1 - a.1) * part);
    let n = (dx.abs().max(dy.abs()) as i32).max(1);
    for i in 0..=n {
        let s = i as f64 / n as f64;
        let (x, y) = (px(a.0 + dx * s), px(a.1 + dy * s));
        f.rect(x - t / 2, y - t / 2, t, t, false);
    }
}

/// Rays burst from the middle of the screen, then a disc of light grows over everything. Higher
/// ranks send out more rays.
fn ignite(f: &mut Frame, p: f64, spin: f64, level: usize) {
    let at = |angle: f64, r: f64| (CX as f64 + r * sin(angle), CY as f64 - r * cos(angle));
    let n = 16 + 8 * level.clamp(1, 8);
    for i in 0..n {
        let angle = -spin * 0.5 + TAU * i as f64 / n as f64;
        let long = if i % 2 == 0 { REACH } else { REACH * 0.6 };
        ray(f, at(angle, 26.0), at(angle, long), p * 2.2, if i % 2 == 0 { 3 } else { 1 });
    }
    // Its edge is dithered over `soft` pixels (compared squared: no roots needed).
    let r = REACH * ease((p - 0.4) / 0.6);
    if r > 0.0 {
        let soft = 24.0;
        let (inside, outside) = (r * r, (r + soft) * (r + soft));
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let (dx, dy) = ((x - CX) as f64, (y - CY) as f64);
                let d = dx * dx + dy * dy;
                if d < inside || (d < outside && bayer(x, y, (outside - d) / (outside - inside))) {
                    f.set(x, y, false);
                }
            }
        }
    }
}

/// A four-pointed star of light, `size` pixels from its middle to a tip.
fn star(f: &mut Frame, x: i32, y: i32, size: i32) {
    if size <= 0 {
        return;
    }
    f.rect(x - size, y, 2 * size + 1, 1, true);
    f.rect(x, y - size, 1, 2 * size + 1, true);
    if size >= 3 {
        f.rect(x - 1, y - 1, 3, 3, true);
    }
}

/// A small diamond.
fn diamond(f: &mut Frame, x: i32, y: i32, r: i32) {
    for j in -r..=r {
        let w = r - j.abs();
        f.rect(x - w, y + j, 2 * w + 1, 1, true);
    }
}

/// A small turning rosette around a corner's diamond: a ring and four dots.
fn rosette(f: &mut Frame, x: i32, y: i32, ms: u64) {
    for i in 0..48 {
        let a = TAU * i as f64 / 48.0;
        f.set(x + px(10.0 * sin(a)), y - px(10.0 * cos(a)), true);
    }
    let turn = ms as f64 * 0.0015;
    for i in 0..4 {
        let a = turn + TAU * i as f64 / 4.0;
        f.rect(x + px(14.0 * sin(a)) - 1, y - px(14.0 * cos(a)) - 1, 2, 2, true);
    }
}

/// A crown over the heading: a band, five points with a diamond on each, growing up.
fn crown(f: &mut Frame, x: i32, base: i32, grow: f64) {
    let h = px(16.0 * grow);
    if h <= 0 {
        return;
    }
    f.rect(x - 26, base, 53, 2, true);
    f.rect(x - 26, base - 4, 53, 1, true);
    for (i, dx) in [-26, -13, 0, 13, 26].into_iter().enumerate() {
        let tall = if i == 2 { h } else if i % 2 == 1 { h * 2 / 3 } else { h / 2 };
        let lo = (base - 4, x + dx.clamp(-25, 25));
        // Each point: two lines meeting at its tip.
        for (from, to) in [(lo.1 - 5, lo.1), (lo.1 + 5, lo.1)] {
            let n = tall.max(1);
            for j in 0..=n {
                f.set(from + (to - from) * j / n, lo.0 - j, true);
            }
        }
        diamond(f, lo.1, lo.0 - tall - 3, 2);
    }
}

/// The biggest size the name fits in (two lines at most), and its lines.
fn layout(name: &str) -> (&'static TitleFont, Vec<String>) {
    for font in [&CINZEL_L, &CINZEL_M] {
        let lines = font.lines(name, WIDTH - 60);
        if lines.len() <= 2 && lines.iter().all(|l| font.width(l) <= WIDTH - 60) {
            return (font, lines);
        }
    }
    (&CINZEL_M, CINZEL_M.lines(name, WIDTH - 60))
}

/// The card: "New Rank:" and the name, letter by letter, between two flourishes, with stars.
/// Higher ranks get rosettes in the corners, more stars, and the last one a crown.
fn card(heading_text: &str, level: usize, rank: &str, ms: u64) -> Frame {
    let mut f = Frame::new();
    let name = title_case(rank);
    let (font, lines) = layout(&name);

    // Borders: a double line with diamonds in the corners.
    f.frame(8, 8, WIDTH - 16, HEIGHT - 16);
    f.frame(9, 9, WIDTH - 18, HEIGHT - 18);
    f.frame(14, 14, WIDTH - 28, HEIGHT - 28);
    for (x, y) in [(14, 14), (WIDTH - 15, 14), (14, HEIGHT - 15), (WIDTH - 15, HEIGHT - 15)] {
        diamond(&mut f, x, y, 5);
        if level >= 3 {
            rosette(&mut f, x, y, ms);
        }
    }

    // The heading fades in out of the light.
    let line_h = font.cap() + 18;
    let block = CINZEL_S.cap() + 22 + line_h * lines.len() as i32 - 18;
    let top = (HEIGHT - block) / 2 - 6;
    let mut heading = Frame::new();
    CINZEL_S.draw_centered(&mut heading, heading_text, CX, top, true);
    let fade = ms as f64 / 800.0;
    for y in top - 10..top + CINZEL_S.cap() + 10 {
        for x in 0..WIDTH {
            if heading.get(x, y) && bayer(x, y, fade) {
                f.set(x, y, true);
            }
        }
    }

    // A flourish grows out from the middle under the heading, and one under the name.
    let grow = ease(ms as f64 / 900.0);
    let flourish = |f: &mut Frame, y: i32, grow: f64| {
        let half = (110.0 * grow) as i32;
        if half > 0 {
            f.rect(CX - half, y, 2 * half + 1, 1, true);
            f.rect(CX - half * 2 / 3, y + 3, 2 * (half * 2 / 3) + 1, 1, true);
            diamond(f, CX, y + 1, 4);
            if half > 100 {
                diamond(f, CX - half, y, 2);
                diamond(f, CX + half, y, 2);
            }
        }
    };
    flourish(&mut f, top + CINZEL_S.cap() + 10, grow);
    if level >= 8 {
        crown(&mut f, CX, top - 12, grow);
    }

    // The name, one letter after the other.
    let first = FIRST_LETTER_MS;
    let mut shown = (ms.saturating_sub(first) / LETTER_MS) as usize;
    let y0 = top + CINZEL_S.cap() + 26;
    for (i, l) in lines.iter().enumerate() {
        let n = l.chars().count();
        let x = CX - font.width(l) / 2;
        font.draw_part(&mut f, l, shown, x, y0 + i as i32 * line_h, true);
        // The letter that just came gets a spark on it.
        if shown > 0 && shown <= n {
            let lead = font.width(&l.chars().take(shown).collect::<String>());
            let into = ms.saturating_sub(first) % LETTER_MS;
            star(&mut f, x + lead, y0 + i as i32 * line_h + font.cap() / 2, 5 - (into * 5 / LETTER_MS) as i32);
        }
        shown = shown.saturating_sub(n);
    }
    let letters: usize = lines.iter().map(|l| l.chars().count()).sum();
    let named = first + letters as u64 * LETTER_MS;
    let bottom = y0 + line_h * lines.len() as i32 - 18 + 14;
    flourish(&mut f, bottom, ease(ms.saturating_sub(named) as f64 / 900.0));

    // Stars twinkle around the name once it is there.
    if ms > named {
        const STARS: [(i32, i32, u64); 14] = [
            (40, 52, 0), (356, 60, 700), (62, 238, 1300), (338, 232, 400), (22, 150, 1000), (378, 148, 200), (120, 30, 1600), (284, 268, 900),
            (200, 32, 1100), (196, 270, 300), (88, 120, 1500), (316, 176, 600), (52, 200, 1700), (348, 104, 800),
        ];
        let count = if level >= 6 { 14 } else if level >= 4 { 11 } else { 8 };
        for &(x, y, phase) in &STARS[..count] {
            let t = (ms - named + phase) % 1800;
            // Up to 5 pixels and back within 900 ms, then dark for 900.
            let size = if t < 900 { 5 - ((t as i32 - 450).abs() * 5 / 450) } else { 0 };
            star(&mut f, x, y, size);
        }
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ink(f: &Frame) -> usize {
        f.packed().iter().map(|b| b.count_ones() as usize).sum()
    }

    #[test]
    fn names_start_each_word_with_a_capital() {
        assert_eq!(title_case("Logos mage"), "Logos Mage");
        assert_eq!(title_case("Spirit manifestation mage"), "Spirit Manifestation Mage");
    }

    const NAMES: [&str; 9] = ["Apprentice", "Mage", "Logos mage", "Foundation mage", "Spirit manifestation mage", "Spirit unification mage", "Microcosm mage", "Oversoul mage", "Pinnacle mage"];

    #[test]
    fn the_screen_goes_dark_then_light_then_shows_the_card() {
        let before = Frame::new();
        let total = (WIDTH * HEIGHT) as usize;
        for (level, name) in NAMES.iter().enumerate().skip(1) {
            let t = timing(level, Occasion::NewRank);
            assert_eq!(ink(&rank_up(&before, Lang::En, level, name, 0, Occasion::NewRank)), 0);
            // Dark with lines of light in it, just before the light comes.
            let (length, _) = slowed(level);
            let dark = ink(&rank_up(&before, Lang::En, level, name, DISSOLVE_MS + length - 1, Occasion::NewRank));
            assert!(dark > total * 6 / 10 && dark < total, "{level}: {dark}");
            // The light has filled the screen when the card comes.
            let card = rank_up(&before, Lang::En, level, name, t.card_at + 5000, Occasion::NewRank);
            assert!(ink(&card) < total / 10, "{level}");
            assert!(ink(&card) > ink(&rank_up(&before, Lang::En, level, name, t.card_at, Occasion::NewRank)), "{level}");
        }
    }

    #[test]
    fn at_the_start_the_card_says_your_rank_and_goes_sooner() {
        let before = Frame::new();
        let (new, start) = (timing(3, Occasion::NewRank), timing(3, Occasion::Start));
        assert_eq!(new.card_at, start.card_at);
        assert!(start.total_ms < new.total_ms);
        let ms = new.card_at + 4000;
        let a = rank_up(&before, Lang::De, 3, "Foundation mage", ms, Occasion::NewRank);
        let b = rank_up(&before, Lang::De, 3, "Foundation mage", ms, Occasion::Start);
        assert_ne!(a, b);
        // The circle before the card is the same.
        let ms = DISSOLVE_MS + 2000;
        assert_eq!(rank_up(&before, Lang::De, 3, "x", ms, Occasion::NewRank), rank_up(&before, Lang::De, 3, "x", ms, Occasion::Start));
    }

    #[test]
    fn higher_ranks_take_longer() {
        for level in 2..=8 {
            assert!(timing(level, Occasion::NewRank).card_at > timing(level - 1, Occasion::NewRank).card_at, "{level}");
        }
        assert!(timing(8, Occasion::NewRank).card_at < 30_000);
    }

    #[test]
    fn every_moment_of_every_rank_draws() {
        let before = Frame::new();
        for (level, name) in NAMES.iter().enumerate().skip(1) {
            let mut ms = 0;
            while ms < timing(level, Occasion::NewRank).animation_ms {
                rank_up(&before, Lang::De, level, name, ms, Occasion::NewRank);
                ms += 170;
            }
        }
    }

    #[test]
    fn every_name_fits_on_the_card() {
        for name in &NAMES[1..] {
            let (font, lines) = layout(&title_case(name));
            assert!(lines.len() <= 2, "{name}: {lines:?}");
            assert!(lines.iter().all(|l| font.width(l) <= WIDTH - 60), "{name}: {lines:?}");
        }
        assert!(core::ptr::eq(layout("Mage").0, &CINZEL_L));
    }
}
