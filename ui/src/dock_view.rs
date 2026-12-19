//! The dock: one glass bar with apps AND widgets in any order (drag to rearrange).
//! The top edge is a live SVG shape that bulges over the hovered icon.

use crate::i18n::t;
use crate::model::{SettingsData, Slot};
use crate::tauri::{self, invoke};
use crate::widgets::{self, WidgetData};
use leptos::ev;
use leptos::html::Div;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::time::Duration;
use wasm_bindgen::JsCast;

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

// ---------- magnification ----------
const BASE: f64 = 44.0;
const GROW: f64 = 12.0;
const REACH: f64 = 100.0;

fn magnified_size(d: f64) -> f64 {
    if d >= REACH {
        BASE
    } else {
        BASE + GROW * ((d / REACH * std::f64::consts::PI).cos() + 1.0) / 2.0
    }
}

// ---------- liquid top edge ----------
#[derive(Clone, Copy, Default)]
struct Bulge {
    y: f64,
    v: f64,
    target: f64,
    x: f64,
    tx: f64,
    last: f64,
    running: bool,
    hovering: bool,
}

#[derive(Clone, Copy)]
struct Ripple {
    x0: f64,
    dir: f64,
    amp: f64,
    born: f64,
}

const SHAPE_TOP: f64 = 30.0;
const RADIUS: f64 = 18.0;
const BULGE_HALF: f64 = 50.0;
const RIPPLE_LIFE: f64 = 900.0;
const RIPPLE_SPEED: f64 = 0.16;

fn ripple_state(r: &Ripple, now: f64) -> Option<(f64, f64)> {
    let t = now - r.born;
    if !(0.0..=RIPPLE_LIFE).contains(&t) {
        return None;
    }
    let p = t / RIPPLE_LIFE;
    Some((r.x0 + r.dir * RIPPLE_SPEED * t, r.amp * (std::f64::consts::PI * p).sin() * (1.0 - p * 0.5)))
}

