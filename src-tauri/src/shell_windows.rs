//! Creates the Mistral Shell windows and gives them the right glass material.

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

/// Mica on Windows 11, Acrylic on Windows 10, so both look like the same glass.
pub fn apply_material(window: &WebviewWindow) {
    #[cfg(windows)]
    {
        if crate::system::is_win11() {
            let _ = window_vibrancy::apply_mica(window, Some(true));
        } else {
            // Acrylic lags badly when dragging windows on Windows 10, plain blur does not.
            let _ = window_vibrancy::apply_blur(window, Some((22, 23, 27, 0)));
        }
    }
}

pub fn open_settings(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let built = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("index.html".into()))
        .title("Mistral Shell")
        .inner_size(880.0, 580.0)
        .min_inner_size(760.0, 480.0)
        .decorations(false)
        .transparent(true)
        .resizable(true)
        .center()
        .visible(true)
        .build();
    if let Ok(w) = built {
        apply_material(&w);
        let _ = w.set_focus();
    }
}

/// The dock strip at the bottom of the screen (transparent, click-through outside the pill).
pub fn open_dock(app: &AppHandle) {
    if app.get_webview_window("dock").is_some() {
        crate::dock::layout(app);
        return;
    }
    let built = WebviewWindowBuilder::new(app, "dock", WebviewUrl::App("index.html".into()))
        .title("Mistral Shell Dock")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .visible(false)
        .inner_size(1200.0, 280.0)
        .build();
    if let Ok(w) = built {
        if let Ok(h) = w.hwnd() {
            // Invisible + click-through until the UI reports where the pill is.
            crate::winapi::set_window_region(h.0 as isize, &[]);
        }
        crate::dock::layout(app);
        let _ = w.show();
    }
}

pub fn close_dock(app: &AppHandle) {
    crate::dock::remove_reservation(app);
    if let Some(w) = app.get_webview_window("dock") {
        let _ = w.destroy();
    }
}
