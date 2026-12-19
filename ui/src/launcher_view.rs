//! Launchpad (full-screen app grid with pages) and Spotlight (Alt+Space search).

use crate::calc;
use crate::i18n::t;
use crate::tauri::{self, invoke};
use leptos::ev;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::json;
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Duration;
use wasm_bindgen::JsCast;

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct AppEntry {
    pub path: String,
    pub name: String,
    #[serde(default)]
    pub folder: String,
}

thread_local! {
    static ICONS: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
}

fn call(cmd: &'static str, args: serde_json::Value) {
    spawn_local(async move {
        let _ = invoke::<serde_json::Value>(cmd, args).await;
    });
}

fn preview_apps() -> Vec<AppEntry> {
    ["Blender", "Calculator", "Chrome", "Discord", "Edge", "Explorer", "GIMP", "Notepad", "OBS Studio", "Paint",
     "Roblox Studio", "Spotify", "Steam", "Terminal", "Unity Hub", "VS Code", "VLC", "Word", "Excel", "Zoom",
     "Audacity", "Figma", "Krita", "Notion", "Postman", "Slack", "Teams", "WinRAR", "7-Zip", "Brave",
     "Firefox", "Git Bash", "LM Studio", "Obsidian", "Outlook", "Photos", "PowerShell", "Python", "Rust", "Telegram"]
        .iter()
        .map(|n| AppEntry {
            path: n.to_string(),
            name: n.to_string(),
            folder: if ["Word", "Excel", "Outlook", "Teams"].contains(n) { "Microsoft Office".into() } else { String::new() },
        })
        .collect()
}

/// Load the app list (and refresh it every time the window opens).
fn load_apps(apps: RwSignal<Vec<AppEntry>>) {
    if !tauri::is_tauri() {
        apps.set(preview_apps());
        return;
    }
    spawn_local(async move {
        if let Ok(list) = invoke::<Vec<AppEntry>>("apps_list", json!({})).await {
            apps.set(list);
        }
    });
}

/// App icon, loaded lazily and cached; a letter tile until it arrives.
#[component]
fn AppIcon(path: String, name: String) -> impl IntoView {
    let url = RwSignal::new(ICONS.with(|c| c.borrow().get(&path).cloned()));
    if url.get_untracked().is_none() && tauri::is_tauri() {
        let p = path.clone();
        spawn_local(async move {
            if let Ok(Some(u)) = invoke::<Option<String>>("app_icon", json!({ "path": p })).await {
                ICONS.with(|c| c.borrow_mut().insert(p, u.clone()));
                url.set(Some(u));
            }
        });
    }
    let letter = name.chars().next().unwrap_or('?').to_uppercase().to_string();
    view! {
        {move || match url.get() {
            Some(u) => view! { <img class="lp-img" src=u draggable="false" /> }.into_any(),
            None => view! { <div class="lp-letter">{letter.clone()}</div> }.into_any(),
        }}
    }
}

/// A Launchpad tile: one app, or a folder of apps (a Start menu folder with 2+ apps).
#[derive(Clone, PartialEq)]
enum Tile {
    App(AppEntry),
    Folder(String, Vec<AppEntry>),
}

impl Tile {
    fn name(&self) -> &str {
        match self {
            Tile::App(a) => &a.name,
            Tile::Folder(n, _) => n,
        }
    }
}

fn group(apps: &[AppEntry]) -> Vec<Tile> {
    let mut folders: Vec<(String, Vec<AppEntry>)> = Vec::new();
    for a in apps.iter().filter(|a| !a.folder.is_empty()) {
        match folders.iter_mut().find(|f| f.0.eq_ignore_ascii_case(&a.folder)) {
            Some(f) => f.1.push(a.clone()),
            None => folders.push((a.folder.clone(), vec![a.clone()])),
        }
    }
    let mut tiles: Vec<Tile> = Vec::new();
    for a in apps {
        let in_folder = !a.folder.is_empty() && folders.iter().any(|f| f.0.eq_ignore_ascii_case(&a.folder) && f.1.len() >= 2);
        if !in_folder {
            tiles.push(Tile::App(a.clone()));
        }
    }
    tiles.extend(folders.into_iter().filter(|f| f.1.len() >= 2).map(|(n, v)| Tile::Folder(n, v)));
    tiles.sort_by_key(|t| t.name().to_lowercase());
    tiles
}

