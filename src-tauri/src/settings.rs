//! User settings, saved as JSON in %APPDATA%\MistralShell\settings.json

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Hide the original Windows taskbar (Mistral Shell draws its own UI instead).
    pub hide_taskbar: bool,
    /// Start Mistral Shell together with Windows.
    pub autostart: bool,
    /// "dark" or "light"
    pub theme: String,
    /// Accent colour, hex.
    pub accent: String,
    /// Show the Mistral Shell dock.
    pub dock_enabled: bool,
    /// Keep maximized windows above the dock.
    pub dock_reserve: bool,
    /// Apps pinned to the dock, in order (kept in sync with `layout`).
    pub pinned: Vec<PinnedApp>,
    /// Everything in the dock, in order: launch button, apps, widgets, separators.
    pub layout: Vec<Slot>,
    /// Active theme id (built-in or custom).
    pub theme_id: String,
    /// Themes the user made.
    pub custom_themes: Vec<Theme>,
    /// macOS-style menu bar at the top of the screen.
    pub bar_enabled: bool,
    /// Keep maximized windows below the bar.
    pub bar_reserve: bool,
    /// Hot corner actions: none, taskview, desktop, launchpad, spotlight, control, lock.
    pub corner_tl: String,
    pub corner_tr: String,
    pub corner_bl: String,
    pub corner_br: String,
    /// Hide the dock and bar while a full-screen app (game, video) is in front.
    pub game_mode: bool,
    /// The Windows key opens the Launchpad (Win + other keys still work).
    pub win_key_launchpad: bool,
    /// Widgets on the desktop.
    pub desk_enabled: bool,
    /// Desktop widgets: { id, kind, x, y, ...own data }
    pub desk_widgets: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Slot {
    Launch,
    App { path: String },
    Widget { widget: String },
    Separator,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    pub id: String,
    pub name: String,
    /// Glass base colour (hex)
    pub base: String,
    pub accent: String,
    /// Four glow colours: top-left, top, top-right, bottom-right (hex)
    pub glows: Vec<String>,
    /// Glow strength 0..1
    pub glow: f64,
    pub light: bool,
    /// Extra per-element colours and animation options (kept as-is).
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PinnedApp {
    pub name: String,
    pub path: String,
}

fn default_pins() -> Vec<PinnedApp> {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    let candidates = [
        format!(r"{windir}\explorer.exe"),
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe".to_string(),
        r"C:\Program Files\Google\Chrome\Application\chrome.exe".to_string(),
        format!(r"{windir}\System32\notepad.exe"),
    ];
    candidates
        .into_iter()
        .filter(|p| std::path::Path::new(p).exists())
        .map(|path| PinnedApp { name: String::new(), path })
        .collect()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hide_taskbar: false,
            autostart: false,
            theme: "dark".into(),
            accent: "#3b82f6".into(),
            dock_enabled: true,
            dock_reserve: true,
            pinned: default_pins(),
            layout: Vec::new(),
            theme_id: "aurora".into(),
            custom_themes: Vec::new(),
            bar_enabled: false,
            bar_reserve: true,
            corner_tl: "none".into(),
            corner_tr: "none".into(),
            corner_bl: "none".into(),
            corner_br: "none".into(),
            game_mode: true,
            win_key_launchpad: true,
            desk_enabled: false,
            desk_widgets: Vec::new(),
        }
    }
}

fn file() -> PathBuf {
    crate::paths::data_dir().join("settings.json")
}

impl Settings {
    /// Returns the saved settings and whether a settings file existed (false = first run).
    pub fn load() -> (Self, bool) {
        match std::fs::read_to_string(file()) {
            Ok(text) => (serde_json::from_str(&text).unwrap_or_default(), true),
            Err(_) => (Self::default(), false),
        }
    }

    pub fn save(&self) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(file(), text);
        }
    }
}

impl Settings {
    /// Make sure there is a layout (older settings files only had `pinned`).
    pub fn ensure_layout(&mut self) {
        if self.layout.is_empty() {
            let mut l = vec![Slot::Launch];
            l.extend(self.pinned.iter().map(|p| Slot::App { path: p.path.clone() }));
            l.push(Slot::Separator);
            l.push(Slot::Widget { widget: "media".into() });
            l.push(Slot::Widget { widget: "control".into() });
            l.push(Slot::Widget { widget: "clock".into() });
            self.layout = l;
        }
        self.sync_pinned();
    }

    /// `pinned` = the app slots of the layout.
    pub fn sync_pinned(&mut self) {
        self.pinned = self
            .layout
            .iter()
            .filter_map(|s| match s {
                Slot::App { path } => Some(PinnedApp { name: String::new(), path: path.clone() }),
                _ => None,
            })
            .collect();
    }
}
