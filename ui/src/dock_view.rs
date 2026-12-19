//! The dock (variant A): launch button + apps with magnification + widget chips.

use crate::i18n::t;
use crate::tauri::{self, invoke};
use leptos::ev;
use leptos::html::Div;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct DockApp {
    pub id: String,
    pub name: String,
    pub path: String,
    pub pinned: bool,
    pub running: bool,
    pub active: bool,
    pub windows: usize,
}

const BASE: f64 = 44.0; // icon size
const GAP: f64 = 8.0;
const GROW: f64 = 12.0; // extra px for the icon under the cursor
const REACH: f64 = 100.0; // how far the magnification spreads

fn magnified(index: usize, mouse: Option<f64>) -> f64 {
    let Some(x) = mouse else { return BASE };
    let center = index as f64 * (BASE + GAP) + BASE / 2.0;
    let d = (x - center).abs();
    if d >= REACH {
        BASE
    } else {
        let f = ((d / REACH * std::f64::consts::PI).cos() + 1.0) / 2.0; // smooth bell
        BASE + GROW * f
    }
}

/// Spring that drives the bulge in the dock's top edge.
#[derive(Clone, Copy, Default)]
struct Bulge {
    /// current bulge height (px, up), velocity, target height
    y: f64,
    v: f64,
    target: f64,
    /// current and target x (px from the pill's left edge)
    x: f64,
    tx: f64,
    last: f64,
    running: bool,
    hovering: bool,
}

const SHAPE_TOP: f64 = 30.0; // room above the pill for the bulge
const RADIUS: f64 = 18.0;
const BULGE_HALF: f64 = 50.0; // half width of the bulge

/// A small wave running along the top edge after a click.
#[derive(Clone, Copy)]
struct Ripple {
    x0: f64,
    dir: f64,
    amp: f64,
    born: f64,  // ms timestamp when it starts
}
const RIPPLE_LIFE: f64 = 900.0; // ms
const RIPPLE_SPEED: f64 = 0.16; // px per ms

/// Height of a ripple at `now` and its x position.
fn ripple_state(r: &Ripple, now: f64) -> Option<(f64, f64)> {
    let t = now - r.born;
    if t < 0.0 || t > RIPPLE_LIFE {
        return None;
    }
    let p = t / RIPPLE_LIFE;
    let h = r.amp * (std::f64::consts::PI * p).sin() * (1.0 - p * 0.5);
    Some((r.x0 + r.dir * RIPPLE_SPEED * t, h))
}

/// Pill outline as an SVG path. The top edge is the sum of soft bumps:
/// the main bulge at `x` (height `h`) plus the running ripples.
fn pill_path(w: f64, h_pill: f64, x: f64, h: f64, ripples: &[(f64, f64)]) -> String {
    let (r, y0) = (RADIUS, SHAPE_TOP);
    let bump = |d: f64, sigma: f64| (-(d / sigma) * (d / sigma)).exp();
    let mut d = format!("M{r},{y0}");
    let mut xs = r;
    while xs <= w - r {
        // fade bumps out near the rounded corners
        let edge = ((xs - r).min(w - r - xs) / 26.0).clamp(0.0, 1.0);
        let mut lift = h * bump(xs - x, BULGE_HALF * 0.62);
        for &(rx, rh) in ripples {
            lift += rh * bump(xs - rx, 20.0);
        }
        d.push_str(&format!(" L{xs:.1},{:.2}", y0 - lift.max(-3.0) * edge));
        xs += 3.0;
    }
    let (wr, yr, yb, ybr) = (w - r, y0 + r, y0 + h_pill, y0 + h_pill - r);
    d.push_str(&format!(
        " L{wr},{y0} A{r},{r} 0 0 1 {w},{yr} L{w},{ybr} A{r},{r} 0 0 1 {wr},{yb} L{r},{yb} \
         A{r},{r} 0 0 1 0,{ybr} L0,{yr} A{r},{r} 0 0 1 {r},{y0} Z"
    ));
    d
}

fn clock_text() -> (String, String) {
    let d = js_sys::Date::new_0();
    (
        format!("{:02}:{:02}", d.get_hours(), d.get_minutes()),
        format!("{:02}.{:02}.{}", d.get_date(), d.get_month() + 1, d.get_full_year()),
    )
}

fn preview_apps() -> Vec<DockApp> {
    let mk = |name: &str, running, active| DockApp {
        id: name.to_lowercase(),
        name: name.into(),
        path: String::new(),
        pinned: true,
        running,
        active,
        windows: running as usize,
    };
    vec![mk("Explorer", true, false), mk("Edge", true, true), mk("Terminal", false, false), mk("Blender", false, false)]
}

