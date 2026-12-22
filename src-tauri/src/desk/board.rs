//! The Sovereign Gate plugged in over USB: one background thread looks for it, greets it and
//! keeps it up to date (see link.rs for what goes over the cable), and the settings window's
//! commands for it.

use std::io::{Read, Write};
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::time::{Duration, Instant};

use desk_link::{BoardInfo, BoardSettings, Press, ProfileInfo, ToBoard};
use desk_render::rules::Pick;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use super::link::{Event, HELLO_WAIT, Link};
use super::serial::{self, Port};
use super::wifi_link;
use super::{SharedCache, View};
use crate::state::{Core, Shared};

/// How often the screen is drawn and what changed is sent (the writing student moves about
/// seven times a second; the board animates nothing on its own while the PC draws).
const FRAME_EVERY: Duration = Duration::from_millis(150);
/// While the shockwave runs: as often as the board takes them (it answers each one first).
/// Once the firmware plays the shockwave itself, the PC only says that the ritual is complete.
const WAVE_FRAME_EVERY: Duration = Duration::from_millis(40);
const SETTINGS_EVERY: Duration = Duration::from_secs(1);
const PROGRESS_EVERY: Duration = Duration::from_secs(5);
/// A ping this often tells the display the app is still there (it draws its own screens once the
/// app has been quiet for a while).
const PING_EVERY: Duration = Duration::from_secs(10);
/// While someone types, the display is told so this often (`ToBoard::Typing`).
const TYPING_EVERY: Duration = Duration::from_secs(2);
/// How often the ports are looked at while no display is connected.
const SCAN_EVERY: Duration = Duration::from_secs(2);
/// What the status calls a display linked over Wi-Fi (instead of its COM port).
const WIFI_PORT: &str = "Wi-Fi";

/// Requests from the settings window, answered by the thread that holds the port.
enum Command {
    /// Send the stored network (and its password, read now) to the display.
    Wifi(SyncSender<Result<(), String>>),
    /// Make the display forget Wi-Fi, calendars and profiles.
    Reset(SyncSender<Result<(), String>>),
    /// Make the display forget one profile and its progress.
    DeleteProfile(String, SyncSender<Result<(), String>>),
}

impl Command {
    fn reply(self, answer: Result<(), String>) {
        let (Command::Wifi(tx) | Command::Reset(tx) | Command::DeleteProfile(_, tx)) = self;
        let _ = tx.send(answer);
    }
}

struct Commands(Mutex<mpsc::Sender<Command>>);

/// The display that is connected now, for the settings window.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LinkStatus {
    pub port: String,
    pub firmware: String,
    /// The display is on its Wi-Fi network.
    pub online: bool,
    /// The app reaches it over Wi-Fi (not USB).
    pub wifi: bool,
    /// A firmware update running: how far, in percent.
    pub updating: Option<u8>,
    /// The profiles kept on the display, with their words (the setup offers them).
    pub profiles: Vec<ProfileInfo>,
}

