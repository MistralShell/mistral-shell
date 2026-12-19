//! Mistral Shell UI. One WebAssembly app; every window shows its own part
//! depending on the window label (settings, dock, bar, ...).

mod components;
mod i18n;
mod icons;
mod settings_view;
mod tauri;
mod theme;

use leptos::prelude::*;

#[component]
fn App() -> impl IntoView {
    match tauri::window_label().as_str() {
        // Next stages add: "dock", "bar", "launchpad", "flyout", "widgets"...
        _ => view! { <settings_view::SettingsWindow /> }.into_any(),
    }
}

fn main() {
    console_error_panic_hook::set_once();
    if !tauri::is_tauri() {
        theme::mark_preview();
    }
    leptos::mount::mount_to_body(App);
}
