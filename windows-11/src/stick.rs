//! Stickers: animated GIFs, pictures and emoji that sit on the screen. Drag to move, mouse wheel to resize, right click for the menu.
use crate::{base::*, gfx::*, ui::*};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, IsWindow, SetWindowLongPtrW, SetWindowPos, GWLP_HWNDPARENT, HWND_BOTTOM, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct Sticker { pub id: u64, pub src: String, pub x: i32, pub y: i32, pub size: f32 }
const EMOJI: [&str; 8] = ["🔥", "😎", "👾", "🐸", "💎", "🚀", "❤️", "💀"]; const MAX: usize = 12;
struct Frame { x: usize, y: usize, w: usize, h: usize, ms: u32, disp: u8 }
/// Size of the canvas and where every frame goes. Pixels are decoded by Windows.
fn gif(b: &[u8]) -> Option<(usize, usize, Vec<Frame>)> {
    if !b.starts_with(b"GIF8") { return None; } let g = |i: usize| b.get(i).map(|x| *x as usize); let w16 = |i: usize| Some(g(i)? | g(i + 1)? << 8); let (w, h) = (w16(6)?, w16(8)?); let table = |p: usize| if p & 0x80 != 0 { 3 << ((p & 7) + 1) } else { 0 };
    let mut i = 13 + table(g(10)?); let (mut v, mut ms, mut disp) = (vec![], 100, 0u8); let skip = |mut i: usize| { loop { let n = g(i)?; i += n + 1; if n == 0 { return Some(i); } } };
    while let Some(k) = g(i) { match k {
        0x21 => { if g(i + 1)? == 0xF9 && g(i + 2)? == 4 { disp = (g(i + 3)? >> 2 & 7) as u8; let d = w16(i + 4)? as u32 * 10; ms = if d < 20 { 100 } else { d }; } let Some(n) = skip(i + 2) else { break }; i = n; }
        0x2C => { v.push(Frame { x: w16(i + 1)?, y: w16(i + 3)?, w: w16(i + 5)?, h: w16(i + 7)?, ms, disp }); let Some(n) = skip(i + 11 + table(g(i + 9)?)) else { break }; i = n; (ms, disp) = (100, 0); }
        _ => break,
    } }
    if v.is_empty() || w == 0 || h == 0 || w * h > 16_000_000 { None } else { Some((w, h, v)) }
}
/// Average of the pixels under each new one.
fn shrink(p: &[u8], w: usize, h: usize, nw: usize, nh: usize) -> Vec<u8> {
    let mut o = Vec::with_capacity(nw * nh * 4);
    for y in 0..nh { let (a, b) = (y * h / nh, ((y + 1) * h / nh).max(y * h / nh + 1)); for x in 0..nw { let (l, r) = (x * w / nw, ((x + 1) * w / nw).max(x * w / nw + 1)); let mut s = [0u32; 4]; for j in a..b { for i in l..r { let k = (j * w + i) * 4; for (s, v) in s.iter_mut().zip(&p[k..k + 4]) { *s += *v as u32; } } } let n = ((b - a) * (r - l)) as u32; for s in s { o.push((s / n) as u8); } } } o
}
/// Pictures with a cut-out shape get a white edge, like stickers on a phone.
fn edge(r: Raw) -> Raw {
    let (w, h) = (r.w as usize, r.h as usize); let q = (w.max(h) as f32 * 0.022).max(1.5); let p = q.ceil() as usize + 1; let (nw, nh) = (w + 2 * p, h + 2 * p); let mut o = vec![0u8; nw * nh * 4]; let i = q.ceil() as i32;
    let mut dots = vec![]; for y in -i..=i { for x in -i..=i { let k = (q + 0.5 - ((x * x + y * y) as f32).sqrt()).clamp(0.0, 1.0); if k > 0.0 { dots.push((x, y, k)); } } }
    let a = |x: i32, y: i32| if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 { 0 } else { r.px[(y as usize * w + x as usize) * 4 + 3] };
    for y in 0..h as i32 { for x in 0..w as i32 { let v = a(x, y); if v < 40 || (a(x - 1, y) > 250 && a(x + 1, y) > 250 && a(x, y - 1) > 250 && a(x, y + 1) > 250) { continue; } for (dx, dy, k) in &dots { let j = ((y + dy + p as i32) as usize * nw + (x + dx + p as i32) as usize) * 4; let e = (v as f32 * k) as u8; if e > o[j] { o[j..j + 4].fill(e); } } } }
    for y in 0..h { for x in 0..w { let s = (y * w + x) * 4; let d = ((y + p) * nw + x + p) * 4; let n = 255 - r.px[s + 3] as u32; for c in 0..4 { o[d + c] = (r.px[s + c] as u32 + o[d + c] as u32 * n / 255).min(255) as u8; } } } Raw { w: nw as u32, h: nh as u32, px: o }
}
/// A photo without see-through corners is shown with round corners, like an app icon.
fn solid(r: &Raw) -> bool { let (w, h) = (r.w as usize, r.h as usize); [0, w - 1, (h - 1) * w, h * w - 1].iter().all(|i| r.px[i * 4 + 3] > 250) }
/// Every frame ready to show, small enough that a long GIF stays around 24 MB.
fn frames(b: &[u8]) -> Option<Vec<(Raw, u32)>> {
    let Some((w, h, f)) = gif(b).filter(|g| g.2.len() > 1) else { return crate::sys::decode(b, 480).map(|r| vec![(r, 0)]) };
    let n = f.len().min(400); let k = (480.0 / w.max(h) as f32).min((6_000_000.0 / n as f32 / (w * h) as f32).sqrt()).min(1.0); let (nw, nh) = (((w as f32 * k) as usize).max(1), ((h as f32 * k) as usize).max(1)); let mut cv = vec![0u8; w * h * 4]; let mut out = vec![];
    crate::sys::each_frame(b, n, |i, fw, fh, px| {
        let Some(q) = f.get(i) else { return }; let keep = (q.disp == 3).then(|| cv.clone()); let (mw, mh) = (fw.min(w.saturating_sub(q.x)), fh.min(h.saturating_sub(q.y)));
        for y in 0..mh { for x in 0..mw { let s = (y * fw + x) * 4; if px[s + 3] > 0 { let d = ((y + q.y) * w + x + q.x) * 4; cv[d..d + 4].copy_from_slice(&px[s..s + 4]); } } }
        out.push((Raw { w: nw as u32, h: nh as u32, px: if k < 1.0 { shrink(&cv, w, h, nw, nh) } else { cv.clone() } }, q.ms));
        if let Some(p) = keep { cv = p; } else if q.disp == 2 { for y in q.y..(q.y + q.h).min(h) { let a = (y * w + q.x.min(w)) * 4; let e = (y * w + (q.x + q.w).min(w)) * 4; cv[a..e].fill(0); } }
    })?; if out.is_empty() { None } else { Some(out) }
}

