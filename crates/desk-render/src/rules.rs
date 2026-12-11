//! The display's own decisions, made the same way on the board (also while the PC is off) and in
//! the PC's preview: which screen shows, when the student is asleep, and when it is night.

use crate::date::DateTime;

/// The screens the display can show by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Clock,
    Calendar,
    Academy,
    Music,
}

/// Without typing for this long the student falls asleep (as in the app) and the display zooms in.
pub const SLEEP_SECS: u64 = 60;
/// Without typing for this long the display leaves the AcademyTyper view (SOVEREIGN_GATE.md).
pub const TYPING_HOLD_SECS: u64 = 120;

/// Which screen the rules pick now (SOVEREIGN_GATE.md): the AcademyTyper view while typing (until
/// two minutes after the last word) or during a ritual, music while it plays, otherwise `idle` (the
/// clock or the calendar, as set in the settings).
pub fn auto_screen(seconds_since_word: Option<u64>, ritual: bool, music_playing: bool, idle: Screen) -> Screen {
    if ritual || seconds_since_word.is_some_and(|s| s < TYPING_HOLD_SECS) {
        Screen::Academy
    } else if music_playing {
        Screen::Music
    } else {
        idle
    }
}

/// A screen picked with a short press on KEY: clock and calendar take turns, and the automatic
/// choice takes over again at its next change (typing, music starting or stopping).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pick {
    pub screen: Screen,
    /// What the rules picked when KEY was pressed.
    pub auto_then: Screen,
}

impl Pick {
    /// KEY was pressed while `shown` was on the screen and the rules picked `auto`.
    pub fn after_key(shown: Screen, auto: Screen) -> Pick {
        Pick { screen: if shown == Screen::Calendar { Screen::Clock } else { Screen::Calendar }, auto_then: auto }
    }

    /// The picked screen while the rules still pick what they did then, `None` once they moved on.
    pub fn screen(self, auto: Screen) -> Option<Screen> {
        (auto == self.auto_then).then_some(self.screen)
    }
}

/// A minute without a word: the student is asleep (also before the first word).
pub fn asleep(seconds_since_word: Option<u64>) -> bool {
    seconds_since_word.is_none_or(|s| s >= SLEEP_SECS)
}

/// "HH:MM" as minutes after midnight, or `None` when it isn't a valid time of day.
pub fn parse_hhmm(t: &str) -> Option<u32> {
    let (h, m) = t.split_once(':')?;
    let (h, m) = (h.trim().parse::<u32>().ok()?, m.trim().parse::<u32>().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// Default night: 21:00 to 07:00.
pub const NIGHT_FROM: &str = "21:00";
pub const NIGHT_TO: &str = "07:00";

/// Between the night times ("HH:MM"; a time that can't be read falls back to the default). The
/// night may span midnight.
pub fn is_night(now: DateTime, night_from: &str, night_to: &str) -> bool {
    let t = now.hour as u32 * 60 + now.minute as u32;
    let or_default = |s: &str, d: &str| parse_hhmm(s).or_else(|| parse_hhmm(d)).unwrap_or(0);
    let (from, to) = (or_default(night_from, NIGHT_FROM), or_default(night_to, NIGHT_TO));
    if from > to { t >= from || t < to } else { t >= from && t < to }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::Date;

    #[test]
    fn night_spans_midnight() {
        let at = |h, m| DateTime { date: Date::new(2026, 12, 6), hour: h, minute: m };
        assert!(is_night(at(23, 0), "20:00", "07:00"));
        assert!(is_night(at(3, 0), "20:00", "07:00"));
        assert!(!is_night(at(12, 0), "20:00", "07:00"));
        assert!(is_night(at(12, 0), "11:00", "13:00"));
        assert!(is_night(at(22, 0), "nonsense", ""), "falls back to 21:00 - 07:00");
    }

    #[test]
    fn rules_pick_the_screen() {
        use Screen::{Calendar, Clock};
        assert_eq!(auto_screen(Some(5), false, true, Clock), Screen::Academy, "typing beats music");
        assert_eq!(auto_screen(Some(90), false, false, Clock), Screen::Academy, "asleep but within two minutes");
        assert_eq!(auto_screen(Some(130), false, true, Calendar), Screen::Music, "music beats the idle screen");
        assert_eq!(auto_screen(Some(130), false, false, Clock), Clock);
        assert_eq!(auto_screen(Some(130), false, false, Calendar), Calendar, "the calendar when it is set");
        assert_eq!(auto_screen(None, true, false, Calendar), Screen::Academy, "a ritual keeps the view on");
        assert!(asleep(None) && asleep(Some(60)) && !asleep(Some(59)));
    }

    #[test]
    fn key_switches_clock_and_calendar_until_the_rules_move_on() {
        let pick = Pick::after_key(Screen::Clock, Screen::Clock);
        assert_eq!(pick.screen(Screen::Clock), Some(Screen::Calendar));
        let back = Pick::after_key(Screen::Calendar, Screen::Clock);
        assert_eq!(back.screen(Screen::Clock), Some(Screen::Clock));
        assert_eq!(pick.screen(Screen::Academy), None, "typing takes over");
        // Pressed while typing: the calendar stays until the AcademyTyper view would end.
        let typing = Pick::after_key(Screen::Academy, Screen::Academy);
        assert_eq!(typing.screen(Screen::Academy), Some(Screen::Calendar));
        assert_eq!(typing.screen(Screen::Clock), None);
    }

    #[test]
    fn times_of_day() {
        assert_eq!(parse_hhmm("21:00"), Some(21 * 60));
        assert_eq!(parse_hhmm("7:05"), Some(7 * 60 + 5));
        assert_eq!(parse_hhmm("24:00"), None);
        assert_eq!(parse_hhmm("12:60"), None);
        assert_eq!(parse_hhmm("noon"), None);
    }
}
