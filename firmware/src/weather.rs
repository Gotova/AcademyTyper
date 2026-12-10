//! The weather for the board's own clock: fetched from Open-Meteo every 30 minutes while the board
//! is online and a place is set in the app's settings.

use core::cell::RefCell;
use core::sync::atomic::Ordering;
use desk_link::Place;
use desk_render::WeatherNow;
use embassy_futures::select::{Either, select};
use embassy_net::Stack;
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Instant, Timer};
use log::{info, warn};

/// The place from the settings, whenever it changes.
pub static PLACE: Signal<CriticalSectionRawMutex, Option<Place>> = Signal::new();
/// The last weather and when it was fetched.
pub static NOW: Mutex<CriticalSectionRawMutex, RefCell<Option<(WeatherNow, Instant)>>> = Mutex::new(RefCell::new(None));

const EVERY: Duration = Duration::from_secs(30 * 60);
const RETRY: Duration = Duration::from_secs(5 * 60);
/// Older weather is not shown.
const STALE: Duration = Duration::from_secs(3 * 60 * 60);

/// The weather to show (None when there is none or it is too old).
pub fn current() -> Option<WeatherNow> {
    NOW.lock(|w| w.borrow().as_ref().filter(|(_, at)| at.elapsed() < STALE).map(|(w, _)| *w))
}

#[embassy_executor::task]
pub async fn task(stack: Stack<'static>, mut place: Option<Place>) {
    'next: loop {
        let Some(p) = place.clone() else {
            NOW.lock(|w| *w.borrow_mut() = None);
            place = PLACE.wait().await;
            continue;
        };
        // Online with a known time (certificates are checked against it).
        while !crate::wifi::ONLINE.load(Ordering::Relaxed) || crate::net::UNIX.load(Ordering::Relaxed) == 0 {
            if let Either::Second(new) = select(Timer::after(Duration::from_secs(5)), PLACE.wait()).await {
                place = new;
                continue 'next;
            }
        }
        let started = Instant::now();
        let wait = match crate::net::get(stack, &desk_net::weather::url(p.latitude, p.longitude)).await {
            Ok(body) => match desk_net::weather::parse(&body) {
                Some(w) => {
                    info!("weather for {}: {} °C in {} ms", p.name, w.temp, started.elapsed().as_millis());
                    NOW.lock(|now| *now.borrow_mut() = Some((w, Instant::now())));
                    EVERY
                }
                None => {
                    warn!("weather: unreadable answer");
                    RETRY
                }
            },
            Err(e) => {
                warn!("weather: {e}");
                RETRY
            }
        };
        if let Either::Second(new) = select(Timer::after(wait), PLACE.wait()).await {
            place = new;
        }
    }
}
