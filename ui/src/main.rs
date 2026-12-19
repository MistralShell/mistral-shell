//! Mistral Shell UI. One WebAssembly app; every window shows its own part
//! depending on the window label (settings, dock, bar, ...).

mod bar_view;
mod calc;
mod calendar_view;
mod components;
mod control_view;
mod desk_view;
mod dock_view;
mod i18n;
mod launcher_view;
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
        "flyout" | "calendar" | "control" => {
            theme::body_class("ms-flyout");
            follow_theme();
            view! { <FlyoutRoot start=label.clone() /> }.into_any()
        }
        "bar" => {
            theme::body_class("ms-bar");
            view! { <bar_view::Bar /> }.into_any()
        }
        "desk" => {
            theme::body_class("ms-desk");
            view! { <desk_view::Desk /> }.into_any()
        }
        "launchpad" => {
            theme::body_class("ms-launchpad");
            follow_theme();
            view! { <launcher_view::Launchpad /> }.into_any()
        }
        "spotlight" => {
            theme::body_class("ms-spotlight");
            follow_theme();
            view! { <launcher_view::Spotlight /> }.into_any()
        }
        _ => view! { <settings_view::SettingsWindow /> }.into_any(),
    }
}

/// The pop-up window above the dock shows one panel at a time.
#[component]
fn FlyoutRoot(start: String) -> impl IntoView {
    let kind = RwSignal::new(if start == "flyout" { "calendar".to_string() } else { start });
    if tauri::is_tauri() {
        leptos::task::spawn_local(async move {
            if let Ok(k) = tauri::invoke::<String>("flyout_kind", ()).await {
                if !k.is_empty() {
                    kind.set(k);
                }
            }
        });
        tauri::listen("flyout-kind", move |k: String| kind.set(k));
        // Opened from the top bar: panels hang from the top.
        tauri::listen("flyout-top", |top: bool| {
            if let Some(b) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.body()) {
                let _ = if top { b.class_list().add_1("fly-top") } else { b.class_list().remove_1("fly-top") };
            }
        });
    }
    view! {
        {move || match kind.get().as_str() {
            "control" => view! { <control_view::ControlCenter /> }.into_any(),
            _ => view! { <calendar_view::CalendarFlyout /> }.into_any(),
        }}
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
    // Show panics in the console AND save them to ui.log in the real app.
    std::panic::set_hook(Box::new(|info| {
        console_error_panic_hook::hook(info);
        let message = info.to_string();
        leptos::task::spawn_local(async move {
            let _ = tauri::invoke::<()>("log_ui", serde_json::json!({ "message": message })).await;
        });
    }));
    if !tauri::is_tauri() {
        theme::mark_preview();
    }
    leptos::mount::mount_to_body(App);
}
