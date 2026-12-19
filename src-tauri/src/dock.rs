//! The dock: one pill at the bottom of the screen with pinned + running apps.
//!
//! The dock window is a wide, fully transparent strip at the bottom of the screen.
//! Only the pill (and open popovers) catch the mouse; everywhere else clicks go
//! straight through to the windows underneath.

use crate::settings::PinnedApp;
use crate::{winapi, AppState};
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

/// Height of the transparent dock strip (logical px): pill + room for magnified icons and menus.
const STRIP_HEIGHT: f64 = 280.0;
/// Space the dock reserves at the bottom of the screen (logical px).
const RESERVE_HEIGHT: f64 = 76.0;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DockApp {
    /// Lower-case exe path, unique per app.
    pub id: String,
    pub name: String,
    pub path: String,
    pub pinned: bool,
    pub running: bool,
    pub active: bool,
    pub windows: usize,
}

static NAMES: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Default::default);
static ICONS: LazyLock<Mutex<HashMap<String, Option<String>>>> = LazyLock::new(Default::default);
/// Running apps keep the order in which they were first seen (icons don't jump around).
static RUN_ORDER: LazyLock<Mutex<Vec<String>>> = LazyLock::new(Default::default);
/// Where the dock catches the mouse, in screen pixels (for the "mouse left" watcher).
static SCREEN_RECTS: LazyLock<Mutex<Vec<(i32, i32, i32, i32)>>> = LazyLock::new(Default::default);

fn name_for(path: &str) -> String {
    let key = path.to_lowercase();
    if let Some(n) = NAMES.lock().unwrap().get(&key) {
        return n.clone();
    }
    let mut n = winapi::app_name(path);
    if key.ends_with(r"\explorer.exe") {
        n = if crate::system::is_polish() { "Eksplorator plików".into() } else { "File Explorer".into() };
    }
    NAMES.lock().unwrap().insert(key, n.clone());
    n
}

pub fn build_state(pinned: &[PinnedApp]) -> Vec<DockApp> {
    let windows = winapi::app_windows();
    let fg = winapi::foreground();
    let mut counts: HashMap<String, (usize, bool, String)> = HashMap::new();
    for w in &windows {
        let e = counts.entry(w.exe.to_lowercase()).or_insert((0, false, w.exe.clone()));
        e.0 += 1;
        e.1 |= w.hwnd == fg;
    }

    // Update the stable order of running apps.
    let mut order = RUN_ORDER.lock().unwrap();
    order.retain(|id| counts.contains_key(id));
    for w in &windows {
        let id = w.exe.to_lowercase();
        if !order.contains(&id) {
            order.push(id);
        }
    }

    let mut out = Vec::new();
    for p in pinned {
        let id = p.path.to_lowercase();
        let (n, active, _) = counts.get(&id).cloned().unwrap_or((0, false, String::new()));
        let name = if p.name.is_empty() { name_for(&p.path) } else { p.name.clone() };
        out.push(DockApp { id, name, path: p.path.clone(), pinned: true, running: n > 0, active, windows: n });
    }
    for id in order.iter() {
        if out.iter().any(|a| &a.id == id) {
            continue;
        }
        let (n, active, path) = counts[id].clone();
        out.push(DockApp { id: id.clone(), name: name_for(&path), path, pinned: false, running: true, active, windows: n });
    }
    out
}

fn pinned(app: &AppHandle) -> Vec<PinnedApp> {
    app.state::<AppState>().settings.lock().unwrap().pinned.clone()
}

// ---------- Commands for the UI ----------

#[tauri::command]
pub fn dock_state(app: AppHandle) -> Vec<DockApp> {
    build_state(&pinned(&app))
}

/// App icon as a `data:image/png;base64,...` URL (cached).
#[tauri::command]
pub fn dock_icon(path: String) -> Option<String> {
    let key = path.to_lowercase();
    if let Some(v) = ICONS.lock().unwrap().get(&key) {
        return v.clone();
    }
    let url = winapi::icon_png(&path, 64)
        .map(|png| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)));
    ICONS.lock().unwrap().insert(key, url.clone());
    url
}

/// Click on an icon: open it, focus it, or minimize it if it is already in front.
#[tauri::command]
pub fn dock_activate(id: String, path: String) {
    let wins: Vec<_> = winapi::app_windows().into_iter().filter(|w| w.exe.to_lowercase() == id).collect();
    if wins.is_empty() {
        winapi::launch(&path);
        return;
    }
    let fg = winapi::foreground();
    if let Some(w) = wins.iter().find(|w| w.hwnd == fg) {
        winapi::minimize(w.hwnd);
    } else {
        winapi::focus(wins[0].hwnd);
    }
}

/// Open a fresh window of the app (middle click / menu).
#[tauri::command]
pub fn dock_launch(path: String) {
    winapi::launch(&path);
}

#[tauri::command]
pub fn dock_close(id: String) {
    for w in winapi::app_windows().into_iter().filter(|w| w.exe.to_lowercase() == id) {
        winapi::close(w.hwnd);
    }
}

#[tauri::command]
pub fn windows_start() {
    winapi::press_win_key();
}

#[tauri::command]
pub fn dock_start(app: AppHandle) {
    crate::launcher::toggle(&app, "launchpad");
}

