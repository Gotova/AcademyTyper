//! "Start with Windows": a value under the current user's Run key pointing at this exe.
//! No admin rights needed. The uninstaller removes the same value (see nsis-hooks.nsh).

use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW};
use windows::core::w;

const RUN_KEY: windows::core::PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const VALUE: windows::core::PCWSTR = w!("AcademyTyper");

pub fn set(enabled: bool) -> Result<(), String> {
    unsafe {
        if enabled {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let command: Vec<u16> = format!("\"{}\"", exe.display()).encode_utf16().chain([0]).collect();
            let err = RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN_KEY,
                VALUE,
                REG_SZ.0,
                Some(command.as_ptr().cast()),
                (command.len() * 2) as u32,
            );
            err.ok().map_err(|e| e.to_string())
        } else {
            let err = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, VALUE);
            if err == ERROR_FILE_NOT_FOUND { Ok(()) } else { err.ok().map_err(|e| e.to_string()) }
        }
    }
}

/// On launch: keep the Run value pointing at the exe that is actually installed (it may have
/// moved after an update). Only release builds, so test runs never register a debug exe.
pub fn sync(enabled: bool) {
    if cfg!(debug_assertions) || !enabled {
        return;
    }
    if let Err(err) = set(true) {
        eprintln!("could not update start with Windows: {err}");
    }
}

