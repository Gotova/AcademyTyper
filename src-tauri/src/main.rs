#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod counter;
mod focus;
mod desk;
mod fullscreen;
mod game;
mod modes;
mod settings;
mod state;
mod stats;
mod tray;
mod update;
mod winutil;

use state::{Core, Mode, Shared, Snapshot};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewWindow, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

/// Default hotkey that cycles full -> small -> tray.
const CYCLE_HOTKEY: &str = "ctrl+alt+w";

/// Sends the current numbers to the open windows and the tray.
pub fn publish(app: &AppHandle, snap: &Snapshot) {
    let _ = app.emit("stats", snap);
    tray::update(app, snap);
}

pub fn publish_now(app: &AppHandle) {
    let snap = app.state::<Shared>().lock().unwrap().snapshot(false);
    publish(app, &snap);
}

/// Every change the user makes (a click in a window or the tray) goes through here: it changes
/// the shared state, saves right away (a click is worth keeping even if the PC crashes a second
/// later) and tells the windows and the tray.
pub fn change<T>(app: &AppHandle, f: impl FnOnce(&mut Core) -> Result<T, String>) -> Result<T, String> {
    let shared = app.state::<Shared>();
    let out = {
        let mut core = shared.lock().unwrap();
        let out = f(&mut core)?;
        core.dirty = true;
        out
    };
    state::persist(&shared, true);
    publish_now(app);
    Ok(out)
}

/// Runs blocking work (network, Wi-Fi scans) off the command thread.
pub async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

#[tauri::command]
fn get_snapshot(shared: State<Shared>) -> Snapshot {
    shared.lock().unwrap().snapshot(false)
}

#[tauri::command]
fn set_mode(app: AppHandle, mode: Mode) {
    modes::request_mode(&app, mode);
}

/// Opens spellbook mode, optionally on a page.
#[tauri::command]
fn open_spellbook(app: AppHandle, page: Option<String>) {
    modes::open_spellbook(&app, page);
}

/// Back from spellbook mode.
#[tauri::command]
fn close_spellbook(app: AppHandle) {
    modes::close_spellbook(&app);
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct TierInfo {
    id: game::Tier,
    words: u32,
    /// Arcane Capacity level needed.
    capacity: u32,
}

/// Everything the spellbook needs beyond the snapshot, including the game's rules, so the UI
/// never keeps its own copy of them.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct GameDetails {
    /// Finished assignments.
    shelf: Vec<game::Finished>,
    tiers: Vec<TierInfo>,
    /// Quill, Insight, Capacity: price of the next level (none at the top) and the top level.
    upgrade_costs: [Option<u64>; 3],
    upgrade_max: [u32; 3],
    /// Crowns per word now and after the next Quill level.
    crowns_per_word: [f64; 2],
    /// Finished essays (or bigger) per subject, and how many unlock its character.
    mastery: Vec<(game::Subject, u32)>,
    mastery_for_character: u32,
    unlocked_characters: Vec<&'static str>,
    /// Ritual length, warning, break time and bonus.
    ritual_rules: [u64; 4],
    /// Rooms as (id, name, completed rituals needed).
    locations: Vec<(&'static str, &'static str, u32)>,
}

#[tauri::command]
fn get_game(shared: State<Shared>) -> GameDetails {
    use game::{Tier, Upgrade};
    let core = shared.lock().unwrap();
    let p = &core.data.progress;
    let quill = p.level(Upgrade::Quill);
    GameDetails {
        shelf: p.shelf_in_order().into_iter().cloned().collect(),
        tiers: Tier::ALL.iter().map(|&t| TierInfo { id: t, words: t.words(), capacity: t.required_capacity() }).collect(),
        upgrade_costs: Upgrade::ALL.map(|u| u.cost(p.level(u))),
        upgrade_max: Upgrade::ALL.map(|u| u.max_level()),
        crowns_per_word: [game::crowns_per_word_at(quill), game::crowns_per_word_at(quill + 1)],
        mastery: game::Subject::ALL.iter().map(|&s| (s, game::mastery(p, s))).collect(),
        mastery_for_character: game::MASTERY_FOR_CHARACTER,
        unlocked_characters: game::unlocked_characters(p),
        ritual_rules: [game::ritual_secs(), game::RITUAL_WARN_SECS, game::RITUAL_BREAK_SECS, game::RITUAL_CROWNS],
        locations: game::LOCATIONS.to_vec(),
    }
}

