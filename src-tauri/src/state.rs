//! Save data, settings and the shared in-memory state.
//!
//! Progress (words, Crowns, upgrades, the shelf...) is kept as the shared progress of
//! crates/progress, in which this PC has its own counters under its device id, so copies from
//! other PCs and the Sovereign Gate can be merged in (SOVEREIGN_GATE.md 8.6).

use crate::game::{Finished, Game, GameView, Progress, Ritual};
use chrono::{Duration, Local};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration as StdDuration, Instant};

const AUTOSAVE_EVERY: StdDuration = StdDuration::from_secs(30);

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Full,
    Mini,
    Tray,
    /// The spellbook on its own (never saved: the mode it was opened from is).
    Book,
}

impl Mode {
    pub fn next(self) -> Self {
        match self {
            Mode::Full | Mode::Book => Mode::Mini,
            Mode::Mini => Mode::Tray,
            Mode::Tray => Mode::Full,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub mode: Mode,
    pub daily_goal: u32,
    /// Hour at which a new day starts (late-night writing still counts as "today").
    pub day_rollover_hour: u32,
    pub fullscreen_auto_hide: bool,
    pub paused: bool,
    /// Launch at Windows sign-in (a value under the current user's Run key).
    pub start_with_windows: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: Mode::Full,
            daily_goal: 500,
            day_rollover_hour: 4,
            fullscreen_auto_hide: true,
            paused: false,
            start_with_windows: false,
        }
    }
}

/// Window positions in physical pixels, per mode.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct WindowPositions {
    pub full: Option<(i32, i32)>,
    pub mini: Option<(i32, i32)>,
    pub book: Option<(i32, i32)>,
}

/// The save file's layout: 2 since progress is kept per device (2026-12-08).
pub const SAVE_VERSION: u32 = 2;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct SaveData {
    pub version: u32,
    /// This PC's id in the progress, made up on first start.
    pub device: String,
    /// Everything earned, shared with the other PCs and the display (per day words, Crowns,
    /// upgrades, the shelf...).
    pub progress: Progress,
    /// The focus ritual running on this PC (rituals are not shared until they are completed).
    pub ritual: Option<Ritual>,
    /// The app version that last ran (to say "updated" once after an update).
    pub last_version: String,
    pub settings: Settings,
    pub windows: WindowPositions,
    /// The Sovereign Gate's settings (kept apart from `settings`, which every window gets with
    /// each update).
    pub desk: crate::desk::DeskSettings,
    /// The network the Sovereign Gate joins. Its password never leaves the Rust side.
    pub wifi: Option<crate::desk::wifi::WifiSettings>,
    /// Sovereign Gates this PC has set up (by board id); a new one opens the setup window.
    pub known_boards: Vec<u64>,
    /// The Wi-Fi link's secret per board (board id, secret), from pairing over USB.
    pub board_secrets: Vec<(u64, [u8; 32])>,
}

impl Default for SaveData {
    fn default() -> Self {
        Self {
            version: SAVE_VERSION,
            device: String::new(),
            progress: Progress::default(),
            ritual: None,
            last_version: String::new(),
            settings: Settings::default(),
            windows: WindowPositions::default(),
            desk: crate::desk::DeskSettings::default(),
            wifi: None,
            known_boards: Vec::new(),
            board_secrets: Vec::new(),
        }
    }
}

impl SaveData {
    /// The game, as this PC changes it.
    pub fn game(&mut self) -> Game<'_> {
        Game { p: &mut self.progress, device: &self.device, ritual: &mut self.ritual }
    }

    /// This PC's own counters.
    pub fn mine(&mut self) -> &mut progress::Device {
        self.progress.device(&self.device)
    }
}

/// A new device id: 16 hex digits from the clock and the process, unique enough among a
/// person's few PCs.
fn new_device_id() -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (std::time::SystemTime::now(), std::process::id(), Instant::now()).hash(&mut h);
    format!("{:016x}", h.finish())
}

pub fn day_key(rollover_hour: u32) -> String {
    (Local::now() - Duration::hours(rollover_hour as i64))
        .format("%Y-%m-%d")
        .to_string()
}

fn data_dir() -> PathBuf {
    // Lets test runs use a throwaway folder instead of the real save.
    if let Some(dir) = std::env::var_os("ACADEMYTYPER_DATA_DIR") {
        return PathBuf::from(dir);
    }
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("AcademyTyper")
}

pub fn save_path() -> PathBuf {
    data_dir().join("save.json")
}

