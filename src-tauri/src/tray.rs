//! Tray icon (a ring showing today's progress) and its menu.

use crate::modes;
use crate::state::{Mode, Shared, Snapshot, Theme};
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicU32, Ordering};
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

const TRAY_ID: &str = "main";
const PARCHMENT: [u8; 3] = [0xee, 0xe0, 0xc2];
const INK: [u8; 3] = [0x33, 0x28, 0x5a];

pub struct TrayMenu {
    full: CheckMenuItem<Wry>,
    mini: CheckMenuItem<Wry>,
    tray: CheckMenuItem<Wry>,
    light: CheckMenuItem<Wry>,
    dark: CheckMenuItem<Wry>,
    auto: CheckMenuItem<Wry>,
    pause: CheckMenuItem<Wry>,
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let check = |id: &str, text: &str| CheckMenuItem::with_id(app, id, text, true, false, None::<&str>);
    let items = TrayMenu {
        full: check("mode_full", "Full mode")?,
        mini: check("mode_mini", "Small mode")?,
        tray: check("mode_tray", "Tray only")?,
        light: check("theme_light", "Light")?,
        dark: check("theme_dark", "Dark")?,
        auto: check("theme_auto", "Automatic (by time)")?,
        pause: check("pause", "Pause counting")?,
    };
    let theme = Submenu::with_items(app, "Theme", true, &[&items.light, &items.dark, &items.auto])?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &items.full,
            &items.mini,
            &items.tray,
            &PredefinedMenuItem::separator(app)?,
            &theme,
            &items.pause,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(render_icon(0.0, false))
        .tooltip("AcademyTyper")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| on_menu(app, event.id().as_ref()))
        .on_tray_icon_event(|tray: &TrayIcon, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                modes::request_mode(tray.app_handle(), Mode::Full);
            }
        })
        .build(app)?;

    app.manage(items);
    sync_menu(app);
    Ok(())
}

fn on_menu(app: &AppHandle, id: &str) {
    match id {
        "mode_full" => modes::request_mode(app, Mode::Full),
        "mode_mini" => modes::request_mode(app, Mode::Mini),
        "mode_tray" => modes::request_mode(app, Mode::Tray),
        "theme_light" | "theme_dark" | "theme_auto" => {
            let theme = match id {
                "theme_light" => Theme::Light,
                "theme_dark" => Theme::Dark,
                _ => Theme::Auto,
            };
            update_settings(app, |s| s.theme = theme);
        }
        "pause" => update_settings(app, |s| s.paused = !s.paused),
        "quit" => {
            crate::state::persist(&app.state::<Shared>(), true);
            app.exit(0);
        }
        _ => {}
    }
}

fn update_settings(app: &AppHandle, change: impl FnOnce(&mut crate::state::Settings)) {
    {
        let shared = app.state::<Shared>();
        let mut core = shared.lock().unwrap();
        change(&mut core.data.settings);
        core.dirty = true;
    }
    sync_menu(app);
    crate::publish_now(app);
}

/// Makes the check marks match the current settings (menu items toggle themselves on click).
pub fn sync_menu(app: &AppHandle) {
    let Some(items) = app.try_state::<TrayMenu>() else { return };
    let settings = app.state::<Shared>().lock().unwrap().data.settings.clone();
    let _ = items.full.set_checked(settings.mode == Mode::Full);
    let _ = items.mini.set_checked(settings.mode == Mode::Mini);
    let _ = items.tray.set_checked(settings.mode == Mode::Tray);
    let _ = items.light.set_checked(settings.theme == Theme::Light);
    let _ = items.dark.set_checked(settings.theme == Theme::Dark);
    let _ = items.auto.set_checked(settings.theme == Theme::Auto);
    let _ = items.pause.set_checked(settings.paused);
}

/// Last drawn icon state (percent, plus 1000 when paused), to avoid redrawing for nothing.
static LAST_ICON: AtomicU32 = AtomicU32::new(u32::MAX);

pub fn update(app: &AppHandle, snap: &Snapshot) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else { return };
    let progress = if snap.goal == 0 { 1.0 } else { (snap.today as f32 / snap.goal as f32).min(1.0) };
    let key = (progress * 100.0) as u32 + if snap.paused { 1000 } else { 0 };
    if LAST_ICON.swap(key, Ordering::Relaxed) != key {
        let _ = tray.set_icon(Some(render_icon(progress, snap.paused)));
    }
    let status = if snap.paused { "\nCounting paused" } else { "" };
    let _ = tray.set_tooltip(Some(format!(
        "AcademyTyper\n{} / {} words today{status}",
        group(snap.today as u64),
        group(snap.goal as u64)
    )));
}

fn group(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// 32x32 ink disc with a parchment progress ring that fills clockwise from the top.
fn render_icon(progress: f32, paused: bool) -> Image<'static> {
    const SIZE: usize = 32;
    const SS: usize = 4; // supersampling for smooth edges
    let center = SIZE as f32 / 2.0;
    let dim = mix(INK, PARCHMENT, 0.3);
    let mut rgba = vec![0u8; SIZE * SIZE * 4];

    for y in 0..SIZE {
        for x in 0..SIZE {
            let mut sum = [0f32; 3];
            let mut cover = 0f32;
            for sy in 0..SS {
                for sx in 0..SS {
                    let px = x as f32 + (sx as f32 + 0.5) / SS as f32 - center;
                    let py = y as f32 + (sy as f32 + 0.5) / SS as f32 - center;
                    let r = (px * px + py * py).sqrt();
                    if r > 15.5 {
                        continue;
                    }
                    let color = if (10.0..=14.0).contains(&r) {
                        let angle = (px.atan2(-py) + TAU) % TAU / TAU;
                        if angle <= progress && !paused { PARCHMENT } else { dim }
                    } else {
                        INK
                    };
                    for c in 0..3 {
                        sum[c] += color[c] as f32;
                    }
                    cover += 1.0;
                }
            }
            let i = (y * SIZE + x) * 4;
            if cover > 0.0 {
                for c in 0..3 {
                    rgba[i + c] = (sum[c] / cover) as u8;
                }
                rgba[i + 3] = (cover / (SS * SS) as f32 * 255.0) as u8;
            }
        }
    }
    Image::new_owned(rgba, SIZE as u32, SIZE as u32)
}

fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2])]
}
