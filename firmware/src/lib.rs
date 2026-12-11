//! The board's own parts; the program is in `bin/main.rs`.

#![no_std]

extern crate alloc;

pub mod battery;
pub mod calendar;
pub mod clock;
pub mod display;
pub mod flash;
pub mod idle;
pub mod keep;
pub mod link;
pub mod logger;
pub mod net;
pub mod ota;
pub mod weather;
pub mod wifi;
