//! Motion: windows flying out of / into their dock icon (DWM live thumbnails) and the icon that leaps up when an app starts.
use crate::base::*;
use crate::gfx::*;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn click_through(w: &Win) { unsafe { let e = GetWindowLongPtrW(w.hwnd, GWL_EXSTYLE); SetWindowLongPtrW(w.hwnd, GWL_EXSTYLE, e | (WS_EX_TRANSPARENT.0 | WS_EX_LAYERED.0) as isize); let _ = SetLayeredWindowAttributes(w.hwnd, COLORREF(0), 255, LWA_ALPHA); } }
/// Live picture of another window inside one of ours.
pub struct Thumb(isize);
impl Thumb {
    pub fn new(on: HWND, src: H) -> Option<Thumb> { unsafe { DwmRegisterThumbnail(on, hw(src)).ok().map(Thumb) } }
    pub fn size(&self) -> (i32, i32) { unsafe { DwmQueryThumbnailSourceSize(self.0).map(|s| (s.cx, s.cy)).unwrap_or((0, 0)) } }
    pub fn set(&self, r: RECT, op: f32) { let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: 0x1 | 0x4 | 0x8 | 0x10, rcDestination: r, opacity: (op.clamp(0.0, 1.0) * 255.0) as u8, fVisible: (op > 0.01).into(), ..Default::default() }; unsafe { let _ = DwmUpdateThumbnailProperties(self.0, &p); } }
}
impl Drop for Thumb { fn drop(&mut self) { unsafe { let _ = DwmUnregisterThumbnail(self.0); } } }

