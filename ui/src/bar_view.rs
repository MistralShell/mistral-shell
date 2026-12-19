//! macOS-style menu bar at the top: Mistral menu, app in front, status icons, clock.

use crate::i18n::{is_polish, t};
use crate::model::SettingsData;
use crate::tauri::{self, invoke};
use crate::themes;
use crate::widgets::WidgetData;
use leptos::ev;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use std::time::Duration;
use wasm_bindgen::JsCast;

fn call(cmd: &'static str, args: serde_json::Value) {
    if !tauri::is_tauri() {
        return;
    }
    spawn_local(async move {
        let _ = invoke::<serde_json::Value>(cmd, args).await;
    });
}

fn right_of(e: &ev::MouseEvent) -> f64 {
    e.current_target()
        .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
        .map(|el| el.get_bounding_client_rect().right())
        .unwrap_or(0.0)
}

fn bar_clock() -> String {
    let d = js_sys::Date::new_0();
    let (days, months): (&[&str], &[&str]) = if is_polish() {
        (&["niedz.", "pon.", "wt.", "śr.", "czw.", "pt.", "sob."],
         &["sty", "lut", "mar", "kwi", "maj", "cze", "lip", "sie", "wrz", "paź", "lis", "gru"])
    } else {
        (&["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"],
         &["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"])
    };
    format!("{} {} {}  {:02}:{:02}", days[d.get_day() as usize], d.get_date(), months[d.get_month() as usize],
        d.get_hours(), d.get_minutes())
}

#[derive(Clone, Copy, PartialEq)]
enum Menu {
    None,
    Main,
    Confirm(&'static str),
}

#[component]
pub fn Bar() -> impl IntoView {
    let active = RwSignal::new(if tauri::is_tauri() { String::new() } else { "Chrome".to_string() });
    let clock = RwSignal::new(bar_clock());
    let menu = RwSignal::new(Menu::None);
    let data = WidgetData::new();
    let bar_ref = NodeRef::<leptos::html::Div>::new();
    let menu_ref = NodeRef::<leptos::html::Div>::new();
    let volume = RwSignal::new((0.6f32, false));

    // theme
    if tauri::is_tauri() {
        spawn_local(async move {
            if let Ok(s) = invoke::<SettingsData>("get_settings", ()).await {
                themes::apply(&themes::resolve(&s));
            }
        });
        tauri::listen("settings-changed", |s: SettingsData| themes::apply(&themes::resolve(&s)));
        tauri::listen("bar-active", move |n: String| active.set(n));
    } else {
        themes::apply(&themes::resolve(&SettingsData::default()));
    }
    let _c = set_interval_with_handle(move || clock.set(bar_clock()), Duration::from_secs(5));
    let poll_volume = move || {
        if !tauri::is_tauri() {
            return;
        }
        spawn_local(async move {
            if let Ok(v) = invoke::<serde_json::Value>("cc_state", json!({ "full": false })).await {
                let level = v.get("volume").and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
                let muted = v.get("muted").and_then(|x| x.as_bool()).unwrap_or(false);
                volume.set((level, muted));
            }
        });
    };
    poll_volume();
    let _v = set_interval_with_handle(poll_volume, Duration::from_secs(3));

    // Only the bar (and an open menu) take clicks; the rest of the window is see-through.
    let report = move || {
        if !tauri::is_tauri() {
            return;
        }
        request_animation_frame(move || {
            let mut rects = Vec::new();
            for el in [bar_ref.get_untracked().map(|e| e.get_bounding_client_rect()), menu_ref.get_untracked().map(|e| e.get_bounding_client_rect())]
                .into_iter()
                .flatten()
            {
                if el.height() > 0.0 {
                    rects.push(json!({ "x": el.x(), "y": el.y(), "w": el.width(), "h": el.height() }));
                }
            }
            call("set_region", json!({ "rects": rects, "pad": 0.0 }));
        });
    };
    Effect::new(move |_| {
        menu.track();
        report();
    });
    let _ = window_event_listener(ev::resize, move |_| report());
    let _ = window_event_listener(ev::blur, move |_| menu.set(Menu::None));

    let flyout = move |kind: &'static str, e: ev::MouseEvent| {
        call("toggle_flyout", json!({ "kind": kind, "anchorX": right_of(&e), "top": true }));
    };
    let m = data.media;