/// Loads the save file, and whether there was one. A corrupt file is kept as a backup instead
/// of being overwritten.
pub fn load() -> (SaveData, bool) {
    let path = save_path();
    let Ok(text) = std::fs::read_to_string(&path) else {
        return (with_device(SaveData::default()), false);
    };
    (load_text(&path, &text), true)
}

fn load_text(path: &std::path::Path, text: &str) -> SaveData {
    match parse(text) {
        Ok(data) => {
            if data.converted {
                // The first start after the update keeps the old file next to the new one, and
                // writes the new one right away, so this PC keeps the device id it just got.
                let _ = std::fs::copy(path, path.with_file_name("save.v1-backup.json"));
                let data = with_device(data.data);
                if let Err(err) = store(&data) {
                    eprintln!("could not save the converted progress: {err}");
                }
                return data;
            }
            with_device(data.data)
        }
        Err(err) => {
            let stamp = Local::now().format("%Y%m%d-%H%M%S");
            let backup = path.with_file_name(format!("save.corrupt-{stamp}.json"));
            eprintln!("save file unreadable ({err}), moved to {}", backup.display());
            let _ = std::fs::rename(path, &backup);
            with_device(SaveData::default())
        }
    }
}

/// Gives a save without a device id (a new install) one and writes it, so the id stays.
fn with_device(mut data: SaveData) -> SaveData {
    if data.device.is_empty() {
        data.device = new_device_id();
        if let Err(err) = store(&data) {
            eprintln!("could not save: {err}");
        }
    }
    data
}

struct Parsed {
    data: SaveData,
    /// Converted from a version 1 save.
    converted: bool,
}

fn parse(text: &str) -> serde_json::Result<Parsed> {
    // Some editors (and Windows PowerShell) write a UTF-8 byte-order mark; JSON parsers reject it.
    let mut value: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
    migrate(&mut value);
    let old = value.get("progress").is_none();
    let legacy: Option<Legacy> = if old { Some(serde_json::from_value(value.clone())?) } else { None };
    let mut data: SaveData = serde_json::from_value(value)?;
    if let Some(legacy) = legacy {
        data.device = new_device_id();
        data.version = SAVE_VERSION;
        (data.progress, data.ritual) = legacy.convert(&data.device, data.settings.daily_goal);
    }
    Ok(Parsed { data, converted: old })
}

/// A version 1 save: one PC's totals, before progress was kept per device.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Legacy {
    lifetime_words: u64,
    days: BTreeMap<String, u32>,
    active_ms: BTreeMap<String, u64>,
    goal_days: BTreeSet<String>,
    key_counts: BTreeMap<u16, u64>,
    game: LegacyGame,
}

#[derive(Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LegacyGame {
    crowns: u64,
    crown_fraction: f64,
    assignment: Option<LegacyAssignment>,
    shelf: Vec<Finished>,
    upgrades: crate::game::Upgrades,
    rituals_completed: u32,
    ritual: Option<Ritual>,
    character: String,
    location: String,
}

impl Default for LegacyGame {
    fn default() -> Self {
        // What a version 1 save without game data started with.
        let first = progress::FIRST_ASSIGNMENT;
        Self {
            crowns: 0,
            crown_fraction: 0.0,
            assignment: Some(LegacyAssignment { tier: first.tier, subject: first.subject, words: 0 }),
            shelf: Vec::new(),
            upgrades: Default::default(),
            rituals_completed: 0,
            ritual: None,
            character: "apprentice".into(),
            location: "dorm".into(),
        }
    }
}

#[derive(Deserialize)]
struct LegacyAssignment {
    tier: crate::game::Tier,
    subject: crate::game::Subject,
    words: u32,
}

