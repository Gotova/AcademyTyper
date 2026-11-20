#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod counter;
mod fullscreen;
mod game;
mod modes;
mod state;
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

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            modes::request_mode(app, Mode::Full);
        }))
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
            buy_upgrade
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            tray::create(&handle)?;
            if let Err(err) = handle.global_shortcut().register(CYCLE_HOTKEY) {
                eprintln!("could not register {CYCLE_HOTKEY}: {err}");
            }
            counter::start(handle.clone(), shared.clone());
            fullscreen::start(handle.clone(), shared.clone());
            let mode = shared.lock().unwrap().data.settings.mode;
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
