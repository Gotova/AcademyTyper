//! AcademyTyper Sovereign Gate firmware.
//!
//! What it does so far:
//! - drives the speaker amp off (GPIO 46 low) and never touches the microphones (GPIO 10, ES7210);
//! - starts the display and shows the "hello" status screen drawn by `desk_render`;
//! - talks the `desk_link` protocol over the board's own USB serial port: shows Frame / Rows, sends
//!   Screenshots, keeps settings, time zone, Wi-Fi networks, pairing and every profile's progress
//!   on its flash (`firmware::keep`), sets the clock chip, forgets everything on Reset;
//! - reports the KEY and BOOT buttons (short / long press) and the room climate every 30 s.
//!
//! - joins the stored Wi-Fi networks (`firmware::wifi`) and sets the clock chip from a time server.
//!
//! Still to come (SOVEREIGN_GATE.md 8): the app over Wi-Fi, idle screens, updates into the second
//! program slot.

#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

extern crate alloc;

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use embassy_executor::Spawner;
use embassy_futures::select::{Either, Either4, select, select4};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_time::{Duration, Instant, Timer};
use embedded_io_async::Write;
use esp_backtrace as _;
use esp_hal::Blocking;
use esp_hal::clock::CpuClock;
use esp_hal::gpio::{Input, InputConfig, Level, Output, OutputConfig, Pull};
use esp_hal::i2c::master::{Config as I2cConfig, I2c};
use esp_hal::spi::Mode;
use esp_hal::spi::master::{Config as SpiConfig, Spi};
use esp_hal::time::Rate;
use esp_hal::timer::timg::{MwdtStage, TimerGroup};
use esp_hal::usb::usb_serial_jtag::UsbSerialJtag;
use core::sync::atomic::{AtomicBool, Ordering};
use log::{info, warn};

use desk_link::{BoardInfo, FRAME_BYTES, FromBoard, Packet, Press, ROW_BYTES, Reader, Sender, ToBoard};
use firmware::display::Display;
use firmware::keep::Keep;
use firmware::{battery, calendar, clock, flash, idle, link, logger, net, ota, weather, wifi};
use desk_render::{Appointment, Screen};

esp_bootloader_esp_idf::esp_app_desc!();

const FIRMWARE_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Held longer than this, KEY or BOOT counts as a long press.
const LONG_PRESS: Duration = Duration::from_millis(700);
/// How often the room climate goes to the app.
const CLIMATE_EVERY: Duration = Duration::from_secs(30);
/// The app counts as gone when it sent nothing for this long (apps that ping every few seconds), or
/// for [`APP_GONE_SLOW`] (older apps, which only send when something changes, at least every minute).
const APP_GONE: Duration = Duration::from_secs(30);
const APP_GONE_SLOW: Duration = Duration::from_secs(3 * 60);
/// Progress answers are cut into pieces of at most this size (like the app's).
const PROGRESS_PIECE: usize = 12 * 1024;

/// KEY and BOOT presses (true: BOOT), from the button tasks to the USB task.
static KEYS: Channel<CriticalSectionRawMutex, (bool, Press), 4> = Channel::new();

