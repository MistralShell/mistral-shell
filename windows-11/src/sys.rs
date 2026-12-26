//! Shell integration: icons, installed apps, running windows, Win key, tray flyout, volume/network/battery.
use crate::base::*;
use crate::gfx::*;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::WinSock::AF_UNSPEC;
use windows::Win32::System::Com::StructuredStorage::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn com_sta() { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE); } }
pub fn com_mta() { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } }
fn take(p: PWSTR) -> Option<String> { unsafe { let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as *const c_void)); s.filter(|s| !s.trim().is_empty()) } }

// ================================================================ pictures
fn hbm_raw(h: HBITMAP) -> Option<Raw> {
    unsafe {
        let mut b = BITMAP::default();
        if GetObjectW(h.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as _)) == 0 { return None; }
        let (w, hh) = (b.bmWidth, b.bmHeight.abs());
        let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -hh, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut px = vec![0u8; (w * hh * 4) as usize];
        let dc = GetDC(None);
        let n = GetDIBits(dc, h, 0, hh as u32, Some(px.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        if n == 0 { return None; }
        if px.chunks_exact(4).all(|p| p[3] == 0) { px.chunks_exact_mut(4).for_each(|p| p[3] = 255); }
        Some(Raw { w: w as u32, h: hh as u32, px })
    }
}
fn shell_icon(name: &str, size: i32) -> Option<Raw> { shell_pic(name, size, 1 | 4) }
/// Flags: 4 = the icon, without it a thumbnail of the contents.
fn shell_pic(name: &str, size: i32, fl: i32) -> Option<Raw> {
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(name), None::<&IBindCtx>).ok()?;
        let h = f.GetImage(SIZE { cx: size, cy: size }, SIIGBF(fl)).ok()?;
        let r = hbm_raw(h); let _ = DeleteObject(h.into()); r
    }
}
fn window_icon(h: H) -> Option<Raw> {
    unsafe {
        let mut ic = 0usize;
        SendMessageTimeoutW(hw(h), WM_GETICON, WPARAM(1), LPARAM(0), SMTO_ABORTIFHUNG, 200, Some(&mut ic));
        if ic == 0 { ic = GetClassLongPtrW(hw(h), GCLP_HICON); }
        if ic == 0 { return None; }
        let mut ii = ICONINFO::default(); GetIconInfo(HICON(ic as *mut _), &mut ii).ok()?;
        let r = hbm_raw(ii.hbmColor); let _ = DeleteObject(ii.hbmColor.into()); let _ = DeleteObject(ii.hbmMask.into());
        r.map(|mut r| { r.px.chunks_exact_mut(4).for_each(|p| { let a = p[3] as u32; for c in &mut p[..3] { *c = (*c as u32 * a / 255) as u8; } }); r })
    }
}
/// Decode png/jpg/… bytes, shrunk so the longer side is at most `max`.
pub fn decode(bytes: &[u8], max: u32) -> Option<Raw> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let s = f.CreateStream().ok()?; s.InitializeFromMemory(bytes).ok()?;
        let d = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
        let fr = d.GetFrame(0).ok()?; let (mut w, mut h) = (0, 0); fr.GetSize(&mut w, &mut h).ok()?;
        if w == 0 || h == 0 || w > 20000 || h > 20000 { return None; }
        let k = (max as f32 / w.max(h) as f32).min(1.0); let (nw, nh) = (((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1));
        let sc = f.CreateBitmapScaler().ok()?; sc.Initialize(&fr, nw, nh, WICBitmapInterpolationModeFant).ok()?;
        let cv = f.CreateFormatConverter().ok()?; cv.Initialize(&sc, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let mut px = vec![0u8; (nw * nh * 4) as usize]; cv.CopyPixels(std::ptr::null(), nw * 4, &mut px).ok()?;
        Some(Raw { w: nw, h: nh, px })
    }
}

