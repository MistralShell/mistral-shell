//! Widgets on the desktop: cards you can drag anywhere. Each widget keeps its
//! own data (notes, to-dos, city…) inside its JSON object in the settings.

use crate::i18n::{is_polish, t};
use crate::model::SettingsData;
use crate::tauri::{self, invoke};
use crate::themes;
use crate::widgets::{self, WidgetData};
use leptos::ev;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{json, Value};
use std::time::Duration;
use wasm_bindgen::{JsCast, JsValue};

/// (kind, name key, icon)
pub const DESK_KINDS: &[(&str, &str, &str)] = &[
    ("clock", "d.clock", "◷"),
    ("weather", "d.weather", "☀"),
    ("notes", "d.notes", "✎"),
    ("todo", "d.todo", "☑"),
    ("pomodoro", "d.pomodoro", "◴"),
    ("countdown", "d.countdown", "⌛"),
    ("stats", "d.stats", "◔"),
    ("media", "d.media", "♫"),
];

pub fn new_widget(kind: &str, index: usize) -> Value {
    let col = (index % 4) as f64;
    let row = (index / 4) as f64;
    let mut w = json!({
        "id": format!("{}-{}", kind, js_sys::Date::now() as u64),
        "kind": kind,
        "x": 40.0 + col * 290.0,
        "y": 40.0 + row * 230.0,
    });
    let o = w.as_object_mut().unwrap();
    match kind {
        "weather" => { o.insert("city".into(), json!(if is_polish() { "Warszawa" } else { "London" })); }
        "clock" => { o.insert("zones".into(), json!(["Europe/London", "America/New_York", "Asia/Tokyo"])); }
        "notes" => { o.insert("text".into(), json!("")); }
        "todo" => { o.insert("items".into(), json!([])); }
        "countdown" => {
            o.insert("title".into(), json!(if is_polish() { "Wakacje" } else { "Holidays" }));
            o.insert("date".into(), json!("2027-07-01"));
        }
        _ => {}
    }
    w
}

pub fn preview_widgets() -> Vec<Value> {
    ["clock", "weather", "todo", "pomodoro", "notes", "countdown", "stats", "media"]
        .iter()
        .enumerate()
        .map(|(i, k)| new_widget(k, i))
        .collect()
}

fn save(list: &[Value]) {
    if !tauri::is_tauri() {
        return;
    }
    let list = list.to_vec();
    spawn_local(async move {
        let _ = invoke::<()>("desk_save", json!({ "widgets": list })).await;
    });
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or_default().to_string()
}