/// Everything the messages from the app act on.
struct Board<'d> {
    display: Display<'d>,
    screen: Vec<u8>,
    i2c: I2c<'d, Blocking>,
    keep: Keep<'d>,
    /// The time: Unix seconds at a moment (from the clock chip, the app or a time server).
    time: Option<(i64, Instant)>,
    climate: Option<(i16, u16)>,
    /// The battery voltage meter and the level last told (None: no battery).
    meter: Option<battery::Battery>,
    battery: Option<u8>,
    charging: bool,
    trend: battery::Trend,
    /// When the app last sent anything, and whether it pings (then it counts as gone sooner).
    app_seen: Option<Instant>,
    /// When an app last sent anything over USB (USB has the screen over a Wi-Fi app).
    usb_seen: Option<Instant>,
    /// When each Wi-Fi link's app last sent anything.
    wifi_seen: [Option<Instant>; link::LINKS],
    /// The Wi-Fi link whose app has the screen while none is on USB: the one typed at last
    /// (`ToBoard::Typing`), else the first that sent a picture. The others are told yes but not shown.
    screen_link: Option<u8>,
    app_pings: bool,
    /// The board's own screen: clock or calendar (KEY switches while no app is there; it goes back
    /// to the one in the settings when an app leaves).
    own: Screen,
    /// An app was there at the last tick.
    app_was_here: bool,
    /// The appointments, worked out once a minute (the minute they are for).
    appointments: Option<(i64, Vec<Appointment>)>,
    /// A program update being received, and when its last part came.
    update: Option<(ota::Update, Instant)>,
    /// This firmware is new and on trial until it has run for a while (ota.rs).
    trial: bool,
    /// Restart at this moment (after an update, once the answer is out).
    restart_at: Option<Instant>,
}

