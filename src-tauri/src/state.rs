//! Save data, settings and the shared in-memory state.

use crate::game::{Finished, GameState, GameView};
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
}

impl Mode {
    pub fn next(self) -> Self {
        match self {
            Mode::Full => Mode::Mini,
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
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct SaveData {
    pub version: u32,
    pub lifetime_words: u64,
    /// Words per day, keyed by "YYYY-MM-DD" (after applying the rollover hour).
    pub days: BTreeMap<String, u32>,
    pub settings: Settings,
    pub windows: WindowPositions,
    pub game: GameState,
    /// Milliseconds of active writing per day (gaps under 10 s between words).
    pub active_ms: BTreeMap<String, u64>,
    /// Days that reached the daily goal (kept even if the goal changes later).
    pub goal_days: BTreeSet<String>,
    /// Presses per physical key (scan code, +0x100 if extended). Totals only, no order.
    pub key_counts: BTreeMap<u16, u64>,
    /// The desk display's settings (kept apart from `settings`, which every window gets with
    /// each update).
    pub desk: crate::desk::DeskSettings,
    /// The network the desk display joins. Its password never leaves the Rust side.
    pub wifi: Option<crate::desk::wifi::WifiSettings>,
}

impl Default for SaveData {
    fn default() -> Self {
        Self {
            version: 1,
            lifetime_words: 0,
            days: BTreeMap::new(),
            settings: Settings::default(),
            windows: WindowPositions::default(),
            game: GameState::default(),
            active_ms: BTreeMap::new(),
            goal_days: BTreeSet::new(),
            key_counts: BTreeMap::new(),
            desk: crate::desk::DeskSettings::default(),
            wifi: None,
        }
    }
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

/// Loads the save file. A corrupt file is kept as a backup instead of being overwritten.
pub fn load() -> SaveData {
    let path = save_path();
    let Ok(text) = std::fs::read_to_string(&path) else {
        return SaveData::default();
    };
    match parse(&text) {
        Ok(data) => data,
        Err(err) => {
            let stamp = Local::now().format("%Y%m%d-%H%M%S");
            let backup = path.with_file_name(format!("save.corrupt-{stamp}.json"));
            eprintln!("save file unreadable ({err}), moved to {}", backup.display());
            let _ = std::fs::rename(&path, &backup);
            SaveData::default()
        }
    }
}

fn parse(text: &str) -> serde_json::Result<SaveData> {
    // Some editors (and Windows PowerShell) write a UTF-8 byte-order mark; JSON parsers reject it.
    let mut value: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
    migrate(&mut value);
    serde_json::from_value(value)
}

/// Brings saves from older versions up to date before they are read.
fn migrate(save: &mut serde_json::Value) {
    use serde_json::{Value, json};
    let Some(save) = save.as_object_mut() else { return };
    // The desk display's settings used to sit inside the app settings, with the Wi-Fi inside them.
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
}

pub type Shared = Arc<Mutex<Core>>;

impl Core {
    pub fn new(mut data: SaveData) -> Self {
        // Saves from before goal days were recorded: rebuild them from the daily counts.
        if data.goal_days.is_empty() {
            let goal = data.settings.daily_goal;
            data.goal_days = data.days.iter().filter(|(_, w)| **w >= goal).map(|(k, _)| k.clone()).collect();
        }
        Self { data, dirty: false, last_save: Instant::now(), fullscreen: false, last_word_at: None, mini_faded: false }
    }

    pub fn today(&self) -> u32 {
        let key = day_key(self.data.settings.day_rollover_hour);
        self.data.days.get(&key).copied().unwrap_or(0)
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
        *self.data.days.entry(key.clone()).or_insert(0) += n;
        // Active writing time: short gaps between words count, breaks do not.
        let now = Instant::now();
        if let Some(prev) = self.last_word_at {
            let gap = now.duration_since(prev).as_millis() as u64;
            if gap < crate::stats::ACTIVE_GAP_MS {
                *self.data.active_ms.entry(key.clone()).or_insert(0) += gap;
            }
        }
        self.last_word_at = Some(now);
        if self.data.days[&key] >= self.data.settings.daily_goal {
            self.data.goal_days.insert(key.clone());
        }
        self.data.lifetime_words += n as u64;
        self.dirty = true;
        self.data.game.ritual_words(n, crate::game::unix_now());
        self.data.game.add_words(n, &key)
    }

    pub fn snapshot(&self, typed: bool) -> Snapshot {
        Snapshot {
            today: self.today(),
            lifetime: self.data.lifetime_words,
            paused: self.counting_paused(),
            typed,
            settings: self.data.settings.clone(),
            game: self.data.game.view(self.data.lifetime_words),
        }
    }

    pub fn stats(&self) -> crate::stats::Stats {
        let d = &self.data;
        let mut s = crate::stats::compute(&d.days, &d.active_ms, &d.goal_days, d.lifetime_words, &day_key(d.settings.day_rollover_hour));
        // Labels for every main-block key (so the keyboard can be drawn) plus any other key used.
        let codes: BTreeSet<u16> = (0x01..=0x58).chain(d.key_counts.keys().copied()).collect();
        s.keys = codes
            .into_iter()
            .map(|code| crate::stats::KeyStat { code, label: crate::counter::key_label(code), count: d.key_counts.get(&code).copied().unwrap_or(0) })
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
        Some(self.data.clone())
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
        let data = parse("\u{feff}{\"lifetimeWords\": 42}").unwrap();
        assert_eq!(data.lifetime_words, 42);
    }

    #[test]
    fn missing_fields_fall_back_to_defaults() {
        let data = parse("{\"settings\": {\"dailyGoal\": 900}}").unwrap();
        assert_eq!(data.settings.daily_goal, 900);
        assert_eq!(data.settings.day_rollover_hour, 4);
    }

    #[test]
    fn old_desk_settings_move_out_of_the_app_settings() {
        let data = parse(r#"{"settings": {"dailyGoal": 700, "desk": {"nickname": "Alex", "language": "en",
            "calendars": ["https://a.example/one.ics", "webcal://b.example/two"], "wifi": {"ssid": "Home", "password": "00ff"}}}}"#)
        .unwrap();
        assert_eq!(data.settings.daily_goal, 700);
        assert_eq!(data.desk.nickname, "Alex");
        let names: Vec<_> = data.desk.calendars.iter().map(|c| (c.name.as_str(), c.url.as_str())).collect();
        assert_eq!(names, [("Calendar 1", "https://a.example/one.ics"), ("Calendar 2", "webcal://b.example/two")]);
        assert_eq!(data.wifi.map(|w| w.ssid), Some("Home".to_string()));
    }

    #[test]
    fn old_theme_settings_are_ignored() {
        // Saves from before the app became always light still load.
        let data = parse("{\"settings\": {\"theme\": \"dark\", \"darkFrom\": \"20:00\", \"rankAura\": false, \"dailyGoal\": 700}}").unwrap();
        assert_eq!(data.settings.daily_goal, 700);
    }
}
