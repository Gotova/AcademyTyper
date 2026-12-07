//! Calendar dates and times without any time zone, and conversions to and from Unix seconds.

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub year: i32,
    /// 1–12
    pub month: u8,
    /// 1–31
    pub day: u8,
}

impl Date {
    pub const fn new(year: i32, month: u8, day: u8) -> Self {
        Self { year, month, day }
    }

    /// Days since 1970-01-01 (Howard Hinnant's algorithm).
    pub fn days_since_epoch(self) -> i64 {
        let y = self.year as i64 - if self.month <= 2 { 1 } else { 0 };
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = y - era * 400;
        let m = self.month as i64;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + self.day as i64 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 719468
    }

    /// 0 = Sunday … 6 = Saturday.
    pub fn weekday(self) -> u8 {
        (self.days_since_epoch() + 4).rem_euclid(7) as u8
    }

    /// 0 = Monday … 6 = Sunday (calendar columns).
    pub fn weekday_from_monday(self) -> u8 {
        (self.weekday() + 6) % 7
    }

    pub fn days_in_month(self) -> u8 {
        match self.month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            _ if (self.year % 4 == 0 && self.year % 100 != 0) || self.year % 400 == 0 => 29,
            _ => 28,
        }
    }
}

/// A local date and time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DateTime {
    pub date: Date,
    pub hour: u8,
    pub minute: u8,
}

/// The date for a count of days since 1970-01-01 (Howard Hinnant's algorithm).
pub fn civil_from_days(days: i64) -> Date {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    let year = (yoe + era * 400 + if month <= 2 { 1 } else { 0 }) as i32;
    Date::new(year, month, day)
}

/// Seconds since 1970 for a wall-clock time, counting it as if it were UTC.
pub fn unix_from_local(dt: DateTime) -> i64 {
    dt.date.days_since_epoch() * 86400 + dt.hour as i64 * 3600 + dt.minute as i64 * 60
}

/// The wall-clock time `offset_min` minutes east of UTC.
pub fn local_from_unix(unix: i64, offset_min: i32) -> DateTime {
    let t = unix + offset_min as i64 * 60;
    let days = t.div_euclid(86400);
    let secs = t.rem_euclid(86400);
    DateTime { date: civil_from_days(days), hour: (secs / 3600) as u8, minute: (secs % 3600 / 60) as u8 }
}

/// The date `n` days after `d`.
pub fn add_days(d: Date, n: i64) -> Date {
    civil_from_days(d.days_since_epoch() + n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekdays() {
        assert_eq!(Date::new(1970, 1, 1).weekday(), 4); // Thursday
        assert_eq!(Date::new(2026, 12, 6).weekday(), 0); // Sunday
        assert_eq!(Date::new(2026, 12, 1).weekday_from_monday(), 1); // Tuesday
        assert_eq!(Date::new(2000, 2, 29).weekday(), 2); // Tuesday
    }

    #[test]
    fn month_lengths() {
        assert_eq!(Date::new(2024, 2, 1).days_in_month(), 29);
        assert_eq!(Date::new(2100, 2, 1).days_in_month(), 28);
        assert_eq!(Date::new(2026, 12, 1).days_in_month(), 31);
    }

    #[test]
    fn round_trips() {
        for days in [-1000_i64, 0, 1, 20428, 20793, 47482] {
            assert_eq!(civil_from_days(days).days_since_epoch(), days);
        }
        assert_eq!(civil_from_days(20793), Date::new(2026, 12, 6));
    }

    #[test]
    fn local_times() {
        // 2026-12-06 13:47 UTC is 14:47 in Berlin (UTC+1 in winter).
        let unix = unix_from_local(DateTime { date: Date::new(2026, 12, 6), hour: 13, minute: 47 });
        assert_eq!(local_from_unix(unix, 60), DateTime { date: Date::new(2026, 12, 6), hour: 14, minute: 47 });
        assert_eq!(local_from_unix(unix, -600).date, Date::new(2026, 12, 6));
    }
}
