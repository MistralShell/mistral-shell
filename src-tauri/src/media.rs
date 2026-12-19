//! "Now playing" from Windows media controls: works with Spotify, YouTube in any
//! browser, and any other player that shows up in the Windows volume overlay.

use base64::Engine;
use serde::Serialize;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as SessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::DataReader;

/// Last known song, kept by the background thread. Commands only read this,
/// so the UI never waits for Windows media services.
static LAST: LazyLock<Mutex<Media>> = LazyLock::new(Default::default);

fn init_com() {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct Media {
    pub active: bool,
    pub title: String,
    pub artist: String,
    /// "spotify", "youtube", "browser" or the app name
    pub source: String,
    pub playing: bool,
    pub position_ms: f64,
    pub duration_ms: f64,
    /// data: URL of the album art (sent only when the song changes)
    pub art: Option<String>,
}

fn session() -> Option<Session> {
    let mgr = SessionManager::RequestAsync().ok()?.get().ok()?;
    mgr.GetCurrentSession().ok()
}

fn source_name(id: &str, title: &str) -> String {
    let l = id.to_lowercase();
    if l.contains("spotify") {
        "spotify".into()
    } else if (l.contains("chrome") || l.contains("msedge") || l.contains("firefox") || l.contains("opera") || l.contains("brave"))
        && !title.is_empty()
    {
        // Browsers don't say which site plays; YouTube is by far the most common.
        "browser".into()
    } else {
        id.split(['!', '\\', '.']).find(|s| !s.is_empty()).unwrap_or("").to_string()
    }
}

fn read_art(s: &Session) -> Option<String> {
    let props = s.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let thumb = props.Thumbnail().ok()?;
    let stream = thumb.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 8_000_000 {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    reader.LoadAsync(size).ok()?.get().ok()?;
    let mut buf = vec![0u8; size as usize];
    reader.ReadBytes(&mut buf).ok()?;
    let ct = stream.ContentType().map(|c| c.to_string()).unwrap_or_else(|_| "image/png".into());
    Some(format!("data:{};base64,{}", if ct.is_empty() { "image/png".into() } else { ct },
        base64::engine::general_purpose::STANDARD.encode(buf)))
}

fn read() -> Media {
    let Some(s) = session() else { return Media::default() };
    let Ok(props) = s.TryGetMediaPropertiesAsync().and_then(|op| op.get()) else { return Media::default() };
    let title = props.Title().map(|t| t.to_string()).unwrap_or_default();
    let artist = props.Artist().map(|t| t.to_string()).unwrap_or_default();
    let playing = s
        .GetPlaybackInfo()
        .and_then(|i| i.PlaybackStatus())
        .map(|st| st == Status::Playing)
        .unwrap_or(false);
    let id = s.SourceAppUserModelId().map(|t| t.to_string()).unwrap_or_default();
    let (mut pos, mut dur) = (0.0, 0.0);
    if let Ok(tl) = s.GetTimelineProperties() {
        pos = tl.Position().map(|p| p.Duration as f64 / 10_000.0).unwrap_or(0.0);
        dur = tl.EndTime().map(|p| p.Duration as f64 / 10_000.0).unwrap_or(0.0);
        // Position is only updated now and then; add the time since then.
        if playing {
            if let Ok(updated) = tl.LastUpdatedTime() {
                // DateTime = 100ns ticks since 1601-01-01
                let unix_ms = (updated.UniversalTime - 116_444_736_000_000_000) as f64 / 10_000.0;
                let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as f64).unwrap_or(0.0);
                if unix_ms > 0.0 && now_ms > unix_ms {
                    pos += now_ms - unix_ms;
                }
            }
        }
        if dur > 0.0 {
            pos = pos.min(dur);
        }
    }
    Media {
        active: !title.is_empty(),
        source: source_name(&id, &title),
        title,
        artist,
        playing,
        position_ms: pos,
        duration_ms: dur,
        art: None,
    }
}

/// play_pause / next / previous
#[tauri::command]
pub fn media_control(action: String) {
    std::thread::spawn(move || {
        init_com();
        if let Some(s) = session() {
            let _ = match action.as_str() {
                "next" => s.TrySkipNextAsync().and_then(|o| o.get()),
                "previous" => s.TrySkipPreviousAsync().and_then(|o| o.get()),
                _ => s.TryTogglePlayPauseAsync().and_then(|o| o.get()),
            };
        }
    });
}

/// Watch the current song and send "media" to the dock when something changes.
pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        init_com();
        let mut last = Media::default();
        let mut last_song = String::new();
        let mut art: Option<String> = None;
        loop {
            std::thread::sleep(Duration::from_millis(1000));
            if app.get_webview_window("dock").is_none() {
                continue;
            }
            let mut m = read();
            *LAST.lock().unwrap() = Media { art: art.clone(), ..m.clone() };
            let song = format!("{}|{}", m.title, m.artist);
            if song != last_song {
                last_song = song;
                art = session().and_then(|s| read_art(&s));
                m.art = art.clone();
                *LAST.lock().unwrap() = m.clone();
                let _ = app.emit_to("dock", "media", &m);
                last = m;
                continue;
            }
            // Re-send while playing (position) or when play/pause changes.
            let changed = m.playing != last.playing || m.active != last.active || m.playing;
            if changed {
                m.art = art.clone();
                let _ = app.emit_to("dock", "media", &m);
                last = m;
            }
        }
    });
}

/// The current song (from the background thread's cache, never blocks).
#[tauri::command]
pub fn media_now() -> Media {
    LAST.lock().unwrap().clone()
}
