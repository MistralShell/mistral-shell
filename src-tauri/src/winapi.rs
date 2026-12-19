//! Small, safe wrappers around the Windows APIs the shell needs:
//! listing app windows, reading app icons and names, focusing and launching apps.

#![allow(clippy::missing_safety_doc)]

use std::ffi::c_void;
use std::path::Path;
use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows_sys::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, ReleaseDC, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
};
use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYEVENTF_KEYUP, VK_LWIN};
use windows_sys::Win32::UI::Shell::{
    SHAppBarMessage, SHDefExtractIconW, ShellExecuteW, ABE_BOTTOM, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE,
    ABM_SETPOS, APPBARDATA,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, EnumWindows, GetClassNameW, GetCursorPos, GetForegroundWindow, GetIconInfo, GetWindow,
    GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, PostMessageW, SetForegroundWindow, ShowWindow, GWL_EXSTYLE, GW_OWNER, HICON,
    ICONINFO, SW_MINIMIZE, SW_RESTORE, SW_SHOWNORMAL, WM_CLOSE, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// One visible app window, like the ones shown in Alt+Tab.
#[derive(Debug, Clone)]
pub struct AppWindow {
    pub hwnd: isize,
    #[allow(dead_code)] // used by the window switcher (stage 6)
    pub title: String,
    pub exe: String,
}

unsafe fn window_exe(hwnd: HWND) -> Option<(u32, String)> {
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, &mut pid);
    let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if h.is_null() {
        return None;
    }
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
    CloseHandle(h);
    (ok != 0).then(|| (pid, String::from_utf16_lossy(&buf[..len as usize])))
}

unsafe fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

unsafe fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked: u32 = 0;
    let hr = DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED as _,
        &mut cloaked as *mut u32 as *mut c_void,
        std::mem::size_of::<u32>() as u32,
    );
    hr == 0 && cloaked != 0
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let out = &mut *(lparam as *mut Vec<AppWindow>);
    if IsWindowVisible(hwnd) == 0 || is_cloaked(hwnd) {
        return 1;
    }
    let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
    let owner = GetWindow(hwnd, GW_OWNER);
    if ex & WS_EX_TOOLWINDOW != 0 || (!owner.is_null() && ex & WS_EX_APPWINDOW == 0) {
        return 1;
    }
    let len = GetWindowTextLengthW(hwnd);
    if len == 0 {
        return 1;
    }
    let class = class_name(hwnd);
    if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
        return 1;
    }
    let Some((pid, exe)) = window_exe(hwnd) else { return 1 };
    if pid == GetCurrentProcessId() {
        return 1;
    }
    let mut buf = vec![0u16; len as usize + 1];
    let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    out.push(AppWindow {
        hwnd: hwnd as isize,
        title: String::from_utf16_lossy(&buf[..n.max(0) as usize]),
        exe,
    });
    1
}

/// All app windows, top-most (most recently used) first.
pub fn app_windows() -> Vec<AppWindow> {
    let mut out: Vec<AppWindow> = Vec::new();
    unsafe { EnumWindows(Some(enum_proc), &mut out as *mut _ as LPARAM) };
    out
}

pub fn foreground() -> isize {
    unsafe { GetForegroundWindow() as isize }
}

/// Bring a window to the front (restoring it if minimized).
pub fn focus(hwnd: isize) {
    let h = hwnd as HWND;
    unsafe {
        if IsIconic(h) != 0 {
            ShowWindow(h, SW_RESTORE);
        }
        SetForegroundWindow(h);
    }
}

pub fn minimize(hwnd: isize) {
    unsafe { ShowWindow(hwnd as HWND, SW_MINIMIZE) };
}

/// Politely ask a window to close (same as clicking its X).
pub fn close(hwnd: isize) {
    unsafe { PostMessageW(hwnd as HWND, WM_CLOSE, 0, 0) };
}

/// Start a program or open a file/folder.
pub fn launch(path: &str) {
    let verb = wide("open");
    let file = wide(path);
    unsafe {
        ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), std::ptr::null(),
            std::ptr::null(), SW_SHOWNORMAL);
    }
}