impl Legacy {
    /// Everything becomes this PC's: its days, keys, words and Crowns, the upgrades and the
    /// shelf. Nothing is lost; the Crowns stay exactly what they were.
    fn convert(self, device: &str, goal: u32) -> (Progress, Option<Ritual>) {
        use crate::game::{RITUAL_CROWNS, Upgrade};
        let mut p = Progress::default();
        let g = self.game;
        for (i, f) in g.shelf.into_iter().enumerate() {
            p.shelf.insert(i as u64 + 1, f);
        }
        for u in Upgrade::ALL {
            p.upgrades.extend((1..=g.upgrades.level(u)).map(|l| (u, l)));
        }
        // Saves from before goal days were kept: rebuilt once from the daily counts.
        p.goal_days = if self.goal_days.is_empty() { self.days.iter().filter(|(_, w)| **w >= goal).map(|(k, _)| k.clone()).collect() } else { self.goal_days };
        let mine = p.device(device);
        for (day, words) in &self.days {
            // Days without measured time stay out of the writing speed (active_ms 0).
            let active_ms = self.active_ms.get(day).copied().unwrap_or(0);
            mine.days.insert(day.clone(), progress::DayCount { words: *words, active_ms, goal });
        }
        mine.lifetime = self.lifetime_words;
        mine.keys = self.key_counts;
        mine.rituals = g.rituals_completed;
        // Crowns are now worked out from what was earned; the words' share is what makes the
        // old balance come out the same.
        let payouts: u64 = p.shelf.values().map(|f| f.crowns).sum();
        let others = payouts as i64 + (g.rituals_completed as u64 * RITUAL_CROWNS) as i64 - p.spent() as i64;
        let words_share = g.crowns as i64 - others;
        p.device(device).crowns_milli = words_share * 1000 + (g.crown_fraction * 1000.0).floor() as i64;
        if let Some(a) = g.assignment {
            let id = p.shelf.len() as u64 + 1;
            p.device(device).assignment_words.insert(id, a.words);
            p.assignment.set(Some(progress::Current { id, tier: a.tier, subject: a.subject }), 1, device);
        } else {
            p.assignment.set(None, 1, device);
        }
        p.character.set(g.character, 1, device);
        p.location.set(g.location, 1, device);
        (p, g.ritual)
    }
}

/// Brings saves from older versions up to date before they are read.
fn migrate(save: &mut serde_json::Value) {
    use serde_json::{Value, json};
    let Some(save) = save.as_object_mut() else { return };
    // The Sovereign Gate's settings used to sit inside the app settings, with the Wi-Fi inside them.
    let old_desk = save.get_mut("settings").and_then(Value::as_object_mut).and_then(|s| s.remove("desk"));
    if let Some(mut desk) = old_desk {
        if let Some(wifi) = desk.as_object_mut().and_then(|d| d.remove("wifi")) {
            save.entry("wifi").or_insert(wifi);
        }
        save.entry("desk").or_insert(desk);
    }
    // Calendar links used to be plain links; now each has a name.
    if let Some(desk) = save.get_mut("desk").and_then(Value::as_object_mut) {
        let english = desk.get("language").and_then(Value::as_str) == Some("en");
        if let Some(Value::Array(list)) = desk.get_mut("calendars") {
            for (i, entry) in list.iter_mut().enumerate() {
                if let Value::String(url) = entry {
                    let name = format!("{} {}", if english { "Calendar" } else { "Kalender" }, i + 1);
                    *entry = json!({ "name": name, "url": url });
                }
            }
        }
    }
}

/// Writes atomically: temp file first, then rename over the old save.
pub fn store(data: &SaveData) -> std::io::Result<()> {
    let path = save_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(data)?)?;
    std::fs::rename(&tmp, &path)
}

/// What the windows need to draw themselves. Sent with every "stats" event.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub today: u32,
    pub lifetime: u64,
    /// Counting is paused (by the user or by a fullscreen app).
    pub paused: bool,
    /// A counted letter key was pressed since the last event.
    pub typed: bool,
    pub settings: Settings,
    pub game: GameView,
}

pub struct Core {
    pub data: SaveData,
    pub dirty: bool,
    pub last_save: Instant,
    /// A fullscreen app is in the foreground.
    pub fullscreen: bool,
    /// When the last counted word arrived (for active writing time).
    pub last_word_at: Option<Instant>,
    /// Small mode has dissolved after a while without typing and is hidden until the next word.
    pub mini_faded: bool,
    /// The mode to save while the app shows another one by itself (tray mode because a display
    /// was plugged in at start): the next start without a display uses the mode the user left.
    pub keep_mode: Option<Mode>,
    /// The mode spellbook mode was opened from (Back returns there).
    pub book_return: Option<Mode>,
}

pub type Shared = Arc<Mutex<Core>>;

impl Core {
    pub fn new(data: SaveData) -> Self {
        Self { data, dirty: false, last_save: Instant::now(), fullscreen: false, last_word_at: None, mini_faded: false, keep_mode: None, book_return: None }
    }

    pub fn today(&self) -> u32 {
        self.data.progress.day_words(&day_key(self.data.settings.day_rollover_hour))
    }

    pub fn fullscreen_hidden(&self) -> bool {
        self.fullscreen && self.data.settings.fullscreen_auto_hide
    }

    /// Whether a window should be on screen now (hidden behind fullscreen apps, and small mode
    /// while it has faded).
    pub fn window_visible(&self, label: &str) -> bool {
        !self.fullscreen_hidden() && !(label == crate::modes::MINI && self.mini_faded)
    }

