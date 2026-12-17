//! Commands behind the Sovereign Gate part of the settings window: the preview (exactly what the
//! board will show, drawn by the same code) and the display's settings.

use tauri::{AppHandle, State};

use super::weather::Place;
use super::{CalendarLink, DeskSettings, SharedCache, View};
use crate::state::Shared;

/// The current screen, packed one bit per pixel (400 x 300, rows top to bottom, 1 = ink); `rank`
/// picks which rank's animation the rank-up preview plays.
#[tauri::command]
pub fn desk_frame(app: AppHandle, cache: State<'_, SharedCache>, view: View, rank: Option<usize>) -> Vec<u8> {
    if rank.is_some() {
        cache.lock().unwrap().preview_rank = rank;
    }
    frame_bits(&app, view)
}

/// A screen packed for the preview and the board.
pub fn frame_bits(app: &AppHandle, view: View) -> Vec<u8> {
    // A drawing bug must never take the whole app down: show an empty screen and log it instead.
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| super::render(app, view))) {
        Ok(frame) => frame.packed().to_vec(),
        Err(_) => {
            eprintln!("desk preview: drawing the {view:?} screen failed");
            desk_render::Frame::new().packed().to_vec()
        }
    }
}

/// Problems the settings should show: (what, message); `what` is "weather" or a calendar's URL.
#[tauri::command]
pub fn desk_problems(cache: State<'_, SharedCache>) -> Vec<(String, String)> {
    let c = cache.lock().unwrap();
    let mut out = c.calendar_errors.clone();
    if let Some(e) = &c.weather_error {
        out.push(("weather".into(), e.clone()));
    }
    out
}

#[tauri::command]
pub fn desk_settings(shared: State<'_, Shared>) -> DeskSettings {
    shared.lock().unwrap().data.desk.clone()
}

/// Saves the display settings; weather and calendars are fetched again if they changed (the
/// settings window hears about it through the "desk" event).
#[tauri::command]
pub fn desk_update_settings(app: AppHandle, settings: DeskSettings) -> Result<(), String> {
    crate::change(&app, |core| {
        core.data.desk = clean(settings, &core.data.desk);
        Ok(())
    })?;
    super::nudge(&app);
    Ok(())
}

/// Settings as the page sent them, tidied up and within the allowed ranges.
fn clean(mut s: DeskSettings, old: &DeskSettings) -> DeskSettings {
    s.nickname = s.nickname.trim().chars().take(24).collect();
    s.language = if s.lang() == desk_render::Lang::En { "en" } else { "de" }.into();
    for (t, fallback) in [(&mut s.night_from, &old.night_from), (&mut s.night_to, &old.night_to)] {
        if desk_render::rules::parse_hhmm(t).is_none() {
            *t = fallback.clone();
        }
    }
    // Calendars: a link is needed, each link once, and every calendar gets a name.
    let mut calendars: Vec<CalendarLink> = Vec::new();
    for c in s.calendars {
        let url = c.url.trim().to_string();
        if url.is_empty() || calendars.iter().any(|k| k.url == url) {
            continue;
        }
        let mut name: String = c.name.trim().chars().take(40).collect();
        if name.is_empty() {
            name = format!("{} {}", if s.language == "en" { "Calendar" } else { "Kalender" }, calendars.len() + 1);
        }
        calendars.push(CalendarLink { name, url });
    }
    s.calendars = calendars;
    // Profiles: trimmed, no doubles, and this PC's nickname is always one of them.
    let mut profiles: Vec<String> = Vec::new();
    for p in s.profiles.iter().chain(std::iter::once(&s.nickname)) {
        let p: String = p.trim().chars().take(24).collect();
        if !p.is_empty() && !profiles.iter().any(|q| q.eq_ignore_ascii_case(&p)) {
            profiles.push(p);
        }
    }
    s.profiles = profiles;
    s
}

/// Places matching a name, for picking where the weather is for.
#[tauri::command]
pub async fn desk_search_place(name: String, language: String) -> Result<Vec<Place>, String> {
    crate::blocking(move || super::weather::search(&name, if language == "en" { "en" } else { "de" })).await?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendars_get_names_and_each_link_counts_once() {
        let link = |name: &str, url: &str| CalendarLink { name: name.into(), url: url.into() };
        let s = DeskSettings { calendars: vec![link("  Arbeit ", " https://a/x.ics "), link("", "https://b/y.ics"), link("Doppelt", "https://a/x.ics"), link("Leer", "  ")], ..Default::default() };
        let got = clean(s, &DeskSettings::default()).calendars;
        assert_eq!(got, vec![link("Arbeit", "https://a/x.ics"), link("Kalender 2", "https://b/y.ics")]);
    }

    #[test]
    fn bad_night_times_keep_the_old_ones() {
        let s = DeskSettings { night_from: "25:00".into(), night_to: "06:30".into(), ..Default::default() };
        let got = clean(s, &DeskSettings::default());
        assert_eq!((got.night_from.as_str(), got.night_to.as_str()), ("21:00", "06:30"));
    }
}
