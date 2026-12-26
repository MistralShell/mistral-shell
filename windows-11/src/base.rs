//! Shared state: settings, theme, language, springs, events and small Win32 helpers. UI thread only unless noted.
use crate::fxbg::Fx;
use crate::gfx::*;
use crate::loc_table::TABLE;
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub type H = isize;
pub fn hw(h: H) -> HWND { HWND(h as *mut _) }
pub fn hi(h: HWND) -> H { h.0 as isize }

// ================================================================ settings (same file and names as the C# version)
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(rename_all = "PascalCase", default)]
pub struct Pin { pub name: Option<String>, pub path: Option<String>, pub aumid: Option<String>, /** a folder: the apps inside */ #[serde(skip_serializing_if = "Option::is_none")] pub items: Option<Vec<Pin>> }
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "PascalCase", default)]
pub struct WCfg { pub r#type: String, pub enabled: bool, pub docked: bool, pub dock_slot: i32, pub x: Option<f64>, pub y: Option<f64>, #[serde(skip_serializing_if = "serde_json::Map::is_empty")] pub opts: serde_json::Map<String, serde_json::Value> }
impl Default for WCfg { fn default() -> Self { WCfg { r#type: String::new(), enabled: true, docked: false, dock_slot: 0, x: None, y: None, opts: Default::default() } } }
/// A saved look + layout: everything from the settings except the personal and per-PC things in `KEEP`.
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(rename_all = "PascalCase", default)]
pub struct Profile { pub name: String, pub data: serde_json::Map<String, serde_json::Value> }
const KEEP: [&str; 19] = ["QuietWindows", "Shelf", "UpdateAuto", "AutostartSet", "Pins", "StartPins", "NoteText", "WeatherCity", "Language", "Monitor", "Profiles", "Profile", "NotifyApps", "HideWindowsTaskbar", "WinKeyOpensStart", "Holdings", "Alarms", "Stickers", "Money"];

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "PascalCase", default)]
pub struct Cfg {
    pub widgets: Vec<WCfg>, pub custom_start: bool, pub custom_quick_panel: bool, pub win_key_opens_start: bool, pub start_pins: Option<Vec<Pin>>,
    pub language: Option<String>, pub notifications: bool, pub notify_apps: bool, pub notify_music: bool, pub notify_system: bool,
    pub bass_react: bool, pub bass_strength: f64, pub bass_only_music: bool,
    pub launch_animation: bool, pub window_animations: bool, pub corner_radius: f64, pub show_tray: bool,
    pub weather_city: Option<String>, pub note_text: Option<String>, pub monitor: Option<String>,
    pub pins: Vec<Pin>, pub hide_windows_taskbar: bool, pub icon_size: f64, pub magnification: f64, pub wave_strength: f64,
    pub theme: Option<String>, pub accent: Option<String>,
    pub show_search: bool, pub show_network: bool, pub show_volume: bool, pub show_battery: bool, pub show_clock: bool, pub show_date: bool, pub show_seconds: bool, pub show_previews: bool,
    pub autostart_set: bool, pub theme_anim: bool, pub liquid: bool, pub snow: bool, pub pet_rabbit: bool, pub pet_panda: bool, pub pet_capy: bool, pub pet_size: f64, pub toast_x: f64, pub toast_y: f64, pub dock_x: f64, pub profiles: Vec<Profile>, pub profile: Option<String>,
    pub shelf: Vec<String>, pub show_shelf: bool, pub isl_files: bool, pub quiet_windows: bool, pub update_auto: bool, pub island: bool, pub isl_music: bool, pub isl_lyrics: bool, pub isl_sys: bool, pub isl_ai: bool, pub isl_notif: bool, pub isl_x: f64, pub isl_size: f64, pub theme_mode: String, pub day_themes: Vec<String>, pub show_mic: bool,
    pub crypto: Vec<String>, pub stocks: Vec<String>, pub currencies: Vec<String>, #[serde(skip_serializing_if = "Option::is_none")] pub money: Option<String>, pub holdings: Vec<crate::market::Hold>, pub alarms: Vec<crate::market::Alarm>, pub stickers: Vec<crate::stick::Sticker>,
    #[serde(flatten)] pub extra: serde_json::Map<String, serde_json::Value>,
}
impl Default for Cfg {
    fn default() -> Self {
        Cfg {
            widgets: vec![], custom_start: true, custom_quick_panel: true, win_key_opens_start: true, start_pins: None, language: Some("auto".into()),
            notifications: true, notify_apps: true, notify_music: true, notify_system: true, bass_react: true, bass_strength: 1.0, bass_only_music: true,
            launch_animation: true, window_animations: true, corner_radius: 18.0, show_tray: true, weather_city: Some("".into()), note_text: Some("".into()), monitor: None,
            pins: vec![], hide_windows_taskbar: false, icon_size: 40.0, magnification: 1.25, wave_strength: 1.0, theme: Some("Grafit".into()), accent: None,
            show_search: true, show_network: true, show_volume: true, show_battery: true, show_clock: true, show_date: true, show_seconds: false, show_previews: true,
            autostart_set: false, theme_anim: true, liquid: true, snow: false, pet_rabbit: false, pet_panda: false, pet_capy: false, pet_size: 100.0, toast_x: 1.0, toast_y: 1.0, dock_x: 0.5, profiles: vec![], profile: None, shelf: vec![], show_shelf: true, isl_files: true, quiet_windows: true, update_auto: true, island: true, isl_music: true, isl_lyrics: true, isl_sys: true, isl_ai: true, isl_notif: false, isl_x: 0.5, isl_size: 100.0, theme_mode: "manual".into(), day_themes: DAY.iter().map(|s| s.to_string()).collect(), show_mic: true,
            crypto: ["BTC", "ETH", "SOL"].map(String::from).into(), stocks: ["AAPL", "TSLA", "NVDA", "RBLX"].map(String::from).into(), currencies: ["USD", "EUR", "GBP"].map(String::from).into(), money: None, holdings: vec![], alarms: vec![], stickers: vec![], extra: Default::default(),
        }
    }
}
pub struct WInfo { pub ty: &'static str, pub glyph: &'static str, pub title: &'static str, pub sub: &'static str, pub w: f32, pub on: bool }
pub static WIDGETS: [WInfo; 21] = [
    WInfo { ty: "media", glyph: "\u{E8D6}", title: "w.musicFull", sub: "w.musicSub", w: 268.0, on: true },
    WInfo { ty: "clock", glyph: "\u{E823}", title: "w.clock", sub: "w.clockSub", w: 156.0, on: false },
    WInfo { ty: "weather", glyph: "\u{E9CA}", title: "w.weather", sub: "w.weatherSub", w: 164.0, on: false },
    WInfo { ty: "viz", glyph: "\u{E9E9}", title: "w.viz", sub: "w.vizSub", w: 146.0, on: false },
    WInfo { ty: "timer", glyph: "\u{E916}", title: "w.timer", sub: "w.timerSub", w: 152.0, on: false },
    WInfo { ty: "notes", glyph: "\u{E70B}", title: "w.notes", sub: "w.notesSub", w: 186.0, on: false },
    WInfo { ty: "net", glyph: "\u{E774}", title: "w.net", sub: "w.netSub", w: 124.0, on: false },
    WInfo { ty: "sysmon", glyph: "\u{E9D9}", title: "w.sysmon", sub: "w.sysmonSub", w: 156.0, on: false },
    WInfo { ty: "ai", glyph: "\u{E99A}", title: "w.ai", sub: "w.aiSub", w: 168.0, on: false },
    WInfo { ty: "devs", glyph: "\u{E83F}", title: "w.devs", sub: "w.devsSub", w: 82.0, on: false },
    WInfo { ty: "crypto", glyph: "\u{E825}", title: "w.crypto", sub: "w.cryptoSub", w: 178.0, on: false },
    WInfo { ty: "stocks", glyph: "\u{E9D2}", title: "w.stocks", sub: "w.stocksSub", w: 178.0, on: false },
    WInfo { ty: "ticker", glyph: "\u{E7F4}", title: "w.ticker", sub: "w.tickerSub", w: 300.0, on: false },
    WInfo { ty: "fx", glyph: "\u{E8AB}", title: "w.fx", sub: "w.fxSub", w: 62.0, on: false },
    WInfo { ty: "folio", glyph: "\u{E8C7}", title: "w.folio", sub: "w.folioSub", w: 190.0, on: false },
    WInfo { ty: "alarm", glyph: "\u{EA8F}", title: "w.alarm", sub: "w.alarmSub", w: 176.0, on: false },
    WInfo { ty: "fear", glyph: "\u{EB05}", title: "w.fear", sub: "w.fearSub", w: 152.0, on: false },
    WInfo { ty: "metals", glyph: "\u{E734}", title: "w.metals", sub: "w.metalsSub", w: 206.0, on: false },
    WInfo { ty: "disk", glyph: "\u{EDA2}", title: "w.disk", sub: "w.diskSub", w: 112.0, on: false },
    WInfo { ty: "speed", glyph: "\u{EC4A}", title: "w.speed", sub: "w.speedSub", w: 156.0, on: false },
    WInfo { ty: "stickers", glyph: "\u{E76E}", title: "w.stickers", sub: "w.stickersSub", w: 128.0, on: false },
];
/// What can be switched on each widget: type, key, text, default.
pub static WOPTS: [(&str, &str, &str, bool); 41] = [
    ("crypto", "rotate", "o.rotate", true), ("stocks", "rotate", "o.rotate", true), ("folio", "hide", "o.hide", false), ("stickers", "top", "o.onTop", false), ("stickers", "outline", "o.outline", true),
    ("crypto", "bounce", "o.bounce", false), ("stocks", "bounce", "o.bounce", false), ("fx", "bounce", "o.bounce", false), ("folio", "bounce", "o.bounce", false), ("alarm", "bounce", "o.bounce", false), ("fear", "bounce", "o.bounce", false), ("metals", "bounce", "o.bounce", false), ("disk", "bounce", "o.bounce", false), ("speed", "bounce", "o.bounce", false),
    ("media", "lyrics", "o.lyrics", true), ("devs", "bounce", "o.bounce", false),
    ("media", "volume", "o.volume", true), ("media", "buttons", "o.buttons", true), ("media", "progress", "o.progress", true), ("media", "bounce", "o.bounce", true),
    ("clock", "analog", "o.analog", true), ("clock", "date", "s.date", true), ("clock", "bounce", "o.bounce", false),
    ("weather", "place", "o.place", true), ("weather", "bounce", "o.bounce", false), ("viz", "bounce", "o.bounce", false), ("timer", "bounce", "o.bounce", false), ("notes", "bounce", "o.bounce", false),
    ("net", "up", "o.upload", true), ("net", "bounce", "o.bounce", false), ("sysmon", "cpu", "o.cpu", true), ("sysmon", "ram", "o.ram", true), ("sysmon", "bounce", "o.bounce", false),
    ("ai", "claude", "o.claude", true), ("ai", "codex", "o.codex", true), ("ai", "time", "o.time", true), ("ai", "tokens", "o.tokens", true), ("ai", "limits", "o.limits", true), ("ai", "week", "o.week", true), ("ai", "notify", "o.aiNotify", false), ("ai", "bounce", "o.bounce", false),
];
/// Set while a window animation runs; everything decorative waits.
pub static FLYING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// How busy the whole PC is, percent.
pub static LOAD: AtomicU32 = AtomicU32::new(0);
thread_local! { /** how many wireless devices report a battery */ pub static DEVN: Cell<usize> = const { Cell::new(0) }; }
pub fn wcfg(ty: &str) -> Option<&'static mut WCfg> { cfg().widgets.iter_mut().find(|w| w.r#type == ty) }
pub fn wopt(ty: &str, k: &str) -> bool { cfg().widgets.iter().find(|w| w.r#type == ty).and_then(|w| w.opts.get(k)).and_then(|v| v.as_bool()).unwrap_or_else(|| WOPTS.iter().any(|o| o.0 == ty && o.1 == k && o.3)) }
/// Width of a widget's content with its current options.
pub fn wwidth(ty: &str) -> f32 {
    let w = winfo(ty).w; let o = |k| wopt(ty, k);
    match ty {
        "media" => w + if o("volume") { 28.0 } else { 0.0 } - if o("buttons") { 0.0 } else { 58.0 }, "clock" => if o("analog") { w } else { w - 40.0 }, "sysmon" => if o("cpu") && o("ram") { w } else { w / 2.0 },
        "fx" => w * (cfg().currencies.iter().filter(|c| **c != crate::market::base()).count().clamp(1, 4) as f32).max(if cfg().currencies.is_empty() { 2.6 } else { 1.2 }), "disk" => w * crate::extras::disk_n() as f32,
        "devs" => w * DEVN.with(|d| d.get()).clamp(1, 4) as f32,
        "ai" => { let one = if o("limits") { w + 34.0 } else if o("tokens") { w } else { w - 34.0 }; if o("claude") && o("codex") { one * 2.0 } else { one } } _ => w,
    }
}
pub fn winfo(t: &str) -> &'static WInfo { WIDGETS.iter().find(|w| w.ty == t).unwrap_or(&WIDGETS[0]) }

pub fn data_dir() -> PathBuf { PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("MistralShell") }
impl Cfg {
    pub fn snapshot(&self) -> serde_json::Map<String, serde_json::Value> { let mut m = match serde_json::to_value(self) { Ok(serde_json::Value::Object(m)) => m, _ => Default::default() }; for k in KEEP { m.remove(k); } for k in self.extra.keys() { m.remove(k); } m }
    pub fn with_profile(&self, p: &Profile) -> Option<Cfg> { let mut v = serde_json::to_value(self).ok()?; let o = v.as_object_mut()?; for (k, x) in &p.data { if !KEEP.contains(&k.as_str()) { o.insert(k.clone(), x.clone()); } } let mut c: Cfg = serde_json::from_value(v).ok()?; c.profile = Some(p.name.clone()); c.ensure(); Some(c) }
    /// Was something changed since the active profile was saved?
    pub fn profile_dirty(&self) -> bool { self.profile.as_ref().and_then(|n| self.profiles.iter().find(|p| &p.name == n)).is_some_and(|p| self.with_profile(p).is_some_and(|c| c.snapshot() != self.snapshot())) }
}
pub fn cfg_path() -> PathBuf { data_dir().join("settings.json") }
impl Cfg {
    pub fn load() -> Cfg {
        let p = cfg_path();
        let old = PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("SquishDock").join("settings.json");
        if !p.exists() && old.exists() { let _ = std::fs::create_dir_all(data_dir()); let _ = std::fs::copy(&old, &p); }
        if let Ok(s) = std::fs::read_to_string(&p) {
            match serde_json::from_str::<Cfg>(s.trim_start_matches('\u{feff}')) {
                Ok(mut c) => { c.ensure(); return c; }
                Err(e) => { log(&format!("settings.json: {e}")); let _ = std::fs::copy(&p, data_dir().join("settings.broken.json")); }
            }
        }
        let mut c = Cfg::default();
        let d = PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
        if let Ok(rd) = std::fs::read_dir(d) {
            for f in rd.flatten() {
                let f = f.path();
                if f.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
                    c.pins.push(Pin { name: f.file_stem().map(|s| s.to_string_lossy().into()), path: Some(f.to_string_lossy().into()), aumid: None, items: None });
                }
            }
        }
        c.ensure(); c.save(); c
    }
    pub fn ensure(&mut self) {
        for i in self.day_themes.len()..4 { self.day_themes.push(DAY[i].into()); }
        for i in &WIDGETS { if !self.widgets.iter().any(|w| w.r#type == i.ty) { self.widgets.push(WCfg { r#type: i.ty.into(), enabled: i.on, docked: i.on, ..Default::default() }); } }
    }
    /// Written to a temp file first, so a crash can never leave half a settings file.
    pub fn save(&self) {
        let _ = std::fs::create_dir_all(data_dir());
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let t = data_dir().join("settings.json.tmp");
            if std::fs::write(&t, s).is_ok() { let _ = std::fs::rename(&t, cfg_path()); }
        }
    }
}
static mut CFG: *mut Cfg = std::ptr::null_mut();
static mut THEME: *mut Theme = std::ptr::null_mut();
#[allow(clippy::mut_from_ref)]
pub fn cfg() -> &'static mut Cfg { unsafe { &mut *CFG } }
pub fn th() -> &'static Theme { unsafe { &*THEME } }
pub fn init_state(c: Cfg) { unsafe { CFG = Box::into_raw(Box::new(c)); THEME = Box::into_raw(Box::new(Theme::from_cfg(cfg()))); } lang_init(); }
/// Where the colours are heading: from, to, since when.
thread_local! { static BLEND: RefCell<Option<(Theme, Theme, Instant)>> = const { RefCell::new(None) }; static COVER: Cell<Option<[Col; 3]>> = const { Cell::new(None) }; pub static HOUR: Cell<i32> = const { Cell::new(-1) }; }
const BLEND_S: f32 = 1.5;
/// Work out the theme again. A different one never jumps in: every colour glides there.
pub fn retheme() {
    let to = Theme::from_cfg(cfg());
    BLEND.with(|b| { let mut b = b.borrow_mut(); let goal = b.as_ref().map_or(th(), |x| &x.1); if *goal != to { *b = Some((th().clone(), to, Instant::now())); } });
}
/// One step of that glide; true while colours are changing.
pub fn theme_step() -> bool {
    BLEND.with(|b| { let mut b = b.borrow_mut(); let Some((from, to, at)) = &*b else { return false }; let t = at.elapsed().as_secs_f32() / BLEND_S; let done = t >= 1.0; let v = if done { to.clone() } else { Theme::blend(from, to, t * t * (3.0 - 2.0 * t)) }; unsafe { *THEME = v; } if done { *b = None; } true })
}
/// Colours of the current album cover (None = no music).
pub fn set_cover(p: Option<[Col; 3]>) { if COVER.with(|c| c.replace(p)) != p && cfg().theme_mode == "cover" { retheme(); } }
/// Morning 5–10, day 10–17, evening 17–21, night.
pub const DAY: [&str; 4] = ["Brzoskwinia", "Lód", "Zachód", "Galaktyka"];
pub const DAY_AT: [i32; 5] = [5, 10, 17, 21, 5];
pub fn day_part() -> usize { let h = HOUR.with(|h| h.get()); match if h < 0 { now().wHour as i32 } else { h } { 5..=9 => 0, 10..=16 => 1, 17..=20 => 2, _ => 3 } }

/// Card rounding follows the user's corner setting.
pub fn rad(base: f32) -> f32 { base * (cfg().corner_radius.max(0.0) as f32 / 24.0) }
/// Rounding of things inside cards: never rounder than the card itself.
pub fn ri(base: f32) -> f32 { let c = cfg().corner_radius.max(0.0) as f32; if c < 0.5 { 0.0 } else { base.min(c * 0.8 + 1.0) } }

pub fn log(s: &str) {
    use std::io::Write;
    let _ = std::fs::create_dir_all(data_dir());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data_dir().join("error.log")) { let t = now(); let _ = writeln!(f, "[{}-{:02}-{:02} {:02}:{:02}:{:02}] {s}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond); }
}

// ================================================================ theme
pub struct Preset { pub name: &'static str, pub top: Col, pub bot: Col, pub accent: Col, pub light: bool, pub fx: Fx, pub c: [Col; 3] }
const fn hx(v: u32) -> Col { rgba((v >> 16) as u8, (v >> 8) as u8, v as u8, 1.0) }
const fn pr(name: &'static str, top: u32, bot: u32, accent: u32, light: bool) -> Preset { Preset { name, top: hx(top), bot: hx(bot), accent: hx(accent), light, fx: Fx::No, c: [hx(top), hx(bot), hx(accent)] } }
const fn pa(name: &'static str, top: u32, bot: u32, accent: u32, fx: Fx, a: u32, b: u32, c: u32) -> Preset { Preset { name, top: hx(top), bot: hx(bot), accent: hx(accent), light: false, fx, c: [hx(a), hx(b), hx(c)] } }
pub static PRESETS: [Preset; 33] = [
    pa("Mistral", 0x4A1C78, 0x1C0A3C, 0x7DEBFF, Fx::Waves, 0x35D6F5, 0xA64BFF, 0xFF6BD8), pa("Lawa", 0x54150A, 0x1C0504, 0xFF8A3C, Fx::Lava, 0xB01C06, 0xFF6A12, 0xFFD658), pa("Lawa lampa", 0x5A1450, 0x240A34, 0xFF7AC2, Fx::Lava, 0x8E1FA8, 0xFF3F8E, 0xFFB26B), pa("Toksyk", 0x123C18, 0x05150A, 0xA6FF4D, Fx::Lava, 0x0E7A34, 0x5BE02E, 0xE8FF7A),
    pa("Ogień", 0x4A1808, 0x180604, 0xFFA13D, Fx::Fire, 0xA81A05, 0xFF7414, 0xFFE27A), pa("Zorza", 0x0C2C44, 0x06101F, 0x6BFFC8, Fx::Aurora, 0x1FE0A0, 0x2FA6FF, 0xB45CFF), pa("Galaktyka", 0x24124E, 0x07061A, 0xB9A2FF, Fx::Nebula, 0x3B2BD6, 0xC236C9, 0x2FC4FF), pa("Plazma", 0x2C0E56, 0x0E0524, 0xFF74E4, Fx::Plasma, 0x5A1FF0, 0xF02FA8, 0x29D8FF),
    pa("Głębia", 0x07344E, 0x03111F, 0x5FE3FF, Fx::Waves, 0x0F6FA8, 0x16A6C4, 0x6FF0E0), pa("Matrix", 0x08200F, 0x020A05, 0x4DFF88, Fx::Matrix, 0x0C5A28, 0x25C05A, 0xC4FFD6), pa("Zima", 0x274766, 0x0E1C30, 0xBFE6FF, Fx::Snow, 0x5D8FBF, 0xA8D4F5, 0xFFFFFF), pa("Hologram", 0x2C2C3C, 0x12121C, 0xE2D4FF, Fx::Holo, 0x6FE3FF, 0xFF8FD8, 0xFFE68A),
    pr("Mięta", 0x1C5A4C, 0x0A2822, 0x7DF5CF, false), pr("Lawenda", 0x4C3F78, 0x221A3C, 0xCDB8FF, false), pr("Kawa", 0x503828, 0x231610, 0xE8B98A, false), pr("Różowe złoto", 0x6E4048, 0x321A20, 0xFFC2B8, false), pr("Północ", 0x16244E, 0x080D22, 0x7FA2FF, false), pr("Karmel", 0x70481C, 0x331E0A, 0xFFC46B, false), pr("Wiśnia", 0x6A1226, 0x2C0610, 0xFF6B86, false),
    pr("Szałwia", 0x4A5C44, 0x1F2A1C, 0xBFDDA6, false), pr("Stal", 0x46525E, 0x1C232A, 0xA9C7DE, false), pr("Złoto", 0x4A3C10, 0x1C1604, 0xFFD84D, false), pr("Piasek", 0xFBF4E6, 0xEEE0C8, 0xC2782A, true), pr("Chmura", 0xF6F4FF, 0xE2DDF6, 0x7A5CF0, true), pr("Brzoskwinia", 0xFFF1EA, 0xFBDCCF, 0xE8603C, true),
    pr("Grafit", 0x22222C, 0x101016, 0x7BD3FF, false),
    pr("Ocean", 0x103460, 0x061630, 0x4FC3F7, false),
    pr("Sakura", 0x6E2850, 0x340E28, 0xFF8AC8, false),
    pr("Neon", 0x281050, 0x0C061E, 0xB388FF, false),
    pr("Las", 0x184630, 0x081E12, 0x69F0AE, false),
    pr("Zachód", 0x6E3418, 0x34120A, 0xFFB74D, false),
    pr("Lód", 0xFAFBFD, 0xE4EAF4, 0x2F80ED, true),
    pr("Czerń", 0x121214, 0x060608, 0xFFFFFF, false),
];
pub const ACCENTS: [&str; 9] = ["#7BD3FF", "#4F8BFF", "#B388FF", "#FF8AC8", "#FF6E6E", "#FFB74D", "#FFE066", "#69F0AE", "#FFFFFF"];
/// `lk` = how light the glass is (0 dark … 1 light), `fxo` = strength of the animated background; both glide between themes.
#[derive(Clone, PartialEq)]
pub struct Theme { pub lk: f32, pub fxo: f32, pub light: bool, pub accent: Col, pub accent2: Col, pub on_accent: Col, pub text: Col, pub sub: Col, pub faint: Col, pub top: Col, pub bot: Col, pub blur: bool, pub fx: Fx, pub c: [Col; 3] }
impl Theme {
    pub fn preset(p: &Preset, accent: Option<Col>, blur: bool) -> Theme {
        let accent = accent.unwrap_or(p.accent);
        let k = rgba(8, 8, 12, 1.0);
        let (top, bot) = if p.light { (p.top, p.bot) } else { (p.top.mix(k, 0.42), p.bot.mix(k, 0.42)) };
        let text = if p.light { rgba(22, 24, 29, 1.0) } else { WHITE };
        Theme {
            lk: p.light as u8 as f32, fxo: 1.0, light: p.light, fx: p.fx, c: p.c, accent, top, bot, text, sub: text.a(0.62), faint: text.a(0.40), blur,
            accent2: Col { r: accent.r * 0.62, g: accent.g * 0.58, b: (accent.b * 0.62 + 0.16).min(1.0), a: 1.0 },
            on_accent: if accent.luma() > 0.55 { rgba(18, 16, 24, 1.0) } else { WHITE },
        }
    }
    fn from_cfg(c: &Cfg) -> Theme {
        let (day, cov) = (c.theme_mode == "daily", if c.theme_mode == "cover" { COVER.with(|c| c.get()) } else { None }); let name = if day { c.day_themes.get(day_part()).map(|s| s.as_str()) } else { c.theme.as_deref() };
        let p = PRESETS.iter().find(|p| Some(p.name) == name).or_else(|| PRESETS.iter().find(|p| p.name == "Grafit")).unwrap_or(&PRESETS[0]);
        let blur = reg_u32(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "EnableTransparency").unwrap_or(1) != 0;
        // the cover recolours the chosen theme but keeps its kind of background
        if let Some([a, b, x]) = cov { let q = Preset { name: "", top: a.tone(0.27), bot: b.tone(0.13), accent: x.tone(x.luma().clamp(0.62, 0.85)), light: false, fx: p.fx, c: [a.tone(0.30), b.tone(0.46), x.tone(0.74)] }; return Theme::preset(&q, None, blur); }
        Theme::preset(p, if day { None } else { c.accent.as_deref().and_then(Col::hex) }, blur)
    }
    fn blend(a: &Theme, b: &Theme, t: f32) -> Theme {
        let m = |x: Col, y: Col| x.mix(y, t); let q = if a.light != b.light { let z = ((t - 0.44) / 0.12).clamp(0.0, 1.0); z * z * (3.0 - 2.0 * z) } else { t }; let mt = |x: Col, y: Col| x.mix(y, q); /* black to white text would vanish against grey glass, so it turns over quickly */ let half = t < 0.5; let same = a.fx == b.fx;
        Theme { lk: a.lk + (b.lk - a.lk) * t, fxo: if same { a.fxo + (1.0 - a.fxo) * t } else if half { a.fxo * (1.0 - 2.0 * t) } else { 2.0 * t - 1.0 }, light: if half { a.light } else { b.light }, fx: if half { a.fx } else { b.fx }, blur: b.blur,
            c: if same { [m(a.c[0], b.c[0]), m(a.c[1], b.c[1]), m(a.c[2], b.c[2])] } else if half { a.c } else { b.c },
            accent: m(a.accent, b.accent), accent2: m(a.accent2, b.accent2), on_accent: m(a.on_accent, b.on_accent), text: mt(a.text, b.text), sub: mt(a.sub, b.sub), faint: mt(a.faint, b.faint), top: m(a.top, b.top), bot: m(a.bot, b.bot) }
    }
    /// Neutral overlay: white on dark glass, black on light glass.
    pub fn ov(&self, a: f32) -> Col { WHITE.a(a).mix(rgba(20, 24, 40, a * 0.9), self.lk) }
    pub fn well(&self) -> Col { self.ov(0.06) }
    pub fn line(&self) -> Col { self.ov(0.09) }
    /// Tint painted over the blurred backdrop. `solid` 0 = see-through dock, 1 = calm panel.
    pub fn glass(&self, solid: f32) -> [(f32, Col); 2] {
        let l = self.lk; let (a, b) = if !self.blur { (0.97, 0.98) } else { (0.50 + 0.12 * l + (0.24 - 0.04 * l) * solid, 0.62 + 0.10 * l + (0.22 - 0.06 * l) * solid) };
        [(0.0, self.top.a(a)), (1.0, self.bot.a(b))]
    }
    pub fn edge(&self) -> [(f32, Col); 3] {
        let l = self.lk; let d = |a: f32| rgba(30, 40, 70, a); [(0.0, WHITE.a(0.26 + 0.69 * l)), (0.35 + 0.15 * l, WHITE.a(0.10).mix(d(0.14), l)), (1.0, WHITE.a(0.07).mix(d(0.18), l))]
    }
}

// ================================================================ language
pub const CODES: [&str; 6] = ["en", "pl", "de", "es", "fr", "uk"];
pub const NATIVE: [&str; 6] = ["English", "Polski", "Deutsch", "Español", "Français", "Українська"];
thread_local! { static LANG: Cell<usize> = const { Cell::new(0) }; static LOCALE: RefCell<HSTRING> = RefCell::new(HSTRING::new()); }
fn user_locale() -> String { let mut b = [0u16; 85]; let n = unsafe { GetUserDefaultLocaleName(&mut b) }; String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize]) }
pub fn sys_lang() -> usize {
    let mut b = [0u16; 85];
    let n = unsafe { LCIDToLocaleName(GetUserDefaultUILanguage() as u32, Some(&mut b), 0) };
    let s = String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize]);
    CODES.iter().position(|c| s.starts_with(c)).unwrap_or(0)
}
pub fn lang_init() {
    let i = match cfg().language.as_deref() { None | Some("") | Some("auto") => sys_lang(), Some(c) => CODES.iter().position(|x| *x == c).unwrap_or(0) };
    LANG.with(|l| l.set(i));
    let u = user_locale();
    let loc = if u.starts_with(CODES[i]) { u } else { ["en-US", "pl-PL", "de-DE", "es-ES", "fr-FR", "uk-UA"][i].into() };
    LOCALE.with(|l| *l.borrow_mut() = HSTRING::from(loc));
}
pub fn lang() -> usize { LANG.with(|l| l.get()) }
pub fn t(key: &str) -> &'static str { match TABLE.binary_search_by(|e| e.0.cmp(key)) { Ok(i) => TABLE[i].1[lang()], Err(_) => { debug_assert!(false, "no text {key}"); "?" } } }
pub fn t1(key: &str, a: impl std::fmt::Display) -> String { t(key).replace("{0}", &a.to_string()) }
pub fn now() -> SYSTEMTIME { unsafe { GetLocalTime() } }
pub enum Df<'a> { Short, Long, Pat(&'a str) }
pub fn date(f: Df) -> String {
    let mut b = [0u16; 120];
    let (fl, pat) = match f { Df::Short => (DATE_SHORTDATE, None), Df::Long => (DATE_LONGDATE, None), Df::Pat(p) => (ENUM_DATE_FORMATS_FLAGS(0), Some(HSTRING::from(p))) };
    let n = LOCALE.with(|l| unsafe { match &pat { Some(p) => GetDateFormatEx(&*l.borrow(), fl, None, p, Some(&mut b), None), None => GetDateFormatEx(&*l.borrow(), fl, None, None, Some(&mut b), None) } });
    let s = String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize]);
    let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