/// Raw pixels of each frame of an animation: number, width, height, premultiplied BGRA.
pub fn each_frame(bytes: &[u8], max: usize, mut f: impl FnMut(usize, usize, usize, &[u8])) -> Option<()> {
    unsafe {
        let w: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?; let s = w.CreateStream().ok()?; s.InitializeFromMemory(bytes).ok()?;
        let d = w.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?; let n = d.GetFrameCount().ok()? as usize;
        for i in 0..n.min(max) { let fr = d.GetFrame(i as u32).ok()?; let (mut a, mut b) = (0, 0); fr.GetSize(&mut a, &mut b).ok()?; if a == 0 || b == 0 || a as u64 * b as u64 > 16_000_000 { return None; } let cv = w.CreateFormatConverter().ok()?; cv.Initialize(&fr, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?; let mut px = vec![0u8; (a * b * 4) as usize]; cv.CopyPixels(std::ptr::null(), a * 4, &mut px).ok()?; f(i, a as usize, b as usize, &px); }
        Some(())
    }
}
/// The Windows "open file" window for pictures. Call on a thread of its own.
pub fn pick_picture() -> Option<std::path::PathBuf> {
    use windows::Win32::UI::Shell::{Common::COMDLG_FILTERSPEC, FileOpenDialog, IFileOpenDialog, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, SIGDN_FILESYSPATH};
    unsafe { let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?; let _ = d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("GIF, PNG, JPG, WEBP"), pszSpec: w!("*.gif;*.png;*.jpg;*.jpeg;*.webp") }]); let _ = d.SetOptions(d.GetOptions().ok()? | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM); d.Show(None).ok()?; take(d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?).map(std::path::PathBuf::from) }
}

// ---- icons are loaded on worker threads and pop in when ready
type Job = (String, i32);
thread_local! { static ICONS: RefCell<HashMap<Job, Option<Pic>>> = RefCell::new(HashMap::new()); }
static JOBS: OnceLock<Sender<Job>> = OnceLock::new();
fn icon_workers() -> &'static Sender<Job> {
    JOBS.get_or_init(|| {
        let (tx, rx) = channel::<Job>(); let rx = Arc::new(Mutex::new(rx));
        for _ in 0..2 {
            let rx = rx.clone();
            std::thread::spawn(move || { com_sta(); loop {
                let j = { let g = rx.lock().unwrap(); g.recv() }; let Ok(j) = j else { break };
                let raw = j.0.split('|').find_map(|p| if let Some(h) = p.strip_prefix("hwnd:") { window_icon(h.parse().unwrap_or(0)) } else if let Some(p) = p.strip_prefix("thumb:") { shell_pic(p, j.1, 1) } else { shell_icon(p, j.1) });
                if let Some(raw) = raw { on_ui(move |a| { ICONS.with(|m| m.borrow_mut().insert(j, Some(Img::new(raw)))); a.repaint(); }); }
            } });
        }
        tx
    })
}
/// `key` = shell paths separated by '|' (first that works wins). None while loading or when there is no icon.
pub fn icon(key: &str, size: i32) -> Option<Pic> {
    ICONS.with(|m| {
        let k = (key.to_string(), size);
        if let Some(p) = m.borrow().get(&k) { return p.clone(); }
        m.borrow_mut().insert(k.clone(), None); let _ = icon_workers().send(k); None
    })
}
/// On a busy PC Windows sometimes hands out a blank "generic app" icon at first, so the startup set is loaded once more.
pub fn refresh_icons() { let k: Vec<Job> = ICONS.with(|m| m.borrow().keys().cloned().collect()); for j in k { let _ = icon_workers().send(j); } }
pub fn apps_path(id: &str) -> String { format!("shell:AppsFolder\\{id}") }