/// A piece of dorm furniture, for the windows (the table is desk_render::dorm).
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct PieceInfo {
    art: &'static str,
    name: &'static str,
    x: i32,
    bottom: i32,
    front: bool,
    track: game::Upgrade,
    from: u32,
    until: Option<u32>,
}

#[tauri::command]
fn dorm_furniture() -> Vec<PieceInfo> {
    use desk_render::dorm::{PIECES, Track};
    PIECES
        .iter()
        .map(|p| PieceInfo {
            art: p.art,
            name: p.name,
            x: p.x,
            bottom: p.bottom,
            front: p.front,
            track: match p.track {
                Track::Quill => game::Upgrade::Quill,
                Track::Insight => game::Upgrade::Insight,
                Track::Capacity => game::Upgrade::Capacity,
            },
            from: p.from,
            until: p.until,
        })
        .collect()
}

#[tauri::command]
fn start_assignment(app: AppHandle, tier: game::Tier, subject: game::Subject) -> Result<(), String> {
    change(&app, |c| Ok(c.data.game().start_assignment(tier, subject, game::unix_ms())?))
}

#[tauri::command]
fn buy_upgrade(app: AppHandle, upgrade: game::Upgrade) -> Result<u32, String> {
    change(&app, |c| Ok(c.data.game().buy_upgrade(upgrade)?))
}

/// Picks the character at the desk (must be unlocked).
#[tauri::command]
fn set_character(app: AppHandle, id: String) -> Result<(), String> {
    change(&app, |c| Ok(c.data.game().select_character(&id, game::unix_ms())?))
}

/// Picks the room shown (must be unlocked by completed rituals).
#[tauri::command]
fn set_location(app: AppHandle, id: String) -> Result<(), String> {
    change(&app, |c| Ok(c.data.game().select_location(&id, game::unix_ms())?))
}

/// Every completed ritual with its numbers, newest first (the spellbook's ritual log).
#[tauri::command]
fn get_rituals(shared: State<Shared>) -> Vec<game::RitualInfo> {
    game::ritual_infos(&shared.lock().unwrap().data.progress)
}

#[tauri::command]
fn get_stats(shared: State<Shared>) -> stats::Stats {
    shared.lock().unwrap().stats()
}

#[tauri::command]
fn start_ritual(app: AppHandle) -> Result<(), String> {
    change(&app, |c| Ok(c.data.game().start_ritual(game::unix_now())?))
}

#[tauri::command]
fn abandon_ritual(app: AppHandle) -> Result<(), String> {
    let end = change(&app, |c| Ok(c.data.game().abandon_ritual()?))?;
    let _ = app.emit("ritualEnded", end);
    Ok(())
}

/// Fields the settings window may change; anything left out stays as it is.
#[derive(serde::Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPatch {
    daily_goal: Option<u32>,
    day_rollover_hour: Option<u32>,
    fullscreen_auto_hide: Option<bool>,
    paused: Option<bool>,
    start_with_windows: Option<bool>,
}

impl SettingsPatch {
    /// Everything the settings window's "writing" section holds, as a new install has it.
    pub fn defaults() -> Self {
        let d = state::Settings::default();
        Self {
            daily_goal: Some(d.daily_goal),
            day_rollover_hour: Some(d.day_rollover_hour),
            fullscreen_auto_hide: Some(d.fullscreen_auto_hide),
            paused: Some(d.paused),
            start_with_windows: Some(d.start_with_windows),
        }
    }

    /// Applies the patch, within the allowed ranges.
    pub fn apply(self, s: &mut state::Settings) -> Result<(), String> {
        if let Some(v) = self.start_with_windows
            && v != s.start_with_windows {
                autostart::set(v)?;
                s.start_with_windows = v;
            }
        if let Some(v) = self.daily_goal {
            s.daily_goal = v.clamp(50, 100_000);
        }
        if let Some(v) = self.day_rollover_hour {
            s.day_rollover_hour = v.min(12);
        }
        if let Some(v) = self.fullscreen_auto_hide {
            s.fullscreen_auto_hide = v;
        }
        if let Some(v) = self.paused {
            s.paused = v;
        }
        Ok(())
    }
}

#[tauri::command]
fn update_settings(app: AppHandle, patch: SettingsPatch) -> Result<(), String> {
    change(&app, |c| patch.apply(&mut c.data.settings))
}

