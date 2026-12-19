//! Mistral Shell UI. One WebAssembly app; every window shows its own part
//! depending on the window label (settings, dock, bar, ...).

mod calendar_view;
mod components;
mod dock_view;
mod i18n;
mod icons;
mod model;
mod settings_view;
mod tauri;
mod theme;
mod themes;
mod widgets;

use leptos::prelude::*;

#[component]
fn App() -> impl IntoView {
    let mut label = tauri::window_label();
    if label == "preview" {
        // Browser preview: http://localhost:1420/#dock shows the dock.
        let hash = web_sys::window().and_then(|w| w.location().hash().ok()).unwrap_or_default();
        if !hash.is_empty() {
            label = hash.trim_start_matches('#').to_string();
        }
    }
    match label.as_str() {
        "dock" => {
            theme::body_class("ms-dock");
            view! { <dock_view::Dock /> }.into_any()
        }
        "settings" => {
            theme::body_class("ms-native");
            view! { <settings_view::SettingsWindow /> }.into_any()
        }
        "flyout" | "calendar" => {
            theme::body_class("ms-flyout");
            follow_theme();
            view! { <calendar_view::CalendarFlyout /> }.into_any()
        }
        // Next stages add: "bar", "launchpad", "flyout", "widgets"...
        _ => view! { <settings_view::SettingsWindow /> }.into_any(),
    }
}

/// Keep this window in the active theme.
fn follow_theme() {
    use crate::model::SettingsData;
    if !tauri::is_tauri() {
        themes::apply(&themes::resolve(&SettingsData::default()));
        return;
    }
    leptos::task::spawn_local(async {
        if let Ok(s) = tauri::invoke::<SettingsData>("get_settings", ()).await {
            themes::apply(&themes::resolve(&s));
        }
    });
    tauri::listen("settings-changed", |s: SettingsData| themes::apply(&themes::resolve(&s)));
}

fn main() {
    console_error_panic_hook::set_once();
    if !tauri::is_tauri() {
        theme::mark_preview();
    }
    leptos::mount::mount_to_body(App);
}
