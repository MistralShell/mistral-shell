//! Dock widgets: music (Spotify/YouTube/any player), CPU, RAM, network, battery, disk, clock.

use crate::i18n::t;
use crate::tauri::{self, invoke};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::json;

/// All widgets you can put in the dock.
pub struct WidgetInfo {
    pub id: &'static str,
    pub name: &'static str, // i18n key
    pub desc: &'static str, // i18n key
    pub icon: &'static str,
}

pub const CATALOG: &[WidgetInfo] = &[
    WidgetInfo { id: "media", name: "w.media", desc: "w.media.d", icon: "♫" },
    WidgetInfo { id: "cpu", name: "w.cpu", desc: "w.cpu.d", icon: "◔" },
    WidgetInfo { id: "ram", name: "w.ram", desc: "w.ram.d", icon: "▤" },
    WidgetInfo { id: "net", name: "w.net", desc: "w.net.d", icon: "⇅" },
    WidgetInfo { id: "battery", name: "w.battery", desc: "w.battery.d", icon: "▮" },
    WidgetInfo { id: "disk", name: "w.disk", desc: "w.disk.d", icon: "◉" },
    WidgetInfo { id: "clock", name: "w.clock", desc: "w.clock.d", icon: "◷" },
    WidgetInfo { id: "control", name: "w.control", desc: "w.control.d", icon: "◐" },
];

pub fn info(id: &str) -> Option<&'static WidgetInfo> {
    CATALOG.iter().find(|w| w.id == id)
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Stats {
    pub cpu: f64,
    pub ram: f64,
    pub ram_used_gb: f64,
    pub ram_total_gb: f64,
    pub net_down: f64,
    pub net_up: f64,
    pub battery: Option<u8>,
    pub charging: bool,
    pub disk_free_gb: f64,
    pub disk_total_gb: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Media {
    pub active: bool,
    pub title: String,
    pub artist: String,
    pub source: String,
    pub playing: bool,
    pub position_ms: f64,
    pub duration_ms: f64,
    pub art: Option<String>,
}

/// Live data for all widgets in one window.
#[derive(Clone, Copy)]
pub struct WidgetData {
    pub stats: RwSignal<Stats>,
    pub media: RwSignal<Media>,
    /// when `media` arrived (ms), to move the progress bar smoothly
    pub media_at: RwSignal<f64>,
    pub now: RwSignal<f64>,
    pub clock: RwSignal<(String, String)>,
}

fn clock_text() -> (String, String) {
    let d = js_sys::Date::new_0();
    (
        format!("{:02}:{:02}", d.get_hours(), d.get_minutes()),
        format!("{:02}.{:02}.{}", d.get_date(), d.get_month() + 1, d.get_full_year()),
    )
}

impl WidgetData {
    pub fn new() -> Self {
        let d = Self {
            stats: RwSignal::new(Stats::default()),
            media: RwSignal::new(Media::default()),
            media_at: RwSignal::new(js_sys::Date::now()),
            now: RwSignal::new(js_sys::Date::now()),
            clock: RwSignal::new(clock_text()),
        };
        if tauri::is_tauri() {
            tauri::listen("stats", move |s: Stats| d.stats.set(s));
            tauri::listen("media", move |m: Media| {
                let mut m = m;
                if m.art.is_none() {
                    // keep the art we already have for the same song
                    let old = d.media.get_untracked();
                    if old.title == m.title {
                        m.art = old.art;
                    }
                }
                d.media.set(m);
                d.media_at.set(js_sys::Date::now());
            });
            spawn_local(async move {
                if let Ok(m) = invoke::<Media>("media_now", ()).await {
                    d.media.set(m);
                    d.media_at.set(js_sys::Date::now());
                }
            });
        } else {
            d.stats.set(Stats { cpu: 23.0, ram: 61.0, ram_used_gb: 9.8, ram_total_gb: 16.0, net_down: 1_200_000.0,
                net_up: 80_000.0, battery: Some(87), charging: false, disk_free_gb: 212.0, disk_total_gb: 476.0 });
            d.media.set(Media { active: true, title: "Lo-fi beats to relax".into(), artist: "Chillhop".into(),
                source: "spotify".into(), playing: true, position_ms: 64_000.0, duration_ms: 190_000.0, art: None });
        }
        let _a = set_interval_with_handle(move || d.now.set(js_sys::Date::now()), std::time::Duration::from_millis(500));
        let _b = set_interval_with_handle(move || d.clock.set(clock_text()), std::time::Duration::from_secs(1));
        d
    }
}

fn bar_color(p: f64) -> &'static str {
    if p >= 85.0 { "var(--ms-red)" } else if p >= 60.0 { "var(--ms-yellow)" } else { "var(--ms-green)" }
}

