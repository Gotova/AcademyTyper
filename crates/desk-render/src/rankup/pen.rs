//! The pen the rank-up circles are drawn with: lines of light on black, through a view that moves,
//! turns and zooms. A circle's own units are pixels at zoom 1, x to the right, y down; angles start
//! at the top and go clockwise, the way a circle is read.

use crate::frame::{Canvas, Frame, HEIGHT, WIDTH};
use crate::jsmath::{cos, sin};

pub const TAU: f64 = core::f64::consts::TAU;
pub const PI: f64 = core::f64::consts::PI;
pub const CX: f64 = (WIDTH / 2) as f64;
pub const CY: f64 = (HEIGHT / 2) as f64;

/// A point.
pub type P = (f64, f64);

/// Square root (none without std on the board): a first guess from the bits, then Newton.
pub fn sqrt(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut g = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    for _ in 0..5 {
        g = 0.5 * (g + x / g);
    }
    g
}

/// e^x, for the sizes a zoom needs (|x| up to about 30).
pub fn exp(x: f64) -> f64 {
    let y = x / 64.0;
    let mut s = 1.0 + y * (1.0 + y / 2.0 * (1.0 + y / 3.0 * (1.0 + y / 4.0 * (1.0 + y / 5.0 * (1.0 + y / 6.0 * (1.0 + y / 7.0))))));
    for _ in 0..6 {
        s *= s;
    }
    s
}

/// The natural logarithm of a positive number.
pub fn ln(x: f64) -> f64 {
    let (mut m, mut k) = (x, 0i32);
    while m > 1.5 {
        m /= 2.0;
        k += 1;
    }
    while m < 0.75 {
        m *= 2.0;
        k -= 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let s = u * (2.0 + u2 * (2.0 / 3.0 + u2 * (2.0 / 5.0 + u2 * (2.0 / 7.0 + u2 * 2.0 / 9.0))));
    s + k as f64 * core::f64::consts::LN_2
}

/// The arc tangent of y / x, in the right quarter (-PI to PI).
pub fn atan2(y: f64, x: f64) -> f64 {
    if x == 0.0 && y == 0.0 {
        return 0.0;
    }
    let (ax, ay) = (x.abs(), y.abs());
    let z = if ax >= ay { ay / ax } else { ax / ay };
    let z2 = z * z;
    // Good to about 1e-5 for 0 <= z <= 1.
    let mut a = z * (0.999_977_26 + z2 * (-0.332_623_47 + z2 * (0.193_543_46 + z2 * (-0.116_432_87 + z2 * (0.052_653_32 + z2 * -0.011_721_20)))));
    if ay > ax {
        a = PI / 2.0 - a;
    }
    if x < 0.0 {
        a = PI - a;
    }
    if y < 0.0 { -a } else { a }
}

/// `a` brought into 0 to TAU.
pub fn wrap(a: f64) -> f64 {
    let r = a % TAU;
    if r < 0.0 { r + TAU } else { r }
}

/// The angle of (x, y) seen from the middle: 0 straight up, growing clockwise, 0 to TAU.
pub fn angle_of(x: f64, y: f64) -> f64 {
    wrap(atan2(x, -y))
}

/// The point `r` from `c` at `angle`.
pub fn at(c: P, angle: f64, r: f64) -> P {
    (c.0 + r * sin(angle), c.1 - r * cos(angle))
}

/// Smooth start and end.
pub fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Fast start, gentle end.
pub fn ease_out(t: f64) -> f64 {
    let t = 1.0 - t.clamp(0.0, 1.0);
    1.0 - t * t * t
}

/// How far `t` is from `a` to `b`, 0 to 1.
pub fn seg(t: f64, a: f64, b: f64) -> f64 {
    ((t - a) / (b - a)).clamp(0.0, 1.0)
}

/// A size popping in: it overshoots a little, then settles.
pub fn pop(q: f64) -> f64 {
    if q <= 0.0 {
        0.0
    } else if q >= 1.0 {
        1.0
    } else {
        ease(q) * (1.0 + 0.35 * sin(PI * q))
    }
}

/// The nearest whole number (no `round` without std).
pub fn px(v: f64) -> i32 {
    if v >= 0.0 { (v + 0.5) as i32 } else { (v - 0.5) as i32 }
}

/// 4 x 4 ordered dither: whether a pixel is in at `share` (0 to 1) of the area.
pub fn bayer(x: i32, y: i32, share: f64) -> bool {
    const M: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    (M[(y & 3) as usize][(x & 3) as usize] as f64) < share * 16.0
}

/// A stroke of a rune, in its own box from -1 to 1 (y down).
#[derive(Clone, Copy, Debug)]
pub enum S {
    /// A line from (x0, y0) to (x1, y1).
    L(f64, f64, f64, f64),
    /// An arc around (x, y), radius r, from `start` degrees (0: up, clockwise) over `sweep`.
    A(f64, f64, f64, f64, f64),
    /// A whole circle around (x, y), radius r.
    C(f64, f64, f64),
    /// A filled dot around (x, y), radius r.
    D(f64, f64, f64),
}

/// Which part of a circle shows while it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mask {
    All,
    /// What lies within this angle clockwise from the top.
    Sweep(f64),
    /// This much in all, half to each side of the top.
    Both(f64),
}

