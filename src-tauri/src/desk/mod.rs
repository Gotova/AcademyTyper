//! The Sovereign Gate (the Waveshare board, see SOVEREIGN_GATE.md): gathers what its screens show
//! and draws them with the shared `desk-render` library. The same screens go to the preview in
//! the settings and, while a display is plugged in, over USB to the board (board.rs).

pub mod academy;
pub mod board;
pub mod calendar;
pub mod firmware;
pub mod http;
pub mod link;
pub mod music;
pub mod serial;
pub mod weather;
pub mod wifi;
pub mod wifi_link;
pub mod window;
pub mod zone;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::{Datelike, Local, Timelike};
use desk_render::scene::Pose;
use desk_render::sprite::Sprite;
use desk_render::rules::{self, Screen};
use desk_render::{rankup, ritual};
use desk_render::{AcademyData, Appointment, Assignment, CalendarData, ClockData, Common, Date, DateTime, Frame, Lang, MusicData, SkyTime, Status, StatusData, WeatherNow};
use serde::{Deserialize, Serialize};
use std::sync::mpsc::{self, Sender};
use tauri::{AppHandle, Emitter, Manager};

use crate::state::Shared;
use weather::Place;

/// The display's settings (part of the app settings).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct DeskSettings {
    /// How the display greets the user.
    pub nickname: String,
    /// "de" (default) or "en".
    pub language: String,
    /// Private calendar links (ICS / webcal), shown together.
    pub calendars: Vec<CalendarLink>,
    /// Where the weather is for.
    pub place: Option<Place>,
    /// Mark the days the writing goal was met in the calendar.
    pub show_goal_markers: bool,
    /// "HH:MM" from when it is night on the display (sleeping character, moon), and until when.
    pub night_from: String,
    pub night_to: String,
    /// Every nickname known on the display (each keeps its own progress there); the nickname
    /// above is this PC's.
    pub profiles: Vec<String>,
    /// What the display shows when nobody types: "clock" (default) or "calendar".
    pub idle_screen: String,
}

impl DeskSettings {
    /// The screen shown when nobody types.
    pub fn idle(&self) -> Screen {
        if self.idle_screen == "calendar" { Screen::Calendar } else { Screen::Clock }
    }
}

/// A calendar the user added: a name to recognise it by and its private link.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct CalendarLink {
    pub name: String,
    pub url: String,
}

impl Default for DeskSettings {
    fn default() -> Self {
        Self {
            nickname: String::new(),
            language: "de".into(),
            calendars: Vec::new(),
            place: None,
            show_goal_markers: true,
            night_from: rules::NIGHT_FROM.into(),
            night_to: rules::NIGHT_TO.into(),
            profiles: Vec::new(),
            idle_screen: "clock".into(),
        }
    }
}

impl DeskSettings {
    pub fn lang(&self) -> Lang {
        if self.language == "en" { Lang::En } else { Lang::De }
    }
}

/// Which screen the preview asks for.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum View {
    /// Follow the display's own rules (desk_render::rules), as the board does.
    Auto,
    Clock,
    Calendar,
    Academy,
    Music,
    /// The board's own status screens, to look at in the preview.
    Hello,
    Install,
    Setup,
    Connecting,
    Update,
    /// The focus ritual's screens, to look at in the preview: the focus screen, and the end of a
    /// ritual (shockwave and the numbers, the latest ritual's or example ones) over and over.
    Ritual,
    RitualEnd,
    /// A new rank (the current one) over and over, to look at in the preview.
    RankUp,
}

impl View {
    fn fixed(self) -> Option<Screen> {
        match self {
            View::Auto | View::Hello | View::Install | View::Setup | View::Connecting | View::Update | View::Ritual | View::RitualEnd | View::RankUp => None,
            View::Clock => Some(Screen::Clock),
            View::Calendar => Some(Screen::Calendar),
            View::Academy => Some(Screen::Academy),
            View::Music => Some(Screen::Music),
        }
    }
}