#[component]
pub fn Desk() -> impl IntoView {
    let list = RwSignal::new(if tauri::is_tauri() { Vec::new() } else { preview_widgets() });
    let data = WidgetData::new();
    let root = NodeRef::<leptos::html::Div>::new();

    let load = move |st: SettingsData| {
        themes::apply(&themes::resolve(&st));
        list.set(st.desk_widgets);
    };
    if tauri::is_tauri() {
        spawn_local(async move {
            if let Ok(st) = invoke::<SettingsData>("get_settings", ()).await {
                load(st);
            }
        });
        tauri::listen("settings-changed", load);
    } else {
        themes::apply(&themes::resolve(&SettingsData::default()));
    }

    // Only the cards are part of the window (click-through elsewhere).
    let last_rects = StoredValue::new(String::new());
    let drag = StoredValue::new(None::<(String, f64, f64, f64, f64)>); // id, start mouse, start pos


    let report = move || {
        if !tauri::is_tauri() {
            return;
        }
        request_animation_frame(move || {
            let Some(r) = root.get_untracked() else { return };
            let mut rects = Vec::new();
            if let Ok(nodes) = r.query_selector_all(".dk-card") {
                for i in 0..nodes.length() {
                    if let Some(el) = nodes.item(i).and_then(|n| n.dyn_into::<web_sys::Element>().ok()) {
                        let b = el.get_bounding_client_rect();
                        rects.push(json!({ "x": b.x(), "y": b.y(), "w": b.width(), "h": b.height() }));
                    }
                }
            }
            // Only tell the backend when something moved or grew.
            let key = serde_json::to_string(&rects).unwrap_or_default();
            if key == last_rects.get_value() {
                return;
            }
            last_rects.set_value(key);
            spawn_local(async move {
                let _ = invoke::<()>("set_region", json!({ "rects": rects, "pad": 14.0 })).await;
            });
        });
    };
    // Cards change size when data arrives (weather, to-dos…): keep the shape in sync.
    let _keep = set_interval_with_handle(move || if drag.get_value().is_none() { report() }, Duration::from_millis(500));
    Effect::new(move |_| {
        list.track();
        report();
    });

    // Update one widget's data and save.
    let update = move |id: String, f: Box<dyn Fn(&mut serde_json::Map<String, Value>)>| {
        list.update(|l| {
            if let Some(o) = l.iter_mut().find(|w| s(w, "id") == id).and_then(|w| w.as_object_mut()) {
                f(o);
            }
        });
        save(&list.get_untracked());
    };

    // ----- dragging cards by their header -----
    let _ = window_event_listener(ev::pointermove, move |e: ev::PointerEvent| {
        let Some((id, mx, my, x0, y0)) = drag.get_value() else { return };
        let (w, h) = web_sys::window()
            .map(|w| (w.inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(1920.0), w.inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(1080.0)))
            .unwrap_or((1920.0, 1080.0));
        let x = (x0 + e.client_x() as f64 - mx).clamp(0.0, w - 120.0);
        let y = (y0 + e.client_y() as f64 - my).clamp(0.0, h - 60.0);
        list.update(|l| {
            if let Some(o) = l.iter_mut().find(|w| s(w, "id") == id).and_then(|w| w.as_object_mut()) {
                o.insert("x".into(), json!(x));
                o.insert("y".into(), json!(y));
            }
        });
    });
    let _ = window_event_listener(ev::pointerup, move |_| {
        if drag.get_value().is_some() {
            drag.set_value(None);
            save(&list.get_untracked());
            report();
        }
    });

    let ids = move || list.get().into_iter().map(|w| s(&w, "id")).collect::<Vec<_>>();
    view! {
        <div class="dk-root" node_ref=root>
            <For each=ids key=|id: &String| id.clone() let:id>
                {
                    let id2 = id.clone();
                    let w = Memo::new(move |_| list.get().into_iter().find(|w| s(w, "id") == id2).unwrap_or(Value::Null));
                    let kind = s(&w.get_untracked(), "kind");
                    let title = DESK_KINDS.iter().find(|k| k.0 == kind).map(|k| t(k.1)).unwrap_or("?");
                    let idd = id.clone();
                    let start = move |e: ev::PointerEvent| {
                        if e.button() != 0 { return; }
                        let v = w.get_untracked();
                        let x = v.get("x").and_then(|x| x.as_f64()).unwrap_or(0.0);
                        let y = v.get("y").and_then(|x| x.as_f64()).unwrap_or(0.0);
                        drag.set_value(Some((idd.clone(), e.client_x() as f64, e.client_y() as f64, x, y)));
                        // Keep getting the mouse even outside the card while dragging.
                        if let Some(t) = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) {
                            let _ = t.set_pointer_capture(e.pointer_id());
                        }
                        last_rects.set_value(String::new()); // force a fresh shape after the drag
                        last_rects.set_value(String::new());
                        if tauri::is_tauri() {
                            let win = web_sys::window().unwrap();
                            let iw = win.inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
                            let ih = win.inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
                            spawn_local(async move {
                                let _ = invoke::<()>("set_region", json!({ "rects": [{ "x": 0.0, "y": 0.0, "w": iw, "h": ih }], "pad": 0.0 })).await;
                            });
                        }
                    };
                    let body = desk_body(kind.clone(), id.clone(), w, data, update);
                    view! {
                        <div class=format!("dk-card dk-{kind}")
                            style=move || {
                                let v = w.get();
                                format!("left:{}px;top:{}px", v.get("x").and_then(|x| x.as_f64()).unwrap_or(0.0), v.get("y").and_then(|x| x.as_f64()).unwrap_or(0.0))
                            }>
                            <div class="dk-head" on:pointerdown=start>
                                <span>{title}</span>
                            </div>
                            <div class="dk-body">{body}</div>
                        </div>
                    }
                }
            </For>
        </div>
    }
}

