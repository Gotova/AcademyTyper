//! A profile's progress, kept so that several PCs and the Sovereign Gate can each change it on
//! their own (also while offline) and merge their copies later, without losing or doubling
//! anything.
//!
//! - Each device only ever raises **its own counters** (words per day, writing time, keys,
//!   Crowns earned by words, words toward each assignment, finished rituals). Merging keeps,
//!   per device, the higher count; the profile's numbers are the sums over all devices.
//! - **Sets only grow**: upgrade levels bought, finished assignments, goal days. Buying the same
//!   level on two offline PCs leaves one entry, so it is paid once.
//! - **The latest choice wins** for the current assignment, the character and the room.
//!
//! Merging in any order, any number of times, gives the same result, and nothing here grows
//! per word: a device adds one row per day it writes and one entry per finished assignment
//! (SOVEREIGN_GATE.md 8.6). The game's rules (Crowns per word, grades, rituals) stay in the app;
//! the board only stores, merges and adds up.

#![no_std]

extern crate alloc;

pub mod kinds;

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

pub use kinds::{Grade, Subject, Tier, Upgrade, Upgrades};

/// Day keys are the writer's local date ("YYYY-MM-DD", after its new-day hour).
pub type Day = String;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Progress {
    /// What each device counted, by device id. Only that device changes its own entry.
    pub devices: BTreeMap<String, Device>,
    /// Upgrade levels bought: (upgrade, level reached).
    pub upgrades: BTreeSet<(Upgrade, u32)>,
    /// Finished assignments, by assignment id.
    pub shelf: BTreeMap<u64, Finished>,
    /// Days whose words (all devices together) reached that day's goal. Never removed.
    pub goal_days: BTreeSet<Day>,
    /// The assignment being written (none while the student waits for the next pick).
    pub assignment: Latest<Option<Current>>,
    pub character: Latest<String>,
    pub location: Latest<String>,
}

/// One device's counters. Every number only grows.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Device {
    pub days: BTreeMap<Day, DayCount>,
    /// All words this device counted (also from before days were kept).
    pub lifetime: u64,
    /// Presses per physical key (scan code, +0x100 if extended).
    pub keys: BTreeMap<u16, u64>,
    /// Crowns earned by words, in thousandths (each word pays what the Quill gave at the time).
    /// Signed only for saves converted from before (it may start below zero there).
    pub crowns_milli: i64,
    /// Words toward each assignment, by assignment id.
    pub assignment_words: BTreeMap<u64, u32>,
    /// Completed focus rituals.
    pub rituals: u32,
    /// What each completed ritual collected, by its start (Unix seconds). Kept since 2026-12-09;
    /// rituals from before only count in `rituals`.
    pub ritual_log: BTreeMap<u64, RitualRecord>,
}

/// One completed focus ritual, as shown after it and in the spellbook. Never changes once written.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct RitualRecord {
    /// Unix seconds it started and how long it ran.
    pub started: u64,
    pub seconds: u32,
    pub words: u32,
    /// Words in each minute, from the start.
    pub per_minute: Vec<u16>,
    /// Keys pressed in text fields, the corrections among them (backspace, delete) and the
    /// letters (for the average word length).
    pub keys: u32,
    pub corrections: u32,
    pub letters: u32,
    /// Seconds of actual writing (gaps between words under half a minute).
    pub active_secs: u32,
    /// Breaks of half a minute or more, the longest one, and the longest stretch without one
    /// (seconds).
    pub pauses: u32,
    pub longest_pause: u32,
    pub longest_flow: u32,
    /// Crowns it brought: its words' and the ritual bonus.
    pub crowns: u64,
    /// Words that went to an assignment, and assignments finished during it.
    pub assignment_words: u32,
    pub finished: u32,
    /// Who wrote, and where.
    pub character: String,
    pub location: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct DayCount {
    pub words: u32,
    /// Milliseconds of active writing (0 for days from before it was measured).
    pub active_ms: u64,
    /// The daily goal on this device that day (0 when unknown).
    pub goal: u32,
}

/// The assignment being written. Its words are the devices' `assignment_words[id]`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Current {
    pub id: u64,
    pub tier: Tier,
    pub subject: Subject,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Finished {
    pub tier: Tier,
    pub subject: Subject,
    pub grade: Grade,
    pub crowns: u64,
    /// Day key it was finished on.
    pub day: Day,
    /// Unix seconds it was finished (0 for ones from before this was kept).
    #[serde(default)]
    pub at: u64,
}

impl Finished {
    /// Which of two records of the same assignment every copy keeps: the bigger payout, then
    /// the better grade, then the rest of the record, so a tie is decided the same way everywhere.
    fn rank(&self) -> (u64, Grade, u64, &str, Tier, Subject) {
        (self.crowns, self.grade, self.at, &self.day, self.tier, self.subject)
    }
}

