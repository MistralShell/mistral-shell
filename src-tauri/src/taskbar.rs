//! Hides / restores the original Windows taskbar.
//!
//! Safety first: we never touch system files. We only hide the taskbar windows
//! and switch the taskbar to auto-hide so apps can use the full screen.
//! The original auto-hide state is saved to disk BEFORE anything changes, so even
//! after a crash the next start (or `mistral-shell.exe --restore`) puts it back.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

static HIDDEN: AtomicBool = AtomicBool::new(false);
static WATCHDOG_STARTED: AtomicBool = AtomicBool::new(false);

#[derive(Serialize, Deserialize)]
struct SavedState {
    original_autohide: bool,
}

fn state_file() -> PathBuf {
    crate::paths::data_dir().join("taskbar-backup.json")
}

#[cfg(windows)]
mod win {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::Shell::{
        SHAppBarMessage, ABM_GETSTATE, ABM_SETSTATE, ABS_ALWAYSONTOP, ABS_AUTOHIDE, APPBARDATA,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, FindWindowW, IsWindowVisible, ShowWindow, SW_HIDE, SW_SHOWNA,
    };

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn primary() -> HWND {
        let class = wide("Shell_TrayWnd");
        unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) }
    }

    /// The main taskbar plus the taskbars on other monitors.
    pub fn all_taskbars() -> Vec<HWND> {
        let mut out = Vec::new();
        let p = primary();
        if !p.is_null() {
            out.push(p);
        }
        let class = wide("Shell_SecondaryTrayWnd");
        let mut prev: HWND = std::ptr::null_mut();
        loop {
            let h = unsafe {
                FindWindowExW(std::ptr::null_mut(), prev, class.as_ptr(), std::ptr::null())
            };
            if h.is_null() {
                break;
            }
            out.push(h);
            prev = h;
        }
        out
    }

    fn appbar_data() -> APPBARDATA {
        let mut abd: APPBARDATA = unsafe { std::mem::zeroed() };
        abd.cbSize = std::mem::size_of::<APPBARDATA>() as u32;
        abd.hWnd = primary();
        abd
    }

    pub fn get_autohide() -> bool {
        let mut abd = appbar_data();
        let state = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut abd) } as u32;
        state & ABS_AUTOHIDE != 0
    }

    pub fn set_autohide(on: bool) {
        let mut abd = appbar_data();
        abd.lParam = if on { ABS_AUTOHIDE } else { ABS_ALWAYSONTOP } as isize;
        unsafe { SHAppBarMessage(ABM_SETSTATE, &mut abd) };
    }

    pub fn hide_all() {
        for h in all_taskbars() {
            unsafe {
                if IsWindowVisible(h) != 0 {
                    ShowWindow(h, SW_HIDE);
                }
            }
        }
    }

    pub fn show_all() {
        for h in all_taskbars() {
            unsafe {
                ShowWindow(h, SW_SHOWNA);
            }
        }
    }
}

#[cfg(not(windows))]
mod win {
    pub fn get_autohide() -> bool { false }
    pub fn set_autohide(_: bool) {}
    pub fn hide_all() {}
    pub fn show_all() {}
}

pub fn is_hidden() -> bool {
    HIDDEN.load(Ordering::SeqCst)
}

/// Hide the Windows taskbar.
pub fn hide() {
    if !state_file().exists() {
        let saved = SavedState { original_autohide: win::get_autohide() };
        if let Ok(text) = serde_json::to_string(&saved) {
            let _ = std::fs::write(state_file(), text);
        }
    }
    win::set_autohide(true);
    win::hide_all();
    HIDDEN.store(true, Ordering::SeqCst);
    start_watchdog();
}

/// Put the Windows taskbar back exactly how it was.
pub fn restore() {
    HIDDEN.store(false, Ordering::SeqCst);
    let original = std::fs::read_to_string(state_file())
        .ok()
        .and_then(|t| serde_json::from_str::<SavedState>(&t).ok())
        .map(|s| s.original_autohide)
        .unwrap_or(false);
    win::set_autohide(original);
    win::show_all();
    let _ = std::fs::remove_file(state_file());
}

/// Called on every start: if a backup file is left over (crash, killed process),
/// restore the taskbar before doing anything else.
pub fn recover_if_needed() {
    if state_file().exists() {
        restore();
    }
}

/// Explorer sometimes shows the taskbar again (Win key, explorer restart, new monitor).
/// While hidden, re-hide it every few hundred milliseconds. Costs almost nothing.
fn start_watchdog() {
    if WATCHDOG_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| loop {
        std::thread::sleep(Duration::from_millis(400));
        if HIDDEN.load(Ordering::SeqCst) {
            win::hide_all();
        }
    });
}