#[component]
pub fn Dock() -> impl IntoView {
    let apps = RwSignal::new(Vec::<DockApp>::new());
    let icons = RwSignal::new(HashMap::<String, String>::new());
    let mouse = RwSignal::new(None::<f64>);
    let base_left = StoredValue::new(0.0f64);
    let menu = RwSignal::new(None::<(DockApp, f64, f64)>);
    let clock = RwSignal::new(clock_text());
    let pill_ref = NodeRef::<Div>::new();
    // Glass waves: (id, x, y) in CSS px of the dock window.
    let waves = RwSignal::new(Vec::<(u32, f64, f64)>::new());
    // (path, svg width, svg height)
    let shape = RwSignal::new((String::new(), 0.0f64, 0.0f64));
    let bulge = StoredValue::new(Bulge::default());
    let ripples = StoredValue::new(Vec::<Ripple>::new());
    let wave_id = StoredValue::new(0u32);
    let menu_ref = NodeRef::<Div>::new();

    // ----- data -----
    if tauri::is_tauri() {
        spawn_local(async move {
            if let Ok(v) = invoke::<Vec<DockApp>>("dock_state", ()).await {
                apps.set(v);
            }
        });
        tauri::listen("dock-changed", move |v: Vec<DockApp>| apps.set(v));
    } else {
        apps.set(preview_apps());
    }

    // Fetch icons we don't have yet.
    Effect::new(move |_| {
        for a in apps.get() {
            if a.path.is_empty() || icons.with_untracked(|m| m.contains_key(&a.id)) {
                continue;
            }
            icons.update(|m| {
                m.insert(a.id.clone(), String::new());
            });
            spawn_local(async move {
                if let Ok(Some(url)) = invoke::<Option<String>>("dock_icon", json!({ "path": a.path })).await {
                    icons.update(|m| {
                        m.insert(a.id, url);
                    });
                }
            });
        }
    });

    let _clock_timer = set_interval_with_handle(move || clock.set(clock_text()), Duration::from_secs(1));

    // ----- click-through areas -----
    let report = move || {
        if !tauri::is_tauri() {
            return;
        }
        request_animation_frame(move || {
            let mut rects = Vec::new();
            if let Some(el) = pill_ref.get_untracked() {
                let r = el.get_bounding_client_rect();
                // While hovering, catch a bit more space for the magnified icons.
                let busy = mouse.get_untracked().is_some() || !waves.with_untracked(|w| w.is_empty());
                let (ex, ey) = if busy { (70.0, 70.0) } else { (0.0, 0.0) };
                rects.push(json!({ "x": r.x() - ex, "y": r.y() - ey, "w": r.width() + 2.0 * ex, "h": r.height() + ey }));
            }
            if let Some(el) = menu_ref.get_untracked() {
                let r = el.get_bounding_client_rect();
                rects.push(json!({ "x": r.x(), "y": r.y(), "w": r.width(), "h": r.height() }));
            }
            spawn_local(async move {
                let _ = invoke::<()>("dock_hit_rects", json!({ "rects": rects })).await;
            });
        });
    };
    Effect::new(move |_| {
        apps.track();
        menu.track();
        waves.track();
        report();
    });
    let _ = window_event_listener(ev::resize, move |_| report());
    let _ = window_event_listener(ev::blur, move |_| menu.set(None));

    // ----- liquid edge animation -----
    fn tick(bulge: StoredValue<Bulge>, ripples: StoredValue<Vec<Ripple>>, shape: RwSignal<(String, f64, f64)>, pill_ref: NodeRef<Div>) {
        let now = js_sys::Date::now();
        let mut b = bulge.get_value();
        let dt = ((now - b.last) / 1000.0).clamp(0.0, 1.0 / 30.0);
        b.last = now;
        b.x += (b.tx - b.x) * (dt * 16.0).min(1.0);
        // underdamped spring: overshoots and wobbles a few times, then settles
        let a = 320.0 * (b.target - b.y) - 11.0 * b.v;
        b.v += a * dt;
        b.y += b.v * dt;
        ripples.update_value(|v| v.retain(|r| now - r.born <= RIPPLE_LIFE));
        let live: Vec<(f64, f64)> = ripples.with_value(|v| v.iter().filter_map(|r| ripple_state(r, now)).collect());
        let waiting = ripples.with_value(|v| !v.is_empty());
        if let Some(el) = pill_ref.get_untracked() {
            let r = el.get_bounding_client_rect();
            let (w, h) = (r.width(), r.height());
            shape.set((pill_path(w, h, b.x, b.y, &live), w, h + SHAPE_TOP));
        }
        let settled = b.v.abs() < 0.5 && (b.y - b.target).abs() < 0.2 && !waiting;
        if b.hovering || !settled {
            bulge.set_value(b);
            request_animation_frame(move || tick(bulge, ripples, shape, pill_ref));
        } else {
            b.running = false;
            bulge.set_value(b);
        }
    }
    let animate = move || {
        let mut b = bulge.get_value();
        if !b.running {
            b.running = true;
            b.last = js_sys::Date::now();
            bulge.set_value(b);
            request_animation_frame(move || tick(bulge, ripples, shape, pill_ref));
        }
    };
    Effect::new(move |_| {
        apps.track();
        animate();
    });
    let _ = window_event_listener(ev::resize, move |_| animate());

    // ----- actions -----
    let activate = move |a: DockApp| {
        menu.set(None);
        if tauri::is_tauri() {
            spawn_local(async move {
                let _ = invoke::<()>("dock_activate", json!({ "id": a.id, "path": a.path })).await;
            });
        }
    };
    let call = move |cmd: &'static str, args: serde_json::Value| {
        menu.set(None);
        if tauri::is_tauri() {
            spawn_local(async move {
                let _ = invoke::<serde_json::Value>(cmd, args).await;
            });
        }
    };

    // Squish the clicked icon and send glass waves up from it.
    let feedback = move |e: &ev::MouseEvent| {
        use wasm_bindgen::JsCast;
        let Some(el) = e.current_target().and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok()) else { return };
        if let Some(inner) = el.query_selector(".dock-inner").ok().flatten()
            .and_then(|i| i.dyn_into::<web_sys::HtmlElement>().ok()) {
            let _ = inner.class_list().remove_1("squish");
            let _ = inner.offset_width(); // restart the animation
            let _ = inner.class_list().add_1("squish");
        }
        // The whole bar squishes too.
        if let Some(p) = pill_ref.get_untracked() {
            let _ = p.class_list().remove_1("pulse");
            let _ = p.offset_width();
            let _ = p.class_list().add_1("pulse");
        }
        let r = el.get_bounding_client_rect();
        let pill_left = pill_ref.get_untracked().map(|p| p.get_bounding_client_rect().left()).unwrap_or(0.0);
        let (x, y) = (r.left() + r.width() / 2.0 - pill_left, 0.0);
        bulge.update_value(|b| {
            b.x = x;
            b.tx = x;
            b.v += 140.0; // kick: the edge pops up and pulses
        });
        // Smaller waves run out to both sides, each one smaller than the last.
        let now = js_sys::Date::now();
        ripples.update_value(|v| {
            for (k, amp) in [(0.0, 4.0), (150.0, 2.6), (300.0, 1.5)] {
                for dir in [-1.0, 1.0] {
                    v.push(Ripple { x0: x, dir, amp, born: now + k });
                }
            }
        });
        animate();
        let id = wave_id.get_value() + 1;
        wave_id.set_value(id);
        waves.update(|w| w.push((id, x, y)));
        set_timeout(move || waves.update(|w| w.retain(|v| v.0 != id)), Duration::from_millis(1250));
    };

    let on_move = move |e: ev::MouseEvent| {
        mouse.set(Some(e.client_x() as f64 - base_left.get_value()));
        if let Some(p) = pill_ref.get_untracked() {
            let px = e.client_x() as f64 - p.get_bounding_client_rect().left();
            bulge.update_value(|b| { b.tx = px; b.target = 4.0; b.hovering = true; });
            animate();
        }
    };
    let on_enter = move |e: ev::MouseEvent| {
        if let Some(el) = pill_ref.get_untracked() {
            // Remember where the first icon started before anything grows.
            base_left.set_value(el.get_bounding_client_rect().left() + 7.0);
            let px = e.client_x() as f64 - el.get_bounding_client_rect().left();
            bulge.update_value(|b| { b.x = px; b.tx = px; });
        }
        mouse.set(Some(e.client_x() as f64 - base_left.get_value()));
        report();
    };
    // Backend says the cursor left the dock (backup for a missed mouseleave).
    if tauri::is_tauri() {
        tauri::listen("dock-mouse-out", move |_: serde_json::Value| {
            if mouse.get_untracked().is_some() {
                mouse.set(None);
                bulge.update_value(|b| { b.target = 0.0; b.hovering = false; });
                animate();
                report();
            }
        });
    }
    let on_leave = move |_| {
        mouse.set(None);
        bulge.update_value(|b| { b.target = 0.0; b.hovering = false; });
        animate();
        report();
    };

    view! {
        <div class="dock-strip">
            <div class="dock-pill" node_ref=pill_ref on:mouseenter=on_enter on:mousemove=on_move on:mouseleave=on_leave>
                <svg class="dock-shape" width=move || shape.get().1 height=move || shape.get().2>
                    <path class="fill" d=move || shape.get().0 />
                    <path class="edge" d=move || shape.get().0 />
                </svg>
                <div class="dock-apps">
                    // Launch button (Launchpad comes in stage 3; for now it opens Start)
                    <div class="dock-app dock-launch"
                        style=move || { let s = magnified(0, mouse.get()); format!("width:{s}px;height:{s}px") }
                        on:click=move |e: ev::MouseEvent| { feedback(&e); call("dock_start", json!({})) }>
                        <div class="dock-inner">
                        <svg width="20" height="20" viewBox="0 0 20 20" fill="currentColor">
                            <rect x="2" y="2" width="7" height="7" rx="2" /><rect x="11" y="2" width="7" height="7" rx="2" />
                            <rect x="2" y="11" width="7" height="7" rx="2" /><rect x="11" y="11" width="7" height="7" rx="2" />
                        </svg>
                        </div>
                        <span class="dock-tip">{t("dock.launchpad")}</span>
                    </div>
                    <For each=move || apps.get().into_iter().enumerate() key=|(_, a)| a.id.clone() let((i, a))>
                        {
                            let id = a.id.clone();
                            let id_for_state = a.id.clone();
                            let initial = a.name.chars().next().unwrap_or('?').to_string();
                            let name = a.name.clone();
                            let a_click = a.clone();
                            let a_aux = a.clone();
                            let a_menu = a.clone();
                            let state = move || apps.get().into_iter().find(|x| x.id == id_for_state);
                            let state2 = state.clone();
                            view! {
                                <div class="dock-app"
                                    class:running=move || state().map(|s| s.running).unwrap_or(false)
                                    class:active=move || state2().map(|s| s.active).unwrap_or(false)
                                    style=move || { let s = magnified(i + 1, mouse.get()); format!("width:{s}px;height:{s}px") }
                                    on:click=move |e: ev::MouseEvent| { feedback(&e); activate(a_click.clone()) }
                                    on:auxclick=move |e: ev::MouseEvent| if e.button() == 1 {
                                        call("dock_launch", json!({ "path": a_aux.path }))
                                    }
                                    on:contextmenu=move |e: ev::MouseEvent| {
                                        e.prevent_default();
                                        menu.set(Some((a_menu.clone(), e.client_x() as f64, e.client_y() as f64)));
                                    }>
                                    <div class="dock-inner">{move || {
                                        let url = icons.with(|m| m.get(&id).cloned()).unwrap_or_default();
                                        if url.is_empty() {
                                            view! { <div class="ph">{initial.clone()}</div> }.into_any()
                                        } else {
                                            view! { <img src=url alt="" /> }.into_any()
                                        }
                                    }}</div>
                                    <span class="dock-tip">{name.clone()}</span>
                                </div>
                            }
                        }
                    </For>
                </div>
                <div class="dock-sep"></div>
                // Widget chips. Weather, next event and usage arrive with their stages.
                <div class="dock-chip dock-clock" on:click=move |e: ev::MouseEvent| {
                    // Open the calendar with its right edge lined up with this chip.
                    let right = e.current_target()
                        .and_then(|t| wasm_bindgen::JsCast::dyn_into::<web_sys::Element>(t).ok())
                        .map(|el| el.get_bounding_client_rect().right())
                        .unwrap_or(0.0);
                    call("toggle_flyout", json!({ "kind": "calendar", "anchorX": right + 8.0 }));
                }>
                    <div>
                        <b>{move || clock.get().0}</b>
                        <small>{move || clock.get().1}</small>
                    </div>
                </div>
            </div>
            {move || menu.get().map(|(a, x, y)| {
                let h = web_sys::window().and_then(|w| w.inner_height().ok()).and_then(|v| v.as_f64()).unwrap_or(280.0);
                let style = format!("left:{}px;bottom:{}px", (x - 95.0).max(8.0), h - y + 14.0);
                let (pa, pb, pc) = (a.path.clone(), a.path.clone(), a.id.clone());
                let pinned = a.pinned;
                view! {
                    <div class="dock-menu" node_ref=menu_ref style=style>
                        <div class="dock-menu-title">{a.name.clone()}</div>
                        <div class="dock-menu-item" on:click=move |_| call("dock_launch", json!({ "path": pa }))>{t("dock.new_window")}</div>
                        <div class="dock-menu-item" on:click=move |_| call("dock_pin", json!({ "path": pb, "pin": !pinned }))>
                            {if pinned { t("dock.unpin") } else { t("dock.pin") }}
                        </div>
                        {a.running.then(|| view! {
                            <div class="dock-menu-item" on:click=move |_| call("dock_close", json!({ "id": pc }))>{t("dock.quit")}</div>
                        })}
                    </div>
                }
            })}
        </div>
    }
}
