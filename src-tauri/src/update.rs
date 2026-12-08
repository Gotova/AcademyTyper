//! Updates of the app itself, from the GitHub releases of the public repo (the endpoint in
//! tauri.conf.json). Only when the user clicks in the settings: the app never looks by itself.
//! Each release is signed with the key in %USERPROFILE%\.tauri (tools/release.mjs), and the app
//! only installs files signed with it.
//!
//! Installing shows the app's own update window (src/update.ts) while the update downloads; the
//! installer then runs silently ("quiet" in tauri.conf.json), closes the app, installs over it
//! and starts it again, and the update window comes back for a moment to say it worked.

use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::UpdaterExt;

use crate::state::Shared;

pub const LABEL: &str = "update";

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheck {
    /// The newer version on GitHub, if there is one.
    pub available: Option<String>,
    /// The release notes for it.
    pub notes: Option<String>,
}

/// What the update window shows: an update being installed, or the version just installed.
#[derive(serde::Serialize, Clone)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum Mode {
    Install,
    Done { version: String },
}

struct WindowMode(Mutex<Mode>);

#[tauri::command]
pub fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<UpdateCheck, String> {
    let update = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    Ok(UpdateCheck { available: update.as_ref().map(|u| u.version.clone()), notes: update.and_then(|u| u.body) })
}

/// The settings' "Install": opens the update window, which then starts `install_update`.
#[tauri::command]
pub fn start_update(app: AppHandle) {
    open(&app, Mode::Install);
}

#[tauri::command]
pub fn update_mode(app: AppHandle) -> Mode {
    app.try_state::<WindowMode>().map_or(Mode::Install, |m| m.0.lock().unwrap().clone())
}

#[derive(serde::Serialize, Clone)]
struct Progress {
    received: u64,
    total: Option<u64>,
}

/// Downloads the newer version (telling the update window how far it got), checks its signature
/// and starts its installer, which closes the app. The save is written first.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    let handle = app.clone();
    let updater = app
        .updater_builder()
        .on_before_exit(move || crate::state::persist(&handle.state::<Shared>(), true))
        .build()
        .map_err(|e| e.to_string())?;
    let update = updater.check().await.map_err(|e| e.to_string())?.ok_or("no-update")?;
    let mut received = 0u64;
    let mut shown = 0u64;
    let progress = app.clone();
    let installing = app.clone();
    update
        .download_and_install(
            move |chunk, total| {
                received += chunk as u64;
                // About every 2 % (or 64 KB when the size is unknown), not for every chunk.
                let step = total.map_or(65_536, |t| (t / 50).max(1));
                if received - shown >= step || total == Some(received) {
                    shown = received;
                    let _ = progress.emit_to(LABEL, "updateProgress", Progress { received, total });
                }
            },
            move || {
                let _ = installing.emit_to(LABEL, "updateInstalling", ());
            },
        )
        .await
        .map_err(|e| e.to_string())
}

/// At start: if this version differs from the one that last ran (and there was a save before),
/// an update just finished, so the update window says so for a moment.
pub fn after_start(app: &AppHandle, had_save: bool) {
    let current = app.package_info().version.to_string();
    let previous = {
        let shared = app.state::<Shared>();
        let mut core = shared.lock().unwrap();
        let previous = std::mem::replace(&mut core.data.last_version, current.clone());
        if previous != current {
            core.dirty = true;
        }
        previous
    };
    if had_save && previous != current {
        open(app, Mode::Done { version: current });
        // The window closes itself after 2.5 s; this makes sure it never stays on top for good.
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(4));
            if let Some(w) = app.get_webview_window(LABEL) {
                let _ = w.close();
            }
        });
    }
}

fn open(app: &AppHandle, mode: Mode) {
    match app.try_state::<WindowMode>() {
        Some(m) => *m.0.lock().unwrap() = mode,
        None => {
            app.manage(WindowMode(Mutex::new(mode)));
        }
    }
    crate::modes::on_window_thread(app, |app| {
        if let Some(w) = app.get_webview_window(LABEL) {
            let _ = w.set_focus();
            return;
        }
        // 128 x 88 pixels at twice the size, like the other pixel windows.
        let built = crate::modes::window_builder(app, LABEL)
            .title("AcademyTyper Update")
            .inner_size(256.0, 176.0)
            .center()
            .resizable(false)
            .maximizable(false)
            .minimizable(false)
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .always_on_top(true)
            .build();
        if let Err(err) = built {
            eprintln!("could not open the update window: {err}");
        }
    });
}