// ---------------- Windows' own minimize animation is switched off while ours replaces it; a marker file survives crashes
fn marker() -> std::path::PathBuf { data_dir().join("windows-animation-off") }
pub fn system_anim(on: bool) {
    unsafe {
        let mut a = ANIMATIONINFO { cbSize: 8, iMinAnimate: 0 }; if SystemParametersInfoW(SPI_GETANIMATION, 8, Some(&mut a as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).is_err() { return; }
        let mut set = |v: i32| { a.iMinAnimate = v; let _ = SystemParametersInfoW(SPI_SETANIMATION, 8, Some(&mut a as *mut _ as _), SPIF_SENDCHANGE); };
        if !on && a_on(&set_probe()) { let _ = std::fs::write(marker(), ""); set(0); } else if on && marker().exists() { set(1); let _ = std::fs::remove_file(marker()); }
    }
}
fn set_probe() -> ANIMATIONINFO { let mut a = ANIMATIONINFO { cbSize: 8, iMinAnimate: 0 }; unsafe { let _ = SystemParametersInfoW(SPI_GETANIMATION, 8, Some(&mut a as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); } a }
fn a_on(a: &ANIMATIONINFO) -> bool { a.iMinAnimate != 0 }

/// Windows moved off-screen while their picture flies. Put back even if we crash.
static PARKED: Mutex<Vec<(H, i32, i32)>> = Mutex::new(vec![]);
fn unpark(h: H) { let p = { let mut v = PARKED.lock().unwrap_or_else(|e| e.into_inner()); v.iter().position(|x| x.0 == h).map(|i| v.remove(i)) }; if let Some((h, x, y)) = p { unsafe { let _ = SetWindowPos(hw(h), None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); } } }
pub fn unpark_all() { let v: Vec<H> = PARKED.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|x| x.0).collect(); for h in v { unpark(h); } }

#[derive(PartialEq)]
enum Ph { Wait, Fly, Linger }
#[derive(PartialEq, Clone, Copy)]
enum Kind { Reveal, Restore, Min }
struct Flight { h: H, uid: Option<u32>, kind: Kind, from: RECT, to: RECT, thumb: Option<Thumb>, ph: Ph, t0: Instant }
#[derive(Default)]
pub struct Fx { ov: Option<Win>, fl: Vec<Flight>, selfr: Vec<(H, Instant)>, ghosts: Vec<Ghost>, beat: Option<Instant>, gap: (u32, u32) }
fn normal(h: H) -> Option<RECT> { let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() }; unsafe { GetWindowPlacement(hw(h), &mut p).ok()?; } if p.flags.0 & 2 != 0 || p.showCmd == SW_SHOWMAXIMIZED.0 as u32 { None } else { Some(p.rcNormalPosition) } }
fn back_out(t: f64, s: f64) -> f64 { let t = t - 1.0; t * t * ((s + 1.0) * t + s) + 1.0 }
impl Fx {
    pub fn busy(&self, h: H) -> bool { self.fl.iter().any(|f| f.h == h && f.ph != Ph::Linger) }
    pub fn flying(&self) -> bool { !self.fl.is_empty() }
    pub fn was_ours(&mut self, h: H) -> bool { self.selfr.retain(|x| x.1.elapsed().as_millis() < 1000); self.selfr.iter().any(|x| x.0 == h) }
    fn overlay(&mut self) -> Option<HWND> {
        unsafe {
            let (x, y, w, h) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN) - 1); // 1 px short: never counts as a fullscreen app
            if self.ov.is_none() { let o = Win::new("Mistral Shell FX", -32000, -32000, 8, 8, 1.0, WinOpts::default()).ok()?; click_through(&o); self.ov = Some(o); }
            let o = self.ov.as_ref()?; let _ = SetWindowPos(o.hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW); Some(o.hwnd)
        }
    }
    fn start(&mut self, h: H, uid: Option<u32>, kind: Kind, from: RECT, to: RECT) -> bool {
        self.fl.retain(|f| f.h != h); let Some(ov) = self.overlay() else { return false }; let thumb = Thumb::new(ov, h); if thumb.is_none() && kind != Kind::Reveal { return false; }
        let f = Flight { h, uid, kind, from, to, thumb, ph: if kind == Kind::Reveal { Ph::Wait } else { Ph::Fly }, t0: Instant::now() }; if f.ph == Ph::Fly { f.pose(0.0); } self.fl.push(f); true
    }
    pub fn reveal(&mut self, h: H, uid: Option<u32>, from: RECT) {
        if self.busy(h) || unsafe { IsZoomed(hw(h)).as_bool() } || is_fullscreen(h) { return; } let Some(to) = rect_of(h) else { return }; if to.right - to.left <= 40 || to.bottom - to.top <= 40 || to.left < -20000 { return; }
        PARKED.lock().unwrap().push((h, to.left, to.top));
        if unsafe { SetWindowPos(hw(h), None, to.left - 30000, to.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) }.is_err() || !self.start(h, uid, Kind::Reveal, from, to) { unpark(h); }
    }
    pub fn minimize(&mut self, h: H, uid: Option<u32>, to: RECT) { if self.busy(h) { return; } if let Some(from) = normal(h) { self.start(h, uid, Kind::Min, from, to); } }
    /// False = no animation possible, just restore it.
    pub fn restore(&mut self, h: H, uid: Option<u32>, from: RECT) -> bool { if self.busy(h) { return true; } let Some(to) = normal(h) else { return false }; let ok = self.start(h, uid, Kind::Restore, from, to); if ok { self.selfr.push((h, Instant::now())); } ok }
    /// Returns (still moving, dock icons that a window just reached: (uid, swallowed?)).
    pub fn tick(&mut self) -> (bool, Vec<(Option<u32>, bool)>) {
        let mut hit = vec![]; let mut mv = false; FLYING.store(self.fl.iter().any(|f| f.ph != Ph::Linger), std::sync::atomic::Ordering::Relaxed);
        if self.fl.iter().any(|f| f.ph == Ph::Fly) { let n = Instant::now(); if let Some(l) = self.beat { let g = (n - l).as_millis() as u32; self.gap.0 += 1; self.gap.1 = self.gap.1.max(g); } self.beat = Some(n); } else if self.beat.take().is_some() { let g = std::mem::take(&mut self.gap); if TEST_CURSOR.load(std::sync::atomic::Ordering::Relaxed) != 0 { log(&format!("flight: {} frames, longest gap {} ms", g.0, g.1)); } }
        for f in &mut self.fl {
            let ms = f.t0.elapsed().as_secs_f64() * 1000.0;
            match f.ph {
                Ph::Wait => { mv = true; if ms > 45.0 { f.t0 = Instant::now(); f.ph = Ph::Fly; if iconic(f.h) || !alive(f.h) || f.thumb.is_none() { unpark(f.h); f.ph = Ph::Linger; } else { f.pose(0.0); } } }
                Ph::Fly => {
                    mv = true; let t = ms / match f.kind { Kind::Reveal => 300.0, Kind::Restore => 280.0, Kind::Min => 240.0 }; f.pose(t.min(1.0));
                    if t >= 1.0 { match f.kind { Kind::Reveal => unpark(f.h), Kind::Restore => { activate(f.h); self.selfr.push((f.h, Instant::now())); } Kind::Min => {} } hit.push((f.uid, f.kind == Kind::Min)); f.ph = Ph::Linger; f.t0 = Instant::now(); }
                }
                Ph::Linger => mv = true, // the real window takes over, then the picture goes: no flicker
            }
        }
        let n = self.fl.len(); self.fl.retain(|f| !(f.ph == Ph::Linger && f.t0.elapsed() > Duration::from_millis(if f.kind == Kind::Min { 10 } else { 90 })));
        if n > 0 && self.fl.is_empty() { if let Some(o) = &self.ov { unsafe { let _ = SetWindowPos(o.hwnd, None, -32000, -32000, 8, 8, SWP_NOACTIVATE | SWP_NOZORDER); } } }
        self.ghosts.retain(|g| g.t0.elapsed().as_millis() < 760); for g in &self.ghosts { g.draw(); mv = true; } (mv, hit)
    }
    pub fn launch(&mut self, ic: Option<Pic>, px: i32, py: i32, s: f32, sc: f32) {
        let Ok(w) = Win::new("Mistral Shell FX", px - (GW / 2.0 * sc) as i32, py - ((GH - 70.0) * sc) as i32, (GW * sc) as i32, (GH * sc) as i32, sc, WinOpts::default()) else { return }; click_through(&w); w.show(false); self.ghosts.push(Ghost { win: w, ic, s, t0: Instant::now() });
    }
}
impl Flight {
    fn pose(&self, t: f64) {
        let (f, g) = (self.from, self.to); let open = self.kind != Kind::Min; let c = |v: f64| v.clamp(0.0, 1.0);
        // width and height run slightly out of step: that is the jelly
        let (pw, ph, op) = if open { (back_out(c(t * 1.04), 1.5), back_out(c(t * 1.04 - 0.04), 1.9), c(t / 0.22)) } else { (c(t * 0.95).powi(3), c(t * 1.15).powi(3), 1.0 - c((t - 0.62) / 0.38)) };
        let m = |a: i32, b: i32| (a + b) as f64 / 2.0; let l = |a: f64, b: f64, k: f64| a + (b - a) * k;
        let (cx, cy) = (l(m(f.left, f.right), m(g.left, g.right), pw), l(m(f.top, f.bottom), m(g.top, g.bottom), if open { pw } else { ph })); let w = l((f.right - f.left) as f64, (g.right - g.left) as f64, pw).max(8.0); let h = l((f.bottom - f.top) as f64, (g.bottom - g.top) as f64, ph).max(8.0);
        let (ox, oy) = unsafe { (GetSystemMetrics(SM_XVIRTUALSCREEN) as f64, GetSystemMetrics(SM_YVIRTUALSCREEN) as f64) };
        if let Some(t) = &self.thumb { t.set(RECT { left: (cx - w / 2.0 - ox) as i32, top: (cy - h / 2.0 - oy) as i32, right: (cx + w / 2.0 - ox) as i32, bottom: (cy + h / 2.0 - oy) as i32 }, op as f32); }
    }
}

