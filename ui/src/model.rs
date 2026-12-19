//! Data shared with the Rust backend.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Slot {
    Launch,
    App { path: String },
    Widget { widget: String },
    Separator,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub base: String,
    pub accent: String,
    pub glows: Vec<String>,
    pub glow: f64,
    pub light: bool,
    /// Glows drift slowly
    #[serde(default = "yes")]
    pub animate: bool,
    /// Animation speed (1 = normal)
    #[serde(default = "one")]
    pub speed: f64,
    /// Per-element colours, empty = automatic
    #[serde(default)]
    pub dock: String,
    #[serde(default)]
    pub panel: String,
    #[serde(default)]
    pub chip: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub edge: String,
    #[serde(default)]
    pub dot: String,
}

fn one() -> f64 {
    1.0
}

fn yes() -> bool {
    true
}
fn aurora() -> String {
    "aurora".into()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SettingsData {
    #[serde(default)]
    pub hide_taskbar: bool,
    #[serde(default)]
    pub autostart: bool,
    #[serde(default = "yes")]
    pub dock_enabled: bool,
    #[serde(default = "yes")]
    pub dock_reserve: bool,
    #[serde(default)]
    pub layout: Vec<Slot>,
    #[serde(default = "aurora")]
    pub theme_id: String,
    #[serde(default)]
    pub custom_themes: Vec<Theme>,
    #[serde(default)]
    pub bar_enabled: bool,
    #[serde(default = "yes")]
    pub bar_reserve: bool,
    #[serde(default = "none")]
    pub corner_tl: String,
    #[serde(default = "none")]
    pub corner_tr: String,
    #[serde(default = "none")]
    pub corner_bl: String,
    #[serde(default = "none")]
    pub corner_br: String,
    #[serde(default = "yes")]
    pub game_mode: bool,
    #[serde(default = "yes")]
    pub win_key_launchpad: bool,
    #[serde(default)]
    pub desk_enabled: bool,
    #[serde(default)]
    pub desk_widgets: Vec<serde_json::Value>,
}

fn none() -> String {
    "none".into()
}

impl Default for SettingsData {
    fn default() -> Self {
        Self {
            hide_taskbar: false,
            autostart: false,
            dock_enabled: true,
            dock_reserve: true,
            layout: vec![
                Slot::Launch,
                Slot::App { path: "Explorer".into() },
                Slot::App { path: "Edge".into() },
                Slot::Widget { widget: "media".into() },
                Slot::App { path: "Terminal".into() },
                Slot::Separator,
                Slot::Widget { widget: "cpu".into() },
                Slot::Widget { widget: "ram".into() },
                Slot::Widget { widget: "control".into() },
                Slot::Widget { widget: "clock".into() },
            ],
            theme_id: "aurora".into(),
            custom_themes: Vec::new(),
            bar_enabled: false,
            bar_reserve: true,
            corner_tl: none(),
            corner_tr: none(),
            corner_bl: none(),
            corner_br: none(),
            game_mode: true,
            win_key_launchpad: true,
            desk_enabled: false,
            desk_widgets: crate::desk_view::preview_widgets(),
        }
    }
}
