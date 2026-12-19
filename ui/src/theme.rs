//! Applies theme (dark/light) and accent colour to the page.

use wasm_bindgen::JsCast;

fn root() -> Option<web_sys::HtmlElement> {
    web_sys::window()?.document()?.document_element()?.dyn_into().ok()
}

fn hex_rgb(hex: &str) -> (u8, u8, u8) {
    let h = hex.trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("80"), 16).unwrap_or(128);
    (p(0), p(2), p(4))
}

pub fn apply(theme: &str, accent: &str) {
    let Some(el) = root() else { return };
    let _ = el.set_attribute("data-theme", theme);
    let (r, g, b) = hex_rgb(accent);
    let style = el.style();
    let _ = style.set_property("--ms-accent", accent);
    let _ = style.set_property("--ms-accent-hover", &format!("rgb({}, {}, {})",
        r.saturating_add(20), g.saturating_add(20), b.saturating_add(20)));
    let _ = style.set_property("--ms-accent-soft", &format!("rgba({r}, {g}, {b}, 0.18)"));
}

pub fn mark_preview() {
    if let Some(body) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.body()) {
        let _ = body.class_list().add_1("ms-preview");
    }
}

pub fn body_class(class: &str) {
    if let Some(body) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.body()) {
        let _ = body.class_list().add_1(class);
    }
}
