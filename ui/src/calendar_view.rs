//! Clock & calendar flyout (opens from the clock chip in the dock).

use crate::i18n::{is_polish, t};
use crate::tauri::{self, invoke};
use leptos::ev;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Event {
    pub id: u64,
    pub date: String,
    pub time: String,
    pub title: String,
}

const MONTHS_EN: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August",
    "September", "October", "November", "December"];
const MONTHS_PL: [&str; 12] = ["styczeń", "luty", "marzec", "kwiecień", "maj", "czerwiec", "lipiec", "sierpień",
    "wrzesień", "październik", "listopad", "grudzień"];
const MONTHS_PL_GEN: [&str; 12] = ["stycznia", "lutego", "marca", "kwietnia", "maja", "czerwca", "lipca",
    "sierpnia", "września", "października", "listopada", "grudnia"];
const DAYS_EN: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const DAYS_PL: [&str; 7] = ["niedziela", "poniedziałek", "wtorek", "środa", "czwartek", "piątek", "sobota"];

fn ymd(y: i32, m: u32, d: u32) -> String {
    format!("{y:04}-{:02}-{d:02}", m + 1)
}

fn days_in_month(y: i32, m: u32) -> u32 {
    js_sys::Date::new_with_year_month_day(y as u32, m as i32 + 1, 0).get_date()
}

fn today() -> (i32, u32, u32) {
    let d = js_sys::Date::new_0();
    (d.get_full_year() as i32, d.get_month(), d.get_date())
}

fn time_text() -> String {
    let d = js_sys::Date::new_0();
    format!("{:02}:{:02}:{:02}", d.get_hours(), d.get_minutes(), d.get_seconds())
}

fn long_date(y: i32, m: u32, d: u32) -> String {
    let dow = js_sys::Date::new_with_year_month_day(y as u32, m as i32, d as i32).get_day() as usize;
    if is_polish() {
        format!("{}, {} {} {}", DAYS_PL[dow], d, MONTHS_PL_GEN[m as usize], y)
    } else {
        format!("{}, {} {}, {}", DAYS_EN[dow], MONTHS_EN[m as usize], d, y)
    }
}