/// Starts looking for the display.
pub fn start(app: &AppHandle) {
    let (tx, rx) = mpsc::channel();
    app.manage(Commands(Mutex::new(tx)));
    let app = app.clone();
    std::thread::spawn(move || {
        let version = app.package_info().version.to_string();
        let mut last_error = std::collections::HashMap::new();
        loop {
            for name in usb_ports() {
                match Port::open(&name).and_then(|port| Link::open(port, &version, HELLO_WAIT)) {
                    Ok(link) => {
                        last_error.remove(&name);
                        run(&app, &name, link, &rx, true);
                    }
                    Err(err) => {
                        // Said once per port and problem, not every two seconds.
                        let text = err.to_string();
                        if last_error.get(&name) != Some(&text) {
                            eprintln!("Sovereign Gate on {name}: {text}");
                            last_error.insert(name, text);
                        }
                    }
                }
            }
            // No display on USB: one this PC has paired with may be on the network.
            if !plugged_in() {
                let known = app.state::<Shared>().lock().unwrap().data.board_secrets.clone();
                let ids: Vec<u64> = known.iter().map(|(id, _)| *id).collect();
                if !ids.is_empty() {
                    for (id, address) in wifi_link::find(&ids) {
                        let Some((_, secret)) = known.iter().find(|(k, _)| *k == id) else { continue };
                        match wifi_link::connect(address, secret).and_then(|s| Link::open(s, &version, HELLO_WAIT)) {
                            Ok(link) if link.info.board_id == id => {
                                last_error.remove(WIFI_PORT);
                                run(&app, WIFI_PORT, link, &rx, false);
                                break;
                            }
                            Ok(_) => {}
                            Err(err) => {
                                let text = err.to_string();
                                if last_error.get(WIFI_PORT) != Some(&text) {
                                    eprintln!("Sovereign Gate on Wi-Fi ({address}): {text}");
                                    last_error.insert(WIFI_PORT.to_string(), text);
                                }
                            }
                        }
                    }
                }
            }
            // Nothing connected: requests fail at once until the next look.
            let until = Instant::now() + SCAN_EVERY;
            while let Some(left) = until.checked_duration_since(Instant::now()) {
                match rx.recv_timeout(left) {
                    Ok(command) => command.reply(Err("not-connected".into())),
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        }
    });
}

/// Whether a display is plugged in now (at start: the app then starts in the tray).
pub fn plugged_in() -> bool {
    !usb_ports().is_empty()
}

/// The displays on USB. Debug builds: ACADEMYTYPER_NO_USB_LINK=1 ignores them, so the Wi-Fi link
/// can be tried with a display that only gets its power from the PC.
fn usb_ports() -> Vec<String> {
    if cfg!(debug_assertions) && std::env::var_os("ACADEMYTYPER_NO_USB_LINK").is_some() {
        return Vec::new();
    }
    serial::board_ports()
}

/// Keeps one connected display up to date until it is unplugged or stops answering. `usb`: over
/// the cable (pairing happens then); over Wi-Fi it gives way as soon as the display is plugged in.
fn run<P: Read + Write>(app: &AppHandle, port: &str, mut link: Link<P>, commands: &Receiver<Command>, usb: bool) {
    let cache = app.state::<SharedCache>().inner().clone();
    cache.lock().unwrap().board = Some((port.to_string(), link.info.clone()));
    let _ = app.emit("deskLink", ());
    greet_new_board(app, link.info.board_id);
    let result = (|| -> std::io::Result<()> {
        if usb {
            pair(app, &mut link)?;
        }
        // A display with older firmware gets the app's (once per app start and version, so a
        // failing update doesn't repeat for ever). It restarts afterwards, which ends this link.
        if let Some(image) = super::firmware::for_board(&link.info.firmware_version)
            && first_try(link.info.board_id, &link.info.firmware_version)
        {
            eprintln!("Sovereign Gate: updating its firmware from {}", link.info.firmware_version);
            cache.lock().unwrap().updating = Some(0);
            let _ = app.emit("deskLink", ());
            let mut shown = 0;
            let answer = link.update_firmware(image, |p| {
                let percent = (p * 100.0) as u8;
                if percent >= shown + 5 || percent == 100 {
                    shown = percent;
                    cache.lock().unwrap().updating = Some(percent);
                    let _ = app.emit("deskLink", ());
                }
            });
            cache.lock().unwrap().updating = None;
            match answer? {
                Ok(()) => return Ok(()),
                Err(reason) => eprintln!("Sovereign Gate: firmware update refused: {reason}"),
            }
        }
        // From the second rank on the display opens with the rank's animation.
        super::display_started(app, link.info.board_id);
        let long_ago = Instant::now() - Duration::from_secs(3600);
        let (mut frame_at, mut settings_at, mut progress_at, mut ping_at, mut usb_at) = (long_ago, long_ago, long_ago, long_ago, Instant::now());
        let mut typing_at = long_ago;
        loop {
            if !usb && usb_at.elapsed() >= SCAN_EVERY {
                usb_at = Instant::now();
                if plugged_in() {
                    return Ok(());
                }
            }
            // Once per greeting: the setup offers the display's profiles to a new PC.
            link.ask_profiles(false)?;
            for event in link.poll()? {
                if handle(app, &cache, port, event) {
                    frame_at = long_ago;
                }
            }
            while let Ok(command) = commands.try_recv() {
                match command {
                    Command::Wifi(tx) => {
                        let answer = match wifi_message(app) {
                            Ok(message) => link.request(&message)?,
                            Err(e) => Err(e),
                        };
                        let _ = tx.send(answer);
                    }
                    Command::Reset(tx) => {
                        let answer = link.request(&ToBoard::Reset)?;
                        if answer.is_ok() {
                            cache.lock().unwrap().board_profiles.clear();
                            link.ask_profiles(true)?;
                            // Plugged in again, it counts as new and the setup window opens.
                            let id = link.info.board_id;
                            let _ = crate::change(app, |core| {
                                core.data.known_boards.retain(|b| *b != id);
                                core.data.board_secrets.retain(|(b, _)| *b != id);
                                Ok(())
                            });
                        }
                        let _ = tx.send(answer);
                    }
                    Command::DeleteProfile(name, tx) => {
                        let answer = link.request(&ToBoard::DeleteProfile(name))?;
                        if answer.is_ok() {
                            link.ask_profiles(true)?;
                        }
                        let _ = tx.send(answer);
                    }
                }
            }
            // The shockwave at the end of a ritual needs frames more often.
            let every = if super::animating(&cache) { WAVE_FRAME_EVERY } else { FRAME_EVERY };
            if frame_at.elapsed() >= every {
                frame_at = Instant::now();
                link.show(super::window::frame_bits(app, View::Auto).as_slice())?;
            }
            if settings_at.elapsed() >= SETTINGS_EVERY {
                settings_at = Instant::now();
                let shared = app.state::<Shared>();
                let (settings, idle) = {
                    let core = shared.lock().unwrap();
                    let idle = if core.data.desk.idle() == desk_render::Screen::Calendar { desk_link::Idle::Calendar } else { desk_link::Idle::Clock };
                    (board_settings(&core), idle)
                };
                // A PC without a profile yet (new, in the setup) keeps its blank settings to
                // itself: they would wipe the name, place and calendars the board shows offline.
                if !settings.nickname.is_empty() {
                    link.set_settings(&settings)?;
                    link.set_idle(idle)?;
                }
                if link.time_due() {
                    link.set_time(super::now_ms(), zone(super::zone::current()))?;
                }
            }
            // Someone types here: the display shows this PC rather than another one on Wi-Fi.
            let typed = app.state::<Shared>().lock().unwrap().last_word_at.is_some_and(|t| t.elapsed() < TYPING_EVERY);
            if typed && typing_at.elapsed() >= TYPING_EVERY {
                typing_at = Instant::now();
                link.typing()?;
            }
            if ping_at.elapsed() >= PING_EVERY {
                ping_at = Instant::now();
                link.ping()?;
            }
            if progress_at.elapsed() >= PROGRESS_EVERY {
                progress_at = Instant::now();
                let shared = app.state::<Shared>();
                let (profile, progress) = {
                    let core = shared.lock().unwrap();
                    (core.data.desk.nickname.clone(), core.data.progress.clone())
                };
                // Progress is kept per nickname on the display; without one there is nothing to sync.
                if !profile.is_empty() {
                    link.sync_progress(&profile, &progress)?;
                }
            }
        }
    })();
    if let Err(err) = result {
        eprintln!("Sovereign Gate on {port}: {err}");
    }
    let mut c = cache.lock().unwrap();
    (c.board, c.climate, c.pick, c.charging, c.updating) = (None, None, None, false, None);
    c.board_profiles.clear();
    drop(c);
    let _ = app.emit("deskLink", ());
}

/// Acts on what the display said. Returns whether the screen should be drawn again right away.
fn handle(app: &AppHandle, cache: &SharedCache, port: &str, event: Event) -> bool {
    match event {
        Event::Key(Press::Short) => {
            // Closes a completed ritual's numbers or a new rank's card; otherwise switches clock and calendar.
            if !super::close_ritual_end(cache) {
                let mut c = cache.lock().unwrap();
                if let Some((shown, auto)) = c.shown {
                    c.pick = Some(Pick::after_key(shown, auto));
                }
            }
            return true;
        }
        Event::Key(Press::Long) => {}
        Event::Boot(press) => {
            // During a ritual BOOT does nothing; the display says so for a moment.
            if app.state::<Shared>().lock().unwrap().data.ritual.is_some() {
                super::show_busy_note(cache);
                return true;
            }
            match press {
                Press::Short => crate::modes::open_spellbook(app, None),
                Press::Long => {
                    if let Err(err) = crate::change(app, |c| Ok(c.data.game().start_ritual(crate::game::unix_now())?)) {
                        eprintln!("Sovereign Gate: BOOT could not start a ritual: {err}");
                    }
                }
            }
            return true;
        }
        Event::Charging(charging) => cache.lock().unwrap().charging = charging,
        Event::Climate { centi_celsius, permille_humidity } => {
            cache.lock().unwrap().climate = Some(((centi_celsius as i32 + 5) / 10, (permille_humidity / 10).min(100) as u8));
        }
        Event::Progress { profile, progress } => {
            let mine = app.state::<Shared>().lock().unwrap().data.desk.nickname == profile;
            if mine {
                // Words from other PCs, through the display.
                if let Ok(Some(done)) = crate::change(app, |core| Ok(core.merge(&progress))) {
                    let _ = app.emit("assignmentFinished", done);
                }
            }
        }
        Event::Info(info) => {
            cache.lock().unwrap().board = Some((port.to_string(), info));
            let _ = app.emit("deskLink", ());
        }
        Event::Profiles(list) => {
            cache.lock().unwrap().board_profiles = list;
            let _ = app.emit("deskLink", ());
        }
        Event::Refused(reason) => eprintln!("Sovereign Gate refused: {reason}"),
        Event::Log(line) => eprintln!("Sovereign Gate: {line}"),
    }
    false
}

/// A display this PC hasn't seen before opens the setup window (once).
fn greet_new_board(app: &AppHandle, id: u64) {
    let new = {
        let shared = app.state::<Shared>();
        let mut core = shared.lock().unwrap();
        let new = !core.data.known_boards.contains(&id);
        if new {
            core.data.known_boards.push(id);
            core.dirty = true;
        }
        new
    };
    if new {
        crate::state::persist(&app.state::<Shared>(), true);
        crate::settings::open_setup_window(app);
    }
}

/// The stored network with its password, read now (from Windows when it was taken over).
fn wifi_message(app: &AppHandle) -> Result<ToBoard, String> {
    let wifi = app.state::<Shared>().lock().unwrap().data.wifi.clone().ok_or("no-network")?;
    let password = wifi.password_now().ok_or("no-password")?;
    Ok(ToBoard::Wifi { ssid: wifi.ssid, password })
}

/// What the display needs to draw its idle screens on its own.
pub fn board_settings(core: &Core) -> BoardSettings {
    let (d, s) = (&core.data.desk, &core.data.settings);
    BoardSettings {
        language: d.language.clone(),
        nickname: d.nickname.clone(),
        night_from: d.night_from.clone(),
        night_to: d.night_to.clone(),
        show_goal_markers: d.show_goal_markers,
        daily_goal: s.daily_goal,
        day_rollover_hour: s.day_rollover_hour.min(23) as u8,
        place: d.place.as_ref().map(|p| desk_link::Place { name: p.name.clone(), latitude: p.latitude as f32, longitude: p.longitude as f32 }),
        calendars: d.calendars.iter().map(|c| desk_link::Calendar { name: c.name.clone(), url: c.url.clone() }).collect(),
    }
}

fn zone(z: desk_render::zone::Zone) -> desk_link::Zone {
    let t = |t: desk_render::zone::Transition| desk_link::Transition { month: t.month, week: t.week, weekday: t.weekday, minute: t.minute };
    desk_link::Zone { std: z.std, dst: z.dst.map(|d| desk_link::Dst { offset: d.offset, start: t(d.start), end: t(d.end) }) }
}

/// Whether this app start hasn't tried to update this board from this version yet.
fn first_try(board: u64, version: &str) -> bool {
    static TRIED: Mutex<Vec<(u64, String)>> = Mutex::new(Vec::new());
    let mut tried = TRIED.lock().unwrap();
    if tried.iter().any(|(b, v)| *b == board && v == version) {
        return false;
    }
    tried.push((board, version.to_string()));
    true
}

/// Over USB: makes sure this PC has the board's Wi-Fi secret. An unpaired board gets a new one; a
/// board paired with another PC gives its own (whoever has it at hand may have it).
fn pair<P: Read + Write>(app: &AppHandle, link: &mut Link<P>) -> std::io::Result<()> {
    let id = link.info.board_id;
    let known = app.state::<Shared>().lock().unwrap().data.board_secrets.iter().any(|(b, _)| *b == id);
    let secret = if link.info.paired {
        if known {
            return Ok(());
        }
        // Older firmware doesn't know the question: then there is no Wi-Fi link yet.
        match link.fetch_secret()? {
            Some(secret) => secret,
            None => return Ok(()),
        }
    } else {
        let secret = wifi_link::new_secret()?;
        if link.request(&ToBoard::Pair { secret })?.is_err() {
            return Ok(());
        }
        secret
    };
    let _ = crate::change(app, |core| {
        core.data.board_secrets.retain(|(b, _)| *b != id);
        core.data.board_secrets.push((id, secret));
        Ok(())
    });
    Ok(())
}

/// The battery and Wi-Fi state the screens show in their corner.
pub fn corner(info: Option<&BoardInfo>, wifi_set: bool) -> (Option<u8>, bool) {
    match info {
        Some(i) => (i.battery_percent, wifi_set && !i.online),
        None => (None, false),
    }
}

// ------------------------------------------------------------------------------- commands

#[tauri::command]
pub fn desk_link_status(cache: State<'_, SharedCache>) -> Option<LinkStatus> {
    let c = cache.lock().unwrap();
    c.board.as_ref().map(|(port, info)| LinkStatus {
        port: port.clone(),
        firmware: info.firmware_version.clone(),
        online: info.online,
        wifi: port == WIFI_PORT,
        updating: c.updating,
        profiles: c.board_profiles.clone(),
    })
}

/// Asks the thread holding the port and waits for its answer.
async fn ask(app: AppHandle, make: impl FnOnce(SyncSender<Result<(), String>>) -> Command) -> Result<(), String> {
    let (tx, rx) = mpsc::sync_channel(1);
    app.state::<Commands>().0.lock().unwrap().send(make(tx)).map_err(|_| "not-connected")?;
    crate::blocking(move || rx.recv_timeout(Duration::from_secs(15)).unwrap_or_else(|_| Err("no-answer".into()))).await?
}

/// "Send to the Sovereign Gate": the network and its password go over the cable (never over Wi-Fi).
#[tauri::command]
pub async fn desk_send_wifi(app: AppHandle) -> Result<(), String> {
    ask(app, Command::Wifi).await
}

/// "Reset the Sovereign Gate".
#[tauri::command]
pub async fn desk_reset_board(app: AppHandle) -> Result<(), String> {
    ask(app, Command::Reset).await
}

/// Deletes a profile and its progress on the display (this PC's list is the settings' business).
#[tauri::command]
pub async fn desk_delete_profile(app: AppHandle, name: String) -> Result<(), String> {
    ask(app, |tx| Command::DeleteProfile(name, tx)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_for_the_board() {
        let mut core = Core::new(crate::state::SaveData::default());
        core.data.desk.nickname = "Alex".into();
        core.data.desk.place = Some(super::super::weather::Place { name: "Hannover".into(), latitude: 52.37, longitude: 9.73 });
        core.data.settings.daily_goal = 750;
        let s = board_settings(&core);
        assert_eq!((s.nickname.as_str(), s.daily_goal, s.day_rollover_hour), ("Alex", 750, 4));
        assert!((s.place.unwrap().latitude - 52.37).abs() < 1e-4);
    }

    #[test]
    fn the_wifi_sign_is_crossed_out_only_with_a_network_set() {
        let info = BoardInfo { board_id: 1, firmware_version: "0.1.0".into(), protocol: 1, online: false, paired: false, battery_percent: Some(80) };
        assert_eq!(corner(Some(&info), true), (Some(80), true));
        assert_eq!(corner(Some(&info), false), (Some(80), false));
        assert_eq!(corner(None, true), (None, false), "the preview without a display");
    }
}
