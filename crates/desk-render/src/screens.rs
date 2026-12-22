//! The display's screens, as decided with the user (SOVEREIGN_GATE.md): the clock (draft B), the
//! calendar (K2), the AcademyTyper view (A3 while writing, A2 zoomed in once the student is
//! asleep), the music view (M1) and the board's own status screens. All text in Jersey 10.
//!
//! Readability rules (SOVEREIGN_GATE.md): there is always at least one empty pixel row between
//! lines of text (more where umlaut dots sit above a line), and text is centred in its space.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::date::{Date, DateTime};
use crate::font::Style;
use crate::fonts::{JERSEY10, SMALL};
use crate::frame::{Bitmap, Canvas, Frame, WIDTH};
use crate::icons::{self, Weather};
use crate::scene::{self, Pose, SCENE_H, SCENE_W, SceneArt};
use crate::sky::SkyTime;
use crate::sprite::Sprite;
use crate::status_icons;
use crate::text::{Lang, hm};

/// Body text: Jersey 10 at its native size.
const BODY: Style = JERSEY10.at(1);
/// Numbers that change while you look (word counts, countdowns, song times): fixed-width digits,
/// so the slash and whatever follows stay still.
const NUM: Style = JERSEY10.at(1).tabular();
/// The big clock digits.
const CLOCK_DIGITS: Style = JERSEY10.at(4);
/// Small labels (the app's 3x5 font).
const LABEL: Style = SMALL.at(1);
/// Status screen titles.
const TITLE: Style = JERSEY10.at(2);

