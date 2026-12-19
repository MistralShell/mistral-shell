// Mistral Shell: a smooth, macOS-inspired shell for Windows 10 and 11.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod apps;
mod bar;
mod commands;
mod controls;
mod dock;
mod flyout;
mod launcher;
mod layout;
mod media;
mod options;
mod paths;
mod settings;
mod shell_windows;
mod stats;
mod system;
mod taskbar;
mod tray;
mod watch;
mod winapi;
mod winkey;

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
    winkey::set_enabled(false);
    let state = app.state::<AppState>();
    let mut s = state.settings.lock().unwrap();
    s.hide_taskbar = false;
    s.save();
    let out = s.clone();
    drop(s);
    dock::layout(app);
    let _ = app.emit("settings-changed", out.clone());
    out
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

    let (mut settings, existed) = Settings::load();
    settings.ensure_layout();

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
                .with_shortcuts([PANIC_SHORTCUT, launcher::SPOTLIGHT_SHORTCUT])
                .expect("valid shortcut")
                .with_handler(|app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    use tauri_plugin_global_shortcut::{Code, Modifiers};
                    if shortcut.matches(Modifiers::ALT, Code::Space) {
                        launcher::toggle(app, "spotlight");
                    } else {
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
            commands::set_dock,
            commands::open_settings_page,
            commands::log_ui,
            options::set_option,
            bar::set_region,
            bar::desk_save,
            bar::power,
            controls::cc_state,
            controls::cc_set_volume,
            controls::cc_set_mute,
            controls::cc_set_brightness,
            controls::cc_set_radio,
            controls::cc_set_dark,
            apps::apps_list,
            apps::app_icon,
            apps::app_open,
            launcher::launcher_toggle,
            launcher::launcher_hide,
            launcher::spotlight_resize,
            dock::dock_state,
            dock::dock_icon,
            dock::dock_activate,
            dock::dock_launch,
            dock::dock_close,
            dock::dock_start,
            dock::windows_start,
            dock::dock_pin,
            dock::dock_hit_rects,
            layout::layout_move,
            layout::layout_insert_app,
            layout::layout_remove,
            layout::layout_add_widget,
            layout::layout_reset,
            layout::set_theme,
            layout::save_theme,
            layout::delete_theme,
            media::media_control,
            media::media_now,
            flyout::toggle_flyout,
            flyout::flyout_kind,
            flyout::events_list,
            flyout::event_add,
            flyout::event_remove,
        ])
        .setup(move |app| {
            tray::create(app.handle())?;
            if settings.hide_taskbar {
                taskbar::hide();
            }
            if settings.dock_enabled {
                shell_windows::open_dock(app.handle());
            }
            dock::start_threads(app.handle().clone());
            stats::start(app.handle().clone());
            media::start(app.handle().clone());
            apps::warm_up();
            watch::start(app.handle().clone());
            winkey::set_enabled(settings.win_key_launchpad);
            winkey::start(app.handle().clone());
            if settings.bar_enabled {
                bar::open_bar(app.handle());
            }
            if settings.desk_enabled {
                bar::open_desk(app.handle());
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

    app.run(|app, event| match event {
        // Closing windows keeps Mistral Shell running in the tray.
        RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
        RunEvent::Exit => {
            dock::remove_reservation(app);
            if taskbar::is_hidden() {
                taskbar::restore();
            }
        }
        _ => {}
    });
}