const GW: f32 = 360.0; const GH: f32 = 460.0;
struct Ghost { win: Win, ic: Option<Pic>, s: f32, t0: Instant }
impl Ghost {
    fn draw(&self) {
        let ms = self.t0.elapsed().as_secs_f32() * 1000.0; let (cx, cy) = (GW / 2.0, GH - 70.0); let t = th(); let eo = |v: f32| 1.0 - (1.0 - v.clamp(0.0, 1.0)).powi(3); let l = |a: f32, b: f32, k: f32| a + (b - a) * k;
        self.win.draw(|c| {
            for (i, (w, col)) in [(3.0, t.accent), (1.5, t.text)].into_iter().enumerate() { let k = ((ms - i as f32 * 90.0) / 640.0).clamp(0.0, 1.0); if k > 0.0 && k < 1.0 { c.ring(cx, cy, self.s * 0.65 * l(0.4, 2.9, eo(k)), col.a(0.85 * (1.0 - k).powi(2)), w); } }
            if let Some(p) = &self.ic { if ms < 560.0 {
                let (kx, ky) = if ms < 80.0 { (l(1.0, 1.25, ms / 80.0), l(1.0, 0.78, ms / 80.0)) } else if ms < 170.0 { let k = (ms - 80.0) / 90.0; (l(1.25, 0.9, k), l(0.78, 1.25, k)) } else { let k = eo((ms - 170.0) / 390.0); (l(0.9, 2.6, k), l(1.25, 2.6, k)) };
                let y = cy - (GH - 200.0) * eo((ms - 60.0) / 560.0); let op = if ms < 150.0 { 1.0 } else { 1.0 - ((ms - 150.0) / 410.0).powi(2) }; let (w, h) = (self.s * kx, self.s * ky);
                for i in 1..4 { c.circle(cx, y, w * 0.5 + i as f32 * 6.0, t.accent.a(0.07 * op)); } c.img(p, rc(cx - w / 2.0, y - h / 2.0, w, h), op);
            } }
        });
    }
}
