//! Downloads the user's calendar links and lists the upcoming appointments.

use desk_render::{Appointment, Calendar, Zone, upcoming};

use super::{CalendarLink, http};

/// How far ahead the display looks, and how many appointments it keeps.
const DAYS_AHEAD: i64 = 21;
const MAX_APPOINTMENTS: usize = 16;

/// Upcoming appointments from all calendars, and the error for each link that failed (by URL).
pub fn load(links: &[CalendarLink], zone: &Zone) -> (Vec<Appointment>, Vec<(String, String)>) {
    let mut calendars = Vec::new();
    let mut errors = Vec::new();
    for link in links {
        match http::get(&link.url) {
            Ok(body) => {
                let text = String::from_utf8_lossy(&body);
                if !text.contains("BEGIN:VCALENDAR") {
                    errors.push((link.url.clone(), "this link is not a calendar (no ICS data)".to_string()));
                    continue;
                }
                calendars.push(Calendar::parse(&text));
            }
            Err(e) => errors.push((link.url.clone(), e)),
        }
    }
    let now = chrono::Utc::now().timestamp();
    (upcoming(&calendars, zone, now, DAYS_AHEAD, MAX_APPOINTMENTS), errors)
}
