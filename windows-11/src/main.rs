#![windows_subsystem = "windows"]
#![allow(clippy::too_many_arguments, clippy::type_complexity)]
//! Mistral Shell: a glass dock, Start menu, quick panel and widgets for Windows 11. Pure Win32 + Direct2D.
mod base; mod dock; mod fx; mod fxbg; mod ai; mod calls; mod guard; mod layout; mod mixer; mod gfx; mod http; mod live; mod devs; mod grid; mod update; mod lyrics; mod pill; mod loc_table; mod market; mod extras; mod stick; mod panels; mod pet; mod settings; mod snow; mod sys; mod ui; mod widgets;
use base::*; use dock::*; use gfx::*; use panels::*; use sys::*; use ui::*;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

fn o_out(o: &Option<Status>, s: &Status) -> bool { o.as_ref().is_some_and(|o| o.dev != s.dev) }
pub struct App {
    pub pets: Vec<pet::Pet>, pub sticks: Vec<stick::Stick>,
    pub pill: Option<pill::Pill>, grid: Option<grid::Grid>, pub dock: Dock, tracker: Tracker, host: HWND, fx: fx::Fx, pub user: User, menu: Option<Menu>, prompt: Option<Prompt>, start: Option<Start>, pub quick: Option<Quick>, settings: Option<settings::Settings>, preview: Option<Preview>, toasts: Vec<Toast>,
    closed: [Option<Instant>; 2], shut: Option<(Instant, grid::Of)>, look_at: Option<Instant>, last: Instant, seen: Option<Status>, warned: i32, notifs: bool, tray: Option<(Popup, H)>, call: Option<(H, calls::Call)>, slow: Option<Instant>, trimmed: bool, quit: Option<bool>, full_at: Option<Instant>, disp_at: Option<Instant>, born: Instant, part: usize, devs0: bool,
}
const TRAY: u32 = WM_APP + 1; const ABAR: u32 = WM_APP + 2; pub const CMD: u32 = WM_APP + 3;
static CAP: AtomicIsize = AtomicIsize::new(0); static SHELL: AtomicU32 = AtomicU32::new(0); static TBC: AtomicU32 = AtomicU32::new(0); static HI: AtomicU32 = AtomicU32::new(0);

extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let i = hi(h); let (x, y) = ((l.0 & 0xffff) as i16 as f32, ((l.0 >> 16) & 0xffff) as i16 as f32); let up = |b: u8| { if b == 0 && CAP.swap(0, Ordering::Relaxed) != 0 { let _ = ReleaseCapture(); } post(Ev::Up(i, b, x, y)); };
        match m {
            WM_MOUSEMOVE => { let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }; let _ = TrackMouseEvent(&mut t); post(Ev::Move(i, x, y)); }
            WM_MOUSELEAVE => if TEST_CURSOR.load(Ordering::Relaxed) == 0 { post(Ev::Leave(i)) },
            WM_LBUTTONDOWN => { if TEST_CURSOR.load(Ordering::Relaxed) == 0 { CAP.store(i, Ordering::Relaxed); SetCapture(h); } post(Ev::Down(i, 0, x, y)); }
            WM_RBUTTONDOWN => post(Ev::Down(i, 1, x, y)), WM_MBUTTONDOWN => post(Ev::Down(i, 2, x, y)), WM_LBUTTONUP => up(0), WM_RBUTTONUP => up(1), WM_MBUTTONUP => up(2),
            WM_CAPTURECHANGED => if CAP.swap(0, Ordering::Relaxed) == i { post(Ev::Lost(i)); },
            WM_MOUSEWHEEL => post(Ev::Wheel(i, (w.0 >> 16) as i16 as f32 / 120.0)),
            WM_KEYDOWN => post(Ev::Key(i, w.0 as u16)),
            WM_CHAR => { let c = w.0 as u32; if (0xD800..0xDC00).contains(&c) { HI.store(c, Ordering::Relaxed); } else { let c = if (0xDC00..0xE000).contains(&c) { 0x10000 + ((HI.load(Ordering::Relaxed).saturating_sub(0xD800)) << 10) + (c - 0xDC00) } else { c }; if let Some(c) = char::from_u32(c) { post(Ev::Char(i, c)); } } }
            WM_ACTIVATE => { if w.0 & 0xffff == 0 { post(Ev::Blur(i)); } }
            WM_CLOSE => post(Ev::Close(i)), WM_ERASEBKGND => return LRESULT(1),
            WM_MOUSEACTIVATE if GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE.0 != 0 => return LRESULT(MA_NOACTIVATE as isize),
            WM_SETCURSOR if l.0 & 0xffff == 1 => { let c = match CURSOR.load(Ordering::Relaxed) { 1 => IDC_HAND, 2 => IDC_IBEAM, 3 => IDC_SIZEALL, _ => IDC_ARROW }; if let Ok(c) = LoadCursorW(None, c) { SetCursor(Some(c)); } return LRESULT(1); }
            WM_PAINT => { let _ = windows::Win32::Graphics::Gdi::ValidateRect(Some(h), None); }
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}
extern "system" fn hostproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            TRAY => { if matches!(l.0 as u32 & 0xffff, WM_LBUTTONUP | WM_RBUTTONUP) { post(Ev::Tray); } }
            ABAR => post(Ev::AppBar(w.0 as u32, l.0)), CMD => { let (a, b) = (w.0, l.0); on_ui(move |q| q.command(a, b)); }
            WM_HOTKEY => cmd(Cmd::Mic), WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DPICHANGED => post(Ev::Display), WM_POWERBROADCAST => { post(Ev::Power); return LRESULT(1); }
            WM_ENDSESSION => restore_windows(), WM_CLOSE => on_ui(|a| a.quit = Some(false)),
            _ => { if m == SHELL.load(Ordering::Relaxed) && m != 0 { post(Ev::Shell(w.0 as u32, l.0)); } else if m == TBC.load(Ordering::Relaxed) && m != 0 { on_ui(|a| { a.tray_icon(NIM_ADD); if cfg().hide_windows_taskbar { taskbar(false); } }); } else { return DefWindowProcW(h, m, w, l); } }
        }
        LRESULT(0)
    }
}
/// Give Windows back everything we changed. Safe to call more than once, also from a crash.
fn restore_windows() { fx::unpark_all(); if cfg().hide_windows_taskbar { taskbar(true); } fx::system_anim(true); quiet(false); }

