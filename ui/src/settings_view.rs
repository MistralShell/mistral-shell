//! The Settings window.

use crate::components::{Card, Row, Toggle};
use crate::i18n::t;
use crate::icons::{icon, logo};
use crate::tauri::{self, invoke};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SettingsData {
    pub hide_taskbar: bool,
    pub autostart: bool,
    pub theme: String,
    pub accent: String,
    #[serde(default = "yes")]
    pub dock_enabled: bool,
    #[serde(default = "yes")]
    pub dock_reserve: bool,
    #[serde(default)]
    pub pinned: Vec<serde_json::Value>,
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct SystemInfo {
    pub os: String,
    pub build: u32,
    pub is_win11: bool,
    pub material: String,
    pub version: String,
}

const NAV: &[(&str, &str, bool)] = &[
    ("general", "nav.general", true),
    ("dock", "nav.dock", true),
    ("bar", "nav.bar", false),
    ("launchpad", "nav.launchpad", false),
    ("widgets", "nav.widgets", false),
    ("music", "nav.music", false),
    ("windows", "nav.windows", false),
    ("appearance", "nav.appearance", true),
    ("about", "nav.about", true),
];

const ACCENTS: &[&str] = &[
    "#3b82f6", "#8b5cf6", "#ec4899", "#ef4444", "#f97316", "#eab308", "#22c55e", "#14b8a6", "#8e8e93",
];

/// Send a setting change to the backend; in the browser preview just change it locally.
fn change(settings: RwSignal<SettingsData>, cmd: &'static str, args: serde_json::Value,
          local: impl FnOnce(&mut SettingsData) + 'static) {
    if !tauri::is_tauri() {
        settings.update(local);
        return;
    }
    spawn_local(async move {
        if let Ok(s) = invoke::<SettingsData>(cmd, args).await {
            settings.set(s);
        }
    });
}

#[component]
pub fn SettingsWindow() -> impl IntoView {
    let page = RwSignal::new("general");
    let settings = RwSignal::new(SettingsData {
        theme: "dark".into(),
        accent: "#3b82f6".into(),
        dock_enabled: true,
        dock_reserve: true,
        ..Default::default()
    });
    let sys = RwSignal::new(SystemInfo {
        os: "Windows 10".into(),
        build: 19045,
        is_win11: false,
        material: "acrylic".into(),
        version: "0.1.0".into(),
    });

    if tauri::is_tauri() {
        spawn_local(async move {
            if let Ok(s) = invoke::<SettingsData>("get_settings", ()).await {
                settings.set(s);
            }
            if let Ok(i) = invoke::<SystemInfo>("system_info", ()).await {
                sys.set(i);
            }
        });
        tauri::listen("settings-changed", move |s: SettingsData| settings.set(s));
    }

    Effect::new(move |_| {
        let s = settings.get();
        crate::theme::apply(&s.theme, &s.accent);
    });

    view! {
        <div class="ms-window">
            <header class="ms-titlebar" data-tauri-drag-region="">
                <div class="ms-titlebar-name" data-tauri-drag-region="">
                    {logo(18)} "Mistral Shell"
                    {(!tauri::is_tauri()).then(|| view! { <span class="ms-chip">{t("preview")}</span> })}
                </div>
                <div class="ms-titlebar-btns">
                    <button class="ms-titlebar-btn" on:click=|_| tauri::window_call("minimize")>{icon("minimize")}</button>
                    <button class="ms-titlebar-btn close" on:click=|_| tauri::window_call("close")>{icon("close")}</button>
                </div>
            </header>
            <div class="ms-settings">
                <nav class="ms-sidebar">
                    {NAV.iter().map(|&(id, key, ready)| view! {
                        <div class="ms-nav" class:on=move || page.get() == id on:click=move |_| page.set(id)>
                            {icon(id)}
                            <span>{t(key)}</span>
                            {(!ready).then(|| view! { <span class="soon">{t("soon")}</span> })}
                        </div>
                    }).collect_view()}
                    <div class="ms-sidebar-foot">{move || format!("v{}", sys.get().version)}</div>
                </nav>
                <main class="ms-content">
                    {move || match page.get() {
                        "general" => view! { <GeneralPage settings sys /> }.into_any(),
                        "dock" => view! { <DockPage settings /> }.into_any(),
                        "appearance" => view! { <AppearancePage settings /> }.into_any(),
                        "about" => view! { <AboutPage sys /> }.into_any(),
                        other => view! { <SoonPage id=other /> }.into_any(),
                    }}
                </main>
            </div>
        </div>
    }
}

#[component]
fn GeneralPage(settings: RwSignal<SettingsData>, sys: RwSignal<SystemInfo>) -> impl IntoView {
    let hide = Signal::derive(move || settings.get().hide_taskbar);
    let auto = Signal::derive(move || settings.get().autostart);
    view! {
        <div>
            <h1 class="ms-page-title">{t("nav.general")}</h1>
            <p class="ms-page-sub">{t("general.sub")}</p>
        </div>
        <Card title=t("card.windows")>
            <Row label=t("hide_taskbar") hint=t("hide_taskbar.hint")>
                <Toggle value=hide on_change=move |v: bool| change(settings, "set_hide_taskbar",
                    json!({ "hidden": v }), move |s| s.hide_taskbar = v) />
            </Row>
            <Row label=t("autostart") hint=t("autostart.hint")>
                <Toggle value=auto on_change=move |v: bool| change(settings, "set_autostart",
                    json!({ "enabled": v }), move |s| s.autostart = v) />
            </Row>
            <Row label=t("system")>
                <span class="ms-chip">{move || format!("{} · build {}", sys.get().os, sys.get().build)}</span>
            </Row>
            <Row label=t("material")>
                <span class="ms-chip accent">{move || if sys.get().is_win11 { "Mica" } else { "Acrylic" }}</span>
            </Row>
        </Card>
        <Card title=t("card.safety")>
            <Row label=t("panic") hint=t("panic.hint")>
                <span class="ms-kbd">"Ctrl"</span><span class="ms-kbd">"Alt"</span>
                <span class="ms-kbd">"Shift"</span><span class="ms-kbd">"R"</span>
            </Row>
            <Row label=t("restore_now")>
                <button class="ms-btn" on:click=move |_| change(settings, "restore_windows",
                    json!({}), |s| s.hide_taskbar = false)>{t("restore_now")}</button>
            </Row>
        </Card>
    }
}

#[component]
fn DockPage(settings: RwSignal<SettingsData>) -> impl IntoView {
    let enabled = Signal::derive(move || settings.get().dock_enabled);
    let reserve = Signal::derive(move || settings.get().dock_reserve);
    let set = move |en: bool, res: bool| change(settings, "set_dock",
        json!({ "enabled": en, "reserve": res }), move |s| { s.dock_enabled = en; s.dock_reserve = res; });
    view! {
        <div>
            <h1 class="ms-page-title">{t("nav.dock")}</h1>
            <p class="ms-page-sub">{t("dock.enabled.hint")}</p>
        </div>
        <Card title=t("card.dock")>
            <Row label=t("dock.enabled")>
                <Toggle value=enabled on_change=move |v: bool| set(v, settings.get_untracked().dock_reserve) />
            </Row>
            <Row label=t("dock.reserve") hint=t("dock.reserve.hint")>
                <Toggle value=reserve on_change=move |v: bool| set(settings.get_untracked().dock_enabled, v) />
            </Row>
        </Card>
        <Card title=t("dock.tips")>
            <div class="ms-soon-box">{t("dock.tip1")}</div>
        </Card>
    }
}

#[component]
fn AppearancePage(settings: RwSignal<SettingsData>) -> impl IntoView {
    let set_look = move |theme: String, accent: String| {
        let (th, ac) = (theme.clone(), accent.clone());
        change(settings, "set_appearance", json!({ "theme": theme, "accent": accent }),
            move |s| { s.theme = th; s.accent = ac; });
    };
    view! {
        <div>
            <h1 class="ms-page-title">{t("nav.appearance")}</h1>
            <p class="ms-page-sub">{t("appearance.sub")}</p>
        </div>
        <Card title=t("card.theme")>
            <Row label=t("theme")>
                <div class="ms-segment">
                    {["dark", "light"].into_iter().map(|mode| view! {
                        <button class:on=move || settings.get().theme == mode
                            on:click=move |_| set_look(mode.into(), settings.get_untracked().accent)>
                            {t(mode)}
                        </button>
                    }).collect_view()}
                </div>
            </Row>
            <Row label=t("accent")>
                <div class="ms-swatches">
                    {ACCENTS.iter().map(|&c| view! {
                        <span class="ms-swatch" style=format!("background:{c}")
                            class:on=move || settings.get().accent == c
                            on:click=move |_| set_look(settings.get_untracked().theme, c.into())></span>
                    }).collect_view()}
                </div>
            </Row>
        </Card>
    }
}

#[component]
fn AboutPage(sys: RwSignal<SystemInfo>) -> impl IntoView {
    view! {
        <Card>
            <div class="ms-hero">
                <div class="ms-hero-logo">{logo(52)}</div>
                <div>
                    <div class="ms-hero-name">"Mistral Shell"</div>
                    <div class="ms-row-hint">{t("about.sub")}</div>
                </div>
            </div>
        </Card>
        <Card>
            <Row label=t("version")><span class="ms-chip">{move || sys.get().version}</span></Row>
            <Row label=t("license")><span class="ms-chip">"MIT"</span></Row>
            <Row label=t("source")><span class="ms-link">"github.com/MistralShell/mistral-shell"</span></Row>
        </Card>
    }
}

#[component]
fn SoonPage(id: &'static str) -> impl IntoView {
    let key = NAV.iter().find(|n| n.0 == id).map(|n| n.1).unwrap_or("soon");
    view! {
        <div><h1 class="ms-page-title">{t(key)}</h1></div>
        <Card><div class="ms-soon-box">{t("soon.text")}</div></Card>
    }
}
