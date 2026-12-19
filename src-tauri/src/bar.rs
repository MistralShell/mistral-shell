//! macOS-style menu bar at the top of the screen, and desktop widgets window.

use crate::{winapi, AppState};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

pub const BAR_H: f64 = 30.0;
/// The bar window is taller than the bar so its menus fit; outside the
/// bar and open menus it is click-through (window region).
const BAR_WINDOW_H: f64 = 420.0;

fn build(app: &AppHandle, label: &str, bottom: bool) -> Option<tauri::WebviewWindow> {
    if let Some(w) = app.get_webview_window(label) {
        return Some(w);
    }
    let mut b = WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
        .title(if label == "bar" { "Mistral Shell Bar" } else { "Mistral Shell Widgets" })
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .visible(false);
    b = if bottom { b.always_on_bottom(true) } else { b.always_on_top(true) };
    let w = b.build().ok()?;
    // Nothing is clickable until the page reports its shapes.
    if let Ok(h) = w.hwnd() {
        winapi::set_window_region(h.0 as isize, &[]);
    }
    Some(w)
}

pub fn layout_bar(app: &AppHandle) {
    let Some(w) = app.get_webview_window("bar") else { return };
    let Ok(Some(mon)) = w.primary_monitor() else { return };
    let scale = mon.scale_factor();
    let (p, s) = (mon.position(), mon.size());
    let _ = w.set_position(PhysicalPosition::new(p.x, p.y));
    let _ = w.set_size(PhysicalSize::new(s.width, (BAR_WINDOW_H * scale) as u32));
    let reserve = app.state::<AppState>().settings.lock().unwrap().bar_reserve;
    if let Ok(h) = w.hwnd() {
        let hwnd = h.0 as isize;
        if reserve {
            let rect = windows_sys::Win32::Foundation::RECT {
                left: p.x,
                top: p.y,
                right: p.x + s.width as i32,
                bottom: p.y + s.height as i32,
            };
            winapi::appbar_reserve(hwnd, rect, (BAR_H * scale) as i32, true);
        } else {
            winapi::appbar_remove(hwnd);
        }
    }
}

pub fn open_bar(app: &AppHandle) {
    if build(app, "bar", false).is_some() {
        layout_bar(app);
        if let Some(w) = app.get_webview_window("bar") {
            let _ = w.show();
        }
    }
}

pub fn close_bar(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("bar") {
        if let Ok(h) = w.hwnd() {
            winapi::appbar_remove(h.0 as isize);
        }
        let _ = w.close();
    }
}

pub fn open_desk(app: &AppHandle) {
    let Some(w) = build(app, "desk", true) else { return };
    if let Ok(Some(mon)) = w.primary_monitor() {
        let wa = mon.work_area();
        let _ = w.set_position(PhysicalPosition::new(wa.position.x, wa.position.y));
        let _ = w.set_size(PhysicalSize::new(wa.size.width, wa.size.height));
    }
    let _ = w.show();
}

pub fn close_desk(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("desk") {
        let _ = w.close();
    }
}

/// Make only these rectangles (CSS px of the calling window) clickable/visible.
#[tauri::command]
pub fn set_region(rects: Vec<crate::dock::HitRect>, pad: f64, window: tauri::WebviewWindow) {
    let scale = window.scale_factor().unwrap_or(1.0);
    let out: Vec<(i32, i32, i32, i32)> = rects
        .iter()
        .map(|r| {
            (
                ((r.x - pad) * scale).floor() as i32,
                // The very top pixel row of a transparent window can show a light line.
                (((r.y - pad) * scale).floor() as i32).max(1),
                ((r.x + r.w + pad) * scale).ceil() as i32,
                ((r.y + r.h + pad) * scale).ceil() as i32,
            )
        })
        .collect();
    if let Ok(h) = window.hwnd() {
        winapi::set_window_region(h.0 as isize, &out);
    }
}

/// Save desktop widgets (positions, notes, to-dos…) without notifying windows.
#[tauri::command]
pub fn desk_save(widgets: Vec<serde_json::Value>, state: tauri::State<AppState>) {
    let mut s = state.settings.lock().unwrap();
    s.desk_widgets = widgets;
    s.save();
}

/// Name of the app in front, for the bar.
#[tauri::command]
pub fn power(action: String) {
    match action.as_str() {
        "lock" => winapi::lock(),
        "sleep" => unsafe {
            windows_sys::Win32::System::Power::SetSuspendState(0, 0, 0);
        },
        "restart" | "shutdown" => {
            use std::os::windows::process::CommandExt;
            let flag = if action == "restart" { "/r" } else { "/s" };
            let _ = std::process::Command::new("shutdown").args([flag, "/t", "0"]).creation_flags(0x0800_0000).spawn();
        }
        _ => {}
    }
}