fn main() {
    unsafe {
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mut av = std::env::args().skip(1); match av.next().as_deref() { Some("--claude-usage") => return ai::status_line(),  Some("--claude-live") => { let ok = ai::set_live(av.next().as_deref() == Some("on")); std::process::exit(!ok as i32) } Some("--guard") => return guard::run(av.next().and_then(|p| p.parse().ok()).unwrap_or(0)), _ => {} }
        let open = std::env::args().skip_while(|a| a != "--open").nth(1);
        let mx = CreateMutexW(None, true, w!("MistralShell.SingleInstance"));
        if mx.is_err() || GetLastError() == ERROR_ALREADY_EXISTS { if let (Ok(h), Some(o)) = (FindWindowW(w!("MistralShellHost"), None), open) { let mut p = o.split(':').filter_map(|x| x.parse::<usize>().ok()); let _ = PostMessageW(Some(h), CMD, WPARAM(p.next().unwrap_or(3)), LPARAM(p.next().unwrap_or(0) as isize)); } return; }
        claim_ui_thread(); init_state(Cfg::load());
        std::panic::set_hook(Box::new(|p| { log(&format!("crash: {p}")); restore_windows(); }));
        let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED);
        let _ = windows::Win32::System::Ole::OleInitialize(None);
        let hin = GetModuleHandleW(None).unwrap_or_default(); let ico = LoadIconW(Some(hin.into()), PCWSTR(1 as _)).or_else(|_| LoadIconW(None, IDI_APPLICATION)).unwrap_or_default();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), lpszClassName: CLS, hIcon: ico, hInstance: hin.into(), ..Default::default() }); RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(hostproc), lpszClassName: w!("MistralShellHost"), hIcon: ico, hInstance: hin.into(), ..Default::default() });
        if let Err(e) = gfx::init() { log(&format!("graphics: {e}")); return; }
        SHELL.store(RegisterWindowMessageW(w!("SHELLHOOK")), Ordering::Relaxed); TBC.store(RegisterWindowMessageW(w!("TaskbarCreated")), Ordering::Relaxed);
        let host = CreateWindowExW(WS_EX_TOOLWINDOW, w!("MistralShellHost"), w!("Mistral Shell"), WS_POPUP, -32000, -32000, 1, 1, None, None, Some(hin.into()), None).unwrap_or_default();
        let _ = RegisterShellHookWindow(host); let mut ab = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: host, uCallbackMessage: ABAR, ..Default::default() }; SHAppBarMessage(ABM_NEW, &mut ab);
        let Some(dock) = Dock::new(widgets::Live::default()) else { log("could not create the dock window"); return };
        let mut a = App { pets: vec![], sticks: vec![], pill: pill::Pill::new(), grid: None, dock, tracker: Tracker::start(), host, fx: Default::default(), user: User::default(), menu: None, prompt: None, start: None, quick: None, settings: None, preview: None, toasts: vec![], closed: [None; 2], shut: None, look_at: Some(Instant::now() + std::time::Duration::from_secs(40)), last: Instant::now(), seen: None, warned: 101, notifs: false, tray: None, call: None, slow: Some(Instant::now() + std::time::Duration::from_secs(2)), trimmed: false, quit: None, full_at: None, disp_at: None, born: Instant::now(), part: 9, devs0: true };
        guard::spawn(); update::tidy(); if installed() && !cfg().autostart_set { set_autostart(true); cfg().autostart_set = true; cfg().save(); }
        if let Err(e) = RegisterHotKey(Some(host), 2, MOD_CONTROL | MOD_WIN | MOD_NOREPEAT, b'X' as u32) { log(&format!("shortcut {}: {e}", guard::MIC)); }
        a.tray_icon(NIM_ADD); fx::system_anim(!cfg().window_animations); if cfg().hide_windows_taskbar { taskbar(false); }
        WINKEY_ON.store(cfg().custom_start && cfg().win_key_opens_start, Ordering::Relaxed); start_winkey(); start_status(); live::start_media(); devs::start(); a.dock.sync_pulse();
        if let Some(o) = open { let mut p = o.split(':').filter_map(|x| x.parse::<usize>().ok()); let (x, y) = (p.next().unwrap_or(3), p.next().unwrap_or(0)); later(move |a| a.command(x, y as isize)); }
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
        a.run();
        restore_windows(); SHAppBarMessage(ABM_REMOVE, &mut ab); a.tray_icon(NIM_DELETE);
        if a.quit == Some(true) { if let Ok(m) = mx { let _ = ReleaseMutex(m); let _ = CloseHandle(m); } if let Ok(e) = std::env::current_exe() { let _ = std::process::Command::new(e).spawn(); } }
        std::process::exit(0);
    }
}