fn desk_body(
    kind: String,
    id: String,
    w: Memo<Value>,
    data: WidgetData,
    update: impl Fn(String, Box<dyn Fn(&mut serde_json::Map<String, Value>)>) + Copy + Send + Sync + 'static,
) -> AnyView {
    match kind.as_str() {
        "clock" => clock_widget(w).into_any(),
        "weather" => weather_widget(id, w, update).into_any(),
        "notes" => {
            let timer = StoredValue::new(None::<TimeoutHandle>);
            view! {
                <textarea class="dk-notes-text" placeholder=t("d.notes.ph") prop:value=move || s(&w.get_untracked(), "text")
                    on:input=move |e| {
                        let v = event_target_value(&e);
                        let id = id.clone();
                        if let Some(h) = timer.get_value() { h.clear(); }
                        let h = set_timeout_with_handle(move || update(id.clone(), Box::new(move |o| { o.insert("text".into(), json!(v.clone())); })), Duration::from_millis(500)).ok();
                        timer.set_value(h);
                    }></textarea>
            }.into_any()
        }
        "todo" => todo_widget(id, w, update).into_any(),
        "pomodoro" => pomodoro_widget().into_any(),
        "countdown" => countdown_widget(id, w, update).into_any(),
        "stats" => view! {
            <div class="dk-stats">
                {move || {
                    let st = data.stats.get();
                    let rows = [("CPU", st.cpu, format!("{:.0}%", st.cpu)),
                        ("RAM", st.ram, format!("{:.1} / {:.0} GB", st.ram_used_gb, st.ram_total_gb)),
                        (if is_polish() { "Dysk" } else { "Disk" }, if st.disk_total_gb > 0.0 { 100.0 - st.disk_free_gb / st.disk_total_gb * 100.0 } else { 0.0 },
                            format!("{:.0} GB {}", st.disk_free_gb, if is_polish() { "wolne" } else { "free" }))];
                    rows.into_iter().map(|(n, pct, txt)| view! {
                        <div class="dk-stat">
                            <div class="dk-stat-top"><b>{n}</b><small>{txt}</small></div>
                            <div class="ms-bar"><i style=format!("width:{:.0}%;background:var(--ms-accent)", pct.clamp(0.0, 100.0))></i></div>
                        </div>
                    }).collect_view()
                }}
            </div>
        }.into_any(),
        "media" => view! { <div class="dk-media">{widgets::render("media", data, Callback::new(|_| {}))}</div> }.into_any(),
        _ => view! { <span>"?"</span> }.into_any(),
    }
}

// ---------- clock with world clocks ----------

fn time_in(zone: &str) -> String {
    let d = js_sys::Date::new_0();
    let opts = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&opts, &"timeZone".into(), &zone.into());
    let _ = js_sys::Reflect::set(&opts, &"hour".into(), &"2-digit".into());
    let _ = js_sys::Reflect::set(&opts, &"minute".into(), &"2-digit".into());
    let _ = js_sys::Reflect::set(&opts, &"hour12".into(), &JsValue::FALSE);
    d.to_locale_time_string_with_options(if is_polish() { "pl-PL" } else { "en-GB" }, &opts).into()
}

