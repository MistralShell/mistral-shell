//! Installed apps for the Launchpad and Spotlight: the Start menu shortcuts
//! (yours and the shared ones), with big icons from the Windows shell.

use base64::Engine;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

#[derive(Debug, Clone, Serialize)]
pub struct AppEntry {
    /// Shortcut path, also used to start the app.
    pub path: String,
    pub name: String,
    /// Start menu folder ("" = top level).
    pub folder: String,
}

static ICONS: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Default::default);

/// Names that are not real apps (uninstallers, readmes, web links…).
const SKIP: &[&str] = &[
    "uninstall", "odinstal", "readme", "read me", "help", "pomoc", "documentation", "dokumentacja",
    "website", "license", "licencja", "release notes", "changelog", "manual", "faq",
];

fn start_menu_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    for var in ["PROGRAMDATA", "APPDATA"] {
        if let Ok(base) = std::env::var(var) {
            v.push(Path::new(&base).join(r"Microsoft\Windows\Start Menu\Programs"));
        }
    }
    v
}

fn walk(dir: &Path, root: &Path, out: &mut Vec<AppEntry>, depth: u32) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if depth < 3 {
                walk(&p, root, out, depth + 1);
            }
            continue;
        }
        if !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) {
            continue;
        }
        let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let low = name.to_lowercase();
        if name.is_empty() || SKIP.iter().any(|s| low.contains(s)) {
            continue;
        }
        let folder = p
            .parent()
            .and_then(|f| f.strip_prefix(root).ok())
            .and_then(|r| r.components().next())
            .map(|c| c.as_os_str().to_string_lossy().to_string())
            .unwrap_or_default();
        out.push(AppEntry { path: p.to_string_lossy().to_string(), name, folder });
    }
}

pub fn scan() -> Vec<AppEntry> {
    let mut all = Vec::new();
    for root in start_menu_dirs() {
        walk(&root, &root, &mut all, 0);
    }
    all.sort_by_key(|a| a.name.to_lowercase());
    all.dedup_by_key(|a| a.name.to_lowercase());
    all
}

/// Big (256 px, scaled to 128) icon, or the 48 px one for apps without a big icon.
fn icon_png(path: &str) -> Option<Vec<u8>> {
    use windows::Win32::UI::Controls::{IImageList, ILD_TRANSPARENT};
    use windows::Win32::UI::Shell::SHGetImageList;
    use windows_sys::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_SYSICONINDEX};
    const SHIL_EXTRALARGE: i32 = 2;
    const SHIL_JUMBO: i32 = 4;
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        let w = crate::winapi::wide(path);
        let mut info: SHFILEINFOW = std::mem::zeroed();
        if SHGetFileInfoW(w.as_ptr(), 0, &mut info, std::mem::size_of::<SHFILEINFOW>() as u32, SHGFI_SYSICONINDEX) == 0 {
            return None;
        }
        let get = |list: i32, size: u32| -> Option<Vec<u8>> {
            let il: IImageList = SHGetImageList(list).ok()?;
            let hicon = il.GetIcon(info.iIcon, ILD_TRANSPARENT.0).ok()?;
            let h = hicon.0 as windows_sys::Win32::UI::WindowsAndMessaging::HICON;
            let px = crate::winapi::hicon_rgba(h, size);
            windows_sys::Win32::UI::WindowsAndMessaging::DestroyIcon(h);
            px
        };
        if let Some(px) = get(SHIL_JUMBO, 256) {
            // Apps without a real big icon get a small one in the top-left corner.
            let big = px.chunks_exact(4).enumerate().any(|(i, c)| c[3] > 8 && (i % 256 >= 56 || i / 256 >= 56));
            if big {
                return crate::winapi::rgba_png(&half(&px, 256), 128);
            }
        }
        let px = get(SHIL_EXTRALARGE, 48)?;
        crate::winapi::rgba_png(&px, 48)
    }
}

/// Downscale RGBA by 2 (box filter, alpha-weighted so edges stay clean).
fn half(px: &[u8], size: usize) -> Vec<u8> {
    let n = size / 2;
    let mut out = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let (mut r, mut g, mut b, mut a) = (0u32, 0u32, 0u32, 0u32);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let i = ((y * 2 + dy) * size + x * 2 + dx) * 4;
                let al = px[i + 3] as u32;
                r += px[i] as u32 * al;
                g += px[i + 1] as u32 * al;
                b += px[i + 2] as u32 * al;
                a += al;
            }
            let o = (y * n + x) * 4;
            if a > 0 {
                out[o] = (r / a) as u8;
                out[o + 1] = (g / a) as u8;
                out[o + 2] = (b / a) as u8;
            }
            out[o + 3] = (a / 4) as u8;
        }
    }
    out
}

pub fn icon_url(path: &str) -> Option<String> {
    if let Some(u) = ICONS.lock().unwrap().get(path) {
        return Some(u.clone());
    }
    let png = icon_png(path)?;
    let url = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png));
    ICONS.lock().unwrap().insert(path.to_string(), url.clone());
    Some(url)
}

/// Warm up the icon cache in the background so the Launchpad opens instantly.
pub fn warm_up() {
    std::thread::spawn(|| {
        for a in scan() {
            let _ = icon_url(&a.path);
        }
    });
}

#[tauri::command]
pub async fn apps_list() -> Vec<AppEntry> {
    scan()
}

#[tauri::command]
pub async fn app_icon(path: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || icon_url(&path)).await.ok().flatten()
}

/// Start an app / open a link, then hide the launcher windows.
#[tauri::command]
pub async fn app_open(target: String, app: tauri::AppHandle) {
    crate::winapi::launch(&target);
    crate::launcher::hide_all(&app);
}
