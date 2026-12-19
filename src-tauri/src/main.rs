// Mistral Shell: a smooth, macOS-inspired shell for Windows 10 and 11.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod paths;
mod settings;
mod shell_windows;
mod system;
mod taskbar;
mod tray;

use settings::Settings;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, RunEvent};
use tauri_plugin_global_shortcut::ShortcutState;

pub struct AppState {
    pub settings: Mutex<Settings>,
}

/// Emergency shortcut. Works even if every Mistral Shell window is broken.
pub const PANIC_SHORTCUT: &str = "ctrl+alt+shift+r";

/// Restore the normal Windows look right now.
pub fn panic_restore(app: &AppHandle) -> Settings {
    taskbar::restore();
    let state = app.state::<AppState>();
    let mut s = state.settings.lock().unwrap();
    s.hide_taskbar = false;
    s.save();
    let _ = app.emit("settings-changed", s.clone());
    s.clone()
}

fn main() {
    // 1. Safety: anything left from a crash gets restored first.
    taskbar::recover_if_needed();
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--restore") {
        taskbar::restore();
        return;
    }
    let launched_by_autostart = args.iter().any(|a| a == "--autostart");

    // 2. If Mistral Shell ever crashes, give the taskbar back.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        taskbar::restore();
        default_hook(info);
    }));

    let (settings, existed) = Settings::load();

    let app = tauri::Builder::default()
        // Only one Mistral Shell at a time; starting it again opens Settings.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            shell_windows::open_settings(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_shortcuts([PANIC_SHORTCUT])
                .expect("valid shortcut")
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        panic_restore(app);
                    }
                })
                .build(),
        )
        .manage(AppState { settings: Mutex::new(settings.clone()) })
        .invoke_handler(tauri::generate_handler![
            commands::system_info,
            commands::get_settings,
            commands::set_hide_taskbar,
            commands::set_autostart,
            commands::set_appearance,
            commands::restore_windows,
        ])
        .setup(move |app| {
            tray::create(app.handle())?;
            if settings.hide_taskbar {
                taskbar::hide();
            }
            if !launched_by_autostart || !existed {
                shell_windows::open_settings(app.handle());
            }
            if !existed {
                settings.save();
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Mistral Shell");

    app.run(|_app, event| match event {
        // Closing windows keeps Mistral Shell running in the tray.
        RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
        RunEvent::Exit => {
            if taskbar::is_hidden() {
                taskbar::restore();
            }
        }
        _ => {}
    });
}
