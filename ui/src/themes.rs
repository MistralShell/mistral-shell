//! Themes: one style system, many colour moods. Built-in themes + user themes.

use crate::model::{SettingsData, Theme};
use wasm_bindgen::JsCast;

fn t(id: &str, name: &str, base: &str, accent: &str, glows: [&str; 4], glow: f64, light: bool) -> Theme {
    Theme {
        id: id.into(),
        name: name.into(),
        base: base.into(),
        accent: accent.into(),
        glows: glows.iter().map(|s| s.to_string()).collect(),
        glow,
        light,
        animate: true,
        speed: 1.0,
        dock: String::new(),
        panel: String::new(),
        chip: String::new(),
        text: String::new(),
        edge: String::new(),
        dot: String::new(),
    }
}

pub fn builtin() -> Vec<Theme> {
    vec![
        t("aurora", "Aurora", "#202124", "#8ab4f8", ["#1e8e3e", "#f9ab00", "#a142f4", "#4285f4"], 0.42, false),
        t("midnight", "Midnight", "#1e2025", "#3b82f6", ["#1d4ed8", "#334155", "#1e3a8a", "#0f172a"], 0.30, false),
        t("sunset", "Sunset", "#241c1f", "#fb923c", ["#f43f5e", "#f59e0b", "#a855f7", "#fb7185"], 0.40, false),
        t("ocean", "Ocean", "#16202a", "#22d3ee", ["#0ea5e9", "#14b8a6", "#6366f1", "#06b6d4"], 0.40, false),
        t("forest", "Forest", "#1a221d", "#4ade80", ["#16a34a", "#84cc16", "#0d9488", "#65a30d"], 0.38, false),
        t("sakura", "Sakura", "#261c23", "#f472b6", ["#ec4899", "#f9a8d4", "#c084fc", "#fb7185"], 0.38, false),
        t("mono", "Mono", "#1f1f21", "#d4d4d8", ["#3f3f46", "#52525b", "#3f3f46", "#27272a"], 0.25, false),
        t("paper", "Paper", "#f4f5f7", "#2563eb", ["#86efac", "#fde68a", "#d8b4fe", "#93c5fd"], 0.45, true),
    ]
}

/// The theme the settings point to (falls back to Aurora).
pub fn resolve(s: &SettingsData) -> Theme {
    builtin()
        .into_iter()
        .chain(s.custom_themes.iter().cloned())
        .find(|t| t.id == s.theme_id)
        .unwrap_or_else(|| builtin().remove(0))
}

pub fn hex_rgb(hex: &str) -> (u8, u8, u8) {
    let h = hex.trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("80"), 16).unwrap_or(128);
    (p(0), p(2), p(4))
}

pub fn rgba(hex: &str, a: f64) -> String {
    let (r, g, b) = hex_rgb(hex);
    format!("rgba({r}, {g}, {b}, {a:.3})")
}

/// Push a theme into CSS variables of this window.
pub fn apply(theme: &Theme) {
    let Some(el) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
        .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
    else {
        return;
    };
    let _ = el.set_attribute("data-theme", if theme.light { "light" } else { "dark" });
    let st = el.style();
    let (r, g, b) = hex_rgb(&theme.base);
    let (ar, ag, ab) = hex_rgb(&theme.accent);
    let _ = st.set_property("--ms-base-rgb", &format!("{r}, {g}, {b}"));
    let _ = st.set_property("--ms-accent", &theme.accent);
    let _ = st.set_property("--ms-accent-hover", &format!("rgb({}, {}, {})",
        ar.saturating_add(18), ag.saturating_add(18), ab.saturating_add(18)));
    let _ = st.set_property("--ms-accent-soft", &format!("rgba({ar}, {ag}, {ab}, 0.20)"));
    for i in 0..4 {
        let c = theme.glows.get(i).cloned().unwrap_or_else(|| theme.base.clone());
        let _ = st.set_property(&format!("--ms-glow{}", i + 1), &rgba(&c, theme.glow));
    }
    // Per-element colours (empty = follow the base colour / defaults).
    let rgb = |hex: &str| { let (r, g, b) = hex_rgb(hex); format!("{r}, {g}, {b}") };
    let or_base = |c: &str| if c.is_empty() { theme.base.clone() } else { c.to_string() };
    let _ = st.set_property("--ms-dock-rgb", &rgb(&or_base(&theme.dock)));
    let _ = st.set_property("--ms-panel-rgb", &rgb(&or_base(&theme.panel)));
    let opt = |name: &str, value: Option<String>| {
        match value {
            Some(v) => { let _ = st.set_property(name, &v); }
            None => { let _ = st.remove_property(name); }
        }
    };
    opt("--ms-chip", (!theme.chip.is_empty()).then(|| rgba(&theme.chip, 0.55)));
    opt("--ms-text", (!theme.text.is_empty()).then(|| theme.text.clone()));
    opt("--ms-edge", (!theme.edge.is_empty()).then(|| rgba(&theme.edge, 0.55)));
    opt("--ms-dot", (!theme.dot.is_empty()).then(|| theme.dot.clone()));
    let _ = st.set_property("--ms-speed", &format!("{:.2}", theme.speed.clamp(0.2, 4.0)));
    let _ = el.set_attribute("data-anim", if theme.animate { "on" } else { "off" });
}

/// CSS background for a theme preview tile.
pub fn preview_css(theme: &Theme) -> String {
    let g = |i: usize| rgba(theme.glows.get(i).map(|s| s.as_str()).unwrap_or(&theme.base), (theme.glow * 1.6).min(1.0));
    format!(
        "background: radial-gradient(60% 70% at 0% 0%, {}, transparent 70%), radial-gradient(50% 60% at 50% 0%, {}, transparent 70%), \
         radial-gradient(60% 70% at 100% 0%, {}, transparent 70%), radial-gradient(70% 80% at 100% 100%, {}, transparent 70%), {};",
        g(0), g(1), g(2), g(3), theme.base
    )
}
