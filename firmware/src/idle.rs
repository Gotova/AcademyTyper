//! The screens the board draws itself while no PC drives it (SOVEREIGN_GATE.md 3, 8.4), with the
//! same `desk_render` functions the app uses, from what the board keeps: settings, time zone,
//! progress, the room climate and the clock.
//!
//! The clock (with the weather the board fetches itself, `firmware::weather`) and the calendar (with
//! the appointments from the calendar links, `firmware::calendar`); KEY switches between them.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use desk_link::BoardSettings;
use desk_render::rules;
use desk_render::screens::{CalendarData, ClockData, Common, Status, StatusData};
use desk_render::{Appointment, Screen};
use desk_render::sprite::{Px, Sprite};
use desk_render::text::Lang;
use desk_render::zone::{Dst, Transition, Zone};
use progress::Progress;

include!(concat!(env!("OUT_DIR"), "/characters.rs"));

/// A character's desk sprite ("idle", "sleeping" or "typing"), built into the firmware.
pub fn character(name: &str, pose: &str) -> Option<Sprite> {
    let (_, _, w, h, packed) = CHARACTERS.iter().find(|(n, p, ..)| *n == name && *p == pose)?;
    let px = (0..(*w * *h) as usize)
        .map(|i| match (packed[i / 4] >> (i % 4 * 2)) & 3 {
            1 => Px::Ink,
            2 => Px::Paper,
            _ => Px::Clear,
        })
        .collect();
    Some(Sprite { width: *w, height: *h, px })
}

/// The time zone as the renderer takes it.
pub fn zone(z: &desk_link::Zone) -> Zone {
    let t = |t: desk_link::Transition| Transition { month: t.month, week: t.week, weekday: t.weekday, minute: t.minute };
    Zone { std: z.std, dst: z.dst.map(|d| Dst { offset: d.offset, start: t(d.start), end: t(d.end) }) }
}

/// Everything the board's own screens are drawn from.
pub struct Inputs<'a> {
    /// Unix seconds, if the board knows the time.
    pub now: Option<i64>,
    /// Milliseconds since start, for snow drifting.
    pub ms: u64,
    pub zone: Zone,
    pub settings: Option<&'a BoardSettings>,
    pub progress: Option<&'a Progress>,
    /// Hundredths of a °C, tenths of a percent.
    pub climate: Option<(i16, u16)>,
    /// Networks are stored but the board isn't on one.
    pub offline: bool,
    /// The newest stored network (shown while the board connects and the time is unknown).
    pub network: Option<String>,
    /// The battery level, when one is fitted.
    pub battery: Option<u8>,
    /// The battery charges (the bars fill up).
    pub charging: bool,
    pub weather: Option<desk_render::WeatherNow>,
    /// Clock or calendar.
    pub screen: Screen,
    pub appointments: Vec<Appointment>,
}

/// The screen to show now, packed like a Frame from the app.
pub fn screen(i: &Inputs) -> Vec<u8> {
    let charging = (i.battery.is_some() && i.charging).then_some((i.ms / 1000) as u32);
    let lang = match i.settings.map(|s| s.language.as_str()) {
        Some("en") => Lang::En,
        _ => Lang::De,
    };
    let character_name = i.progress.map_or("apprentice", |p| p.character.value.as_str());
    // Not set up yet (no settings from an app): the hello screen. Set up but the time is unknown
    // (after the power was off, until a time server or an app answers): connecting.
    let (Some(settings), Some(now)) = (i.settings, i.now) else {
        let now = i.zone.local(i.now.unwrap_or(0));
        let common = Common { lang, now, battery: i.battery, charging, offline: false };
        let status = match (i.settings, &i.network) {
            (Some(_), Some(network)) => Status::Connecting { network: network.to_uppercase() },
            _ => Status::Hello,
        };
        let data = StatusData { common, status, character: None };
        return desk_render::status(&data).packed().to_vec();
    };
    let local = i.zone.local(now);
    if i.screen == Screen::Calendar {
        let prefix = format!("{:04}-{:02}-", local.date.year, local.date.month);
        let goal_days = i.progress.map_or(Vec::new(), |p| p.goal_days.iter().filter_map(|k| k.strip_prefix(&prefix)?.parse().ok()).collect());
        let data = CalendarData {
            common: Common { lang, now: local, battery: i.battery, charging, offline: i.offline },
            goal_days,
            show_goals: settings.show_goal_markers,
            appointments: i.appointments.clone(),
        };
        return desk_render::calendar(&data).packed().to_vec();
    }
    let night = rules::is_night(local, &settings.night_from, &settings.night_to);
    let character = character(character_name, if night { "sleeping" } else { "idle" });
    let words_today = i.progress.map_or(0, |p| p.day_words(&day_key(&i.zone, now, settings.day_rollover_hour))) as u64;
    let data = ClockData {
        common: Common { lang, now: local, battery: i.battery, charging, offline: i.offline },
        nickname: settings.nickname.clone(),
        night,
        weather: i.weather,
        room: i.climate.map(|(c, h)| ((c as i32 + 5) / 10, (h / 10).min(100) as u8)),
        words_today,
        daily_goal: settings.daily_goal as u64,
        character,
        snow: desk_render::scene::snows(character_name).then_some(i.ms),
    };
    desk_render::clock(&data).packed().to_vec()
}

/// The writing day ("YYYY-MM-DD") as the app counts it: a new day starts at the rollover hour.
pub fn day_key(zone: &Zone, unix: i64, rollover_hour: u8) -> String {
    let d = zone.local(unix - rollover_hour as i64 * 3600).date;
    format!("{:04}-{:02}-{:02}", d.year, d.month, d.day)
}