fn pill_path(w: f64, h_pill: f64, x: f64, h: f64, ripples: &[(f64, f64)]) -> String {
    let (r, y0) = (RADIUS, SHAPE_TOP);
    let bump = |d: f64, sigma: f64| (-(d / sigma) * (d / sigma)).exp();
    let mut d = format!("M{r},{y0}");
    let mut xs = r;
    while xs <= w - r {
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

/// The glass shape: a div with the themed (animated) glass clipped to the live
/// outline, plus a thin SVG edge on top.
fn shape_html(d: &str, w: f64, h: f64) -> String {
    if d.is_empty() {
        return String::new();
    }
    format!(
        r#"<div class="dock-glass" style="width:{w}px;height:{h}px;clip-path:path('{d}')"></div><svg width="{w}" height="{h}" style="position:absolute;left:0;top:0;overflow:visible;display:block"><path class="edge" d="{d}"/></svg>"#
    )
}

// ---------- layout items ----------
#[derive(Clone, Debug, PartialEq)]
enum Item {
    /// a slot of the saved layout, with its index
    Slot(usize, Slot),
    /// a running app that is not pinned
    Running(DockApp),
}

/// Running (unpinned) apps go right after the last pinned app.
fn running_index(layout: &[Slot]) -> usize {
    layout
        .iter()
        .rposition(|s| matches!(s, Slot::App { .. } | Slot::Launch))
        .map(|i| i + 1)
        .unwrap_or(0)
}

fn items(layout: &[Slot], apps: &[DockApp]) -> Vec<Item> {
    let mut out: Vec<Item> = layout.iter().cloned().enumerate().map(|(i, s)| Item::Slot(i, s)).collect();
    let at = running_index(layout);
    for (k, a) in apps.iter().filter(|a| !a.pinned).cloned().enumerate() {
        out.insert(at + k, Item::Running(a));
    }
    out
}

fn item_key(it: &Item) -> String {
    match it {
        Item::Slot(i, Slot::App { path }) => format!("s{i}-app-{}", path.to_lowercase()),
        Item::Slot(i, Slot::Widget { widget }) => format!("s{i}-w-{widget}"),
        Item::Slot(i, Slot::Launch) => format!("s{i}-launch"),
        Item::Slot(i, Slot::Separator) => format!("s{i}-sep"),
        Item::Running(a) => format!("run-{}", a.id),
    }
}

#[derive(Clone, Debug, PartialEq)]
enum DragSrc {
    Slot(usize),
    Running(String),
}

#[derive(Clone, Debug, PartialEq)]
enum MenuFor {
    App(DockApp),
    Widget(usize, String),
}

fn preview_apps() -> Vec<DockApp> {
    let mk = |name: &str, pinned, running, active| DockApp {
        id: name.to_lowercase(),
        name: name.into(),
        path: String::new(),
        pinned,
        running,
        active,
        windows: running as usize,
    };
    vec![mk("Explorer", true, true, false), mk("Edge", true, true, true), mk("Terminal", true, false, false),
         mk("Blender", false, true, false)]
}

fn file_stem(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or(path).trim_end_matches(".exe").to_string()
}

#[component]
pub fn Dock() -> impl IntoView {
    let settings = RwSignal::new(SettingsData::default());
    let apps = RwSignal::new(Vec::<DockApp>::new());
    let icons = RwSignal::new(HashMap::<String, String>::new());
    let data = WidgetData::new();
    let menu = RwSignal::new(None::<(MenuFor, f64, f64)>);
    let pill_ref = NodeRef::<Div>::new();
    let menu_ref = NodeRef::<Div>::new();
    let hovering = RwSignal::new(false);
    let waves = RwSignal::new(Vec::<u32>::new());
    let wave_id = StoredValue::new(0u32);
    let shape = RwSignal::new((String::new(), 0.0f64, 0.0f64));
    let bulge = StoredValue::new(Bulge::default());
    let ripples = StoredValue::new(Vec::<Ripple>::new());
    let mag_items = StoredValue::new_local(Vec::<(web_sys::HtmlElement, f64)>::new());
    let drag_src = RwSignal::new(None::<DragSrc>);
    let drop_mark = RwSignal::new(None::<(String, bool, usize)>); // (item key, before?, layout index)

    // ----- data from the backend -----
    if tauri::is_tauri() {
        spawn_local(async move {
            if let Ok(s) = invoke::<SettingsData>("get_settings", ()).await {
                settings.set(s);
            }
            if let Ok(v) = invoke::<Vec<DockApp>>("dock_state", ()).await {
                apps.set(v);
            }
        });
        tauri::listen("dock-changed", move |v: Vec<DockApp>| apps.set(v));
        tauri::listen("settings-changed", move |s: SettingsData| settings.set(s));
    } else {
        apps.set(preview_apps());
    }
    Effect::new(move |_| crate::themes::apply(&crate::themes::resolve(&settings.get())));

    let app_for = move |path: &str| -> Option<DockApp> {
        let id = path.to_lowercase();
        apps.with(|v| v.iter().find(|a| a.id == id).cloned())
    };

    // icons
    Effect::new(move |_| {
        let mut paths: Vec<String> = apps.get().into_iter().map(|a| a.path).collect();
        for s in settings.get().layout {
            if let Slot::App { path } = s {
                paths.push(path);
            }
        }
        for path in paths {
            let id = path.to_lowercase();
            if path.is_empty() || !tauri::is_tauri() || icons.with_untracked(|m| m.contains_key(&id)) {
                continue;
            }
            icons.update(|m| {
                m.insert(id.clone(), String::new());
            });
            spawn_local(async move {
                if let Ok(Some(url)) = invoke::<Option<String>>("dock_icon", json!({ "path": path })).await {
                    icons.update(|m| {
                        m.insert(id, url);
                    });
                }
            });
        }
    });

    // ----- click-through areas -----
    let report = move || {
        if !tauri::is_tauri() {
            return;
        }
        request_animation_frame(move || {
            let mut rects = Vec::new();
            if let Some(el) = pill_ref.get_untracked() {
                let r = el.get_bounding_client_rect();
                let busy = hovering.get_untracked() || !waves.with_untracked(|w| w.is_empty())
                    || drag_src.with_untracked(|d| d.is_some());
                if drag_src.with_untracked(|d| d.is_some()) {
                    // While dragging, the item may leave the dock: use the whole strip.
                    let w = web_sys::window().unwrap();
                    let iw = w.inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
                    let ih = w.inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
                    rects.push(json!({ "x": 0.0, "y": 0.0, "w": iw, "h": ih }));
                } else {
                    let (ex, ey) = if busy { (70.0, 70.0) } else { (0.0, 0.0) };
                    rects.push(json!({ "x": r.x() - ex, "y": r.y() - ey, "w": r.width() + 2.0 * ex, "h": r.height() + ey }));
                }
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

    // ----- liquid edge animation -----
    fn tick(bulge: StoredValue<Bulge>, ripples: StoredValue<Vec<Ripple>>, shape: RwSignal<(String, f64, f64)>, pill_ref: NodeRef<Div>) {
        let now = js_sys::Date::now();
        let mut b = bulge.get_value();
        let dt = ((now - b.last) / 1000.0).clamp(0.0, 1.0 / 30.0);
        b.last = now;
        b.x += (b.tx - b.x) * (dt * 16.0).min(1.0);
        let a = 320.0 * (b.target - b.y) - 11.0 * b.v;
        b.v += a * dt;
        b.y += b.v * dt;
        ripples.update_value(|v| v.retain(|r| now - r.born <= RIPPLE_LIFE));
        let live: Vec<(f64, f64)> = ripples.with_value(|v| v.iter().filter_map(|r| ripple_state(r, now)).collect());
        let waiting = ripples.with_value(|v| !v.is_empty());
        if let Some(el) = pill_ref.get_untracked() {
            let w = el.offset_width() as f64;
            let h = el.offset_height() as f64;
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
        settings.track();
        menu.track();
        waves.track();
        animate();
        report();
    });
    let _ = window_event_listener(ev::resize, move |_| {
        animate();
        report();
    });
    let _ = window_event_listener(ev::blur, move |_| menu.set(None));

    // ----- magnification (direct DOM, no re-render) -----
    let reset_mag = move || {
        mag_items.with_value(|v| {
            for (el, _) in v {
                let _ = el.style().remove_property("width");
                let _ = el.style().remove_property("height");
            }
        });
    };
    let collect_mag = move || {
        let mut out = Vec::new();
        if let Some(p) = pill_ref.get_untracked() {
            if let Ok(list) = p.query_selector_all(".dock-app") {
                for i in 0..list.length() {
                    if let Some(el) = list.item(i).and_then(|n| n.dyn_into::<web_sys::HtmlElement>().ok()) {
                        let r = el.get_bounding_client_rect();
                        out.push((el, r.left() + r.width() / 2.0));
                    }
                }
            }
        }
        mag_items.set_value(out);
    };
    let leave = move || {
        hovering.set(false);
        reset_mag();
        bulge.update_value(|b| {
            b.target = 0.0;
            b.hovering = false;
        });
        animate();
        report();
    };
    if tauri::is_tauri() {
        tauri::listen("dock-mouse-out", move |_: serde_json::Value| {
            if hovering.get_untracked() {
                leave();
            }
        });
    }
    let on_enter = move |e: ev::MouseEvent| {
        hovering.set(true);
        collect_mag();
        if let Some(p) = pill_ref.get_untracked() {
            let px = e.client_x() as f64 - p.get_bounding_client_rect().left();
            bulge.update_value(|b| {
                b.x = px;
                b.tx = px;
            });
        }
        report();
    };
    let on_move = move |e: ev::MouseEvent| {
        if drag_src.with_untracked(|d| d.is_some()) {
            return;
        }
        let x = e.client_x() as f64;
        mag_items.with_value(|v| {
            for (el, c) in v {
                let s = magnified_size((x - c).abs());
                let _ = el.style().set_property("width", &format!("{s:.1}px"));
                let _ = el.style().set_property("height", &format!("{s:.1}px"));
            }
        });
        if let Some(p) = pill_ref.get_untracked() {
            let px = x - p.get_bounding_client_rect().left();
            bulge.update_value(|b| {
                b.tx = px;
                b.target = 4.0;
                b.hovering = true;
            });
            animate();
        }
    };

    // ----- actions -----
    let call = move |cmd: &'static str, args: serde_json::Value| {
        menu.set(None);
        if tauri::is_tauri() {
            spawn_local(async move {
                let _ = invoke::<serde_json::Value>(cmd, args).await;
            });
        }
    };
    // Squish the clicked thing, pulse the bar and send small waves along the edge.
    let feedback = move |e: &ev::MouseEvent| {
        let Some(el) = e.current_target().and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok()) else { return };
        if let Some(inner) = el.query_selector(".dock-inner").ok().flatten().and_then(|i| i.dyn_into::<web_sys::HtmlElement>().ok()) {
            let _ = inner.class_list().remove_1("squish");
            let _ = inner.offset_width();
            let _ = inner.class_list().add_1("squish");
        }
        let Some(p) = pill_ref.get_untracked() else { return };
        let _ = p.class_list().remove_1("pulse");
        let _ = p.offset_width();
        let _ = p.class_list().add_1("pulse");
        let r = el.get_bounding_client_rect();
        let x = r.left() + r.width() / 2.0 - p.get_bounding_client_rect().left();
        bulge.update_value(|b| {
            b.x = x;
            b.tx = x;
            b.v += 140.0;
        });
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
        waves.update(|w| w.push(id));
        set_timeout(move || waves.update(|w| w.retain(|v| *v != id)), Duration::from_millis(1250));
    };
    let activate = move |a: DockApp| {
        call("dock_activate", json!({ "id": a.id, "path": a.path }));
    };
    let open_calendar = Callback::new(move |e: web_sys::MouseEvent| {
        let right = e.current_target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            .map(|el| el.get_bounding_client_rect().right())
            .unwrap_or(0.0);
        call("toggle_flyout", json!({ "kind": "calendar", "anchorX": right + 8.0 }));
    });

    // ----- drag to rearrange (macOS-like) -----
    // The dragged item follows the cursor, the others glide aside with a CSS
    // transform transition, and on release the item glides into its new place.
    struct DragInfo {
        els: Vec<(web_sys::HtmlElement, String, Option<usize>, f64, f64)>, // el, key, layout index, left, width
        me: usize,
        step: f64,
        target: usize,
        top: f64,
    }
    let press = StoredValue::new(None::<(f64, f64, i32, String, DragSrc)>);
    let info = StoredValue::new_local(None::<DragInfo>);
    let settling = StoredValue::new(false);
    let suppress_click = StoredValue::new(false);
    let click_ok = move || {
        if suppress_click.get_value() {
            suppress_click.set_value(false);
            false
        } else {
            true
        }
    };
    let set_tf = |el: &web_sys::HtmlElement, v: &str| {
        let _ = if v.is_empty() { el.style().remove_property("transform").map(|_| ()) } else { el.style().set_property("transform", v) };
    };
    // Where the dragged item lands: (others list position) -> drop mark for the layout.
    let mark_for = move |d: &DragInfo| {
        let run_at = running_index(&settings.get_untracked().layout);
        let others: Vec<_> = d.els.iter().enumerate().filter(|(i, _)| *i != d.me).map(|(_, e)| e).collect();
        if d.target < others.len() {
            let o = others[d.target];
            Some((o.1.clone(), true, o.2.unwrap_or(run_at)))
        } else {
            others.last().map(|o| (o.1.clone(), false, o.2.map(|i| i + 1).unwrap_or(run_at)))
        }
    };
    let clear_all = move || {
        info.with_value(|d| {
            if let Some(d) = d {
                for (el, ..) in &d.els {
                    set_tf(el, "");
                    let _ = el.style().remove_property("transition");
                }
            }
        });
        if let Some(p) = pill_ref.get_untracked() {
            let _ = p.class_list().remove_1("reordering");
        }
        info.set_value(None);
        drag_src.set(None);
        drop_mark.set(None);
        press.set_value(None);
        settling.set_value(false);
        report();
    };
    let commit = move || {
        let (Some(src), Some((_, _, to))) = (drag_src.get_untracked(), drop_mark.get_untracked()) else { return };
        match src {
            DragSrc::Slot(from) => {
                if to == from || to == from + 1 {
                    return;
                }
                settings.update(|s| {
                    if from < s.layout.len() {
                        let item = s.layout.remove(from);
                        let to = if to > from { to - 1 } else { to }.min(s.layout.len());
                        s.layout.insert(to, item);
                    }
                });
                call("layout_move", json!({ "from": from, "to": to }));
            }
            DragSrc::Running(path) => {
                let p2 = path.clone();
                settings.update(|s| {
                    let to = to.min(s.layout.len());
                    s.layout.insert(to, Slot::App { path: p2 });
                });
                call("layout_insert_app", json!({ "path": path, "to": to }));
            }
        }
    };
    let _ = window_event_listener(ev::pointermove, move |e: ev::PointerEvent| {
        if settling.get_value() {
            return;
        }
        let Some((sx, sy, pid, key, src)) = press.get_value() else { return };
        let x = e.client_x() as f64;
        let dx = x - sx;
        let dy = e.client_y() as f64 - sy;
        if info.with_value(|d| d.is_none()) {
            if dx.abs() < 5.0 && dy.abs() < 5.0 {
                return;
            }
            let Some(p) = pill_ref.get_untracked() else { return };
            // Snap magnification back instantly so we measure the real layout.
            mag_items.with_value(|v| {
                for (el, _) in v {
                    let _ = el.style().set_property("transition", "none");
                    let _ = el.style().remove_property("width");
                    let _ = el.style().remove_property("height");
                }
            });
            let mut els = Vec::new();
            let mut me = None;
            let mut my_top = 0.0;
            if let Ok(nodes) = p.query_selector_all(".dock-slot") {
                for n in 0..nodes.length() {
                    let Some(el) = nodes.item(n).and_then(|n| n.dyn_into::<web_sys::HtmlElement>().ok()) else { continue };
                    let k = el.get_attribute("data-key").unwrap_or_default();
                    let idx = el.get_attribute("data-index").and_then(|v| v.parse::<usize>().ok());
                    let r = el.get_bounding_client_rect();
                    if k == key {
                        me = Some(els.len());
                        my_top = r.top();
                        let _ = el.set_pointer_capture(pid);
                    }
                    els.push((el, k, idx, r.left(), r.width()));
                }
            }
            mag_items.with_value(|v| for (el, _) in v { let _ = el.style().remove_property("transition"); });
            let Some(me) = me else { return };
            let gap = if me + 1 < els.len() {
                els[me + 1].3 - (els[me].3 + els[me].4)
            } else if me > 0 {
                els[me].3 - (els[me - 1].3 + els[me - 1].4)
            } else {
                8.0
            };
            let step = els[me].4 + gap.max(0.0);
            let _ = els[me].0.style().set_property("transition", "none");
            let _ = p.class_list().add_1("reordering");
            info.set_value(Some(DragInfo { els, me, step, target: me, top: my_top }));
            suppress_click.set_value(true);
            drag_src.set(Some(src));
            report();
        }
        let changed = info.with_value(|d| {
            let Some(d) = d else { return None };
            let (el, _, _, left, w) = &d.els[d.me];
            // Free movement, also out of the dock (kept inside the dock window).
            let dy = (dy - 8.0).clamp(-(d.top - 6.0).max(0.0), 30.0);
            let lift = if dy < -40.0 { 1.12 } else { 1.06 };
            set_tf(el, &format!("translate({dx:.1}px, {dy:.1}px) scale({lift})"));
            // Leading edge decides: neighbours move as soon as the edge passes their middle.
            let (l, r) = (left + dx, left + w + dx);
            let t = d.els.iter().enumerate().filter(|(i, e)| {
                let c = e.3 + e.4 / 2.0;
                (*i < d.me && c < l) || (*i > d.me && c < r)
            }).count();
            (t != d.target).then_some(t)
        });
        if let Some(t) = changed {
            info.update_value(|d| {
                let Some(d) = d else { return };
                d.target = t;
                for (j, (el, ..)) in d.els.iter().enumerate() {
                    if j == d.me {
                        continue;
                    }
                    let o = if j < d.me { j } else { j - 1 };
                    let shift = if j < d.me && o >= t {
                        d.step
                    } else if j > d.me && o < t {
                        -d.step
                    } else {
                        0.0
                    };
                    set_tf(el, &if shift == 0.0 { String::new() } else { format!("translateX({shift:.1}px)") });
                }
            });
            let m = info.with_value(|d| d.as_ref().and_then(|d| mark_for(d)));
            drop_mark.set(m);
        }
    });
    let _ = window_event_listener(ev::pointerup, move |_| {
        if settling.get_value() {
            return;
        }
        if info.with_value(|d| d.is_none()) {
            press.set_value(None);
            return;
        }
        settling.set_value(true);
        // Glide the item into its slot, then apply the new order.
        info.with_value(|d| {
            let Some(d) = d else { return };
            let others: Vec<_> = d.els.iter().enumerate().filter(|(i, _)| *i != d.me).map(|(_, e)| e).collect();
            let (_, _, _, left, w) = &d.els[d.me];
            let offset = if d.target < d.me {
                others[d.target].3 - left
            } else if d.target > d.me {
                (others[d.target - 1].3 + others[d.target - 1].4) - (left + w)
            } else {
                0.0
            };
            let el = &d.els[d.me].0;
            let _ = el.style().set_property("transition", "transform 340ms cubic-bezier(.2,.9,.25,1.12)");
            set_tf(el, &format!("translate({offset:.1}px, 0px)"));
        });
        set_timeout(move || {
            commit();
            clear_all();
        }, Duration::from_millis(350));
    });

    // One item of the dock.
    let render_item = move |it: Item| -> AnyView {
        let key = item_key(&it);
        let (k3, k4) = (key.clone(), key);
        let layout_index = match &it {
            Item::Slot(i, _) => Some(*i),
            Item::Running(_) => None,
        };
        let src = match &it {
            Item::Slot(i, _) => DragSrc::Slot(*i),
            Item::Running(a) => DragSrc::Running(a.path.clone()),
        };
        let src_cmp = src.clone();
        let content: AnyView = match it {
            Item::Slot(_, Slot::Launch) => view! {
                <div class="dock-app dock-launch" on:click=move |e: ev::MouseEvent| { if click_ok() { feedback(&e); call("dock_start", json!({})) } }>
                    <div class="dock-inner">
                        <svg width="20" height="20" viewBox="0 0 20 20" fill="currentColor">
                            <rect x="2" y="2" width="7" height="7" rx="2" /><rect x="11" y="2" width="7" height="7" rx="2" />
                            <rect x="2" y="11" width="7" height="7" rx="2" /><rect x="11" y="11" width="7" height="7" rx="2" />
                        </svg>
                    </div>
                    <span class="dock-tip">{t("dock.launchpad")}</span>
                </div>
            }.into_any(),
            Item::Slot(_, Slot::Separator) => view! { <div class="dock-sep"></div> }.into_any(),
            Item::Slot(i, Slot::Widget { widget }) => {
                let w2 = widget.clone();
                view! {
                    <div class="dock-widget"
                        on:click=move |e: ev::MouseEvent| if click_ok() { feedback(&e) }
                        on:contextmenu=move |e: ev::MouseEvent| {
                            e.prevent_default();
                            menu.set(Some((MenuFor::Widget(i, w2.clone()), e.client_x() as f64, e.client_y() as f64)));
                        }>
                        <div class="dock-inner">{widgets::render(&widget, data, open_calendar)}</div>
                    </div>
                }.into_any()
            }
            Item::Slot(_, Slot::App { path }) | Item::Running(DockApp { path, .. }) => {
                let p1 = path.clone();
                let p2 = path.clone();
                let p3 = path.clone();
                let state = move || app_for(&p1);
                let state2 = state.clone();
                let state3 = state.clone();
                let state4 = state.clone();
                let id = path.to_lowercase();
                let path_tip = path.clone();
                view! {
                    <div class="dock-app"
                        class:running=move || state().map(|s| s.running).unwrap_or(false)
                        class:active=move || state2().map(|s| s.active).unwrap_or(false)
                        on:click=move |e: ev::MouseEvent| {
                            if !click_ok() { return; }
                            feedback(&e);
                            let a = state3().unwrap_or(DockApp { id: p2.to_lowercase(), name: String::new(), path: p2.clone(),
                                pinned: true, running: false, active: false, windows: 0 });
                            activate(a);
                        }
                        on:auxclick=move |e: ev::MouseEvent| if e.button() == 1 { call("dock_launch", json!({ "path": p3 })) }
                        on:contextmenu=move |e: ev::MouseEvent| {
                            e.prevent_default();
                            if let Some(a) = state4() {
                                menu.set(Some((MenuFor::App(a), e.client_x() as f64, e.client_y() as f64)));
                            }
                        }>
                        <div class="dock-inner">{move || {
                            let url = icons.with(|m| m.get(&id).cloned()).unwrap_or_default();
                            if url.is_empty() {
                                let name = app_for(&path).map(|a| a.name).unwrap_or_else(|| file_stem(&path));
                                view! { <div class="ph">{name.chars().next().unwrap_or('?').to_string()}</div> }.into_any()
                            } else {
                                view! { <img src=url alt="" /> }.into_any()
                            }
                        }}</div>
                        <span class="dock-tip">{move || app_for(&path_tip).map(|a| a.name).unwrap_or_else(|| file_stem(&path_tip))}</span>
                    </div>
                }.into_any()
            }
        };
        view! {
            <div class="dock-slot" data-key=k3 data-index=layout_index.map(|i| i.to_string()).unwrap_or_default()
                class:dragging=move || drag_src.with(|d| d.as_ref() == Some(&src_cmp))
                on:pointerdown=move |e: ev::PointerEvent| {
                    if e.button() == 0 {
                        suppress_click.set_value(false);
                        press.set_value(Some((e.client_x() as f64, e.client_y() as f64, e.pointer_id(), k4.clone(), src.clone())));
                    }
                }>
                {content}
            </div>
        }.into_any()
    };

    view! {
        <div class="dock-strip">
            <div class="dock-pill" node_ref=pill_ref
                on:mouseenter=on_enter on:mousemove=on_move on:mouseleave=move |_| leave()>
                <div class="dock-shape" inner_html=move || { let (d, w, h) = shape.get(); shape_html(&d, w, h) }></div>
                <For each=move || items(&settings.get().layout, &apps.get()) key=item_key let(it)>
                    {render_item(it)}
                </For>
            </div>
            {move || menu.get().map(|(m, x, y)| {
                let h = web_sys::window().and_then(|w| w.inner_height().ok()).and_then(|v| v.as_f64()).unwrap_or(280.0);
                let style = format!("left:{}px;bottom:{}px", (x - 95.0).max(8.0), h - y + 14.0);
                match m {
                    MenuFor::App(a) => {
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
                        }.into_any()
                    }
                    MenuFor::Widget(i, w) => view! {
                        <div class="dock-menu" node_ref=menu_ref style=style>
                            <div class="dock-menu-title">{widgets::info(&w).map(|x| t(x.name)).unwrap_or("Widget")}</div>
                            <div class="dock-menu-item" on:click=move |_| call("layout_remove", json!({ "index": i }))>{t("dock.remove_widget")}</div>
                            <div class="dock-menu-item" on:click=move |_| call("open_settings_page", json!({ "page": "widgets" }))>{t("dock.add_widgets")}</div>
                        </div>
                    }.into_any(),
                }
            })}
        </div>
    }
}
