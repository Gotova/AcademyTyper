//! The calendar links from the app's settings, fetched by the board itself every 15 minutes while
//! it is online (like the app: SOVEREIGN_GATE.md 6), for its own calendar screen.
//!
//! The links are private (anyone who has one can read the calendar), so they never appear in the
//! log; only the calendar's name does.

use alloc::vec::Vec;
use core::cell::RefCell;
use core::sync::atomic::Ordering;
use desk_render::{Appointment, Calendar, Zone, upcoming};
use embassy_futures::select::{Either, select};
use embassy_net::Stack;
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Instant, Timer};
use log::{info, warn};

/// The links from the settings, whenever they change.
pub static LINKS: Signal<CriticalSectionRawMutex, Vec<desk_link::Calendar>> = Signal::new();
/// The calendars as last fetched, with their links in the same order (a calendar that failed
/// keeps its last good copy).
static CALENDARS: Mutex<CriticalSectionRawMutex, RefCell<Fetched>> = Mutex::new(RefCell::new((Vec::new(), Vec::new())));
type Fetched = (Vec<desk_link::Calendar>, Vec<Calendar>);

const EVERY: Duration = Duration::from_secs(15 * 60);
const RETRY: Duration = Duration::from_secs(5 * 60);
/// As far ahead as the app looks, and as many appointments as it keeps.
const DAYS_AHEAD: i64 = 21;
const MAX_APPOINTMENTS: usize = 16;

/// The appointments that haven't ended, from now on.
pub fn appointments(zone: &Zone, now: i64) -> Vec<Appointment> {
    CALENDARS.lock(|c| upcoming(&c.borrow().1, zone, now, DAYS_AHEAD, MAX_APPOINTMENTS))
}

/// Drops the calendars whose links are not in `keep`.
fn forget_others(keep: &[desk_link::Calendar]) {
    CALENDARS.lock(|c| {
        let (links, cals) = &mut *c.borrow_mut();
        let mut i = 0;
        while i < links.len() {
            if keep.contains(&links[i]) {
                i += 1;
            } else {
                links.remove(i);
                cals.remove(i);
            }
        }
    });
}

#[embassy_executor::task]
pub async fn task(stack: Stack<'static>, mut links: Vec<desk_link::Calendar>) {
    'next: loop {
        // Calendars no longer in the settings go at once.
        forget_others(&links);
        if links.is_empty() {
            links = LINKS.wait().await;
            continue;
        }
        while !crate::wifi::ONLINE.load(Ordering::Relaxed) || crate::net::UNIX.load(Ordering::Relaxed) == 0 {
            if let Either::Second(new) = select(Timer::after(Duration::from_secs(5)), LINKS.wait()).await {
                links = new;
                continue 'next;
            }
        }
        let mut failed = false;
        for link in links.clone() {
            let started = Instant::now();
            let name = if link.name.is_empty() { "calendar" } else { link.name.as_str() };
            match crate::net::get(stack, &link.url).await {
                Ok(body) => {
                    let text = alloc::string::String::from_utf8_lossy(&body);
                    if !text.contains("BEGIN:VCALENDAR") {
                        warn!("{name}: the link is not a calendar (no ICS data)");
                        failed = true;
                        continue;
                    }
                    let cal = Calendar::parse(&text);
                    info!("{name}: {} KB in {} ms", body.len() / 1024, started.elapsed().as_millis());
                    CALENDARS.lock(|c| {
                        let (links, cals) = &mut *c.borrow_mut();
                        match links.iter().position(|l| *l == link) {
                            Some(i) => cals[i] = cal,
                            None => {
                                links.push(link);
                                cals.push(cal);
                            }
                        }
                    });
                }
                Err(e) => {
                    warn!("{name}: {e}");
                    failed = true;
                }
            }
        }
        let wait = if failed { RETRY } else { EVERY };
        if let Either::Second(new) = select(Timer::after(wait), LINKS.wait()).await {
            links = new;
        }
    }
}
