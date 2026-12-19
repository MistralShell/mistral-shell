//! One command to change simple settings from the UI, with their side effects.

use crate::{settings::Settings, AppState};
use tauri::{AppHandle, Emitter, Manager};

#[tauri::command]
pub async fn set_option(key: String, value: serde_json::Value, app: AppHandle) -> Result<Settings, String> {
    let out = {
        let st = app.state::<AppState>();
        let mut s = st.settings.lock().unwrap();
        let mut json = serde_json::to_value(&*s).map_err(|e| e.to_string())?;
        json.as_object_mut().ok_or("bad settings")?.insert(key.clone(), value);
        *s = serde_json::from_value(json).map_err(|e| e.to_string())?;
        s.save();
        s.clone()
    };
    match key.as_str() {
        "bar_enabled" => {
            if out.bar_enabled { crate::bar::open_bar(&app) } else { crate::bar::close_bar(&app) }
        }
        "bar_reserve" => crate::bar::layout_bar(&app),
        "win_key_launchpad" => crate::winkey::set_enabled(out.win_key_launchpad),
        "desk_enabled" => {
            if out.desk_enabled { crate::bar::open_desk(&app) } else { crate::bar::close_desk(&app) }
        }
        _ => {}
    }
    let _ = app.emit("settings-changed", &out);
    Ok(out)
}