/// What the screens show besides the words: fetched in the background, cached here.
#[derive(Default)]
pub struct Cache {
    pub weather: Option<WeatherNow>,
    pub weather_error: Option<String>,
    weather_for: Option<Place>,
    weather_at: Option<Instant>,
    pub appointments: Vec<Appointment>,
    /// Per calendar link (by its URL): the error from the last attempt, if it failed.
    pub calendar_errors: Vec<(String, String)>,
    calendars_for: Vec<CalendarLink>,
    calendar_at: Option<Instant>,
    pub music: Option<music::NowPlaying>,
    /// The playing song's cover in black and white, and when the song started showing.
    music_cover: Option<desk_render::frame::Bitmap>,
    music_since: Option<Instant>,
    sprites: HashMap<String, Option<Sprite>>,
    /// The display plugged in now: its port and what it said about itself.
    pub board: Option<(String, desk_link::BoardInfo)>,
    /// The profiles the display keeps, as it last said (empty until it answers; older firmware
    /// never does).
    pub board_profiles: Vec<desk_link::ProfileInfo>,
    /// A firmware update running on the display: how far, in percent.
    pub updating: Option<u8>,
    /// Room temperature (tenths of a degree) and humidity (percent) from the display's sensor.
    pub climate: Option<(i32, u8)>,
    /// The display's battery charges (it is on a cable).
    pub charging: bool,
    /// A screen picked with the display's KEY button.
    pub pick: Option<rules::Pick>,
    /// The automatic view's last screen and what the rules picked then (for KEY).
    shown: Option<(Screen, Screen)>,
    /// A ritual just completed: its shockwave and numbers show until they are done (or KEY).
    ritual_done: Option<RitualDone>,
    /// BOOT was pressed during a ritual: "not possible" shows over the screen since then.
    busy_note: Option<Instant>,
    /// A new rank was reached: its animation and card show until they are done (or KEY).
    rank_up: Option<RankUp>,
    /// Which rank's animation the preview plays (None: the current rank's).
    pub preview_rank: Option<usize>,
    /// The display that last opened with its rank's animation, and when (a link that drops and
    /// comes back soon after is no new start).
    started: Option<(u64, Instant)>,
}

/// A new rank on the display.
struct RankUp {
    /// When it began to show (it waits while a ritual's end is showing).
    at: Option<Instant>,
    /// The screen it starts from.
    before: Frame,
    /// Its place in the ranks (1: the first after the start); higher ones animate longer.
    level: usize,
    lang: Lang,
    /// Reached just now, or the display starting.
    why: rankup::Occasion,
}

/// The end of a completed ritual on the display.
struct RitualDone {
    at: Instant,
    /// The focus screen at its end and the screen with its numbers.
    before: Frame,
    after: Frame,
}

pub type SharedCache = Arc<Mutex<Cache>>;

const WEATHER_EVERY: Duration = Duration::from_secs(30 * 60);
const CALENDAR_EVERY: Duration = Duration::from_secs(15 * 60);

/// Wakes the fetcher thread (after the settings changed), so it doesn't wait for its next round.
struct Wake(Mutex<Sender<()>>);

pub fn nudge(app: &AppHandle) {
    if let Some(w) = app.try_state::<Wake>() {
        let _ = w.0.lock().unwrap().send(());
    }
}

/// Starts the background work: one thread fetches weather and calendars (every 30 s it checks
/// what is due, or right away when nudged), one follows the music while the preview shows.
pub fn start(app: &AppHandle) {
    app.manage(SharedCache::default());
    let (tx, rx) = mpsc::channel();
    app.manage(Wake(Mutex::new(tx)));
    let handle = app.clone();
    std::thread::spawn(move || loop {
        if refresh(&handle) {
            // The settings window shows problems (a broken link) as soon as they are known.
            let _ = handle.emit("desk", ());
        }
        if let Err(mpsc::RecvTimeoutError::Disconnected) = rx.recv_timeout(Duration::from_secs(30)) {
            return;
        }
        while rx.try_recv().is_ok() {}
    });
    let handle = app.clone();
    std::thread::spawn(move || {
        music::init_thread();
        let cache = handle.state::<SharedCache>().inner().clone();
        loop {
            std::thread::sleep(Duration::from_secs(2));
            // Followed only while something shows it: the preview or a plugged-in display.
            let preview = handle.get_webview_window(crate::settings::LABEL).is_some();
            let wanted = preview || cache.lock().unwrap().board.is_some();
            let now = if wanted { music::now_playing() } else { None };
            let key = |m: &music::NowPlaying| (m.title.clone(), m.artist.clone());
            let new_song = {
                let c = cache.lock().unwrap();
                now.as_ref().map(|(m, _)| key(m)) != c.music.as_ref().map(key)
            };
            // The cover is read and converted once per song, outside the lock.
            let cover = if new_song { now.as_ref().and_then(|(_, props)| music::cover(props)) } else { None };
            let mut c = cache.lock().unwrap();
            if new_song {
                c.music_cover = cover;
                c.music_since = now.as_ref().map(|_| Instant::now());
            }
            c.music = now.map(|(m, _)| m);
        }
    });
}

