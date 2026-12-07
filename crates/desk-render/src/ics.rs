//! Reads calendar links (iCalendar / ICS, RFC 5545) as Google, Outlook, Apple and others
//! publish them, and lists the upcoming appointments in the display's local time.
//!
//! Handled: time zones (the file's own VTIMEZONE blocks, UTC, floating times, all-day dates),
//! repeating events (RRULE with DAILY / WEEKLY / MONTHLY / YEARLY, INTERVAL, COUNT, UNTIL,
//! BYDAY, BYMONTHDAY, BYMONTH, BYSETPOS), skipped dates (EXDATE), moved or cancelled single dates
//! (RECURRENCE-ID) and cancelled events. Read-only: nothing is ever written back.

use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::date::{Date, DateTime};
use crate::screens::Appointment;

use crate::date::{add_days, local_from_unix};
use crate::zone::{Dst, Transition, Zone};

/// One appointment found while reading, with its Unix start for sorting.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Occurrence {
    unix: i64,
    appointment: Appointment,
}

/// A parsed calendar file.
#[derive(Default, Debug)]
pub struct Calendar {
    events: Vec<Event>,
    zones: Vec<(String, Zone)>,
}

#[derive(Clone, Debug, PartialEq)]
enum When {
    Utc(i64),
    /// Wall-clock time in a named zone, or floating (the viewer's zone) when `tzid` is empty.
    Local(DateTime, String),
    /// All-day.
    Day(Date),
}

#[derive(Clone, Debug, Default)]
struct Event {
    uid: String,
    title: String,
    start: Option<When>,
    end: Option<When>,
    duration_secs: Option<i64>,
    rrule: Option<String>,
    exdates: Vec<When>,
    recurrence_id: Option<When>,
    cancelled: bool,
}

/// Lists the appointments from several calendars that have not ended yet and start within
/// `days` days, sorted by start, at most `max` of them.
pub fn upcoming(calendars: &[Calendar], zone: &Zone, now: i64, days: i64, max: usize) -> Vec<Appointment> {
    let until = now + days * 86400;
    let mut out = Vec::new();
    for cal in calendars {
        cal.occurrences(zone, now, until, &mut out);
    }
    out.sort_by(|a, b| a.unix.cmp(&b.unix).then_with(|| a.appointment.title.cmp(&b.appointment.title)));
    out.dedup();
    out.truncate(max);
    out.into_iter().map(|o| o.appointment).collect()
}

