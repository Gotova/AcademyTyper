//! Daily goal, streaks and writing statistics.
//!
//! - A day "meets the goal" when its words reach the daily goal at that time; the day is
//!   remembered, so changing the goal later never rewrites history.
//! - The streak is the run of consecutive goal days ending today, or yesterday while today's
//!   goal isn't reached yet (so the streak doesn't look lost every morning).
//! - Active time adds up the gaps between counted words that are shorter than
//!   ACTIVE_GAP; words per minute is words / active minutes, so breaks don't drag it down.

use chrono::{Duration, NaiveDate};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Pauses shorter than this between words count as active writing time.
pub const ACTIVE_GAP_MS: u64 = 10_000;

fn parse_day(key: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(key, "%Y-%m-%d").ok()
}

fn day_string(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

/// Consecutive goal days ending today, or ending yesterday if today isn't done yet.
pub fn streak(goal_days: &BTreeSet<String>, today: &str) -> u32 {
    let Some(mut d) = parse_day(today) else { return 0 };
    if !goal_days.contains(today) {
        d -= Duration::days(1);
    }
    let mut n = 0;
    while goal_days.contains(&day_string(d)) {
        n += 1;
        d -= Duration::days(1);
    }
    n
}

/// Longest run of consecutive goal days ever.
pub fn best_streak(goal_days: &BTreeSet<String>) -> u32 {
    let mut best = 0;
    let mut run = 0;
    let mut prev: Option<NaiveDate> = None;
    for d in goal_days.iter().filter_map(|k| parse_day(k)) {
        run = if prev.is_some_and(|p| d - p == Duration::days(1)) { run + 1 } else { 1 };
        best = best.max(run);
        prev = Some(d);
    }
    best
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub today: u32,
    pub goal: u32,
    pub week: u32,
    pub total: u64,
    pub best_day: Option<(String, u32)>,
    pub streak: u32,
    pub best_streak: u32,
    pub days_written: u32,
    /// Words per minute of active writing (today / all time), 0 if no active time yet.
    pub wpm_today: u32,
    pub wpm_all: u32,
    /// Today's key ("YYYY-MM-DD", after the rollover hour).
    pub today_key: String,
    /// The whole history: words per day and the days that met the goal.
    pub days: BTreeMap<String, u32>,
    pub goal_days: BTreeSet<String>,
    /// Presses per physical key, with what the key shows on the current layout.
    pub keys: Vec<KeyStat>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct KeyStat {
    pub code: u16,
    pub label: String,
    pub count: u64,
}

pub fn compute(
    days: &BTreeMap<String, u32>,
    active_ms: &BTreeMap<String, u64>,
    goal_days: &BTreeSet<String>,
    total: u64,
    goal: u32,
    today: &str,
) -> Stats {
    let today_date = parse_day(today);
    let words = |d: NaiveDate| days.get(&day_string(d)).copied().unwrap_or(0);
    let range = |n: i64| -> Vec<NaiveDate> {
        today_date.map(|t| (0..n).rev().map(|i| t - Duration::days(i)).collect()).unwrap_or_default()
    };
    let wpm = |w: u64, ms: u64| if ms < 60_000 { 0 } else { (w as f64 / (ms as f64 / 60_000.0)).round() as u32 };

    let today_words = days.get(today).copied().unwrap_or(0);
    let all_active: u64 = active_ms.values().sum();
    // Only words typed on days with active-time tracking count toward the overall speed.
    let tracked_words: u64 = active_ms.keys().map(|k| days.get(k).copied().unwrap_or(0) as u64).sum();

    Stats {
        today: today_words,
        goal,
        week: range(7).into_iter().map(words).sum(),
        total,
        best_day: days.iter().max_by_key(|(_, w)| **w).map(|(k, w)| (k.clone(), *w)),
        streak: streak(goal_days, today),
        best_streak: best_streak(goal_days),
        days_written: days.values().filter(|w| **w > 0).count() as u32,
        wpm_today: wpm(today_words as u64, active_ms.get(today).copied().unwrap_or(0)),
        wpm_all: wpm(tracked_words, all_active),
        today_key: today.to_string(),
        days: days.clone(),
        goal_days: goal_days.clone(),
        keys: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(days: &[&str]) -> BTreeSet<String> {
        days.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn streak_counts_back_from_today() {
        let g = set(&["2026-11-18", "2026-11-19", "2026-11-20"]);
        assert_eq!(streak(&g, "2026-11-20"), 3);
    }

    #[test]
    fn streak_survives_the_morning_until_today_is_done() {
        let g = set(&["2026-11-18", "2026-11-19"]);
        assert_eq!(streak(&g, "2026-11-20"), 2);
        assert_eq!(streak(&g, "2026-11-21"), 0); // missed the 20th
    }

    #[test]
    fn best_streak_finds_the_longest_run() {
        let g = set(&["2026-10-01", "2026-10-02", "2026-10-03", "2026-10-10", "2026-10-11"]);
        assert_eq!(best_streak(&g), 3);
    }

    #[test]
    fn stats_sum_weeks_and_measure_speed() {
        let mut days = BTreeMap::new();
        days.insert("2026-11-13".to_string(), 100); // 7 days back: outside the week
        days.insert("2026-11-15".to_string(), 200);
        days.insert("2026-11-20".to_string(), 600);
        let mut active = BTreeMap::new();
        active.insert("2026-11-20".to_string(), 20 * 60_000); // 20 active minutes
        let s = compute(&days, &active, &set(&["2026-11-20"]), 900, 500, "2026-11-20");
        assert_eq!(s.week, 800);
        assert_eq!(s.wpm_today, 30);
        assert_eq!(s.best_day, Some(("2026-11-20".to_string(), 600)));
        assert_eq!(s.days.len(), 3);
        assert_eq!(s.today_key, "2026-11-20");
    }
}
