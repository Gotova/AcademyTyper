#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod counter;
mod fullscreen;
mod game;
mod modes;
mod state;
mod stats;
mod tray;
mod winutil;

use state::{Core, Mode, Shared, Snapshot};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewWindow, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

/// Default hotkey that cycles full -> small -> tray.
const CYCLE_HOTKEY: &str = "ctrl+alt+w";

/// Sends the current numbers to the open window and the tray.
pub fn publish(app: &AppHandle, snap: &Snapshot) {
    let _ = app.emit("stats", snap);
    tray::update(app, snap);
}

pub fn publish_now(app: &AppHandle) {
    let snap = app.state::<Shared>().lock().unwrap().snapshot(false);
    publish(app, &snap);
}

#[tauri::command]
fn get_snapshot(shared: State<Shared>) -> Snapshot {
    shared.lock().unwrap().snapshot(false)
}

#[tauri::command]
fn set_mode(app: AppHandle, mode: Mode) {
    modes::request_mode(&app, mode);
}

/// Everything the menus need: full game state plus the price of each next upgrade level.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct GameDetails {
    state: game::GameState,
    upgrade_costs: [Option<u64>; 3],
    unlocked_characters: Vec<&'static str>,
    /// Ritual rules and the locations it unlocks, so the UI never hard-codes them.
    ritual_rules: [u64; 4],
    locations: Vec<(&'static str, &'static str, u32)>,
}

#[tauri::command]
fn get_game(shared: State<Shared>) -> GameDetails {
    let core = shared.lock().unwrap();
    let g = &core.data.game;
    let cost = |u: game::Upgrade| u.cost(g.upgrades.level(u));
    GameDetails {
        state: g.clone(),
        upgrade_costs: [cost(game::Upgrade::Quill), cost(game::Upgrade::Insight), cost(game::Upgrade::Capacity)],
        unlocked_characters: g.unlocked_characters(),
        ritual_rules: [game::RITUAL_SECS, game::RITUAL_WARN_SECS, game::RITUAL_BREAK_SECS, game::RITUAL_CROWNS],
        locations: game::LOCATIONS.to_vec(),
    }
}

#[tauri::command]
fn start_assignment(app: AppHandle, tier: game::Tier, subject: game::Subject) -> Result<(), String> {
    {
        let shared = app.state::<Shared>();
        let mut core = shared.lock().unwrap();
        core.data.game.start_assignment(tier, subject).map_err(|e| format!("{e:?}"))?;
        core.dirty = true;
    }
    publish_now(&app);
    Ok(())
}

#[tauri::command]
fn buy_upgrade(app: AppHandle, upgrade: game::Upgrade) -> Result<u32, String> {
    let level = {
        let shared = app.state::<Shared>();
        let mut core = shared.lock().unwrap();
        let level = core.data.game.buy_upgrade(upgrade).map_err(|e| format!("{e:?}"))?;
        core.dirty = true;
        level
    };
    publish_now(&app);
    Ok(level)
}

/// Picks the character at the desk (must be unlocked).
#[tauri::command]
fn set_character(app: AppHandle, id: String) -> Result<(), String> {
    {
        let shared = app.state::<Shared>();
        let mut core = shared.lock().unwrap();
        core.data.game.select_character(&id).map_err(|e| format!("{e:?}"))?;
        core.dirty = true;
    }
    publish_now(&app);
    Ok(())
}

/// Picks the room shown (must be unlocked by completed rituals).
#[tauri::command]
fn set_location(app: AppHandle, id: String) -> Result<(), String> {
    {
        let shared = app.state::<Shared>();
        let mut core = shared.lock().unwrap();
        core.data.game.select_location(&id).map_err(|e| format!("{e:?}"))?;
        core.dirty = true;
    }
    publish_now(&app);
    Ok(())
}

#[tauri::command]
fn get_stats(shared: State<Shared>) -> stats::Stats {
    shared.lock().unwrap().stats()
}

#[tauri::command]
fn start_ritual(app: AppHandle) -> Result<(), String> {
    {
        let shared = app.state::<Shared>();
        let mut core = shared.lock().unwrap();
        core.data.game.start_ritual(game::unix_now()).map_err(|e| format!("{e:?}"))?;
        core.dirty = true;
    }
    state::persist(&app.state::<Shared>(), true);
    publish_now(&app);
    Ok(())
}

#[tauri::command]
fn abandon_ritual(app: AppHandle) -> Result<(), String> {
    let end = {
        let shared = app.state::<Shared>();
        let mut core = shared.lock().unwrap();
        let end = core.data.game.abandon_ritual().map_err(|e| format!("{e:?}"))?;
        core.dirty = true;
        end
    };
    let _ = app.emit("ritualEnded", end);
    publish_now(&app);
    Ok(())
}

