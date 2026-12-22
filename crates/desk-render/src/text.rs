//! Everything the display says, in German (the default) and English, plus dates and numbers.

use alloc::format;
use alloc::string::String;

use crate::date::Date;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    De,
    En,
}

pub struct Texts {
    pub days_short: [&'static str; 7],
    pub months: [&'static str; 12],
    pub months_short: [&'static str; 12],
    /// Weekday initials for the calendar, Monday first.
    pub initials: [&'static str; 7],
    pub good_night: &'static str,
    pub good_morning: &'static str,
    pub good_day: &'static str,
    pub good_evening: &'static str,
    pub today: &'static str,
    pub tomorrow: &'static str,
    pub high: &'static str,
    pub low: &'static str,
    pub goal_met: &'static str,
    pub assignment: &'static str,
    pub no_assignment: &'static str,
    pub rank: &'static str,
    pub next_rank: &'static str,
    pub ritual: &'static str,
    /// The new-rank card's heading (in Cinzel, so mixed case).
    pub new_rank: &'static str,
    /// The rank card's heading when the display starts.
    pub your_rank: &'static str,
    /// BOOT pressed while a ritual runs: two lines.
    pub ritual_busy: (&'static str, &'static str),
    /// Status screens: title and text.
    pub hello: (&'static str, &'static str),
    pub install: (&'static str, &'static str),
    pub setup: (&'static str, &'static str),
    pub connecting: &'static str,
    /// "MIT" / "TO", before the network's name.
    pub connecting_to: &'static str,
    pub update: (&'static str, &'static str),
    /// The screen after a ritual: "RITUAL NR." … "GESCHAFFT" around its number.
    pub ritual_title: (&'static str, &'static str),
    pub words: &'static str,
    pub words_per_minute: &'static str,
    pub crowns: &'static str,
    pub per_minute_title: &'static str,
    pub best_minute: &'static str,
    pub keys: &'static str,
    pub corrections: &'static str,
    pub best_five: &'static str,
    pub longest_flow: &'static str,
    pub pauses: &'static str,
    pub active: &'static str,
    pub word_length: &'static str,
    pub letters: &'static str,
    pub room: &'static str,
    /// "NEUER REKORD: " and what it is in.
    pub new_record: &'static str,
    pub thousands: char,
    pub decimal: char,
}

/// Weekday index: 0 = Sunday … 6 = Saturday.
static DE: Texts = Texts {
    days_short: ["SO", "MO", "DI", "MI", "DO", "FR", "SA"],
    months: ["JANUAR", "FEBRUAR", "MÄRZ", "APRIL", "MAI", "JUNI", "JULI", "AUGUST", "SEPTEMBER", "OKTOBER", "NOVEMBER", "DEZEMBER"],
    months_short: ["JAN", "FEB", "MÄR", "APR", "MAI", "JUN", "JUL", "AUG", "SEP", "OKT", "NOV", "DEZ"],
    initials: ["M", "D", "M", "D", "F", "S", "S"],
    good_night: "GUTE NACHT",
    good_morning: "GUTEN MORGEN",
    good_day: "GUTEN TAG",
    good_evening: "GUTEN ABEND",
    today: "HEUTE",
    tomorrow: "MORGEN",
    high: "MAX",
    low: "MIN",
    goal_met: "ZIEL ERREICHT",
    assignment: "AUFGABE",
    no_assignment: "KEINE AUFGABE",
    rank: "RANG",
    next_rank: "NÄCHSTER RANG",
    ritual: "RITUAL",
    new_rank: "Neuer Rang:",
    your_rank: "Dein Rang:",
    ritual_busy: ("WÄHREND EINES RITUALS", "NICHT MÖGLICH"),
    hello: ("HALLO!", "SCHLIESS MICH ZUM EINRICHTEN AN DEINEN PC AN."),
    install: ("FAST GESCHAFFT", "ÖFFNE AM PC DAS LAUFWERK ACADEMYTYPER UND STARTE SETUP."),
    setup: ("EINRICHTUNG", "WEITER GEHT ES AM PC."),
    connecting: "VERBINDE ...",
    connecting_to: "MIT",
    update: ("UPDATE", "BITTE NICHT AUSSTECKEN."),
    ritual_title: ("RITUAL NR.", "GESCHAFFT"),
    words: "WÖRTER",
    words_per_minute: "WÖRTER / MIN",
    crowns: "KRONEN",
    per_minute_title: "WÖRTER PRO MINUTE",
    best_minute: "BESTE MINUTE",
    keys: "ANSCHLÄGE",
    corrections: "KORREKTUREN",
    best_five: "BESTE 5 MINUTEN",
    longest_flow: "LÄNGSTER FLUSS",
    pauses: "PAUSEN",
    active: "AKTIV GESCHRIEBEN",
    word_length: "WORTLÄNGE",
    letters: "ZEICHEN",
    room: "RAUM",
    new_record: "NEUER REKORD",
    thousands: '.',
    decimal: ',',
};

static EN: Texts = Texts {
    days_short: ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"],
    months: ["JANUARY", "FEBRUARY", "MARCH", "APRIL", "MAY", "JUNE", "JULY", "AUGUST", "SEPTEMBER", "OCTOBER", "NOVEMBER", "DECEMBER"],
    months_short: ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"],
    initials: ["M", "T", "W", "T", "F", "S", "S"],
    good_night: "GOOD NIGHT",
    good_morning: "GOOD MORNING",
    good_day: "GOOD AFTERNOON",
    good_evening: "GOOD EVENING",
    today: "TODAY",
    tomorrow: "TOMORROW",
    high: "HIGH",
    low: "LOW",
    goal_met: "GOAL MET",
    assignment: "ASSIGNMENT",
    no_assignment: "NO ASSIGNMENT",
    rank: "RANK",
    next_rank: "NEXT RANK",
    ritual: "RITUAL",
    new_rank: "New Rank:",
    your_rank: "Your Rank:",
    ritual_busy: ("NOT POSSIBLE", "DURING A RITUAL"),
    hello: ("HELLO!", "PLUG ME INTO YOUR PC TO SET ME UP."),
    install: ("ALMOST THERE", "OPEN THE ACADEMYTYPER DRIVE ON YOUR PC AND RUN SETUP."),
    setup: ("SETTING UP", "CONTINUE ON YOUR PC."),
    connecting: "CONNECTING ...",
    connecting_to: "TO",
    update: ("UPDATE", "PLEASE DO NOT UNPLUG."),
    ritual_title: ("RITUAL NO.", "COMPLETE"),
    words: "WORDS",
    words_per_minute: "WORDS / MIN",
    crowns: "CROWNS",
    per_minute_title: "WORDS PER MINUTE",
    best_minute: "BEST MINUTE",
    keys: "KEYSTROKES",
    corrections: "CORRECTIONS",
    best_five: "BEST 5 MINUTES",
    longest_flow: "LONGEST FLOW",
    pauses: "PAUSES",
    active: "ACTIVE WRITING",
    word_length: "WORD LENGTH",
    letters: "LETTERS",
    room: "ROOM",
    new_record: "NEW RECORD",
    thousands: ',',
    decimal: '.',
};

impl Lang {
    pub fn texts(self) -> &'static Texts {
        match self {
            Lang::De => &DE,
            Lang::En => &EN,
        }
    }

    /// Greeting for an hour of the day (0–23), with the nickname.
    pub fn greeting(self, hour: u8, nickname: &str) -> String {
        let t = self.texts();
        let g = match hour {
            0..=4 | 22..=23 => t.good_night,
            5..=10 => t.good_morning,
            11..=17 => t.good_day,
            _ => t.good_evening,
        };
        if nickname.is_empty() { String::from(g) } else { format!("{g}, {}", nickname.to_uppercase()) }
    }

    /// "SO, 6. DEZ" / "SUN, 6 DEC".
    pub fn short_date(self, d: Date) -> String {
        let t = self.texts();
        let (day, mon) = (t.days_short[d.weekday() as usize], t.months_short[d.month as usize - 1]);
        match self {
            Lang::De => format!("{day}, {}. {mon}", d.day),
            Lang::En => format!("{day}, {} {mon}", d.day),
        }
    }

    /// Heading for a day in the appointment list: "HEUTE", "MORGEN" or "DI 8. DEZ".
    pub fn list_day(self, d: Date, today: Date) -> String {
        let t = self.texts();
        match d.days_since_epoch() - today.days_since_epoch() {
            0 => String::from(t.today),
            1 => String::from(t.tomorrow),
            _ => {
                let (day, mon) = (t.days_short[d.weekday() as usize], t.months_short[d.month as usize - 1]);
                match self {
                    Lang::De => format!("{day} {}. {mon}", d.day),
                    Lang::En => format!("{day} {} {mon}", d.day),
                }
            }
        }
    }

    pub fn month_title(self, d: Date) -> String {
        format!("{} {}", self.texts().months[d.month as usize - 1], d.year)
    }

    /// Whole number with thousands separators: "1.234" / "1,234".
    pub fn number(self, n: u64) -> String {
        let digits = format!("{n}");
        let mut out = String::new();
        for (i, c) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i) % 3 == 0 {
                out.push(self.texts().thousands);
            }
            out.push(c);
        }
        out
    }

    /// Tenths as a decimal: 214 -> "21,4" / "21.4".
    pub fn tenths(self, v: i32) -> String {
        let sign = if v < 0 { "-" } else { "" };
        let a = v.unsigned_abs();
        format!("{sign}{}{}{}", a / 10, self.texts().decimal, a % 10)
    }
}

/// "07:05".
pub fn hm(hour: u8, minute: u8) -> String {
    format!("{hour:02}:{minute:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_decimals() {
        assert_eq!(Lang::De.number(1234), "1.234");
        assert_eq!(Lang::En.number(1234567), "1,234,567");
        assert_eq!(Lang::De.number(999), "999");
        assert_eq!(Lang::De.tenths(214), "21,4");
        assert_eq!(Lang::En.tenths(-5), "-0.5");
    }

    #[test]
    fn dates_and_greetings() {
        let d = Date::new(2026, 12, 6);
        assert_eq!(Lang::De.short_date(d), "SO, 6. DEZ");
        assert_eq!(Lang::En.short_date(d), "SUN, 6 DEC");
        assert_eq!(Lang::De.list_day(Date::new(2026, 12, 7), d), "MORGEN");
        assert_eq!(Lang::De.list_day(Date::new(2026, 12, 8), d), "DI 8. DEZ");
        assert_eq!(Lang::De.greeting(23, "alex"), "GUTE NACHT, ALEX");
        assert_eq!(Lang::En.greeting(9, ""), "GOOD MORNING");
    }
}