// ================================================================ shell properties
const PK_AUMID: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 };
pub const PK_DESC: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x0cef7d53_fa64_11d1_a203_0000f81fedee), pid: 3 };
pub const PK_DEVNAME: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };
pub fn prop(s: &IPropertyStore, k: &PROPERTYKEY) -> Option<String> { unsafe { let v = s.GetValue(k).ok()?; if v.vt().0 != 31 { return None; } take(PropVariantToStringAlloc(&v).ok()?) } }
fn win_aumid(h: H) -> Option<String> { unsafe { prop(&SHGetPropertyStoreForWindow::<IPropertyStore>(hw(h)).ok()?, &PK_AUMID) } }
pub fn file_prop(p: &str, k: &PROPERTYKEY) -> Option<String> { unsafe { prop(&SHGetPropertyStoreFromParsingName::<_, _, IPropertyStore>(&HSTRING::from(p), None::<&IBindCtx>, GPS_DEFAULT).ok()?, k) } }
pub fn file_aumid(p: &str) -> Option<String> { file_prop(p, &PK_AUMID) }
fn display_name(p: &str) -> Option<String> { unsafe { let i: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(p), None::<&IBindCtx>).ok()?; take(i.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?) } }
pub fn resolve_lnk(p: &str) -> Option<String> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(p), STGM(0)).ok()?;
        let mut b = [0u16; 1024]; l.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?;
        let n = b.iter().position(|c| *c == 0)?; (n > 0).then(|| String::from_utf16_lossy(&b[..n]).to_lowercase())
    }
}

// ================================================================ installed apps (what Windows calls "All apps")
#[derive(Clone, Debug)]
pub struct AppEntry { pub name: String, pub id: String, pub lower: String, pub file: Option<String> }
thread_local! { static APPS: RefCell<std::rc::Rc<Vec<AppEntry>>> = RefCell::new(Default::default()); }
pub fn apps() -> std::rc::Rc<Vec<AppEntry>> { APPS.with(|a| a.borrow().clone()) }
static APPS_BUSY: AtomicBool = AtomicBool::new(false);
pub fn refresh_apps() {
    if APPS_BUSY.swap(true, Ordering::SeqCst) { return; }
    std::thread::spawn(|| { com_sta(); let v = enum_apps(); APPS_BUSY.store(false, Ordering::SeqCst); if !v.is_empty() { on_ui(move |a| { APPS.with(|x| *x.borrow_mut() = std::rc::Rc::new(v)); a.repaint(); }); } });
}
fn enum_apps() -> Vec<AppEntry> {
    const JUNK: [&str; 10] = ["uninstall", "odinstaluj", "deinstall", "désinstaller", "desinstalar", "readme", "release notes", "license", "licencja", "видалити"];
    const EXT: [&str; 8] = [".txt", ".chm", ".url", ".pdf", ".htm", ".html", ".rtf", ".md"];
    let mut v = vec![]; let mut seen = HashSet::new();
    unsafe {
        let Ok(f) = SHGetKnownFolderItem::<IShellItem>(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) else { return v };
        let Ok(e) = f.BindToHandler::<_, IEnumShellItems>(None::<&IBindCtx>, &BHID_EnumItems) else { return v };
        loop {
            let mut it = [None]; let mut n = 0;
            if e.Next(&mut it, Some(&mut n)).is_err() || n == 0 { break; }
            let Some(i) = it[0].take() else { break };
            let (Some(name), Some(id)) = (i.GetDisplayName(SIGDN_NORMALDISPLAY).ok().and_then(take), i.GetDisplayName(SIGDN_PARENTRELATIVEPARSING).ok().and_then(take)) else { continue };
            let (lower, li) = (name.to_lowercase(), id.to_lowercase());
            if JUNK.iter().any(|j| lower.contains(j)) || li.starts_with("http") || EXT.iter().any(|x| li.ends_with(x)) || !seen.insert(format!("{lower}|{li}")) { continue; }
            v.push(AppEntry { file: known_path(&id), name, id, lower });
        }
    }
    v.sort_by_cached_key(|a| fold(&a.lower)); v
}
/// Lets "Ł" sort next to "L" and makes search ignore accents.
pub fn fold(s: &str) -> String { s.to_lowercase().chars().map(|c| match c { 'ą' | 'á' | 'à' | 'â' | 'ä' => 'a', 'ć' | 'ç' => 'c', 'ę' | 'é' | 'è' | 'ê' | 'ë' => 'e', 'ł' => 'l', 'ń' | 'ñ' => 'n', 'ó' | 'ö' | 'ô' => 'o', 'ś' => 's', 'ź' | 'ż' => 'z', 'ü' | 'ú' | 'ù' | 'û' => 'u', 'í' | 'î' | 'ï' => 'i', _ => c }).collect() }
/// "{GUID}\Blender\blender.exe" → full path
pub fn known_path(id: &str) -> Option<String> {
    let ok = |p: String| std::path::Path::new(&p).is_file().then_some(p);
    if id.len() > 3 && id.as_bytes()[1] == b':' { return ok(id.into()); }
    if !id.starts_with('{') { return None; }
    let e = id.find('}')?; let g = GUID::try_from(&id[1..e]).ok()?;
    unsafe { let r = take(SHGetKnownFolderPath(&g, KF_FLAG_DEFAULT, None).ok()?)?; ok(format!("{r}{}", &id[e + 1..])) }
}
pub fn icon_key(a: &AppEntry) -> String { match &a.file { Some(f) => format!("{}|{f}", apps_path(&a.id)), None => apps_path(&a.id) } }
pub fn launch_app(a: &AppEntry, admin: bool) { let gone = !apps().iter().any(|x| x.id == a.id); match (&a.file, admin) { (Some(f), true) => open_verb(f, None, "runas"), (Some(f), _) if gone => open(f, None), _ => open("explorer.exe", Some(&apps_path(&a.id))) } }

