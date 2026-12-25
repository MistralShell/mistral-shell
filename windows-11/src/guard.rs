//! Safety net: a second, tiny copy of the program (`--guard <pid>`). It owns the taskbar shortcut, so the shortcut works
//! even when the main program hangs, and it brings the Windows taskbar back if the main program dies.
use crate::base::*;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const KEYS: &str = "Ctrl + Win + Z";
/// Registered by the main program itself.
pub const MIC: &str = "Ctrl + Win + X";
pub fn spawn() { if let Ok(e) = std::env::current_exe() { let _ = std::process::Command::new(e).args(["--guard", &std::process::id().to_string()]).spawn(); } }
pub fn run(pid: u32) {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return };
        if let Err(e) = RegisterHotKey(None, 1, MOD_CONTROL | MOD_WIN | MOD_NOREPEAT, b'Z' as u32) { log(&format!("shortcut {KEYS}: {e}")); }
        loop {
            if MsgWaitForMultipleObjectsEx(Some(&[p]), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE) == WAIT_OBJECT_0 { break; }
            let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { if m.message == WM_HOTKEY { toggle(); } }
        }
        let mut code = 0u32; let _ = GetExitCodeProcess(p, &mut code); if code == 0 { return; }
        // crashed or killed: nobody else is left to do this (unless it was already started again)
        std::thread::sleep(std::time::Duration::from_millis(300)); if FindWindowW(w!("MistralShellHost"), None).is_ok_and(|h| !h.is_invalid()) { return; }
        com_guard(); taskbar(true); crate::fx::system_anim(true); log(&format!("the main program ended unexpectedly ({code:#x}), Windows taskbar restored"));
    }
}
fn com_guard() { crate::sys::com_mta(); crate::sys::quiet(false); }
unsafe fn toggle() {
    unsafe {
        if let Ok(h) = FindWindowW(w!("MistralShellHost"), None) { if SendMessageTimeoutW(h, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 700, None).0 != 0 && PostMessageW(Some(h), crate::CMD, WPARAM(15), LPARAM(0)).is_ok() { return; } }
        // the main program does not answer: do it directly
        let on = FindWindowW(w!("Shell_TrayWnd"), None).is_ok_and(|t| IsWindowVisible(t).as_bool()); taskbar(!on);
    }
}
