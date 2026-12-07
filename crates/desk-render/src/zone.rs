//! Time zones as a standard offset plus an optional yearly daylight-saving rule. This is the
//! form Windows, POSIX TZ strings and the VTIMEZONE blocks in calendar files all use, so one
//! type covers the board's own zone and every zone a calendar names.

use alloc::format;
use alloc::string::String;

use crate::date::{Date, DateTime};

use crate::date::{local_from_unix, unix_from_local};

/// "The `week`-th `weekday` of `month` at `minute` past midnight (local)": week 1–4, or 5 for
/// the last one in the month. Weekday 0 = Sunday.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Transition {
    pub month: u8,
    pub week: u8,
    pub weekday: u8,
    pub minute: u16,
}

impl Transition {
    /// The date this rule falls on in a year.
    pub fn date_in(self, year: i32) -> Date {
        let first = Date::new(year, self.month, 1);
        let mut day = 1 + (7 + self.weekday as i32 - first.weekday() as i32) % 7;
        day += 7 * (self.week.clamp(1, 5) as i32 - 1);
        let len = first.days_in_month() as i32;
        while day > len {
            day -= 7;
        }
        Date::new(year, self.month, day as u8)
    }

    fn local_in(self, year: i32) -> DateTime {
        DateTime { date: self.date_in(year), hour: (self.minute / 60) as u8, minute: (self.minute % 60) as u8 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dst {
    /// Minutes east of UTC while daylight saving is on.
    pub offset: i32,
    /// When it starts, in standard (winter) time.
    pub start: Transition,
    /// When it ends, in daylight (summer) time.
    pub end: Transition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Zone {
    /// Minutes east of UTC in standard (winter) time.
    pub std: i32,
    pub dst: Option<Dst>,
}

impl Zone {
    pub const UTC: Zone = Zone { std: 0, dst: None };

    /// Minutes east of UTC at a moment.
    pub fn offset_at(&self, unix: i64) -> i32 {
        let Some(d) = self.dst else { return self.std };
        let year = local_from_unix(unix, self.std).date.year;
        let start = unix_from_local(d.start.local_in(year)) - self.std as i64 * 60;
        let end = unix_from_local(d.end.local_in(year)) - d.offset as i64 * 60;
        let on = if start < end { unix >= start && unix < end } else { unix >= start || unix < end };
        if on { d.offset } else { self.std }
    }

    pub fn local(&self, unix: i64) -> DateTime {
        local_from_unix(unix, self.offset_at(unix))
    }

    /// The moment a wall-clock time happens here. Times in the hour skipped in spring are read
    /// as standard time; times in the hour repeated in autumn give the first of the two.
    pub fn unix(&self, local: DateTime) -> i64 {
        let naive = unix_from_local(local);
        let Some(d) = self.dst else { return naive - self.std as i64 * 60 };
        let as_dst = naive - d.offset as i64 * 60;
        if self.offset_at(as_dst) == d.offset {
            return as_dst;
        }
        naive - self.std as i64 * 60
    }

    /// Reads a POSIX TZ string such as "CET-1CEST,M3.5.0,M10.5.0/3" (POSIX offsets count
    /// west, so -1 means one hour east of UTC).
    pub fn parse_posix(s: &str) -> Option<Zone> {
        let mut p = Posix { s: s.as_bytes(), i: 0 };
        p.name()?;
        let std = -p.offset()?;
        if p.done() {
            return Some(Zone { std, dst: None });
        }
        p.name()?;
        let offset = if p.peek() == Some(b',') { std + 60 } else { -p.offset()? };
        p.eat(b',')?;
        let start = p.rule()?;
        p.eat(b',')?;
        let end = p.rule()?;
        Some(Zone { std, dst: Some(Dst { offset, start, end }) })
    }

    /// Writes the zone as a POSIX TZ string (names are placeholders), for sending to the board.
    pub fn to_posix(&self) -> String {
        let off = |m: i32| {
            let w = -m;
            let (sign, a) = if w < 0 { ("-", -w) } else { ("", w) };
            if a % 60 == 0 { format!("{sign}{}", a / 60) } else { format!("{sign}{}:{:02}", a / 60, a % 60) }
        };
        let rule = |t: Transition| {
            let time = if t.minute == 120 { String::new() } else { format!("/{}:{:02}", t.minute / 60, t.minute % 60) };
            format!("M{}.{}.{}{time}", t.month, t.week, t.weekday)
        };
        match self.dst {
            None => format!("<STD>{}", off(self.std)),
            Some(d) => format!("<STD>{}<DST>{},{},{}", off(self.std), off(d.offset), rule(d.start), rule(d.end)),
        }
    }
}

struct Posix<'a> {
    s: &'a [u8],
    i: usize,
}

impl Posix<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }
    fn done(&self) -> bool {
        self.i >= self.s.len()
    }
    fn eat(&mut self, c: u8) -> Option<()> {
        (self.peek() == Some(c)).then(|| self.i += 1)
    }
    fn name(&mut self) -> Option<()> {
        if self.eat(b'<').is_some() {
            while self.peek()? != b'>' {
                self.i += 1;
            }
            self.i += 1;
            return Some(());
        }
        let start = self.i;
        while matches!(self.peek(), Some(c) if c.is_ascii_alphabetic()) {
            self.i += 1;
        }
        (self.i - start >= 3).then_some(())
    }
    fn number(&mut self) -> Option<i32> {
        let start = self.i;
        let mut n = 0i32;
        while let Some(c @ b'0'..=b'9') = self.peek() {
            n = n * 10 + (c - b'0') as i32;
            self.i += 1;
        }
        (self.i > start).then_some(n)
    }
    /// "[+-]hh[:mm[:ss]]" in minutes (west positive, as POSIX writes it).
    fn offset(&mut self) -> Option<i32> {
        let sign = if self.eat(b'-').is_some() { -1 } else { self.eat(b'+'); 1 };
        let mut m = self.number()? * 60;
        if self.eat(b':').is_some() {
            m += self.number()?;
            if self.eat(b':').is_some() {
                self.number()?;
            }
        }
        Some(sign * m)
    }
    fn rule(&mut self) -> Option<Transition> {
        self.eat(b'M')?;
        let month = self.number()? as u8;
        self.eat(b'.')?;
        let week = self.number()? as u8;
        self.eat(b'.')?;
        let weekday = self.number()? as u8;
        let minute = if self.eat(b'/').is_some() { self.offset()? as u16 } else { 120 };
        Some(Transition { month, week, weekday, minute })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn berlin() -> Zone {
        Zone::parse_posix("CET-1CEST,M3.5.0,M10.5.0/3").unwrap()
    }

    fn at(y: i32, mo: u8, d: u8, h: u8, mi: u8) -> DateTime {
        DateTime { date: Date::new(y, mo, d), hour: h, minute: mi }
    }

    #[test]
    fn reads_posix_strings() {
        let z = berlin();
        assert_eq!(z.std, 60);
        let d = z.dst.unwrap();
        assert_eq!(d.offset, 120);
        assert_eq!(d.start, Transition { month: 3, week: 5, weekday: 0, minute: 120 });
        assert_eq!(d.end.minute, 180);
        assert_eq!(Zone::parse_posix("UTC0"), Some(Zone::UTC));
        assert_eq!(Zone::parse_posix("<+0530>-5:30").unwrap().std, 330);
        // US Eastern: daylight offset left out means one hour more.
        assert_eq!(Zone::parse_posix("EST5EDT,M3.2.0,M11.1.0").unwrap().dst.unwrap().offset, -240);
    }

    #[test]
    fn posix_round_trip() {
        for s in ["CET-1CEST,M3.5.0,M10.5.0/3", "EST5EDT,M3.2.0,M11.1.0", "<+0530>-5:30", "UTC0"] {
            let z = Zone::parse_posix(s).unwrap();
            assert_eq!(Zone::parse_posix(&z.to_posix()), Some(z), "{s}");
        }
    }

    #[test]
    fn daylight_saving_switches_on_the_right_days() {
        let z = berlin();
        // 2026: summer time from 29 March 02:00 to 25 October 03:00.
        assert_eq!(Transition { month: 3, week: 5, weekday: 0, minute: 120 }.date_in(2026), Date::new(2026, 3, 29));
        assert_eq!(z.local(z.unix(at(2026, 3, 29, 1, 59)) + 60), at(2026, 3, 29, 3, 0));
        assert_eq!(z.offset_at(z.unix(at(2026, 7, 1, 12, 0))), 120);
        assert_eq!(z.offset_at(z.unix(at(2026, 12, 6, 12, 0))), 60);
        // The repeated hour in autumn: 02:30 means the first (summer-time) one.
        let first = z.unix(at(2026, 10, 25, 2, 30));
        assert_eq!(z.offset_at(first), 120);
        assert_eq!(z.local(first + 3600), at(2026, 10, 25, 2, 30));
    }

    #[test]
    fn southern_hemisphere() {
        // Sydney: summer time from October to April.
        let z = Zone::parse_posix("AEST-10AEDT,M10.1.0,M4.1.0/3").unwrap();
        assert_eq!(z.offset_at(z.unix(at(2026, 1, 15, 12, 0))), 660);
        assert_eq!(z.offset_at(z.unix(at(2026, 7, 15, 12, 0))), 600);
    }
}
