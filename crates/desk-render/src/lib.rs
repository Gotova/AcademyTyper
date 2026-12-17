//! Draws the AcademyTyper Sovereign Gate (a 400 x 300 black-and-white reflective screen) and works
//! out its data: time zones with their daylight-saving rules, and appointments from calendar
//! links (ICS), plus the display's own rules (which screen shows, when it is night) and the dorm's
//! furniture table.
//!
//! The same code runs in the PC app (preview) and on the ESP32-S3 board, so it has no
//! dependencies and needs only `alloc`. The board draws every screen itself from data the PC
//! sends; the PC never sends pictures.

#![no_std]

extern crate alloc;

pub mod battery;
pub mod cinzel;
pub mod cover;
pub mod date;
pub mod dorm;
pub mod font;
pub mod fonts;
pub mod frame;
pub mod ics;
pub mod panel;
pub mod rankup;
pub mod icons;
mod jsmath;
pub mod ritual;
pub mod rules;
pub mod scene;
pub mod sky;
pub mod screens;
pub mod sprite;
pub mod status_icons;
pub mod text;
pub mod title;
pub mod zone;

pub use date::{Date, DateTime, add_days, civil_from_days, local_from_unix};
pub use frame::{Frame, HEIGHT, WIDTH};
pub use ics::{Calendar, upcoming};
pub use screens::{AcademyData, Appointment, Assignment, CalendarData, ClockData, Common, MusicData, Status, StatusData, WeatherNow, academy, calendar, clock, music, status};
pub use rules::Screen;
pub use sky::SkyTime;
pub use text::Lang;
pub use zone::{Transition, Zone};