    pub fn counting_paused(&self) -> bool {
        self.data.settings.paused || self.fullscreen_hidden()
    }

    /// Counts real words everywhere: today, lifetime, and the game. Returns any assignments
    /// these words finished.
    pub fn add_words(&mut self, n: u32) -> Option<Finished> {
        let key = day_key(self.data.settings.day_rollover_hour);
        // Active writing time: short gaps between words count, breaks do not.
        let now = Instant::now();
        let gap = self.last_word_at.map(|prev| now.duration_since(prev).as_millis() as u64).filter(|g| *g < crate::stats::ACTIVE_GAP_MS).unwrap_or(0);
        self.last_word_at = Some(now);
        self.dirty = true;
        let goal = self.data.settings.daily_goal;
        self.data.game().add_words(n, &key, gap, goal, crate::game::unix_now())
    }

    /// Takes in another copy of this profile's progress (another PC's, or the display's) and
    /// finishes an assignment their words completed together.
    pub fn merge(&mut self, other: &Progress) -> Option<Finished> {
        self.data.progress.merge(other);
        self.dirty = true;
        let key = day_key(self.data.settings.day_rollover_hour);
        self.data.game().finish_due(&key, crate::game::unix_now())
    }

    pub fn snapshot(&self, typed: bool) -> Snapshot {
        Snapshot {
            today: self.today(),
            lifetime: self.data.progress.lifetime(),
            paused: self.counting_paused(),
            typed,
            settings: self.data.settings.clone(),
            game: crate::game::view(&self.data.progress, &self.data.ritual),
        }
    }

    pub fn stats(&self) -> crate::stats::Stats {
        let p = &self.data.progress;
        let mut s = crate::stats::compute(&p.days(), &p.active_ms(), &p.goal_days, p.lifetime(), &day_key(self.data.settings.day_rollover_hour));
        // Labels for every main-block key (so the keyboard can be drawn) plus any other key used.
        let keys = p.keys();
        let codes: BTreeSet<u16> = (0x01..=0x58).chain(keys.keys().copied()).collect();
        s.keys = codes
            .into_iter()
            .map(|code| crate::stats::KeyStat { code, label: crate::counter::key_label(code), count: keys.get(&code).copied().unwrap_or(0) })
            .collect();
        s
    }

    /// Returns a copy to write (outside the lock) when a save is due.
    pub fn take_save(&mut self, force: bool) -> Option<SaveData> {
        if !self.dirty || (!force && self.last_save.elapsed() < AUTOSAVE_EVERY) {
            return None;
        }
        self.dirty = false;
        self.last_save = Instant::now();
        let mut copy = self.data.clone();
        if let Some(mode) = self.keep_mode {
            copy.settings.mode = mode;
        }
        Some(copy)
    }
}

