//! The focus ritual on the display (decided with the user 2026-12-09, drafts in
//! art/review/ritual.html):
//!
//! - **Focus:** while the ritual runs only the writing student shows, three times as big and
//!   centred, with the time left below. No room, no word counts.
//! - **Shockwave:** when it is complete a circle spreads from the middle and inverts everything
//!   it passes; a second circle follows and uncovers the screen after the ritual.
//! - **After:** the ritual's numbers: words, words per minute and Crowns, a record if it set one,
//!   the hour minute by minute, and nine details. Shown for 10 seconds (or until KEY).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::date::DateTime;
use crate::font::Style;
use crate::fonts::{JERSEY10, SMALL};
use crate::frame::{Bitmap, Canvas, Frame, HEIGHT, WIDTH};
use crate::scene;
use crate::sprite::Sprite;
use crate::text::{Lang, hm};

const BODY: Style = JERSEY10.at(1);
const BIG: Style = JERSEY10.at(2);
const LABEL: Style = SMALL.at(1);
const COUNTDOWN: Style = JERSEY10.at(4).tabular();

/// Each wave of the shockwave takes this long, with a short pause between them.
pub const WAVE_MS: u64 = 1800;
pub const WAVE_PAUSE_MS: u64 = 500;
/// From the end of the ritual until the screen after it is fully uncovered.
pub const SHOCKWAVE_MS: u64 = 2 * WAVE_MS + WAVE_PAUSE_MS;
/// How long the screen after the ritual stays (KEY ends it sooner).
pub const AFTER_MS: u64 = 10_000;

/// Desk sprites (and their animation frames) are this wide.
const FRAME_W: i32 = scene::DESK_FRAME_W;

#[derive(Clone, Debug)]
pub struct FocusData {
    /// The character's writing animation (frames 96 wide).
    pub typing: Option<Sprite>,
    /// Animation step (about 7 a second).
    pub frame: u32,
    /// Seconds left.
    pub left: u32,
    /// Snow drifting around the character (Lilian), with the time in milliseconds.
    pub snow: Option<u64>,
}

/// The focus screen: the writing student at 3x in the middle, the time left below.
pub fn focus(d: &FocusData) -> Frame {
    let mut f = Frame::new();
    let scale = 3;
    let Some(typing) = &d.typing else {
        COUNTDOWN.draw_centered(&mut f, &mmss(d.left), 200, 130, true);
        return f;
    };
    let (x0, y0, x1, y1) = ink_box(typing);
    let (w, h) = ((x1 - x0 + 1) * scale, (y1 - y0 + 1) * scale);
    let gap = 28;
    // Student and time together, centred on the screen.
    let top = (HEIGHT - (h + gap + COUNTDOWN.cap())) / 2;
    let left = (WIDTH - w) / 2;
    let mut b = Bitmap::new(FRAME_W, typing.height);
    typing.draw_frame(&mut b, d.frame, FRAME_W, 0, 0, 1);
    f.blit(&b, x0, y0, x1 - x0 + 1, y1 - y0 + 1, left, top, scale);
    if let Some(ms) = d.snow {
        // Where the sprite's own corner lands on the screen.
        scene::snow(&mut f, left - x0 * scale, top - y0 * scale, scale, ms);
    }
    COUNTDOWN.draw_centered(&mut f, &mmss(d.left), 200, top + h + gap, true);
    f
}

/// Where the student's ink is over all animation frames (x0, y0, x1, y1), so the centred picture
/// doesn't jump between frames.
fn ink_box(typing: &Sprite) -> (i32, i32, i32, i32) {
    let mut b = Bitmap::new(FRAME_W, typing.height);
    for i in 0..(typing.width / FRAME_W).max(1) as u32 {
        typing.draw_frame(&mut b, i, FRAME_W, 0, 0, 1);
    }
    b.ink_bounds(0, 0, FRAME_W, typing.height).unwrap_or((0, 0, FRAME_W - 1, typing.height - 1))
}

