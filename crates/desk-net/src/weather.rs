//! The weather from Open-Meteo (free, no account or key), as the app fetches it
//! (`src-tauri/src/desk/weather.rs`): current temperature and weather code, today's high and low.

use alloc::format;
use alloc::string::String;
use desk_render::WeatherNow;
use desk_render::icons::Weather;

/// The link for a place.
pub fn url(latitude: f32, longitude: f32) -> String {
    format!(
        "https://api.open-meteo.com/v1/forecast?latitude={latitude:.4}&longitude={longitude:.4}&current=temperature_2m,weather_code&daily=temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=1"
    )
}

/// Reads the answer (JSON). Only the four numbers are needed, so they are looked up by name
/// instead of parsing the whole document.
pub fn parse(body: &[u8]) -> Option<WeatherNow> {
    let text = core::str::from_utf8(body).ok()?;
    let current = object(text, "current")?;
    let daily = object(text, "daily")?;
    Some(WeatherNow {
        kind: Weather::from_wmo(number(current, "weather_code")? as u8),
        temp: round(number(current, "temperature_2m")?),
        high: round(number(daily, "temperature_2m_max")?),
        low: round(number(daily, "temperature_2m_min")?),
    })
}

fn round(v: f32) -> i32 {
    if v >= 0.0 { (v + 0.5) as i32 } else { (v - 0.5) as i32 }
}

/// The text of the object `"key": { ... }` (with nested braces).
fn object<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let after = value_after(text, key)?;
    let rest = after.strip_prefix('{')?;
    let mut depth = 1;
    for (i, c) in rest.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&rest[..i]);
                }
            }
            _ => {}
        }
    }
    None
}

/// The number at `"key":` (or the first one of an array there).
fn number(text: &str, key: &str) -> Option<f32> {
    let v = value_after(text, key)?;
    let v = v.strip_prefix('[').map_or(v, str::trim_start);
    let end = v.find(|c: char| !(c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | 'e' | 'E'))).unwrap_or(v.len());
    v[..end].parse().ok()
}

/// What follows `"key":`, without leading spaces. A key that only appears inside a string value
/// can't match, as the quotes and colon are part of the search.
fn value_after<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{key}\"");
    let mut from = 0;
    while let Some(i) = text[from..].find(&needle) {
        let after = text[from + i + needle.len()..].trim_start();
        if let Some(v) = after.strip_prefix(':') {
            return Some(v.trim_start());
        }
        from += i + needle.len();
    }
    None
}