/// Saves now if anything changed.
pub fn persist(shared: &Shared, force: bool) {
    let copy = shared.lock().unwrap().take_save(force);
    if let Some(data) = copy
        && let Err(err) = store(&data) {
            eprintln!("could not save: {err}");
        }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_save_with_byte_order_mark() {
        let data = parse("\u{feff}{\"lifetimeWords\": 42}").unwrap().data;
        assert_eq!(data.progress.lifetime(), 42);
    }

    #[test]
    fn tray_start_for_the_display_keeps_the_saved_mode() {
        let mut core = Core::new(SaveData::default());
        core.data.settings.mode = Mode::Tray;
        core.keep_mode = Some(Mode::Full);
        core.dirty = true;
        assert_eq!(core.take_save(true).unwrap().settings.mode, Mode::Full);
        assert_eq!(core.snapshot(false).settings.mode, Mode::Tray, "the tray menu shows what is on screen");
    }

    #[test]
    fn missing_fields_fall_back_to_defaults() {
        let data = parse("{\"settings\": {\"dailyGoal\": 900}}").unwrap().data;
        assert_eq!(data.settings.daily_goal, 900);
        assert_eq!(data.settings.day_rollover_hour, 4);
    }

    #[test]
    fn old_desk_settings_move_out_of_the_app_settings() {
        let data = parse(r#"{"settings": {"dailyGoal": 700, "desk": {"nickname": "Alex", "language": "en",
            "calendars": ["https://a.example/one.ics", "webcal://b.example/two"], "wifi": {"ssid": "Home", "password": "00ff"}}}}"#)
        .unwrap()
        .data;
        assert_eq!(data.settings.daily_goal, 700);
        assert_eq!(data.desk.nickname, "Alex");
        let names: Vec<_> = data.desk.calendars.iter().map(|c| (c.name.as_str(), c.url.as_str())).collect();
        assert_eq!(names, [("Calendar 1", "https://a.example/one.ics"), ("Calendar 2", "webcal://b.example/two")]);
        assert_eq!(data.wifi.map(|w| w.ssid), Some("Home".to_string()));
    }

    #[test]
    fn old_theme_settings_are_ignored() {
        // Saves from before the app became always light still load.
        let data = parse("{\"settings\": {\"theme\": \"dark\", \"darkFrom\": \"20:00\", \"rankAura\": false, \"dailyGoal\": 700}}").unwrap().data;
        assert_eq!(data.settings.daily_goal, 700);
    }

    /// A version 1 save as the app wrote it before 2026-12-08.
    const V1: &str = r#"{
        "version": 1, "lifetimeWords": 5400,
        "days": {"2026-12-01": 600, "2026-12-02": 300, "2026-12-03": 4500},
        "activeMs": {"2026-12-03": 1800000},
        "goalDays": ["2026-12-01", "2026-12-03"],
        "keyCounts": {"30": 120, "57": 900},
        "settings": {"dailyGoal": 500},
        "game": {
            "crowns": 412, "crownFraction": 0.5,
            "assignment": {"tier": "homeworkScroll", "subject": "alchemy", "words": 640},
            "shelf": [
                {"tier": "lessonNotes", "subject": "sorcery", "grade": "good", "crowns": 20, "day": "2026-12-01"},
                {"tier": "homeworkScroll", "subject": "evocation", "grade": "excellent", "crowns": 78, "day": "2026-12-03"}
            ],
            "upgrades": {"quill": 2, "insight": 1, "capacity": 0},
            "ritualsCompleted": 3, "ritual": {"started": 100, "lastWord": 160, "words": 12},
            "character": "apprentice", "location": "library", "rng": 99
        }
    }"#;

    #[test]
    fn version_1_saves_convert_without_losing_anything() {
        let parsed = parse(V1).unwrap();
        assert!(parsed.converted);
        let d = parsed.data;
        let p = &d.progress;
        assert_eq!(d.version, SAVE_VERSION);
        assert_eq!(p.devices.len(), 1, "everything is this PC's");
        assert!(p.devices.contains_key(&d.device));
        assert_eq!(p.lifetime(), 5400);
        assert_eq!(p.day_words("2026-12-03"), 4500);
        assert_eq!(p.active_ms().len(), 1, "only the measured day counts for the speed");
        assert_eq!(p.goal_days.len(), 2);
        assert_eq!(p.keys()[&57], 900);
        assert_eq!(p.levels(), crate::game::Upgrades { quill: 2, insight: 1, capacity: 0 });
        assert_eq!(p.rituals(), 3);
        assert_eq!(p.shelf_in_order().iter().map(|f| f.crowns).collect::<Vec<_>>(), [20, 78]);
        let v = crate::game::view(p, &d.ritual);
        assert_eq!(v.crowns, 412, "the balance stays the same");
        let a = v.assignment.unwrap();
        assert_eq!((a.tier, a.words), (crate::game::Tier::HomeworkScroll, 640));
        assert_eq!(v.location, "library");
        assert_eq!(d.ritual.as_ref().map(|r| r.words), Some(12));
        // Read again as version 2, nothing changes.
        let again = parse(&serde_json::to_string(&d).unwrap()).unwrap();
        assert!(!again.converted);
        assert_eq!(again.data.progress, d.progress);
        assert_eq!(again.data.device, d.device);
    }

    #[test]
    fn version_1_saves_without_goal_days_get_them_once() {
        let d = parse(r#"{"days": {"2026-12-01": 600, "2026-12-02": 300}, "settings": {"dailyGoal": 500}}"#).unwrap().data;
        assert_eq!(d.progress.goal_days.iter().collect::<Vec<_>>(), ["2026-12-01"]);
    }

    #[test]
    fn version_1_saves_without_game_data_start_the_first_assignment() {
        let d = parse("{}").unwrap().data;
        let v = crate::game::view(&d.progress, &d.ritual);
        assert_eq!(v.assignment.unwrap().tier, crate::game::Tier::LessonNotes);
    }

    #[test]
    fn crowns_keep_counting_after_the_conversion() {
        let mut d = parse(V1).unwrap().data;
        // Quill 2: 0.15 Crowns a word, on top of the half Crown left over.
        d.game().add_words(10, "2026-12-08", 0, 500, 1_000);
        assert_eq!(crate::game::view(&d.progress, &d.ritual).crowns, 414);
    }
}
