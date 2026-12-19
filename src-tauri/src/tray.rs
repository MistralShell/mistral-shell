//! The icon in the system tray (next to the clock).

use tauri::menu::{MenuBuilder, MenuItemBuilder, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let pl = crate::system::is_polish();
    let t = |pl_text: &'static str, en_text: &'static str| if pl { pl_text } else { en_text };

    let settings = MenuItemBuilder::with_id("settings", t("Ustawienia", "Settings")).build(app)?;
    let restore = MenuItemBuilder::with_id(
        "restore",
        t("Przywróć wygląd Windows  (Ctrl+Alt+Shift+R)", "Restore Windows look  (Ctrl+Alt+Shift+R)"),
    )
    .build(app)?;
    let quit = MenuItemBuilder::with_id("quit", t("Zamknij Mistral Shell", "Quit Mistral Shell")).build(app)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = MenuBuilder::new(app).items(&[&settings, &restore, &sep, &quit]).build()?;

    TrayIconBuilder::with_id("main")
        .icon(app.default_window_icon().cloned().expect("app icon"))
        .tooltip("Mistral Shell")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "settings" => crate::shell_windows::open_settings(app),
            "restore" => {
                crate::panic_restore(app);
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                crate::shell_windows::open_settings(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}
