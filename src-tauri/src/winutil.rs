//! Small Win32 helpers for things Tauri doesn't expose.
//!
//! Hiding and showing go straight to Win32 on purpose: Tauri's own show() activates the
//! window (stealing focus from the app the user is typing in). Tauri keeps believing the
//! window is visible, which is what we want, because any later style change in Tauri re-shows
//! windows it believes are hidden.

use tauri::WebviewWindow;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNOACTIVATE, ShowWindow};

fn hwnd(window: &WebviewWindow) -> Option<HWND> {
    window.hwnd().ok().map(|h| HWND(h.0 as _))
}

/// Shows the window without taking keyboard focus from the app the user is typing in.
pub fn show_no_activate(window: &WebviewWindow) {
    if let Some(h) = hwnd(window) {
        unsafe {
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        }
    }
}

pub fn hide(window: &WebviewWindow) {
    if let Some(h) = hwnd(window) {
        unsafe {
            let _ = ShowWindow(h, SW_HIDE);
        }
    }
}