#[component]
pub fn CalendarFlyout() -> impl IntoView {
    let pl = is_polish();
    let (ty, tm, td) = today();
    let view_month = RwSignal::new((ty, tm));
    let selected = RwSignal::new(ymd(ty, tm, td));
    let clock = RwSignal::new(time_text());
    let events = RwSignal::new(Vec::<Event>::new());
    let new_time = RwSignal::new(String::new());
    let new_title = RwSignal::new(String::new());

    let reload = move || {
        if !tauri::is_tauri() {
            return;
        }
        spawn_local(async move {
            if let Ok(v) = invoke::<Vec<Event>>("events_list", ()).await {
                events.set(v);
            }
        });
    };
    reload();
    tauri::listen("events-changed", move |_: serde_json::Value| reload());
    // Each time the panel opens, jump back to today.
    tauri::listen("flyout-kind", move |_: String| {
        let (y, m, d) = today();
        view_month.set((y, m));
        selected.set(ymd(y, m, d));
    });

    let _timer = set_interval_with_handle(move || clock.set(time_text()), Duration::from_secs(1));
    let _ = window_event_listener(ev::blur, |_| {
        if tauri::is_tauri() {
            tauri::window_call("hide")
        }
    });
    let _ = window_event_listener(ev::keydown, |e: ev::KeyboardEvent| {
        if e.key() == "Escape" {
            tauri::window_call("hide")
        }
    });

    let add = move || {
        let title = new_title.get_untracked().trim().to_string();
        if title.is_empty() {
            return;
        }
        let (date, time) = (selected.get_untracked(), new_time.get_untracked());
        new_title.set(String::new());
        if tauri::is_tauri() {
            spawn_local(async move {
                if let Ok(v) = invoke::<Vec<Event>>("event_add", json!({ "date": date, "time": time, "title": title })).await {
                    events.set(v);
                }
            });
        } else {
            events.update(|v| v.push(Event { id: v.len() as u64 + 1, date, time, title }));
        }
    };
    let remove = move |id: u64| {
        if tauri::is_tauri() {
            spawn_local(async move {
                if let Ok(v) = invoke::<Vec<Event>>("event_remove", json!({ "id": id })).await {
                    events.set(v);
                }
            });
        } else {
            events.update(|v| v.retain(|e| e.id != id));
        }
    };

    let shift = move |delta: i32| {
        view_month.update(|(y, m)| {
            let total = *y * 12 + *m as i32 + delta;
            *y = total.div_euclid(12);
            *m = total.rem_euclid(12) as u32;
        })
    };

    // Monday first in Polish, Sunday first in English.
    let week_start: u32 = if pl { 1 } else { 0 };
    let dow_names: Vec<&str> = if pl {
        vec!["PON", "WT", "ŚR", "CZW", "PT", "SOB", "NDZ"]
    } else {
        vec!["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"]
    };

    let cells = move || {
        let (y, m) = view_month.get();
        let first_dow = js_sys::Date::new_with_year_month_day(y as u32, m as i32, 1).get_day();
        let lead = (first_dow + 7 - week_start) % 7;
        let dim = days_in_month(y, m);
        let (py, pm) = if m == 0 { (y - 1, 11) } else { (y, m - 1) };
        let (ny, nm) = if m == 11 { (y + 1, 0) } else { (y, m + 1) };
        let pdim = days_in_month(py, pm);
        let mut out = Vec::with_capacity(42);
        for i in 0..42u32 {
            let (cy, cm, cd, other) = if i < lead {
                (py, pm, pdim - lead + i + 1, true)
            } else if i < lead + dim {
                (y, m, i - lead + 1, false)
            } else {
                (ny, nm, i - lead - dim + 1, true)
            };
            out.push((ymd(cy, cm, cd), cd, other));
        }
        out
    };

    view! {
        <div class="fly-root">
            <section class="fly-panel">
                <div class="fly-head">
                    <div class="fly-title">{move || {
                        let (y, m) = view_month.get();
                        let name = if pl { MONTHS_PL[m as usize] } else { MONTHS_EN[m as usize] };
                        let mut c = name.chars();
                        let cap = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
                        format!("{cap} {y}")
                    }}</div>
                    <div class="fly-legend"><span><i></i>{t("cal.events")}</span></div>
                    <button class="fly-iconbtn" on:click=move |_| shift(-1)>
                        <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="M10 3.5 5.5 8l4.5 4.5"/></svg>
                    </button>
                    <button class="fly-iconbtn" on:click=move |_| shift(1)>
                        <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="m6 3.5 4.5 4.5L6 12.5"/></svg>
                    </button>
                </div>
                <div class="cal-grid">
                    {dow_names.into_iter().map(|d| view! { <div class="cal-dow">{d}</div> }).collect_view()}
                    {move || {
                        let today_key = { let (y, m, d) = today(); ymd(y, m, d) };
                        cells().into_iter().map(|(key, day, other)| {
                            let k1 = key.clone();
                            let k2 = key.clone();
                            let k3 = key.clone();
                            let is_today = key == today_key;
                            view! {
                                <div class="cal-day" class:other=other class:today=is_today
                                    class:selected=move || selected.get() == k1
                                    class:has=move || events.with(|v| v.iter().any(|e| e.date == k2))
                                    on:click=move |_| selected.set(k3.clone())>
                                    {day}
                                </div>
                            }
                        }).collect_view()
                    }}
                </div>
            </section>
            <section class="fly-panel">
                <div class="fly-time">{move || clock.get()}</div>
                <div class="fly-date">{move || {
                    let (y, m, d) = today();
                    long_date(y, m, d)
                }}</div>
                <div class="fly-section">
                    <span>{move || {
                        let (y, m, d) = today();
                        if selected.get() == ymd(y, m, d) { t("cal.today").to_string() } else {
                            let s = selected.get();
                            let p: Vec<u32> = s.split('-').filter_map(|x| x.parse().ok()).collect();
                            if p.len() == 3 { long_date(p[0] as i32, p[1] - 1, p[2]) } else { s }
                        }
                    }}</span>
                    <small>{move || {
                        let n = events.with(|v| v.iter().filter(|e| e.date == selected.get()).count());
                        format!("{n} {}", if n == 1 { t("cal.event1") } else { t("cal.eventN") })
                    }}</small>
                </div>
                <div class="ev-list">
                    {move || {
                        let list: Vec<Event> = events.with(|v| v.iter().filter(|e| e.date == selected.get()).cloned().collect());
                        if list.is_empty() {
                            view! { <div class="ev-empty">{t("cal.none")}</div> }.into_any()
                        } else {
                            list.into_iter().map(|e| {
                                let id = e.id;
                                view! {
                                    <div class="ev">
                                        <span class="ev-time">{if e.time.is_empty() { t("cal.allday").to_string() } else { e.time.clone() }}</span>
                                        <span class="ev-badge">
                                            <svg width="12" height="12" viewBox="0 0 16 16" fill="currentColor"><rect x="2" y="3" width="12" height="11" rx="2.5"/></svg>
                                        </span>
                                        <span class="ev-title">{e.title.clone()}</span>
                                        <button class="fly-iconbtn" on:click=move |_| remove(id)>
                                            <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="M4 4l8 8M12 4l-8 8"/></svg>
                                        </button>
                                    </div>
                                }
                            }).collect_view().into_any()
                        }
                    }}
                </div>
                <div class="ev-add">
                    <input class="ms-input" type="time" prop:value=move || new_time.get()
                        on:input=move |e| new_time.set(event_target_value(&e)) />
                    <input class="ms-input grow" type="text" placeholder=t("cal.new")
                        prop:value=move || new_title.get()
                        on:input=move |e| new_title.set(event_target_value(&e))
                        on:keydown=move |e: ev::KeyboardEvent| if e.key() == "Enter" { add() } />
                    <button class="ms-round" on:click=move |_| add()>
                        <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M8 3v10M3 8h10"/></svg>
                    </button>
                </div>
            </section>
        </div>
    }
}
