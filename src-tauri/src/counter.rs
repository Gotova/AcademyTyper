//! Global keyboard hook and word detection.
//!
//! The hook callback only forwards (virtual key, up/down) to a worker thread and returns
//! immediately. Nothing typed is ever stored: the worker keeps a few counters for the word
//! currently being typed and throws the keys away. For the keyboard heatmap it also adds one to
//! a per-key total (by physical key), which keeps no order and so can't rebuild any text.

use crate::state::{Shared, day_key};
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyboardLayout, MAPVK_VK_TO_CHAR, MAPVK_VSC_TO_VK_EX, MapVirtualKeyExW, VK_CONTROL, VK_LWIN,
    VK_MENU, VK_RWIN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, HC_ACTION,
    KBDLLHOOKSTRUCT, LLKHF_EXTENDED, LLKHF_INJECTED, MSG, SetWindowsHookExW, WH_KEYBOARD_LL, WM_KEYDOWN,
    WM_SYSKEYDOWN,
};

/// How often counted words are pushed to the windows and the tray.
const FLUSH_EVERY: Duration = Duration::from_millis(150);
/// When nothing is happening: how often to check for a new day and a pending autosave.
const IDLE_CHECK: Duration = Duration::from_secs(20);
/// A key held longer than this counts as pressed again (also recovers from a missed key-up).
const REPEAT_RESET: Duration = Duration::from_millis(1500);

#[derive(Clone, Copy)]
struct RawKey {
    vk: u32,
    /// Physical key: scan code, plus 0x100 for extended keys.
    scan: u16,
    down: bool,
}

static SENDER: OnceLock<Sender<RawKey>> = OnceLock::new();
/// Debug builds only: count software-generated keys too, so automated tests can type.
static COUNT_INJECTED: AtomicBool = AtomicBool::new(false);

pub fn start(app: AppHandle, shared: Shared) {
    if cfg!(debug_assertions) && std::env::var_os("ACADEMYTYPER_COUNT_INJECTED").is_some() {
        COUNT_INJECTED.store(true, Ordering::Relaxed);
    }
    let (tx, rx) = mpsc::channel();
    let _ = SENDER.set(tx);
    std::thread::Builder::new()
        .name("keyboard-hook".into())
        .spawn(hook_thread)
        .expect("could not start keyboard hook thread");
    std::thread::Builder::new()
        .name("word-counter".into())
        .spawn(move || worker(app, shared, rx))
        .expect("could not start word counter thread");
}

