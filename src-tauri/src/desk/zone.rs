//! The PC's time zone (from Windows), in the form the display uses and sends to the board.

use desk_render::zone::{Dst, Transition, Zone};
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};

/// Windows' current time zone with its daylight-saving rule.
pub fn current() -> Zone {
    let mut tz = TIME_ZONE_INFORMATION::default();
    unsafe {
        GetTimeZoneInformation(&mut tz);
    }
    // Windows counts minutes west of UTC; the display counts east.
    let std = -(tz.Bias + tz.StandardBias);
    let rule = |t: &SYSTEMTIME| Transition {
        month: t.wMonth as u8,
        week: t.wDay as u8,
        weekday: t.wDayOfWeek as u8,
        minute: t.wHour * 60 + t.wMinute,
    };
    // A month of 0 means no daylight saving; a year other than 0 means a fixed date, which
    // Windows only uses for historic rules.
    let dst = (tz.DaylightDate.wMonth != 0 && tz.DaylightDate.wYear == 0 && tz.StandardDate.wMonth != 0).then(|| Dst {
        offset: -(tz.Bias + tz.DaylightBias),
        start: rule(&tz.DaylightDate),
        end: rule(&tz.StandardDate),
    });
    Zone { std, dst }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_zone_matches_the_clock() {
        // Whatever zone this PC is in, converting now must give the same local time as chrono.
        let zone = current();
        let now = chrono::Local::now();
        let local = zone.local(now.timestamp());
        use chrono::Timelike;
        assert_eq!((local.hour as u32, local.minute as u32), (now.hour(), now.minute()));
    }
}
