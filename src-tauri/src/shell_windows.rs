//! Creates the Mistral Shell windows and gives them the right glass material.

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

/// Mica on Windows 11, Acrylic on Windows 10, so both look like the same glass.
pub fn apply_material(window: &WebviewWindow) {
    #[cfg(windows)]
    {
        if crate::system::is_win11() {
            let _ = window_vibrancy::apply_mica(window, Some(true));
        } else {
            let _ = window_vibrancy::apply_acrylic(window, Some((22, 23, 27, 190)));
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