// ================================================================ running windows
#[derive(Clone, Debug)]
pub struct Running { pub key: String, pub exe: Option<String>, pub aumid: Option<String>, pub name: String, pub wins: Vec<H> }
#[derive(Default)]
pub struct Tracker { pub known: HashSet<H>, primed: bool, exe: HashMap<u32, Option<String>>, aumid: HashMap<H, Option<String>>, names: HashMap<String, String>, pub due: Option<Instant>, pub poll: Option<Instant> }
unsafe extern "system" fn win_event(_: HWINEVENTHOOK, ev: u32, h: HWND, obj: i32, _c: i32, _t: u32, _m: u32) {
    if obj != 0 || h.is_invalid() { return; }
    if ev == EVENT_OBJECT_SHOW && unsafe { GetWindowLongPtrW(h, GWL_STYLE) } as u32 & WS_CHILD.0 != 0 { return; }
    post(Ev::Win(ev, hi(h)));
}
unsafe extern "system" fn enum_cb(h: HWND, l: LPARAM) -> BOOL { unsafe { (*(l.0 as *mut Vec<H>)).push(hi(h)); } BOOL(1) }
impl Tracker {
    pub fn start() -> Tracker {
        for (a, b) in [(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND), (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND), (EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW)] {
            unsafe { SetWinEventHook(a, b, None, Some(win_event), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS); }
        }
        Tracker::default()
    }
    pub fn poke(&mut self) { self.due = Some(Instant::now() + Duration::from_millis(90)); }
    /// True when a rescan is due.
    pub fn tick(&mut self) -> bool {
        let n = Instant::now(); let p = *self.poll.get_or_insert(n);
        if self.due.is_some_and(|d| n >= d) || n >= p { self.due = None; self.poll = Some(n + Duration::from_millis(2500)); wake(2500); return true; }
        if let Some(d) = self.due { wake((d - n).as_millis() as u64 + 1); }
        wake((p - n).as_millis() as u64 + 1); false
    }
    pub fn is_new(&mut self, h: H) -> bool { self.primed && !self.known.contains(&h) && is_app_window(h) && pid_of(h) != std::process::id() && { self.known.insert(h); true } }
    pub fn ident(&mut self, h: H) -> (Option<String>, Option<String>) {
        let pid = pid_of(h);
        (self.exe.entry(pid).or_insert_with(|| exe_of(pid)).clone(), self.aumid.entry(h).or_insert_with(|| win_aumid(h)).clone())
    }
    pub fn scan(&mut self) -> Vec<Running> {
        let mut hs: Vec<H> = vec![]; unsafe { let _ = EnumWindows(Some(enum_cb), LPARAM(&mut hs as *mut _ as isize)); }
        let me = std::process::id(); let mut out: Vec<Running> = vec![]; let mut live = HashSet::new();
        for h in hs {
            if !is_app_window(h) || pid_of(h) == me { continue; }
            live.insert(h);
            let (exe, aumid) = self.ident(h);
            let Some(key) = aumid.clone().or(exe.clone()) else { continue };
            if let Some(a) = out.iter_mut().find(|a| a.key.eq_ignore_ascii_case(&key)) { a.wins.push(h); continue; }
            let name = self.names.entry(key.clone()).or_insert_with(|| {
                aumid.as_ref().and_then(|a| display_name(&apps_path(a))).or_else(|| exe.as_ref().and_then(|e| file_prop(e, &PK_DESC)))
                    .or_else(|| exe.as_ref().and_then(|e| std::path::Path::new(e).file_stem().map(|s| s.to_string_lossy().into()))).unwrap_or_else(|| title_of(h))
            }).clone();
            out.push(Running { key, exe, aumid, name, wins: vec![h] });
        }
        self.aumid.retain(|h, _| live.contains(h)); if self.exe.len() > 300 { self.exe.clear(); }
        self.known = live; self.primed = true; out
    }
}