/// Where the view puts things: origin on the screen, zoom, turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub origin: P,
    pub zoom: f64,
    pub turn: f64,
}

impl View {
    pub const fn new(origin: P, zoom: f64, turn: f64) -> View {
        View { origin, zoom, turn }
    }

    /// A view inside this one: its origin at `c` (in this view's units), its units `scale` of
    /// this one's, turned `turn` more.
    pub fn inner(&self, c: P, scale: f64, turn: f64) -> View {
        View { origin: self.map(c), zoom: self.zoom * scale, turn: self.turn + turn }
    }

    pub fn map(&self, p: P) -> P {
        let (s, c) = (sin(self.turn), cos(self.turn));
        (self.origin.0 + self.zoom * (p.0 * c - p.1 * s), self.origin.1 + self.zoom * (p.0 * s + p.1 * c))
    }
}

/// The pen: what it draws is light (the screen is black), seen through a [`View`].
pub struct Pen<'a> {
    pub f: &'a mut Frame,
    pub view: View,
    /// Dashed lines and dithered fills: a circle not closed yet is only a sketch.
    pub sketch: bool,
    /// Only this share of the pixels lights up (for fading in and out).
    pub share: f64,
    /// Which part of the view shows, as angles around its origin (in the view's own turn).
    pub mask: Mask,
    /// Counts the pixels of a stroke, for the dashes.
    dash: u32,
}

