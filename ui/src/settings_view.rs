//! The Settings window.

use crate::components::{Card, Row, Toggle};
use crate::i18n::t;
use crate::icons::{icon, logo};
use crate::tauri::{self, invoke};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use wasm_bindgen::JsCast;
use serde_json::json;

pub use crate::model::SettingsData;
use crate::model::{Slot, Theme};
use crate::themes;
use crate::widgets::CATALOG;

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
    ("bar", "nav.bar", true),
    ("launchpad", "nav.launchpad", true),
    ("widgets", "nav.widgets", true),
    ("music", "nav.music", true),
    ("windows", "nav.windows", true),
    ("themes", "nav.themes", true),
    ("about", "nav.about", true),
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

/// Change one simple option (see set_option in the backend).
fn opt(settings: RwSignal<SettingsData>, key: &'static str, value: serde_json::Value) {
    let v2 = value.clone();
    change(settings, "set_option", json!({ "key": key, "value": value }), move |s| {
        if let Ok(mut j) = serde_json::to_value(&*s) {
            j[key] = v2;
            if let Ok(n) = serde_json::from_value(j) {
                *s = n;
            }
        }
    });
}

#[component]
pub fn SettingsWindow() -> impl IntoView {
    let page = RwSignal::new("general");
    let settings = RwSignal::new(SettingsData::default());
    // Theme being edited (previewed live), None = use the saved one.
    let editing = RwSignal::new(None::<Theme>);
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
        let theme = editing.get().unwrap_or_else(|| themes::resolve(&settings.get()));
        themes::apply(&theme);
    });
    // "Add widgets…" in the dock opens this window on a page.
    tauri::listen("settings-page", move |p: String| {
        if let Some(n) = NAV.iter().find(|n| n.0 == p) {
            page.set(n.0);
        }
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
                        "themes" => view! { <ThemesPage settings editing /> }.into_any(),
                        "widgets" => view! { <WidgetsPage settings /> }.into_any(),
                        "about" => view! { <AboutPage sys /> }.into_any(),
                        "bar" => view! { <BarPage settings /> }.into_any(),
                        "windows" => view! { <WindowsPage settings /> }.into_any(),
                        "launchpad" => view! { <LaunchpadPage settings /> }.into_any(),
                        "music" => view! { <MusicPage settings /> }.into_any(),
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
fn ThemesPage(settings: RwSignal<SettingsData>, editing: RwSignal<Option<Theme>>) -> impl IntoView {
    let pick = move |id: String| {
        let local = id.clone();
        change(settings, "set_theme", json!({ "id": id }), move |s| s.theme_id = local);
    };
    let new_id = || format!("custom-{}", js_sys::Date::now() as u64);
    let card = move |th: Theme, custom: bool| {
        let id = th.id.clone();
        let id2 = th.id.clone();
        let id3 = th.id.clone();
        let th_edit = th.clone();
        let th_copy = th.clone();
        view! {
            <div class="theme-card" class:on=move || settings.get().theme_id == id on:click=move |_| pick(id2.clone())>
                <div class="theme-preview" style=themes::preview_css(&th)>
                    <div class="theme-mini" style=format!("background:{}", themes::rgba(&th.base, 0.85))>
                        <i style=format!("background:{}", th.accent)></i><i></i><i></i>
                    </div>
                </div>
                <div class="theme-name">
                    <span>{th.name.clone()}</span>
                    {if custom {
                        view! {
                            <span class="theme-actions">
                                <button class="ms-link-btn" on:click=move |e| { e.stop_propagation(); editing.set(Some(th_edit.clone())) }>{t("themes.edit")}</button>
                                <button class="ms-link-btn danger" on:click=move |e| {
                                    e.stop_propagation();
                                    let id = id3.clone();
                                    let local = id.clone();
                                    change(settings, "delete_theme", json!({ "id": id }), move |s| s.custom_themes.retain(|t| t.id != local));
                                }>{t("themes.delete")}</button>
                            </span>
                        }.into_any()
                    } else {
                        view! {
                            <button class="ms-link-btn" on:click=move |e| {
                                e.stop_propagation();
                                let mut c = th_copy.clone();
                                c.id = new_id();
                                c.name = format!("{} 2", c.name);
                                editing.set(Some(c));
                            }>{t("themes.copy")}</button>
                        }.into_any()
                    }}
                </div>
            </div>
        }
    };
    view! {
        <div>
            <h1 class="ms-page-title">{t("nav.themes")}</h1>
            <p class="ms-page-sub">{t("themes.sub")}</p>
        </div>
        {move || editing.get().map(|_| view! { <ThemeEditor settings editing /> })}
        <Card title=t("themes.builtin")>
            <div class="theme-grid">
                {themes::builtin().into_iter().map(|th| card(th, false)).collect_view()}
            </div>
        </Card>
        <Card title=t("themes.mine")>
            <div class="theme-grid">
                {move || settings.get().custom_themes.into_iter().map(|th| card(th, true)).collect_view()}
                <div class="theme-card add" on:click=move |_| {
                    let mut c = themes::resolve(&settings.get_untracked());
                    c.id = new_id();
                    c.name = if crate::i18n::is_polish() { "Mój motyw".into() } else { "My theme".into() };
                    editing.set(Some(c));
                }>
                    <div class="theme-preview add-box">"+"</div>
                    <div class="theme-name"><span>{t("themes.new")}</span></div>
                </div>
            </div>
        </Card>
    }
}

#[component]
fn ThemeEditor(settings: RwSignal<SettingsData>, editing: RwSignal<Option<Theme>>) -> impl IntoView {
    let field = move |f: fn(&mut Theme, String)| move |e: leptos::ev::Event| {
        let v = event_target_value(&e);
        editing.update(|t| if let Some(t) = t { f(t, v) });
    };
    let get = move |f: fn(&Theme) -> String| move || editing.get().map(|t| f(&t)).unwrap_or_default();
    let save = move |_| {
        if let Some(th) = editing.get_untracked() {
            let local = th.clone();
            change(settings, "save_theme", json!({ "theme": th }), move |s| {
                s.theme_id = local.id.clone();
                if let Some(x) = s.custom_themes.iter_mut().find(|x| x.id == local.id) { *x = local; } else { s.custom_themes.push(local); }
            });
        }
        editing.set(None);
    };
    view! {
        <Card title=t("themes.editor")>
            <Row label=t("themes.name")>
                <input class="ms-input" type="text" prop:value=get(|t| t.name.clone()) on:input=field(|t, v| t.name = v) />
            </Row>
            <Row label=t("themes.base")>
                <input class="ms-color" type="color" prop:value=get(|t| t.base.clone()) on:input=field(|t, v| t.base = v) />
            </Row>
            <Row label=t("themes.accent")>
                <input class="ms-color" type="color" prop:value=get(|t| t.accent.clone()) on:input=field(|t, v| t.accent = v) />
            </Row>
            <Row label=t("themes.glows")>
                <div class="ms-swatches">
                    <input class="ms-color" type="color" prop:value=get(|t| t.glows.first().cloned().unwrap_or_default()) on:input=field(|t, v| { t.glows.resize(4, "#000000".into()); t.glows[0] = v; }) />
                    <input class="ms-color" type="color" prop:value=get(|t| t.glows.get(1).cloned().unwrap_or_default()) on:input=field(|t, v| { t.glows.resize(4, "#000000".into()); t.glows[1] = v; }) />
                    <input class="ms-color" type="color" prop:value=get(|t| t.glows.get(2).cloned().unwrap_or_default()) on:input=field(|t, v| { t.glows.resize(4, "#000000".into()); t.glows[2] = v; }) />
                    <input class="ms-color" type="color" prop:value=get(|t| t.glows.get(3).cloned().unwrap_or_default()) on:input=field(|t, v| { t.glows.resize(4, "#000000".into()); t.glows[3] = v; }) />
                </div>
            </Row>
            <Row label=t("themes.strength")>
                <input class="ms-range" type="range" min="0" max="0.8" step="0.01"
                    prop:value=get(|t| t.glow.to_string()) on:input=field(|t, v| t.glow = v.parse().unwrap_or(t.glow)) />
            </Row>
            <Row label=t("themes.light")>
                <Toggle value=Signal::derive(move || editing.get().map(|t| t.light).unwrap_or(false))
                    on_change=move |v: bool| editing.update(|t| if let Some(t) = t { t.light = v }) />
            </Row>
            <h3 class="ms-card-title ms-sub-title">{t("themes.details")}</h3>
            <Row label=t("themes.animate") hint=t("themes.animate.hint")>
                <Toggle value=Signal::derive(move || editing.get().map(|t| t.animate).unwrap_or(true))
                    on_change=move |v: bool| editing.update(|t| if let Some(t) = t { t.animate = v }) />
            </Row>
            <Row label=t("themes.speed")>
                <input class="ms-range" type="range" min="0.3" max="3" step="0.1"
                    prop:value=get(|t| t.speed.to_string()) on:input=field(|t, v| t.speed = v.parse().unwrap_or(t.speed)) />
            </Row>
            <ColorRow label=t("themes.c.dock") editing get=|t| t.dock.clone() set=|t, v| t.dock = v />
            <ColorRow label=t("themes.c.panel") editing get=|t| t.panel.clone() set=|t, v| t.panel = v />
            <ColorRow label=t("themes.c.chip") editing get=|t| t.chip.clone() set=|t, v| t.chip = v />
            <ColorRow label=t("themes.c.text") editing get=|t| t.text.clone() set=|t, v| t.text = v />
            <ColorRow label=t("themes.c.edge") editing get=|t| t.edge.clone() set=|t, v| t.edge = v />
            <ColorRow label=t("themes.c.dot") editing get=|t| t.dot.clone() set=|t, v| t.dot = v />
            <div class="ms-editor-btns">
                <button class="ms-btn" on:click=move |_| editing.set(None)>{t("themes.cancel")}</button>
                <button class="ms-btn primary" on:click=save>{t("themes.save")}</button>
            </div>
        </Card>
    }
}

/// One optional per-element colour: colour picker + "auto" reset.
#[component]
fn ColorRow(
    label: &'static str,
    editing: RwSignal<Option<Theme>>,
    get: fn(&Theme) -> String,
    set: fn(&mut Theme, String),
) -> impl IntoView {
    let value = move || editing.get().map(|t| get(&t)).unwrap_or_default();
    view! {
        <Row label=label>
            <span class="ms-chip" class:accent=move || value().is_empty()>
                {move || if value().is_empty() { t("themes.auto").to_string() } else { value() }}
            </span>
            <input class="ms-color" type="color"
                prop:value=move || { let v = value(); if v.is_empty() { "#808080".to_string() } else { v } }
                on:input=move |e| { let v = event_target_value(&e); editing.update(|t| if let Some(t) = t { set(t, v) }); } />
            <button class="ms-link-btn" on:click=move |_| editing.update(|t| if let Some(t) = t { set(t, String::new()) })>
                {t("themes.reset")}
            </button>
        </Row>
    }
}

#[component]
fn WidgetsPage(settings: RwSignal<SettingsData>) -> impl IntoView {
    view! {
        <div>
            <h1 class="ms-page-title">{t("nav.widgets")}</h1>
            <p class="ms-page-sub">{t("widgets.sub")}</p>
        </div>
        <Card title=t("widgets.in_dock")>
            <div class="wl-list">
                {move || settings.get().layout.into_iter().enumerate().filter_map(|(i, slot)| {
                    let label = match &slot {
                        Slot::Widget { widget } => crate::widgets::info(widget).map(|w| t(w.name)).unwrap_or("?"),
                        Slot::Separator => t("widgets.sep"),
                        _ => return None,
                    };
                    Some(view! {
                        <div class="wl-item">
                            <span>{label}</span>
                            <button class="fly-iconbtn" on:click=move |_| change(settings, "layout_remove", json!({ "index": i }),
                                move |s| { if i < s.layout.len() { s.layout.remove(i); } })>
                                <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="M4 4l8 8M12 4l-8 8"/></svg>
                            </button>
                        </div>
                    })
                }).collect_view()}
            </div>
        </Card>
        <Card title=t("widgets.add")>
            <div class="wg-grid">
                {CATALOG.iter().map(|w| {
                    let id = w.id;
                    view! {
                        <div class="wg-card">
                            <div class="wg-icon">{w.icon}</div>
                            <div class="wg-text"><b>{t(w.name)}</b><small>{t(w.desc)}</small></div>
                            <button class="ms-btn" on:click=move |_| change(settings, "layout_add_widget", json!({ "widget": id }),
                                move |s| s.layout.push(Slot::Widget { widget: id.into() }))>{t("widgets.add_btn")}</button>
                        </div>
                    }
                }).collect_view()}
            </div>
        </Card>
        <div>
            <button class="ms-btn" on:click=move |_| change(settings, "layout_reset", json!({}), |s| s.layout = SettingsData::default().layout)>
                {t("widgets.reset")}
            </button>
        </div>
        <Card title=t("desk.title")>
            <Row label=t("desk.enabled") hint=t("desk.enabled.hint")>
                <Toggle value=Signal::derive(move || settings.get().desk_enabled) on_change=move |v: bool| {
                    // First time: start with a few useful widgets.
                    if v && settings.get_untracked().desk_widgets.is_empty() {
                        let l: Vec<_> = ["clock", "weather", "todo"].iter().enumerate().map(|(i, k)| crate::desk_view::new_widget(k, i)).collect();
                        opt(settings, "desk_widgets", json!(l));
                    }
                    opt(settings, "desk_enabled", json!(v));
                } />
            </Row>
            <div class="wl-list desk-list">
                {move || settings.get().desk_widgets.into_iter().enumerate().map(|(i, w)| {
                    let kind = w.get("kind").and_then(|k| k.as_str()).unwrap_or("").to_string();
                    let name = crate::desk_view::DESK_KINDS.iter().find(|k| k.0 == kind).map(|k| t(k.1)).unwrap_or("?");
                    view! {
                        <div class="wl-item">
                            <span>{name}</span>
                            <button class="fly-iconbtn" on:click=move |_| {
                                let mut l = settings.get_untracked().desk_widgets;
                                if i < l.len() { l.remove(i); }
                                opt(settings, "desk_widgets", json!(l));
                            }>
                                <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="M4 4l8 8M12 4l-8 8"/></svg>
                            </button>
                        </div>
                    }
                }).collect_view()}
            </div>
            <div class="wg-grid desk-grid">
                {crate::desk_view::DESK_KINDS.iter().map(|(kind, name, icon)| view! {
                    <div class="wg-card">
                        <div class="wg-icon">{*icon}</div>
                        <div class="wg-text"><b>{t(name)}</b></div>
                        <button class="ms-btn" on:click=move |_| {
                            let mut l = settings.get_untracked().desk_widgets;
                            let n = l.len();
                            l.push(crate::desk_view::new_widget(kind, n));
                            opt(settings, "desk_widgets", json!(l));
                        }>{t("widgets.add_btn")}</button>
                    </div>
                }).collect_view()}
            </div>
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
            <UpdateRow sys />
        </Card>
    }
}

#[component]
fn UpdateRow(sys: RwSignal<SystemInfo>) -> impl IntoView {
    // None = not checked, Some(None) = up to date / unknown, Some(Some(v)) = newer version
    let state = RwSignal::new(None::<Option<(String, String)>>);
    let checking = RwSignal::new(false);
    let check = move |_| {
        checking.set(true);
        spawn_local(async move {
            let res = async {
                let win = web_sys::window()?;
                let resp: web_sys::Response = wasm_bindgen_futures::JsFuture::from(
                    win.fetch_with_str("https://api.github.com/repos/MistralShell/mistral-shell/releases/latest")).await.ok()?.dyn_into().ok()?;
                if !resp.ok() { return None; }
                let js = wasm_bindgen_futures::JsFuture::from(resp.json().ok()?).await.ok()?;
                let v: serde_json::Value = serde_wasm_bindgen::from_value(js).ok()?;
                let tag = v.get("tag_name")?.as_str()?.trim_start_matches('v').to_string();
                let url = v.get("html_url")?.as_str()?.to_string();
                Some((tag, url))
            }.await;
            let current = sys.get_untracked().version;
            state.set(Some(res.filter(|(tag, _)| newer(tag, &current))));
            checking.set(false);
        });
    };
    view! {
        <Row label=t("update")>
            {move || match state.get() {
                Some(Some((tag, url))) => view! {
                    <button class="ms-btn primary" on:click=move |_| {
                        let url = url.clone();
                        spawn_local(async move { let _ = invoke::<()>("app_open", json!({ "target": url })).await; });
                    }>{format!("{} {}", t("update.get"), tag)}</button>
                }.into_any(),
                Some(None) => view! { <span class="ms-chip">{t("update.none")}</span> }.into_any(),
                None => view! {
                    <button class="ms-btn" disabled=move || checking.get() on:click=check>{move || if checking.get() { t("update.checking") } else { t("update.check") }}</button>
                }.into_any(),
            }}
        </Row>
    }
}

fn newer(tag: &str, current: &str) -> bool {
    let parse = |v: &str| v.split('.').map(|p| p.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    parse(tag) > parse(current)
}

#[component]
fn BarPage(settings: RwSignal<SettingsData>) -> impl IntoView {
    view! {
        <div>
            <h1 class="ms-page-title">{t("nav.bar")}</h1>
            <p class="ms-page-sub">{t("barp.sub")}</p>
        </div>
        <Card>
            <Row label=t("barp.enabled") hint=t("barp.enabled.hint")>
                <Toggle value=Signal::derive(move || settings.get().bar_enabled) on_change=move |v: bool| opt(settings, "bar_enabled", json!(v)) />
            </Row>
            <Row label=t("barp.reserve") hint=t("barp.reserve.hint")>
                <Toggle value=Signal::derive(move || settings.get().bar_reserve) on_change=move |v: bool| opt(settings, "bar_reserve", json!(v)) />
            </Row>
        </Card>
        <Card title=t("dock.tips")>
            <div class="ms-soon-box">{t("barp.tip")}</div>
        </Card>
    }
}

const CORNER_ACTIONS: &[(&str, &str)] = &[
    ("none", "corner.none"),
    ("taskview", "corner.taskview"),
    ("desktop", "corner.desktop"),
    ("launchpad", "corner.launchpad"),
    ("spotlight", "corner.spotlight"),
    ("control", "corner.control"),
    ("lock", "corner.lock"),
];

#[component]
fn CornerSelect(settings: RwSignal<SettingsData>, key: &'static str) -> impl IntoView {
    let current = move || {
        let s = settings.get();
        match key { "corner_tl" => s.corner_tl, "corner_tr" => s.corner_tr, "corner_bl" => s.corner_bl, _ => s.corner_br }
    };
    view! {
        <select class="ms-select" prop:value=current on:change=move |e| opt(settings, key, json!(event_target_value(&e)))>
            {CORNER_ACTIONS.iter().map(|(v, k)| view! { <option value=*v selected=move || current() == *v>{t(k)}</option> }).collect_view()}
        </select>
    }
}

#[component]
fn WindowsPage(settings: RwSignal<SettingsData>) -> impl IntoView {
    view! {
        <div>
            <h1 class="ms-page-title">{t("nav.windows")}</h1>
            <p class="ms-page-sub">{t("winp.sub")}</p>
        </div>
        <Card title=t("winp.corners")>
            <div class="corner-grid">
                <div class="corner-cell tl"><span>{t("corner.tl")}</span><CornerSelect settings key="corner_tl" /></div>
                <div class="corner-cell tr"><span>{t("corner.tr")}</span><CornerSelect settings key="corner_tr" /></div>
                <div class="corner-screen"></div>
                <div class="corner-cell bl"><span>{t("corner.bl")}</span><CornerSelect settings key="corner_bl" /></div>
                <div class="corner-cell br"><span>{t("corner.br")}</span><CornerSelect settings key="corner_br" /></div>
            </div>
        </Card>
        <Card>
            <Row label=t("winp.game") hint=t("winp.game.hint")>
                <Toggle value=Signal::derive(move || settings.get().game_mode) on_change=move |v: bool| opt(settings, "game_mode", json!(v)) />
            </Row>
        </Card>
    }
}

#[component]
fn LaunchpadPage(settings: RwSignal<SettingsData>) -> impl IntoView {
    let open = |kind: &'static str| spawn_local(async move { let _ = invoke::<()>("launcher_toggle", json!({ "kind": kind })).await; });
    view! {
        <div>
            <h1 class="ms-page-title">{t("nav.launchpad")}</h1>
            <p class="ms-page-sub">{t("lpp.sub")}</p>
        </div>
        <Card>
            <Row label="Launchpad" hint=t("lpp.lp.hint")>
                <button class="ms-btn" on:click=move |_| open("launchpad")>{t("lpp.open")}</button>
            </Row>
            <Row label=t("lpp.winkey") hint=t("lpp.winkey.hint")>
                <Toggle value=Signal::derive(move || settings.get().win_key_launchpad) on_change=move |v: bool| opt(settings, "win_key_launchpad", json!(v)) />
            </Row>
            <Row label="Spotlight" hint=t("lpp.sp.hint")>
                <span class="ms-keys"><kbd>"Alt"</kbd><kbd>"Space"</kbd></span>
            </Row>
        </Card>
        <Card title=t("dock.tips")>
            <div class="ms-soon-box">{t("lpp.tip")}</div>
        </Card>
    }
}

#[component]
fn MusicPage(settings: RwSignal<SettingsData>) -> impl IntoView {
    let has = move || settings.get().layout.iter().any(|s| matches!(s, Slot::Widget { widget } if widget == "media"));
    view! {
        <div>
            <h1 class="ms-page-title">{t("nav.music")}</h1>
            <p class="ms-page-sub">{t("musp.sub")}</p>
        </div>
        <Card>
            <Row label=t("musp.dock") hint=t("musp.dock.hint")>
                {move || if has() {
                    view! { <span class="ms-chip accent">{t("musp.added")}</span> }.into_any()
                } else {
                    view! { <button class="ms-btn" on:click=move |_| change(settings, "layout_add_widget", json!({ "widget": "media" }),
                        |s| s.layout.push(Slot::Widget { widget: "media".into() }))>{t("widgets.add_btn")}</button> }.into_any()
                }}
            </Row>
        </Card>
        <Card title=t("dock.tips")>
            <div class="ms-soon-box">{t("musp.tip")}</div>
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