// ================================================================ Windows key (own thread, so a busy UI can never delay typing)
pub static WINKEY_ON: AtomicBool = AtomicBool::new(false);
static KEY_STATE: Mutex<(bool, bool)> = Mutex::new((false, false));
pub fn start_winkey() {
    std::thread::spawn(|| unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        let Ok(k) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_hook), GetModuleHandleW(None).ok().map(Into::into), 0) else { return };
        let mut m = MSG::default(); while GetMessageW(&mut m, None, 0, 0).as_bool() {} let _ = UnhookWindowsHookEx(k);
    });
}
unsafe extern "system" fn key_hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if code >= 0 && WINKEY_ON.load(Ordering::Relaxed) {
            let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
            if k.flags.0 & LLKHF_INJECTED.0 == 0 || crate::base::TEST_CURSOR.load(Ordering::Relaxed) != 0 {
                let down = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN); let win = k.vkCode == VK_LWIN.0 as u32 || k.vkCode == VK_RWIN.0 as u32;
                let mut fire = false;
                { let mut s = KEY_STATE.lock().unwrap();
                  if win && down { if !s.0 { *s = (true, false); } } else if !win && down && s.0 { s.1 = true; } else if win && !down && s.0 { s.0 = false; fire = !s.1; } }
                if fire && !fg_elevated() {
                    // tell Windows "that was a shortcut" so its own Start stays closed, then release Win ourselves
                    keybd_event(0xE8, 0, KEYBD_EVENT_FLAGS(0), 0); keybd_event(0xE8, 0, KEYEVENTF_KEYUP, 0); keybd_event(k.vkCode as u8, 0, KEYEVENTF_KEYUP, 0);
                    post(Ev::WinKey); return LRESULT(1);
                }
            }
        }
        CallNextHookEx(None, code, w, l)
    }
}
fn fg_elevated() -> bool {
    use windows::Win32::Security::*;
    unsafe {
        let el = |p: HANDLE| -> Option<bool> { let mut t = HANDLE::default(); OpenProcessToken(p, TOKEN_QUERY, &mut t).ok()?; let (mut e, mut n) = (0u32, 0u32); let r = GetTokenInformation(t, TokenElevation, Some(&mut e as *mut _ as _), 4, &mut n); let _ = CloseHandle(t); r.ok()?; Some(e != 0) };
        if el(GetCurrentProcess()) == Some(true) { return false; }
        let pid = pid_of(fg()); if pid == 0 { return false; }
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return true };
        let r = el(p); let _ = CloseHandle(p); r.unwrap_or(true)
    }
}