/// Fetches whatever is due: the weather every 30 minutes, the calendars every 15, and both as
/// soon as their settings changed. Network calls happen outside the locks. Returns whether
/// anything was fetched.
fn refresh(app: &AppHandle) -> bool {
    let settings = app.state::<Shared>().lock().unwrap().data.desk.clone();
    let cache = app.state::<SharedCache>();
    let (weather_due, calendar_due) = {
        let mut c = cache.lock().unwrap();
        if settings.place.is_none() {
            (c.weather, c.weather_error, c.weather_for) = (None, None, None);
        }
        let due = |at: Option<Instant>, every| at.is_none_or(|t: Instant| t.elapsed() >= every);
        (
            settings.place.is_some() && (due(c.weather_at, WEATHER_EVERY) || c.weather_for != settings.place),
            due(c.calendar_at, CALENDAR_EVERY) || c.calendars_for != settings.calendars,
        )
    };
    if let (true, Some(place)) = (weather_due, &settings.place) {
        let result = weather::fetch(place);
        let mut c = cache.lock().unwrap();
        c.weather_at = Some(Instant::now());
        c.weather_for = Some(place.clone());
        match result {
            Ok(w) => (c.weather, c.weather_error) = (Some(w), None),
            Err(e) => c.weather_error = Some(e),
        }
    }
    if calendar_due {
        let (appointments, errors) = calendar::load(&settings.calendars, &zone::current());
        let mut c = cache.lock().unwrap();
        c.calendar_at = Some(Instant::now());
        c.calendars_for = settings.calendars.clone();
        c.appointments = appointments;
        c.calendar_errors = errors;
    }
    weather_due || calendar_due
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn now_local() -> DateTime {
    let n = Local::now();
    DateTime { date: Date::new(n.year(), n.month() as u8, n.day() as u8), hour: n.hour() as u8, minute: n.minute() as u8 }
}

/// The time the room's window shows, as in the app's windows (src/sky.ts): now, or in debug builds
/// the time of day ACADEMYTYPER_DEBUG_TIME=HH:MM pins (the clouds and stars still follow the clock).
fn sky_now() -> SkyTime {
    let n = Local::now();
    let secs = n.timestamp().max(0) as u64;
    if cfg!(debug_assertions)
        && let Ok(t) = std::env::var("ACADEMYTYPER_DEBUG_TIME")
    {
        let mut parts = t.split(':').map(|p| p.trim().parse::<f64>().unwrap_or(0.0));
        let (h, m) = (parts.next().unwrap_or(0.0), parts.next().unwrap_or(0.0));
        return SkyTime { minutes: h * 60.0 + m, secs };
    }
    SkyTime::at(n.hour() as u8, n.minute() as u8, n.second() as u8, secs)
}

/// Art from the app's sprite files (the same files the windows use), by path under public/.
fn sprite_at(app: &AppHandle, cache: &SharedCache, path: &str) -> Option<Sprite> {
    if let Some(s) = cache.lock().unwrap().sprites.get(path) {
        return s.clone();
    }
    let loaded = app.asset_resolver().get(path.to_string()).and_then(|a| decode_png(&a.bytes));
    cache.lock().unwrap().sprites.insert(path.to_string(), loaded.clone());
    loaded
}

fn decode_png(bytes: &[u8]) -> Option<Sprite> {
    let img = tauri::image::Image::from_bytes(bytes).ok()?;
    Some(Sprite::from_rgba(img.width() as i32, img.height() as i32, img.rgba()))
}

/// Draws the screen the display would show now.
pub fn render(app: &AppHandle, view: View) -> Frame {
    let shared = app.state::<Shared>();
    let cache = app.state::<SharedCache>();
    let now = now_local();
    let core = shared.lock().unwrap();
    let settings = core.data.desk.clone();
    let lang = settings.lang();
    let prefix = format!("{:04}-{:02}-", now.date.year, now.date.month);
    let goal_days: Vec<u8> = core.data.progress.goal_days.iter().filter_map(|k| k.strip_prefix(&prefix)?.parse().ok()).collect();
    // Night: the moon replaces the sun (the display stays light, like the app).
    let night = rules::is_night(now, &settings.night_from, &settings.night_to);
    let game = crate::game::view(&core.data.progress, &core.data.ritual);
    let since_word = core.last_word_at.map(|t| t.elapsed().as_secs());
    let wifi_name = core.data.wifi.as_ref().map(|w| w.ssid.to_uppercase()).unwrap_or_default();
    let (today, goal, lifetime, upgrades) = (core.today() as u64, core.data.settings.daily_goal as u64, core.data.progress.lifetime(), game.upgrades.clone());
    let wifi_set = core.data.wifi.is_some();
    drop(core);
    let (music_playing, battery, charging, offline) = {
        let c = cache.lock().unwrap();
        let (battery, offline) = board::corner(c.board.as_ref().map(|(_, info)| info), wifi_set);
        (c.music.as_ref().is_some_and(|m| m.playing), battery, c.charging, offline)
    };
    // Charging: the bars fill up one a second.
    let charging = (battery.is_some() && charging).then(|| (now_ms() / 1000) as u32);
    let common = Common { lang, now, battery, charging, offline };

    let status = match view {
        View::Hello => Some(Status::Hello),
        View::Install => Some(Status::Install),
        View::Setup => Some(Status::Setup),
        View::Connecting => Some(Status::Connecting { network: wifi_name }),
        // The bar fills up every 6 seconds in the preview.
        View::Update => Some(Status::Update { progress: (now_ms() % 6000) as f32 / 6000.0 }),
        _ => None,
    };
    if let Some(status) = status {
        let character = sprite_at(app, &cache, &format!("sprites/characters/{}_idle.png", game.character));
        return desk_render::status(&StatusData { common, status, character });
    }
    let typing = || sprite_at(app, &cache, &format!("sprites/characters/{}_typing.png", game.character));
    let snow = desk_render::scene::snows(&game.character).then(now_ms);
    let ritual_left = game.ritual.as_ref().map(|r| (r.started + crate::game::ritual_secs()).saturating_sub(crate::game::unix_now()) as u32);
    let focus = |left: u32| ritual::focus(&ritual::FocusData { typing: typing(), frame: (now_ms() / 140 % 1_000_000) as u32, left, snow });
    match view {
        View::Auto => {
            if let Some(frame) = ritual_end_frame(&cache).or_else(|| rank_up_frame(&cache)) {
                return frame;
            }
            if busy_note_on(&cache) {
                // The academy view is the ritual's focus screen while one runs.
                return desk_render::screens::notice(&render(app, View::Academy), lang.texts().ritual_busy);
            }
        }
        View::RankUp => {
            // Over and over: the animation of the rank picked in the preview (the current one
            // at first), then the card for 3 seconds.
            let level = cache.lock().unwrap().preview_rank.unwrap_or(crate::game::rank_index(lifetime)).clamp(1, crate::game::RANKS.len() - 1);
            let before = render(app, View::Academy);
            let t = now_ms() % (rankup::timing(level, rankup::Occasion::NewRank).animation_ms + 3000);
            return rankup::rank_up(&before, lang, level, crate::game::RANKS[level].0, t, rankup::Occasion::NewRank);
        }
        View::Ritual => return focus(ritual_left.unwrap_or(42 * 60 + 13)),
        View::RitualEnd => {
            // Over and over: the shockwave, then the numbers for 3 seconds.
            let after = {
                let core = shared.lock().unwrap();
                match core.data.progress.ritual_log().last() {
                    Some(r) => summary(&core.data.progress, r),
                    None => ritual::example(now),
                }
            };
            let t = now_ms() % (ritual::SHOCKWAVE_MS + 3000);
            return ritual::shockwave(&focus(0), &ritual::after(lang, &after), t);
        }
        _ => {}
    }
    // During a ritual: only the writing student and the time left.
    if let (Some(left), View::Auto | View::Academy) = (ritual_left, view) {
        return focus(left);
    }
    let screen = view.fixed().unwrap_or_else(|| {
        // The rules pick, unless KEY picked clock or calendar and the rules haven't moved on.
        let auto = rules::auto_screen(since_word, game.ritual.is_some(), music_playing, settings.idle());
        let mut c = cache.lock().unwrap();
        let screen = c.pick.filter(|_| game.ritual.is_none()).and_then(|p| p.screen(auto)).unwrap_or(auto);
        if screen == auto {
            c.pick = None;
        }
        c.shown = Some((screen, auto));
        screen
    });
    match screen {
        Screen::Calendar => {
            let appointments = cache.lock().unwrap().appointments.clone();
            desk_render::calendar(&CalendarData { common, goal_days, show_goals: settings.show_goal_markers, appointments })
        }
        Screen::Academy => {
            let art = academy::scene_art(&game.location, &game.character, &upgrades, |p| sprite_at(app, &cache, p));
            // Asleep: the display zooms in (also during a ritual).
            let asleep = rules::asleep(since_word);
            let ms = now_ms();
            desk_render::academy(&AcademyData {
                common,
                room_name: academy::room_name(&game.location),
                art,
                pose: if asleep { Pose::Asleep } else { Pose::Writing },
                // About 7 animation steps a second, like the app's writing loop.
                frame: (ms / 140 % 1_000_000) as u32,
                sky: sky_now(),
                words_today: today,
                daily_goal: goal,
                assignment: game.assignment.as_ref().map(|a| Assignment {
                    name: format!("{} - {}", academy::tier_name(a.tier), academy::subject_name(a.subject)),
                    words: a.words as u64,
                    target: a.target as u64,
                }),
                crowns: game.crowns,
                rank: game.rank_name.to_uppercase(),
                next_rank: game.next_rank_at.map(|at| (crate::game::RANKS[game.rank + 1].0.to_uppercase(), at)),
                rank_from: game.rank_from,
                lifetime,
                ritual_left,
            })
        }
        Screen::Music => {
            let c = cache.lock().unwrap();
            match &c.music {
                Some(m) => desk_render::music(&MusicData {
                    common,
                    title: m.title.clone(),
                    artist: m.artist.clone(),
                    playing: m.playing,
                    position: m.position,
                    length: m.length,
                    cover: c.music_cover.clone(),
                    shown_ms: c.music_since.map_or(0, |t| t.elapsed().as_millis() as u64),
                }),
                None => {
                    drop(c);
                    render(app, View::Clock)
                }
            }
        }
        Screen::Clock => {
            let pose = if night { "sleeping" } else { "idle" };
            let character = sprite_at(app, &cache, &format!("sprites/characters/{}_{pose}.png", game.character));
            let (weather, room) = {
                let c = cache.lock().unwrap();
                (c.weather, c.climate)
            };
            desk_render::clock(&ClockData {
                common,
                nickname: settings.nickname.clone(),
                night,
                weather,
                room,
                words_today: today,
                daily_goal: goal,
                character,
                snow: desk_render::scene::snows(&game.character).then(now_ms),
            })
        }
    }
}

/// A ritual was completed: the display plays the shockwave and shows its numbers.
pub fn ritual_completed(app: &AppHandle, record: &crate::game::RitualRecord) {
    let shared = app.state::<Shared>();
    let (summary, lang, character) = {
        let core = shared.lock().unwrap();
        (summary(&core.data.progress, record), core.data.desk.lang(), record.character.clone())
    };
    let cache = app.state::<SharedCache>();
    let typing = sprite_at(app, &cache, &format!("sprites/characters/{character}_typing.png"));
    let snow = desk_render::scene::snows(&character).then(now_ms);
    let before = ritual::focus(&ritual::FocusData { typing, frame: 0, left: 0, snow });
    let after = ritual::after(lang, &summary);
    cache.lock().unwrap().ritual_done = Some(RitualDone { at: Instant::now(), before, after });
}

/// The shockwave or the numbers while a completed ritual is showing (and forgets it after).
fn ritual_end_frame(cache: &SharedCache) -> Option<Frame> {
    let mut c = cache.lock().unwrap();
    let done = c.ritual_done.as_ref()?;
    let ms = done.at.elapsed().as_millis() as u64;
    if ms >= ritual::SHOCKWAVE_MS + ritual::AFTER_MS {
        c.ritual_done = None;
        return None;
    }
    Some(ritual::shockwave(&done.before, &done.after, ms))
}

/// The shockwave or a new rank's animation is running (the board then gets frames more often).
pub fn animating(cache: &SharedCache) -> bool {
    let c = cache.lock().unwrap();
    let wave = c.ritual_done.as_ref().is_some_and(|d| d.at.elapsed().as_millis() < ritual::SHOCKWAVE_MS as u128);
    let rank = c.rank_up.as_ref().is_some_and(|r| r.at.is_none_or(|at| at.elapsed().as_millis() < rankup::timing(r.level, r.why).animation_ms as u128));
    wave || rank
}

/// How long the "not possible during a ritual" note stays.
const BUSY_NOTE: Duration = Duration::from_secs(3);

/// BOOT was pressed during a ritual: the display says it can't start another one.
pub fn show_busy_note(cache: &SharedCache) {
    cache.lock().unwrap().busy_note = Some(Instant::now());
}

/// Whether the "not possible" note shows now (and forgets it after).
fn busy_note_on(cache: &SharedCache) -> bool {
    let mut c = cache.lock().unwrap();
    let on = c.busy_note.is_some_and(|at| at.elapsed() < BUSY_NOTE);
    if !on {
        c.busy_note = None;
    }
    on
}

/// KEY on the display: closes a completed ritual's numbers, else a new rank's card. Returns
/// whether one was showing.
pub fn close_ritual_end(cache: &SharedCache) -> bool {
    let mut c = cache.lock().unwrap();
    c.ritual_done.take().is_some() || c.rank_up.take().is_some()
}

/// The typing reached rank `level` (its place in game::RANKS): the display plays its animation and
/// shows its card.
pub fn rank_reached(app: &AppHandle, level: usize) {
    let before = render(app, View::Auto);
    let lang = app.state::<Shared>().lock().unwrap().data.desk.lang();
    app.state::<SharedCache>().lock().unwrap().rank_up = Some(RankUp { at: None, before, level, lang, why: rankup::Occasion::NewRank });
}

/// A display that connects again within this long did not start anew.
const RESTART_AFTER: Duration = Duration::from_secs(120);

/// The display starts (or connects to this PC): from the second rank on it opens with the current
/// rank's animation and a "Your Rank:" card. Not before the setup, nor over a new rank's.
pub fn display_started(app: &AppHandle, board_id: u64) {
    let cache = app.state::<SharedCache>();
    {
        let mut c = cache.lock().unwrap();
        let again = c.started.is_some_and(|(id, at)| id == board_id && at.elapsed() < RESTART_AFTER);
        c.started = Some((board_id, Instant::now()));
        if again {
            return;
        }
    }
    let shared = app.state::<Shared>();
    let (level, lang, set_up) = {
        let core = shared.lock().unwrap();
        (crate::game::rank_index(core.data.progress.lifetime()), core.data.desk.lang(), !core.data.desk.nickname.is_empty())
    };
    if !set_up || level < 2 || cache.lock().unwrap().rank_up.is_some() {
        return;
    }
    let level = level.min(crate::game::RANKS.len() - 1);
    let before = render(app, View::Auto);
    let mut c = cache.lock().unwrap();
    if c.rank_up.is_none() {
        c.rank_up = Some(RankUp { at: None, before, level, lang, why: rankup::Occasion::Start });
    }
}

/// A new rank's animation or card while it is showing (and forgets it after). It starts once
/// nothing else is in front of it.
fn rank_up_frame(cache: &SharedCache) -> Option<Frame> {
    let mut c = cache.lock().unwrap();
    let r = c.rank_up.as_mut()?;
    let ms = r.at.get_or_insert_with(Instant::now).elapsed().as_millis() as u64;
    if ms < rankup::timing(r.level, r.why).total_ms {
        return Some(rankup::rank_up(&r.before, r.lang, r.level, crate::game::RANKS[r.level].0, ms, r.why));
    }
    c.rank_up = None;
    None
}

/// A recorded ritual as the display shows it.
pub fn summary(p: &crate::game::Progress, r: &crate::game::RitualRecord) -> ritual::Summary {
    let zone = zone::current();
    let earlier: Vec<&crate::game::RitualRecord> = p.ritual_log().into_iter().filter(|o| o.started < r.started).collect();
    ritual::Summary {
        number: p.ritual_number(r.started),
        start: zone.local(r.started as i64),
        end: zone.local((r.started + r.seconds as u64) as i64),
        words: r.words as u64,
        wpm: r.wpm(),
        crowns: r.crowns,
        per_minute: r.per_minute.clone(),
        best_minute: r.best_minute(),
        best_five: r.best_five(),
        keys: r.keys as u64,
        correction_percent: r.correction_percent(),
        longest_flow_secs: r.longest_flow,
        pauses: r.pauses,
        longest_pause_secs: r.longest_pause,
        active_secs: r.active_secs,
        seconds: r.seconds,
        assignment_words: r.assignment_words as u64,
        word_length_tenths: r.word_length_tenths(),
        room: academy::room_name(&r.location),
        best: r.best(&earlier).map(|b| match b {
            progress::RitualBest::Words => ritual::Best::Words,
            progress::RitualBest::BestMinute => ritual::Best::BestMinute,
            progress::RitualBest::LongestFlow => ritual::Best::LongestFlow,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_saves_get_desk_defaults() {
        let s: crate::state::SaveData = serde_json::from_str("{\"settings\": {\"dailyGoal\": 900}}").unwrap();
        assert_eq!(s.desk, DeskSettings::default());
        assert_eq!(s.desk.lang(), Lang::De);
    }
}

/// Real network checks (run with `cargo test -- --ignored`): they reach Open-Meteo and a
/// public Google holiday calendar, and send nothing about the user.
#[cfg(test)]
mod online {
    use super::*;

    #[test]
    #[ignore]
    fn weather_and_place_search() {
        let places = weather::search("Hannover", "de").expect("place search");
        assert!(!places.is_empty());
        let w = weather::fetch(&places[0]).expect("weather");
        assert!(w.low <= w.high, "{w:?}");
        println!("{} -> {w:?}", places[0].name);
    }

    #[test]
    #[ignore]
    fn public_calendar_link() {
        let url = "https://calendar.google.com/calendar/ical/de.german%23holiday%40group.v.calendar.google.com/public/basic.ics".to_string();
        let (list, errors) = calendar::load(&[CalendarLink { name: "Feiertage".into(), url }], &zone::current());
        assert!(errors.is_empty(), "{errors:?}");
        assert!(!list.is_empty());
        for o in list.iter().take(5) {
            println!("{:?} {}", o.start, o.title);
        }
    }
}

/// The AcademyTyper view with the app's real art, as the preview draws it while you type.
#[cfg(test)]
mod academy_view {
    use super::*;

    #[test]
    fn draws_every_frame_with_the_real_art() {
        let load = |p: &str| std::fs::read(format!("../public/{p}")).ok().and_then(|b| decode_png(&b));
        let upgrades = crate::game::Upgrades { quill: 3, insight: 1, capacity: 1 };
        let art = academy::scene_art("dorm", "apprentice", &upgrades, load);
        assert!(art.room.is_some() && art.typing.is_some(), "art found");
        for pose in [Pose::Writing, Pose::Asleep] {
            for frame in [0u32, 1, 7, 8, 13, 1_000_000, u32::MAX] {
                let d = AcademyData {
                    common: Common { lang: Lang::De, now: DateTime { date: Date::new(2026, 12, 7), hour: 14, minute: 5 }, battery: None, charging: None, offline: false },
                    room_name: academy::room_name("dorm"),
                    art: art.clone(),
                    pose,
                    frame,
                    sky: SkyTime::at(14, 5, 0, 0),
                    words_today: 1234,
                    daily_goal: 500,
                    assignment: Some(Assignment { name: "ESSAY - SORCERY".into(), words: 1475, target: 3000 }),
                    crowns: 12_345,
                    rank: "APPRENTICE".into(),
                    next_rank: Some(("MAGE".into(), 20_000)),
                    rank_from: 0,
                    lifetime: 5_000,
                    ritual_left: None,
                };
                let _ = desk_render::academy(&d);
            }
        }
    }
}