/// A value where the latest change wins: by time (Unix milliseconds), then by device id, so
/// every copy picks the same one.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Latest<T> {
    pub value: T,
    pub at: u64,
    pub by: String,
}

impl<T: Clone> Latest<T> {
    pub fn new(value: T) -> Self {
        Self { value, at: 0, by: String::new() }
    }

    pub fn set(&mut self, value: T, at: u64, by: &str) {
        // Never step back in time, even if this device's clock is behind the last change.
        self.at = at.max(self.at + 1);
        self.by = by.into();
        self.value = value;
    }

    fn merge(&mut self, other: &Self) {
        if (other.at, &other.by) > (self.at, &self.by) {
            *self = other.clone();
        }
    }
}

/// The first assignment every new profile starts with. It is the same in every fresh copy
/// (id 0, time 0), so two new PCs agree on it when they merge.
pub const FIRST_ASSIGNMENT: Current = Current { id: 0, tier: Tier::LessonNotes, subject: Subject::Sorcery };

impl Default for Progress {
    fn default() -> Self {
        Self {
            devices: BTreeMap::new(),
            upgrades: BTreeSet::new(),
            shelf: BTreeMap::new(),
            goal_days: BTreeSet::new(),
            assignment: Latest::new(Some(FIRST_ASSIGNMENT)),
            character: Latest::new("apprentice".into()),
            location: Latest::new("dorm".into()),
        }
    }
}

/// The entries of `new` that `old` lacks or holds differently.
fn changed<K: Ord + Clone, V: PartialEq + Clone>(new: &BTreeMap<K, V>, old: &BTreeMap<K, V>) -> BTreeMap<K, V> {
    new.iter().filter(|(k, v)| old.get(*k) != Some(*v)).map(|(k, v)| (k.clone(), v.clone())).collect()
}

impl Device {
    fn merge(&mut self, other: &Device) {
        for (day, theirs) in &other.days {
            let mine = self.days.entry(day.clone()).or_default();
            // The copy with more words is the newer one (only this device writes these rows).
            let goal = if theirs.words > mine.words { theirs.goal } else { mine.goal };
            *mine = DayCount { words: mine.words.max(theirs.words), active_ms: mine.active_ms.max(theirs.active_ms), goal };
        }
        self.lifetime = self.lifetime.max(other.lifetime);
        for (k, n) in &other.keys {
            let mine = self.keys.entry(*k).or_default();
            *mine = (*mine).max(*n);
        }
        self.crowns_milli = self.crowns_milli.max(other.crowns_milli);
        for (id, n) in &other.assignment_words {
            let mine = self.assignment_words.entry(*id).or_default();
            *mine = (*mine).max(*n);
        }
        self.rituals = self.rituals.max(other.rituals);
        for (at, r) in &other.ritual_log {
            self.ritual_log.entry(*at).or_insert_with(|| r.clone());
        }
    }
}

impl Progress {
    /// Takes in another copy of the same profile (from the board or another PC).
    pub fn merge(&mut self, other: &Progress) {
        for (id, theirs) in &other.devices {
            self.devices.entry(id.clone()).or_default().merge(theirs);
        }
        self.upgrades.extend(other.upgrades.iter().copied());
        for (id, theirs) in &other.shelf {
            match self.shelf.get(id) {
                // Two devices finished the same assignment: every copy keeps the better payout
                // (and on a tie the same one, so the copies agree and stop resending it).
                Some(mine) if mine.rank() >= theirs.rank() => {}
                _ => {
                    self.shelf.insert(*id, theirs.clone());
                }
            }
        }
        self.goal_days.extend(other.goal_days.iter().cloned());
        self.assignment.merge(&other.assignment);
        self.character.merge(&other.character);
        self.location.merge(&other.location);
        self.refresh_goal_days();
    }

    /// What this copy has that `old` doesn't, or `None` when nothing is new. Merging the result
    /// into `old` gives the same as merging all of `self`, so only the changes need to travel
    /// (to the board after the first sync).
    pub fn changed_since(&self, old: &Progress) -> Option<Progress> {
        let mut out = Progress { assignment: self.assignment.clone(), character: self.character.clone(), location: self.location.clone(), ..Progress::default() };
        for (id, mine) in &self.devices {
            let before = old.devices.get(id);
            if before == Some(mine) {
                continue;
            }
            let before = before.cloned().unwrap_or_default();
            let d = Device {
                days: changed(&mine.days, &before.days),
                lifetime: mine.lifetime,
                keys: changed(&mine.keys, &before.keys),
                crowns_milli: mine.crowns_milli,
                assignment_words: changed(&mine.assignment_words, &before.assignment_words),
                rituals: mine.rituals,
                ritual_log: changed(&mine.ritual_log, &before.ritual_log),
            };
            out.devices.insert(id.clone(), d);
        }
        out.upgrades = self.upgrades.difference(&old.upgrades).copied().collect();
        out.shelf = self.shelf.iter().filter(|(id, f)| old.shelf.get(*id) != Some(*f)).map(|(id, f)| (*id, f.clone())).collect();
        out.goal_days = self.goal_days.difference(&old.goal_days).cloned().collect();
        let same_choices = self.assignment == old.assignment && self.character == old.character && self.location == old.location;
        let nothing = out.devices.is_empty() && out.upgrades.is_empty() && out.shelf.is_empty() && out.goal_days.is_empty();
        if nothing && same_choices { None } else { Some(out) }
    }