fn clock_widget(w: Memo<Value>) -> impl IntoView {
    let now = RwSignal::new(js_sys::Date::now());
    let _t = set_interval_with_handle(move || now.set(js_sys::Date::now()), Duration::from_secs(1));
    view! {
        <div class="dk-clock">
            <div class="dk-big">{move || { now.track(); let d = js_sys::Date::new_0(); format!("{:02}:{:02}", d.get_hours(), d.get_minutes()) }}</div>
            <div class="dk-zones">
                {move || {
                    now.track();
                    w.get().get("zones").and_then(|z| z.as_array()).cloned().unwrap_or_default().into_iter().filter_map(|z| z.as_str().map(String::from)).map(|z| {
                        let city = z.rsplit('/').next().unwrap_or(&z).replace('_', " ");
                        view! { <div class="dk-zone"><span>{city}</span><b>{time_in(&z)}</b></div> }
                    }).collect_view()
                }}
            </div>
        </div>
    }
}

// ---------- weather (Open-Meteo, no account needed) ----------

async fn fetch_json(url: &str) -> Option<Value> {
    let win = web_sys::window()?;
    let resp: web_sys::Response = wasm_bindgen_futures::JsFuture::from(win.fetch_with_str(url)).await.ok()?.dyn_into().ok()?;
    let js = wasm_bindgen_futures::JsFuture::from(resp.json().ok()?).await.ok()?;
    serde_wasm_bindgen::from_value(js).ok()
}

fn weather_icon(code: i64) -> &'static str {
    match code {
        0 => "☀️",
        1 | 2 => "🌤️",
        3 => "☁️",
        45 | 48 => "🌫️",
        51..=67 | 80..=82 => "🌧️",
        71..=77 | 85 | 86 => "🌨️",
        95..=99 => "⛈️",
        _ => "🌡️",
    }
}

fn weather_widget(
    id: String,
    w: Memo<Value>,
    update: impl Fn(String, Box<dyn Fn(&mut serde_json::Map<String, Value>)>) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let wx = RwSignal::new(None::<Value>);
    let place = RwSignal::new(String::new());
    let editing = RwSignal::new(false);
    let load = move |city: String| {
        if city.trim().is_empty() {
            return;
        }
        spawn_local(async move {
            let enc: String = js_sys::encode_uri_component(&city).into();
            let lang = if is_polish() { "pl" } else { "en" };
            let Some(geo) = fetch_json(&format!("https://geocoding-api.open-meteo.com/v1/search?name={enc}&count=1&language={lang}")).await else { return };
            let Some(g) = geo.get("results").and_then(|r| r.get(0)).cloned() else { return };
            let (lat, lon) = (g.get("latitude").and_then(|v| v.as_f64()).unwrap_or(0.0), g.get("longitude").and_then(|v| v.as_f64()).unwrap_or(0.0));
            place.set(g.get("name").and_then(|v| v.as_str()).unwrap_or(&city).to_string());
            let url = format!("https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,weather_code,wind_speed_10m&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=4");
            if let Some(f) = fetch_json(&url).await {
                wx.set(Some(f));
            }
        });
    };
    load(s(&w.get_untracked(), "city"));
    let _t = set_interval_with_handle(move || load(s(&w.get_untracked(), "city")), Duration::from_secs(900));
    let days: &[&str] = if is_polish() { &["nd", "pn", "wt", "śr", "cz", "pt", "sb"] } else { &["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"] };
    view! {
        <div class="dk-weather">
            {move || if editing.get() {
                let id = id.clone();
                view! {
                    <input class="ms-input dk-city-input" type="text" prop:value=s(&w.get_untracked(), "city") placeholder=t("d.city")
                        on:keydown=move |e: ev::KeyboardEvent| if e.key() == "Enter" {
                            let v = event_target_value(&e);
                            editing.set(false);
                            let v2 = v.clone();
                            update(id.clone(), Box::new(move |o| { o.insert("city".into(), json!(v2.clone())); }));
                            load(v);
                        } />
                }.into_any()
            } else {
                view! { <button class="dk-city" title=t("d.city") on:click=move |_| editing.set(true)>{move || { let p = place.get(); if p.is_empty() { s(&w.get(), "city") } else { p } }}</button> }.into_any()
            }}
            {move || match wx.get() {
                None => view! { <div class="dk-dim">{t("d.loading")}</div> }.into_any(),
                Some(f) => {
                    let cur = f.get("current").cloned().unwrap_or(Value::Null);
                    let temp = cur.get("temperature_2m").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let code = cur.get("weather_code").and_then(|v| v.as_i64()).unwrap_or(0);
                    let wind = cur.get("wind_speed_10m").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let d = f.get("daily").cloned().unwrap_or(Value::Null);
                    let arr = |k: &str| d.get(k).and_then(|v| v.as_array()).cloned().unwrap_or_default();
                    let (times, codes, maxs, mins) = (arr("time"), arr("weather_code"), arr("temperature_2m_max"), arr("temperature_2m_min"));
                    view! {
                        <div class="dk-wx-now">
                            <span class="dk-wx-ico">{weather_icon(code)}</span>
                            <span class="dk-wx-temp">{format!("{temp:.0}°")}</span>
                            <small>{format!("{wind:.0} km/h")}</small>
                        </div>
                        <div class="dk-wx-days">
                            {(1..times.len().min(4)).map(|i| {
                                let date = js_sys::Date::new(&JsValue::from_str(times[i].as_str().unwrap_or("")));
                                view! {
                                    <div class="dk-wx-day">
                                        <small>{days[(date.get_day() as usize) % 7]}</small>
                                        <span>{weather_icon(codes.get(i).and_then(|v| v.as_i64()).unwrap_or(0))}</span>
                                        <b>{format!("{:.0}°", maxs.get(i).and_then(|v| v.as_f64()).unwrap_or(0.0))}</b>
                                        <small>{format!("{:.0}°", mins.get(i).and_then(|v| v.as_f64()).unwrap_or(0.0))}</small>
                                    </div>
                                }
                            }).collect_view()}
                        </div>
                    }.into_any()
                }
            }}
        </div>
    }
}