/// "42:13"
fn mmss(secs: u32) -> String {
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

/// The shockwave `ms` after the ritual ended: the first circle inverts `before`, the second
/// uncovers `after`. Past [`SHOCKWAVE_MS`] it is `after`.
pub fn shockwave(before: &Frame, after: &Frame, ms: u64) -> Frame {
    // Far enough to reach the corners (the middle to a corner is 250 pixels).
    let reach = 252.0f32;
    let radius = |t: u64| (t.min(WAVE_MS) as f32 / WAVE_MS as f32) * reach;
    let first = radius(ms);
    let second = if ms > WAVE_MS + WAVE_PAUSE_MS { radius(ms - WAVE_MS - WAVE_PAUSE_MS) } else { 0.0 };
    // Compared in doubled coordinates around the middle (199.5, 149.5), squared: no roots needed.
    let (r1, r2) = (4.0 * first * first, 4.0 * second * second);
    let mut f = Frame::new();
    for y in 0..HEIGHT {
        let dy = (2 * y - (HEIGHT - 1)) as f32;
        for x in 0..WIDTH {
            let dx = (2 * x - (WIDTH - 1)) as f32;
            let d = dx * dx + dy * dy;
            let ink = if d < r2 {
                after.get(x, y)
            } else if d < r1 {
                !before.get(x, y)
            } else {
                before.get(x, y)
            };
            if ink {
                f.set(x, y, true);
            }
        }
    }
    f
}

/// A record the ritual set (compared with all rituals before it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Best {
    Words,
    BestMinute,
    LongestFlow,
}

/// What a completed ritual collected, ready to show.
#[derive(Clone, Debug, PartialEq)]
pub struct Summary {
    pub number: u32,
    /// Local start and end.
    pub start: DateTime,
    pub end: DateTime,
    pub words: u64,
    pub wpm: u32,
    pub crowns: u64,
    /// Words in each minute.
    pub per_minute: Vec<u16>,
    pub best_minute: u32,
    pub best_five: u32,
    pub keys: u64,
    pub correction_percent: u32,
    pub longest_flow_secs: u32,
    pub pauses: u32,
    pub longest_pause_secs: u32,
    pub active_secs: u32,
    pub seconds: u32,
    pub assignment_words: u64,
    pub word_length_tenths: u32,
    /// "DORM ROOM" (game names stay English, as in the app).
    pub room: String,
    pub best: Option<Best>,
}

/// A plausible ritual, for previews before the first real one: a slow start, a flow in the
/// middle, a strong finish.
pub fn example(start: DateTime) -> Summary {
    let per_minute: Vec<u16> = (0..60).map(|m: i32| (18 + 22 * (30 - (m - 31).abs()).max(0) / 30 + if m % 7 == 3 { 6 } else { 0 }) as u16).collect();
    let words: u64 = per_minute.iter().map(|w| *w as u64).sum();
    let mut end = start;
    end.hour = (end.hour + 1) % 24;
    Summary {
        number: 12,
        start,
        end,
        words,
        wpm: (words / 60) as u32,
        crowns: 150 + words * 15 / 100,
        best_minute: per_minute.iter().copied().max().unwrap_or(0) as u32,
        best_five: 38,
        per_minute,
        keys: words * 6 + 413,
        correction_percent: 7,
        longest_flow_secs: 23 * 60 + 40,
        pauses: 3,
        longest_pause_secs: 108,
        active_secs: 54 * 60,
        seconds: 3600,
        assignment_words: words,
        word_length_tenths: 51,
        room: "DORM ROOM".into(),
        best: Some(Best::Words),
    }
}

