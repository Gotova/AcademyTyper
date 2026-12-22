//! Full, small and tray mode. Only one window exists at a time; tray mode has none, so the
//! web view (the heavy part) is fully released while the app sits in the tray.

use crate::state::{Mode, Shared};
use crate::winutil;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Wry};

pub const FULL: &str = "full";
pub const MINI: &str = "mini";

/// Logical window sizes (native pixel art size x 2).
const FULL_SIZE: (f64, f64) = (512.0, 288.0);
const MINI_SIZE: (f64, f64) = (168.0, 40.0);
/// Distance (logical px) at which a window snaps to a screen edge.
const SNAP: f64 = 20.0;
/// Gap (logical px) to the screen edge for the default position.
const MARGIN: f64 = 24.0;

/// Held while a window is created or destroyed: WebView2 fails when two start at once.
static SWITCHING: Mutex<()> = Mutex::new(());

/// Creates or destroys windows on a background thread, one at a time. Creating a web view on
/// the main thread (tray, hotkey and menu handlers run there) deadlocks on Windows, because
/// WebView2 needs the main thread's message loop while it starts up.
pub fn on_window_thread(app: &AppHandle, work: impl FnOnce(&AppHandle) + Send + 'static) {
    let app = app.clone();
    std::thread::spawn(move || {
        let _one_at_a_time = SWITCHING.lock().unwrap_or_else(|e| e.into_inner());
        work(&app);
    });
}

/// A new window with what every window shares: the same browser profile and arguments
/// (WebView2 refuses a second window with different ones).
pub fn window_builder<'a>(app: &'a AppHandle, label: &str) -> WebviewWindowBuilder<'a, Wry, AppHandle> {
    let mut builder = WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()));
    // A debug build with its own data folder also gets its own browser profile, so it can
    // run next to the installed app (WebView2 won't share a profile between them).
    if let (true, Some(dir)) = (cfg!(debug_assertions), std::env::var_os("ACADEMYTYPER_DATA_DIR")) {
        builder = builder.data_directory(std::path::PathBuf::from(dir).join("webview"));
    }
    builder.additional_browser_args(&browser_args())
}

pub fn request_mode(app: &AppHandle, mode: Mode) {
    on_window_thread(app, move |app| apply_mode(app, mode, true));
}

/// The spellbook was asked for (BOOT on the Sovereign Gate) and the full window hasn't taken it
/// yet: a window that is still starting picks it up with `take_spellbook_request`.
static SPELLBOOK_WANTED: AtomicBool = AtomicBool::new(false);

/// Opens the spellbook: full mode (which keeps it) with the book open.
pub fn open_spellbook(app: &AppHandle) {
    SPELLBOOK_WANTED.store(true, Ordering::Relaxed);
    on_window_thread(app, |app| {
        apply_mode(app, Mode::Full, true);
        // An open full window hears it now; a new one asks when it starts.
        let _ = app.emit_to(FULL, "openSpellbook", ());
    });
}

/// Whether the spellbook was asked for since the full window last looked (and forgets it).
#[tauri::command]
pub fn take_spellbook_request() -> bool {
    SPELLBOOK_WANTED.swap(false, Ordering::Relaxed)
}

/// Tray mode because a Sovereign Gate is plugged in at start: the saved mode stays what the user
/// left, so a start without the display opens that one again.
pub fn start_in_tray(app: &AppHandle) {
    on_window_thread(app, |app| apply_mode(app, Mode::Tray, false));
}

/// Switches to the next mode: full -> small -> tray -> full.
pub fn cycle_mode(app: &AppHandle) {
    on_window_thread(app, |app| {
        let current = app.state::<Shared>().lock().unwrap().data.settings.mode;
        apply_mode(app, current.next(), true);
    });
}

/// Shows or hides the companion windows as the state says (fullscreen apps, faded small mode),
/// always without taking focus from the app the user is typing in.
pub fn apply_visibility(app: &AppHandle) {
    for label in [FULL, MINI] {
        if let Some(window) = app.get_webview_window(label) {
            if app.state::<Shared>().lock().unwrap().window_visible(label) {
                winutil::show_no_activate(&window);
            } else {
                winutil::hide(&window);
            }
        }
    }
}

/// `chosen`: the user picked the mode (it is saved); otherwise the app shows it by itself and the
/// saved mode stays.
fn apply_mode(app: &AppHandle, mode: Mode, chosen: bool) {
    {
        let shared = app.state::<Shared>();
        let mut core = shared.lock().unwrap();
        if chosen {
            if core.keep_mode.take().is_some() {
                core.dirty = true;
            }
        } else if core.keep_mode.is_none() && core.data.settings.mode != mode {
            core.keep_mode = Some(core.data.settings.mode);
        }
        if core.data.settings.mode != mode {
            core.data.settings.mode = mode;
            core.dirty = true;
        }
    }
    for label in [FULL, MINI] {
        let wanted = matches!((label, mode), (FULL, Mode::Full) | (MINI, Mode::Mini));
        match app.get_webview_window(label) {
            Some(window) if !wanted => {
                remember_position(app, &window);
                let _ = window.destroy();
            }
            None if wanted => {
                if let Err(err) = build(app, label) {
                    eprintln!("could not open {label} window: {err}");
                }
            }
            _ => {}
        }
    }
    crate::publish_now(app);
}