#[allow(clippy::large_stack_frames, reason = "main sets everything up once")]
#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    logger::init();
    let peripherals = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));

    // Speaker amp off: the display makes no sounds (SOVEREIGN_GATE.md 3.7).
    let _amp = Output::new(peripherals.GPIO46, Level::Low, OutputConfig::default());
    // GPIO 10 (microphone data) and the ES7210 are never set up: the microphones stay off.

    // PSRAM first: allocations go to the first region with room, and the Wi-Fi driver asks for
    // internal RAM explicitly. With internal RAM first, TLS and link buffers filled it and the
    // driver ran out of room for received packets (the board went deaf, then dropped off Wi-Fi).
    esp_alloc::psram_allocator!(peripherals.PSRAM, esp_hal::psram);
    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: esp_bootloader_esp_idf::RECLAIMED_MEMORY_SIZE);
    esp_alloc::heap_allocator!(size: 48 * 1024);

    // A watchdog restarts the board if the main loop stops for 20 s (it is fed every second): a
    // hang then counts like a crash, and a new firmware on trial goes back to the old one (ota.rs).
    let mut watchdog = TimerGroup::new(peripherals.TIMG1).wdt;
    watchdog.set_timeout(MwdtStage::Stage0, esp_hal::time::Duration::from_secs(20));
    watchdog.enable();

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0);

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
    let screen = hello_screen();
    display.show(&screen);
    info!("display ready");

    // Clock chip and climate sensor: I2C, SDA 13, SCL 14.
    let mut i2c = I2c::new(peripherals.I2C0, I2cConfig::default())
        .expect("I2C config")
        .with_sda(peripherals.GPIO13)
        .with_scl(peripherals.GPIO14);
    let time = match clock::read(&mut i2c) {
        Ok(Some(unix)) => {
            info!("clock chip: {unix} s (UTC)");
            Some((unix, Instant::now()))
        }
        Ok(None) => {
            info!("clock chip: not set");
            None
        }
        Err(e) => {
            warn!("clock chip: {e:?}");
            None
        }
    };

    let keep = Keep::open(flash::Storage::open(peripherals.FLASH), new_board_id());
    info!("board {:016x}, {} network(s)", keep.config.board_id, keep.config.networks.len());
    // Wi-Fi: joins the stored networks on its own; the time server sets the clock chip.
    let controller = esp_radio::wifi::WifiController::new(peripherals.WIFI, Default::default()).expect("Wi-Fi");
    let mut dhcp = embassy_net::DhcpConfig::default();
    dhcp.hostname = "sovereign-gate".try_into().ok();
    // Sockets at once: DHCP, DNS, the time request, the search answer, the app link and a download.
    static NET: static_cell::StaticCell<embassy_net::StackResources<12>> = static_cell::StaticCell::new();
    let rng = esp_hal::rng::Rng::new();
    let seed = (rng.random() as u64) << 32 | rng.random() as u64;
    let (stack, runner) = embassy_net::new(
        esp_radio::wifi::Interface::station(),
        embassy_net::Config::dhcpv4(dhcp),
        NET.init(embassy_net::StackResources::new()),
        seed,
    );
    spawner.spawn(wifi::net_task(runner).expect("net task"));
    spawner.spawn(wifi::join_task(controller, stack, keep.config.networks.clone()).expect("Wi-Fi task"));
    spawner.spawn(wifi::time_task(stack).expect("time task"));
    let place = keep.config.settings.as_ref().and_then(|s| s.place.clone());
    spawner.spawn(weather::task(stack, place).expect("weather task"));
    let links = keep.config.settings.as_ref().map_or(Vec::new(), |s| s.calendars.clone());
    spawner.spawn(calendar::task(stack, links).expect("calendar task"));
    spawner.spawn(link::discovery_task(stack).expect("search task"));
    for id in 0..link::LINKS as u8 {
        spawner.spawn(link::link_task(stack, id).expect("app link task"));
    }

    let meter = battery::Battery::new(peripherals.ADC1, peripherals.GPIO4);
    let mut board = Board { display, screen, i2c, keep, time, climate: None, meter, battery: None, charging: false, trend: battery::Trend::default(), app_seen: None, usb_seen: None, wifi_seen: [None; link::LINKS], screen_link: None, app_pings: false, own: Screen::Clock, app_was_here: false, appointments: None, update: None, trial: false, restart_at: None };
    board.trial = board.keep.flash().is_some_and(ota::on_start);
    board.own = board.idle();

    let key = Input::new(peripherals.GPIO18, InputConfig::default().with_pull(Pull::Up));
    spawner.spawn(key_task(key, false).expect("key task"));
    // BOOT (GPIO 0) only matters at reset; afterwards it is a free button: the app opens the
    // spellbook (short) or starts a ritual (long). Without an app it does nothing.
    let boot = Input::new(peripherals.GPIO0, InputConfig::default().with_pull(Pull::Up));
    spawner.spawn(key_task(boot, true).expect("boot task"));

    // D+ is GPIO 20, D- is GPIO 19.
    let usb = UsbSerialJtag::new(peripherals.USB_DEVICE, peripherals.GPIO20, peripherals.GPIO19, Default::default())
        .expect("USB serial")
        .into_async();
    let (mut rx, mut tx) = usb.split();

    let mut reader = Reader::new();
    let mut sender = Sender::default();
    let mut buf = [0u8; 512];

    // From here on log lines go out as packets, never between a packet's bytes.
    logger::switch_to_packets();
    board.share_pairing();
    USB_HOST.store(battery::usb_host(), Ordering::Relaxed);
    // A 0x00 ends whatever text came before (the start-up log), so the first packet reads clean.
    // Only with a PC there: on a charger nobody reads it and the write would wait for good.
    if USB_HOST.load(Ordering::Relaxed) {
        let _ = embassy_time::with_timeout(Duration::from_millis(500), tx.write_all(&[0])).await;
    }
    // Say hello unasked, so an app that is already listening sees the board at once.
    send(&mut tx, &mut sender, &FromBoard::Hello(board.info())).await;
    let mut climate_at: Option<Instant> = None;
    let mut online = false;

    // The second tick runs at fixed times and comes first: frames streaming in while someone types
    // must not hold it back (it feeds the watchdog, which otherwise restarted the board every 20 s).
    let mut next_tick = Instant::now() + Duration::from_secs(1);
    loop {
        match select4(Timer::at(next_tick), rx.read_async(&mut buf), KEYS.receive(), select(logger::LINES.receive(), link::IN.receive())).await {
            Either4::Second(Ok(n)) => {
                let mut packets = Vec::new();
                reader.push::<ToBoard>(&buf[..n], |p| packets.push(p));
                for p in packets {
                    let Ok(Packet { seq, message }) = p else { continue };
                    // A screenshot request only looks; it does not mean an app drives the screen.
                    if !matches!(message, ToBoard::Screenshot) {
                        board.app_seen = Some(Instant::now());
                        board.usb_seen = board.app_seen;
                        board.app_pings |= matches!(message, ToBoard::Ping);
                    }
                    for answer in board.handle(seq, message, None) {
                        send(&mut tx, &mut sender, &answer).await;
                    }
                }
            }
            Either4::Second(Err(_)) => Timer::after(Duration::from_millis(10)).await,
            Either4::Third((true, press)) => {
                // Only to the app on the screen: BOOT opens the spellbook on that PC, not on all.
                board.to_screen_app(&FromBoard::Boot(press));
                send(&mut tx, &mut sender, &FromBoard::Boot(press)).await
            }
            Either4::Third((false, press)) => {
                // Without an app the board switches its own screens; the app gets the press anyway.
                if press == Press::Short && !board.app_here() {
                    board.own = if board.own == Screen::Clock { Screen::Calendar } else { Screen::Clock };
                    board.show_own_screen();
                }
                board.to_screen_app(&FromBoard::Key(press));
                send(&mut tx, &mut sender, &FromBoard::Key(press)).await
            }
            Either4::Fourth(Either::First(line)) => {
                to_wifi(&FromBoard::Log(line.clone()));
                send(&mut tx, &mut sender, &FromBoard::Log(line)).await
            }
            Either4::Fourth(Either::Second((id, Packet { seq, message }))) => {
                if !matches!(message, ToBoard::Screenshot) {
                    board.app_seen = Some(Instant::now());
                    board.wifi_seen[id as usize] = board.app_seen;
                    board.app_pings |= matches!(message, ToBoard::Ping);
                }
                // Never wait on a stuck Wi-Fi link here: the screen and USB would stop with it.
                for answer in board.handle(seq, message, Some(id)) {
                    let _ = link::OUT[id as usize].try_send(answer);
                }
            }
            Either4::First(()) => {
                next_tick = Instant::now() + Duration::from_secs(1);
                watchdog.feed();
                USB_HOST.store(battery::usb_host(), Ordering::Relaxed);
                board.keep.tick();
                if let Some((unix, at)) = board.time {
                    net::UNIX.store((unix + at.elapsed().as_secs() as i64).clamp(0, u32::MAX as i64) as u32, Ordering::Relaxed);
                }
                if let Ok(unix) = wifi::TIMES.try_receive() {
                    board.set_time(unix);
                }
                if board.restart_at.is_some_and(|at| Instant::now() >= at) {
                    esp_hal::system::software_reset();
                }
                if board.trial && Instant::now().as_millis() >= ota::CONFIRM_AFTER.as_millis() {
                    board.trial = false;
                    if let Some(f) = board.keep.flash() {
                        ota::confirm(f);
                    }
                }
                // An update the app stopped sending is dropped (the old firmware stays).
                if board.update.as_ref().is_some_and(|(_, at)| at.elapsed() >= Duration::from_secs(30)) {
                    warn!("update abandoned");
                    board.update = None;
                }
                let app_here = board.app_here();
                if board.app_was_here && !app_here {
                    board.own = board.idle();
                }
                board.app_was_here = app_here;
                if !app_here && board.update.is_none() {
                    board.show_own_screen();
                }
                // Joined or left a network: the app shows it (a Hello says so).
                if wifi::ONLINE.load(Ordering::Relaxed) != online {
                    online = !online;
                    to_wifi(&FromBoard::Hello(board.info()));
                    send(&mut tx, &mut sender, &FromBoard::Hello(board.info())).await;
                }
                if climate_at.is_none_or(|t| t.elapsed() >= CLIMATE_EVERY) {
                    climate_at = Some(Instant::now());
                    if let Some(mv) = board.meter.as_mut().and_then(battery::Battery::millivolts) {
                        board.trend.push(mv);
                        let (level, charging) = (Some(battery::level(mv)), battery::charging(&board.trend));
                        info!("battery: {mv} mV -> {level:?}, charging {charging}");
                        if (level, charging) != (board.battery, board.charging) {
                            (board.battery, board.charging) = (level, charging);
                            let message = FromBoard::Battery { percent: level, charging };
                            to_wifi(&message);
                            send(&mut tx, &mut sender, &message).await;
                        }
                    }
                    match clock::climate(&mut board.i2c) {
                        Ok((centi_celsius, permille_humidity)) => {
                            board.climate = Some((centi_celsius, permille_humidity));
                            to_wifi(&FromBoard::Climate { centi_celsius, permille_humidity });
                            send(&mut tx, &mut sender, &FromBoard::Climate { centi_celsius, permille_humidity }).await
                        }
                        Err(e) => warn!("climate sensor: {e:?}"),
                    }
                }
            }
        }
    }
}

