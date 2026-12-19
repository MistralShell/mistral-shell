//! Launchpad (full-screen app grid) and Spotlight (Alt+Space search) windows.

use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

pub const SPOTLIGHT_SHORTCUT: &str = "alt+space";
const SPOT_W: f64 = 680.0;

fn create(app: &AppHandle, label: &str) -> Option<tauri::WebviewWindow> {
    if let Some(w) = app.get_webview_window(label) {
        return Some(w);
    }
    let b = WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
        .title(if label == "launchpad" { "Mistral Shell Launchpad" } else { "Mistral Shell Spotlight" })
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false);
    let w = b.build().ok()?;
    if label == "launchpad" {
        // Blurred desktop behind the app grid.
        #[cfg(windows)]
        {
            if crate::system::is_win11() {
                let _ = window_vibrancy::apply_acrylic(&w, Some((18, 18, 22, 90)));
            } else {
                let _ = window_vibrancy::apply_blur(&w, Some((18, 18, 22, 60)));
            }
        }
    }
    Some(w)
}

fn place(app: &AppHandle, w: &tauri::WebviewWindow, label: &str) {
    let Ok(Some(mon)) = w.primary_monitor().or_else(|_| app.primary_monitor()) else { return };
    let scale = mon.scale_factor();
    let pos = mon.position();
    let size = mon.size();
    if label == "launchpad" {
        let _ = w.set_position(tauri::PhysicalPosition::new(pos.x, pos.y));
        let _ = w.set_size(tauri::PhysicalSize::new(size.width, size.height));
    } else {
        let width = (SPOT_W * scale) as u32;
        let x = pos.x + (size.width as i32 - width as i32) / 2;
        let y = pos.y + (size.height as f64 * 0.2) as i32;
        let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
        let _ = w.set_size(tauri::PhysicalSize::new(width, (80.0 * scale) as u32));
    }
}

/// Show (or hide, if already showing) a launcher window.
pub fn toggle(app: &AppHandle, label: &'static str) {
    let app = app.clone();
    // Window work must not run on the main thread from a command/shortcut handler.
    tauri::async_runtime::spawn(async move {
        let Some(w) = create(&app, label) else { return };
        if w.is_visible().unwrap_or(false) {
            let _ = app.emit_to(label, "launcher-close", ());
            return;
        }
        let other = if label == "launchpad" { "spotlight" } else { "launchpad" };
        if let Some(o) = app.get_webview_window(other) {
            let _ = o.hide();
        }
        place(&app, &w, label);
        let _ = w.show();
        let _ = w.set_focus();
        let _ = app.emit_to(label, "launcher-open", ());
    });
}

pub fn hide_all(app: &AppHandle) {
    for l in ["launchpad", "spotlight"] {
        if let Some(w) = app.get_webview_window(l) {
            let _ = w.hide();
        }
    }
}

#[tauri::command]
pub async fn launcher_toggle(kind: String, app: AppHandle) {
    toggle(&app, if kind == "spotlight" { "spotlight" } else { "launchpad" });
}

#[tauri::command]
pub async fn launcher_hide(window: tauri::WebviewWindow) {
    let _ = window.hide();
}

/// Spotlight grows with its results.
#[tauri::command]
pub async fn spotlight_resize(height: f64, window: tauri::WebviewWindow) {
    let scale = window.scale_factor().unwrap_or(1.0);
    let _ = window.set_size(tauri::PhysicalSize::new((SPOT_W * scale) as u32, (height.clamp(60.0, 640.0) * scale) as u32));
}