/// Press the Windows key (opens the Start menu until our Launchpad exists).
pub fn press_win_key() {
    unsafe {
        keybd_event(VK_LWIN as u8, 0, 0, 0);
        keybd_event(VK_LWIN as u8, 0, KEYEVENTF_KEYUP, 0);
    }
}


/// Nice app name from the exe's version info ("Microsoft Edge" instead of "msedge").
pub fn app_name(exe: &str) -> String {
    let fallback = || {
        Path::new(exe).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
    };
    unsafe {
        let w = wide(exe);
        let size = GetFileVersionInfoSizeW(w.as_ptr(), std::ptr::null_mut());
        if size == 0 {
            return fallback();
        }
        let mut data = vec![0u8; size as usize];
        if GetFileVersionInfoW(w.as_ptr(), 0, size, data.as_mut_ptr() as *mut c_void) == 0 {
            return fallback();
        }
        // Find the first language/codepage pair.
        let mut ptr: *mut c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let q = wide(r"\VarFileInfo\Translation");
        let lang = if VerQueryValueW(data.as_ptr() as *const c_void, q.as_ptr(), &mut ptr, &mut len) != 0 && len >= 4 {
            let pair = std::slice::from_raw_parts(ptr as *const u16, 2);
            format!("{:04x}{:04x}", pair[0], pair[1])
        } else {
            "040904b0".to_string()
        };
        let q = wide(&format!(r"\StringFileInfo\{lang}\FileDescription"));
        if VerQueryValueW(data.as_ptr() as *const c_void, q.as_ptr(), &mut ptr, &mut len) != 0 && len > 1 {
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(ptr as *const u16, len as usize - 1));
            let s = s.trim().to_string();
            if !s.is_empty() {
                return s;
            }
        }
        fallback()
    }
}

/// The app's icon as PNG bytes (RGBA), `size` pixels.
pub fn icon_png(exe: &str, size: u32) -> Option<Vec<u8>> {
    unsafe {
        let w = wide(exe);
        let mut hicon: HICON = std::ptr::null_mut();
        let hr = SHDefExtractIconW(w.as_ptr(), 0, 0, &mut hicon, std::ptr::null_mut(), size);
        if hr != 0 || hicon.is_null() {
            return None;
        }
        let rgba = hicon_rgba(hicon, size);
        DestroyIcon(hicon);
        rgba_png(&rgba?, size)
    }
}

pub fn rgba_png(rgba: &[u8], size: u32) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, size, size);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().ok()?;
        writer.write_image_data(rgba).ok()?;
    }
    Some(out)
}

pub unsafe fn hicon_rgba(hicon: HICON, size: u32) -> Option<Vec<u8>> {
    let mut info: ICONINFO = std::mem::zeroed();
    if GetIconInfo(hicon, &mut info) == 0 {
        return None;
    }
    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = size as i32;
    bmi.bmiHeader.biHeight = -(size as i32); // top-down
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;
    let mut px = vec![0u8; (size * size * 4) as usize];
    let dc = GetDC(std::ptr::null_mut());
    let lines = GetDIBits(dc, info.hbmColor, 0, size, px.as_mut_ptr() as *mut c_void, &mut bmi, DIB_RGB_COLORS);
    ReleaseDC(std::ptr::null_mut(), dc);
    if !info.hbmColor.is_null() {
        DeleteObject(info.hbmColor as _);
    }
    if !info.hbmMask.is_null() {
        DeleteObject(info.hbmMask as _);
    }
    if lines == 0 {
        return None;
    }
    // BGRA -> RGBA; very old icons have no alpha at all, make them opaque.
    let has_alpha = px.chunks_exact(4).any(|c| c[3] != 0);
    for c in px.chunks_exact_mut(4) {
        c.swap(0, 2);
        if !has_alpha {
            c[3] = 255;
        }
    }
    Some(px)
}