/// Things every screen shows or needs.
#[derive(Clone, Debug)]
pub struct Common {
    pub lang: Lang,
    pub now: DateTime,
    /// Battery level in percent, when a battery is fitted.
    pub battery: Option<u8>,
    /// While it charges: a counter (seconds) that moves the bars filling up.
    pub charging: Option<u32>,
    /// No Wi-Fi: a small crossed-out Wi-Fi sign in the top right corner (the screens keep
    /// running; there is no screen of its own for it).
    pub offline: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct WeatherNow {
    pub kind: Weather,
    /// Whole degrees Celsius.
    pub temp: i32,
    pub high: i32,
    pub low: i32,
}

#[derive(Clone, Debug)]
pub struct ClockData {
    pub common: Common,
    pub nickname: String,
    /// Night: the character sleeps and the weather shows its night icons.
    pub night: bool,
    pub weather: Option<WeatherNow>,
    /// Room temperature in tenths of a degree and relative humidity in percent (board sensor).
    pub room: Option<(i32, u8)>,
    pub words_today: u64,
    pub daily_goal: u64,
    /// The character at the desk: awake by day, asleep at night.
    pub character: Option<Sprite>,
    /// Snow drifting around the character (Lilian), with the time in milliseconds it falls by.
    pub snow: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Appointment {
    pub start: DateTime,
    /// All-day appointments show no time.
    pub all_day: bool,
    pub title: String,
}

#[derive(Clone, Debug)]
pub struct CalendarData {
    pub common: Common,
    /// Days of the shown month (today's month) where the writing goal was met.
    pub goal_days: Vec<u8>,
    /// The user can turn the goal markers off.
    pub show_goals: bool,
    /// Upcoming appointments, already sorted by start time.
    pub appointments: Vec<Appointment>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    /// Never set up: asks to be plugged into a PC.
    Hello,
    /// Plugged into a PC without the app: open the display's drive and run Setup.
    Install,
    /// The app found the display and its setup window is open.
    Setup,
    /// Joining a Wi-Fi network (its name, when known).
    Connecting { network: String },
    /// New firmware going on, 0..1.
    Update { progress: f32 },
}

/// The top right corner: the battery (when fitted) at the right edge `right`, the no-Wi-Fi sign
/// left of it. Returns the x where the corner starts (`right` when it is empty).
fn corner(f: &mut Frame, c: &Common, right: i32, y: i32) -> i32 {
    let mut x = right;
    if let Some(p) = c.battery {
        x -= 22;
        icons::battery(f, x, y, p, c.charging);
        x -= 6;
    }
    if c.offline {
        x -= 16;
        icons::no_wifi(f, x, y);
        x -= 6;
    }
    x
}

/// Clock draft B: greeting across the top, the character on the left, time and the day's
/// details on the right.
pub fn clock(d: &ClockData) -> Frame {
    let mut f = Frame::new();
    let c = &d.common;
    let lang = c.lang;
    let t = lang.texts();

    if let Some(sprite) = &d.character {
        sprite.draw(&mut f, 2, 96, 2);
        if let Some(ms) = d.snow {
            scene::snow(&mut f, 2, 96, 2, ms);
        }
    }
    // A long nickname is shortened rather than running into the battery or off the screen.
    let room = corner(&mut f, c, 388, 14) - 12;
    let greeting = BODY.fit(&lang.greeting(c.now.hour, &d.nickname), room);
    BODY.draw(&mut f, &greeting, 12, 12, true);

    let x = 212;
    CLOCK_DIGITS.draw(&mut f, &hm(c.now.hour, c.now.minute), x, 48, true);
    BODY.draw(&mut f, &lang.short_date(c.now.date), x, 102, true);
    f.hline(x, 126, 176, true);

    // Weather: icon, current temperature, and today's high and low stacked with a gap.
    if let Some(w) = d.weather {
        icons::draw(&mut f, w.kind.icon(d.night), x, 130, 2);
        BODY.draw(&mut f, &format!("{}°", w.temp), x + 42, 138, true);
        // Room for the degree sign of the lower line, which reaches above its capitals.
        let gap = 5;
        let low_y = 146;
        let high_y = low_y - gap - BODY.cap();
        BODY.draw(&mut f, &format!("{} {}°", t.high, w.high), x + 92, high_y, true);
        BODY.draw(&mut f, &format!("{} {}°", t.low, w.low), x + 92, low_y, true);
    }
    if let Some((temp, hum)) = d.room {
        icons::draw(&mut f, icons::THERMOMETER, x + 2, 166, 2);
        BODY.draw(&mut f, &format!("{}°", lang.tenths(temp)), x + 18, 170, true);
        icons::draw(&mut f, icons::DROP, x + 96, 166, 2);
        BODY.draw(&mut f, &format!("{hum}%"), x + 116, 170, true);
    }
    f.hline(x, 196, 176, true);

    icons::draw(&mut f, icons::FEATHER, x, 208, 2);
    BODY.draw(&mut f, t.today, x + 24, 210, true);
    let words = format!("{} / {}", lang.number(d.words_today), lang.number(d.daily_goal));
    NUM.draw(&mut f, &words, x, 234, true);
    icons::progress(&mut f, x, 258, 176, 12, ratio(d.words_today, d.daily_goal));

    f
}

/// Month and year with the time across the top of a screen.
fn top_bar(f: &mut Frame, c: &Common, title: &str) {
    BODY.draw(f, title, 12, 10, true);
    let right = corner(f, c, 388, 12);
    BODY.draw_right(f, &hm(c.now.hour, c.now.minute), right, 10, true);
    f.hline(12, 30, 376, true);
}

/// Calendar draft K2: the month on the left with goal days filled in, upcoming appointments
/// on the right.
pub fn calendar(d: &CalendarData) -> Frame {
    let mut f = Frame::new();
    let c = &d.common;
    let lang = c.lang;
    let t = lang.texts();
    let today = c.now.date;
    top_bar(&mut f, c, &lang.month_title(today));

    // Month grid, weeks start on Monday.
    let (gx, gy, cw, ch) = (10, 42, 26, 34);
    for (i, initial) in t.initials.iter().enumerate() {
        LABEL.draw_centered(&mut f, initial, gx + i as i32 * cw + cw / 2, gy, true);
    }
    let top = gy + 9;
    let first = Date::new(today.year, today.month, 1).weekday_from_monday() as i32;
    for day in 1..=today.days_in_month() {
        let n = first + day as i32 - 1;
        let (cx, cy) = (gx + (n % 7) * cw, top + (n / 7) * ch);
        let met = d.show_goals && d.goal_days.contains(&day) && day <= today.day;
        if met {
            f.rect(cx + 1, cy, cw - 2, ch - 1, true);
        }
        if day == today.day {
            f.frame(cx, cy - 1, cw, ch + 1);
            f.frame(cx + 1, cy, cw - 2, ch - 1);
        }
        let ty = cy + (ch - 1 - BODY.cap()) / 2;
        BODY.draw_centered(&mut f, &format!("{day}"), cx + cw / 2, ty, !met);
    }
    if d.show_goals {
        f.rect(12, 268, 10, 7, true);
        LABEL.draw(&mut f, t.goal_met, 26, 269, true);
    }
    f.vline(200, 38, 254, true);

    appointment_list(&mut f, d, 210, 40, 178, 294);
    f
}

fn appointment_list(f: &mut Frame, d: &CalendarData, x: i32, mut y: i32, w: i32, max_y: i32) {
    let lang = d.common.lang;
    let today = d.common.now.date;
    // Room for the letters plus umlaut dots above the next line.
    let line_h = BODY.cap() + 5;
    let time_w = d.appointments.iter().filter(|a| !a.all_day).map(|a| BODY.width(&hm(a.start.hour, a.start.minute))).max().unwrap_or(0);
    let mut last: Option<Date> = None;
    for a in &d.appointments {
        let new_day = last != Some(a.start.date);
        let head = if new_day { if last.is_none() { 11 } else { 16 } } else { 0 };
        if y + head + line_h > max_y {
            break;
        }
        if new_day {
            if last.is_some() {
                y += 5;
            }
            LABEL.draw(f, &lang.list_day(a.start.date, today), x, y, true);
            f.hline(x, y + 7, w, true);
            y += 11;
            last = Some(a.start.date);
        }
        if !a.all_day {
            BODY.draw(f, &hm(a.start.hour, a.start.minute), x, y, true);
        }
        let tx = x + time_w + 5;
        BODY.draw(f, &BODY.fit(&a.title, x + w - tx), tx, y, true);
        y += line_h;
    }
}

/// What a status screen shows.
#[derive(Clone, Debug)]
pub struct StatusData {
    pub common: Common,
    pub status: Status,
    /// The user's character, for the setup screen (the laptop stands in without it).
    pub character: Option<Sprite>,
}

/// The board's own screens (layout A, decided 2026-12-08): a picture at the top, the title and a
/// short text centred below; the time top right once the board has been set up.
pub fn status(d: &StatusData) -> Frame {
    let mut f = Frame::new();
    let c = &d.common;
    let t = c.lang.texts();
    let (title, text, set_up) = match &d.status {
        Status::Hello => (t.hello.0, String::from(t.hello.1), false),
        Status::Install => (t.install.0, String::from(t.install.1), false),
        Status::Setup => (t.setup.0, String::from(t.setup.1), false),
        Status::Connecting { network } if !network.is_empty() => (t.connecting, format!("{} {network}", t.connecting_to), true),
        Status::Connecting { .. } => (t.connecting, String::new(), true),
        Status::Update { .. } => (t.update.0, String::from(t.update.1), true),
    };
    if set_up {
        BODY.draw_right(&mut f, &hm(c.now.hour, c.now.minute), 390, 10, true);
        corner(&mut f, c, 388, 30);
    }
    // The picture, at twice its size.
    let mut y = 48;
    let icon = match &d.status {
        Status::Hello => Some(status_icons::LAPTOP),
        Status::Install => Some(status_icons::USB_STICK),
        Status::Connecting { .. } => Some(status_icons::OWL),
        Status::Update { .. } => Some(status_icons::RUNE),
        Status::Setup => if d.character.is_some() { None } else { Some(status_icons::LAPTOP) },
    };
    if let Some(icon) = icon {
        let (w, h) = (icon[0].len() as i32, icon.len() as i32);
        icons::draw(&mut f, icon, WIDTH / 2 - w, y, 2);
        y += h * 2 + 18;
    } else if let Some(sprite) = &d.character {
        let w = sprite.width.min(scene::DESK_FRAME_W);
        sprite.draw_frame(&mut f, 0, w, WIDTH / 2 - w, y, 2);
        y += sprite.height * 2 + 18;
    }
    TITLE.draw_centered(&mut f, title, WIDTH / 2, y, true);
    y += TITLE.cap() + 16;
    // Lines of about equal length rather than one long line and a short one.
    let lines = ((BODY.width(&text) + 339) / 340).max(1);
    for line in wrap(BODY, &text, (BODY.width(&text) / lines + 24).min(340), 3) {
        BODY.draw_centered(&mut f, &line, WIDTH / 2, y, true);
        y += BODY.cap() + 9;
    }
    if let Status::Update { progress } = d.status {
        icons::progress(&mut f, 100, y + 4, 200, 12, progress);
    }
    f
}

/// The assignment being written.
#[derive(Clone, Debug)]
pub struct Assignment {
    /// "ESSAY - CONJURATION" (game names stay English, as in the app).
    pub name: String,
    pub words: u64,
    pub target: u64,
}

#[derive(Clone, Debug)]
pub struct AcademyData {
    pub common: Common,
    /// "DORM ROOM" (game names stay English, as in the app).
    pub room_name: String,
    pub art: SceneArt,
    pub pose: Pose,
    /// Animation step (about 7 a second).
    pub frame: u32,
    /// The time the room's window shows (sun, moon, clouds, stars).
    pub sky: SkyTime,
    pub words_today: u64,
    pub daily_goal: u64,
    pub assignment: Option<Assignment>,
    pub crowns: u64,
    pub rank: String,
    /// The next rank and the lifetime words it needs.
    pub next_rank: Option<(String, u64)>,
    /// Lifetime words where the current rank started.
    pub rank_from: u64,
    pub lifetime: u64,
    /// Seconds left in a running focus ritual.
    pub ritual_left: Option<u32>,
}

/// A thin framed bar filled up to `fraction`.
fn small_bar(f: &mut Frame, x: i32, y: i32, w: i32, fraction: f32) {
    f.frame(x, y, w, 8);
    f.rect(x + 2, y + 2, ((w - 4) as f32 * fraction.clamp(0.0, 1.0)) as i32, 4, true);
}

fn ratio(a: u64, b: u64) -> f32 {
    if b == 0 { 1.0 } else { a as f32 / b as f32 }
}

/// "42:13"
fn mmss(secs: u32) -> String {
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

/// Splits text into at most `max` lines that fit `width`; the last line is shortened with "..".
fn wrap(style: Style, text: &str, width: i32, max: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in text.split(' ') {
        let next = if cur.is_empty() { String::from(word) } else { format!("{cur} {word}") };
        if style.width(&next) <= width || cur.is_empty() {
            cur = next;
        } else {
            lines.push(core::mem::replace(&mut cur, String::from(word)));
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    if lines.len() > max {
        let rest = lines[max - 1..].join(" ");
        lines.truncate(max - 1);
        lines.push(rest);
    }
    lines.into_iter().map(|l| style.fit(&l, width)).collect()
}

/// The crown sign next to the Crowns.
const CROWN: icons::Icon = &["#.....#.....#", "##...###...##", "###.#####.###", "#############", "#############", "#.##.###.##.#", "#############"];

/// The AcademyTyper view: draft A3 while writing, draft A2 (zoomed in) once the student is asleep.
pub fn academy(d: &AcademyData) -> Frame {
    let mut f = Frame::new();
    let t = d.common.lang.texts();
    let lang = d.common.lang;
    let scene = scene::draw(&d.art, d.pose, d.frame, d.sky);
    let words_today = format!("{} / {}", lang.number(d.words_today), lang.number(d.daily_goal));

    if d.pose == Pose::Asleep {
        // A2: the desk area at 2x, a strip with the time, today's words and the assignment.
        f.blit(&scene, 8, 32, 200, 110, 0, 0, 2);
        f.rect(0, 220, 400, 1, true);
        JERSEY10.at(2).draw(&mut f, &hm(d.common.now.hour, d.common.now.minute), 12, 232, true);
        if let Some(left) = d.ritual_left {
            NUM.draw(&mut f, &format!("{} {}", t.ritual, mmss(left)), 12, 266, true);
        }
        NUM.draw(&mut f, &format!("{} {words_today}", t.today), 140, 232, true);
        small_bar(&mut f, 140, 247, 248, ratio(d.words_today, d.daily_goal));
        match &d.assignment {
            Some(a) => {
                // The numbers always show; a long assignment name is shortened instead.
                let numbers = format!("{} / {}", lang.number(a.words), lang.number(a.target));
                let name_w = 248 - NUM.width(&numbers) - 10;
                BODY.draw(&mut f, &BODY.fit(&a.name, name_w), 140, 262, true);
                NUM.draw_right(&mut f, &numbers, 388, 262, true);
                small_bar(&mut f, 140, 277, 248, ratio(a.words, a.target));
            }
            None => {
                BODY.draw(&mut f, t.no_assignment, 140, 262, true);
            }
        }
        return f;
    }

    // A3: room name and time across the top, the room on the left, the day on the right.
    top_bar(&mut f, &d.common, &d.room_name);
    f.blit(&scene, 0, 0, SCENE_W, SCENE_H, 6, 40, 1);
    f.frame(5, 39, SCENE_W + 2, SCENE_H + 2);

    let x = 274;
    LABEL.draw(&mut f, t.today, x, 42, true);
    NUM.draw(&mut f, &words_today, x, 54, true);
    small_bar(&mut f, x, 70, 114, ratio(d.words_today, d.daily_goal));
    LABEL.draw(&mut f, t.assignment, x, 90, true);
    match &d.assignment {
        Some(a) => {
            for (i, line) in wrap(BODY, &a.name, 114, 2).iter().enumerate() {
                BODY.draw(&mut f, line, x, 102 + i as i32 * 15, true);
            }
            NUM.draw(&mut f, &format!("{} / {}", lang.number(a.words), lang.number(a.target)), x, 134, true);
            small_bar(&mut f, x, 150, 114, ratio(a.words, a.target));
        }
        None => {
            BODY.draw(&mut f, t.no_assignment, x, 102, true);
        }
    }
    icons::draw(&mut f, CROWN, x, 170, 1);
    BODY.draw(&mut f, &lang.number(d.crowns), x + 18, 168, true);
    f.hline(12, 196, 376, true);

    if let Some(left) = d.ritual_left {
        // During a ritual: a large countdown centred at the bottom.
        LABEL.draw_centered(&mut f, t.ritual, 200, 210, true);
        JERSEY10.at(4).tabular().draw_centered(&mut f, &mmss(left), 200, 232, true);
    } else {
        BODY.draw(&mut f, &format!("{}: {}", t.rank, d.rank), 12, 212, true);
        match &d.next_rank {
            Some((name, at)) => {
                LABEL.draw_right(&mut f, &format!("{}: {}", t.next_rank, name.to_uppercase()), 388, 214, true);
                let span = at.saturating_sub(d.rank_from);
                icons::progress(&mut f, 12, 232, 376, 12, ratio(d.lifetime.saturating_sub(d.rank_from), span));
                NUM.draw(&mut f, &format!("{} / {}", lang.number(d.lifetime), lang.number(*at)), 12, 254, true);
            }
            None => {
                icons::progress(&mut f, 12, 232, 376, 12, 1.0);
                NUM.draw(&mut f, &lang.number(d.lifetime), 12, 254, true);
            }
        }
    }
    f
}

#[derive(Clone, Debug)]
pub struct MusicData {
    pub common: Common,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// Seconds into the song and its length (0 when unknown).
    pub position: u32,
    pub length: u32,
    /// The album cover, already black and white (200 x 200, from `cover::dither`).
    pub cover: Option<Bitmap>,
    /// Milliseconds since the song started showing, for the scrolling title.
    pub shown_ms: u64,
}

/// How far a too-long line has scrolled: waits 1.5 s, slides to the end at 30 px/s, waits, slides back.
pub fn scroll_offset(text_w: i32, box_w: i32, ms: u64) -> i32 {
    let travel = text_w - box_w;
    if travel <= 0 {
        return 0;
    }
    let wait = 1500u64;
    let leg = travel as u64 * 1000 / 30;
    let t = ms % (2 * (wait + leg));
    let off = if t < wait {
        0
    } else if t < wait + leg {
        (t - wait) * 30 / 1000
    } else if t < 2 * wait + leg {
        travel as u64
    } else {
        travel as u64 - (t - 2 * wait - leg) * 30 / 1000
    };
    off as i32
}

// Drawn in paper on the music view's dark box.
const PLAY: icons::Icon = &["o....", "oo...", "ooo..", "oooo.", "ooooo", "oooo.", "ooo..", "oo...", "o...."];
const PAUSE: icons::Icon = &["oo.oo", "oo.oo", "oo.oo", "oo.oo", "oo.oo", "oo.oo", "oo.oo", "oo.oo", "oo.oo"];
const KNOB: icons::Icon = &["...ooooo...", ".ooooooooo.", ".ooooooooo.", "oooo...oooo", "ooo.....ooo", "ooo.....ooo", "ooo.....ooo", "oooo...oooo", ".ooooooooo.", ".ooooooooo.", "...ooooo..."];

/// The music view (draft M1): the picture large at the top, a dark box with the song over it.
pub fn music(d: &MusicData) -> Frame {
    let mut f = Frame::new();
    // The album cover, 200 x 200 at the top (nothing when the player gives none).
    if let Some(cover) = &d.cover {
        f.blit(cover, 0, 0, 200, 200, 100, 4, 1);
        f.frame(99, 3, 202, 202);
    }
    BODY.draw_right(&mut f, &hm(d.common.now.hour, d.common.now.minute), 390, 10, true);
    corner(&mut f, &d.common, 388, 26);

    let (bx, by, bw, bh) = (18, 162, 364, 128);
    f.rect(bx, by, bw, bh, true);
    for (cx, cy) in [(bx, by), (bx + bw - 2, by), (bx, by + bh - 2), (bx + bw - 2, by + bh - 2)] {
        f.rect(cx, cy, 2, 2, false);
    }
    // The title, scrolling when it is too long; clipped to the box.
    let title_style = JERSEY10.at(2);
    let (tx, ty, tw) = (bx + 14, by + 16, bw - 28);
    let off = scroll_offset(title_style.width(&d.title), tw, d.shown_ms);
    let mut line = Bitmap::new(tw, title_style.cap() + title_style.above() + 2 * 2 + 4);
    let top = title_style.above();
    title_style.draw(&mut line, &d.title, -off, top, true);
    for j in 0..line.height {
        for i in 0..tw {
            if line.get(i, j) {
                f.set(tx + i, ty - top + j, false);
            }
        }
    }
    BODY.draw(&mut f, &BODY.fit(&d.artist, tw), tx, by + 46, false);

    // Progress: the played part thick, the rest dotted, a big round knob.
    let (px, py) = (tx, by + 72);
    let fraction = if d.length == 0 { 0.0 } else { (d.position as f32 / d.length as f32).clamp(0.0, 1.0) };
    let kx = px + (tw as f32 * fraction) as i32;
    f.rect(px, py - 1, kx - px, 4, false);
    let mut i = kx;
    while i < px + tw {
        f.rect(i, py, 1, 2, false);
        i += 2;
    }
    icons::draw(&mut f, KNOB, kx - 5, py - 4, 1);
    if d.length > 0 {
        let t = |s: u32| format!("{}:{:02}", s / 60, s % 60);
        NUM.draw(&mut f, &t(d.position), tx, by + 86, false);
        NUM.draw_right(&mut f, &t(d.length), tx + tw, by + 86, false);
    }
    icons::draw(&mut f, if d.playing { PAUSE } else { PLAY }, bx + bw / 2 - 5, by + 100, 2);
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn common(lang: Lang) -> Common {
        Common { lang, now: DateTime { date: Date::new(2026, 12, 6), hour: 14, minute: 47 }, battery: None, charging: None, offline: false }
    }

    fn clock_data() -> ClockData {
        ClockData {
            common: common(Lang::De),
            nickname: "Alex".into(),
            night: false,
            weather: Some(WeatherNow { kind: Weather::Clear, temp: 9, high: 12, low: 6 }),
            room: Some((214, 48)),
            words_today: 1234,
            daily_goal: 2000,
            character: None,
            snow: None,
        }
    }

    /// Rows in a band that contain ink.
    fn ink_rows(f: &Frame, x: i32, y: i32, w: i32, h: i32) -> Vec<i32> {
        (y..y + h).filter(|&j| (x..x + w).any(|i| f.get(i, j))).collect()
    }

    #[test]
    fn high_and_low_lines_never_touch() {
        let f = clock(&clock_data());
        // The MAX / MIN column right of the weather icon.
        let rows = ink_rows(&f, 304, 128, 84, 36);
        let gaps: Vec<i32> = rows.windows(2).map(|w| w[1] - w[0] - 1).filter(|&g| g > 0).collect();
        assert_eq!(gaps.len(), 1, "MAX and MIN must be two separate blocks of rows: {rows:?}");
        assert!(gaps[0] >= 2, "at least two empty rows between the lines, got {}", gaps[0]);
    }

    #[test]
    fn calendar_day_numbers_are_centred_in_their_cells() {
        let d = CalendarData { common: common(Lang::De), goal_days: vec![], show_goals: true, appointments: vec![] };
        let f = calendar(&d);
        // 7 December 2026 is a Monday: first column, second row.
        let (cx, cy, cw, ch) = (10, 51 + 34, 26, 34);
        let (_, y0, _, y1) = f.ink_bounds(cx + 1, cy, cw - 2, ch - 1).expect("day number drawn");
        let above = y0 - cy;
        let below = (cy + ch - 2) - y1;
        assert!((above - below).abs() <= 1, "space above {above}, below {below}");
    }

    #[test]
    fn long_nicknames_stay_on_screen() {
        let mut d = clock_data();
        d.nickname = "Maximilian-Alexander von Hohenzollern".into();
        d.common.battery = Some(50);
        let f = clock(&d);
        // Nothing of the greeting reaches the battery.
        assert!(f.ink_bounds(354, 8, 10, 18).is_none());
        // Nor the no-Wi-Fi sign next to it.
        d.common.offline = true;
        let f = clock(&d);
        assert!(f.ink_bounds(339, 8, 5, 18).is_none());
        assert!(f.ink_bounds(344, 14, 16, 11).is_some(), "the sign is drawn");
    }

    #[test]
    fn status_screens_keep_their_text_on_screen() {
        let statuses = [
            Status::Hello,
            Status::Install,
            Status::Setup,
            Status::Connecting { network: "EIN SEHR LANGER NETZWERKNAME".into() },
            Status::Connecting { network: String::new() },
            Status::Update { progress: 0.5 },
        ];
        for lang in [Lang::De, Lang::En] {
            for s in &statuses {
                let f = status(&StatusData { common: common(lang), status: s.clone(), character: None });
                // Below the time in the corner.
                let (x0, _, x1, y1) = f.ink_bounds(0, 40, WIDTH, crate::frame::HEIGHT - 40).expect("drawn");
                assert!(x0 >= 20 && x1 <= WIDTH - 20 && y1 < crate::frame::HEIGHT - 10, "{s:?} {lang:?}: {x0}..{x1}, bottom {y1}");
            }
        }
    }

    #[test]
    fn every_display_letter_has_its_own_glyph() {
        for ch in "ABCDEFGHIJKLMNOPQRSTUVWXYZÄÖÜß0123456789.,:;!?-+/%°()".chars() {
            assert_eq!(JERSEY10.glyph(ch).ch, ch, "Jersey 10 lacks {ch}");
        }
    }

    #[test]
    fn appointment_titles_fit_their_column() {
        let start = DateTime { date: Date::new(2026, 12, 7), hour: 12, minute: 0 };
        let d = CalendarData {
            common: common(Lang::De),
            goal_days: vec![],
            show_goals: false,
            appointments: vec![Appointment { start, all_day: false, title: "EIN SEHR LANGER TERMINTITEL DER NIE PASST".into() }],
        };
        let f = calendar(&d);
        assert!(f.ink_bounds(389, 31, 11, 269).is_none(), "text ran past the right edge");
    }
}

#[cfg(test)]
mod view_tests {
    use super::*;

    fn common() -> Common {
        Common { lang: Lang::De, now: DateTime { date: Date::new(2026, 12, 7), hour: 14, minute: 5 }, battery: None, charging: None, offline: false }
    }

    fn academy_data(pose: Pose, ritual: Option<u32>) -> AcademyData {
        AcademyData {
            common: common(),
            room_name: "DACHBODEN".into(),
            art: SceneArt { desk_x: 60, ..Default::default() },
            pose,
            frame: 0,
            sky: SkyTime::at(14, 5, 0, 0),
            words_today: 1234,
            daily_goal: 2000,
            assignment: Some(Assignment { name: "AUFSATZ - BESCHWÖRUNG".into(), words: 812, target: 1500 }),
            crowns: 340,
            rank: "MAGE".into(),
            next_rank: Some(("LOGOS MAGE".into(), 75_000)),
            rank_from: 20_000,
            lifetime: 23_456,
            ritual_left: ritual,
        }
    }

    #[test]
    fn scrolling_waits_slides_and_returns() {
        assert_eq!(scroll_offset(300, 336, 99_999), 0, "short titles never move");
        assert_eq!(scroll_offset(436, 336, 1000), 0, "waits at the start");
        assert_eq!(scroll_offset(436, 336, 1500 + 1000), 30, "30 px per second");
        let leg = 100 * 1000 / 30;
        assert_eq!(scroll_offset(436, 336, 1500 + leg + 500), 100, "waits at the end");
        assert_eq!(scroll_offset(436, 336, 2 * (1500 + leg)), 0, "back at the start");
    }

    #[test]
    fn ritual_countdown_sits_centred_at_the_bottom() {
        let f = academy(&academy_data(Pose::Writing, Some(42 * 60 + 13)));
        let (x0, _, x1, _) = f.ink_bounds(12, 228, 376, 50).expect("countdown drawn");
        assert!(((x0 + x1) / 2 - 200).abs() <= 3, "centred: {x0}..{x1}");
    }

    #[test]
    fn asleep_zooms_in() {
        let writing = academy(&academy_data(Pose::Writing, None));
        let asleep = academy(&academy_data(Pose::Asleep, None));
        // A3 has the dotted line under the room; A2 has a solid line across at y 220.
        assert!((0..400).all(|x| asleep.get(x, 220)));
        assert!(!(0..400).all(|x| writing.get(x, 220)));
    }

    #[test]
    fn long_assignment_names_keep_their_numbers() {
        let mut d = academy_data(Pose::Asleep, None);
        d.assignment = Some(Assignment { name: "UNTERRICHTSNOTIZEN - BESCHWÖRUNG".into(), words: 12, target: 300 });
        let f = academy(&d);
        // The numbers end at the right edge of the strip.
        let (_, _, x1, _) = f.ink_bounds(300, 260, 100, 12).expect("numbers drawn");
        assert!((383..=388).contains(&x1), "right edge {x1}");
    }

    #[test]
    fn long_titles_stay_inside_the_box() {
        let d = MusicData {
            common: common(),
            title: "Ein wirklich sehr langer Songtitel der niemals in eine Zeile passt".into(),
            artist: "Die Beispielband".into(),
            playing: true,
            position: 83,
            length: 227,
            cover: Some(Bitmap::new(200, 200)),
            shown_ms: 5000,
        };
        let f = music(&d);
        // Outside the box on the right is untouched paper at the title's height.
        assert!((383..400).all(|x| (170..200).all(|y| !f.get(x, y))));
    }
}

/// A short note over the current screen (two lines in a framed box in the middle), e.g. BOOT
/// pressed while a ritual runs.
pub fn notice(before: &Frame, lines: (&str, &str)) -> Frame {
    let mut f = before.clone();
    let gap = 8;
    let text_w = TITLE.width(lines.0).max(TITLE.width(lines.1));
    let (w, h) = (text_w + 40, TITLE.cap() * 2 + gap + TITLE.above() * 2 + 32);
    let (x, y) = ((WIDTH - w) / 2, (crate::frame::HEIGHT - h) / 2);
    f.rect(x - 4, y - 4, w + 8, h + 8, false);
    f.frame(x, y, w, h);
    f.frame(x + 2, y + 2, w - 4, h - 4);
    let top = y + 16 + TITLE.above();
    TITLE.draw_centered(&mut f, lines.0, WIDTH / 2, top, true);
    TITLE.draw_centered(&mut f, lines.1, WIDTH / 2, top + TITLE.cap() + gap + TITLE.above(), true);
    f
}
