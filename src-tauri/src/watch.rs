//! Background watcher: hot corners, the app in front (for the bar) and game mode.

use crate::{winapi, AppState};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

const VK_LWIN: u8 = 0x5B;
const VK_TAB: u8 = 0x09;

fn run_action(app: &AppHandle, action: &str) {
    match action {
        "taskview" => winapi::press_keys(&[VK_LWIN, VK_TAB]),
        "desktop" => winapi::press_keys(&[VK_LWIN, b'D']),
        "launchpad" => crate::launcher::toggle(app, "launchpad"),
        "spotlight" => crate::launcher::toggle(app, "spotlight"),
        "lock" => winapi::lock(),
        "control" => {
            let a = app.clone();
            tauri::async_runtime::spawn(async move {
                let (w, _) = winapi::screen_size();
                let scale = a.primary_monitor().ok().flatten().map(|m| m.scale_factor()).unwrap_or(1.0);
                crate::flyout::toggle_flyout("control".into(), w as f64 / scale - 8.0, Some(true), a).await;
            });
        }
        _ => {}
    }
}

pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let me = std::env::current_exe().map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_default();
        let mut corner_since: Option<(usize, Instant)> = None;
        let mut fired = false;
        let mut tick = 0u32;
        let mut last_name = String::new();
        let mut hidden_for_game = false;
        loop {
            std::thread::sleep(Duration::from_millis(50));
            tick += 1;
            let (corners, game_mode, bar_on) = {
                let st = app.state::<AppState>();
                let s = st.settings.lock().unwrap();
                ([s.corner_tl.clone(), s.corner_tr.clone(), s.corner_bl.clone(), s.corner_br.clone()], s.game_mode, s.bar_enabled)
            };

            // ----- hot corners -----
            if !hidden_for_game && corners.iter().any(|c| c != "none") {
                let (x, y) = winapi::cursor_pos();
                let (w, h) = winapi::screen_size();
                let e = 2;
                let at = match (x <= e, x >= w - 1 - e, y <= e, y >= h - 1 - e) {
                    (true, _, true, _) => Some(0),
                    (_, true, true, _) => Some(1),
                    (true, _, _, true) => Some(2),
                    (_, true, _, true) => Some(3),
                    _ => None,
                };
                match at {
                    Some(i) if corners[i] != "none" && !winapi::left_button_down() => {
                        match corner_since {
                            Some((j, t)) if j == i => {
                                if !fired && t.elapsed() >= Duration::from_millis(160) {
                                    fired = true;
                                    run_action(&app, &corners[i]);
                                }
                            }
                            _ => {
                                corner_since = Some((i, Instant::now()));
                                fired = false;
                            }
                        }
                    }
                    _ => {
                        // Re-arm once the cursor has moved away from the corner.
                        let far = x > 40 && x < w - 40 || y > 40 && y < h - 40;
                        if far {
                            corner_since = None;
                            fired = false;
                        }
                    }
                }
            }

            // ----- app in front + game mode, every 400 ms -----
            if tick % 8 != 0 {
                continue;
            }
            let Some((hwnd, exe, _class)) = winapi::foreground_info() else { continue };
            let ours = exe.to_lowercase() == me;
            if bar_on && !ours {
                let name = if exe.to_lowercase().ends_with("explorer.exe") {
                    "Explorer".to_string()
                } else if exe.is_empty() {
                    String::new()
                } else {
                    winapi::app_name(&exe)
                };
                if name != last_name {
                    let _ = app.emit_to("bar", "bar-active", &name);
                    last_name = name;
                }
            }
            let full = game_mode && !ours && winapi::is_fullscreen(hwnd);
            if full != hidden_for_game {
                hidden_for_game = full;
                for label in ["dock", "bar"] {
                    if let Some(w) = app.get_webview_window(label) {
                        let _ = if full { w.hide() } else { w.show() };
                    }
                }
            }
        }
    });
}