/// WebView2 flags: Tauri's defaults (the --disable-features list) plus memory savers. A tiny
/// pixel-art canvas needs no GPU, and the network/storage helpers can live in the browser
/// process. Measured: 6 processes / ~146 MB private -> 4 processes / ~77 MB private.
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
    --enable-features=NetworkServiceInProcess2,StorageServiceInProcess \
    --disable-gpu --disable-gpu-compositing --in-process-gpu --renderer-process-limit=1 \
    --disable-extensions --disable-background-networking --disable-component-update";

fn browser_args() -> String {
    if cfg!(debug_assertions)
        && let Ok(args) = std::env::var("ACADEMYTYPER_WEBVIEW_ARGS") {
            return format!("{BROWSER_ARGS} {args}");
        }
    BROWSER_ARGS.to_string()
}

fn build(app: &AppHandle, label: &str) -> tauri::Result<()> {
    let (w, h) = if label == FULL { FULL_SIZE } else { MINI_SIZE };
    let (x, y) = initial_position(app, label, (w, h));
    if label == MINI {
        app.state::<Shared>().lock().unwrap().mini_faded = false;
    }
    let window = window_builder(app, label)
        .title("AcademyTyper")
        .inner_size(w, h)
        .position(x, y)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        // Created visible but without focus: Tauri shows it with SW_SHOWNOACTIVATE only at
        // creation (a later show() would steal focus). The page is transparent until it
        // draws, so there is no flash.
        .focused(false)
        // Small mode never takes focus, even when clicked or dragged.
        .focusable(label == FULL)
        .visible(true)
        .build()?;

    if !app.state::<Shared>().lock().unwrap().window_visible(label) {
        winutil::hide(&window);
    }
    Ok(())
}

/// Saved position if it's still on a connected monitor, otherwise the bottom-right corner of
/// the primary monitor's work area. Returned in logical pixels for the window builder.
fn initial_position(app: &AppHandle, label: &str, (w, h): (f64, f64)) -> (f64, f64) {
    let saved = {
        let shared = app.state::<Shared>();
        let core = shared.lock().unwrap();
        if label == FULL { core.data.windows.full } else { core.data.windows.mini }
    };
    let monitors = app.available_monitors().unwrap_or_default();
    if let Some((x, y)) = saved {
        let home = monitors.iter().find(|m| {
            let (p, s) = (m.position(), m.size());
            // At least the top-left 40 px of the window must be visible.
            x >= p.x - 40 && y >= p.y && x + 40 <= p.x + s.width as i32 && y + 40 <= p.y + s.height as i32
        });
        if let Some(m) = home {
            // Keep the whole window inside the work area (it may have grown since it was saved).
            let scale = m.scale_factor();
            let a = m.work_area();
            let (left, top) = (a.position.x as f64 / scale, a.position.y as f64 / scale);
            let right = left + a.size.width as f64 / scale - w;
            let bottom = top + a.size.height as f64 / scale - h;
            return ((x as f64 / scale).clamp(left, right.max(left)), (y as f64 / scale).clamp(top, bottom.max(top)));
        }
    }
    let Ok(Some(primary)) = app.primary_monitor() else {
        return (100.0, 100.0);
    };
    let scale = primary.scale_factor();
    let area = primary.work_area();
    (
        (area.position.x + area.size.width as i32) as f64 / scale - w - MARGIN,
        (area.position.y + area.size.height as i32) as f64 / scale - h - MARGIN,
    )
}

fn remember_position(app: &AppHandle, window: &WebviewWindow) {
    let Ok(pos) = window.outer_position() else { return };
    let shared = app.state::<Shared>();
    let mut core = shared.lock().unwrap();
    let slot = if window.label() == FULL { &mut core.data.windows.full } else { &mut core.data.windows.mini };
    if *slot != Some((pos.x, pos.y)) {
        *slot = Some((pos.x, pos.y));
        core.dirty = true;
    }
}

static MOVED: OnceLock<Sender<String>> = OnceLock::new();

/// Called on every move event while dragging. After the window has rested for a moment it
/// snaps to nearby screen edges and its position is remembered.
pub fn window_moved(app: &AppHandle, label: &str) {
    let tx = MOVED.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<String>();
        let app = app.clone();
        std::thread::spawn(move || {
            while let Ok(mut last) = rx.recv() {
                loop {
                    match rx.recv_timeout(Duration::from_millis(350)) {
                        Ok(label) => last = label,
                        Err(RecvTimeoutError::Timeout) => break,
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
                if let Some(window) = app.get_webview_window(&last) {
                    snap_to_edges(&window);
                    remember_position(&app, &window);
                }
            }
        });
        tx
    });
    let _ = tx.send(label.to_string());
}

fn snap_to_edges(window: &WebviewWindow) {
    let (Ok(pos), Ok(size), Ok(Some(monitor))) =
        (window.outer_position(), window.outer_size(), window.current_monitor())
    else {
        return;
    };
    let area = monitor.work_area();
    let snap = (SNAP * monitor.scale_factor()) as i32;
    let (left, top) = (area.position.x, area.position.y);
    let right = left + area.size.width as i32 - size.width as i32;
    let bottom = top + area.size.height as i32 - size.height as i32;

    let snap_axis = |v: i32, lo: i32, hi: i32| {
        if (v - lo).abs() <= snap {
            lo
        } else if (v - hi).abs() <= snap {
            hi
        } else {
            v
        }
    };
    let x = snap_axis(pos.x, left, right);
    let y = snap_axis(pos.y, top, bottom);
    if (x, y) != (pos.x, pos.y) {
        let _ = window.set_position(PhysicalPosition::new(x, y));
    }
}