/// Reserve space at the bottom of the screen for the dock, so maximized
/// windows stop above it (like the real taskbar does).
pub fn appbar_reserve(hwnd: isize, monitor: RECT, height: i32, top: bool) {
    unsafe {
        let mut abd: APPBARDATA = std::mem::zeroed();
        abd.cbSize = std::mem::size_of::<APPBARDATA>() as u32;
        abd.hWnd = hwnd as HWND;
        abd.uCallbackMessage = 0x8000 + 77; // WM_APP + 77, unused for now
        SHAppBarMessage(ABM_NEW, &mut abd);
        if top {
            abd.uEdge = windows_sys::Win32::UI::Shell::ABE_TOP;
            abd.rc = RECT { left: monitor.left, top: monitor.top, right: monitor.right, bottom: monitor.top + height };
            SHAppBarMessage(ABM_QUERYPOS, &mut abd);
            abd.rc.bottom = abd.rc.top + height;
        } else {
            abd.uEdge = ABE_BOTTOM;
            abd.rc = RECT { left: monitor.left, top: monitor.bottom - height, right: monitor.right, bottom: monitor.bottom };
            SHAppBarMessage(ABM_QUERYPOS, &mut abd);
            abd.rc.top = abd.rc.bottom - height;
        }
        SHAppBarMessage(ABM_SETPOS, &mut abd);
    }
}

pub fn appbar_remove(hwnd: isize) {
    unsafe {
        let mut abd: APPBARDATA = std::mem::zeroed();
        abd.cbSize = std::mem::size_of::<APPBARDATA>() as u32;
        abd.hWnd = hwnd as HWND;
        SHAppBarMessage(ABM_REMOVE, &mut abd);
    }
}

/// Limit where a window exists (drawing + mouse) to a set of rectangles,
/// in physical pixels relative to the window. Outside them, clicks go to the
/// windows underneath. An empty list hides the window completely.
pub fn set_window_region(hwnd: isize, rects: &[(i32, i32, i32, i32)]) {
    use windows_sys::Win32::Graphics::Gdi::{CombineRgn, CreateRectRgn, DeleteObject, SetWindowRgn, RGN_OR};
    unsafe {
        let region = CreateRectRgn(0, 0, 0, 0);
        for &(l, t, r, b) in rects {
            let part = CreateRectRgn(l, t, r, b);
            CombineRgn(region, region, part, RGN_OR);
            DeleteObject(part as _);
        }
        // After this call Windows owns `region`.
        SetWindowRgn(hwnd as HWND, region, 1);
    }
}

pub fn cursor_pos() -> (i32, i32) {
    let mut p = POINT { x: 0, y: 0 };
    unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}

/// The window in front: (hwnd, exe path, class name).
pub fn foreground_info() -> Option<(isize, String, String)> {
    unsafe {
        let h = GetForegroundWindow();
        if h.is_null() {
            return None;
        }
        let exe = window_exe(h).map(|(_, e)| e).unwrap_or_default();
        Some((h as isize, exe, class_name(h)))
    }
}

/// Is this window covering its whole monitor (game, video, presentation)?
pub fn is_fullscreen(hwnd: isize) -> bool {
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    unsafe {
        let h = hwnd as HWND;
        let class = class_name(h);
        if ["Progman", "WorkerW", "Shell_TrayWnd"].contains(&class.as_str()) {
            return false;
        }
        // A normal maximized window is not a full-screen game/video.
        if windows_sys::Win32::UI::WindowsAndMessaging::IsZoomed(h) != 0 {
            return false;
        }
        let mut r: RECT = std::mem::zeroed();
        if windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(h, &mut r) == 0 {
            return false;
        }
        let mon = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(mon, &mut mi) == 0 {
            return false;
        }
        let m = mi.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}

/// Press a key combination, e.g. [VK_LWIN, VK_TAB].
pub fn press_keys(keys: &[u8]) {
    unsafe {
        for &k in keys {
            keybd_event(k, 0, 0, 0);
        }
        for &k in keys.iter().rev() {
            keybd_event(k, 0, KEYEVENTF_KEYUP, 0);
        }
    }
}

pub fn left_button_down() -> bool {
    unsafe { (windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x01) as u16 & 0x8000) != 0 }
}

pub fn lock() {
    unsafe {
        windows_sys::Win32::System::Shutdown::LockWorkStation();
    }
}

/// Primary screen size in physical pixels.
pub fn screen_size() -> (i32, i32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
    unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) }
}
