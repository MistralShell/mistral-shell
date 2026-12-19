//! Control Center panel (above the dock): Wi-Fi, Bluetooth, dark mode, focus,
//! brightness, volume, now playing and quick actions.

use crate::i18n::t;
use crate::tauri::{self, invoke};
use crate::widgets::{self, WidgetData};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct CcState {
    pub volume: Option<f32>,
    pub muted: bool,
    pub brightness: Option<u32>,
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
    pub wifi_name: Option<String>,
    pub dark: bool,
}

fn call(cmd: &'static str, args: serde_json::Value) {
    if !tauri::is_tauri() {
        return;
    }
    spawn_local(async move {
        let _ = invoke::<serde_json::Value>(cmd, args).await;
    });
}

/// Run `f` at most every `ms` (the last value always gets sent).
fn throttled(ms: f64, f: impl Fn(f64) + Copy + 'static) -> impl Fn(f64) + Copy + 'static {
    let last = StoredValue::new(0.0f64);
    let pending = StoredValue::new(None::<f64>);
    move |v: f64| {
        let now = js_sys::Date::now();
        if now - last.get_value() >= ms {
            last.set_value(now);
            f(v);
        } else {
            let first = pending.get_value().is_none();
            pending.set_value(Some(v));
            if first {
                set_timeout(move || {
                    if let Some(v) = pending.get_value() {
                        pending.set_value(None);
                        last.set_value(js_sys::Date::now());
                        f(v);
                    }
                }, Duration::from_millis(ms as u64));
            }
        }
    }
}

const WIFI: &str = "M8 12.5h.01M5.6 10.1a3.4 3.4 0 014.8 0M3.3 7.8a6.6 6.6 0 019.4 0M1.2 5.5a9.6 9.6 0 0113.6 0";
const BT: &str = "M5 5l6 6-3 2.6V2.4L11 5l-6 6";
const MOON: &str = "M13.2 9.6A5.6 5.6 0 016.4 2.8a5.6 5.6 0 106.8 6.8z";
const BELL_OFF: &str = "M6.3 13.2a1.8 1.8 0 003.4 0M4 10.8V7.4a4 4 0 016.6-3M12 6.2v4.6l1 1.2H4.6M2.5 2.5l11 11";
const SUN: &str = "M8 5.2a2.8 2.8 0 100 5.6 2.8 2.8 0 000-5.6zM8 1.3v1.4M8 13.3v1.4M1.3 8h1.4M13.3 8h1.4M3.3 3.3l1 1M11.7 11.7l1 1M3.3 12.7l1-1M11.7 4.3l1-1";
const SPEAKER: &str = "M2.5 6h2.3L8 3.3v9.4L4.8 10H2.5zM10.6 5.6a3.3 3.3 0 010 4.8M12.4 3.8a5.8 5.8 0 010 8.4";
const MUTED: &str = "M2.5 6h2.3L8 3.3v9.4L4.8 10H2.5zM10.5 6l3.5 4M14 6l-3.5 4";
const NIGHT: &str = "M8 1.8v1.4M3.6 3.6l1 1M1.8 8h1.4M11 9.4A3.2 3.2 0 116.6 5a3.6 3.6 0 004.4 4.4z";
const SHOT: &str = "M2.5 5.5v-2a1 1 0 011-1h2M10.5 2.5h2a1 1 0 011 1v2M13.5 10.5v2a1 1 0 01-1 1h-2M5.5 13.5h-2a1 1 0 01-1-1v-2";
const GEAR: &str = "M8 5.6a2.4 2.4 0 100 4.8 2.4 2.4 0 000-4.8zM8 1.5l1.1 1.7 2-.3.5 2 1.8 1-.8 1.9.8 1.9-1.8 1-.5 2-2-.3L8 14.5l-1.1-1.7-2 .3-.5-2-1.8-1 .8-1.9-.8-1.9 1.8-1 .5-2 2 .3z";
const SHELL: &str = "M3 4.5h10M3 8h10M3 11.5h6";

fn icon(d: &'static str, size: u32) -> impl IntoView {
    view! {
        <svg width=size height=size viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5"
            stroke-linecap="round" stroke-linejoin="round"><path d=d /></svg>
    }
}

#[component]
pub fn ControlCenter() -> impl IntoView {
    let st = RwSignal::new(CcState {
        volume: Some(0.6),
        brightness: Some(70),
        wifi: Some(true),
        bluetooth: Some(false),
        wifi_name: Some("Dom".into()),
        dark: true,
        ..Default::default()
    });
    let focus = RwSignal::new(false);
    let data = WidgetData::new();

    let refresh = move |full: bool| {
        if !tauri::is_tauri() {
            return;
        }
        spawn_local(async move {
            if let Ok(s) = invoke::<CcState>("cc_state", json!({ "full": full })).await {
                st.update(|cur| {
                    let keep = cur.clone();
                    *cur = s;
                    if !full {
                        cur.brightness = keep.brightness;
                        cur.wifi = keep.wifi;
                        cur.bluetooth = keep.bluetooth;
                        cur.wifi_name = keep.wifi_name;
                    }
                });
            }
        });
    };
    refresh(true);
    tauri::listen("flyout-kind", move |k: String| if k == "control" { refresh(true) });
    // Volume can change from the keyboard: keep it fresh while open.
    let _t = set_interval_with_handle(move || refresh(false), Duration::from_millis(1500));

    let send_volume = throttled(60.0, |v| call("cc_set_volume", json!({ "value": v })));
    let send_bright = throttled(180.0, |v| call("cc_set_brightness", json!({ "value": v as u32 })));

    let radio = move |kind: &'static str| {
        let cur = if kind == "wifi" { st.get_untracked().wifi } else { st.get_untracked().bluetooth };
        let Some(on) = cur else { return };
        let want = !on;
        st.update(|s| if kind == "wifi" { s.wifi = Some(want) } else { s.bluetooth = Some(want) });
        if tauri::is_tauri() {
            spawn_local(async move {
                if let Ok(real) = invoke::<Option<bool>>("cc_set_radio", json!({ "kind": kind, "on": want })).await {
                    st.update(|s| if kind == "wifi" { s.wifi = real } else { s.bluetooth = real });
                    if kind == "wifi" {
                        set_timeout(move || refresh(true), Duration::from_millis(2500));
                    }
                }
            });
        }
    };
    let open = |target: &'static str| call("app_open", json!({ "target": target }));

    view! {
        <div class="fly-root cc-root">
            <div class="fly-panel cc-panel">
                // --- toggles ---
                <div class="cc-top">
                    <div class="cc-tile cc-conn">
                        <div class="cc-line" class:off=move || st.get().wifi != Some(true) class:na=move || st.get().wifi.is_none()
                            on:click=move |_| radio("wifi")>
                            <span class="cc-round">{icon(WIFI, 16)}</span>
                            <div class="cc-label"><b>"Wi-Fi"</b><small>{move || {
                                let s = st.get();
                                match s.wifi {
                                    None => t("cc.none").to_string(),
                                    Some(false) => t("cc.off").to_string(),
                                    Some(true) => s.wifi_name.unwrap_or_else(|| t("cc.on").to_string()),
                                }
                            }}</small></div>
                        </div>
                        <div class="cc-line" class:off=move || st.get().bluetooth != Some(true) class:na=move || st.get().bluetooth.is_none()
                            on:click=move |_| radio("bluetooth")>
                            <span class="cc-round">{icon(BT, 16)}</span>
                            <div class="cc-label"><b>"Bluetooth"</b><small>{move || match st.get().bluetooth {
                                None => t("cc.none"),
                                Some(false) => t("cc.off"),
                                Some(true) => t("cc.on"),
                            }}</small></div>
                        </div>
                    </div>
                    <div class="cc-col">
                        <div class="cc-tile cc-small" class:off=move || !st.get().dark
                            on:click=move |_| {
                                let on = !st.get_untracked().dark;
                                st.update(|s| s.dark = on);
                                call("cc_set_dark", json!({ "on": on }));
                            }>
                            <span class="cc-round">{icon(MOON, 15)}</span>
                            <div class="cc-label"><b>{t("cc.dark")}</b><small>{move || if st.get().dark { t("cc.on") } else { t("cc.off") }}</small></div>
                        </div>
                        <div class="cc-tile cc-small" class:off=move || !focus.get()
                            on:click=move |_| { focus.update(|f| *f = !*f); open("ms-settings:quiethours"); }>
                            <span class="cc-round">{icon(BELL_OFF, 15)}</span>
                            <div class="cc-label"><b>{t("cc.focus")}</b><small>{t("cc.focus.d")}</small></div>
                        </div>
                    </div>
                </div>

                // --- sliders ---
                <Show when=move || st.get().brightness.is_some()>
                    <div class="cc-tile cc-slider-tile">
                        <b class="cc-sl-title">{t("cc.display")}</b>
                        <div class="cc-slider">
                            <span class="cc-sl-icon">{icon(SUN, 15)}</span>
                            <input type="range" min="0" max="100" step="1"
                                style=move || format!("--v:{}%", st.get().brightness.unwrap_or(0))
                                prop:value=move || st.get().brightness.unwrap_or(0).to_string()
                                on:input=move |e| {
                                    let v: f64 = event_target_value(&e).parse().unwrap_or(0.0);
                                    st.update(|s| s.brightness = Some(v as u32));
                                    send_bright(v);
                                } />
                        </div>
                    </div>
                </Show>
                <div class="cc-tile cc-slider-tile">
                    <b class="cc-sl-title">{t("cc.sound")}</b>
                    <div class="cc-slider">
                        <button class="cc-sl-icon btn" on:click=move |_| {
                            let m = !st.get_untracked().muted;
                            st.update(|s| s.muted = m);
                            call("cc_set_mute", json!({ "muted": m }));
                        }>
                            {move || if st.get().muted || st.get().volume == Some(0.0) { icon(MUTED, 15).into_any() } else { icon(SPEAKER, 15).into_any() }}
                        </button>
                        <input type="range" min="0" max="100" step="1"
                            class:muted=move || st.get().muted
                            style=move || format!("--v:{:.0}%", st.get().volume.unwrap_or(0.0) * 100.0)
                            prop:value=move || format!("{:.0}", st.get().volume.unwrap_or(0.0) * 100.0)
                            on:input=move |e| {
                                let v: f64 = event_target_value(&e).parse().unwrap_or(0.0);
                                st.update(|s| { s.volume = Some((v / 100.0) as f32); s.muted = false; });
                                send_volume(v / 100.0);
                            } />
                        <span class="cc-sl-val">{move || format!("{:.0}", st.get().volume.unwrap_or(0.0) * 100.0)}</span>
                    </div>
                </div>

                // --- now playing ---
                <div class="cc-tile cc-media">
                    {widgets::render("media", data, Callback::new(|_| {}))}
                </div>

                // --- quick actions ---
                <div class="cc-actions">
                    <button class="cc-act" title=t("cc.night") on:click=move |_| open("ms-settings:nightlight")>{icon(NIGHT, 16)}</button>
                    <button class="cc-act" title=t("cc.shot") on:click=move |_| open("ms-screenclip:")>{icon(SHOT, 16)}</button>
                    <button class="cc-act" title=t("cc.winsettings") on:click=move |_| open("ms-settings:")>{icon(GEAR, 16)}</button>
                    <button class="cc-act" title=t("cc.mistral") on:click=move |_| call("open_settings_page", json!({ "page": "general" }))>{icon(SHELL, 16)}</button>
                </div>
            </div>
        </div>
    }
}