// ================================================================ the "^" hidden icons flyout: press the real arrow, then move its window above ours
/// Our glass shows around the Windows flyout by this much.
pub const TRAY_IN: f32 = 7.0;
static TRAY_BUSY: AtomicBool = AtomicBool::new(false);
pub fn tray_flyout(cx: i32, bottom: i32) {
    if TRAY_BUSY.swap(true, Ordering::SeqCst) { return; }
    let cfg_hidden = cfg().hide_windows_taskbar;
    std::thread::spawn(move || unsafe {
        com_mta();
        let find = || FindWindowW(w!("TopLevelWindowForOverflowXamlIsland"), None).ok().filter(|h| IsWindowVisible(*h).as_bool());
        let was = find().is_some();
        let press = || -> Result<()> {
            let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let root = ui.ElementFromHandle(FindWindowW(w!("Shell_TrayWnd"), None)?)?;
            let a = ui.CreatePropertyCondition(UIA_ClassNamePropertyId, &"SystemTray.NormalButton".into())?;
            let b = ui.CreatePropertyCondition(UIA_AutomationIdPropertyId, &"SystemTrayIcon".into())?;
            root.FindFirst(TreeScope_Descendants, &ui.CreateAndCondition(&a, &b)?)?.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?.Invoke()
        };
        let ghost = !was && cfg_hidden; let done = || { if ghost { on_ui(|_| if cfg().hide_windows_taskbar { taskbar(false) } else { taskbar(true) }); for _ in 0..4 { std::thread::sleep(Duration::from_millis(250)); if cfg_hidden { drop_taskbar_tips(); } } } };
        let mut r = Err(Error::empty()); if ghost { taskbar_ghost(); } for n in 0..if ghost { 8 } else { 1 } { if ghost { std::thread::sleep(Duration::from_millis(30 + n * 25)); } r = press(); if r.is_ok() { break; } }
        if let Err(e) = r { log(&format!("tray: {e}")); } else if !was {
            for _ in 0..60 {
                std::thread::sleep(Duration::from_millis(12));
                let Some(h) = find() else { continue }; let Some(r) = rect_of(hi(h)) else { continue };
                let (w, hh) = (r.right - r.left, r.bottom - r.top); if w <= 0 || hh <= 0 { continue; }
                let m = mon_at(cx, bottom).full; let x = (cx - w / 2).clamp(m.left + 6, (m.right - w - 6).max(m.left + 6)); let sc = mon_at(cx, bottom).scale; let y = bottom - hh - (TRAY_IN * sc) as i32; let fr = RECT { left: x, top: y, right: x + w, bottom: y + hh }; let hh_ = hi(h); on_ui(move |a| a.tray_frame(Some((fr, hh_, cx))));
                for _ in 0..9 { if rect_of(hi(h)).is_some_and(|r| r.left != x || r.top != y) { let _ = SetWindowPos(h, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); } std::thread::sleep(Duration::from_millis(38)); }
                TRAY_BUSY.store(false, Ordering::SeqCst); while find().is_some() { std::thread::sleep(Duration::from_millis(40)); } on_ui(|a| a.tray_frame(None)); done(); return;
            }
        }
        done(); TRAY_BUSY.store(false, Ordering::SeqCst);
    });
}

// ================================================================ Windows' own notification banners
/// The switch behind "Do not disturb": notifications still arrive (and we still read them), only the Windows banners stay away.
#[interface("6bff4732-81ec-4ffb-ae67-b6c1bc29631f")]
unsafe trait IQuiet: IUnknown { fn Get(&self, s: *mut PWSTR) -> HRESULT; fn Set(&self, s: PCWSTR) -> HRESULT; }
/// The marker says that it was us, so a choice the user made in Windows is never undone. Works after a crash too.
pub fn quiet(on: bool) {
    let mark = data_dir().join("windows-banners-off"); if !on && !mark.exists() { return; }
    unsafe {
        let Ok(q) = CoCreateInstance::<_, IQuiet>(&GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf), None, CLSCTX_ALL) else { return }; let mut p = PWSTR::null(); if q.Get(&mut p).is_err() || p.is_null() { return; } let now = take(p).unwrap_or_default(); let free = now.ends_with(".Unrestricted");
        if on && free { let _ = std::fs::write(&mark, ""); let r = q.Set(w!("Microsoft.QuietHoursProfile.PriorityOnly")); if r.is_err() { log(&format!("banners: {r:?}")); let _ = std::fs::remove_file(&mark); } }
        else if !on { if now.ends_with(".PriorityOnly") { let _ = q.Set(w!("Microsoft.QuietHoursProfile.Unrestricted")); } let _ = std::fs::remove_file(&mark); }
    }
}
/// Off only while our own notifications really take over.
pub fn quiet_sync() { let c = cfg(); quiet(c.notifications && c.notify_apps && c.quiet_windows && crate::live::NOTIF_LIVE.load(Ordering::Relaxed)); }