impl<'a> Pen<'a> {
    pub fn new(f: &'a mut Frame, view: View) -> Pen<'a> {
        Pen { f, view, sketch: false, share: 1.0, mask: Mask::All, dash: 0 }
    }

    /// Draws with another view (and the same settings otherwise), then goes back.
    pub fn within<R>(&mut self, view: View, draw: impl FnOnce(&mut Pen) -> R) -> R {
        let keep = self.view;
        self.view = view;
        let r = draw(self);
        self.view = keep;
        r
    }

    /// Draws with other settings, then goes back to these.
    pub fn with<R>(&mut self, sketch: bool, share: f64, mask: Mask, draw: impl FnOnce(&mut Pen) -> R) -> R {
        let keep = (self.sketch, self.share, self.mask);
        (self.sketch, self.share, self.mask) = (sketch, share, mask);
        let r = draw(self);
        (self.sketch, self.share, self.mask) = keep;
        r
    }

    fn shown(&self, x: i32, y: i32) -> bool {
        if (0..WIDTH).contains(&x) && (0..HEIGHT).contains(&y) {
            if self.share < 1.0 && !bayer(x, y, self.share) {
                return false;
            }
            return match self.mask {
                Mask::All => true,
                Mask::Sweep(a) | Mask::Both(a) if a >= TAU => true,
                Mask::Sweep(a) | Mask::Both(a) if a <= 0.0 => false,
                Mask::Sweep(a) => self.angle(x, y) <= a,
                Mask::Both(a) => {
                    let b = self.angle(x, y);
                    b <= a / 2.0 || b >= TAU - a / 2.0
                }
            };
        }
        false
    }

    /// The angle of a screen pixel around the view's origin, in the view's turn.
    fn angle(&self, x: i32, y: i32) -> f64 {
        let (ox, oy) = self.view.origin;
        wrap(angle_of(x as f64 - ox, y as f64 - oy) - self.view.turn)
    }

    /// One pixel of light (or of dark), if it is shown.
    fn set(&mut self, x: i32, y: i32, light: bool) {
        if self.shown(x, y) {
            self.f.set(x, y, !light);
        }
    }

    /// A square of `t` pixels around (x, y) on the screen, one step of a stroke.
    fn dab(&mut self, x: f64, y: f64, t: i32) {
        self.dash += 1;
        if self.sketch && (self.dash / 3) % 2 == 1 {
            return;
        }
        let (x, y) = (px(x) - t / 2, px(y) - t / 2);
        for j in 0..t {
            for i in 0..t {
                self.set(x + i, y + j, true);
            }
        }
    }

    /// How thick a stroke of `w` units is on the screen.
    fn thickness(&self, w: f64) -> i32 {
        px(w * self.view.zoom).clamp(1, px(3.0 * w).max(1))
    }

    /// A light dot on the screen, `size` pixels across (never scaled).
    pub fn spot(&mut self, p: P, size: i32) {
        let (x, y) = self.view.map(p);
        self.dash = 0;
        let keep = self.sketch;
        self.sketch = false;
        self.dab(x, y, size.max(1));
        self.sketch = keep;
    }

    /// A line on the screen, `part` of the way from `a` to `b`, `t` pixels thick.
    fn screen_line(&mut self, a: P, b: P, part: f64, t: i32) {
        let part = part.clamp(0.0, 1.0);
        if part <= 0.0 {
            return;
        }
        let (dx, dy) = ((b.0 - a.0) * part, (b.1 - a.1) * part);
        // Lines far off the screen are skipped whole.
        let (lo_x, hi_x) = (a.0.min(a.0 + dx), a.0.max(a.0 + dx));
        let (lo_y, hi_y) = (a.1.min(a.1 + dy), a.1.max(a.1 + dy));
        if hi_x < -4.0 || lo_x > WIDTH as f64 + 4.0 || hi_y < -4.0 || lo_y > HEIGHT as f64 + 4.0 {
            return;
        }
        let n = (dx.abs().max(dy.abs()) as i32).clamp(1, 4000);
        for i in 0..=n {
            let s = i as f64 / n as f64;
            self.dab(a.0 + dx * s, a.1 + dy * s, t);
        }
    }

    /// A line `part` of the way from `a` to `b`, `w` units thick.
    pub fn line(&mut self, a: P, b: P, part: f64, w: f64) {
        self.dash = 0;
        let t = self.thickness(w);
        let (a, b) = (self.view.map(a), self.view.map(b));
        self.screen_line(a, b, part, t);
    }

    /// An arc around `c` from `start` over `sweep` (radians, clockwise), `w` units thick.
    pub fn arc(&mut self, c: P, r: f64, start: f64, sweep: f64, w: f64) {
        self.dash = 0;
        if r <= 0.0 || sweep == 0.0 {
            return;
        }
        let t = self.thickness(w);
        let rs = r * self.view.zoom;
        // Off the screen whole: nothing to do.
        let (sx, sy) = self.view.map(c);
        if sx + rs < -4.0 || sx - rs > WIDTH as f64 + 4.0 || sy + rs < -4.0 || sy - rs > HEIGHT as f64 + 4.0 {
            return;
        }
        let n = ((sweep.abs() * rs / 3.0) as i32).clamp(6, 2400);
        let mut prev = self.view.map(at(c, start, r));
        for i in 1..=n {
            let p = self.view.map(at(c, start + sweep * i as f64 / n as f64, r));
            let keep = self.dash;
            self.screen_line(prev, p, 1.0, t);
            // The joint is not a step of its own.
            self.dash = keep + (self.dash - keep).saturating_sub(1);
            prev = p;
        }
    }

    pub fn circle(&mut self, c: P, r: f64, w: f64) {
        self.arc(c, r, 0.0, TAU, w);
    }

    /// Paints the ring between `r0` and `r1` around `c`, pixel by pixel, as `paint` says given
    /// the angle (in the view's units): `Some(true)` light, `Some(false)` dark, `None` untouched.
    pub fn ring(&mut self, c: P, r0: f64, r1: f64, paint: impl Fn(f64) -> Option<bool>) {
        let (cx, cy) = self.view.map(c);
        let (a, b) = (r0 * self.view.zoom, r1 * self.view.zoom);
        if b <= 0.0 || cx + b < 0.0 || cx - b > WIDTH as f64 || cy + b < 0.0 || cy - b > HEIGHT as f64 {
            return;
        }
        let x0 = ((cx - b) as i32 - 1).max(0);
        let x1 = ((cx + b) as i32 + 1).min(WIDTH - 1);
        let y0 = ((cy - b) as i32 - 1).max(0);
        let y1 = ((cy + b) as i32 + 1).min(HEIGHT - 1);
        let (a2, b2) = (a * a, b * b);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (dx, dy) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
                let d = dx * dx + dy * dy;
                if d < a2 || d > b2 {
                    continue;
                }
                match paint(wrap(angle_of(dx, dy) - self.view.turn)) {
                    Some(true) => {
                        if self.shown(x, y) && (!self.sketch || (x + y) % 2 == 0) {
                            self.f.set(x, y, false);
                        }
                    }
                    Some(false) if self.shown(x, y) => self.f.set(x, y, true),
                    _ => {}
                }
            }
        }
    }

    /// A dark disc: whatever was drawn under it is gone.
    pub fn hole(&mut self, c: P, r: f64) {
        let keep = self.share;
        self.share = 1.0;
        self.ring(c, 0.0, r, |_| Some(false));
        self.share = keep;
    }

    /// A disc of light.
    pub fn disc(&mut self, c: P, r: f64) {
        if r * self.view.zoom < 0.8 {
            self.spot(c, 1);
        } else {
            self.ring(c, 0.0, r, |_| Some(true));
        }
    }

    /// A filled triangle of light.
    pub fn tri(&mut self, a: P, b: P, c: P) {
        let (a, b, c) = (self.view.map(a), self.view.map(b), self.view.map(c));
        let x0 = (a.0.min(b.0).min(c.0) as i32).max(0);
        let x1 = (a.0.max(b.0).max(c.0) as i32 + 1).min(WIDTH - 1);
        let y0 = (a.1.min(b.1).min(c.1) as i32).max(0);
        let y1 = (a.1.max(b.1).max(c.1) as i32 + 1).min(HEIGHT - 1);
        let edge = |p: P, q: P, x: f64, y: f64| (q.0 - p.0) * (y - p.1) - (q.1 - p.1) * (x - p.0);
        let area = edge(a, b, c.0, c.1);
        if area == 0.0 {
            return;
        }
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
                let (e0, e1, e2) = (edge(a, b, fx, fy), edge(b, c, fx, fy), edge(c, a, fx, fy));
                let inside = if area > 0.0 { e0 >= 0.0 && e1 >= 0.0 && e2 >= 0.0 } else { e0 <= 0.0 && e1 <= 0.0 && e2 <= 0.0 };
                if inside && (!self.sketch || (x + y) % 2 == 0) {
                    self.set(x, y, true);
                }
            }
        }
    }

    /// A rune: its strokes in the box of `size` units around `c`, its top turned to `angle`;
    /// `part` of its strokes are drawn, one after the other.
    pub fn glyph(&mut self, g: &[S], c: P, size: f64, angle: f64, part: f64, w: f64) {
        let part = part.clamp(0.0, 1.0);
        if part <= 0.0 || g.is_empty() {
            return;
        }
        let (s, co) = (sin(angle), cos(angle));
        let to = |x: f64, y: f64| (c.0 + size * (x * co - y * s), c.1 + size * (x * s + y * co));
        let done = part * g.len() as f64;
        for (i, stroke) in g.iter().enumerate() {
            let q = (done - i as f64).clamp(0.0, 1.0);
            if q <= 0.0 {
                break;
            }
            match *stroke {
                S::L(x0, y0, x1, y1) => self.line(to(x0, y0), to(x1, y1), q, w),
                S::A(x, y, r, start, sweep) => {
                    self.arc(to(x, y), r * size, start.to_radians() + angle, sweep.to_radians() * q, w)
                }
                S::C(x, y, r) => self.arc(to(x, y), r * size, angle, TAU * q, w),
                S::D(x, y, r) => {
                    if q >= 1.0 {
                        self.disc(to(x, y), (r * size).max(0.5));
                    }
                }
            }
        }
    }

    /// A small four-pointed star of light at `p`, `size` pixels to a tip (the quill's spark).
    pub fn spark(&mut self, p: P, size: i32) {
        if size <= 0 {
            return;
        }
        let (x, y) = self.view.map(p);
        let (x, y) = (px(x), px(y));
        for i in -size..=size {
            self.f.set(x + i, y, false);
            self.f.set(x, y + i, false);
        }
        if size >= 3 {
            for j in -1..=1 {
                for i in -1..=1 {
                    self.f.set(x + i, y + j, false);
                }
            }
        }
    }
}