/// Debug builds only: ACADEMYTYPER_DEBUG_<NAME> for screenshot checks without clicking.
/// - PAGE=<page>: opens the spellbook on that page
/// - TIME=HH:MM: pins the window's sky to that time
/// - SCENE=character@location: shows that character and room without touching the save
/// - SETTINGS=<section>: opens the settings scrolled to a section
/// - DESK=<view>: opens the settings with the display preview on that view
/// - SETUP=1: opens the display's setup window
#[tauri::command]
fn debug_env(name: String) -> Option<String> {
    let known = ["PAGE", "TIME", "SCENE", "SETTINGS", "DESK", "SETUP"];
    let name = name.to_uppercase();
    if cfg!(debug_assertions) && known.contains(&name.as_str()) { std::env::var(format!("ACADEMYTYPER_DEBUG_{name}")).ok() } else { None }
}

/// Small mode has fully dissolved (hide it so it can't catch clicks) or is coming back.
#[tauri::command]
fn set_faded(window: WebviewWindow, shared: State<Shared>, faded: bool) {
    if window.label() != modes::MINI {
        return;
    }
    shared.lock().unwrap().mini_faded = faded;
    modes::apply_visibility(window.app_handle());
}

fn main() {
    let (data, had_save) = state::load();
    let shared: Shared = Arc::new(Mutex::new(Core::new(data)));

    let mut builder = tauri::Builder::default();
    // A debug build with its own data folder may run next to the installed app.
    let isolated = cfg!(debug_assertions) && std::env::var_os("ACADEMYTYPER_DATA_DIR").is_some();
    if !isolated {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            modes::request_mode(app, Mode::Full);
        }));
    }
    let app = builder
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        modes::cycle_mode(app);
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(shared.clone())
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            set_mode,
            set_faded,
            get_game,
            dorm_furniture,
            start_assignment,
            buy_upgrade,
            update_settings,
            debug_env,
            start_ritual,
            modes::take_book_page,
            open_spellbook,
            close_spellbook,
            get_stats,
            get_rituals,
            abandon_ritual,
            set_character,
            set_location,
            settings::open_settings,
            settings::open_setup,
            settings::reset_settings,
            settings::wifi_networks,
            settings::wifi_status,
            settings::wifi_set,
            settings::wifi_take_over,
            settings::open_location_settings,
            desk::window::desk_frame,
            desk::window::desk_problems,
            desk::window::desk_settings,
            desk::window::desk_update_settings,
            desk::window::desk_search_place,
            desk::board::desk_link_status,
            desk::board::desk_send_wifi,
            desk::board::desk_delete_profile,
            desk::board::desk_reset_board,
            update::app_version,
            update::check_update,
            update::start_update,
            update::update_mode,
            update::install_update
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            tray::create(&handle)?;
            if let Err(err) = handle.global_shortcut().register(CYCLE_HOTKEY) {
                eprintln!("could not register {CYCLE_HOTKEY}: {err}");
            }
            counter::start(handle.clone(), shared.clone());
            fullscreen::start(handle.clone(), shared.clone());
            desk::start(&handle);
            desk::board::start(&handle);
            // Debug builds only: ACADEMYTYPER_DEBUG_SETTINGS or _DESK open the settings at start.
            if debug_env("SETTINGS".into()).is_some() || debug_env("DESK".into()).is_some() {
                settings::open(&handle);
            }
            if debug_env("SETUP".into()).is_some() {
                settings::open_setup_window(&handle);
            }
            let (mode, autostart_on) = {
                let core = shared.lock().unwrap();
                (core.data.settings.mode, core.data.settings.start_with_windows)
            };
            autostart::sync(autostart_on);
            // With a Sovereign Gate plugged in the app starts in the tray (SOVEREIGN_GATE.md 8.3).
            if desk::board::plugged_in() {
                modes::start_in_tray(&handle);
            } else {
                modes::request_mode(&handle, mode);
            }
            // Debug builds only: ACADEMYTYPER_DEBUG_PAGE opens the spellbook on that page.
            if let Some(page) = debug_env("PAGE".into()) {
                modes::open_spellbook(&handle, Some(page));
            }
            update::after_start(&handle, had_save);
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::Moved(_) = event {
                modes::window_moved(window.app_handle(), window.label());
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building AcademyTyper");

    app.run(|app, event| match event {
        // Closing the last window (tray mode) must not quit the app.
        RunEvent::ExitRequested { api, code: None, .. } => api.prevent_exit(),
        RunEvent::Exit => state::persist(&app.state::<Shared>(), true),
        _ => {}
    });
}