// ================================================================ volume, network, battery
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Net { #[default] None, Wifi, Eth }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Status { pub vol: f32, pub muted: bool, pub dev: String, pub net: Net, pub bars: u8, pub ssid: String, pub bat: bool, pub pct: i32, pub chg: bool, /** microphones: None = there are none, true = muted */ pub mic: Option<bool> }
pub enum Cmd { Vol(f32), Mute, Refresh, Note(f32, bool), Bright(u8), Mic }
static CMD: OnceLock<Sender<Cmd>> = OnceLock::new();
pub fn cmd(c: Cmd) { if let Some(t) = CMD.get() { let _ = t.send(c); } }
#[implement(IAudioEndpointVolumeCallback)]
struct VolCb;
impl IAudioEndpointVolumeCallback_Impl for VolCb_Impl { fn OnNotify(&self, p: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> { let d = unsafe { &*p }; cmd(Cmd::Note(d.fMasterVolume, d.bMuted.as_bool())); Ok(()) } }
unsafe extern "system" fn ip_changed(_: *const c_void, _: *const MIB_IPINTERFACE_ROW, _: MIB_NOTIFICATION_TYPE) { cmd(Cmd::Refresh); }

pub fn battery() -> (bool, i32, bool) {
    let mut p = SYSTEM_POWER_STATUS::default(); unsafe { let _ = GetSystemPowerStatus(&mut p); }
    (p.BatteryFlag & 128 == 0 && p.BatteryFlag != 255, if p.BatteryLifePercent > 100 { 100 } else { p.BatteryLifePercent as i32 }, p.ACLineStatus == 1)
}
fn network() -> (Net, u8, String) {
    unsafe {
        let mut n = 32768u32; let mut buf = vec![0u64; n as usize / 8 + 1];
        let mut r = GetAdaptersAddresses(AF_UNSPEC.0 as u32, GAA_FLAG_INCLUDE_GATEWAYS, None, Some(buf.as_mut_ptr() as _), &mut n);
        if r == 111 { buf = vec![0u64; n as usize / 8 + 1]; r = GetAdaptersAddresses(AF_UNSPEC.0 as u32, GAA_FLAG_INCLUDE_GATEWAYS, None, Some(buf.as_mut_ptr() as _), &mut n); }
        if r != 0 { return (Net::None, 0, String::new()); }
        let (mut wifi, mut eth) = (false, false); let mut p = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !p.is_null() {
            let a = &*p; p = a.Next;
            if a.OperStatus != IfOperStatusUp || a.FirstGatewayAddress.is_null() { continue; }
            let d = a.Description.to_string().unwrap_or_default(); if d.contains("Virtual") || d.contains("Hyper-V") { continue; }
            match a.IfType { 71 => wifi = true, 6 => eth = true, _ => {} }
        }
        if eth { return (Net::Eth, 4, "Ethernet".into()); }
        if !wifi { return (Net::None, 0, String::new()); }
        let q = || -> Result<(u8, String)> { let p = windows::Networking::Connectivity::NetworkInformation::GetInternetConnectionProfile()?; Ok((p.GetSignalBars().and_then(|b| b.Value()).unwrap_or(4), p.ProfileName()?.to_string_lossy())) };
        let (b, s) = q().unwrap_or((4, "Wi-Fi".into())); (Net::Wifi, b, s)
    }
}
struct Audio { vol: IAudioEndpointVolume, cb: IAudioEndpointVolumeCallback, id: String, name: String }
impl Drop for Audio { fn drop(&mut self) { unsafe { let _ = self.vol.UnregisterControlChangeNotify(&self.cb); } } }
pub fn default_dev() -> Result<(IMMDevice, String)> { unsafe { let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?; let d = e.GetDefaultAudioEndpoint(eRender, eMultimedia)?; let id = take(d.GetId()?).unwrap_or_default(); Ok((d, id)) } }
fn audio(old: Option<Audio>) -> Option<Audio> {
    let Ok((d, id)) = default_dev() else { return None };
    if old.as_ref().is_some_and(|o| o.id == id) { return old; }
    unsafe {
        let vol: IAudioEndpointVolume = d.Activate(CLSCTX_ALL, None).ok()?; let cb: IAudioEndpointVolumeCallback = VolCb.into(); vol.RegisterControlChangeNotify(&cb).ok()?;
        let name = d.OpenPropertyStore(STGM_READ).ok().and_then(|s| prop(&s, &PK_DEVNAME)).unwrap_or_default(); Some(Audio { vol, cb, id, name })
    }
}
/// Every microphone that is switched on. Muting only the default one would leave the others listening.
fn mics(old: &mut Vec<(String, IAudioEndpointVolume)>) {
    unsafe {
        let go = || -> Result<Vec<IMMDevice>> { let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?; let c = e.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?; (0..c.GetCount()?).map(|i| c.Item(i)).collect() };
        let Ok(l) = go() else { old.clear(); return }; let mut new = vec![];
        for d in l { let Some(id) = d.GetId().ok().and_then(take) else { continue }; if let Some(i) = old.iter().position(|o| o.0 == id) { new.push(old.swap_remove(i)); } else if let Ok(v) = d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) { new.push((id, v)); } }
        *old = new;
    }
}
fn mic_state(m: &[(String, IAudioEndpointVolume)]) -> Option<bool> { if m.is_empty() { None } else { Some(m.iter().all(|x| unsafe { x.1.GetMute() }.is_ok_and(|b| b.as_bool()))) } }
pub fn start_status() {
    let (tx, rx): (Sender<Cmd>, Receiver<Cmd>) = channel(); let _ = CMD.set(tx);
    std::thread::spawn(move || unsafe {
        com_mta();
        let mut nh = HANDLE::default(); let _ = NotifyIpInterfaceChange(AF_UNSPEC, Some(ip_changed), None, false.into(), &mut nh);
        let mut s = Status { vol: -1.0, ..Default::default() }; let mut sent: Option<Status> = None; let mut a: Option<Audio> = None; let (mut na, mut nn) = (Instant::now(), Instant::now()); let mut mic: Vec<(String, IAudioEndpointVolume)> = vec![]; let mut ours: Vec<String> = vec![];
        loop {
            let t = Instant::now();
            if t >= na {
                na = t + Duration::from_secs(4); a = audio(a.take()); mics(&mut mic); s.mic = mic_state(&mic); (s.bat, s.pct, s.chg) = battery();
                match &a { Some(x) => { s.vol = x.vol.GetMasterVolumeLevelScalar().unwrap_or(-1.0); s.muted = x.vol.GetMute().map(|b| b.as_bool()).unwrap_or(false); s.dev = x.name.clone(); } None => { s.vol = -1.0; s.dev.clear(); } }
            }
            if t >= nn { nn = t + Duration::from_secs(12); (s.net, s.bars, s.ssid) = network(); }
            if sent.as_ref() != Some(&s) { sent = Some(s.clone()); let c = s.clone(); on_ui(move |a| a.on_status(c)); }
            let mut next = rx.recv_timeout(na.min(nn).saturating_duration_since(Instant::now())).ok();
            while let Some(c) = next {
                match c {
                    Cmd::Vol(v) => if let Some(x) = &a { let v = v.clamp(0.0, 1.0); let _ = x.vol.SetMasterVolumeLevelScalar(v, std::ptr::null()); if v > 0.0 && s.muted { let _ = x.vol.SetMute(false, std::ptr::null()); } },
                    Cmd::Mute => if let Some(x) = &a { let _ = x.vol.SetMute(!s.muted, std::ptr::null()); },
                    Cmd::Note(v, m) => { s.vol = v; s.muted = m; }
                    Cmd::Refresh => { nn = Instant::now() + Duration::from_millis(300); na = Instant::now(); }
                    // switched back on: only the ones we silenced ourselves
                    Cmd::Mic => { mics(&mut mic); let on = mic_state(&mic) != Some(true); if on { ours = mic.iter().filter(|m| !m.1.GetMute().is_ok_and(|b| b.as_bool())).map(|m| m.0.clone()).collect(); } for m in &mic { if on || ours.is_empty() || ours.contains(&m.0) { let _ = m.1.SetMute(on, std::ptr::null()); } } s.mic = mic_state(&mic); }
                    Cmd::Bright(v) => crate::live::set_brightness(v),
                }
                next = rx.try_recv().ok();
            }
        }
    });
}
