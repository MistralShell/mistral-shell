//! Dock layout (apps + widgets in any order) and themes.

use crate::settings::{Settings, Slot, Theme};
use crate::AppState;
use tauri::{AppHandle, Emitter, State};

fn changed(app: &AppHandle, s: &Settings) {
    s.save();
    let _ = app.emit("settings-changed", s.clone());
}

fn edit(app: &AppHandle, state: &State<AppState>, f: impl FnOnce(&mut Settings)) -> Settings {
    let mut s = state.settings.lock().unwrap();
    f(&mut s);
    s.sync_pinned();
    changed(app, &s);
    s.clone()
}

#[tauri::command]
pub fn layout_move(from: usize, to: usize, app: AppHandle, state: State<AppState>) -> Settings {
    edit(&app, &state, |s| {
        if from < s.layout.len() {
            let item = s.layout.remove(from);
            let to = if to > from { to - 1 } else { to }.min(s.layout.len());
            s.layout.insert(to, item);
        }
    })
}

/// Pin a running app at a position (dragged into the layout).
#[tauri::command]
pub fn layout_insert_app(path: String, to: usize, app: AppHandle, state: State<AppState>) -> Settings {
    edit(&app, &state, |s| {
        let id = path.to_lowercase();
        s.layout.retain(|x| !matches!(x, Slot::App { path } if path.to_lowercase() == id));
        let to = to.min(s.layout.len());
        s.layout.insert(to, Slot::App { path });
    })
}

#[tauri::command]
pub fn layout_remove(index: usize, app: AppHandle, state: State<AppState>) -> Settings {
    edit(&app, &state, |s| {
        if index < s.layout.len() {
            s.layout.remove(index);
        }
    })
}

#[tauri::command]
pub fn layout_add_widget(widget: String, app: AppHandle, state: State<AppState>) -> Settings {
    edit(&app, &state, |s| s.layout.push(Slot::Widget { widget }))
}

#[tauri::command]
pub fn layout_reset(app: AppHandle, state: State<AppState>) -> Settings {
    edit(&app, &state, |s| {
        s.layout.clear();
        s.ensure_layout();
    })
}

#[tauri::command]
pub fn set_theme(id: String, app: AppHandle, state: State<AppState>) -> Settings {
    edit(&app, &state, |s| s.theme_id = id)
}

/// Create or update a custom theme and make it active.
#[tauri::command]
pub fn save_theme(theme: Theme, app: AppHandle, state: State<AppState>) -> Settings {
    edit(&app, &state, |s| {
        s.theme_id = theme.id.clone();
        if let Some(t) = s.custom_themes.iter_mut().find(|t| t.id == theme.id) {
            *t = theme;
        } else {
            s.custom_themes.push(theme);
        }
    })
}

#[tauri::command]
pub fn delete_theme(id: String, app: AppHandle, state: State<AppState>) -> Settings {
    edit(&app, &state, |s| {
        s.custom_themes.retain(|t| t.id != id);
        if s.theme_id == id {
            s.theme_id = "aurora".into();
        }
    })
}