    /// Splits off about half of the biggest device's days (and keys), for sending a copy that is
    /// too big for one packet in pieces. Each piece merges on its own. `None` when nothing is left
    /// to split.
    pub fn split_off_half(&mut self) -> Option<Progress> {
        // A ritual record weighs about as much as eight days.
        let size = |d: &Device| d.days.len() + d.keys.len() + d.assignment_words.len() + d.ritual_log.len() * 8;
        let biggest = self.devices.values().map(size).max().unwrap_or(0);
        if self.shelf.len() > 1 && self.shelf.len() >= biggest {
            let at = *self.shelf.keys().nth(self.shelf.len() / 2)?;
            return Some(Progress { shelf: self.shelf.split_off(&at), ..Progress::default() });
        }
        let (id, d) = self.devices.iter_mut().max_by_key(|(_, d)| size(d))?;
        let mut part = Device::default();
        if d.days.len() > 1 {
            let at = d.days.keys().nth(d.days.len() / 2)?.clone();
            part.days = d.days.split_off(&at);
        } else if d.keys.len() > 1 {
            let at = *d.keys.keys().nth(d.keys.len() / 2)?;
            part.keys = d.keys.split_off(&at);
        } else if d.assignment_words.len() > 1 {
            let at = *d.assignment_words.keys().nth(d.assignment_words.len() / 2)?;
            part.assignment_words = d.assignment_words.split_off(&at);
        } else if d.ritual_log.len() > 1 {
            let at = *d.ritual_log.keys().nth(d.ritual_log.len() / 2)?;
            part.ritual_log = d.ritual_log.split_off(&at);
        } else {
            return None;
        }
        let mut out = Progress::default();
        out.devices.insert(id.clone(), part);
        Some(out)
    }

    /// Cuts the copy into pieces for which `fits` holds (each merges on its own), halving with
    /// [`Self::split_off_half`]. A piece that cannot be cut further is kept as it is.
    pub fn into_pieces(self, fits: impl Fn(&Progress) -> bool) -> Vec<Progress> {
        let mut todo = alloc::vec![self];
        let mut out = Vec::new();
        while let Some(mut p) = todo.pop() {
            if fits(&p) {
                out.push(p);
            } else if let Some(half) = p.split_off_half() {
                todo.push(p);
                todo.push(half);
            } else {
                out.push(p);
            }
        }
        out
    }

    /// This device's counters (created on first use).
    pub fn device(&mut self, id: &str) -> &mut Device {
        self.devices.entry(id.into()).or_default()
    }

    /// Words on a day, all devices together.
    pub fn day_words(&self, day: &str) -> u32 {
        self.devices.values().filter_map(|d| d.days.get(day)).map(|c| c.words).sum()
    }

    /// Words per day, all devices together.
    pub fn days(&self) -> BTreeMap<Day, u32> {
        let mut out = BTreeMap::new();
        for (day, c) in self.devices.values().flat_map(|d| &d.days) {
            *out.entry(day.clone()).or_default() += c.words;
        }
        out
    }

    /// Active writing time per day, only days where it was measured.
    pub fn active_ms(&self) -> BTreeMap<Day, u64> {
        let mut out = BTreeMap::new();
        for (day, c) in self.devices.values().flat_map(|d| &d.days).filter(|(_, c)| c.active_ms > 0) {
            *out.entry(day.clone()).or_default() += c.active_ms;
        }
        out
    }

    /// A day's goal: the lowest goal any device had that day (0 when none is known).
    pub fn day_goal(&self, day: &str) -> u32 {
        self.devices.values().filter_map(|d| d.days.get(day)).map(|c| c.goal).filter(|g| *g > 0).min().unwrap_or(0)
    }

    /// Marks every day whose words reached its goal (after new words or a merge).
    pub fn refresh_goal_days(&mut self) {
        let reached: Vec<Day> = self
            .days()
            .into_iter()
            .filter(|(day, words)| !self.goal_days.contains(day) && self.day_goal(day) > 0 && *words >= self.day_goal(day))
            .map(|(day, _)| day)
            .collect();
        self.goal_days.extend(reached);
    }