/// The screen after the ritual.
pub fn after(lang: Lang, s: &Summary) -> Frame {
    let mut f = Frame::new();
    let t = lang.texts();

    // Top: title with the ritual's number, and when it was.
    BODY.draw(&mut f, &format!("{} {} {}", t.ritual_title.0, s.number, t.ritual_title.1), 12, 10, true);
    let when = format!("{}  {} - {}", day(lang, s.start), hm(s.start.hour, s.start.minute), hm(s.end.hour, s.end.minute));
    BODY.draw_right(&mut f, &when, 388, 10, true);
    f.hline(12, 30, 376, true);

    // The three big numbers.
    let cols = [(lang.number(s.words), t.words), (format!("{}", s.wpm), t.words_per_minute), (format!("+{}", lang.number(s.crowns)), t.crowns)];
    for (i, (value, name)) in cols.iter().enumerate() {
        let cx = 72 + i as i32 * 128;
        BIG.draw_centered(&mut f, value, cx, 40, true);
        LABEL.draw_centered(&mut f, name, cx, 72, true);
    }
    if let Some(best) = s.best {
        let what = match best {
            Best::Words => t.words,
            Best::BestMinute => t.best_minute,
            Best::LongestFlow => t.longest_flow,
        };
        // A small inverted badge under the numbers.
        let text = format!("{}: {what}", t.new_record);
        let w = LABEL.width(&text) + 10;
        f.rect(200 - w / 2, 84, w, 11, true);
        LABEL.draw_centered(&mut f, &text, 200, 87, false);
    }

    // Minute by minute, the best minute marked.
    let (gx, gy, gw, gh) = (20, 108, 360, 66);
    LABEL.draw(&mut f, t.per_minute_title, gx, gy - 2, true);
    LABEL.draw_right(&mut f, &format!("{}: {}", t.best_minute, s.best_minute), gx + gw, gy - 2, true);
    let base = gy + 10 + gh;
    let n = s.per_minute.len().max(1) as i32;
    let step = (gw / n).max(1);
    let bar = (step - 1).max(1);
    let max = s.per_minute.iter().copied().max().unwrap_or(0).max(1) as i32;
    for (m, w) in s.per_minute.iter().enumerate() {
        let h = *w as i32 * gh / max;
        f.rect(gx + m as i32 * step, base - h, bar, h, true);
    }
    if let Some(best) = s.per_minute.iter().position(|w| *w as i32 == max && max > 0) {
        f.rect(gx + best as i32 * step + bar / 2, gy + 6, 1, 3, true);
    }
    f.hline(gx, base + 2, n * step, false);
    // Minute marks every quarter of the ritual.
    let minutes = n;
    for q in 0..=4 {
        let m = minutes * q / 4;
        let x = (gx + m * step - if q == 4 { 1 } else { 0 }).min(gx + gw);
        LABEL.draw_centered(&mut f, &format!("{m}"), x, base + 6, true);
    }

    // Details: three columns, three rows.
    f.hline(12, 204, 376, true);
    let mins = |secs: u32| format!("{} MIN", (secs + 30) / 60);
    let details = [
        (t.keys, lang.number(s.keys)),
        (t.corrections, format!("{} %", s.correction_percent)),
        (t.best_five, format!("{} / MIN", s.best_five)),
        (t.longest_flow, mins(s.longest_flow_secs)),
        (t.pauses, if s.pauses == 0 { String::from("0") } else { format!("{}  (MAX {})", s.pauses, mmss(s.longest_pause_secs)) }),
        (t.active, format!("{} / {}", (s.active_secs + 30) / 60, mins(s.seconds))),
        (t.assignment, format!("+{} {}", lang.number(s.assignment_words), t.words)),
        (t.word_length, format!("{} {}", lang.tenths(s.word_length_tenths as i32), t.letters)),
        (t.room, s.room.clone()),
    ];
    for (i, (name, value)) in details.iter().enumerate() {
        let (col, row) = (i as i32 % 3, i as i32 / 3);
        let (x, y) = (12 + col * 128, 214 + row * 28);
        LABEL.draw(&mut f, name, x, y, true);
        BODY.draw(&mut f, &BODY.fit(value, 120), x, y + 9, true);
    }
    f
}