impl App {
    fn run(&mut self) {
        while self.quit.is_none() {
            unsafe {
                let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { if m.message == WM_QUIT { self.quit = Some(false); } let _ = TranslateMessage(&m); DispatchMessageW(&m); }
                tally(0); while let Some(e) = next_ev() { tally(1); self.event(e); self.acts(); }
                let mv = self.frame(); let did = self.acts();
                if DEVICE_LOST.with(|d| d.get()) { log("graphics device lost"); self.quit = Some(self.born.elapsed().as_secs() > 20); break; }
                if mv { let _ = take_wake(); let _ = windows::Win32::Graphics::Dwm::DwmFlush(); } else if !did { let ms = take_wake().map_or(5000, |t| t.saturating_duration_since(Instant::now()).as_millis() as u32 + 1).min(60000); MsgWaitForMultipleObjectsEx(None, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE); }
            }
        }
    }
    fn acts(&mut self) -> bool { let mut any = false; while let Some(f) = next_act() { any = true; f(self); } any }
    fn frame(&mut self) -> bool {
        let dt = self.last.elapsed().as_secs_f64().clamp(0.002, 1.0 / 30.0); self.last = Instant::now(); let n = Instant::now(); let mut mv = false;
        if cfg().theme_mode == "daily" { let p = day_part(); if self.part != p { self.part = p; retheme(); } } if theme_step() { self.repaint(); mv = true; }
        if let Some(t) = self.slow { if n >= t { if !self.notifs { self.notifs = true; self.slow = Some(n + std::time::Duration::from_secs(8)); refresh_icons(); refresh_apps(); load_user(); if cfg().notify_apps { live::NOTIF_ON.store(cfg().notifications, Ordering::Relaxed); live::start_notifs(); } } else { self.slow = None; if !self.trimmed { self.trimmed = true; unsafe { let _ = windows::Win32::System::ProcessStatus::K32EmptyWorkingSet(GetCurrentProcess()); } } } } else { wake((t - n).as_millis() as u64 + 1); } }
        if self.tracker.tick() { let v = self.tracker.scan(); self.dock.sync_running(v); self.check_full(); }
        if let Some(t) = self.full_at { if n >= t { self.full_at = None; self.check_full(); } else { wake(60); } }
        if let Some(t) = self.disp_at { if n >= t { self.disp_at = None; retheme(); self.dock.bounds(); if let Some(p) = &mut self.pill { p.bounds(); } for p in &mut self.pets { p.bounds(); } for s in &mut self.sticks { s.bounds(); } if let Some(s) = &mut self.settings { s.displays(); } self.repaint(); } else { wake(100); } }
        let (m, hits) = self.fx.tick(); mv |= m; for (u, sw) in hits { if sw { self.dock.swallowed(u) } else { self.dock.landed(u) } }
        let showing = self.preview.as_ref().filter(|p| !p.pop.closing).map(|p| p.uid); let inside = self.preview.as_ref().is_some_and(|p| p.inside());
        if self.menu.is_none() && self.start.is_none() && self.quick.is_none() && self.grid.is_none() { match self.dock.preview_tick(showing, inside) { Some(Some(u)) => self.preview_show(u), Some(None) => self.preview_hide(), None => {} } }
        mv |= self.dock.tick(showing); { let l = &mut self.dock.live; l.ly.tick(&l.m); } let hid = self.dock.hidden(); if let Some(p) = &mut self.pill { mv |= p.tick(&mut self.dock.live, hid); } { let r = self.dock.pill_px(); mv |= pet::tick_all(&mut self.pets, r, hid); } mv |= stick::tick_all(&mut self.sticks, hid); market::tick(hid);
        let tools = self.preview.as_ref().map(|p| self.tools_for(p)); if let (Some(p), Some(t)) = (&mut self.preview, tools) { p.set_tools(t); } if let Some(p) = &mut self.preview { mv |= p.frame(dt); if p.pop.gone() { self.preview = None; } }
        if let Some(p) = &mut self.start { mv |= p.frame(dt, &self.user); if p.pop.gone() { self.start = None; } }
        if let Some(p) = &mut self.grid { mv |= p.frame(dt); if p.pop.gone() { self.grid = None; } }
        if let Some(t) = self.look_at { if n >= t { self.look_at = Some(n + std::time::Duration::from_secs(12 * 3600)); if cfg().update_auto { update::check(true); } } else { wake((t - n).as_millis() as u64 + 1); } }
        if let Some(p) = &mut self.quick { mv |= p.frame(dt, &mut self.dock.live); if p.pop.gone() { self.quick = None; } }
        if self.settings.is_some() { let (r, up) = self.toast_spot(76.0); let b = self.dock.board(r, up); let p = self.settings.as_mut().unwrap(); mv |= p.frame(dt, b); if p.pop.gone() { self.settings = None; } }
        if let Some(p) = &mut self.prompt { mv |= p.frame(dt); if p.pop.gone() { self.prompt = None; } }
        if let Some(p) = &mut self.menu { mv |= p.frame(dt); if p.pop.gone() { self.menu = None; } }
        let was = self.toasts.iter().filter(|t| !t.pop.closing).count(); for t in &mut self.toasts { mv |= t.frame(dt); } self.toasts.retain(|t| !t.pop.gone()); if self.toasts.iter().filter(|t| !t.pop.closing).count() != was { self.stack(); }
        if let Some((p, _)) = &mut self.tray { mv |= p.frame(dt, |_, _| {}); if p.gone() { self.tray = None; } }
        // the dock swells a little where something is attached to it
        let neck = self.start.as_ref().and_then(|p| p.pop.neck()).or_else(|| self.quick.as_ref().and_then(|p| p.pop.neck())).or_else(|| self.grid.as_ref().and_then(|p| p.pop.neck())).or_else(|| self.tray.as_ref().and_then(|p| p.0.neck())); let hold = neck.map(|x| (x - self.dock.win.x) as f32 / self.dock.win.scale); if hold != self.dock.hold { self.dock.hold = hold; self.dock.dirty = true; }
        mixer::want(if self.quick.as_ref().is_some_and(|q| q.mixer && !q.pop.closing) { 2 } else if self.dock.hidden() { 0 } else if self.quick.is_some() || cfg().widgets.iter().any(|w| w.enabled && w.r#type == "media") && wopt("media", "volume") { 1 } else { 0 });
        mv
    }
    fn event(&mut self, e: Ev) {
        match e {
            Ev::Run(f) => f(self), Ev::Again => self.dock.dirty = true, Ev::WinKey => self.open_start(),
            Ev::Win(k, h) => self.win_event(k, h),
            Ev::Shell(c, h) => { if c == 0x8006 { self.dock.attention(h); } }
            Ev::AppBar(c, l) => { if c == 2 && !(self.fx.flying() && l != 0) { self.dock.ab_full = l != 0; self.dock.update_hidden(); if l != 0 { self.preview_hide(); } } }
            Ev::Display => self.disp_at = Some(Instant::now() + std::time::Duration::from_millis(250)),
            Ev::Power => cmd(Cmd::Refresh), Ev::Tray => self.main_menu(),
            Ev::Move(h, ..) | Ev::Down(h, ..) | Ev::Up(h, ..) | Ev::Leave(h) | Ev::Wheel(h, _) | Ev::Key(h, _) | Ev::Char(h, _) | Ev::Blur(h) | Ev::Close(h) | Ev::Lost(h) => self.route(h, e),
        }
    }
    fn route(&mut self, h: H, e: Ev) {
        let (blur, close) = (matches!(e, Ev::Blur(_)), matches!(e, Ev::Close(_)));
        if h == hi(self.dock.win.hwnd) { self.dock.input(&e); return; }
        if let Some(p) = self.pill.as_mut().filter(|p| hi(p.win.hwnd) == h) { p.input(&e); return; }
        if let Some(p) = self.pets.iter_mut().find(|p| hi(p.win.hwnd) == h) { p.input(&e); return; }
        if let Some(p) = self.sticks.iter_mut().find(|p| hi(p.win.hwnd) == h) { p.input(&e); return; }
        if let Some(n) = self.dock.islands.iter().position(|i| hi(i.win.hwnd) == h) { self.dock.island_input(n, &e); return; }
        if let Some(p) = self.menu.as_mut().filter(|p| p.pop.h() == h) { if blur || close { p.pop.close(); } else { p.pop.input(&e); } }
        // a menu opened from the Start menu must not close it
        else if let Some(p) = self.start.as_mut().filter(|p| p.pop.h() == h) { if close || blur && self.menu.is_none() { p.pop.close(); self.closed[0] = Some(Instant::now()); } else if !blur { p.pop.input(&e); } }
        else if let Some(p) = self.grid.as_mut().filter(|p| p.pop.h() == h) { if close || blur && self.menu.is_none() && self.prompt.is_none() { p.pop.close(); self.shut = Some((Instant::now(), p.of)); } else if !blur { p.pop.input(&e); } }
        else if let Some(p) = self.quick.as_mut().filter(|p| p.pop.h() == h) { if close || blur { p.pop.close(); self.closed[1] = Some(Instant::now()); } else { p.pop.input(&e); } }
        else if let Some(p) = self.settings.as_mut().filter(|p| p.pop.h() == h) { if close { p.pop.close(); } else if !blur { p.input(&e); } }
        else if let Some(p) = self.prompt.as_mut().filter(|p| p.pop.h() == h) { if close || blur { p.finish(blur); } else { p.pop.input(&e); } }
        else if let Some(p) = self.preview.as_mut().filter(|p| p.pop.h() == h) { p.pop.input(&e); }
        else if let Some(p) = self.toasts.iter_mut().find(|p| p.pop.h() == h) { p.pop.input(&e); }
    }
    fn win_event(&mut self, k: u32, h: H) {
        if k == EVENT_OBJECT_SHOW { if class_of(h) == "SysDragImage" && !grid::DRAGGING.load(Ordering::Relaxed) { if let Some(p) = &mut self.pill { p.lure(); } return; } }
        let anim = cfg().window_animations && !self.dock.hidden();
        match k {
            EVENT_SYSTEM_FOREGROUND => { self.dock.set_active(h); self.full_at = Some(Instant::now() + std::time::Duration::from_millis(120)); self.check_full(); }
            EVENT_SYSTEM_MINIMIZESTART => if anim && is_app_window(h) { let u = self.owner(h); self.fly_min(h, u); },
            EVENT_SYSTEM_MINIMIZEEND => if anim && !self.fx.was_ours(h) && is_app_window(h) { let u = self.owner(h); let r = self.dock.icon_rect(u); self.fx.reveal(h, u, r); },
            _ => if self.tracker.is_new(h) { if anim { let u = self.owner(h); let r = self.dock.icon_rect(u); self.fx.reveal(h, u, r); } } else if !is_app_window(h) { return; },
        }
        self.tracker.poke();
    }
    fn owner(&mut self, h: H) -> Option<u32> { let i = self.tracker.ident(h); self.dock.owner(h, i) }
    fn check_full(&mut self) { let f = fg(); let on = f != 0 && pid_of(f) != std::process::id() && is_fullscreen(f) && !unsafe { IsZoomed(hw(f)).as_bool() && GetWindowLongPtrW(hw(f), GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 } && rect_of(f).is_some_and(|r| mon_at((r.left + r.right) / 2, (r.top + r.bottom) / 2).dev == target_mon().dev); if on != self.dock.fg_full { self.dock.fg_full = on; self.dock.update_hidden(); if on { self.preview_hide(); } } }

    // ---------------- called from everywhere
    pub fn flash(&mut self, f: pill::Flash) { if let Some(p) = &mut self.pill { p.show(f); } }
    pub fn on_devs(&mut self, v: Vec<devs::Dev>) {
        let first = self.devs0; self.devs0 = false; let o = std::mem::replace(&mut self.dock.live.devs, v.clone()); let isl = cfg().island && cfg().isl_sys;
        for d in &v {
            let was = o.iter().find(|x| x.id == d.id); let low = d.pct <= 20 && was.is_none_or(|w| w.pct > 20);
            if low && cfg().notify_system || isl && !first && was.is_none() { let b = format!("{}: {}%", t("w.devsBat"), d.pct); if isl { let mut f = pill::Flash::new("dev", d.glyph, &d.name, &b); f.col = Some(if d.pct <= 20 { RED } else { GREEN }); f.secs = 4.0; self.flash(f); } else { self.toast(None, &d.name, &d.name, &b, d.glyph, None); } }
        }
        let n = v.len(); if DEVN.with(|d| d.replace(n)) != n { self.dock.reload(); } self.repaint();
    }
    pub fn pill_menu(&mut self) { let v = vec![Mi::Head(t("s.island").into()), Mi::Sep, mi(t("l.center"), "\u{E8E3}", |a| { cfg().isl_x = 0.5; cfg().save(); if let Some(p) = &mut a.pill { p.bounds(); } }), mi(t("s.off"), "\u{E711}", |a| { cfg().island = false; a.apply(); }), Mi::Sep, mi(t("menu.settings"), "\u{E713}", |a| a.open_settings(Some(6)))]; self.popup(v); }
    pub fn pill_test(&mut self, n: isize) {
        let mut f = match n { 1 => { let mut f = pill::Flash::new("vol", "\u{E995}", "64%", ""); f.bar = Some(0.64); f } 2 => { let mut f = pill::Flash::new("mic", "\u{F781}", t("mic.off"), ""); f.col = Some(RED); f } 3 => { let mut f = pill::Flash::new("dev", "\u{E7F6}", "Arctis Nova 3X", "86%"); f.col = Some(GREEN); f } 4 => { if let Some(p) = &mut self.pill { p.hold(6); } return; } _ => pill::Flash::new("test", "\u{E735}", "Mistral Shell", t("n.test")) }; f.secs = 4.0; self.flash(f);
    }
    pub fn restart(&mut self) { self.quit = Some(true); }
    pub fn repaint(&mut self) {
        if let Some(p) = &mut self.pill { p.dirty = true; } self.dock.dirty = true; for i in &mut self.dock.islands { i.dirty = true; } for t in &mut self.toasts { t.pop.dirty = true; }
        for p in [self.start.as_mut().map(|p| &mut p.pop), self.quick.as_mut().map(|p| &mut p.pop), self.grid.as_mut().map(|p| &mut p.pop), self.settings.as_mut().map(|p| &mut p.pop), self.preview.as_mut().map(|p| &mut p.pop), self.menu.as_mut().map(|p| &mut p.pop)].into_iter().flatten() { p.dirty = true; }
    }
    pub fn on_status(&mut self, s: Status) {
        let old = self.seen.replace(s.clone()); let ok = cfg().notify_system; let drag = self.quick.as_ref().is_some_and(|q| q.pop.ui.held); let v = self.dock.live.st.vol; self.dock.live.st = s.clone(); if o_out(&old, &s) { mixer::send(mixer::Mx::Poke); } if drag { self.dock.live.st.vol = v; } self.dock.status(); if let Some(q) = &mut self.quick { q.pop.dirty = true; }
        let Some(o) = old else { return }; let m = "Mistral Shell";
        // louder, quieter, muted: the island says it, unless the panel with the slider is open
        if cfg().island && cfg().isl_sys && self.quick.is_none() && !self.dock.ui.held {
            if o.vol >= 0.0 && s.vol >= 0.0 && o.dev == s.dev && ((o.vol - s.vol).abs() > 0.004 || o.muted != s.muted) { let mut f = pill::Flash::new("vol", widgets::vol_glyph(&s), &format!("{}%", if s.muted { 0.0 } else { (s.vol * 100.0).round() }), ""); f.bar = Some(if s.muted { 0.0 } else { s.vol }); f.secs = 1.6; if s.muted { f.col = Some(RED); } self.flash(f); }
            if let (Some(a), Some(b)) = (o.mic, s.mic) { if a != b { let mut f = pill::Flash::new("mic", if b { "\u{F781}" } else { "\u{E720}" }, t(if b { "mic.off" } else { "mic.on" }), ""); f.col = Some(if b { RED } else { GREEN }); self.flash(f); } }
            if s.bat && o.chg != s.chg { let mut f = pill::Flash::new("chg", if s.chg { "\u{E83E}" } else { "\u{E83F}" }, t(if s.chg { "n.charging" } else { "n.unplugged" }), &format!("{}%", s.pct)); f.col = Some(GREEN); self.flash(f); }
        }
        let isl = cfg().island && cfg().isl_sys;
        if s.bat { if o.chg != s.chg && ok && !isl { self.toast(None, m, t(if s.chg { "n.charging" } else { "n.unplugged" }), &format!("{}%", s.pct), if s.chg { "\u{E83E}" } else { "\u{E83F}" }, None); } if s.chg { self.warned = 101; } else if let Some(l) = [5, 10, 20].into_iter().find(|l| s.pct <= *l) { if self.warned > l { self.warned = l; if ok { self.toast(None, m, t("n.batteryLow"), &t1("n.batteryLowSub", s.pct), "\u{E850}", None); } } } }
        if ok && s.net == Net::None && o.net != Net::None { self.toast(None, m, t("n.disconnected"), "", "\u{F384}", None); } else if ok && s.net != Net::None && (o.net == Net::None || s.net == Net::Wifi && s.ssid != o.ssid) { self.toast(None, m, t("n.connected"), &s.ssid, if s.net == Net::Wifi { "\u{E701}" } else { "\u{E839}" }, None); }
    }
    pub fn on_media(&mut self, mut m: live::Media, art: Option<Option<Raw>>) { let o = &mut self.dock.live.m; m.ver = o.ver + (m.title != o.title) as u32; m.art = match art { Some(a) => a.map(Img::new), None => o.art.take() }; m.at = Some(Instant::now()); set_cover(m.pal.filter(|_| m.on)); *o = m; self.repaint(); }
    pub fn toast(&mut self, logo: Option<Pic>, app: &str, title: &str, body: &str, glyph: &'static str, act: Act) {
        if !cfg().notifications { return; }
        if cfg().island && cfg().isl_notif && !self.dock.hidden() && self.pill.is_some() { let mut f = pill::Flash::new("note", glyph, title, body); f.logo = logo; f.act = act; f.secs = 5.0; if title.trim().is_empty() || title == app { f.title = app.into(); } self.flash(f); return; }
        if let Some(t) = self.toasts.iter_mut().find(|t| t.app == app && t.title == title && !t.pop.closing) { t.update(logo, body); self.stack(); return; }
        if let Some(t) = Toast::new(logo, app, title, body, glyph, act, self.dock.scale()) { self.toasts.insert(0, t); for t in self.toasts.iter_mut().filter(|t| !t.pop.closing).skip(4) { t.pop.close(); } self.stack(); self.dock.popped(); }
    }
    /// Where a notification of this height goes (DIP from the monitor's corner) and whether more of them stack upwards.
    fn toast_spot(&self, h: f32) -> (Rc4, bool) {
        let s = self.dock.scale(); let p = self.dock.pill_px(); let m = target_mon(); let r = if cfg().hide_windows_taskbar { m.full } else { m.work }; let d = |v: i32, o: i32| (v - o) as f32 / s; let (fx, fy) = (cfg().toast_x.clamp(0.0, 1.0) as f32, cfg().toast_y.clamp(0.0, 1.0) as f32); let g = 12.0;
        let (l, t, rr, b) = (d(r.left, m.full.left) + g, d(r.top, m.full.top) + g, d(r.right, m.full.left) - g, d(r.bottom, m.full.top) - g); let x = l + (rr - l - TOAST_W) * fx; let mut y = t + (b - t - h) * fy; let up = fy >= 0.5;
        let (pl, pr, pt) = (d(p.left, m.full.left) - g, d(p.right, m.full.left) + g, d(p.top, m.full.top) - g); if x < pr && x + TOAST_W > pl && y + h > pt { y = pt - h; } (rc(x, y, TOAST_W, h), up)
    }
    fn stack(&mut self) {
        let s = self.dock.scale(); let m = target_mon().full; let mut at: Option<f32> = None; let hs: Vec<f32> = self.toasts.iter().map(|t| t.pop.ch).collect();
        for n in 0..self.toasts.len() { if self.toasts[n].pop.closing { continue; } let (r, up) = self.toast_spot(hs[n]); let y = match at { None => r.y, Some(a) if up => a - hs[n], Some(a) => a }; at = Some(if up { y - 10.0 } else { y + hs[n] + 10.0 }); self.toasts[n].target(m.left + ((r.x + r.w) * s) as i32, m.top + (y * s) as i32); }
    }
    pub fn on_mix(&mut self, m: mixer::Mix) { let busy = self.dock.ui.held || self.quick.as_ref().is_some_and(|q| q.pop.ui.held) || self.dock.islands.iter().any(|i| i.ui.held); if !busy { self.dock.live.mix = m; self.repaint(); } }
    pub fn on_ai(&mut self, v: [ai::Info; 2]) {
        let o = std::mem::replace(&mut self.dock.live.ai, v.clone()); let isl = cfg().island && cfg().isl_ai && !self.dock.hidden(); if isl || wopt("ai", "notify") { for n in 0..2 { if o[n].st == ai::St::Busy && matches!(v[n].st, ai::St::Idle | ai::St::Wait) { let s = ["Claude", "Codex"][n]; if isl { let mut f = pill::Flash::new("ai", if v[n].st == ai::St::Wait { "\u{E8BD}" } else { "\u{E73E}" }, s, t(if v[n].st == ai::St::Wait { "ai.wait" } else { "ai.done" })); f.col = Some(if v[n].st == ai::St::Wait { rgba(255, 184, 92, 1.0) } else { GREEN }); f.secs = 4.0; self.flash(f); if !wopt("ai", "notify") { continue; } } self.toast(None, s, s, t(if v[n].st == ai::St::Wait { "ai.wait" } else { "ai.done" }), "\u{E99A}", None); } } } self.repaint();
    }
    /// Glass around the hidden-icons flyout, which itself belongs to Windows. None = it was closed.
    pub fn tray_frame(&mut self, at: Option<(RECT, H, i32)>) {
        let Some((r, h, cx)) = at else { if let Some((p, _)) = &mut self.tray { p.close(); } return }; if !cfg().liquid { return; } let s = self.dock.scale(); let g = (TRAY_IN * s) as i32; let (w, hh) = ((r.right - r.left) as f32 / s + 2.0 * TRAY_IN, (r.bottom - r.top) as f32 / s + 2.0 * TRAY_IN);
        let Some(mut p) = Popup::new("Mistral Shell Tray", w, hh, r.left - g, r.top - g, s, 0.5, 1.0, WinOpts::default()) else { return }; p.rad = rad(18.0).min(18.0); p.attach((cx - r.left + g) as f32 / s, 12.0, true); p.k = Spring::new(0.35, 420.0, 32.0); p.k.to = 1.0; p.win.show(false);
        unsafe { let _ = SetWindowPos(p.win.hwnd, Some(hw(h)), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } self.tray = Some((p, h));
    }

    // ---------------- layout preview and profiles
    pub fn board(&mut self, s: layout::Sel, x: f32, y: f32, drop: bool) {
        let m = target_mon(); let sc = self.dock.scale(); let (sw, sh) = ((m.full.right - m.full.left) as f32 / sc, (m.work.bottom - m.full.top) as f32 / sc); let snap = |v: f32| { let v = v.clamp(0.0, 1.0); [0.0, 0.5, 1.0].into_iter().find(|k| (v - k).abs() < 0.05).unwrap_or(v) as f64 };
        match s {
            layout::Sel::Toast => { cfg().toast_x = snap((x - 12.0) / (sw - 24.0 - TOAST_W)); cfg().toast_y = snap((y - 12.0) / (sh - 24.0 - 76.0)); if drop { cfg().save(); self.toasts.retain(|t| t.title != "Mistral Shell"); self.toast(None, "Mistral Shell", "Mistral Shell", t("n.test"), "\u{EA8F}", None); } self.stack(); }
            layout::Sel::Dock => { let w = self.dock.pw; cfg().dock_x = snap((x - 12.0) / (sw - 24.0 - w).max(1.0)); self.dock.bounds(); if drop { cfg().save(); self.stack(); } }
            layout::Sel::Isl => { pill::Pill::set_spot(x + 95.0 * pill::size()); if drop { cfg().save(); } if let Some(p) = &mut self.pill { p.bounds(); if drop && cfg().island { self.pill_test(0); } } }
            layout::Sel::W(n) => self.dock.board_put(WIDGETS[n].ty, x, y, drop), _ => {}
        }
        if let Some(s) = &mut self.settings { s.pop.dirty = true; }
    }
    pub fn board_toast(&self) -> Rc4 { let m = target_mon(); let s = self.dock.scale(); let (sw, sh) = ((m.full.right - m.full.left) as f32 / s, (m.work.bottom - m.full.top) as f32 / s); rc(12.0 + (sw - 24.0 - TOAST_W) * cfg().toast_x as f32, 12.0 + (sh - 24.0 - 76.0) * cfg().toast_y as f32, TOAST_W, 76.0) }
    pub fn profile_save(&mut self) { let d = cfg().snapshot(); let n = cfg().profile.clone(); if let Some(p) = cfg().profiles.iter_mut().find(|p| Some(&p.name) == n.as_ref()) { p.data = d; cfg().save(); self.repaint(); } else { self.profile_new(); } }
    pub fn profile_new(&mut self) { let d = t1("p.default", cfg().profiles.len() + 1); self.ask(t("p.name"), &d, false, Box::new(|a, s| { let s = s.trim().to_string(); if s.is_empty() { return; } let data = cfg().snapshot(); cfg().profiles.retain(|p| p.name != s); cfg().profiles.push(Profile { name: s.clone(), data }); cfg().profile = Some(s); cfg().save(); a.repaint(); })); }
    pub fn profile_load(&mut self, n: &str) { let Some(c) = cfg().profiles.iter().find(|p| p.name == n).and_then(|p| cfg().with_profile(p)) else { return }; *cfg() = c; self.apply(); self.rebuild_dock(); }
    /// Switching away from unsaved changes asks first.
    pub fn profile_pick(&mut self, n: String) {
        if cfg().profile.as_ref() == Some(&n) && !cfg().profile_dirty() { return; } if !cfg().profile_dirty() && cfg().profile.is_some() { self.profile_load(&n); return; }
        let same = cfg().profile.as_ref() == Some(&n); let none = cfg().profile.is_none(); let (a, b) = (n.clone(), n.clone()); let mut v = vec![Mi::Head(n), Mi::Sep]; if !same { v.push(mi(t(if none { "p.keepNew" } else { "p.saveSwitch" }), "\u{E74E}", move |q| if none { q.profile_new() } else { q.profile_save(); q.profile_load(&a) })); } v.push(mi(t(if same { "p.revert" } else { "p.dropSwitch" }), "\u{E72C}", move |q| q.profile_load(&b))); self.popup(v);
    }
    pub fn profile_menu(&mut self, n: String) {
        let (a, b) = (n.clone(), n.clone()); let mut d = mi(t("p.delete"), "\u{E74D}", move |q| { cfg().profiles.retain(|p| p.name != b); if cfg().profile.as_ref() == Some(&b) { cfg().profile = None; } cfg().save(); q.repaint(); }); if let Mi::Item { danger, .. } = &mut d { *danger = true; }
        self.popup(vec![Mi::Head(n), Mi::Sep, mi(t("p.rename"), "\u{E70F}", move |q| { let o = a.clone(); q.ask(t("p.name"), &a, false, Box::new(move |q, s| { let s = s.trim().to_string(); if s.is_empty() || cfg().profiles.iter().any(|p| p.name == s) { return; } if let Some(p) = cfg().profiles.iter_mut().find(|p| p.name == o) { p.name = s.clone(); } if cfg().profile.as_ref() == Some(&o) { cfg().profile = Some(s); } cfg().save(); q.repaint(); })) }), Mi::Sep, d]);
    }
    pub fn ask(&mut self, title: &str, v: &str, multi: bool, f: Box<dyn FnOnce(&mut App, String)>) { self.prompt = Prompt::new(title, v, multi, f); }
    fn recently(&self, n: usize) -> bool { self.closed[n].is_some_and(|c| c.elapsed().as_millis() < 300) }
    pub fn open_start(&mut self) { self.preview_hide(); if let Some(s) = &mut self.start { if !s.pop.closing { s.pop.close(); return; } } if self.recently(0) { return; } let (x, y) = self.dock.anchor(K::Start); let s = self.dock.scale(); self.start = Start::new(x, y - (12.0 * s) as i32, s); self.dock.nudge_start(); }
    pub fn open_quick(&mut self, k: K) { self.preview_hide(); if let Some(s) = &mut self.quick { if !s.pop.closing { s.pop.close(); return; } } if self.recently(1) { return; } let (x, y) = self.dock.anchor(k); let s = self.dock.scale(); self.quick = Quick::new(x, y - (12.0 * s) as i32, s); }
    pub fn open_settings(&mut self, sec: Option<usize>) { if let Some(s) = self.settings.as_mut().filter(|s| !s.pop.closing) { if let Some(n) = sec { s.sec = n.min(8); s.pop.dirty = true; } activate(s.pop.h()); return; } self.settings = settings::Settings::new(sec.unwrap_or(0).min(7)); }
    pub fn preview_show(&mut self, u: u32) { let Some(i) = self.dock.idx(u) else { return }; let it = &self.dock.items[i]; let (x, y) = self.dock.px(it.cx, it.top - 12.0); let quick = self.preview.is_some(); let w: Vec<H> = it.wins.iter().copied().filter(|h| alive(*h)).take(8).collect(); if w.is_empty() { self.preview_hide(); return; } let ic = it.icon.clone(); self.preview = Preview::new(u, &w, &ic, x, y, self.dock.scale(), quick); live::media(live::Mc::Refresh); if let Some(h) = w.iter().find(|h| exe_of(pid_of(**h)).is_some_and(|e| calls::is_discord(&e))) { calls::ask(*h, calls::Act::Look); } }
    /// Which buttons belong under this preview. Several windows of one player share one row.
    fn tools_for(&self, p: &Preview) -> Tools {
        let Some(e) = p.wins.first().and_then(|h| exe_of(pid_of(*h))) else { return Tools::No }; if calls::is_discord(&e) { return self.call.filter(|c| p.wins.contains(&c.0)).map_or(Tools::No, |c| Tools::Call(c.0, c.1)); }
        let s = e.rsplit('\\').next().unwrap_or("").trim_end_matches(".exe").to_lowercase(); if s.len() < 3 { return Tools::No; } self.dock.live.m.apps.iter().find(|a| a.0.to_lowercase().contains(&s)).map_or(Tools::No, |a| Tools::Media(a.0.clone(), a.1))
    }
    pub fn on_call(&mut self, h: H, c: Option<calls::Call>) { self.call = c.map(|c| (h, c)); }
    /// The shortcut: Windows' own taskbar on or off.
    pub fn toggle_bar(&mut self) { cfg().hide_windows_taskbar = !cfg().hide_windows_taskbar; self.apply(); self.repaint(); }
    pub fn preview_hide(&mut self) { if let Some(p) = &mut self.preview { p.pop.close(); } }
    pub fn preview_drop(&mut self, h: H) { let Some(p) = &self.preview else { return }; let (u, w) = (p.uid, p.wins.iter().copied().filter(|x| *x != h).collect::<Vec<_>>()); if let Some(i) = self.dock.idx(u) { self.dock.items[i].wins = w; self.preview_show(u); } self.tracker.poke(); }
    pub fn fly_min(&mut self, h: H, u: Option<u32>) { if cfg().window_animations { let r = self.dock.icon_rect(u); self.fx.minimize(h, u, r); } }
    pub fn fly_restore(&mut self, h: H, u: Option<u32>) { let r = self.dock.icon_rect(u); if !(cfg().window_animations && iconic(h) && self.fx.restore(h, u, r)) { activate(h); } }
    pub fn launch_fx(&mut self, ic: Option<Pic>, x: i32, y: i32, s: f32, sc: f32) { self.fx.launch(ic, x, y, s, sc); }
    pub fn start_app(&mut self, a: &AppEntry, admin: bool, from: Option<(i32, i32, f32)>) { if let (true, Some((x, y, s))) = (cfg().launch_animation, from) { self.fx.launch(icon(&apps_path(&a.id), 96), x, y, 46.0, s); } launch_app(a, admin); }

    // ---------------- menus
    fn popup(&mut self, v: Vec<Mi>) { let (x, y) = cursor(); self.menu = Menu::new(v, x, y); }
    pub fn dock_menu(&mut self, u: Option<u32>) {
        let Some(i) = u.and_then(|u| self.dock.idx(u)) else { self.main_menu(); return }; let it = &self.dock.items[i]; let u = it.uid; let w = it.wins.clone(); let run = !w.is_empty();
        let mut v = vec![Mi::Head(it.name.clone()), Mi::Sep, mi(t(if run { "menu.newWindow" } else { "menu.open" }), if run { "\u{E78B}" } else { "\u{E8A7}" }, move |a| a.dock.item_launch(u)), mi(t(if it.pin.is_some() { "menu.unpin" } else { "menu.pin" }), if it.pin.is_some() { "\u{E77A}" } else { "\u{E718}" }, move |a| { a.dock.toggle_pin(u); a.tracker.poke(); })];
        if run { v.push(Mi::Sep); let l = if w.len() > 1 { t1("menu.closeAll", w.len()) } else { t("menu.closeWindow").into() }; let mut m = mi(l, "\u{E8BB}", move |_| for h in w { close_win(h) }); if let Mi::Item { danger, .. } = &mut m { *danger = true; } v.push(m); }
        self.popup(v);
    }
    pub fn main_menu(&mut self) {
        let mut v = vec![Mi::Head("Mistral Shell".into()), Mi::Sep, mi(t("menu.settings"), "\u{E713}", |a| a.open_settings(None)), Mi::Sep]; let ms = monitors();
        if ms.len() > 1 { let cur = target_mon().dev; for m in ms { let l = format!("{}{}{}", t1("menu.monitorN", m.num), if m.primary { format!(" ({})", t("s.primary")) } else { String::new() }, m.name.as_ref().map(|n| format!("  ·  {n}")).unwrap_or_default()); let (d, p) = (m.dev.clone(), m.primary); v.push(mi_check(l, m.dev == cur, move |a| { cfg().monitor = if p { None } else { Some(d) }; cfg().save(); a.rebuild_dock(); })); } v.push(Mi::Sep); }
        v.push(mi_check(t("menu.hideTaskbar"), cfg().hide_windows_taskbar, |a| { cfg().hide_windows_taskbar = !cfg().hide_windows_taskbar; a.apply(); })); v.push(mi_check(t("menu.autostart"), autostart(), |_| set_autostart(!autostart())));
        v.push(mi(t("menu.openConfig"), "\u{E8A5}", |_| open(&cfg_path().to_string_lossy(), None))); v.push(Mi::Sep); v.push(mi(t("menu.restart"), "\u{E72C}", |a| a.quit = Some(true))); v.push(mi(t("menu.quit"), "\u{E711}", |a| a.quit = Some(false))); self.popup(v);
    }
    pub fn island_menu(&mut self, ty: String) { let a = ty.clone(); let mut v = vec![Mi::Head(t(winfo(&ty).title).into()), Mi::Sep]; let m = market::menu(&ty); if !m.is_empty() { v.extend(m); v.push(Mi::Sep); } if wcfg(&ty).is_some_and(|w| !w.docked) { v.push(mi(t("menu.pin"), "\u{E718}", move |q| { if let Some(w) = cfg().widgets.iter_mut().find(|w| w.r#type == a) { w.docked = true; w.dock_slot = 99; } q.apply(); })); } v.extend([mi(t("s.off"), "\u{E711}", move |q| { if let Some(w) = cfg().widgets.iter_mut().find(|w| w.r#type == ty) { w.enabled = false; } q.apply(); }), Mi::Sep, mi(t("menu.settings"), "\u{E713}", |q| q.open_settings(Some(2)))]); self.popup(v); }
    pub fn app_menu(&mut self, e: AppEntry) {
        let same = |p: &Pin, e: &AppEntry| p.aumid.as_deref().is_some_and(|a| a.eq_ignore_ascii_case(&e.id)); let on = cfg().start_pins.iter().flatten().any(|p| same(p, &e)); let (a, b, c, d) = (e.clone(), e.clone(), e.clone(), e.clone()); let shut = |q: &mut App| if let Some(s) = &mut q.start { s.pop.close(); };
        let mut v = vec![Mi::Head(e.name.clone()), Mi::Sep, mi(t("menu.open"), "\u{E8A7}", move |q| { q.start_app(&a, false, None); shut(q); })]; if e.file.is_some() { v.push(mi(t("st.admin"), "\u{E7EF}", move |q| { q.start_app(&b, true, None); shut(q); })); }
        v.push(Mi::Sep); v.push(mi(t(if on { "st.unpinStart" } else { "st.pinStart" }), if on { "\u{E77A}" } else { "\u{E718}" }, move |q| { let p = cfg().start_pins.get_or_insert_default(); if on { p.retain(|p| !same(p, &c)); } else { p.push(Pin { name: Some(c.name.clone()), aumid: Some(c.id.clone()), path: None, items: None }); } cfg().save(); q.repaint(); }));
        v.push(mi(t("menu.pin"), "\u{E840}", move |q| { q.dock.pin(Pin { name: Some(d.name.clone()), aumid: Some(d.id.clone()), path: d.file.clone(), items: None }); q.tracker.poke(); })); self.popup(v);
    }
    pub fn power_menu(&mut self) {
        use windows::Win32::System::{Power::SetSuspendState, Shutdown::LockWorkStation}; let sd = |x: &'static str| move |_: &mut App| open("shutdown.exe", Some(x));
        self.popup(vec![mi(t("st.lock"), "\u{E72E}", |_| unsafe { let _ = LockWorkStation(); }), mi(t("st.signout"), "\u{F3B1}", sd("/l")), Mi::Sep, mi(t("st.sleep"), "\u{E708}", |_| { std::thread::spawn(|| unsafe { SetSuspendState(0, 0, 0) }); }), mi(t("st.restart"), "\u{E777}", sd("/r /t 0")), mi(t("st.shutdown"), "\u{E7E8}", sd("/s /t 0"))]);
    }

    // ---------------- settings
    pub fn apply(&mut self) {
        cfg().save(); retheme(); lang_init(); fx::system_anim(!cfg().window_animations); WINKEY_ON.store(cfg().custom_start && cfg().win_key_opens_start, Ordering::Relaxed); taskbar(!cfg().hide_windows_taskbar);
        live::NOTIF_ON.store(cfg().notifications && cfg().notify_apps, Ordering::Relaxed); quiet_sync(); if cfg().notifications && cfg().notify_apps && self.notifs && !live::NOTIF_LIVE.load(Ordering::Relaxed) { live::start_notifs(); } self.dock.reload(); if let Some(p) = &mut self.pill { p.bounds(); } self.repaint(); self.disp_at = Some(Instant::now() + std::time::Duration::from_millis(300));
    }
    pub fn rebuild_dock(&mut self) { retheme(); let l = std::mem::take(&mut self.dock.live); self.preview = None; let sn = std::mem::take(&mut self.dock.snow); if let Some(d) = Dock::new(l) { self.dock = d; } self.dock.snow = sn; self.dock.sync_pulse(); self.tracker.poke(); }
    pub fn reset_all(&mut self) { let c = cfg(); let n = Cfg { pins: c.pins.clone(), start_pins: c.start_pins.clone(), ..Default::default() }; *c = n; c.ensure(); if installed() { set_autostart(true); } self.apply(); self.rebuild_dock(); }
    fn command(&mut self, a: usize, b: isize) { match a { 1 => self.open_start(), 2 => self.open_quick(K::Vol), 3 => self.open_settings(Some(b as usize)), 4 => self.toast(None, "Mistral Shell", "Mistral Shell", t("n.test"), "\u{E735}", None), 5 => self.main_menu(), 6 => { let v: Vec<u32> = self.dock.items.iter().filter(|i| !i.wins.is_empty()).map(|i| i.uid).collect(); if let Some(u) = v.get(b as usize) { self.preview_show(*u); self.dock.hold_preview(9); } } 7 => { let u = self.dock.items.iter().filter(|i| i.kind == K::App).map(|i| i.uid).nth(b as usize); self.dock_menu(u); } 8 => { let v: Vec<u32> = DIAG.iter().map(|d| d.swap(0, Ordering::Relaxed)).collect(); log(&format!("loops {} events {} dock frames {} (dock moving {}, ui moving {}) kicks {}", v[0], v[1], v[2], v[3], v[4], v[5])); } 11 => { self.open_quick(K::Vol); if let Some(q) = &mut self.quick { q.mixer = true; } } 15 => self.toggle_bar(), 17 => { HOUR.with(|h| h.set(b as i32)); retheme(); self.repaint(); } 18 => cmd(Cmd::Mic), 19 => self.pill_test(b), 22 => if b == 1 { update::install() } else { update::check(false); } 20 => { let v: Vec<u32> = self.dock.items.iter().filter(|i| i.kind == K::Folder).map(|i| i.uid).collect(); match v.get(b as usize) { Some(u) => self.open_grid(grid::Of::Folder(*u)), None => self.open_grid(grid::Of::Shelf) } } 21 => { let l = std::fs::read_to_string(std::env::temp_dir().join("mistral-drop.txt")).unwrap_or_default(); grid::fake_drop(l.lines().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()); } 16 => { let p = self.dock.pill_px(); tray_flyout(p.right - 300, p.top - 12); } 13 => { if let Some(w) = WIDGETS.get((b & 15) as usize).and_then(|w| wcfg(w.ty)) { w.enabled = b >> 4 != 3; w.docked = b >> 4 == 2; if w.docked { w.dock_slot = 99; } } cfg().save(); self.apply(); }
            14 => { if let Some(i) = self.dock.live.mix.player(&self.dock.live.m.app.clone()) { let a = &self.dock.live.mix.apps[i]; log(&format!("player {} was {}", a.name, a.vol)); if b >= 0 { mixer::send(mixer::Mx::Vol(a.key.clone(), b as f32 / 100.0)); } } else { log("player not found"); } }
            12 => { if let Some(p) = PRESETS.get(b as usize) { cfg().theme = Some(p.name.into()); cfg().accent = None; self.apply(); } } 10 => TEST_CURSOR.store(b, Ordering::Relaxed), 24 => { let (k, n) = (b as usize / 10, b as usize % 10); if n == 9 { let c = cfg(); let v = [&mut c.pet_rabbit, &mut c.pet_panda, &mut c.pet_capy]; for (i, x) in v.into_iter().enumerate() { *x = k == 3 || i == k; } } else { for (i, p) in self.pets.iter_mut().enumerate() { if k == 3 || i == k { p.force(n); } } } } 23 => { if b == 0 { self.dock.snow.fill(); } else { cfg().snow = b == 1; } self.dock.dirty = true; } 9 => self.quit = Some(false), _ => {} } }
    fn tray_icon(&self, m: NOTIFY_ICON_MESSAGE) {
        unsafe { let hin = GetModuleHandleW(None).unwrap_or_default(); let mut d = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.host, uID: 1, uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP, uCallbackMessage: TRAY, hIcon: LoadIconW(Some(hin.into()), PCWSTR(1 as _)).or_else(|_| LoadIconW(None, IDI_APPLICATION)).unwrap_or_default(), ..Default::default() }; for (i, c) in "Mistral Shell".encode_utf16().enumerate() { d.szTip[i] = c; } let _ = Shell_NotifyIconW(m, &d); }
    }
}
