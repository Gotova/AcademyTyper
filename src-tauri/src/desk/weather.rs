//! Weather from Open-Meteo (free, no account or key) and its place search.

use desk_render::WeatherNow;
use desk_render::icons::Weather;
use serde::{Deserialize, Serialize};

use super::http;

/// A place the user picked for the weather.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
}

/// Current weather and today's high and low at a place.
pub fn fetch(place: &Place) -> Result<WeatherNow, String> {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.4}&longitude={:.4}&current=temperature_2m,weather_code&daily=temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=1",
        place.latitude, place.longitude
    );
    parse(&http::get(&url)?)
}

fn parse(body: &[u8]) -> Result<WeatherNow, String> {
    let v: serde_json::Value = serde_json::from_slice(body).map_err(|e| e.to_string())?;
    let num = |p: &str| v.pointer(p).and_then(|x| x.as_f64()).ok_or_else(|| format!("weather answer lacks {p}"));
    Ok(WeatherNow {
        kind: Weather::from_wmo(num("/current/weather_code")? as u8),
        temp: num("/current/temperature_2m")?.round() as i32,
        high: num("/daily/temperature_2m_max/0")?.round() as i32,
        low: num("/daily/temperature_2m_min/0")?.round() as i32,
    })
}

/// Places matching a name, for the settings ("Hannover" -> Hannover, Lower Saxony, Germany).
pub fn search(name: &str, lang: &str) -> Result<Vec<Place>, String> {
    let q: String = name.trim().bytes().map(|b| match b {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (b as char).to_string(),
        _ => format!("%{b:02X}"),
    }).collect();
    let url = format!("https://geocoding-api.open-meteo.com/v1/search?name={q}&count=6&language={lang}&format=json");
    let v: serde_json::Value = serde_json::from_slice(&http::get(&url)?).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for r in v.get("results").and_then(|r| r.as_array()).into_iter().flatten() {
        let text = |k: &str| r.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let (Some(lat), Some(lon)) = (r.get("latitude").and_then(|x| x.as_f64()), r.get("longitude").and_then(|x| x.as_f64())) else { continue };
        let name = [text("name"), text("admin1"), text("country")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
        out.push(Place { name, latitude: lat, longitude: lon });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs the internet: `cargo test finds_places -- --ignored`.
    #[test]
    #[ignore]
    fn finds_places() {
        for (q, lang) in [("Hannover", "de"), ("München", "de"), ("Hannover", "en")] {
            let found = search(q, lang).unwrap_or_else(|e| panic!("{q}: {e}"));
            assert!(!found.is_empty(), "{q} ({lang}): nothing found");
        }
        let hannover = Place { name: "Hannover".into(), latitude: 52.37, longitude: 9.73 };
        fetch(&hannover).expect("the weather at the place");
    }

    #[test]
    fn reads_an_open_meteo_answer() {
        let body = br#"{"current":{"time":"2026-12-06T14:45","temperature_2m":8.6,"weather_code":61},"daily":{"temperature_2m_max":[11.7],"temperature_2m_min":[5.5]}}"#;
        let w = parse(body).unwrap();
        assert_eq!((w.kind, w.temp, w.high, w.low), (Weather::Rain, 9, 12, 6));
    }
}