/// "MI 9. DEZ" / "WED 9 DEC".
fn day(lang: Lang, d: DateTime) -> String {
    let t = lang.texts();
    let (wd, mon) = (t.days_short[d.date.weekday() as usize], t.months_short[d.date.month as usize - 1]);
    match lang {
        Lang::De => format!("{wd} {}. {mon}", d.date.day),
        Lang::En => format!("{wd} {} {mon}", d.date.day),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::Date;

    fn sprite() -> Sprite {
        // Eight 96 x 64 frames with a block that moves a little.
        let (w, h) = (96 * 8, 64);
        let mut rgba = alloc::vec![0u8; (w * h * 4) as usize];
        for i in 0..8 {
            for y in 20..50 {
                for x in 30 + i..60 + i {
                    let p = ((y * w + i * 96 + x) * 4) as usize;
                    rgba[p..p + 4].copy_from_slice(&[0, 0, 0, 255]);
                }
            }
        }
        Sprite::from_rgba(w, h, &rgba)
    }

    #[test]
    fn focus_shows_only_the_student_and_the_time() {
        let d = FocusData { typing: Some(sprite()), frame: 3, left: 42 * 60 + 13, snow: None };
        let f = focus(&d);
        let (x0, y0, x1, y1) = f.ink_bounds(0, 0, WIDTH, HEIGHT).unwrap();
        // Centred: as much room on the left as on the right (within a pixel or two).
        assert!(((x0) - (WIDTH - 1 - x1)).abs() <= 6, "{x0}..{x1}");
        assert!(((y0) - (HEIGHT - 1 - y1)).abs() <= 6, "{y0}..{y1}");
        // Without art it is the time alone.
        assert!(focus(&FocusData { typing: None, ..d.clone() }).ink_bounds(0, 0, WIDTH, HEIGHT).is_some());
        // Snow adds flakes and moves.
        let a = focus(&FocusData { snow: Some(1000), ..d.clone() });
        let b = focus(&FocusData { snow: Some(1700), ..d });
        assert_ne!(a, b);
    }

    #[test]
    fn the_shockwave_inverts_then_uncovers() {
        let mut before = Frame::new();
        before.rect(0, 0, 10, 10, true);
        let mut after = Frame::new();
        after.rect(390, 290, 10, 10, true);
        assert_eq!(shockwave(&before, &after, 0), before, "nothing yet");
        // Half way through the first wave the middle is inverted, the corners not yet.
        let half = shockwave(&before, &after, WAVE_MS / 2);
        assert!(half.get(200, 150) && half.get(0, 0) && !half.get(395, 295));
        // After the first wave everything is inverted.
        let full = shockwave(&before, &after, WAVE_MS + 10);
        assert!(!full.get(5, 5) && full.get(200, 150) && full.get(395, 5));
        // During the second wave the middle shows the screen after the ritual.
        let second = shockwave(&before, &after, WAVE_MS + WAVE_PAUSE_MS + WAVE_MS / 3);
        assert!(!second.get(200, 150) && second.get(395, 5));
        assert_eq!(shockwave(&before, &after, SHOCKWAVE_MS), after);
        assert_eq!(shockwave(&before, &after, SHOCKWAVE_MS + 5000), after);
    }

    #[test]
    fn after_screen_draws_any_length_in_both_languages() {
        let at = |h, m| DateTime { date: Date::new(2026, 12, 9), hour: h, minute: m };
        let s = Summary {
            number: 12,
            start: at(21, 4),
            end: at(22, 4),
            words: 1636,
            wpm: 27,
            crowns: 395,
            per_minute: (0..60).map(|m| (m * 7 % 41) as u16).collect(),
            best_minute: 40,
            best_five: 33,
            keys: 10_229,
            correction_percent: 7,
            longest_flow_secs: 23 * 60,
            pauses: 3,
            longest_pause_secs: 108,
            active_secs: 54 * 60,
            seconds: 3600,
            assignment_words: 1636,
            word_length_tenths: 51,
            room: "DORM ROOM".into(),
            best: Some(Best::Words),
        };
        for lang in [Lang::De, Lang::En] {
            let _ = after(lang, &s);
            let _ = after(lang, &Summary { per_minute: alloc::vec![3, 0], seconds: 90, pauses: 0, best: None, ..s.clone() });
            let _ = after(lang, &Summary { per_minute: Vec::new(), words: 0, ..s.clone() });
        }
    }
}
