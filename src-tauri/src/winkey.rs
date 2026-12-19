//! The Windows key opens our Launchpad instead of the Start menu.
//! A low-level keyboard hook watches the key: pressed and released alone →
//! Launchpad; together with another key (Win+E, Win+D…) → Windows as usual.
//! The Start menu is cancelled with the same trick AutoHotkey uses: an unused
//! key is tapped just before Win goes up. Windows removes the hook by itself if
//! the app ever hangs, so the keyboard can never get stuck.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use tauri::AppHandle;
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYEVENTF_KEYUP};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

static ENABLED: AtomicBool = AtomicBool::new(true);
static WIN_DOWN: AtomicBool = AtomicBool::new(false);
static OTHER: AtomicBool = AtomicBool::new(false);
static TX: OnceLock<std::sync::mpsc::Sender<()>> = OnceLock::new();

const VK_LWIN: u32 = 0x5B;
const VK_RWIN: u32 = 0x5C;
/// Unassigned virtual key, used to cancel the Start menu.
const MASK_KEY: u8 = 0xE8;

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::SeqCst);
}

unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let k = &*(lparam as *const KBDLLHOOKSTRUCT);
        let injected = k.flags & LLKHF_INJECTED != 0;
        let is_win = k.vkCode == VK_LWIN || k.vkCode == VK_RWIN;
        let down = wparam as u32 == WM_KEYDOWN || wparam as u32 == WM_SYSKEYDOWN;
        if !injected {
            if is_win && down {
                if !WIN_DOWN.swap(true, Ordering::SeqCst) {
                    OTHER.store(false, Ordering::SeqCst);
                }
            } else if !is_win && down && WIN_DOWN.load(Ordering::SeqCst) {
                OTHER.store(true, Ordering::SeqCst);
            } else if is_win && !down {
                let solo = WIN_DOWN.swap(false, Ordering::SeqCst) && !OTHER.load(Ordering::SeqCst);
                if solo && ENABLED.load(Ordering::SeqCst) {
                    // Tap an unused key so Windows does not open Start on release.
                    keybd_event(MASK_KEY, 0, 0, 0);
                    keybd_event(MASK_KEY, 0, KEYEVENTF_KEYUP, 0);
                    if let Some(tx) = TX.get() {
                        let _ = tx.send(());
                    }
                }
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

pub fn start(app: AppHandle) {
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    let _ = TX.set(tx);
    // Open the Launchpad outside the hook (the hook must return fast).
    std::thread::spawn(move || {
        while rx.recv().is_ok() {
            crate::launcher::toggle(&app, "launchpad");
        }
    });
    // The hook needs its own thread with a message loop.
    std::thread::spawn(|| unsafe {
        let h = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), std::ptr::null_mut(), 0);
        if h.is_null() {
            return;
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        UnhookWindowsHookEx(h);
    });
}