impl Board<'_> {
    /// What to answer a message with (often just Ack).
    #[allow(clippy::large_stack_frames, reason = "called from main, whose stack is the program stack (over 300 KB)")]
    /// `link`: the Wi-Fi link it came over (secrets and passwords only travel over USB).
    fn handle(&mut self, seq: u16, message: ToBoard, link: Option<u8>) -> Vec<FromBoard> {
        let ack = FromBoard::Ack { seq };
        let refuse = |reason: &str| FromBoard::Refused { seq, reason: String::from(reason) };
        let wifi = link.is_some();
        let answer = match message {
            ToBoard::Wifi { .. } | ToBoard::Pair { .. } | ToBoard::GetSecret if wifi => refuse("USB only"),
            // Someone types at that PC: its picture comes next (USB still goes first).
            ToBoard::Typing => {
                if link.is_some() {
                    self.screen_link = link;
                }
                ack
            }
            // An app on USB has the screen, else one Wi-Fi app; the others are told yes but not shown.
            ToBoard::Frame(_) | ToBoard::Rows { .. } if link.is_some_and(|id| !self.wifi_has_screen(id)) => ack,
            ToBoard::Hello { .. } => FromBoard::Hello(self.info()),
            ToBoard::Ping => ack,
            ToBoard::Frame(bits) if bits.len() == FRAME_BYTES => {
                self.screen = bits;
                self.display.show(&self.screen);
                ack
            }
            ToBoard::Rows { top, bits } if bits.len() % ROW_BYTES == 0 && top as usize * ROW_BYTES + bits.len() <= FRAME_BYTES => {
                let at = top as usize * ROW_BYTES;
                self.screen[at..at + bits.len()].copy_from_slice(&bits);
                self.display.show(&self.screen);
                ack
            }
            ToBoard::Frame(_) | ToBoard::Rows { .. } => refuse("wrong size"),
            ToBoard::Screenshot => FromBoard::Screenshot(self.screen.clone()),
            ToBoard::Time { unix_ms, zone } => {
                self.set_time((unix_ms / 1000) as i64);
                self.keep.change(|c| c.zone = Some(zone));
                ack
            }
            ToBoard::Settings(settings) => {
                if self.keep.config.settings.as_ref().map(|s| &s.place) != Some(&settings.place) {
                    weather::PLACE.signal(settings.place.clone());
                }
                if self.keep.config.settings.as_ref().map(|s| &s.calendars) != Some(&settings.calendars) {
                    calendar::LINKS.signal(settings.calendars.clone());
                    self.appointments = None;
                }
                self.keep.change(|c| c.settings = Some(settings));
                ack
            }
            ToBoard::Wifi { ssid, password } => {
                info!("network {ssid} saved");
                let saved = self.keep.change_now(|c| c.add_network(ssid, password));
                wifi::NETWORKS.signal(self.keep.config.networks.clone());
                if saved { ack } else { refuse("storage") }
            }
            ToBoard::Pair { secret } => {
                let saved = self.keep.change_now(|c| c.secret = Some(secret));
                self.share_pairing();
                if saved { ack } else { refuse("storage") }
            }
            ToBoard::IdleScreen(idle) => {
                self.keep.change(|c| c.idle = idle);
                self.own = self.idle();
                ack
            }
            ToBoard::UpdateBegin { size, sha256 } => match self.keep.flash().map(|f| ota::Update::begin(f, size, sha256)) {
                Some(Ok(update)) => {
                    self.update = Some((update, Instant::now()));
                    self.show_update(0.0);
                    ack
                }
                Some(Err(e)) => refuse(e),
                None => refuse("no flash"),
            },
            ToBoard::UpdateChunk { offset, bytes } => {
                let (Some((update, at)), Some(flash)) = (self.update.as_mut(), self.keep.flash()) else {
                    return vec![refuse("no update running")];
                };
                let before = (update.progress() * 50.0) as u32;
                match update.part(flash, offset, &bytes) {
                    Ok(()) => {
                        *at = Instant::now();
                        // The screen every 2 %, not for every part.
                        let progress = update.progress();
                        if (progress * 50.0) as u32 != before {
                            self.show_update(progress);
                        }
                        ack
                    }
                    Err(e) => {
                        self.update = None;
                        refuse(e)
                    }
                }
            }
            ToBoard::UpdateFinish => match (self.update.take(), self.keep.flash()) {
                (Some((update, _)), Some(flash)) => match update.finish(flash) {
                    Ok(()) => {
                        self.show_update(1.0);
                        // Restart once the answer is out.
                        self.restart_at = Some(Instant::now() + Duration::from_millis(800));
                        ack
                    }
                    Err(e) => refuse(e),
                },
                _ => refuse("no update running"),
            },
            ToBoard::GetSecret => match self.keep.config.secret {
                Some(secret) => FromBoard::Secret(secret),
                None => refuse("not paired"),
            },
            ToBoard::Progress { profile, progress } => {
                if self.keep.merge(&profile, &progress) { ack } else { refuse("no room for another profile") }
            }
            ToBoard::GetProgress { profile } => return self.progress_answer(profile),
            ToBoard::GetProfiles => FromBoard::Profiles(self.keep.profiles()),
            ToBoard::DeleteProfile(name) => {
                if self.keep.forget(&name) { ack } else { refuse("storage") }
            }
            ToBoard::Reset => {
                info!("reset: forgetting everything");
                let done = self.keep.reset(new_board_id());
                self.share_pairing();
                wifi::NETWORKS.signal(Vec::new());
                if done { ack } else { refuse("storage") }
            }
        };
        vec![answer]
    }

    /// The update screen with its bar.
    fn show_update(&mut self, progress: f32) {
        use desk_render::screens::{Common, Status, StatusData};
        let lang = match self.keep.config.settings.as_ref().map(|s| s.language.as_str()) {
            Some("en") => desk_render::Lang::En,
            _ => desk_render::Lang::De,
        };
        let zone = self.keep.config.zone.as_ref().map_or(desk_render::Zone::UTC, idle::zone);
        let now = zone.local(self.time.map_or(0, |(unix, at)| unix + at.elapsed().as_secs() as i64));
        let common = Common { lang, now, battery: self.battery, charging: None, offline: false };
        let frame = desk_render::status(&StatusData { common, status: Status::Update { progress }, character: None });
        self.screen = frame.packed().to_vec();
        self.display.show(&self.screen);
    }

    /// The screen from the settings for when nobody types.
    fn idle(&self) -> Screen {
        match self.keep.config.idle {
            desk_link::Idle::Calendar => Screen::Calendar,
            desk_link::Idle::Clock => Screen::Clock,
        }
    }

    /// Tells the Wi-Fi link the secret and board id (after a start, pairing or reset).
    fn share_pairing(&self) {
        let pairing = self.keep.config.secret.map(|s| (s, self.keep.config.board_id));
        link::PAIRING.lock(|p| *p.borrow_mut() = pairing);
    }

    /// Sets the clock chip and the board's own time.
    fn set_time(&mut self, unix: i64) {
        self.time = Some((unix, Instant::now()));
        if let Err(e) = clock::set(&mut self.i2c, unix) {
            warn!("setting the clock chip: {e:?}");
        }
    }

    /// Whether an app drives the screen now.
    /// An app on USB drives the screen.
    fn usb_here(&self) -> bool {
        self.usb_seen.is_some_and(|t| t.elapsed() < APP_GONE_SLOW)
    }

    /// Whether Wi-Fi link `id`'s pictures are shown: no app on USB, and it is the screen's link
    /// (which it becomes when the screen's link is gone or none was chosen yet).
    fn wifi_has_screen(&mut self, id: u8) -> bool {
        if self.usb_here() {
            return false;
        }
        let alive = |b: &Self, l: u8| {
            link::LINKED[l as usize].load(Ordering::Relaxed) && b.wifi_seen[l as usize].is_some_and(|t| t.elapsed() < APP_GONE)
        };
        if !self.screen_link.is_some_and(|l| alive(self, l)) {
            self.screen_link = Some(id);
        }
        self.screen_link == Some(id)
    }

    /// Sends a button press to the Wi-Fi app on the screen (the app on USB gets every press anyway).
    fn to_screen_app(&self, message: &FromBoard) {
        if self.usb_here() {
            return;
        }
        if let Some(id) = self.screen_link.filter(|l| link::LINKED[*l as usize].load(Ordering::Relaxed)) {
            let _ = link::OUT[id as usize].try_send(message.clone());
        }
    }

    fn app_here(&self) -> bool {
        let gone = if self.app_pings { APP_GONE } else { APP_GONE_SLOW };
        self.app_seen.is_some_and(|t| t.elapsed() < gone)
    }

    /// Draws the board's own screen (once a second; only changes reach the display).
    fn show_own_screen(&mut self) {
        let now = self.time.map(|(unix, at)| unix + at.elapsed().as_secs() as i64);
        let zone = self.keep.config.zone.as_ref().map_or(desk_render::Zone::UTC, idle::zone);
        let offline = !self.keep.config.networks.is_empty() && !wifi::ONLINE.load(Ordering::Relaxed);
        let settings = self.keep.config.settings.clone();
        let progress = settings.as_ref().filter(|s| !s.nickname.is_empty()).map(|s| self.keep.progress(&s.nickname).clone());
        let inputs = idle::Inputs {
            now,
            ms: Instant::now().as_millis(),
            zone,
            settings: settings.as_ref(),
            progress: progress.as_ref(),
            climate: self.climate,
            offline,
            weather: weather::current(),
            network: self.keep.config.networks.first().map(|n| n.ssid.clone()),
            battery: self.battery,
            charging: self.charging,
            screen: self.own,
            appointments: Vec::new(),
        };
        let mut inputs = inputs;
        if self.own == Screen::Calendar
            && let Some(now) = now
        {
            let minute = now / 60;
            if self.appointments.as_ref().is_none_or(|(m, _)| *m != minute) {
                self.appointments = Some((minute, calendar::appointments(&zone, now)));
            }
            inputs.appointments = self.appointments.as_ref().map_or(Vec::new(), |(_, a)| a.clone());
        }
        let frame = idle::screen(&inputs);
        if frame != self.screen {
            self.screen = frame;
            self.display.show(&self.screen);
        }
    }

    /// The board's copy of a profile, in pieces that each fit a packet.
    #[inline(never)]
    fn progress_answer(&mut self, profile: String) -> Vec<FromBoard> {
        let size = |p: &progress::Progress| {
            desk_link::encode(0, &FromBoard::Progress { profile: profile.clone(), progress: Box::new(p.clone()) }).len()
        };
        let mine = self.keep.progress(&profile).clone();
        mine.into_pieces(|p| size(p) <= PROGRESS_PIECE)
            .into_iter()
            .map(|p| FromBoard::Progress { profile: profile.clone(), progress: Box::new(p) })
            .collect()
    }

    fn info(&self) -> BoardInfo {
        BoardInfo {
            board_id: self.keep.config.board_id,
            firmware_version: String::from(FIRMWARE_VERSION),
            protocol: desk_link::PROTOCOL,
            online: wifi::ONLINE.load(Ordering::Relaxed),
            paired: self.keep.config.secret.is_some(),
            battery_percent: self.battery,
        }
    }
}