    pub fn lifetime(&self) -> u64 {
        self.devices.values().map(|d| d.lifetime).sum()
    }

    pub fn keys(&self) -> BTreeMap<u16, u64> {
        let mut out = BTreeMap::new();
        for (k, n) in self.devices.values().flat_map(|d| &d.keys) {
            *out.entry(*k).or_default() += n;
        }
        out
    }

    pub fn rituals(&self) -> u32 {
        self.devices.values().map(|d| d.rituals).sum()
    }

    pub fn crowns_milli_from_words(&self) -> i64 {
        self.devices.values().map(|d| d.crowns_milli).sum()
    }

    /// Words toward an assignment, all devices together.
    pub fn assignment_words(&self, id: u64) -> u32 {
        self.devices.values().filter_map(|d| d.assignment_words.get(&id)).sum()
    }

    pub fn level(&self, u: Upgrade) -> u32 {
        self.upgrades.iter().filter(|(k, _)| *k == u).map(|(_, l)| *l).max().unwrap_or(0)
    }

    pub fn levels(&self) -> Upgrades {
        Upgrades { quill: self.level(Upgrade::Quill), insight: self.level(Upgrade::Insight), capacity: self.level(Upgrade::Capacity) }
    }

    /// Crowns spent on upgrades (each level bought once, whoever bought it).
    pub fn spent(&self) -> u64 {
        self.upgrades.iter().filter_map(|(u, level)| u.cost(level.checked_sub(1)?)).sum()
    }

    /// Every recorded ritual of every device, oldest first.
    pub fn ritual_log(&self) -> Vec<&RitualRecord> {
        let mut list: Vec<&RitualRecord> = self.devices.values().flat_map(|d| d.ritual_log.values()).collect();
        list.sort_by_key(|r| r.started);
        list
    }

    /// The how-many-th completed ritual this one was (counting the ones from before records
    /// were kept as the first ones).
    pub fn ritual_number(&self, started: u64) -> u32 {
        let log = self.ritual_log();
        let unrecorded = self.rituals().saturating_sub(log.len() as u32);
        unrecorded + log.iter().filter(|r| r.started <= started).count() as u32
    }

    /// Finished assignments in the order they were finished.
    pub fn shelf_in_order(&self) -> Vec<&Finished> {
        let mut list: Vec<(&u64, &Finished)> = self.shelf.iter().collect();
        list.sort_by(|a, b| (&a.1.day, a.1.at, a.0).cmp(&(&b.1.day, b.1.at, b.0)));
        list.into_iter().map(|(_, f)| f).collect()
    }
}

#[cfg(test)]
mod tests;

/// What a ritual can set a record in, compared with all rituals before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RitualBest {
    Words,
    BestMinute,
    LongestFlow,
}

impl RitualRecord {
    /// Words per minute over the whole ritual.
    pub fn wpm(&self) -> u32 {
        self.words * 60 / self.seconds.max(1)
    }

    /// The most words in any one minute.
    pub fn best_minute(&self) -> u32 {
        self.per_minute.iter().copied().max().unwrap_or(0) as u32
    }

    /// Words per minute in the best five minutes in a row.
    pub fn best_five(&self) -> u32 {
        let n = self.per_minute.len().clamp(1, 5);
        self.per_minute.windows(n).map(|w| w.iter().map(|m| *m as u32).sum::<u32>()).max().unwrap_or(0) / n as u32
    }

    /// Corrections in percent of the keys pressed.
    pub fn correction_percent(&self) -> u32 {
        (self.corrections as u64 * 100 / self.keys.max(1) as u64) as u32
    }

    /// Average letters per word, in tenths.
    pub fn word_length_tenths(&self) -> u32 {
        (self.letters as u64 * 10 / self.words.max(1) as u64) as u32
    }

    /// The record this ritual set, if any (the first of words, best minute, longest flow). The
    /// very first ritual sets none: there is nothing to beat yet.
    pub fn best(&self, earlier: &[&RitualRecord]) -> Option<RitualBest> {
        if earlier.is_empty() {
            return None;
        }
        let beats = |mine: u32, theirs: fn(&RitualRecord) -> u32| mine > 0 && earlier.iter().all(|r| mine > theirs(r));
        if beats(self.words, |r| r.words) {
            Some(RitualBest::Words)
        } else if beats(self.best_minute(), |r| r.best_minute()) {
            Some(RitualBest::BestMinute)
        } else if beats(self.longest_flow, |r| r.longest_flow) {
            Some(RitualBest::LongestFlow)
        } else {
            None
        }
    }
}