pub struct Stick { pub win: Win, id: u64, src: String, pics: Vec<(Pic, u32)>, at: usize, next: Option<Instant>, size: f32, x: f32, y: f32, k: Spring, rot: Spring, last: Instant, hop: Instant, down: Option<((i32, i32), (f32, f32), bool)>, top: bool, dirty: bool, scale: f32, round: bool, line: bool }
fn outline() -> bool { wopt("stickers", "outline") }
fn top() -> bool { wopt("stickers", "top") }
pub fn tick_all(v: &mut Vec<Stick>, hidden: bool) -> bool {
    let on = cfg().widgets.iter().any(|w| w.enabled && w.r#type == "stickers"); let l = &cfg().stickers; if v.is_empty() && (!on || l.is_empty()) { return false; } v.retain(|s| on && /* Explorer restarted and took it along */ unsafe { IsWindow(Some(s.win.hwnd)).as_bool() } && l.iter().any(|c| c.id == s.id));
    if on && !hidden { for c in l { if !v.iter().any(|s| s.id == c.id) { if let Some(s) = Stick::new(c) { v.push(s); } } } } let mut mv = false; for s in v { mv |= s.tick(hidden); } mv
}
impl Stick {
    fn new(c: &Sticker) -> Option<Stick> {
        let m = mon_at(c.x, c.y); let size = if c.size.is_finite() { c.size.clamp(40.0, 520.0) } else { 130.0 }; let (x, y) = (c.x.clamp(m.full.left + 20, (m.full.right - 20).max(m.full.left + 20)), c.y.clamp(m.full.top + 20, (m.full.bottom - 20).max(m.full.top + 20)));
        let win = Win::new("Mistral Shell Sticker", x, y, 64, 64, m.scale, WinOpts { topmost: top(), ..Default::default() }).map_err(|e| log(&format!("sticker: {e}"))).ok()?; let mut k = Spring::new(0.3, 260.0, 14.0); k.to = 1.0;
        let mut s = Stick { win, id: c.id, src: c.src.clone(), pics: vec![], at: 0, next: None, size, x: x as f32, y: y as f32, k, rot: Spring::new(0.0, 120.0, 5.0), last: Instant::now(), hop: Instant::now() + Duration::from_secs(3), down: None, top: top(), dirty: true, scale: m.scale, round: false, line: outline() }; s.put(); s.win.show(false); if !s.top { s.layer(); } if s.emoji().is_none() { s.load(); } Some(s)
    }
    fn emoji(&self) -> Option<&str> { self.src.strip_prefix("emoji:") }
    fn load(&self) { let (i, p, ed) = (self.id, self.src.clone(), self.line); std::thread::spawn(move || { crate::sys::com_mta(); let f = std::fs::read(&p).ok().and_then(|b| frames(&b)); let rd = f.as_ref().is_some_and(|f| solid(&f[0].0)); let f = f.map(|f| if f.len() == 1 && !rd && ed { f.into_iter().map(|(r, d)| (edge(r), d)).collect() } else { f }); if f.is_none() { log("sticker: cannot read the picture"); } on_ui(move |a| if let Some(s) = a.sticks.iter_mut().find(|s| s.id == i) { match f { Some(f) => { s.pics = f.into_iter().map(|(r, d)| (Img::new(r), d)).collect(); s.k.v = 0.3; s.next = None; s.at = 0; s.round = rd; s.put(); s.dirty = true; } None => { remove(i); a.toast(None, t("w.stickers"), t("w.stickers"), t("k.bad"), "\u{E783}", None); } } }); }); }
    /// On the desktop it belongs to the desktop window: under every app, but still there after Win+D.
    fn layer(&self) { unsafe { let own = if self.top { 0 } else { FindWindowW(windows::core::w!("Progman"), None).map_or(0, |h| h.0 as isize) }; SetWindowLongPtrW(self.win.hwnd, GWLP_HWNDPARENT, own as _); let _ = SetWindowPos(self.win.hwnd, Some(if self.top { HWND_TOPMOST } else { HWND_BOTTOM }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } }
    /// Picture size in DIP; the longer side is `size`.
    fn dim(&self) -> (f32, f32) { self.pics.first().map_or((self.size, self.size), |p| { let (w, h) = (p.0.w as f32, p.0.h as f32); let k = self.size / w.max(h); (w * k, h * k) }) }
    fn put(&mut self) { let s = self.scale; let (w, h) = self.dim(); let (w, h) = (((w * 1.35 + 12.0) * s) as i32, ((h * 1.35 + 12.0) * s) as i32); self.win.scale = s; self.win.place(self.x as i32 - w / 2, self.y as i32 - h / 2, w, h); }
    fn save(&self) { if let Some(c) = cfg().stickers.iter_mut().find(|c| c.id == self.id) { (c.x, c.y, c.size) = (self.x as i32, self.y as i32, self.size); } cfg().save(); }
    /// Back onto a screen that exists.
    pub fn bounds(&mut self) { let m = mon_at(self.x as i32, self.y as i32); self.scale = m.scale; self.x = self.x.clamp(m.full.left as f32 + 20.0, m.full.right as f32 - 20.0); self.y = self.y.clamp(m.full.top as f32 + 20.0, m.full.bottom as f32 - 20.0); self.put(); self.dirty = true; }
    pub fn input(&mut self, e: &Ev) {
        CURSOR.store(3, std::sync::atomic::Ordering::Relaxed);
        match e {
            Ev::Down(_, 0, ..) => { self.down = Some((cursor(), (self.x, self.y), false)); self.k.to = 0.93; }
            Ev::Move(..) => if let Some((c, p, mv)) = &mut self.down { let n = cursor(); let d = (n.0 - c.0, n.1 - c.1); if *mv || d.0.abs().max(d.1.abs()) > 4 { *mv = true; let nx = p.0 + d.0 as f32; self.rot.vel += ((nx - self.x) as f64 * 1.6).clamp(-60.0, 60.0); (self.x, self.y) = (nx, p.1 + d.1 as f32); self.put(); } },
            Ev::Up(_, 0, ..) | Ev::Lost(_) => if let Some((_, _, mv)) = self.down.take() { self.k.to = 1.0; if mv { self.bounds(); self.save(); } else { self.k.vel += 7.0; self.rot.vel += 120.0; } },
            Ev::Wheel(_, d) => { self.size = (self.size * if *d > 0.0 { 1.08 } else { 0.926 }).clamp(40.0, 520.0); self.bounds(); self.save(); }
            Ev::Up(_, 1, ..) => { let i = self.id; later(move |a| a.popup(vec![Mi::Head(t("w.stickers").into()), Mi::Sep, mi_check(t("o.onTop"), top(), |a| { let v = !top(); if let Some(w) = wcfg("stickers") { w.opts.insert("top".into(), v.into()); } a.apply(); }), mi(t("k.add"), "\u{E710}", |_| later(menu)), Mi::Sep, mi(t("k.remove"), "\u{E74D}", move |_| remove(i))])); }
            _ => {}
        }
        self.dirty = true;
    }
    fn tick(&mut self, hidden: bool) -> bool {
        let n = Instant::now(); if hidden { if self.win.shown.get() { self.win.hide(); self.down = None; } self.last = n; return false; } if !self.win.shown.get() { self.win.show(false); self.dirty = true; } if self.top != top() { self.top = top(); self.layer(); } if self.line != outline() { self.line = outline(); if self.emoji().is_none() { self.load(); } }
        // the button went up somewhere we were not told about
        if self.down.is_some() { if TEST_CURSOR.load(std::sync::atomic::Ordering::Relaxed) == 0 && unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(1) } >= 0 { self.input(&Ev::Lost(hi(self.win.hwnd))); } else { wake(200); } }
        let em = self.emoji().is_some(); if em && n >= self.hop { self.hop = n + Duration::from_millis(5200 + self.id % 2600); self.k.vel += 3.2; self.rot.vel += if self.id % 2 == 0 { 95.0 } else { -95.0 }; self.dirty = true; } if em { wake((self.hop - n).as_millis() as u64 + 2); }
        if self.pics.len() > 1 { let e = *self.next.get_or_insert(n); if n >= e { if FLYING.load(std::sync::atomic::Ordering::Relaxed) { wake(120); } else { self.at = (self.at + 1) % self.pics.len(); let d = Duration::from_millis(self.pics[self.at].1.max(20) as u64); self.next = Some(if n - e > d { n + d } else { e + d }); self.dirty = true; } } if let Some(e) = self.next { wake(e.saturating_duration_since(n).as_millis() as u64 + 1); } }
        if !self.dirty { self.last = n; return false; } let dt = n.duration_since(self.last).as_secs_f64().clamp(0.002, 1.0 / 30.0); self.last = n; let mv = self.k.step(dt) | self.rot.step(dt); self.dirty = mv;
        let (w, h) = self.dim(); let (cx, cy) = (self.win.dw() / 2.0, self.win.dh() / 2.0); let k = self.k.f().clamp(0.0, 1.3); let a = self.rot.f().clamp(-24.0, 24.0).to_radians(); let (s, co) = a.sin_cos(); let r = rc(cx - w / 2.0, cy - h / 2.0, w, h); self.win.hit_area(r);
        self.win.draw(|c| { c.push(mmul(mscale(k, k, cx, cy), windows::Foundation::Numerics::Matrix3x2 { m11: co, m12: s, m21: -s, m22: co, m31: cx - cx * co + cy * s, m32: cy - cx * s - cy * co })); if let Some(e) = self.src.strip_prefix("emoji:") { c.text(e, rc(cx - w, cy - h, 2.0 * w, 2.0 * h), Ts { fam: 3, sz: w * 0.74, wt: 400, al: Al::C, wrap: false }, WHITE); } else if let Some(p) = self.pics.get(self.at) { if self.round { c.img_round(&p.0, r, w.min(h) * 0.22, 1.0); } else { c.img(&p.0, r, 1.0); } } c.pop(); }); mv
    }
}
fn dir() -> std::path::PathBuf { data_dir().join("stickers") }
fn remove(i: u64) { if let Some(n) = cfg().stickers.iter().position(|c| c.id == i) { let c = cfg().stickers.remove(n); let p = std::path::PathBuf::from(&c.src); /* only our own copy, never the user's file */ if p.parent() == Some(dir().as_path()) { let _ = std::fs::remove_file(p); } cfg().save(); } }
fn new_id() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_millis() as u64) }
fn add(a: &mut crate::App, id: u64, src: String) { let m = target_mon(); let n = cfg().stickers.len() as i32; let s = m.scale; cfg().stickers.push(Sticker { id, src, x: m.work.right - ((130 + n % 5 * 150) as f32 * s) as i32, y: m.work.top + ((170 + n / 5 * 150) as f32 * s) as i32, size: 120.0 }); if let Some(w) = wcfg("stickers") { w.enabled = true; } a.apply(); if !top() { a.toast(None, t("w.stickers"), t("w.stickers"), t("k.added"), "\u{E76E}", None); } }
pub fn menu(a: &mut crate::App) {
    if cfg().stickers.len() >= MAX { a.toast(None, t("w.stickers"), t("w.stickers"), &t1("k.full", MAX), "\u{E783}", None); return; }
    let mut v = vec![Mi::Head(t("k.add").into()), Mi::Sep, mi(t("k.file"), "\u{EB9F}", |_| pick()), Mi::Sep]; for e in EMOJI { v.push(mi(e, "", move |a| add(a, new_id(), format!("emoji:{e}")))); } a.popup(v);
}
/// The file is copied, so it can be moved or deleted later.
fn pick() {
    std::thread::spawn(|| { crate::sys::com_sta(); let Some(p) = crate::sys::pick_picture() else { return }; let e = p.extension().map_or("gif".into(), |e| e.to_string_lossy().to_lowercase()); let id = new_id(); let to = dir().join(format!("{id}.{e}")); let small = std::fs::metadata(&p).is_ok_and(|m| m.len() < 40_000_000);
        let ok = small && std::fs::create_dir_all(dir()).is_ok() && std::fs::copy(&p, &to).is_ok(); on_ui(move |a| if ok { add(a, id, to.to_string_lossy().into()) } else { a.toast(None, t("w.stickers"), t("w.stickers"), t("k.bad"), "\u{E783}", None) }); });
}
pub fn draw(c: &Cv, u: &mut Ui, r: Rc4) {
    let t_ = th(); let h = u.hit(id("stk", 0), r); c.rr(r, ri(10.0), t_.ov(0.05 * h.hov)); let cy = r.cy(); let n = cfg().stickers.len(); squish(c, r, h.k(), || c.emoji("😎", r.x + 23.0, cy, 21.0, t_.text)); c.text(t("w.stickers"), rc(r.x + 44.0, cy - 17.0, r.w - 46.0, 18.0), ts(12.5).semi(), t_.text); c.text(&if n == 0 { t("k.add").to_string() } else { t1("k.count", n) }, rc(r.x + 44.0, cy + 1.0, r.w - 46.0, 15.0), ts(11.0), t_.sub); if h.click { later(menu); }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn gif_frames() {
        let mut b = b"GIF89a".to_vec(); b.extend([4, 0, 3, 0, 0x80, 0, 0, 0, 0, 0, 255, 255, 255]); for (d, disp) in [(5u8, 2u8), (0, 1)] { b.extend([0x21, 0xF9, 4, disp << 2, d, 0, 0, 0, 0x2C, 1, 0, 0, 0, 2, 0, 3, 0, 0, 2, 2, 0x44, 1, 0]); } b.push(0x3B);
        let (w, h, f) = gif(&b).unwrap(); assert_eq!((w, h, f.len()), (4, 3, 2)); assert_eq!((f[0].x, f[0].w, f[0].h, f[0].ms, f[0].disp), (1, 2, 3, 50, 2)); assert_eq!((f[1].ms, f[1].disp), (100, 1)); for n in 0..b.len() { let _ = gif(&b[..n]); } assert!(gif(b"nope").is_none());
    }
    #[test] fn white_edge() { let mut px = vec![0u8; 20 * 20 * 4]; let i = (10 * 20 + 10) * 4; px[i..i + 4].copy_from_slice(&[0, 0, 200, 255]); let r = Raw { w: 20, h: 20, px }; assert!(!solid(&r)); let e = edge(r); let at = |x: u32, y: u32| { let i = ((y * e.w + x) * 4) as usize; e.px[i..i + 4].to_vec() }; let p = (e.w - 20) / 2; assert_eq!(at(10 + p, 10 + p), [0, 0, 200, 255]); assert_eq!(at(11 + p, 10 + p), [255; 4]); assert_eq!(at(0, 0), [0; 4]); }
    #[test] fn averages() { assert_eq!(shrink(&[0, 0, 0, 0, 100, 100, 100, 200], 2, 1, 1, 1), vec![50, 50, 50, 100]); assert_eq!(shrink(&[7; 16], 2, 2, 2, 2), vec![7; 16]); }
}