/// Sends to every app linked over Wi-Fi (dropped where a queue is full).
fn to_wifi(message: &FromBoard) {
    for (linked, out) in link::LINKED.iter().zip(&link::OUT) {
        if linked.load(Ordering::Relaxed) {
            let _ = out.try_send(message.clone());
        }
    }
}

/// A PC is on the USB port (checked every second). On a charger nobody reads what the board
/// writes: the USB buffer fills and a write would wait for good, freezing the board.
static USB_HOST: AtomicBool = AtomicBool::new(false);

/// Sends over USB, only while a PC is there and never waiting long.
async fn send<W: Write>(tx: &mut W, sender: &mut Sender, message: &FromBoard) {
    if !USB_HOST.load(Ordering::Relaxed) {
        return;
    }
    let (_, bytes) = sender.encode(message);
    let write = async {
        let _ = tx.write_all(&bytes).await;
        let _ = tx.flush().await;
    };
    if embassy_time::with_timeout(Duration::from_millis(500), write).await.is_err() {
        // The PC stopped reading: wait for the next check before writing again.
        USB_HOST.store(false, Ordering::Relaxed);
    }
}

/// A new board id: random, mixed with the chip's MAC address and the time since start, so two
/// boards never share one (the chip's random numbers are weak while the radio is off).
fn new_board_id() -> u64 {
    let rng = esp_hal::rng::Rng::new();
    let random = (rng.random() as u64) << 32 | rng.random() as u64;
    let mac = esp_hal::efuse::base_mac_address().as_bytes().iter().fold(0u64, |id, b| id << 8 | *b as u64);
    random ^ mac.rotate_left(17) ^ Instant::now().as_ticks()
}