/// A black frame to draw on.
pub fn dark() -> Frame {
    let mut f = Frame::new();
    f.rect(0, 0, WIDTH, HEIGHT, true);
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_math_without_std_is_close_enough() {
        for x in [0.01, 0.5, 2.0, 10.0, 12345.0] {
            assert!((sqrt(x) - x.sqrt()).abs() < 1e-9 * x.sqrt().max(1.0), "sqrt {x}");
            assert!((ln(x) - x.ln()).abs() < 1e-9, "ln {x}");
        }
        for x in [-5.0, -0.3, 0.0, 1.0, 5.5] {
            assert!((exp(x) / x.exp() - 1.0).abs() < 1e-6, "exp {x}");
        }
        for (y, x) in [(1.0, 2.0), (-3.0, 0.5), (0.2, -4.0), (-1.0, -1.0), (5.0, 0.0), (0.0, -2.0)] {
            assert!((atan2(y, x) - f64::atan2(y, x)).abs() < 2e-5, "atan2 {y} {x}");
        }
    }

    #[test]
    fn angles_start_at_the_top_and_go_clockwise() {
        assert!(angle_of(0.0, -1.0).abs() < 1e-9);
        assert!((angle_of(1.0, 0.0) - PI / 2.0).abs() < 1e-4);
        assert!((angle_of(0.0, 1.0) - PI).abs() < 1e-4);
        assert!((angle_of(-1.0, 0.0) - 1.5 * PI).abs() < 1e-4);
        let p = at((0.0, 0.0), PI / 2.0, 10.0);
        assert!((p.0 - 10.0).abs() < 1e-9 && p.1.abs() < 1e-9);
    }

    #[test]
    fn a_view_turns_clockwise_and_nests() {
        let v = View::new((CX, CY), 2.0, PI / 2.0);
        let (x, y) = v.map((0.0, -10.0));
        assert!((x - (CX + 20.0)).abs() < 1e-9 && (y - CY).abs() < 1e-9);
        let w = View::new((CX, CY), 1.0, 0.0).inner((50.0, 0.0), 0.5, 0.0);
        let (x, y) = w.map((10.0, 0.0));
        assert!((x - (CX + 55.0)).abs() < 1e-9 && (y - CY).abs() < 1e-9);
    }

    #[test]
    fn a_sweep_shows_only_what_it_passed() {
        let mut f = dark();
        {
            let mut pen = Pen::new(&mut f, View::new((CX, CY), 1.0, 0.0));
            pen.mask = Mask::Sweep(PI / 2.0);
            pen.circle((0.0, 0.0), 50.0, 1.0);
        }
        // Light (no ink) top right, none on the left.
        let lit = |x: i32, y: i32| (-1..=1).any(|j| (-1..=1).any(|i| !f.get(x + i, y + j)));
        assert!(lit(CX as i32 + 40, CY as i32 - 30));
        assert!(!lit(CX as i32 - 50, CY as i32));
    }
}