fn speed(b: f64) -> String {
    if b >= 1_000_000.0 { format!("{:.1} MB/s", b / 1_000_000.0) }
    else if b >= 1_000.0 { format!("{:.0} KB/s", b / 1_000.0) }
    else { format!("{b:.0} B/s") }
}

fn mmss(ms: f64) -> String {
    let s = (ms / 1000.0).max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

fn control(action: &'static str) {
    if tauri::is_tauri() {
        spawn_local(async move {
            let _ = invoke::<()>("media_control", json!({ "action": action })).await;
        });
    }
}

/// Render one widget by id.
pub fn render(id: &str, d: WidgetData, on_clock: Callback<web_sys::MouseEvent>) -> AnyView {
    match id {
        "media" => media_widget(d).into_any(),
        "cpu" => view! {
            <div class="dock-chip w-stat">
                <div class="w-stat-top"><small>"CPU"</small><b>{move || format!("{:.0}%", d.stats.get().cpu)}</b></div>
                <div class="ms-bar"><i style=move || { let p = d.stats.get().cpu; format!("width:{p:.0}%;background:{}", bar_color(p)) }></i></div>
            </div>
        }.into_any(),
        "ram" => view! {
            <div class="dock-chip w-stat">
                <div class="w-stat-top"><small>"RAM"</small><b>{move || format!("{:.0}%", d.stats.get().ram)}</b></div>
                <div class="ms-bar"><i style=move || { let p = d.stats.get().ram; format!("width:{p:.0}%;background:{}", bar_color(p)) }></i></div>
                <small class="w-sub">{move || { let s = d.stats.get(); format!("{:.1} / {:.0} GB", s.ram_used_gb, s.ram_total_gb) }}</small>
            </div>
        }.into_any(),
        "net" => view! {
            <div class="dock-chip w-net">
                <div><small>"↓"</small><b>{move || speed(d.stats.get().net_down)}</b></div>
                <div><small>"↑"</small><b>{move || speed(d.stats.get().net_up)}</b></div>
            </div>
        }.into_any(),
        "battery" => view! {
            <div class="dock-chip w-stat">
                <div class="w-stat-top">
                    <small>{move || if d.stats.get().charging { t("w.charging") } else { t("w.battery") }}</small>
                    <b>{move || d.stats.get().battery.map(|b| format!("{b}%")).unwrap_or_else(|| "—".into())}</b>
                </div>
                <div class="ms-bar"><i style=move || { let p = d.stats.get().battery.unwrap_or(0) as f64;
                    format!("width:{p:.0}%;background:{}", if p < 20.0 { "var(--ms-red)" } else { "var(--ms-green)" }) }></i></div>
            </div>
        }.into_any(),
        "disk" => view! {
            <div class="dock-chip w-stat">
                <div class="w-stat-top"><small>"C:"</small><b>{move || format!("{:.0} GB", d.stats.get().disk_free_gb)}</b></div>
                <div class="ms-bar"><i style=move || { let s = d.stats.get();
                    let p = if s.disk_total_gb > 0.0 { 100.0 - s.disk_free_gb / s.disk_total_gb * 100.0 } else { 0.0 };
                    format!("width:{p:.0}%;background:{}", bar_color(p)) }></i></div>
                <small class="w-sub">{t("w.free")}</small>
            </div>
        }.into_any(),
        "clock" => view! {
            <div class="dock-chip dock-clock" on:click=move |e| on_clock.run(e)>
                <div><b>{move || d.clock.get().0}</b><small>{move || d.clock.get().1}</small></div>
            </div>
        }.into_any(),
        "control" => view! {
            <div class="dock-chip dock-cc" title=t("w.control") on:click=move |e: web_sys::MouseEvent| {
                use wasm_bindgen::JsCast;
                let right = e.current_target()
                    .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                    .map(|el| el.get_bounding_client_rect().right())
                    .unwrap_or(0.0);
                if crate::tauri::is_tauri() {
                    leptos::task::spawn_local(async move {
                        let _ = crate::tauri::invoke::<()>("toggle_flyout", serde_json::json!({ "kind": "control", "anchorX": right + 8.0 })).await;
                    });
                }
            }>
                <svg width="18" height="18" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
                    <rect x="1.8" y="3" width="12.4" height="4" rx="2"/><circle cx="11.8" cy="5" r="1.1" fill="currentColor"/>
                    <rect x="1.8" y="9" width="12.4" height="4" rx="2"/><circle cx="4.2" cy="11" r="1.1" fill="currentColor"/>
                </svg>
            </div>
        }.into_any(),
        _ => view! { <div class="dock-chip">"?"</div> }.into_any(),
    }
}

fn source_label(src: &str) -> String {
    match src {
        "spotify" => "Spotify".into(),
        "browser" => t("w.browser").into(),
        "" => String::new(),
        other => {
            let mut c = other.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        }
    }
}

fn media_widget(d: WidgetData) -> impl IntoView {
    let progress = move || {
        let m = d.media.get();
        if m.duration_ms <= 0.0 { return (0.0, m.position_ms); }
        let pos = if m.playing { m.position_ms + (d.now.get() - d.media_at.get()) } else { m.position_ms };
        let pos = pos.min(m.duration_ms);
        (pos / m.duration_ms * 100.0, pos)
    };
    view! {
        <div class="dock-chip w-media" class:idle=move || !d.media.get().active
            class:spotify=move || d.media.get().source == "spotify">
            <div class="w-art">
                {move || match d.media.get().art {
                    Some(url) => view! { <img src=url alt="" /> }.into_any(),
                    None => view! { <span>"♫"</span> }.into_any(),
                }}
            </div>
            <div class="w-media-text">
                <b>{move || { let m = d.media.get(); if m.active { m.title } else { t("w.nothing").to_string() } }}</b>
                <small>{move || {
                    let m = d.media.get();
                    let src = source_label(&m.source);
                    match (m.artist.is_empty(), src.is_empty()) {
                        (false, false) => format!("{} · {}", m.artist, src),
                        (false, true) => m.artist,
                        (true, false) => src,
                        _ => t("w.media.hint").to_string(),
                    }
                }}</small>
                <div class="w-progress">
                    <div class="ms-bar"><i style=move || format!("width:{:.1}%;background:var(--ms-accent)", progress().0)></i></div>
                    <small>{move || mmss(progress().1)}</small>
                </div>
            </div>
            <div class="w-controls">
                <button on:click=|e| { e.stop_propagation(); control("previous") }>
                    <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor"><path d="M4 3h1.6v10H4zM13 3.5v9L6.5 8z"/></svg>
                </button>
                <button class="play" on:click=|e| { e.stop_propagation(); control("play_pause") }>
                    {move || if d.media.get().playing {
                        view! { <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor"><path d="M4 3h3v10H4zM9 3h3v10H9z"/></svg> }.into_any()
                    } else {
                        view! { <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor"><path d="M5 3l8 5-8 5z"/></svg> }.into_any()
                    }}
                </button>
                <button on:click=|e| { e.stop_propagation(); control("next") }>
                    <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor"><path d="M10.4 3H12v10h-1.6zM3 3.5v9L9.5 8z"/></svg>
                </button>
            </div>
        </div>
    }
}