// ---------- to-do ----------

fn todo_widget(
    id: String,
    w: Memo<Value>,
    update: impl Fn(String, Box<dyn Fn(&mut serde_json::Map<String, Value>)>) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let new_text = RwSignal::new(String::new());
    let items = move || w.get().get("items").and_then(|i| i.as_array()).cloned().unwrap_or_default();
    let id_add = id.clone();
    view! {
        <div class="dk-todo">
            <div class="dk-todo-list">
                {move || items().into_iter().enumerate().map(|(i, it)| {
                    let done = it.get("done").and_then(|d| d.as_bool()).unwrap_or(false);
                    let (id1, id2) = (id.clone(), id.clone());
                    view! {
                        <div class="dk-todo-item" class:done=done>
                            <button class="dk-check" on:click=move |_| update(id1.clone(), Box::new(move |o| {
                                if let Some(a) = o.get_mut("items").and_then(|a| a.as_array_mut()) {
                                    if let Some(x) = a.get_mut(i).and_then(|x| x.as_object_mut()) {
                                        let d = x.get("done").and_then(|d| d.as_bool()).unwrap_or(false);
                                        x.insert("done".into(), json!(!d));
                                    }
                                }
                            }))>{if done { "✓" } else { "" }}</button>
                            <span>{s(&it, "text")}</span>
                            <button class="dk-x" on:click=move |_| update(id2.clone(), Box::new(move |o| {
                                if let Some(a) = o.get_mut("items").and_then(|a| a.as_array_mut()) { if i < a.len() { a.remove(i); } }
                            }))>"×"</button>
                        </div>
                    }
                }).collect_view()}
            </div>
            <input class="ms-input dk-todo-add" type="text" placeholder=t("d.todo.ph") prop:value=move || new_text.get()
                on:input=move |e| new_text.set(event_target_value(&e))
                on:keydown=move |e: ev::KeyboardEvent| if e.key() == "Enter" {
                    let text = new_text.get_untracked().trim().to_string();
                    if !text.is_empty() {
                        new_text.set(String::new());
                        update(id_add.clone(), Box::new(move |o| {
                            let a = o.entry("items").or_insert(json!([]));
                            if let Some(a) = a.as_array_mut() { a.push(json!({ "text": text.clone(), "done": false })); }
                        }));
                    }
                } />
        </div>
    }
}

