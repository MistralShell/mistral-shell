//! Tiny bridge to Tauri, written in pure Rust (no JavaScript files).
//! Uses the `window.__TAURI__` object that Tauri injects (`withGlobalTauri`).

use js_sys::{Function, Promise, Reflect};
use serde::{de::DeserializeOwned, Serialize};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

fn get(obj: &JsValue, key: &str) -> Option<JsValue> {
    Reflect::get(obj, &JsValue::from_str(key)).ok().filter(|v| !v.is_undefined() && !v.is_null())
}

fn tauri() -> Option<JsValue> {
    get(&web_sys::window()?.into(), "__TAURI__")
}

/// True inside the real app, false in a normal browser (design preview).
pub fn is_tauri() -> bool {
    tauri().is_some()
}

fn current_window() -> Option<JsValue> {
    let win_ns = get(&tauri()?, "window")?;
    let f: Function = get(&win_ns, "getCurrentWindow")?.dyn_into().ok()?;
    f.call0(&win_ns).ok()
}

/// Label of the window this UI runs in ("settings", "dock", ...), "preview" in a browser.
pub fn window_label() -> String {
    current_window()
        .and_then(|w| get(&w, "label"))
        .and_then(|l| l.as_string())
        .unwrap_or_else(|| "preview".into())
}

/// Call a method on the current window, e.g. "close", "minimize", "startDragging".
pub fn window_call(method: &str) {
    if let Some(w) = current_window() {
        if let Some(f) = get(&w, method).and_then(|f| f.dyn_into::<Function>().ok()) {
            let _ = f.call0(&w);
        }
    }
}

/// Call a Rust command in the Tauri backend.
pub async fn invoke<T: DeserializeOwned>(cmd: &str, args: impl Serialize) -> Result<T, String> {
    let core = get(&tauri().ok_or("not running inside Tauri")?, "core").ok_or("no core")?;
    let f: Function = get(&core, "invoke")
        .ok_or("no invoke")?
        .dyn_into()
        .map_err(|_| "invoke is not a function")?;
    let ser = serde_wasm_bindgen::Serializer::json_compatible();
    let js_args = args.serialize(&ser).map_err(|e| e.to_string())?;
    let promise: Promise = f
        .call2(&core, &JsValue::from_str(cmd), &js_args)
        .map_err(|e| format!("{e:?}"))?
        .dyn_into()
        .map_err(|_| "invoke did not return a promise")?;
    let value = JsFuture::from(promise).await.map_err(|e| format!("{e:?}"))?;
    serde_wasm_bindgen::from_value(value).map_err(|e| e.to_string())
}

/// Listen to an event sent by the backend (e.g. "settings-changed").
pub fn listen<T: DeserializeOwned + 'static>(event: &str, mut handler: impl FnMut(T) + 'static) {
    use wasm_bindgen::closure::Closure;
    let Some(event_ns) = tauri().and_then(|t| get(&t, "event")) else { return };
    let Some(f) = get(&event_ns, "listen").and_then(|f| f.dyn_into::<Function>().ok()) else { return };
    let cb = Closure::<dyn FnMut(JsValue)>::new(move |e: JsValue| {
        if let Some(payload) = get(&e, "payload") {
            if let Ok(v) = serde_wasm_bindgen::from_value::<T>(payload) {
                handler(v);
            }
        }
    });
    let _ = f.call2(&event_ns, &JsValue::from_str(event), cb.as_ref());
    cb.forget(); // lives as long as the window
}
