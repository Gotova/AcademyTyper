//! Is the keyboard focus in a place where text is written?
//!
//! Words only count when they go into a text field: an edit box, a document, a chat box or a
//! web page's input. Keys pressed in a game, on the desktop or on a web page outside a field
//! don't count.
//!
//! Two signs, either is enough: the app shows a text cursor (a Windows caret, which classic edit
//! boxes, Notepad++ and consoles set), or Windows UI Automation (the interface screen readers use)
//! says the focused element takes text, which covers browsers, Word and modern apps. Only the kind
//! of element, whether it is read-only and whether it is a password field are asked, never its
//! content.
//!
//! Password fields never count: nothing typed into them reaches the word count or the key totals.

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{GUITHREADINFO, GetForegroundWindow, GetGUIThreadInfo, GetWindowThreadProcessId};

/// How long UI Automation may wait for an app that doesn't answer.
const TIMEOUT_MS: u32 = 400;

/// One UI Automation client, for the thread that made it.
pub struct Focus {
    uia: IUIAutomation,
}

impl Focus {
    /// Starts COM on this thread and connects to UI Automation; None if that fails (then every
    /// word counts, as before).
    pub fn new() -> Option<Self> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
                .or_else(|_| CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER))
                .ok()?;
            if let Ok(uia2) = windows::core::Interface::cast::<IUIAutomation2>(&uia) {
                let _ = uia2.SetConnectionTimeout(TIMEOUT_MS);
                let _ = uia2.SetTransactionTimeout(TIMEOUT_MS);
            }
            Some(Self { uia })
        }
    }

    /// Whether the focus is in a text field (and not a password field). None when it can't be
    /// told (an app that doesn't answer, no focus at all): then the word counts.
    pub fn in_text_field(&self) -> Option<bool> {
        // Asked first, even when there is a caret: password boxes show one too.
        let facts = self.focused();
        if facts.is_some_and(|f| f.password) {
            return Some(false);
        }
        if has_caret() {
            return Some(true);
        }
        Some(facts?.takes_text())
    }

    fn focused(&self) -> Option<Facts> {
        let element = unsafe { self.uia.GetFocusedElement() }.ok()?;
        Facts::of(&element)
    }
}

/// The app in the foreground shows a text cursor.
fn has_caret() -> bool {
    unsafe {
        let thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
        if thread == 0 {
            return false;
        }
        let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        GetGUIThreadInfo(thread, &mut info).is_ok() && !info.hwndCaret.is_invalid()
    }
}

/// What UI Automation says about an element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Facts {
    pub control: i32,
    /// Has the Value pattern: whether it is read-only.
    pub value_read_only: Option<bool>,
    pub text_pattern: bool,
    pub text_edit_pattern: bool,
    /// A password field (UI Automation's IsPassword).
    pub password: bool,
}

impl Facts {
    fn of(element: &IUIAutomationElement) -> Option<Self> {
        unsafe {
            let control = element.CurrentControlType().ok()?.0;
            let value_read_only = element
                .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
                .ok()
                .and_then(|v| v.CurrentIsReadOnly().ok())
                .map(|b| b.as_bool());
            let text_pattern = element.GetCurrentPattern(UIA_TextPatternId).is_ok();
            let text_edit_pattern = element.GetCurrentPattern(UIA_TextEditPatternId).is_ok();
            let password = element.CurrentIsPassword().is_ok_and(|b| b.as_bool());
            Some(Self { control, value_read_only, text_pattern, text_edit_pattern, password })
        }
    }