#[tauri::command]
pub fn dock_pin(path: String, pin: bool, app: AppHandle) -> Vec<DockApp> {
    {
        let state = app.state::<AppState>();
        let mut s = state.settings.lock().unwrap();
        let id = path.to_lowercase();
        s.layout.retain(|x| !matches!(x, crate::settings::Slot::App { path } if path.to_lowercase() == id));
        if pin {
            // after the last app (or after the launch button)
            let at = s
                .layout
                .iter()
                .rposition(|x| matches!(x, crate::settings::Slot::App { .. } | crate::settings::Slot::Launch))
                .map(|i| i + 1)
                .unwrap_or(0);
            s.layout.insert(at, crate::settings::Slot::App { path });
        }
        s.sync_pinned();
        s.save();
        let _ = app.emit("settings-changed", s.clone());
    }
    let st = build_state(&pinned(&app));
    let _ = app.emit_to("dock", "dock-changed", &st);
    st
}

#[derive(Debug, Deserialize)]
pub struct HitRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// The UI tells us where the pill and popovers are (CSS px inside the dock window).
/// The dock window only exists inside those rectangles; everywhere else clicks go through.
#[tauri::command]
pub fn dock_hit_rects(rects: Vec<HitRect>, window: WebviewWindow) {
    let scale = window.scale_factor().unwrap_or(1.0);
    // Extra room around the pill for its soft shadow.
    let pad = 22.0;
    let out: Vec<(i32, i32, i32, i32)> = rects
        .iter()
        .map(|r| {
            (
                ((r.x - pad) * scale).floor() as i32,
                ((r.y - pad) * scale).floor() as i32,
                ((r.x + r.w + pad) * scale).ceil() as i32,
                ((r.y + r.h + pad) * scale).ceil() as i32,
            )
        })
        .collect();
    let origin = window.outer_position().unwrap_or(PhysicalPosition::new(0, 0));
    *SCREEN_RECTS.lock().unwrap() =
        out.iter().map(|&(l, t, r, b)| (origin.x + l, origin.y + t, origin.x + r, origin.y + b)).collect();
    if let Ok(h) = window.hwnd() {
        winapi::set_window_region(h.0 as isize, &out);
    }
}

// ---------- Window + background threads ----------

/// Place the dock strip at the bottom of the main screen and (optionally) reserve space.
pub fn layout(app: &AppHandle) {
    let Some(w) = app.get_webview_window("dock") else { return };
    let Ok(Some(mon)) = w.primary_monitor() else { return };
    let scale = mon.scale_factor();
    let (hide_taskbar, reserve) = {
        let s = app.state::<AppState>();
        let s = s.settings.lock().unwrap();
        (s.hide_taskbar, s.dock_reserve)
    };
    let mpos = mon.position();
    let msize = mon.size();
    let hwnd = w.hwnd().map(|h| h.0 as isize).unwrap_or(0);

    // Taskbar hidden: dock sits on the screen edge. Taskbar visible: dock sits above it.
    let bottom = if hide_taskbar {
        mpos.y + msize.height as i32
    } else {
        let wa = mon.work_area();
        wa.position.y + wa.size.height as i32
    };
    let height = (STRIP_HEIGHT * scale) as u32;
    let _ = w.set_size(PhysicalSize::new(msize.width, height));
    let _ = w.set_position(PhysicalPosition::new(mpos.x, bottom - height as i32));

    if hide_taskbar && reserve && hwnd != 0 {
        let rect = windows_sys::Win32::Foundation::RECT {
            left: mpos.x,
            top: mpos.y,
            right: mpos.x + msize.width as i32,
            bottom: mpos.y + msize.height as i32,
        };
        winapi::appbar_reserve(hwnd, rect, (RESERVE_HEIGHT * scale) as i32, false);
    } else if hwnd != 0 {
        winapi::appbar_remove(hwnd);
    }
}

pub fn remove_reservation(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("bar") {
        if let Ok(h) = w.hwnd() {
            winapi::appbar_remove(h.0 as isize);
        }
    }
    if let Some(w) = app.get_webview_window("dock") {
        if let Ok(h) = w.hwnd() {
            winapi::appbar_remove(h.0 as isize);
        }
    }
}

pub fn start_threads(app: AppHandle) {
    // The dock window can miss "mouse left" when the cursor jumps out fast,
    // so watch the cursor and tell the dock when it leaves.
    let m = app.clone();
    std::thread::spawn(move || {
        let mut inside = false;
        loop {
            std::thread::sleep(Duration::from_millis(60));
            let (x, y) = winapi::cursor_pos();
            let now_inside = SCREEN_RECTS.lock().unwrap().iter().any(|&(l, t, r, b)| x >= l && x < r && y >= t && y < b);
            if inside && !now_inside {
                let _ = m.emit_to("dock", "dock-mouse-out", ());
            }
            inside = now_inside;
        }
    });

    // Watch windows opening/closing/focusing and tell the dock.
    let a = app;
    std::thread::spawn(move || {
        let mut last: Vec<DockApp> = Vec::new();
        loop {
            std::thread::sleep(Duration::from_millis(450));
            let st = build_state(&pinned(&a));
            if st != last {
                let _ = a.emit_to("dock", "dock-changed", &st);
                last = st;
            }
        }
    });
}