// ================================================================ spring
#[derive(Clone, Copy, Debug)]
pub struct Spring { pub v: f64, pub vel: f64, pub to: f64, pub k: f64, pub d: f64 }
impl Spring {
    pub fn new(v: f64, k: f64, d: f64) -> Spring { Spring { v, vel: 0.0, to: v, k, d } }
    pub fn snap(&mut self, v: f64) { self.v = v; self.to = v; self.vel = 0.0; }
    pub fn f(&self) -> f32 { self.v as f32 }
    /// Returns true while still moving.
    pub fn step(&mut self, dt: f64) -> bool {
        if (self.v - self.to).abs() < 0.0004 && self.vel.abs() < 0.004 { self.v = self.to; self.vel = 0.0; return false; }
        let n = (dt / 0.004).ceil().max(1.0); let h = dt / n;
        for _ in 0..n as i32 { let a = -self.k * (self.v - self.to) - self.d * self.vel; self.vel += a * h; self.v += self.vel * h; }
        true
    }
}

// ================================================================ events
pub enum Ev {
    Move(H, f32, f32), Down(H, u8, f32, f32), Up(H, u8, f32, f32), Leave(H), Wheel(H, f32), Key(H, u16), Char(H, char), Blur(H), Close(H), Lost(H),
    Shell(u32, H), AppBar(u32, isize), Display, Tray, Power, Again,
    Win(u32, H), WinKey, Run(Box<dyn FnOnce(&mut crate::App) + Send>),
}
static QUEUE: Mutex<VecDeque<Ev>> = Mutex::new(VecDeque::new());
static UI_TID: AtomicU32 = AtomicU32::new(0);
pub fn claim_ui_thread() { UI_TID.store(unsafe { GetCurrentThreadId() }, Ordering::SeqCst); }
/// Any thread.
pub fn post(e: Ev) { QUEUE.lock().unwrap().push_back(e); unsafe { let _ = PostThreadMessageW(UI_TID.load(Ordering::SeqCst), WM_NULL, WPARAM(0), LPARAM(0)); } }
/// Any thread: run something on the UI thread.
pub fn on_ui(f: impl FnOnce(&mut crate::App) + Send + 'static) { post(Ev::Run(Box::new(f))); }
pub fn next_ev() -> Option<Ev> { QUEUE.lock().unwrap().pop_front() }

type Act = Box<dyn FnOnce(&mut crate::App)>;
thread_local! { static ACTS: RefCell<VecDeque<Act>> = const { RefCell::new(VecDeque::new()) }; static WAKE: Cell<Option<Instant>> = const { Cell::new(None) }; }
/// UI thread: do this right after the current event/frame.
pub fn later(f: impl FnOnce(&mut crate::App) + 'static) { ACTS.with(|a| a.borrow_mut().push_back(Box::new(f))); }
pub fn next_act() -> Option<Act> { ACTS.with(|a| a.borrow_mut().pop_front()) }
/// Ask the main loop to come round again within `ms`.
/// Counters for "why is it busy": loops, events, dock frames, dock springs moving, ui springs moving, bass kicks. Printed by `--open 8`.
pub static DIAG: [AtomicU32; 6] = [const { AtomicU32::new(0) }; 6];
pub fn tally(n: usize) { DIAG[n].fetch_add(1, Ordering::Relaxed); }
pub fn wake(ms: u64) { let t = Instant::now() + Duration::from_millis(ms); WAKE.with(|w| if w.get().is_none_or(|x| t < x) { w.set(Some(t)) }); }
pub fn take_wake() -> Option<Instant> { WAKE.with(|w| w.take()) }

// ================================================================ registry
pub fn reg_u32(path: &str, name: &str) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(path), &HSTRING::from(name), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)).is_ok().then_some(v) }
}
pub fn reg_str(root: HKEY, path: &str, name: &str) -> Option<String> {
    let mut b = [0u16; 1024]; let mut n = 2048u32;
    unsafe { RegGetValueW(root, &HSTRING::from(path), &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)).is_ok().then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)])) }
}
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub fn autostart() -> bool { reg_str(HKEY_CURRENT_USER, RUN, "MistralShell").is_some() }
/// Is this the installed copy (and not a test build)?
pub fn installed() -> bool { std::env::current_exe().is_ok_and(|e| e.to_string_lossy().contains(r"\Programs\MistralShell\")) }
pub fn set_autostart(on: bool) {
    unsafe {
        let p = HSTRING::from(RUN);
        if on {
            let v = HSTRING::from(format!("\"{}\"", std::env::current_exe().unwrap_or_default().display()));
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &p, w!("MistralShell"), REG_SZ.0, Some(v.as_ptr() as _), (v.len() as u32 + 1) * 2);
        } else { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &p, w!("MistralShell")); }
    }
}

// ================================================================ windows of other apps
pub fn class_of(h: H) -> String { let mut b = [0u16; 128]; let n = unsafe { GetClassNameW(hw(h), &mut b) }; String::from_utf16_lossy(&b[..n.max(0) as usize]) }
pub fn title_of(h: H) -> String { let mut b = [0u16; 512]; let n = unsafe { GetWindowTextW(hw(h), &mut b) }; String::from_utf16_lossy(&b[..n.max(0) as usize]) }
pub fn pid_of(h: H) -> u32 { let mut p = 0; unsafe { GetWindowThreadProcessId(hw(h), Some(&mut p)); } p }
pub fn exe_of(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut b = [0u16; 1024]; let mut n = 1024u32;
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        r.ok().map(|_| String::from_utf16_lossy(&b[..n as usize]).to_lowercase())
    }
}
pub fn alive(h: H) -> bool { unsafe { IsWindow(Some(hw(h))).as_bool() } }
pub fn iconic(h: H) -> bool { unsafe { IsIconic(hw(h)).as_bool() } }
pub fn fg() -> H { hi(unsafe { GetForegroundWindow() }) }
pub fn is_app_window(h: H) -> bool {
    unsafe {
        let w = hw(h);
        if !IsWindowVisible(w).as_bool() || GetWindow(w, GW_OWNER).is_ok_and(|o| !o.is_invalid()) { return false; }
        let ex = GetWindowLongPtrW(w, GWL_EXSTYLE) as u32;
        let appw = ex & WS_EX_APPWINDOW.0 != 0;
        if !appw && ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 { return false; }
        if GetWindowTextLengthW(w) == 0 { return false; }
        let mut c = 0u32;
        if DwmGetWindowAttribute(w, DWMWA_CLOAKED, &mut c as *mut _ as _, 4).is_ok() && c != 0 { return false; }
        !matches!(class_of(h).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow")
    }
}
pub fn activate(h: H) {
    unsafe {
        let w = hw(h);
        if iconic(h) { let _ = ShowWindowAsync(w, SW_RESTORE); }
        if !SetForegroundWindow(w).as_bool() || GetForegroundWindow() != w {
            keybd_event(VK_MENU.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0); // a synthetic ALT unlocks SetForegroundWindow
            let _ = SetForegroundWindow(w);
            keybd_event(VK_MENU.0 as u8, 0, KEYEVENTF_KEYUP, 0);
        }
        let _ = BringWindowToTop(w);
    }
}
pub fn minimize(h: H) { unsafe { let _ = ShowWindowAsync(hw(h), SW_MINIMIZE); } }
pub fn close_win(h: H) { unsafe { let _ = PostMessageW(Some(hw(h)), WM_CLOSE, WPARAM(0), LPARAM(0)); } }
pub fn rect_of(h: H) -> Option<RECT> { let mut r = RECT::default(); unsafe { GetWindowRect(hw(h), &mut r).ok()?; } Some(r) }
pub fn is_fullscreen(h: H) -> bool {
    unsafe {
        if h == 0 || h == hi(GetShellWindow()) || h == hi(GetDesktopWindow()) || matches!(class_of(h).as_str(), "Progman" | "WorkerW") { return false; }
        let Some(r) = rect_of(h) else { return false };
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(MonitorFromWindow(hw(h), MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() { return false; }
        let m = mi.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}
/// Tests can pretend the mouse is somewhere else, so they never move the real one. 0 = off.
pub static TEST_CURSOR: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
pub fn cursor() -> (i32, i32) { let v = TEST_CURSOR.load(Ordering::Relaxed); if v != 0 { return ((v >> 16) as i32, (v & 0xffff) as i32); } let mut p = POINT::default(); unsafe { let _ = GetCursorPos(&mut p); } (p.x, p.y) }
pub fn win_combo(k: u8) {
    unsafe {
        let z = KEYBD_EVENT_FLAGS(0); let l = VK_LWIN.0 as u8;
        keybd_event(l, 0, z, 0);
        if k != 0 { keybd_event(k, 0, z, 0); keybd_event(k, 0, KEYEVENTF_KEYUP, 0); }
        keybd_event(l, 0, KEYEVENTF_KEYUP, 0);
    }
}
pub fn open(what: &str, args: Option<&str>) { open_verb(what, args, "open") }
/// ShellExecute can take seconds, so it never runs on the UI thread.
pub fn open_verb(what: &str, args: Option<&str>, verb: &'static str) {
    let (w, a) = (HSTRING::from(what), HSTRING::from(args.unwrap_or("")));
    let dir = PathBuf::from(what).parent().filter(|p| p.is_dir()).map(|p| HSTRING::from(p.as_os_str())).unwrap_or_default();
    unsafe { let _ = AllowSetForegroundWindow(ASFW_ANY); }
    std::thread::spawn(move || unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        let hide = w.to_string_lossy().eq_ignore_ascii_case("shutdown.exe");
        ShellExecuteW(None, &HSTRING::from(verb), &w, &a, &dir, if hide { SW_HIDE } else { SW_SHOWNORMAL });
        std::thread::sleep(Duration::from_secs(2));
    });
}
/// Lets Windows' hidden taskbar work for a moment without being seen (its hidden-icons button is dead while it is hidden).
pub fn taskbar_ghost() { unsafe { if let Ok(t) = FindWindowW(w!("Shell_TrayWnd"), None) { SetWindowLongPtrW(t, GWL_EXSTYLE, GetWindowLongPtrW(t, GWL_EXSTYLE) | WS_EX_LAYERED.0 as isize); let _ = SetLayeredWindowAttributes(t, COLORREF(0), 0, LWA_ALPHA); let _ = ShowWindow(t, SW_SHOWNA); } } }
/// A tooltip of the taskbar stays on the screen forever when the taskbar disappears under it.
pub fn drop_taskbar_tips() {
    unsafe {
        let Ok(t) = FindWindowW(w!("Shell_TrayWnd"), None) else { return }; let pid = pid_of(hi(t)); let mut p = None;
        for _ in 0..200 { let Ok(n) = FindWindowExW(None, p, w!("Xaml_WindowedPopupClass"), None) else { return }; if n.is_invalid() { return; } p = Some(n); if IsWindowVisible(n).as_bool() && pid_of(hi(n)) == pid && rect_of(hi(n)).is_some_and(|r| r.bottom - r.top < 90) { let _ = ShowWindowAsync(n, SW_HIDE); } }
    }
}
pub fn taskbar(show: bool) {
    if !show { drop_taskbar_tips(); }
    unsafe {
        if let (true, Ok(t)) = (show, FindWindowW(w!("Shell_TrayWnd"), None)) { if GetWindowLongPtrW(t, GWL_EXSTYLE) as u32 & WS_EX_LAYERED.0 != 0 { let _ = SetLayeredWindowAttributes(t, COLORREF(0), 255, LWA_ALPHA); } }
        let c = if show { SW_SHOW } else { SW_HIDE };
        if let Ok(t) = FindWindowW(w!("Shell_TrayWnd"), None) { let _ = ShowWindow(t, c); }
        let mut s = None;
        while let Ok(n) = FindWindowExW(None, s, w!("Shell_SecondaryTrayWnd"), None) { if n.is_invalid() { break; } let _ = ShowWindow(n, c); s = Some(n); }
    }
}

// ================================================================ monitors
#[derive(Clone, Debug)]
pub struct Mon { pub dev: String, pub num: u32, pub primary: bool, pub full: RECT, pub work: RECT, pub scale: f32, pub name: Option<String> }
pub fn monitors() -> Vec<Mon> {
    unsafe extern "system" fn cb(m: HMONITOR, _d: HDC, _r: *mut RECT, l: LPARAM) -> BOOL { unsafe { (*(l.0 as *mut Vec<HMONITOR>)).push(m); } BOOL(1) }
    let mut hs: Vec<HMONITOR> = vec![];
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut hs as *mut _ as isize)); }
    let mut v: Vec<Mon> = hs.iter().filter_map(|h| mon_info(*h)).collect();
    v.sort_by_key(|m| (m.full.left, m.full.top)); v
}
fn mon_info(h: HMONITOR) -> Option<Mon> {
    unsafe {
        let mut mi = MONITORINFOEXW::default(); mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if !GetMonitorInfoW(h, &mut mi as *mut _ as *mut MONITORINFO).as_bool() { return None; }
        let z = |b: &[u16]| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]);
        let dev = z(&mi.szDevice);
        let (mut x, mut y) = (96, 96); let _ = GetDpiForMonitor(h, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        let mut dd = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        let name = EnumDisplayDevicesW(&HSTRING::from(&dev), 0, &mut dd, 0).as_bool().then(|| z(&dd.DeviceString)).filter(|n| !n.is_empty() && !n.contains("PnP") && !n.contains("Generic") && !n.contains("Ogólny"));
        let num = dev.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(1);
        Some(Mon { dev, num, primary: mi.monitorInfo.dwFlags & 1 != 0, full: mi.monitorInfo.rcMonitor, work: mi.monitorInfo.rcWork, scale: x as f32 / 96.0, name })
    }
}
pub fn target_mon() -> Mon {
    let a = monitors();
    a.iter().find(|m| cfg().monitor.as_deref() == Some(m.dev.as_str())).or_else(|| a.iter().find(|m| m.primary)).or(a.first()).cloned()
        .unwrap_or(Mon { dev: String::new(), num: 1, primary: true, full: RECT { left: 0, top: 0, right: 1280, bottom: 720 }, work: RECT { left: 0, top: 0, right: 1280, bottom: 720 }, scale: 1.0, name: None })
}
pub fn mon_at(x: i32, y: i32) -> Mon { unsafe { mon_info(MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST)) }.unwrap_or_else(target_mon) }

/// Remembers "draw me again at …" requests made while something was drawn, so other windows waking up can't lose them.
#[derive(Default)]
pub struct Due(Option<Instant>);
impl Due {
    pub fn due(&mut self) -> bool { let n = Instant::now(); match self.0 { Some(t) if n >= t => { self.0 = None; true } Some(t) => { wake((t - n).as_millis() as u64 + 1); false } None => false } }
    pub fn join(&mut self, o: Due) { self.0 = match (self.0, o.0) { (Some(a), Some(b)) => Some(a.min(b)), (a, b) => a.or(b) }; }
    pub fn track<R>(&mut self, f: impl FnOnce() -> R) -> R { let old = take_wake(); let r = f(); self.0 = take_wake(); WAKE.with(|w| w.set(match (old, self.0) { (Some(a), Some(b)) => Some(a.min(b)), (a, b) => a.or(b) })); r }
}
