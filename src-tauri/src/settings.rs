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
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hide_taskbar: false,
            autostart: false,
            theme: "dark".into(),
            accent: "#3b82f6".into(),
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