/// Search score (lower = better), None = no match.
fn score(name: &str, q: &str) -> Option<u32> {
    let n = name.to_lowercase();
    if n.starts_with(q) {
        return Some(0);
    }
    if n.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(q)) {
        return Some(1);
    }
    let initials: String = n.split(|c: char| !c.is_alphanumeric()).filter_map(|w| w.chars().next()).collect();
    if q.len() > 1 && initials.starts_with(q) {
        return Some(2);
    }
    n.contains(q).then_some(3)
}

fn search(apps: &[AppEntry], q: &str) -> Vec<AppEntry> {
    let q = q.trim().to_lowercase();
    let mut v: Vec<(u32, &AppEntry)> = apps.iter().filter_map(|a| score(&a.name, &q).map(|s| (s, a))).collect();
    v.sort_by_key(|(s, a)| (*s, a.name.len()));
    v.into_iter().map(|(_, a)| a.clone()).collect()
}

fn hide_window(after_ms: u64) {
    set_timeout(move || call("launcher_hide", json!({})), Duration::from_millis(after_ms));
}

fn focus_input(r: NodeRef<leptos::html::Input>) {
    set_timeout(move || if let Some(i) = r.get_untracked() { let _ = i.focus(); }, Duration::from_millis(30));
}

// ======================= Launchpad =======================