fn hello_screen() -> Vec<u8> {
    use desk_render::date::{Date, DateTime};
    use desk_render::screens::{Common, Status, StatusData, status};
    let data = StatusData {
        common: Common {
            lang: desk_render::text::Lang::De,
            now: DateTime { date: Date::new(2026, 1, 1), hour: 0, minute: 0 },
            battery: None,
            charging: None,
            offline: false,
        },
        status: Status::Hello,
        character: None,
    };
    status(&data).packed().to_vec()
}

/// KEY (GPIO 18) or BOOT (GPIO 0, `boot`), low while pressed: short or long press.
#[embassy_executor::task(pool_size = 2)]
async fn key_task(mut key: Input<'static>, boot: bool) {
    loop {
        key.wait_for_falling_edge().await;
        let down = Instant::now();
        Timer::after(Duration::from_millis(20)).await; // bounce
        if key.is_high() {
            continue;
        }
        key.wait_for_rising_edge().await;
        let press = if down.elapsed() >= LONG_PRESS { Press::Long } else { Press::Short };
        let _ = KEYS.try_send((boot, press));
    }
}

/// After a panic (esp-backtrace has printed it): restart, so a crash counts as a failed start of a
/// new firmware on trial (ota.rs) instead of leaving the board standing.
#[unsafe(no_mangle)]
fn custom_halt() -> ! {
    esp_hal::delay::Delay::new().delay_millis(500);
    esp_hal::system::software_reset()
}