impl Calendar {
    pub fn parse(text: &str) -> Calendar {
        let mut cal = Calendar::default();
        let mut stack: Vec<String> = Vec::new();
        let mut ev = Event::default();
        let mut tz = TzBuilder::default();
        for line in unfold(text) {
            let Some(p) = Prop::parse(&line) else { continue };
            match p.name.as_str() {
                "BEGIN" => {
                    let what = p.value.to_ascii_uppercase();
                    match what.as_str() {
                        "VEVENT" => ev = Event::default(),
                        "VTIMEZONE" => tz = TzBuilder::default(),
                        "STANDARD" | "DAYLIGHT" => tz.part = Some(TzPart { daylight: what == "DAYLIGHT", ..TzPart::default() }),
                        _ => {}
                    }
                    stack.push(what);
                    continue;
                }
                "END" => {
                    match stack.pop().as_deref() {
                        Some("VEVENT") => cal.events.push(core::mem::take(&mut ev)),
                        Some("VTIMEZONE") => {
                            if let Some(z) = tz.build() {
                                cal.zones.push((tz.id.clone(), z));
                            }
                        }
                        Some("STANDARD") | Some("DAYLIGHT") => {
                            if let Some(part) = tz.part.take() {
                                tz.parts.push(part);
                            }
                        }
                        _ => {}
                    }
                    continue;
                }
                _ => {}
            }
            match stack.last().map(String::as_str) {
                Some("VEVENT") => match p.name.as_str() {
                    "UID" => ev.uid = p.value.clone(),
                    "SUMMARY" => ev.title = unescape(&p.value),
                    "DTSTART" => ev.start = p.when(),
                    "DTEND" => ev.end = p.when(),
                    "DURATION" => ev.duration_secs = duration(&p.value),
                    "RRULE" => ev.rrule = Some(p.value.to_ascii_uppercase()),
                    "EXDATE" => {
                        for v in p.value.split(',') {
                            if let Some(w) = (Prop { value: v.to_string(), ..p.clone() }).when() {
                                ev.exdates.push(w);
                            }
                        }
                    }
                    "RECURRENCE-ID" => ev.recurrence_id = p.when(),
                    "STATUS" => ev.cancelled = p.value.eq_ignore_ascii_case("CANCELLED"),
                    _ => {}
                },
                Some("VTIMEZONE") if p.name == "TZID" => tz.id = p.value.clone(),
                Some("STANDARD") | Some("DAYLIGHT") => {
                    if let Some(part) = tz.part.as_mut() {
                        match p.name.as_str() {
                            "TZOFFSETTO" => part.offset = utc_offset(&p.value),
                            "DTSTART" => part.start = parse_datetime(&p.value).map(|(dt, _)| dt),
                            "RRULE" => part.rrule = Some(p.value.to_ascii_uppercase()),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        cal
    }

    fn zone_for(&self, tzid: &str, viewer: &Zone) -> Zone {
        self.zones.iter().find(|(id, _)| id == tzid).map(|(_, z)| *z).unwrap_or(*viewer)
    }

    fn unix(&self, w: &When, viewer: &Zone) -> i64 {
        match w {
            When::Utc(t) => *t,
            When::Local(dt, tzid) => {
                let z = if tzid.is_empty() { *viewer } else { self.zone_for(tzid, viewer) };
                z.unix(*dt)
            }
            When::Day(d) => viewer.unix(DateTime { date: *d, hour: 0, minute: 0 }),
        }
    }

    fn occurrences(&self, viewer: &Zone, from: i64, until: i64, out: &mut Vec<Occurrence>) {
        // Single dates that were moved or cancelled, by UID: (the replaced start, as unix).
        let mut replaced: Vec<(&str, i64)> = Vec::new();
        for e in &self.events {
            if let Some(rid) = &e.recurrence_id {
                replaced.push((&e.uid, self.unix(rid, viewer)));
            }
        }
        for e in &self.events {
            let Some(start) = &e.start else { continue };
            if e.cancelled {
                continue;
            }
            let all_day = matches!(start, When::Day(_));
            let start_unix = self.unix(start, viewer);
            let length = match (&e.end, e.duration_secs) {
                (Some(end), _) => (self.unix(end, viewer) - start_unix).max(0),
                (None, Some(d)) => d,
                (None, None) => if all_day { 86400 } else { 0 },
            };
            let mut push = |unix: i64| {
                if unix + length.max(1) > from && unix < until {
                    let title = if e.title.is_empty() { String::from("-") } else { e.title.clone() };
                    out.push(Occurrence { unix, appointment: Appointment { start: viewer.local(unix), all_day, title } });
                }
            };
            let starts = match (&e.rrule, &e.recurrence_id) {
                (Some(rule), None) => self.expand(start, rule, viewer, until),
                _ => vec![start_unix],
            };
            for unix in starts {
                let skipped = e.exdates.iter().any(|x| self.unix(x, viewer) == unix);
                let moved = e.recurrence_id.is_none() && replaced.iter().any(|(uid, t)| *uid == e.uid && *t == unix);
                if !skipped && !moved {
                    push(unix);
                }
            }
        }
    }

    /// Start times (unix) of a repeating event up to `until`.
    fn expand(&self, start: &When, rule: &str, viewer: &Zone, until: i64) -> Vec<i64> {
        let r = Rule::parse(rule);
        // Work in the event's own wall-clock time, so daylight saving keeps the hour.
        let (zone, first): (Zone, DateTime) = match start {
            When::Utc(t) => (Zone::UTC, local_from_unix(*t, 0)),
            When::Local(dt, tzid) => (if tzid.is_empty() { *viewer } else { self.zone_for(tzid, viewer) }, *dt),
            When::Day(d) => (*viewer, DateTime { date: *d, hour: 0, minute: 0 }),
        };
        let until_rule = r.until.as_ref().map(|u| self.unix(u, &zone));
        let mut out = Vec::new();
        let mut count = 0u32;
        let first_unix = zone.unix(first);
        // Periods (days, weeks, months or years) from the first one.
        for period in 0..MAX_PERIODS {
            if period % r.interval != 0 {
                continue;
            }
            let mut stop = false;
            for date in r.dates_in_period(first.date, period) {
                let unix = zone.unix(DateTime { date, hour: first.hour, minute: first.minute });
                if unix < first_unix {
                    continue;
                }
                if until_rule.is_some_and(|u| unix > u) || r.count.is_some_and(|c| count >= c) || unix >= until {
                    stop = true;
                    break;
                }
                count += 1;
                out.push(unix);
            }
            if stop {
                break;
            }
        }
        out
    }
}

/// Upper bound on the periods walked through for one repeating event (about 14 years daily).
const MAX_PERIODS: i64 = 5200;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Freq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

struct Rule {
    freq: Freq,
    interval: i64,
    count: Option<u32>,
    until: Option<When>,
    /// (ordinal or 0 for every one, weekday 0 = Sunday)
    by_day: Vec<(i32, u8)>,
    by_month_day: Vec<i32>,
    by_month: Vec<u8>,
    /// Which of a period's dates to keep: 1 the first, -1 the last ("last weekday of the month").
    by_set_pos: Vec<i32>,
}

impl Rule {
    fn parse(s: &str) -> Rule {
        let mut r = Rule { freq: Freq::Daily, interval: 1, count: None, until: None, by_day: vec![], by_month_day: vec![], by_month: vec![], by_set_pos: vec![] };
        for part in s.split(';') {
            let Some((k, v)) = part.split_once('=') else { continue };
            match k {
                "FREQ" => {
                    r.freq = match v {
                        "WEEKLY" => Freq::Weekly,
                        "MONTHLY" => Freq::Monthly,
                        "YEARLY" => Freq::Yearly,
                        _ => Freq::Daily,
                    }
                }
                "INTERVAL" => r.interval = v.parse().unwrap_or(1).max(1),
                "COUNT" => r.count = v.parse().ok(),
                "UNTIL" => {
                    r.until = parse_datetime(v).map(|(dt, utc)| {
                        if utc { When::Utc(crate::date::unix_from_local(dt)) } else if v.len() == 8 { When::Day(dt.date) } else { When::Local(dt, String::new()) }
                    })
                }
                "BYDAY" => {
                    for d in v.split(',') {
                        let (num, name) = d.split_at(d.len().saturating_sub(2));
                        if let Some(wd) = weekday(name) {
                            r.by_day.push((num.parse().unwrap_or(0), wd));
                        }
                    }
                }
                "BYMONTHDAY" => r.by_month_day = v.split(',').filter_map(|x| x.parse().ok()).collect(),
                "BYMONTH" => r.by_month = v.split(',').filter_map(|x| x.parse().ok()).collect(),
                "BYSETPOS" => r.by_set_pos = v.split(',').filter_map(|x| x.parse().ok()).collect(),
                _ => {}
            }
        }
        r
    }

    /// Candidate dates in the `n`-th period after the one `first` is in, in order.
    fn dates_in_period(&self, first: Date, n: i64) -> Vec<Date> {
        let mut out = Vec::new();
        match self.freq {
            Freq::Daily => {
                let d = add_days(first, n);
                if self.day_ok(d) {
                    out.push(d);
                }
            }
            Freq::Weekly => {
                // Weeks start on Monday.
                let monday = add_days(first, -(first.weekday_from_monday() as i64) + 7 * n);
                for i in 0..7 {
                    let d = add_days(monday, i);
                    let wanted = if self.by_day.is_empty() { d.weekday() == first.weekday() } else { self.by_day.iter().any(|&(_, wd)| wd == d.weekday()) };
                    if wanted && self.month_ok(d.month) && self.month_day_ok(d) {
                        out.push(d);
                    }
                }
            }
            Freq::Monthly => {
                let months = first.year as i64 * 12 + first.month as i64 - 1 + n;
                let (y, m) = ((months.div_euclid(12)) as i32, (months.rem_euclid(12) + 1) as u8);
                if self.month_ok(m) {
                    out = self.days_in_month(y, m, first.day);
                }
            }
            Freq::Yearly => {
                let y = first.year + n as i32;
                let months: Vec<u8> = if self.by_month.is_empty() { vec![first.month] } else { self.by_month.clone() };
                for m in months {
                    if self.by_day.is_empty() && self.by_month_day.is_empty() {
                        let d = Date::new(y, m, first.day);
                        if first.day <= Date::new(y, m, 1).days_in_month() {
                            out.push(d);
                        }
                    } else {
                        out.extend(self.days_in_month(y, m, first.day));
                    }
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        if !self.by_set_pos.is_empty() {
            let n = out.len() as i32;
            let mut kept: Vec<Date> = self.by_set_pos.iter().map(|&p| if p > 0 { p - 1 } else { n + p }).filter(|i| (0..n).contains(i)).map(|i| out[i as usize]).collect();
            kept.sort_unstable();
            kept.dedup();
            out = kept;
        }
        out
    }

    fn days_in_month(&self, y: i32, m: u8, default_day: u8) -> Vec<Date> {
        let len = Date::new(y, m, 1).days_in_month() as i32;
        let month_days: Vec<i32> = self.by_month_day.iter().map(|&md| if md < 0 { len + 1 + md } else { md }).filter(|d| (1..=len).contains(d)).collect();
        let mut weekday_days: Vec<i32> = Vec::new();
        for &(ord, wd) in &self.by_day {
            let matching: Vec<i32> = (1..=len).filter(|&d| Date::new(y, m, d as u8).weekday() == wd).collect();
            match ord {
                0 => weekday_days.extend(matching),
                o if o > 0 => weekday_days.extend(matching.get(o as usize - 1)),
                o => weekday_days.extend(matching.len().checked_sub((-o) as usize).and_then(|i| matching.get(i))),
            }
        }
        let mut days = match (self.by_month_day.is_empty(), self.by_day.is_empty()) {
            (true, true) => (default_day as i32 <= len).then_some(default_day as i32).into_iter().collect(),
            (false, true) => month_days,
            (true, false) => weekday_days,
            // Both: a date must match both ("Friday the 13th").
            (false, false) => month_days.into_iter().filter(|d| weekday_days.contains(d)).collect(),
        };
        days.sort_unstable();
        days.dedup();
        days.into_iter().map(|d| Date::new(y, m, d as u8)).collect()
    }

    fn month_ok(&self, m: u8) -> bool {
        self.by_month.is_empty() || self.by_month.contains(&m)
    }

    fn month_day_ok(&self, d: Date) -> bool {
        let len = d.days_in_month() as i32;
        self.by_month_day.is_empty() || self.by_month_day.iter().any(|&md| (if md < 0 { len + 1 + md } else { md }) == d.day as i32)
    }

    fn day_ok(&self, d: Date) -> bool {
        self.month_ok(d.month) && self.month_day_ok(d) && (self.by_day.is_empty() || self.by_day.iter().any(|&(_, wd)| wd == d.weekday()))
    }
}

fn weekday(s: &str) -> Option<u8> {
    Some(match s {
        "SU" => 0,
        "MO" => 1,
        "TU" => 2,
        "WE" => 3,
        "TH" => 4,
        "FR" => 5,
        "SA" => 6,
        _ => return None,
    })
}

#[derive(Default)]
struct TzPart {
    daylight: bool,
    offset: Option<i32>,
    start: Option<DateTime>,
    rrule: Option<String>,
}

#[derive(Default)]
struct TzBuilder {
    id: String,
    parts: Vec<TzPart>,
    part: Option<TzPart>,
}

impl TzBuilder {
    /// The current rule: the newest STANDARD and DAYLIGHT blocks.
    fn build(&self) -> Option<Zone> {
        let newest = |daylight: bool| self.parts.iter().filter(|p| p.daylight == daylight).max_by_key(|p| p.start);
        let std = newest(false)?;
        let std_offset = std.offset?;
        let dst = newest(true).and_then(|d| {
            let start = transition(d.rrule.as_deref()?, d.start?)?;
            let end = transition(std.rrule.as_deref()?, std.start?)?;
            Some(Dst { offset: d.offset?, start, end })
        });
        Some(Zone { std: std_offset, dst })
    }
}

/// A yearly "FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU" rule as a transition at `at`'s time of day.
fn transition(rrule: &str, at: DateTime) -> Option<Transition> {
    let r = Rule::parse(rrule);
    let month = *r.by_month.first()?;
    let &(ord, weekday) = r.by_day.first()?;
    let week = match ord {
        1..=4 => ord as u8,
        _ => 5,
    };
    Some(Transition { month, week, weekday, minute: at.hour as u16 * 60 + at.minute as u16 })
}

#[derive(Clone, Debug)]
struct Prop {
    name: String,
    tzid: String,
    is_date: bool,
    value: String,
}

impl Prop {
    /// "NAME;PARAM=x;TZID="Some Zone":value" (the colon inside quotes does not count).
    fn parse(line: &str) -> Option<Prop> {
        let mut quoted = false;
        let colon = line.char_indices().find(|&(_, c)| {
            if c == '"' {
                quoted = !quoted;
            }
            c == ':' && !quoted
        })?.0;
        let (head, value) = (&line[..colon], &line[colon + 1..]);
        let mut parts = head.split(';');
        let name = parts.next()?.trim().to_ascii_uppercase();
        let mut p = Prop { name, tzid: String::new(), is_date: false, value: value.to_string() };
        for param in parts {
            if let Some((k, v)) = param.split_once('=') {
                match k.to_ascii_uppercase().as_str() {
                    "TZID" => p.tzid = v.trim_matches('"').to_string(),
                    "VALUE" => p.is_date = v.eq_ignore_ascii_case("DATE"),
                    _ => {}
                }
            }
        }
        Some(p)
    }

    fn when(&self) -> Option<When> {
        let v = self.value.trim();
        let (dt, utc) = parse_datetime(v)?;
        Some(if self.is_date || v.len() == 8 {
            When::Day(dt.date)
        } else if utc {
            When::Utc(crate::date::unix_from_local(dt))
        } else {
            When::Local(dt, self.tzid.clone())
        })
    }
}

/// "20261207", "20261207T090000" or "20261207T090000Z" -> (date and time, is UTC).
fn parse_datetime(v: &str) -> Option<(DateTime, bool)> {
    let b = v.as_bytes();
    let num = |a: usize, n: usize| -> Option<u32> { core::str::from_utf8(b.get(a..a + n)?).ok()?.parse().ok() };
    let date = Date::new(num(0, 4)? as i32, num(4, 2)? as u8, num(6, 2)? as u8);
    if !(1..=12).contains(&date.month) || date.day == 0 || date.day > date.days_in_month() {
        return None;
    }
    if b.len() < 15 || b[8] != b'T' {
        return Some((DateTime { date, hour: 0, minute: 0 }, false));
    }
    let (hour, minute) = (num(9, 2)? as u8, num(11, 2)? as u8);
    Some((DateTime { date, hour: hour.min(23), minute: minute.min(59) }, b.last() == Some(&b'Z')))
}

/// "+0100" / "-0530" -> minutes east of UTC.
fn utc_offset(v: &str) -> Option<i32> {
    let v = v.trim();
    let sign = if v.starts_with('-') { -1 } else { 1 };
    let digits = v.trim_start_matches(['+', '-']);
    let h: i32 = digits.get(0..2)?.parse().ok()?;
    let m: i32 = digits.get(2..4).and_then(|s| s.parse().ok()).unwrap_or(0);
    Some(sign * (h * 60 + m))
}

/// "PT1H30M", "P1D", "P2W" -> seconds.
fn duration(v: &str) -> Option<i64> {
    let v = v.trim();
    let (sign, v) = if let Some(r) = v.strip_prefix('-') { (-1, r) } else { (1, v.trim_start_matches('+')) };
    let v = v.strip_prefix('P')?;
    let mut total = 0i64;
    let mut n = 0i64;
    for c in v.chars() {
        match c {
            '0'..='9' => n = n * 10 + c.to_digit(10)? as i64,
            'W' => (total, n) = (total + n * 604800, 0),
            'D' => (total, n) = (total + n * 86400, 0),
            'H' => (total, n) = (total + n * 3600, 0),
            'M' => (total, n) = (total + n * 60, 0),
            'S' => (total, n) = (total + n, 0),
            'T' => {}
            _ => return None,
        }
    }
    Some(sign * total)
}

fn unescape(v: &str) -> String {
    let mut out = String::new();
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') | Some('N') => out.push(' '),
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    String::from(out.trim())
}

/// Joins folded lines (a line break followed by a space or tab continues the line).
fn unfold(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some(rest) = line.strip_prefix([' ', '\t'])
            && let Some(last) = out.last_mut() {
                last.push_str(rest);
                continue;
            }
        if !line.is_empty() {
            out.push(line.to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;


    const BERLIN_TZ: &str = "BEGIN:VTIMEZONE\r\nTZID:Europe/Berlin\r\nBEGIN:DAYLIGHT\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:+0200\r\nTZNAME:CEST\r\nDTSTART:19700329T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU\r\nEND:DAYLIGHT\r\nBEGIN:STANDARD\r\nTZOFFSETFROM:+0200\r\nTZOFFSETTO:+0100\r\nTZNAME:CET\r\nDTSTART:19701025T030000\r\nRRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\n";

    fn berlin() -> Zone {
        Zone::parse_posix("CET-1CEST,M3.5.0,M10.5.0/3").unwrap()
    }

    fn cal(events: &str) -> Calendar {
        Calendar::parse(&alloc::format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{BERLIN_TZ}{events}END:VCALENDAR\r\n"))
    }

    fn now() -> i64 {
        // Sunday 2026-12-06 14:47 in Berlin.
        berlin().unix(DateTime { date: Date::new(2026, 12, 6), hour: 14, minute: 47 })
    }

    fn list(c: Calendar, days: i64) -> Vec<(Date, u8, u8, String)> {
        upcoming(&[c], &berlin(), now(), days, 50).into_iter().map(|o| (o.start.date, o.start.hour, o.start.minute, o.title)).collect()
    }

    #[test]
    fn reads_the_vtimezone_block() {
        let c = cal("");
        assert_eq!(c.zones.len(), 1);
        assert_eq!(c.zones[0].1, berlin());
    }

    #[test]
    fn single_events_in_utc_named_zone_floating_and_all_day() {
        let c = cal(
            "BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Zahnarzt\r\nDTSTART;TZID=Europe/Berlin:20261207T154500\r\nDTEND;TZID=Europe/Berlin:20261207T163000\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:b\r\nSUMMARY:Call\r\nDTSTART:20261208T080000Z\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:c\r\nSUMMARY:Floating\r\nDTSTART:20261209T100000\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:d\r\nSUMMARY:Urlaub\r\nDTSTART;VALUE=DATE:20261210\r\nDTEND;VALUE=DATE:20261211\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:e\r\nSUMMARY:Gestern\r\nDTSTART:20261205T100000Z\r\nEND:VEVENT\r\n",
        );
        let l = list(c, 30);
        assert_eq!(l.len(), 4);
        assert_eq!(l[0], (Date::new(2026, 12, 7), 15, 45, "Zahnarzt".into()));
        assert_eq!(l[1], (Date::new(2026, 12, 8), 9, 0, "Call".into()));
        assert_eq!(l[2].3, "Floating");
        assert_eq!((l[3].0, l[3].3.as_str()), (Date::new(2026, 12, 10), "Urlaub"));
    }

    #[test]
    fn ongoing_events_still_show() {
        let c = cal("BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Workshop\r\nDTSTART;TZID=Europe/Berlin:20261206T140000\r\nDTEND;TZID=Europe/Berlin:20261206T160000\r\nEND:VEVENT\r\n");
        assert_eq!(list(c, 1).len(), 1);
    }

    #[test]
    fn weekly_repeats_with_skipped_and_moved_dates() {
        let c = cal(
            "BEGIN:VEVENT\r\nUID:w\r\nSUMMARY:Team\r\nDTSTART;TZID=Europe/Berlin:20261102T090000\r\nRRULE:FREQ=WEEKLY;BYDAY=MO,TH\r\nEXDATE;TZID=Europe/Berlin:20261210T090000\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:w\r\nSUMMARY:Team (moved)\r\nRECURRENCE-ID;TZID=Europe/Berlin:20261214T090000\r\nDTSTART;TZID=Europe/Berlin:20261215T110000\r\nEND:VEVENT\r\n",
        );
        let l = list(c, 14);
        let days: Vec<(u8, u8, &str)> = l.iter().map(|o| (o.0.day, o.1, o.3.as_str())).collect();
        assert_eq!(days, vec![(7, 9, "Team"), (15, 11, "Team (moved)"), (17, 9, "Team")]);
    }

    #[test]
    fn repeats_keep_their_hour_across_daylight_saving() {
        let c = cal("BEGIN:VEVENT\r\nUID:d\r\nSUMMARY:Daily\r\nDTSTART;TZID=Europe/Berlin:20260320T080000\r\nRRULE:FREQ=DAILY;COUNT=20\r\nEND:VEVENT\r\n");
        let z = berlin();
        let mut out = Vec::new();
        let from = z.unix(DateTime { date: Date::new(2026, 3, 27), hour: 0, minute: 0 });
        c.occurrences(&z, from, from + 5 * 86400, &mut out);
        assert!(out.iter().all(|o| o.appointment.start.hour == 8), "{out:?}");
        assert_eq!(out.len(), 5);
    }

    #[test]
    fn monthly_and_yearly_rules() {
        let c = cal(
            "BEGIN:VEVENT\r\nUID:m\r\nSUMMARY:Last Friday\r\nDTSTART:20260130T170000Z\r\nRRULE:FREQ=MONTHLY;BYDAY=-1FR\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:y\r\nSUMMARY:Geburtstag\r\nDTSTART;VALUE=DATE:19900112\r\nRRULE:FREQ=YEARLY\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:n\r\nSUMMARY:Second Tuesday\r\nDTSTART:20260113T090000Z\r\nRRULE:FREQ=MONTHLY;INTERVAL=1;BYDAY=2TU;UNTIL=20261231T235959Z\r\nEND:VEVENT\r\n",
        );
        let l = list(c, 60);
        let found = |t: &str| l.iter().filter(|o| o.3 == t).map(|o| o.0).collect::<Vec<_>>();
        assert_eq!(found("Last Friday"), vec![Date::new(2026, 12, 25), Date::new(2027, 1, 29)]);
        assert_eq!(found("Geburtstag"), vec![Date::new(2027, 1, 12)]);
        assert_eq!(found("Second Tuesday"), vec![Date::new(2026, 12, 8)]);
    }

    #[test]
    fn set_positions_and_combined_days() {
        let c = cal(
            // Outlook writes "last Friday" and "last weekday" with BYSETPOS.
            "BEGIN:VEVENT\r\nUID:p\r\nSUMMARY:Last Friday\r\nDTSTART:20260130T170000Z\r\nRRULE:FREQ=MONTHLY;BYDAY=FR;BYSETPOS=-1\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:q\r\nSUMMARY:Last weekday\r\nDTSTART:20260130T170000Z\r\nRRULE:FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:f\r\nSUMMARY:Friday 13th\r\nDTSTART:20260213T200000Z\r\nRRULE:FREQ=MONTHLY;BYDAY=FR;BYMONTHDAY=13\r\nEND:VEVENT\r\n",
        );
        let l = upcoming(&[c], &berlin(), now(), 800, 500);
        let found = |t: &str| l.iter().filter(|o| o.title == t).map(|o| o.start.date).collect::<Vec<_>>();
        assert_eq!(found("Last Friday")[..2], [Date::new(2026, 12, 25), Date::new(2027, 1, 29)]);
        assert_eq!(found("Last weekday")[..2], [Date::new(2026, 12, 31), Date::new(2027, 1, 29)]);
        assert_eq!(found("Friday 13th"), vec![Date::new(2027, 8, 13), Date::new(2028, 10, 13)]);
    }

    #[test]
    fn cancelled_events_and_escapes() {
        let c = cal(
            "BEGIN:VEVENT\r\nUID:x\r\nSUMMARY:Gone\r\nSTATUS:CANCELLED\r\nDTSTART:20261207T100000Z\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:y\r\nSUMMARY:Lunch\\, then\r\n  walk\\; fun\r\nDTSTART:20261207T110000Z\r\nEND:VEVENT\r\n",
        );
        let l = list(c, 3);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].3, "Lunch, then walk; fun");
    }

    #[test]
    fn outlook_style_zone_names_and_durations() {
        let text = "BEGIN:VCALENDAR\r\nBEGIN:VTIMEZONE\r\nTZID:W. Europe Standard Time\r\nBEGIN:STANDARD\r\nDTSTART:16010101T030000\r\nTZOFFSETFROM:+0200\r\nTZOFFSETTO:+0100\r\nRRULE:FREQ=YEARLY;INTERVAL=1;BYDAY=-1SU;BYMONTH=10\r\nEND:STANDARD\r\nBEGIN:DAYLIGHT\r\nDTSTART:16010101T020000\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:+0200\r\nRRULE:FREQ=YEARLY;INTERVAL=1;BYDAY=-1SU;BYMONTH=3\r\nEND:DAYLIGHT\r\nEND:VTIMEZONE\r\nBEGIN:VEVENT\r\nUID:o\r\nSUMMARY:Review\r\nDTSTART;TZID=\"W. Europe Standard Time\":20261207T130000\r\nDURATION:PT1H\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let c = Calendar::parse(text);
        assert_eq!(c.zones[0].1, berlin());
        let l = upcoming(&[c], &berlin(), now(), 3, 10);
        assert_eq!((l[0].start.hour, l[0].title.as_str()), (13, "Review"));
        assert_eq!(duration("P1DT2H"), Some(93600));
    }

    #[test]
    fn viewer_in_another_zone_sees_converted_times() {
        let c = cal("BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Call\r\nDTSTART;TZID=Europe/Berlin:20261207T150000\r\nEND:VEVENT\r\n");
        let ny = Zone::parse_posix("EST5EDT,M3.2.0,M11.1.0").unwrap();
        let l = upcoming(&[c], &ny, now(), 3, 10);
        assert_eq!(l[0].start.hour, 9);
    }
}