    view! {
        <div class="bar" node_ref=bar_ref>
            <div class="bar-left">
                <button class="bar-btn bar-logo" class:on=move || menu.get() != Menu::None
                    on:click=move |_| menu.set(if menu.get_untracked() == Menu::None { Menu::Main } else { Menu::None })>
                    {crate::icons::logo(16)}
                </button>
                <span class="bar-app">{move || active.get()}</span>
            </div>
            <div class="bar-right">
                <Show when=move || m.get().active>
                    <button class="bar-btn bar-media" title=move || m.get().title on:click=move |_| call("media_control", json!({ "action": "play_pause" }))>
                        {move || if m.get().playing {
                            view! { <svg width="11" height="11" viewBox="0 0 16 16" fill="currentColor"><path d="M4 3h3v10H4zM9 3h3v10H9z"/></svg> }.into_any()
                        } else {
                            view! { <svg width="11" height="11" viewBox="0 0 16 16" fill="currentColor"><path d="M5 3l8 5-8 5z"/></svg> }.into_any()
                        }}
                        <span>{move || m.get().title}</span>
                    </button>
                </Show>
                {move || data.stats.get().battery.map(|b| view! {
                    <span class="bar-btn bar-batt" title="">
                        <svg width="22" height="12" viewBox="0 0 22 12" fill="none" stroke="currentColor" stroke-width="1.2">
                            <rect x="0.6" y="0.6" width="18.5" height="10.8" rx="3"/><path d="M20.6 4v4" stroke-linecap="round"/>
                            <rect x="2.4" y="2.4" width=format!("{:.1}", 14.9 * b as f64 / 100.0) height="7.2" rx="1.4" fill="currentColor" stroke="none"/>
                        </svg>
                        <span>{format!("{b}%")}</span>
                    </span>
                })}
                <button class="bar-btn" title=t("cc.sound") on:click=move |e| flyout("control", e)>
                    <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
                        <path d="M2.5 6h2.3L8 3.3v9.4L4.8 10H2.5z"/>
                        {move || { let (v, muted) = volume.get(); if muted || v == 0.0 {
                            view! { <path d="M10.5 6l3.5 4M14 6l-3.5 4"/> }.into_any()
                        } else if v < 0.5 {
                            view! { <path d="M10.6 5.6a3.3 3.3 0 010 4.8"/> }.into_any()
                        } else {
                            view! { <path d="M10.6 5.6a3.3 3.3 0 010 4.8M12.4 3.8a5.8 5.8 0 010 8.4"/> }.into_any()
                        }}}
                    </svg>
                </button>
                <button class="bar-btn" title="Spotlight" on:click=move |_| call("launcher_toggle", json!({ "kind": "spotlight" }))>
                    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"><circle cx="7" cy="7" r="4.6"/><path d="M10.5 10.5 14 14"/></svg>
                </button>
                <button class="bar-btn" title=t("w.control") on:click=move |e| flyout("control", e)>
                    <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
                        <rect x="1.8" y="3" width="12.4" height="4" rx="2"/><circle cx="11.8" cy="5" r="1.1" fill="currentColor"/>
                        <rect x="1.8" y="9" width="12.4" height="4" rx="2"/><circle cx="4.2" cy="11" r="1.1" fill="currentColor"/>
                    </svg>
                </button>
                <button class="bar-btn bar-clock" on:click=move |e| flyout("calendar", e)>{move || clock.get()}</button>
            </div>
        </div>
        <Show when=move || menu.get() != Menu::None>
            <div class="bar-menu" node_ref=menu_ref>
                {move || match menu.get() {
                    Menu::Confirm(action) => view! {
                        <div class="bm-confirm">
                            <b>{t(match action { "restart" => "bar.restart.q", "shutdown" => "bar.shutdown.q", _ => "bar.sleep.q" })}</b>
                            <div class="bm-btns">
                                <button class="ms-btn" on:click=move |_| menu.set(Menu::Main)>{t("themes.cancel")}</button>
                                <button class="ms-btn primary" on:click=move |_| { menu.set(Menu::None); call("power", json!({ "action": action })); }>
                                    {t("bar.yes")}
                                </button>
                            </div>
                        </div>
                    }.into_any(),
                    _ => view! {
                        <button class="bm-item" on:click=move |_| { menu.set(Menu::None); call("open_settings_page", json!({ "page": "about" })); }>{t("bar.about")}</button>
                        <button class="bm-item" on:click=move |_| { menu.set(Menu::None); call("open_settings_page", json!({ "page": "general" })); }>{t("bar.settings")}</button>
                        <button class="bm-item" on:click=move |_| { menu.set(Menu::None); call("app_open", json!({ "target": "ms-settings:" })); }>{t("cc.winsettings")}</button>
                        <div class="bm-sep"></div>
                        <button class="bm-item" on:click=move |_| menu.set(Menu::Confirm("sleep"))>{t("bar.sleep")}</button>
                        <button class="bm-item" on:click=move |_| menu.set(Menu::Confirm("restart"))>{t("bar.restart")}</button>
                        <button class="bm-item" on:click=move |_| menu.set(Menu::Confirm("shutdown"))>{t("bar.shutdown")}</button>
                        <div class="bm-sep"></div>
                        <button class="bm-item" on:click=move |_| { menu.set(Menu::None); call("power", json!({ "action": "lock" })); }>{t("bar.lock")}</button>
                    }.into_any(),
                }}
            </div>
        </Show>
    }
}