fn hook_thread() {
    unsafe {
        let module = GetModuleHandleW(None).ok().map(|m| HINSTANCE(m.0));
        if let Err(err) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), module, 0) {
            eprintln!("could not install keyboard hook: {err}");
            return;
        }
        // Low-level hooks are called through this thread's message loop.
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {}
    }
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: for WH_KEYBOARD_LL with HC_ACTION, lparam points to a KBDLLHOOKSTRUCT.
        let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        // Ignore keys sent by software (macros, auto-typers).
        if info.flags.0 & LLKHF_INJECTED.0 == 0 || COUNT_INJECTED.load(Ordering::Relaxed) {
            let msg = wparam.0 as u32;
            let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            if let Some(tx) = SENDER.get() {
                let ext = if info.flags.0 & LLKHF_EXTENDED.0 != 0 { 0x100 } else { 0 };
                let scan = (info.scanCode & 0xFF) as u16 | ext;
                let _ = tx.send(RawKey { vk: info.vkCode, scan, down });
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn worker(app: AppHandle, shared: Shared, rx: Receiver<RawKey>) {
    let mut keys = KeyTracker::default();
    let mut detector = WordDetector::default();
    let mut pending = 0u32;
    let mut presses: HashMap<u16, u32> = HashMap::new();
    let mut typed = false;
    let mut last_flush = Instant::now();
    let mut last_day = String::new();

    loop {
        // While words are pending, wake up in time to flush them. Otherwise sleep until the
        // next key, waking only now and then to notice the day rolling over and to autosave.
        let busy = pending > 0 || typed || !presses.is_empty();
        let wait = if busy { FLUSH_EVERY.saturating_sub(last_flush.elapsed()) } else { IDLE_CHECK };
        let timed_out = match rx.recv_timeout(wait) {
            Ok(key) => {
                if let Some(class) = keys.process(key) {
                    if matches!(class, KeyClass::Letter(_)) {
                        typed = true;
                    }
                    if class != KeyClass::Ignore {
                        *presses.entry(key.scan).or_insert(0) += 1;
                    }
                    if detector.feed(class) {
                        pending += 1;
                    }
                }
                false
            }
            Err(RecvTimeoutError::Timeout) => true,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        let busy = pending > 0 || typed || !presses.is_empty();
        if timed_out || (busy && last_flush.elapsed() >= FLUSH_EVERY) {
            last_flush = Instant::now();
            flush(&app, &shared, &mut pending, &mut presses, &mut typed, &mut last_day);
        }
    }
}

fn flush(
    app: &AppHandle,
    shared: &Shared,
    pending: &mut u32,
    presses: &mut HashMap<u16, u32>,
    typed: &mut bool,
    last_day: &mut String,
) {
    let mut finished = None;
    let ritual_end;
    let snapshot = {
        let mut core = shared.lock().unwrap();
        let day = day_key(core.data.settings.day_rollover_hour);
        let day_changed = day != *last_day;
        if day_changed {
            *last_day = day;
        }
        let paused = core.counting_paused();
        if !paused && *pending > 0 {
            finished = core.add_words(*pending);
        }
        if !paused && !presses.is_empty() {
            let keys = &mut core.data.mine().keys;
            for (scan, n) in presses.iter() {
                *keys.entry(*scan).or_insert(0) += *n as u64;
            }
            core.dirty = true;
        }
        presses.clear();
        // Checked on every flush, including the idle wake-ups every 20 s.
        ritual_end = core.data.game().check_ritual(crate::game::unix_now());
        if ritual_end.is_some() {
            core.dirty = true;
        }
        if *pending == 0 && !*typed && !day_changed && ritual_end.is_none() {
            None
        } else {
            let snap = core.snapshot(*typed && !paused);
            *pending = 0;
            *typed = false;
            Some(snap)
        }
    };
    if let Some(snap) = snapshot {
        crate::publish(app, &snap);
    }
    if let Some(done) = finished {
        let _ = app.emit("assignmentFinished", done);
    }
    if let Some(end) = ritual_end {
        let _ = app.emit("ritualEnded", end);
    }
    crate::state::persist(shared, false);
}

/// Filters auto-repeat and shortcuts, then classifies the key.
struct KeyTracker {
    down_since: [Option<Instant>; 256],
}

impl Default for KeyTracker {
    fn default() -> Self {
        Self { down_since: [None; 256] }
    }
}

impl KeyTracker {
    fn process(&mut self, key: RawKey) -> Option<KeyClass> {
        let vk = (key.vk & 0xFF) as usize;
        if !key.down {
            self.down_since[vk] = None;
            return None;
        }
        let now = Instant::now();
        if let Some(since) = self.down_since[vk]
            && now.duration_since(since) < REPEAT_RESET {
                return None; // auto-repeat while held
            }
        self.down_since[vk] = Some(now);
        if is_modifier(vk as u32) || shortcut_modifier_held() {
            return None;
        }
        Some(classify(vk as u32))
    }
}

fn is_modifier(vk: u32) -> bool {
    matches!(vk, 0x10..=0x12 | 0x14 | 0x5B | 0x5C | 0xA0..=0xA5)
}

/// Ctrl, Alt or Win held: the key is a shortcut, not typing.
fn shortcut_modifier_held() -> bool {
    let held = |vk: u16| unsafe { GetAsyncKeyState(vk as i32) as u16 & 0x8000 != 0 };
    held(VK_CONTROL.0) || held(VK_MENU.0) || held(VK_LWIN.0) || held(VK_RWIN.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyClass {
    /// A letter (lowercased), part of a word.
    Letter(char),
    /// Part of a word but not a letter (digits).
    WordChar,
    /// Neither ends nor extends a word (apostrophes, hyphens, dead keys).
    Joiner,
    /// Ends the current word (space, enter, punctuation, navigation).
    Terminator,
    Backspace,
    Ignore,
}

fn classify(vk: u32) -> KeyClass {
    match vk {
        0x20 | 0x0D | 0x09 => KeyClass::Terminator, // space, enter, tab
        0x08 => KeyClass::Backspace,
        0x1B | 0x21..=0x28 | 0x2E => KeyClass::Terminator, // esc, page/home/end/arrows, delete
        0x60..=0x69 => KeyClass::WordChar,                // numpad digits
        0x6A..=0x6F => KeyClass::Terminator,              // numpad operators
        0x70..=0x87 => KeyClass::Ignore,                  // F1-F24
        _ => {
            // Map with the keyboard layout of the app being typed into.
            let mapped = unsafe {
                let thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
                MapVirtualKeyExW(vk, MAPVK_VK_TO_CHAR, Some(GetKeyboardLayout(thread)))
            };
            classify_char(mapped)
        }
    }
}

/// What a physical key (scan code, +0x100 if extended) shows on the current keyboard layout.
pub fn key_label(scan: u16) -> String {
    let named = match scan {
        0x0E => Some("BACKSPACE"), 0x0F => Some("TAB"), 0x1C => Some("ENTER"), 0x11C => Some("ENTER"),
        0x39 => Some("SPACE"), 0x01 => Some("ESC"), 0x153 => Some("DELETE"), 0x14B => Some("LEFT"),
        0x14D => Some("RIGHT"), 0x148 => Some("UP"), 0x150 => Some("DOWN"), 0x147 => Some("HOME"),
        0x14F => Some("END"), 0x149 => Some("PAGE UP"), 0x151 => Some("PAGE DOWN"), 0x152 => Some("INSERT"),
        _ => None,
    };
    if let Some(n) = named {
        return n.into();
    }
    unsafe {
        let layout = GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None));
        let sc = (scan & 0xFF) as u32 | if scan & 0x100 != 0 { 0xE000 } else { 0 };
        let vk = MapVirtualKeyExW(sc, MAPVK_VSC_TO_VK_EX, Some(layout));
        let ch = MapVirtualKeyExW(vk, MAPVK_VK_TO_CHAR, Some(layout)) & 0xFFFF;
        match char::from_u32(ch) {
            // Keep letters like ß that have no single-letter uppercase.
            Some(c) if ch != 0 && !c.is_control() => {
                let up: String = c.to_uppercase().collect();
                if up.chars().count() == 1 { up } else { c.to_string() }
            }
            _ => format!("KEY {scan:X}"),
        }
    }
}

/// Classifies a `MapVirtualKeyExW(MAPVK_VK_TO_CHAR)` result (top bit set = dead key).
pub fn classify_char(mapped: u32) -> KeyClass {
    if mapped == 0 {
        return KeyClass::Ignore;
    }
    if mapped & 0x8000_0000 != 0 {
        return KeyClass::Joiner;
    }
    match char::from_u32(mapped & 0xFFFF) {
        Some(c) if c.is_alphabetic() => KeyClass::Letter(c.to_lowercase().next().unwrap_or(c)),
        Some(c) if c.is_numeric() => KeyClass::WordChar,
        Some('\'' | '-' | '\u{2019}' | '\u{b4}' | '`') => KeyClass::Joiner,
        Some(c) if c.is_control() => KeyClass::Ignore,
        Some(_) => KeyClass::Terminator,
        None => KeyClass::Ignore,
    }
}

/// Tracks the word being typed. A word is 2+ letters ended by a terminator, and not just one
/// repeated letter ("aaaa").
#[derive(Default)]
pub struct WordDetector {
    letters: u32,
    first: Option<char>,
    all_same: bool,
}

impl WordDetector {
    /// Returns true when a word was completed.
    pub fn feed(&mut self, class: KeyClass) -> bool {
        match class {
            KeyClass::Letter(c) => {
                match self.first {
                    None => {
                        self.first = Some(c);
                        self.all_same = true;
                    }
                    Some(first) if first != c => self.all_same = false,
                    Some(_) => {}
                }
                self.letters += 1;
                false
            }
            KeyClass::WordChar => {
                self.all_same = false;
                false
            }
            KeyClass::Backspace => {
                self.letters = self.letters.saturating_sub(1);
                if self.letters == 0 {
                    self.reset();
                }
                false
            }
            KeyClass::Terminator => {
                let counted = self.letters >= 2 && !self.all_same;
                self.reset();
                counted
            }
            KeyClass::Joiner | KeyClass::Ignore => false,
        }
    }

    fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(text: &str) -> u32 {
        let mut d = WordDetector::default();
        let mut words = 0;
        for c in text.chars() {
            let class = match c {
                '<' => KeyClass::Backspace,
                ' ' | '\n' => KeyClass::Terminator,
                c => classify_char(c as u32),
            };
            if d.feed(class) {
                words += 1;
            }
        }
        words
    }

    #[test]
    fn counts_plain_words() {
        assert_eq!(count("the quick brown fox "), 4);
    }

    #[test]
    fn punctuation_ends_words() {
        assert_eq!(count("hello,world."), 2);
    }

    #[test]
    fn single_letters_do_not_count() {
        assert_eq!(count("a b c i "), 0);
    }

    #[test]
    fn repeated_letter_spam_does_not_count() {
        assert_eq!(count("aaaa zzzzzz "), 0);
    }

    #[test]
    fn umlauts_and_apostrophes_stay_in_word() {
        assert_eq!(count("über don't well-known "), 3);
    }

    #[test]
    fn backspace_corrects_inside_a_word() {
        assert_eq!(count("teh<<he "), 1);
        assert_eq!(count("ab<< "), 0);
    }

    #[test]
    fn digits_alone_are_not_words() {
        assert_eq!(count("2026 covid19 "), 1);
    }

    #[test]
    fn dead_keys_are_joiners() {
        assert_eq!(classify_char(0x8000_005E), KeyClass::Joiner);
    }
}
