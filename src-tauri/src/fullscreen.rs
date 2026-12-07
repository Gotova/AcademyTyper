//! Hides the companion and pauses counting while a fullscreen app or game is in front.

use crate::state::Shared;
use std::time::Duration;
use tauri::AppHandle;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
use windows::Win32::UI::Shell::{
    QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetClassNameW, GetDesktopWindow, GetForegroundWindow, GetShellWindow,
    GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, WS_CAPTION,
};

const POLL_EVERY: Duration = Duration::from_millis(1500);

pub fn start(app: AppHandle, shared: Shared) {
    std::thread::Builder::new()
        .name("fullscreen-watch".into())
        .spawn(move || {
            let mut previous = false;
            loop {
                std::thread::sleep(POLL_EVERY);
                let in_front = unsafe { fullscreen_in_front() };
                // Hidden only while the setting is on, so turning it off shows the windows again.
                let hidden = {
                    let mut core = shared.lock().unwrap();
                    core.fullscreen = in_front;
                    core.fullscreen_hidden()
                };
                if hidden == previous {
                    continue;
                }
                previous = hidden;
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || {
                    crate::modes::apply_visibility(&handle);
                    crate::publish_now(&handle);
                });
            }
        })
        .expect("could not start fullscreen watcher");
}

unsafe fn fullscreen_in_front() -> bool {
    unsafe {
        let state = SHQueryUserNotificationState().ok();
        if matches!(state, Some(s) if s == QUNS_RUNNING_D3D_FULL_SCREEN || s == QUNS_PRESENTATION_MODE) {
            return true;
        }

        let fg = GetForegroundWindow();
        if fg.is_invalid() || fg == GetShellWindow() || fg == GetDesktopWindow() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid == std::process::id() {
            return false;
        }
        let mut class = [0u16; 32];
        let len = GetClassNameW(fg, &mut class) as usize;
        let class = String::from_utf16_lossy(&class[..len]);
        if class == "Progman" || class == "WorkerW" {
            return false; // the desktop itself
        }

        let mut rect = RECT::default();
        if GetWindowRect(fg, &mut rect).is_err() {
            return false;
        }
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST), &mut info).as_bool() {
            return false;
        }
        let m = info.rcMonitor;
        let covers = rect.left <= m.left && rect.top <= m.top && rect.right >= m.right && rect.bottom >= m.bottom;
        if !covers {
            return false;
        }
        // A window covering the whole monitor with a normal title bar is just maximized
        // (e.g. with an auto-hiding taskbar), unless Windows itself says a fullscreen app runs.
        let style = GetWindowLongPtrW(fg, GWL_STYLE) as u32;
        let has_caption = style & WS_CAPTION.0 == WS_CAPTION.0;
        !has_caption || state == Some(QUNS_BUSY)
    }
}
