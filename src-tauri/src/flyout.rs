//! Pop-up panels above the dock (calendar now; control center, music later).

use crate::paths::data_dir;
use serde::{Deserialize, Serialize};
use std::sync::{LazyLock, Mutex};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

const FLYOUT_W: f64 = 640.0;
const FLYOUT_H: f64 = 400.0;
const DOCK_SPACE: f64 = 84.0; // dock height + gap (logical px)

/// Which panel is open, e.g. "calendar".
static CURRENT: LazyLock<Mutex<String>> = LazyLock::new(Default::default);

/// Open (or close, if it is already open) a panel. `anchor_x` = CSS px in the dock window
/// where the panel's right edge should line up.
#[tauri::command]
pub async fn toggle_flyout(kind: String, anchor_x: f64, top: Option<bool>, app: AppHandle) {
    if let Some(w) = app.get_webview_window("flyout") {
        if w.is_visible().unwrap_or(false) && *CURRENT.lock().unwrap() == kind {
            let _ = w.hide();
            return;
        }
    }
    *CURRENT.lock().unwrap() = kind.clone();

    let w = match app.get_webview_window("flyout") {
        Some(w) => w,
        None => {
            let Ok(w) = WebviewWindowBuilder::new(&app, "flyout", WebviewUrl::App("index.html".into()))
                .title("Mistral Shell")
                .decorations(false)
                .transparent(true)
                .shadow(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .resizable(false)
                .visible(false)
                .inner_size(FLYOUT_W, FLYOUT_H)
                .build()
            else {
                return;
            };
            w
        }
    };

    let h = if kind == "control" { 410.0 } else { FLYOUT_H };
    if top == Some(true) {
        // Below the menu bar, right edge at the anchor.
        if let Ok(Some(mon)) = w.primary_monitor() {
            let scale = mon.scale_factor();
            let width = (FLYOUT_W * scale) as i32;
            let height = (h * scale) as i32;
            let mon_left = mon.position().x;
            let mon_right = mon_left + mon.size().width as i32;
            let right = mon_left + (anchor_x * scale) as i32;
            let left = (right - width).clamp(mon_left + 8, mon_right - width - 8);
            let y = mon.position().y + ((crate::bar::BAR_H + 4.0) * scale) as i32;
            let _ = w.set_size(PhysicalSize::new(width as u32, height as u32));
            let _ = w.set_position(PhysicalPosition::new(left, y));
        }
        let _ = w.emit_to("flyout", "flyout-top", true);
    } else if let (Some(dock), Ok(Some(mon))) = (app.get_webview_window("dock"), w.primary_monitor()) {
        let _ = w.emit_to("flyout", "flyout-top", false);
        let scale = mon.scale_factor();
        let dpos = dock.inner_position().unwrap_or(PhysicalPosition::new(0, 0));
        let dsize = dock.inner_size().unwrap_or(PhysicalSize::new(0, 0));
        let width = (FLYOUT_W * scale) as i32;
        let height = (h * scale) as i32;
        let mon_left = mon.position().x;
        let mon_right = mon_left + mon.size().width as i32;
        let right = dpos.x + (anchor_x * scale) as i32;
        let left = (right - width).clamp(mon_left + 8, mon_right - width - 8);
        let top = dpos.y + dsize.height as i32 - (DOCK_SPACE * scale) as i32 - height;
        let _ = w.set_size(PhysicalSize::new(width as u32, height as u32));
        let _ = w.set_position(PhysicalPosition::new(left, top));
    }
    let _ = w.emit_to("flyout", "flyout-kind", kind);
    let _ = w.show();
    let _ = w.set_focus();
}

#[tauri::command]
pub fn flyout_kind() -> String {
    CURRENT.lock().unwrap().clone()
}

// ---------- Local calendar events ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    pub id: u64,
    /// "YYYY-MM-DD"
    pub date: String,
    /// "HH:MM" or empty for all-day
    pub time: String,
    pub title: String,
}

fn events_file() -> std::path::PathBuf {
    data_dir().join("events.json")
}

fn load_events() -> Vec<Event> {
    std::fs::read_to_string(events_file())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn save_events(ev: &[Event]) {
    if let Ok(t) = serde_json::to_string_pretty(ev) {
        let _ = std::fs::write(events_file(), t);
    }
}

#[tauri::command]
pub fn events_list() -> Vec<Event> {
    let mut ev = load_events();
    ev.sort_by(|a, b| (&a.date, &a.time).cmp(&(&b.date, &b.time)));
    ev
}

#[tauri::command]
pub fn event_add(date: String, time: String, title: String, app: AppHandle) -> Vec<Event> {
    let mut ev = load_events();
    let id = ev.iter().map(|e| e.id).max().unwrap_or(0) + 1;
    ev.push(Event { id, date, time, title });
    save_events(&ev);
    let _ = app.emit("events-changed", ());
    events_list()
}

#[tauri::command]
pub fn event_remove(id: u64, app: AppHandle) -> Vec<Event> {
    let mut ev = load_events();
    ev.retain(|e| e.id != id);
    save_events(&ev);
    let _ = app.emit("events-changed", ());
    events_list()
}
