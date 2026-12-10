//! The settings window: everything the app and the Sovereign Gate can be set to, in one window,
//! opened by the sliders button at the top of the main window or from the tray. The Sovereign Gate
//! preview sits at its top behind a switch (off by default).

use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::desk::wifi::{self, Network, WifiSettings};
use crate::state::Shared;

pub const LABEL: &str = "settings";

/// Opens the settings window (or brings it to the front).
pub fn open(app: &AppHandle) {
    crate::modes::on_window_thread(app, |app| {
        if let Some(w) = app.get_webview_window(LABEL) {
            let _ = w.unminimize();
            let _ = w.set_focus();
            return;
        }
        let built = crate::modes::window_builder(app, LABEL)
            .title("AcademyTyper – Settings")
            .inner_size(760.0, 860.0)
            .min_inner_size(560.0, 400.0)
            .resizable(true)
            .build();
        if let Err(err) = built {
            eprintln!("could not open the settings: {err}");
        }
    });
}

#[tauri::command]
pub fn open_settings(app: AppHandle) {
    open(&app);
}

pub const SETUP_LABEL: &str = "setup";

/// Opens the setup window for a Sovereign Gate (or brings it to the front): the settings' display
/// parts one step at a time. Opened from the settings for now; once the board is linked (phase 4)
/// also by itself when a new display is plugged in.
pub fn open_setup_window(app: &AppHandle) {
    crate::modes::on_window_thread(app, |app| {
        if let Some(w) = app.get_webview_window(SETUP_LABEL) {
            let _ = w.unminimize();
            let _ = w.set_focus();
            return;
        }
        let built = crate::modes::window_builder(app, SETUP_LABEL)
            .title("AcademyTyper – Setup")
            .inner_size(700.0, 720.0)
            .min_inner_size(560.0, 420.0)
            .resizable(true)
            .center()
            .build();
        if let Err(err) = built {
            eprintln!("could not open the setup: {err}");
        }
    });
}

#[tauri::command]
pub fn open_setup(app: AppHandle) {
    open_setup_window(&app);
}

/// Puts one section of the settings window back to how a new install has it.
#[tauri::command]
pub fn reset_settings(app: AppHandle, section: String) -> Result<(), String> {
    let fresh = crate::desk::DeskSettings::default();
    crate::change(&app, |core| {
        let d = &mut core.data.desk;
        match section.as_str() {
            "writing" => crate::SettingsPatch::defaults().apply(&mut core.data.settings)?,
            "profile" => (d.nickname, d.profiles) = (fresh.nickname, fresh.profiles),
            "desk" => {
                d.show_preview = fresh.show_preview;
                d.language = fresh.language;
                d.night_from = fresh.night_from;
                d.night_to = fresh.night_to;
                d.show_goal_markers = fresh.show_goal_markers;
            }
            "wifi" => core.data.wifi = None,
            "weather" => d.place = None,
            "calendars" => d.calendars.clear(),
            other => return Err(format!("unknown section {other}")),
        }
        Ok(())
    })?;
    crate::desk::nudge(&app);
    Ok(())
}

/// Networks nearby, after a fresh scan when `rescan` (that takes a few seconds).
#[tauri::command]
pub async fn wifi_networks(rescan: bool) -> Result<Vec<Network>, String> {
    crate::blocking(move || {
        if rescan && wifi::rescan().is_ok() {
            std::thread::sleep(std::time::Duration::from_secs(4));
        }
        wifi::networks()
    })
    .await?
}

/// What the settings window shows about the stored network (never the password itself).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WifiStatus {
    ssid: String,
    /// "none", "typed" (in memory until the app closes) or "pc" (read from Windows when sent).
    password: &'static str,
}

fn status(w: &Option<WifiSettings>) -> Option<WifiStatus> {
    w.as_ref().map(|w| WifiStatus {
        ssid: w.ssid.clone(),
        password: if w.from_pc { "pc" } else if w.password.is_some() { "typed" } else { "none" },
    })
}

#[tauri::command]
pub fn wifi_status(shared: State<'_, Shared>) -> Option<WifiStatus> {
    status(&shared.lock().unwrap().data.wifi)
}

/// Sets the display's network. A typed password is kept in memory only; without one the
/// current password stays (same network only).
#[tauri::command]
pub fn wifi_set(app: AppHandle, ssid: String, password: Option<String>) -> Result<Option<WifiStatus>, String> {
    let ssid = ssid.trim().to_string();
    if ssid.is_empty() || ssid.len() > 32 {
        return Err("invalid network name".into());
    }
    let password = password.filter(|p| !p.is_empty());
    crate::change(&app, |core| {
        let same = core.data.wifi.take().filter(|w| w.ssid == ssid);
        core.data.wifi = Some(match (password, same) {
            (Some(p), _) => WifiSettings { ssid, from_pc: false, password: Some(p) },
            (None, Some(kept)) => kept,
            (None, None) => WifiSettings { ssid, ..Default::default() },
        });
        Ok(status(&core.data.wifi))
    })
}

/// Takes over the network this PC is on (only when the user presses the button). Its password is
/// not saved: it is read from Windows again when it goes to the display.
#[tauri::command]
pub async fn wifi_take_over(app: AppHandle) -> Result<Option<WifiStatus>, String> {
    let (ssid, password) = crate::blocking(wifi::this_pc).await??;
    crate::change(&app, |core| {
        core.data.wifi = Some(WifiSettings { ssid, from_pc: password.is_some(), password });
        Ok(status(&core.data.wifi))
    })
}

/// Opens Windows' location settings (listing Wi-Fi networks needs location access).
#[tauri::command]
pub fn open_location_settings() {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::w;
    unsafe { ShellExecuteW(None, w!("open"), w!("ms-settings:privacy-location"), None, None, SW_SHOWNORMAL) };
}