    /// Never in password fields or when read-only (a web page outside a field is a read-only
    /// document that still offers text editing). Edit boxes always; documents when writable or
    /// editable; anything else (contenteditable areas, custom editors, terminals) when it offers
    /// text editing.
    pub fn takes_text(&self) -> bool {
        if self.password || self.value_read_only == Some(true) {
            return false;
        }
        let writable = self.value_read_only == Some(false);
        let control = UIA_CONTROLTYPE_ID(self.control);
        if control == UIA_EditControlTypeId {
            self.value_read_only != Some(true)
        } else if control == UIA_DocumentControlTypeId {
            writable || self.text_edit_pattern
        } else {
            self.text_edit_pattern || (writable && self.text_pattern)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(control: UIA_CONTROLTYPE_ID, value_read_only: Option<bool>, text: bool, edit: bool) -> Facts {
        Facts { control: control.0, value_read_only, text_pattern: text, text_edit_pattern: edit, password: false }
    }

    #[test]
    fn password_fields_never_take_text() {
        let pw = Facts { password: true, ..facts(UIA_EditControlTypeId, Some(false), true, false) };
        assert!(!pw.takes_text());
    }

    /// A real Windows edit box, with and without ES_PASSWORD, as UI Automation reports it.
    #[test]
    fn real_password_box_is_recognised() {
        use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WS_POPUP};
        use windows::core::w;
        const ES_PASSWORD: u32 = 0x20;
        let focus = Focus::new().unwrap();
        for password in [false, true] {
            let style = WS_POPUP | WINDOW_STYLE(if password { ES_PASSWORD } else { 0 });
            let hwnd = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("EDIT"), w!(""), style, 0, 0, 100, 20, None, None, None, None) }.unwrap();
            let element = unsafe { focus.uia.ElementFromHandle(hwnd) }.unwrap();
            let f = Facts::of(&element).unwrap();
            unsafe { DestroyWindow(hwnd) }.unwrap();
            assert_eq!(f.password, password, "{f:?}");
            assert_eq!(f.takes_text(), !password, "{f:?}");
        }
    }

    #[test]
    fn what_takes_text() {
        assert!(facts(UIA_EditControlTypeId, Some(false), true, false).takes_text());
        assert!(facts(UIA_EditControlTypeId, None, false, false).takes_text());
        assert!(!facts(UIA_EditControlTypeId, Some(true), true, false).takes_text());
        // A web page outside any field (Edge reports it like this).
        assert!(!facts(UIA_DocumentControlTypeId, Some(true), true, true).takes_text());
        // A contenteditable area in a browser.
        assert!(facts(UIA_GroupControlTypeId, None, true, true).takes_text());
        assert!(!facts(UIA_DocumentControlTypeId, None, true, false).takes_text());
        assert!(facts(UIA_DocumentControlTypeId, None, true, true).takes_text());
        // A game window, a list, a button.
        assert!(!facts(UIA_PaneControlTypeId, None, false, false).takes_text());
        assert!(!facts(UIA_ListControlTypeId, None, false, false).takes_text());
        assert!(!facts(UIA_ButtonControlTypeId, None, false, false).takes_text());
        assert!(facts(UIA_CustomControlTypeId, None, true, true).takes_text());
    }

    /// Lists the focusable elements of a window and how they are judged:
    /// `FOCUS_DUMP="Notepad" cargo test dump_window -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn dump_window() {
        let title = std::env::var("FOCUS_DUMP").unwrap_or_default();
        let focus = Focus::new().unwrap();
        unsafe {
            let all = focus.uia.CreateTrueCondition().unwrap();
            let root = focus.uia.GetRootElement().unwrap();
            let windows = root.FindAll(TreeScope_Children, &all).unwrap();
            for i in 0..windows.Length().unwrap() {
                let w = windows.GetElement(i).unwrap();
                let name = w.CurrentName().map(|b| b.to_string()).unwrap_or_default();
                if title.is_empty() || !name.contains(&title) {
                    continue;
                }
                println!("== window {name:?}");
                let items = w.FindAll(TreeScope_Subtree, &all).unwrap();
                for j in 0..items.Length().unwrap().min(400) {
                    let e = items.GetElement(j).unwrap();
                    if !e.CurrentIsKeyboardFocusable().map(|b| b.as_bool()).unwrap_or(false) {
                        continue;
                    }
                    let Some(f) = Facts::of(&e) else { continue };
                    let class = e.CurrentClassName().map(|b| b.to_string()).unwrap_or_default();
                    let fw = e.CurrentFrameworkId().map(|b| b.to_string()).unwrap_or_default();
                    let label: String = e.CurrentName().map(|b| b.to_string()).unwrap_or_default().chars().take(30).collect();
                    println!("{:5} {:?} class={class:?} fw={fw:?} name={label:?} -> {}", f.control, f, f.takes_text());
                }
            }
            if let Some(t) = focus.in_text_field() {
                println!("focused element takes text: {t}");
            }
        }
    }

    /// Prints what the focus check sees, twice a second for FOCUS_PROBE seconds (default 20):
    /// `cargo test probe_focus -- --ignored --nocapture`, then click around in other apps.
    #[test]
    #[ignore]
    fn probe_focus() {
        let secs: u64 = std::env::var("FOCUS_PROBE").ok().and_then(|s| s.parse().ok()).unwrap_or(20);
        let focus = Focus::new().unwrap();
        let mut last = String::new();
        for _ in 0..secs * 2 {
            let title = unsafe {
                let mut buf = [0u16; 80];
                let n = windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(GetForegroundWindow(), &mut buf);
                String::from_utf16_lossy(&buf[..n as usize])
            };
            let line = format!("{title:?}: caret={} uia={:?} -> {:?}", has_caret(), focus.focused(), focus.in_text_field());
            if line != last {
                println!("{line}");
                last = line;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    }
}
