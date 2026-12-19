//! Functions the UI (Leptos) can call with `invoke`.

use crate::{settings::Settings, system, taskbar, AppState};
use tauri::{AppHandle, State};
use tauri_plugin_autostart::ManagerExt;

#[tauri::command]
pub fn system_info() -> system::SystemInfo {
    system::info()
}

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
pub fn set_hide_taskbar(hidden: bool, app: AppHandle, state: State<AppState>) -> Settings {
    if hidden {
        taskbar::hide();
    } else {
        taskbar::restore();
    }
    let out = {
        let mut s = state.settings.lock().unwrap();
        s.hide_taskbar = hidden;
        s.save();
        s.clone()
    };
    crate::dock::layout(&app);
    out
}

#[tauri::command]
pub fn set_autostart(enabled: bool, app: AppHandle, state: State<AppState>) -> Result<Settings, String> {
    let launcher = app.autolaunch();
    if enabled {
        launcher.enable().map_err(|e| e.to_string())?;
    } else {
        launcher.disable().map_err(|e| e.to_string())?;
    }
    let mut s = state.settings.lock().unwrap();
    s.autostart = enabled;
    s.save();
    Ok(s.clone())
}

#[tauri::command]
pub fn set_appearance(theme: String, accent: String, state: State<AppState>) -> Settings {
    let mut s = state.settings.lock().unwrap();
    s.theme = theme;
    s.accent = accent;
    s.save();
    s.clone()
}

/// The "panic button": give the user normal Windows back.
#[tauri::command]
pub fn restore_windows(app: AppHandle) -> Settings {
    crate::panic_restore(&app)
}

#[tauri::command]
pub async fn set_dock(enabled: bool, reserve: bool, app: AppHandle, state: State<'_, AppState>) -> Result<Settings, String> {
    let out = {
        let mut s = state.settings.lock().unwrap();
        s.dock_enabled = enabled;
        s.dock_reserve = reserve;
        s.save();
        s.clone()
    };
    if enabled {
        crate::shell_windows::open_dock(&app);
    } else {
        crate::shell_windows::close_dock(&app);
    }
    Ok(out)
}

/// Open the settings window on a page (e.g. "widgets" from the dock menu).
#[tauri::command]
pub async fn open_settings_page(page: String, app: AppHandle) {
    use tauri::Emitter;
    crate::shell_windows::open_settings(&app);
    let _ = app.emit_to("settings", "settings-page", page);
}

/// UI errors end up in %APPDATA%\MistralShell\ui.log (for bug reports).
#[tauri::command]
pub fn log_ui(window: tauri::WebviewWindow, message: String) {
    use std::io::Write;
    let path = crate::paths::data_dir().join("ui.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "[{}] {}", window.label(), message);
    }
}
