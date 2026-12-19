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
pub fn set_hide_taskbar(hidden: bool, state: State<AppState>) -> Settings {
    if hidden {
        taskbar::hide();
    } else {
        taskbar::restore();
    }
    let mut s = state.settings.lock().unwrap();
    s.hide_taskbar = hidden;
    s.save();
    s.clone()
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
