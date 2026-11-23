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

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Light,
    Dark,
    Auto,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub mode: Mode,
    pub theme: Theme,
    /// "HH:MM" when the automatic theme starts fading to dark.
    pub dark_from: String,
    /// "HH:MM" when the automatic theme starts fading back to light.
    pub light_from: String,
    pub daily_goal: u32,
    /// Hour at which a new day starts (late-night writing still counts as "today").
    pub day_rollover_hour: u32,
    pub fullscreen_auto_hide: bool,
    pub rank_aura: bool,
    pub paused: bool,
    /// Launch at Windows sign-in (a value under the current user's Run key).
    pub start_with_windows: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: Mode::Full,
            theme: Theme::Light,
            dark_from: "20:00".into(),
            light_from: "07:00".into(),
            daily_goal: 500,
            day_rollover_hour: 4,
            fullscreen_auto_hide: true,
            rank_aura: true,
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
    serde_json::from_str(text.trim_start_matches('\u{feff}'))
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
    pub goal: u32,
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
}

pub type Shared = Arc<Mutex<Core>>;

impl Core {
    pub fn new(mut data: SaveData) -> Self {
        // Saves from before goal days were recorded: rebuild them from the daily counts.
        if data.goal_days.is_empty() {
            let goal = data.settings.daily_goal;
            data.goal_days = data.days.iter().filter(|(_, w)| **w >= goal).map(|(k, _)| k.clone()).collect();
        }
        Self { data, dirty: false, last_save: Instant::now(), fullscreen: false, last_word_at: None }
    }

    pub fn today(&self) -> u32 {
        let key = day_key(self.data.settings.day_rollover_hour);
        self.data.days.get(&key).copied().unwrap_or(0)
    }

    pub fn fullscreen_hidden(&self) -> bool {
        self.fullscreen && self.data.settings.fullscreen_auto_hide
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
            goal: self.data.settings.daily_goal,
            lifetime: self.data.lifetime_words,
            paused: self.counting_paused(),
            typed,
            settings: self.data.settings.clone(),
            game: self.data.game.view(self.data.lifetime_words),
        }
    }

    pub fn stats(&self) -> crate::stats::Stats {
        let d = &self.data;
        let mut s = crate::stats::compute(&d.days, &d.active_ms, &d.goal_days, d.lifetime_words, d.settings.daily_goal, &day_key(d.settings.day_rollover_hour));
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
    if let Some(data) = copy {
        if let Err(err) = store(&data) {
            eprintln!("could not save: {err}");
        }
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
        assert_eq!(data.settings.theme, Theme::Light);
        assert_eq!(data.settings.dark_from, "20:00");
    }
}