/// Fields the settings page may change; anything left out stays as it is.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct SettingsPatch {
    theme: Option<state::Theme>,
    dark_from: Option<String>,
    light_from: Option<String>,
    daily_goal: Option<u32>,
    fullscreen_auto_hide: Option<bool>,
    rank_aura: Option<bool>,
    paused: Option<bool>,
    start_with_windows: Option<bool>,
}

fn valid_time(t: &str) -> bool {
    let mut parts = t.split(':');
    matches!(
        (parts.next().and_then(|h| h.parse::<u32>().ok()), parts.next().and_then(|m| m.parse::<u32>().ok()), parts.next()),
        (Some(h), Some(m), None) if h < 24 && m < 60
    )
}

#[tauri::command]
fn update_settings(app: AppHandle, patch: SettingsPatch) -> Result<(), String> {
    {
        let shared = app.state::<Shared>();
        let mut core = shared.lock().unwrap();
        let s = &mut core.data.settings;
        if let Some(v) = patch.theme {
            s.theme = v;
        }
        if let Some(v) = patch.dark_from {
            if !valid_time(&v) {
                return Err(format!("invalid time {v}"));
            }
            s.dark_from = v;
        }
        if let Some(v) = patch.light_from {
            if !valid_time(&v) {
                return Err(format!("invalid time {v}"));
            }
            s.light_from = v;
        }
        if let Some(v) = patch.daily_goal {
            s.daily_goal = v.clamp(50, 100_000);
        }
        if let Some(v) = patch.rank_aura {
            s.rank_aura = v;
        }
        if let Some(v) = patch.fullscreen_auto_hide {
            s.fullscreen_auto_hide = v;
        }
        if let Some(v) = patch.start_with_windows {
            autostart::set(v)?;
            s.start_with_windows = v;
        }
        if let Some(v) = patch.paused {
            s.paused = v;
        }
        core.dirty = true;
    }
    tray::sync_menu(&app);
    publish_now(&app);
    Ok(())
}

/// Debug builds only: ACADEMYTYPER_DEBUG_PAGE=<page> opens the spellbook on that page at start
/// (for screenshot checks without clicking).
#[tauri::command]
fn debug_page() -> Option<String> {
    if cfg!(debug_assertions) { std::env::var("ACADEMYTYPER_DEBUG_PAGE").ok() } else { None }
}

/// Debug builds only: ACADEMYTYPER_DEBUG_TIME=HH:MM pins the window's sky to that time.
#[tauri::command]
fn debug_time() -> Option<String> {
    if cfg!(debug_assertions) { std::env::var("ACADEMYTYPER_DEBUG_TIME").ok() } else { None }
}

/// Debug builds only: ACADEMYTYPER_DEBUG_SCENE=character@location shows that character and
/// room without touching the save (for checking art that isn't unlocked yet).
#[tauri::command]
fn debug_scene() -> Option<String> {
    if cfg!(debug_assertions) { std::env::var("ACADEMYTYPER_DEBUG_SCENE").ok() } else { None }
}

/// Small mode has fully dissolved (hide it so it can't catch clicks) or is coming back.
#[tauri::command]
fn set_faded(window: WebviewWindow, shared: State<Shared>, faded: bool) {
    if window.label() != modes::MINI {
        return;
    }
    winutil::MINI_FADED.store(faded, Ordering::Relaxed);
    if faded {
        winutil::hide(&window);
    } else if !shared.lock().unwrap().fullscreen_hidden() {
        winutil::show_no_activate(&window);
    }
}

fn main() {
    let shared: Shared = Arc::new(Mutex::new(Core::new(state::load())));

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
        .manage(shared.clone())
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            set_mode,
            set_faded,
            get_game,
            start_assignment,
            buy_upgrade,
            update_settings,
            debug_page,
            debug_time,
            debug_scene,
            start_ritual,
            get_stats,
            abandon_ritual,
            set_character,
            set_location
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            tray::create(&handle)?;
            if let Err(err) = handle.global_shortcut().register(CYCLE_HOTKEY) {
                eprintln!("could not register {CYCLE_HOTKEY}: {err}");
            }
            counter::start(handle.clone(), shared.clone());
            fullscreen::start(handle.clone(), shared.clone());
            let (mode, autostart_on) = {
                let core = shared.lock().unwrap();
                (core.data.settings.mode, core.data.settings.start_with_windows)
            };
            autostart::sync(autostart_on);
            modes::request_mode(&handle, mode);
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