// ---------- pomodoro ----------

fn pomodoro_widget() -> impl IntoView {
    const WORK: f64 = 25.0 * 60.0;
    const REST: f64 = 5.0 * 60.0;
    let left = RwSignal::new(WORK);
    let running = RwSignal::new(false);
    let resting = RwSignal::new(false);
    let _t = set_interval_with_handle(move || {
        if !running.get_untracked() { return; }
        let l = left.get_untracked() - 1.0;
        if l <= 0.0 {
            let r = !resting.get_untracked();
            resting.set(r);
            left.set(if r { REST } else { WORK });
        } else {
            left.set(l);
        }
    }, Duration::from_secs(1));
    let total = move || if resting.get() { REST } else { WORK };
    view! {
        <div class="dk-pomo">
            <svg class="dk-ring" width="110" height="110" viewBox="0 0 110 110">
                <circle cx="55" cy="55" r="48" fill="none" stroke="rgba(255,255,255,.1)" stroke-width="7"/>
                <circle cx="55" cy="55" r="48" fill="none" stroke=move || if resting.get() { "#4ade80" } else { "var(--ms-accent)" } stroke-width="7"
                    stroke-linecap="round" transform="rotate(-90 55 55)" stroke-dasharray="301.6"
                    stroke-dashoffset=move || format!("{:.1}", 301.6 * (1.0 - left.get() / total())) style="transition: stroke-dashoffset 1s linear"/>
                <text x="55" y="53" text-anchor="middle" class="dk-pomo-time">{move || format!("{:02}:{:02}", (left.get() / 60.0) as u32, (left.get() % 60.0) as u32)}</text>
                <text x="55" y="72" text-anchor="middle" class="dk-pomo-sub">{move || if resting.get() { t("d.rest") } else { t("d.focus") }}</text>
            </svg>
            <div class="dk-pomo-btns">
                <button class="ms-btn primary" on:click=move |_| running.update(|r| *r = !*r)>{move || if running.get() { t("d.pause") } else { t("d.start") }}</button>
                <button class="ms-btn" on:click=move |_| { running.set(false); resting.set(false); left.set(WORK); }>{t("d.reset")}</button>
            </div>
        </div>
    }
}

// ---------- countdown ----------

fn countdown_widget(
    id: String,
    w: Memo<Value>,
    update: impl Fn(String, Box<dyn Fn(&mut serde_json::Map<String, Value>)>) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let editing = RwSignal::new(false);
    let days = move || {
        let target = js_sys::Date::new(&JsValue::from_str(&format!("{}T00:00:00", s(&w.get(), "date"))));
        let diff = (target.get_time() - js_sys::Date::now()) / 86_400_000.0;
        diff.ceil().max(0.0) as i64
    };
    view! {
        <div class="dk-count">
            {move || if editing.get() {
                let (id1, id2) = (id.clone(), id.clone());
                view! {
                    <input class="ms-input" type="text" prop:value=s(&w.get_untracked(), "title")
                        on:change=move |e| { let v = event_target_value(&e); update(id1.clone(), Box::new(move |o| { o.insert("title".into(), json!(v.clone())); })); } />
                    <input class="ms-input" type="date" prop:value=s(&w.get_untracked(), "date")
                        on:change=move |e| { let v = event_target_value(&e); update(id2.clone(), Box::new(move |o| { o.insert("date".into(), json!(v.clone())); })); } />
                    <button class="ms-btn primary" on:click=move |_| editing.set(false)>"OK"</button>
                }.into_any()
            } else {
                view! {
                    <div class="dk-count-n" on:dblclick=move |_| editing.set(true) title=t("d.edit")>{days}</div>
                    <div class="dk-count-t">{move || format!("{} {}", t("d.days"), s(&w.get(), "title"))}</div>
                    <button class="ms-link-btn" on:click=move |_| editing.set(true)>{t("d.edit")}</button>
                }.into_any()
            }}
        </div>
    }
}