#[component]
pub fn Launchpad() -> impl IntoView {
    let apps = RwSignal::new(Vec::<AppEntry>::new());
    let query = RwSignal::new(String::new());
    let page = RwSignal::new(0usize);
    // The window is only created when it is being shown, so start visible.
    let open = RwSignal::new(true);
    let input = NodeRef::<leptos::html::Input>::new();
    let size = RwSignal::new((1920.0, 1080.0));
    let last_wheel = StoredValue::new(0.0f64);

    let measure = move || {
        if let Some(w) = web_sys::window() {
            let iw = w.inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(1920.0);
            let ih = w.inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(1080.0);
            size.set((iw, ih));
        }
    };
    measure();
    let _ = window_event_listener(ev::resize, move |_| measure());
    let cols = move || (((size.get().0 - 200.0) / 136.0).floor() as usize).clamp(4, 8);
    let rows = move || (((size.get().1 - 300.0) / 136.0).floor() as usize).clamp(2, 6);
    let per_page = move || cols() * rows();

    let close = move || {
        if !open.get_untracked() {
            return;
        }
        open.set(false);
        hide_window(200);
    };
    let reset = move || {
        query.set(String::new());
        page.set(0);
        load_apps(apps);
        open.set(true);
        focus_input(input);
    };
    load_apps(apps);
    if tauri::is_tauri() {
        tauri::listen("launcher-open", move |_: serde_json::Value| reset());
        tauri::listen("launcher-close", move |_: serde_json::Value| close());
        let _ = window_event_listener(ev::blur, move |_| close());
    }
    focus_input(input);

    let launch = move |a: &AppEntry| {
        if tauri::is_tauri() {
            call("app_open", json!({ "target": a.path }));
        }
        open.set(false);
    };
    let filtered = Memo::new(move |_| {
        let q = query.get();
        if q.trim().is_empty() { apps.get() } else { search(&apps.get(), &q) }
    });
    let tiles = Memo::new(move |_| {
        if query.get().trim().is_empty() { group(&apps.get()) } else { filtered.get().into_iter().map(Tile::App).collect() }
    });
    let folder = RwSignal::new(None::<(String, Vec<AppEntry>)>);
    let pages = move || {
        let n = tiles.get().len();
        n.div_ceil(per_page()).max(1)
    };
    let go = move |d: i32| {
        let p = (page.get_untracked() as i32 + d).clamp(0, pages() as i32 - 1) as usize;
        page.set(p);
    };
    let on_key = move |e: ev::KeyboardEvent| match e.key().as_str() {
        "Escape" if folder.get_untracked().is_some() => folder.set(None),
        "Escape" => {
            if query.get_untracked().is_empty() { close() } else { query.set(String::new()); page.set(0); }
        }
        "Enter" => {
            if let Some(a) = filtered.get_untracked().first() {
                launch(a);
            }
        }
        "ArrowRight" if query.get_untracked().is_empty() => go(1),
        "ArrowLeft" if query.get_untracked().is_empty() => go(-1),
        _ => {}
    };
    let on_wheel = move |e: ev::WheelEvent| {
        let now = js_sys::Date::now();
        if now - last_wheel.get_value() < 450.0 {
            return;
        }
        let d = if e.delta_y().abs() > e.delta_x().abs() { e.delta_y() } else { e.delta_x() };
        if d.abs() < 8.0 {
            return;
        }
        last_wheel.set_value(now);
        go(if d > 0.0 { 1 } else { -1 });
    };
    let on_bg = move |e: ev::MouseEvent| {
        if folder.get_untracked().is_some() {
            let target = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok());
            if target.is_some_and(|el| el.closest(".lp-folder-panel").ok().flatten().is_none()) {
                folder.set(None);
            }
            return;
        }
        // Clicking empty space closes (like macOS).
        let target = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok());
        if target.is_some_and(|el| el.closest(".lp-tile, .lp-search, .lp-dots, .lp-winstart, .lp-folder-panel").ok().flatten().is_none()) {
            close();
        }
    };

    view! {
        <div class="lp-root" class:open=move || open.get() on:click=on_bg on:wheel=on_wheel on:keydown=on_key>
            <div class="lp-search">
                <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"><circle cx="7" cy="7" r="4.6"/><path d="M10.5 10.5 14 14"/></svg>
                <input node_ref=input type="text" placeholder=t("lp.search") prop:value=move || query.get()
                    on:input=move |e| { query.set(event_target_value(&e)); page.set(0); } />
            </div>
            <div class="lp-viewport">
                <div class="lp-track" style=move || format!("transform: translateX({}%)", -(page.get() as f64) * 100.0)>
                    {move || {
                        let list = tiles.get();
                        let per = per_page();
                        let c = cols();
                        let r = rows();
                        let chunks: Vec<Vec<Tile>> = if list.is_empty() { vec![vec![]] } else { list.chunks(per).map(|c| c.to_vec()).collect() };
                        chunks.into_iter().map(|chunk| view! {
                            <div class="lp-page" style=format!("grid-template-columns: repeat({c}, 112px); grid-template-rows: repeat({r}, 112px)")>
                                {chunk.into_iter().enumerate().map(|(i, tile)| {
                                    let delay = format!("--d:{}ms", (i as u32 * 8).min(240));
                                    match tile {
                                        Tile::App(a) => {
                                            let a2 = a.clone();
                                            view! {
                                                <div class="lp-tile" style=delay on:click=move |_| launch(&a2) title=a.name.clone()>
                                                    <div class="lp-icon"><AppIcon path=a.path.clone() name=a.name.clone() /></div>
                                                    <span class="lp-name">{a.name.clone()}</span>
                                                </div>
                                            }.into_any()
                                        }
                                        Tile::Folder(name, list) => {
                                            let (n2, l2) = (name.clone(), list.clone());
                                            view! {
                                                <div class="lp-tile" style=delay title=name.clone() on:click=move |e: ev::MouseEvent| { e.stop_propagation(); folder.set(Some((n2.clone(), l2.clone()))) }>
                                                    <div class="lp-icon lp-folder-icon">
                                                        {list.iter().take(4).map(|a| view! { <div class="lp-mini"><AppIcon path=a.path.clone() name=a.name.clone() /></div> }).collect_view()}
                                                    </div>
                                                    <span class="lp-name">{name.clone()}</span>
                                                </div>
                                            }.into_any()
                                        }
                                    }
                                }).collect_view()}
                            </div>
                        }).collect_view()
                    }}
                </div>
            </div>
            <div class="lp-dots">
                {move || (0..pages()).map(|i| view! {
                    <button class="lp-dot" class:on=move || page.get() == i on:click=move |_| page.set(i)></button>
                }).collect_view()}
            </div>
            {move || folder.get().map(|(name, list)| view! {
                <div class="lp-folder-back">
                    <div class="lp-folder-panel">
                        <div class="lp-folder-name">{name}</div>
                        <div class="lp-folder-grid">
                            {list.into_iter().map(|a| {
                                let a2 = a.clone();
                                view! {
                                    <div class="lp-tile lp-in-folder" on:click=move |_| { folder.set(None); launch(&a2) } title=a.name.clone()>
                                        <div class="lp-icon"><AppIcon path=a.path.clone() name=a.name.clone() /></div>
                                        <span class="lp-name">{a.name.clone()}</span>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    </div>
                </div>
            })}
            <button class="lp-winstart" on:click=move |_| { call("windows_start", json!({})); close(); }>
                {t("lp.winstart")}
            </button>
        </div>
    }
}

// ======================= Spotlight =======================

#[derive(Clone, PartialEq)]
enum Res {
    Calc(String),
    App(AppEntry),
    Web(String),
}

#[component]
pub fn Spotlight() -> impl IntoView {
    let apps = RwSignal::new(Vec::<AppEntry>::new());
    let query = RwSignal::new(String::new());
    let sel = RwSignal::new(0usize);
    // The window is only created when it is being shown, so start visible.
    let open = RwSignal::new(true);
    let input = NodeRef::<leptos::html::Input>::new();
    let panel = NodeRef::<leptos::html::Div>::new();

    let close = move || {
        open.set(false);
        hide_window(140);
    };
    load_apps(apps);
    if tauri::is_tauri() {
        tauri::listen("launcher-open", move |_: serde_json::Value| {
            query.set(String::new());
            sel.set(0);
            load_apps(apps);
            open.set(true);
            focus_input(input);
        });
        tauri::listen("launcher-close", move |_: serde_json::Value| close());
        let _ = window_event_listener(ev::blur, move |_| close());
    }
    focus_input(input);

    let results = Memo::new(move |_| {
        let q = query.get();
        let q = q.trim();
        let mut v = Vec::new();
        if q.is_empty() {
            return v;
        }
        if let Some(x) = calc::calculate(q) {
            v.push(Res::Calc(calc::format_number(x)));
        } else if let Some(c) = calc::convert(q) {
            v.push(Res::Calc(c));
        }
        v.extend(search(&apps.get(), q).into_iter().take(7).map(Res::App));
        v.push(Res::Web(q.to_string()));
        v
    });
    // Window follows the panel height.
    Effect::new(move |_| {
        results.track();
        if !tauri::is_tauri() {
            return;
        }
        request_animation_frame(move || {
            if let Some(p) = panel.get_untracked() {
                let h = p.get_bounding_client_rect().height() + 24.0;
                call("spotlight_resize", json!({ "height": h }));
            }
        });
    });
    let run = move |r: &Res| {
        match r {
            Res::Calc(text) => {
                let value = text.split(' ').next().unwrap_or(text).to_string();
                if let Some(w) = web_sys::window() {
                    let _ = w.navigator().clipboard().write_text(&value);
                }
            }
            Res::App(a) => call("app_open", json!({ "target": a.path })),
            Res::Web(q) => {
                let enc: String = js_sys::encode_uri_component(q).into();
                call("app_open", json!({ "target": format!("https://www.google.com/search?q={enc}") }));
            }
        }
        close();
    };
    let on_key = move |e: ev::KeyboardEvent| {
        let n = results.get_untracked().len();
        match e.key().as_str() {
            "Escape" => close(),
            "ArrowDown" if n > 0 => { e.prevent_default(); sel.set((sel.get_untracked() + 1) % n); }
            "ArrowUp" if n > 0 => { e.prevent_default(); sel.set((sel.get_untracked() + n - 1) % n); }
            "Enter" => {
                if let Some(r) = results.get_untracked().get(sel.get_untracked()) {
                    run(r);
                }
            }
            _ => {}
        }
    };

    view! {
        <div class="sp-panel" class:open=move || open.get() node_ref=panel on:keydown=on_key>
            <div class="sp-input">
                <svg width="20" height="20" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><circle cx="7" cy="7" r="4.6"/><path d="M10.5 10.5 14 14"/></svg>
                <input node_ref=input type="text" placeholder=t("sp.placeholder") prop:value=move || query.get()
                    on:input=move |e| { query.set(event_target_value(&e)); sel.set(0); } />
            </div>
            <Show when=move || !results.get().is_empty()>
                <div class="sp-results">
                    {move || results.get().into_iter().enumerate().map(|(i, r)| {
                        let r2 = r.clone();
                        let body = match &r {
                            Res::Calc(v) => view! {
                                <div class="sp-ico sp-ico-calc">"="</div>
                                <div class="sp-text"><b class="sp-big">{v.clone()}</b><small>{t("sp.calc")}</small></div>
                                <span class="sp-hint">{t("sp.copy")}</span>
                            }.into_any(),
                            Res::App(a) => view! {
                                <div class="sp-ico"><AppIcon path=a.path.clone() name=a.name.clone() /></div>
                                <div class="sp-text"><b>{a.name.clone()}</b><small>{t("sp.app")}</small></div>
                            }.into_any(),
                            Res::Web(q) => view! {
                                <div class="sp-ico sp-ico-web">
                                    <svg width="18" height="18" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4"><circle cx="8" cy="8" r="6"/><path d="M2 8h12M8 2c2 2 2 10 0 12M8 2c-2 2-2 10 0 12"/></svg>
                                </div>
                                <div class="sp-text"><b>{format!("„{q}”")}</b><small>{t("sp.web")}</small></div>
                            }.into_any(),
                        };
                        view! {
                            <div class="sp-row" class:sel=move || sel.get() == i
                                on:mousemove=move |_| if sel.get_untracked() != i { sel.set(i) }
                                on:click=move |_| run(&r2)>
                                {body}
                            </div>
                        }
                    }).collect_view()}
                </div>
            </Show>
        </div>
    }
}
