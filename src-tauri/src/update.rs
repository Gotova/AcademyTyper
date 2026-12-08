//! Updates of the app itself, from the GitHub releases of the public repo (the endpoint in
//! tauri.conf.json). Only when the user clicks in the settings: the app never looks by itself.
//! Each release is signed with the key in %USERPROFILE%\.tauri (tools/release.mjs), and the app
//! only installs files signed with it.

use tauri::{AppHandle, Manager};
use tauri_plugin_updater::UpdaterExt;

use crate::state::Shared;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheck {
    /// The newer version on GitHub, if there is one.
    pub available: Option<String>,
    /// The release notes for it.
    pub notes: Option<String>,
}

#[tauri::command]
pub fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<UpdateCheck, String> {
    let update = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    Ok(UpdateCheck { available: update.as_ref().map(|u| u.version.clone()), notes: update.and_then(|u| u.body) })
}

/// Downloads the newer version, checks its signature and starts its installer, which closes the
/// app, installs over it and starts it again. The save is written first.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    let handle = app.clone();
    let updater = app
        .updater_builder()
        .on_before_exit(move || crate::state::persist(&handle.state::<Shared>(), true))
        .build()
        .map_err(|e| e.to_string())?;
    let update = updater.check().await.map_err(|e| e.to_string())?.ok_or("no-update")?;
    update.download_and_install(|_, _| {}, || {}).await.map_err(|e| e.to_string())
}
