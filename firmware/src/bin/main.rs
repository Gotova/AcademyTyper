//! AcademyTyper Sovereign Gate firmware: the skeleton prepared before the boards arrived.
//!
//! What it does so far:
//! - drives the speaker amp off (GPIO 46 low) and never touches the microphones (GPIO 10, ES7210);
//! - starts the display and shows the "hello" status screen drawn by `desk_render`;
//! - talks the `desk_link` protocol over the board's own USB serial port: answers Hello and Ping,
//!   shows Frame / Rows, sends Screenshots;
//! - reports the KEY button (short / long press).
//!
//! Still to come (SOVEREIGN_GATE.md 8): clock chip, sensor, settings and Wi-Fi in flash, idle
//! screens, Wi-Fi, updates into the second program slot.

#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;
use embassy_executor::Spawner;
use embassy_futures::select::{Either, select};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_time::{Duration, Instant, Timer};
use embedded_io_async::{Read, Write};
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::gpio::{Input, InputConfig, Level, Output, OutputConfig, Pull};
use esp_hal::spi::Mode;
use esp_hal::spi::master::{Config as SpiConfig, Spi};
use esp_hal::time::Rate;
use esp_hal::timer::timg::TimerGroup;
use esp_hal::usb::usb_serial_jtag::UsbSerialJtag;
use log::info;

use desk_link::{BoardInfo, FRAME_BYTES, FromBoard, Packet, Press, ROW_BYTES, Reader, Sender, ToBoard};
use firmware::display::Display;

esp_bootloader_esp_idf::esp_app_desc!();

const FIRMWARE_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Held longer than this, KEY counts as a long press.
const LONG_PRESS: Duration = Duration::from_millis(700);

/// KEY presses, from the button task to the USB task.
static KEYS: Channel<CriticalSectionRawMutex, Press, 4> = Channel::new();

#[allow(clippy::large_stack_frames, reason = "main sets everything up once")]
#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    esp_println::logger::init_logger_from_env();
    let peripherals = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));

    // Speaker amp off: the display makes no sounds (SOVEREIGN_GATE.md 3.7).
    let _amp = Output::new(peripherals.GPIO46, Level::Low, OutputConfig::default());
    // GPIO 10 (microphone data) and the ES7210 are never set up: the microphones stay off.

    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 73744);
    esp_alloc::psram_allocator!(peripherals.PSRAM, esp_hal::psram);

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0, peripherals.FROM_CPU_INTR0);

    // Display: SPI3 like the demo, mode 0, 10 MHz; SCK 11, MOSI 12, CS 40, DC 5, RST 41.
    let spi = Spi::new(peripherals.SPI3, SpiConfig::default().with_frequency(Rate::from_mhz(10)).with_mode(Mode::_0))
        .expect("SPI config")
        .with_sck(peripherals.GPIO11)
        .with_mosi(peripherals.GPIO12)
        .with_cs(peripherals.GPIO40);
    let dc = Output::new(peripherals.GPIO5, Level::High, OutputConfig::default());
    let rst = Output::new(peripherals.GPIO41, Level::High, OutputConfig::default());
    let mut display = Display::new(spi, dc, rst);
    display.init();

    let mut screen = hello_screen();
    display.show(&screen);
    info!("display ready");

    let key = Input::new(peripherals.GPIO18, InputConfig::default().with_pull(Pull::Up));
    spawner.spawn(key_task(key).expect("key task"));

    let usb = UsbSerialJtag::new(peripherals.USB_DEVICE).into_async();
    let (mut rx, mut tx) = usb.split();

    let mut reader = Reader::new();
    let mut sender = Sender::default();
    let mut buf = [0u8; 512];

    // Say hello unasked, so an app that is already listening sees the board at once.
    send(&mut tx, &mut sender, &FromBoard::Hello(info_now())).await;

    loop {
        match select(rx.read(&mut buf), KEYS.receive()).await {
            Either::First(Ok(n)) => {
                let mut packets = Vec::new();
                reader.push::<ToBoard>(&buf[..n], |p| packets.push(p));
                for p in packets {
                    let Ok(Packet { seq, message }) = p else { continue };
                    if let Some(answer) = handle(seq, message, &mut screen, &mut display) {
                        send(&mut tx, &mut sender, &answer).await;
                    }
                }
            }
            Either::First(Err(_)) => Timer::after(Duration::from_millis(10)).await,
            Either::Second(press) => send(&mut tx, &mut sender, &FromBoard::Key(press)).await,
        }
    }
}

/// What to answer a message with (None: no answer).
fn handle(seq: u16, message: ToBoard, screen: &mut Vec<u8>, display: &mut Display<'_>) -> Option<FromBoard> {
    let ack = FromBoard::Ack { seq };
    let refuse = |reason: &str| FromBoard::Refused { seq, reason: String::from(reason) };
    Some(match message {
        ToBoard::Hello { .. } => FromBoard::Hello(info_now()),
        ToBoard::Ping => ack,
        ToBoard::Frame(bits) if bits.len() == FRAME_BYTES => {
            *screen = bits;
            display.show(screen);
            ack
        }
        ToBoard::Rows { top, bits } if bits.len() % ROW_BYTES == 0 && top as usize * ROW_BYTES + bits.len() <= FRAME_BYTES => {
            let at = top as usize * ROW_BYTES;
            screen[at..at + bits.len()].copy_from_slice(&bits);
            display.show(screen);
            ack
        }
        ToBoard::Frame(_) | ToBoard::Rows { .. } => refuse("wrong size"),
        ToBoard::Screenshot => FromBoard::Screenshot(screen.clone()),
        // Not built yet: time, settings, Wi-Fi, pairing, progress, reset.
        _ => refuse("not supported yet"),
    })
}

async fn send<W: Write>(tx: &mut W, sender: &mut Sender, message: &FromBoard) {
    let (_, bytes) = sender.encode(message);
    let _ = tx.write_all(&bytes).await;
    let _ = tx.flush().await;
}

fn info_now() -> BoardInfo {
    BoardInfo {
        board_id: board_id(),
        firmware_version: String::from(FIRMWARE_VERSION),
        protocol: desk_link::PROTOCOL,
        online: false,
        paired: false,
        battery_percent: None,
    }
}

/// The chip's factory MAC address: unique per board and never changes.
fn board_id() -> u64 {
    let mac = esp_hal::efuse::base_mac_address();
    mac.as_bytes().iter().fold(0u64, |id, b| id << 8 | *b as u64)
}

fn hello_screen() -> Vec<u8> {
    use desk_render::date::{Date, DateTime};
    use desk_render::screens::{Common, Status, StatusData, status};
    let data = StatusData {
        common: Common {
            lang: desk_render::text::Lang::De,
            now: DateTime { date: Date::new(2026, 1, 1), hour: 0, minute: 0 },
            battery: None,
            offline: false,
        },
        status: Status::Hello,
        character: None,
    };
    status(&data).packed().to_vec()
}

/// KEY (GPIO 18, low while pressed): short or long press.
#[embassy_executor::task]
async fn key_task(mut key: Input<'static>) {
    loop {
        key.wait_for_falling_edge().await;
        let down = Instant::now();
        Timer::after(Duration::from_millis(20)).await; // bounce
        if key.is_high() {
            continue;
        }
        key.wait_for_rising_edge().await;
        let press = if down.elapsed() >= LONG_PRESS { Press::Long } else { Press::Short };
        let _ = KEYS.try_send(press);
    }
}
