//! Tiny immediate-mode UI: hover/press springs, switches, sliders, text fields, popups, menus, prompts.
use crate::base::*;
use crate::gfx::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

pub static CURSOR: AtomicU8 = AtomicU8::new(0); // 0 arrow, 1 hand, 2 text, 3 move
pub const fn id(s: &str, n: usize) -> u64 {
    let b = s.as_bytes(); let mut h = 0xcbf29ce484222325u64; let mut i = 0;
    while i < b.len() { h = (h ^ b[i] as u64).wrapping_mul(0x100000001b3); i += 1; }
    (h ^ n as u64).wrapping_mul(0x100000001b3)
}
#[derive(Default)]
pub struct Ui {
    pub mx: f32, pub my: f32, pub inside: bool, pub held: bool, pub down: bool, pub up: bool, pub rup: bool, pub mup: bool, pub wheel: f32,
    pub keys: Vec<u16>, pub chars: Vec<char>, pub active: u64, sp: HashMap<u64, Spring>, hots: Vec<Rc4>, last: Vec<Rc4>, clip: Option<Rc4>, pub dt: f64, pub moving: bool, cur: u8, pub grab: (f32, f32), pub flags: HashMap<u64, bool>,
}
#[derive(Clone, Copy, Default)]
pub struct Rs { pub hov: f32, pub press: f32, pub click: bool, pub rclick: bool, pub mclick: bool, pub held: bool, pub over: bool }
impl Rs { pub fn k(&self) -> f32 { 1.0 - 0.07 * self.press } }
impl Ui {
    pub fn input(&mut self, e: &Ev, s: f32, ox: f32, oy: f32) -> bool {
        let c = |x: f32, y: f32| (x / s - ox, y / s - oy);
        match *e {
            Ev::Move(_, x, y) => { let p = c(x, y); let ch = p != (self.mx, self.my) || !self.inside; (self.mx, self.my) = p; self.inside = true; ch }
            Ev::Leave(_) => { let w = self.inside; if !self.held { self.inside = false; } w }
            Ev::Lost(_) => { self.held = false; self.active = 0; true }
            Ev::Down(_, b, x, y) => { (self.mx, self.my) = c(x, y); self.inside = true; if b == 0 { self.down = true; self.held = true; self.grab = (self.mx, self.my); } true }
            Ev::Up(_, b, x, y) => { (self.mx, self.my) = c(x, y); match b { 0 => { self.up = self.held; self.held = false; } 1 => self.rup = true, _ => self.mup = true } true }
            Ev::Wheel(_, d) => { self.wheel += d; true }
            Ev::Key(_, k) => { self.keys.push(k); true }
            Ev::Char(_, ch) => { self.chars.push(ch); true }
            _ => false,
        }
    }
    pub fn begin(&mut self, dt: f64) { self.dt = dt; self.moving = false; self.cur = 0; self.clip = None; self.last = std::mem::take(&mut self.hots); }
    pub fn end(&mut self) {
        if self.up { self.active = 0; }
        (self.down, self.up, self.rup, self.mup, self.wheel) = (false, false, false, false, 0.0);
        self.keys.clear(); self.chars.clear();
        if self.inside { CURSOR.store(self.cur, Ordering::Relaxed); }
        if self.sp.len() > 600 { self.sp.retain(|_, s| s.v != 0.0 || s.vel != 0.0); }
    }
    /// Was there something clickable here in the last frame?
    pub fn over_hot(&self, x: f32, y: f32) -> bool { self.last.iter().chain(&self.hots).any(|r| r.has(x, y)) }
    pub fn set_clip(&mut self, r: Option<Rc4>) { self.clip = r; }
    pub fn anim(&mut self, id: u64, to: f32, k: f64, d: f64) -> f32 {
        let s = self.sp.entry(id).or_insert_with(|| Spring::new(to as f64, k, d));
        s.to = to as f64; if s.step(self.dt) { self.moving = true; } s.f()
    }
    pub fn start_anim(&mut self, id: u64, from: f32, to: f32, k: f64, d: f64) { let mut s = Spring::new(from as f64, k, d); s.to = to as f64; self.sp.insert(id, s); self.moving = true; }
    pub fn kick(&mut self, id: u64, v: f64) { if let Some(s) = self.sp.get_mut(&id) { s.vel += v; self.moving = true; } }
    pub fn is_over(&self, r: Rc4) -> bool { self.inside && r.has(self.mx, self.my) && self.clip.is_none_or(|c| c.has(self.mx, self.my)) }
    pub fn cursor(&mut self, c: u8) { self.cur = c; }
    /// The one hit-test primitive. Call inner things before the things around them.
    pub fn hit(&mut self, i: u64, r: Rc4) -> Rs {
        self.hots.push(r);
        let over = self.is_over(r) && (self.active == 0 || self.active == i);
        if self.down && over && self.active == 0 { self.active = i; }
        let held = self.active == i && (self.held || self.up);
        let click = self.up && self.active == i && over;
        if over && self.cur == 0 { self.cur = 1; }
        let hov = self.anim(i, if over { 1.0 } else { 0.0 }, 520.0, 40.0).clamp(0.0, 1.0);
        let press = self.anim(i ^ 0x5555, if held && self.held && over { 1.0 } else { 0.0 }, 700.0, 17.0);
        if click { self.kick(i ^ 0x5555, 9.0); }
        Rs { hov, press, click, rclick: self.rup && over, mclick: self.mup && over, held, over }
    }
}
/// Draw something squished around the centre of `r`.
pub fn squish(c: &Cv, r: Rc4, k: f32, f: impl FnOnce()) { if (k - 1.0).abs() > 0.001 { c.push(mscale(k, k, r.cx(), r.cy())); f(); c.pop(); } else { f() } }

pub fn icon_btn(c: &Cv, u: &mut Ui, i: u64, cx: f32, cy: f32, sz: f32, glyph: &str, gs: f32, col: Col) -> bool {
    let r = rc(cx - sz / 2.0, cy - sz / 2.0, sz, sz); let h = u.hit(i, r);
    squish(c, r, 1.0 - 0.16 * h.press, || { c.rr(r, ri(sz / 2.0), th().ov(0.13 * h.hov)); c.glyph(glyph, cx, cy, gs, col); });
    h.click
}
pub fn switch(c: &Cv, u: &mut Ui, i: u64, x: f32, cy: f32, on: bool, hot: Rs) {
    let t = th(); let k = u.anim(i ^ 0x77, if on { 1.0 } else { 0.0 }, 480.0, 24.0); let kc = k.clamp(0.0, 1.0);
    let r = rc(x, cy - 11.0, 40.0, 22.0);
    c.rr(r, 11.0, t.ov(0.12 + 0.05 * hot.hov).mix(t.accent, kc)); c.stroke(r, 11.0, t.ov(0.16 * (1.0 - kc)), 1.0);
    let w = 14.0 + 1.5 * hot.hov + 6.0 * hot.press.max(0.0);
    let cx = x + 11.0 + 18.0 * k;
    c.rr(rc(cx - w / 2.0 - (hot.press.max(0.0) * 3.0) * (kc - 0.5), cy - 7.0 - 0.75 * hot.hov, w, 14.0 + 1.5 * hot.hov), 8.0, t.text.a(0.75).mix(t.on_accent, kc));
}
/// Thin slider; returns the new value while dragging.
pub fn slider(c: &Cv, u: &mut Ui, i: u64, r: Rc4, v: f32) -> Option<f32> {
    let t = th(); let h = u.hit(i, r.grow(6.0)); let mut v = v.clamp(0.0, 1.0); let mut out = None;
    if h.held { let n = ((u.mx - r.x) / r.w).clamp(0.0, 1.0); if n != v { v = n; out = Some(n); } }
    let y = r.cy(); let x = r.x + r.w * v;
    c.rr(rc(r.x, y - 2.0, r.w, 4.0), 2.0, t.ov(0.14)); c.rr(rc(r.x, y - 2.0, r.w * v, 4.0), 2.0, t.accent);
    let q = 8.0 + 1.5 * h.hov - 2.0 * h.press.max(0.0);
    c.circle(x, y + 1.0, q + 1.0, rgba(0, 0, 0, 0.18)); c.circle(x, y, q, if t.light { WHITE } else { rgba(246, 244, 250, 1.0) }); c.circle(x, y, q * 0.52, t.accent);
    out
}
/// Fat bar slider with the icon inside (quick panel).
pub fn bar(c: &Cv, u: &mut Ui, i: u64, r: Rc4, v: f32, glyph: &str) -> Option<f32> {
    let t = th(); let h = u.hit(i, r); let mut v = v.clamp(0.0, 1.0); let mut out = None;
    if h.held { let n = ((u.mx - r.x) / r.w).clamp(0.0, 1.0); if n != v { v = n; out = Some(n); } }
    let vis = u.anim(i ^ 0x99, v, 900.0, 60.0).clamp(0.0, 1.0); let q = ri(14.0);
    let k = 1.0 + 0.015 * h.press.max(0.0);
    squish(c, r, k, || {
        c.rr(r, q, t.ov(0.08 + 0.03 * h.hov));
        c.clip(rc(r.x, r.y, r.w * vis, r.h)); c.rr_grad(r, q, &[(0.0, t.accent.a(0.80)), (1.0, t.accent)], true); c.unclip();
        c.glyph(glyph, r.x + 22.0, r.cy(), 16.0, if vis > 0.09 { t.on_accent } else { t.text });
        c.text(&format!("{}%", (v * 100.0).round()), rc(r.x, r.y, r.w - 14.0, r.h), ts(12.0).semi().r(), if vis > 0.93 { t.on_accent } else { t.sub });
    });
    out
}
pub fn chip(c: &Cv, u: &mut Ui, i: u64, r: Rc4, label: &str, sel: bool) -> bool {
    let t = th(); let h = u.hit(i, r); let k = u.anim(i ^ 0x33, if sel { 1.0 } else { 0.0 }, 420.0, 34.0).clamp(0.0, 1.0);
    squish(c, r, h.k(), || { c.rr(r, ri(15.0), t.ov(0.07 + 0.06 * h.hov).mix(t.accent, k)); c.text(label, r, ts(13.0).semi().c(), t.text.mix(t.on_accent, k)); });
    h.click
}

// ================================================================ text field
fn key_down(k: VIRTUAL_KEY) -> bool { unsafe { GetKeyState(k.0 as i32) < 0 } }
fn clip_get() -> Vec<u16> {
    unsafe {
        let mut v = vec![];
        if OpenClipboard(None).is_ok() {
            if let Ok(h) = GetClipboardData(13) { let g = HGLOBAL(h.0); let p = GlobalLock(g) as *const u16; if !p.is_null() { let max = GlobalSize(g) / 2; while v.len() < max && *p.add(v.len()) != 0 { v.push(*p.add(v.len())); } let _ = GlobalUnlock(g); } }
            let _ = CloseClipboard();
        }
        v
    }
}
fn clip_set(s: &[u16]) {
    unsafe {
        if OpenClipboard(None).is_err() { return; }
        let _ = EmptyClipboard();
        if let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, (s.len() + 1) * 2) { let p = GlobalLock(g) as *mut u16; if !p.is_null() { std::ptr::copy_nonoverlapping(s.as_ptr(), p, s.len()); *p.add(s.len()) = 0; let _ = GlobalUnlock(g); let _ = SetClipboardData(13, Some(HANDLE(g.0))); } }
        let _ = CloseClipboard();
    }
}
pub struct Field { s: Vec<u16>, cur: usize, sel: usize, multi: bool, blink: Instant }
impl Field {
    pub fn new(s: &str, multi: bool) -> Field { let v: Vec<u16> = s.replace("\r\n", "\n").encode_utf16().collect(); let n = v.len(); Field { s: v, cur: n, sel: n, multi, blink: Instant::now() } }
    pub fn get(&self) -> String { String::from_utf16_lossy(&self.s) }
    pub fn set(&mut self, s: &str) { *self = Field::new(s, self.multi); }
    pub fn empty(&self) -> bool { self.s.is_empty() }
    fn rng(&self) -> (usize, usize) { (self.cur.min(self.sel), self.cur.max(self.sel)) }
    fn ins(&mut self, t: &[u16]) { let (a, b) = self.rng(); self.s.splice(a..b, t.iter().copied()); self.cur = a + t.len(); self.sel = self.cur; }
    fn step(&self, back: bool, word: bool) -> usize {
        let sur = |i: usize| self.s.get(i).is_some_and(|c| (0xDC00..0xE000).contains(c)); let sp = |i: usize| self.s[i] <= 32;
        let mut i = self.cur;
        if back { if i == 0 { return 0; } if word { while i > 0 && sp(i - 1) { i -= 1; } while i > 0 && !sp(i - 1) { i -= 1; } } else { i -= 1; if sur(i) && i > 0 { i -= 1; } } }
        else { let n = self.s.len(); if i >= n { return n; } if word { while i < n && !sp(i) { i += 1; } while i < n && sp(i) { i += 1; } } else { i += 1; if sur(i) { i += 1; } } }
        i
    }
    /// Draws the text and handles typing. Returns true when the text changed.
    pub fn draw(&mut self, c: &Cv, u: &mut Ui, r: Rc4, t: Ts, hint: &str) -> bool {
        let old = self.s.clone(); let (ctrl, shift) = (key_down(VK_CONTROL), key_down(VK_SHIFT)); let mut touched = false;
        for k in u.keys.clone() {
            let k = VIRTUAL_KEY(k); touched = true;
            let mut go = |s: &mut Field, p: usize| { s.cur = p; if !shift { s.sel = p; } };
            match k {
                VK_LEFT => { let p = if self.cur != self.sel && !shift { self.rng().0 } else { self.step(true, ctrl) }; go(self, p) }
                VK_RIGHT => { let p = if self.cur != self.sel && !shift { self.rng().1 } else { self.step(false, ctrl) }; go(self, p) }
                VK_HOME => go(self, 0), VK_END => { let n = self.s.len(); go(self, n) }
                VK_UP | VK_DOWN if self.multi => { let (x, y, h) = caret_at(&self.s, t, r.w, self.cur); let p = pos_at(&self.s, t, r.w, x, if k == VK_UP { y - h * 0.5 } else { y + h * 1.5 }); go(self, p) }
                VK_BACK | VK_DELETE => { if self.cur == self.sel { self.sel = self.step(k == VK_BACK, ctrl); } self.ins(&[]); }
                VK_RETURN if self.multi && !ctrl => self.ins(&[10]),
                VK_A if ctrl => { self.sel = 0; self.cur = self.s.len(); }
                VK_C | VK_X if ctrl => { let (a, b) = self.rng(); if b > a { clip_set(&self.s[a..b]); if k == VK_X { self.ins(&[]); } } }
                VK_V if ctrl => { let multi = self.multi; let v: Vec<u16> = clip_get().into_iter().filter(|c| *c != 13 && (multi || *c >= 32)).collect(); self.ins(&v); }
                _ => {}
            }
        }
        for ch in std::mem::take(&mut u.chars) { if ch >= ' ' && ch != '\u{7f}' { let mut b = [0u16; 2]; let e = ch.encode_utf16(&mut b).to_vec(); self.ins(&e); touched = true; } }
        let (cx, cy, ch) = caret_at(&self.s, t, if self.multi { r.w } else { 10000.0 }, self.cur);
        // keep the caret visible
        let (sx, sy) = if self.multi { (0.0, (cy + ch - r.h).max(0.0)) } else { ((cx - r.w + 4.0).max(0.0), -(r.h - ch) / 2.0) };
        let w = if self.multi { r.w } else { 10000.0 };
        if u.is_over(r) { u.cursor(2); if u.held && u.active == 0 { let p = pos_at(&self.s, t, w, u.mx - r.x + sx, u.my - r.y + sy).min(self.s.len()); self.cur = p; if u.down { self.sel = p; } touched = true; } }
        if touched { self.blink = Instant::now(); }
        c.clip(r);
        let q = th(); let (a, b) = self.rng();
        if b > a && !self.multi { let (x0, y0, h) = caret_at(&self.s, t, w, a); let x1 = caret_at(&self.s, t, w, b).0; c.rr(rc(r.x + x0 - sx, r.y + y0 - sy, x1 - x0, h), 3.0, q.accent.a(0.35)); }
        else if b > a { for i in a..b { let (x0, y0, h) = caret_at(&self.s, t, w, i); let (x1, y1, _) = caret_at(&self.s, t, w, i + 1); if y1 == y0 { c.rr(rc(r.x + x0 - sx, r.y + y0 - sy, x1 - x0 + 0.5, h), 0.0, q.accent.a(0.35)); } } }
        if self.s.is_empty() { c.text(hint, if self.multi { r } else { rc(r.x + 1.0, r.y, r.w, r.h) }, t, q.faint); }
        else { c.text(&self.get(), rc(r.x - sx, r.y - sy, w, 4000.0), Ts { wrap: true, ..t }, q.text); }
        let ms = self.blink.elapsed().as_millis() as u64 % 1060;
        if ms < 530 { let (x, y, h) = caret_at(&self.s, t, w, self.cur); c.rr(rc(r.x + x - sx, r.y + y - sy + 1.0, 1.6, h - 2.0), 1.0, q.accent); }
        wake(530 - ms % 530 + 5);
        c.unclip();
        old != self.s
    }
}

// ================================================================ popups
pub const PAD: f32 = 34.0;
pub struct Popup { pub win: Win, pub ui: Ui, pub k: Spring, pub closing: bool, pub cw: f32, pub ch: f32, pub ax: f32, pub ay: f32, pub rad: f32, pub dirty: bool, pub solid: f32, pub fade: f32, pub slide: f32, pub tail: Option<(f32, f32)>, pub grow: bool, due: Due }
impl Popup {
    /// (px, py) = top-left of the card in screen pixels; (ax, ay) = point it grows from, 0..1.
    #[allow(clippy::too_many_arguments)]
    pub fn new(title: &str, cw: f32, ch: f32, px: i32, py: i32, scale: f32, ax: f32, ay: f32, o: WinOpts) -> Option<Popup> {
        let p = (PAD * scale).round() as i32;
        let win = Win::new(title, px - p, py - p, ((cw + 2.0 * PAD) * scale).round() as i32, ((ch + 2.0 * PAD) * scale).round() as i32, scale, o).map_err(|e| log(&format!("window {title}: {e}"))).ok()?;
        win.opacity(0.0);
        let mut k = Spring::new(0.0, 300.0, 23.0); k.to = 1.0;
        Some(Popup { win, ui: Ui::default(), k, closing: false, cw, ch, ax, ay, rad: rad(24.0), dirty: true, solid: 1.0, fade: 1.0, slide: 22.0, tail: None, grow: false, due: Due::default() })
    }
    pub fn h(&self) -> H { hi(self.win.hwnd) }
    /// Let the card flow out of the dock: `x` = where it is attached (card DIP), `gap` = distance to the dock.
    pub fn attach(&mut self, x: f32, gap: f32, grow: bool) { if !cfg().liquid { return; } self.tail = Some((x, gap)); self.grow = grow; if grow { self.k = Spring::new(0.0, 250.0, 21.0); self.k.to = 1.0; } }
    /// Screen x of the attachment while open.
    pub fn neck(&self) -> Option<i32> { self.tail.filter(|_| !self.closing).map(|t| self.win.x + ((PAD + t.0) * self.win.scale) as i32) }
    pub fn close(&mut self) { if !self.closing { self.closing = true; self.k.to = 0.0; self.k.k = 700.0; self.k.d = 53.0; self.dirty = true; } }
    pub fn gone(&self) -> bool { self.closing && self.k.v < 0.02 }
    pub fn input(&mut self, e: &Ev) -> bool { let r = self.ui.input(e, self.win.scale, PAD, PAD); self.dirty |= r; r }
    fn xf(&self) -> (f32, f32) { let k = self.k.f(); if self.grow { return (1.0, (1.0 - k) * 14.0); } (0.93 + 0.07 * k, (1.0 - k) * self.slide) }
    /// Card rectangle → window pixels, including the running open/close animation.
    pub fn to_px(&self, r: Rc4) -> RECT {
        let (s, dy) = self.xf(); let (ax, ay) = (PAD + self.cw * self.ax, PAD + self.ch * self.ay); let q = self.win.scale;
        let x = |v: f32| ((ax + (PAD + v - ax) * s) * q).round() as i32; let y = |v: f32| ((ay + (PAD + v - ay) * s + dy) * q).round() as i32;
        RECT { left: x(r.x), top: y(r.y), right: x(r.r()), bottom: y(r.b()) }
    }
    pub fn card(&self) -> Rc4 { rc(0.0, 0.0, self.cw, self.ch) }
    pub fn frame(&mut self, dt: f64, body: impl FnOnce(&Cv, &mut Ui)) -> bool {
        let moving = self.k.step(dt);
        if self.due.due() { self.dirty = true; }
        if !moving && !self.dirty { return false; }
        self.dirty = false;
        if let Some(t) = self.tail { return self.frame_flow(dt, t, moving, body); }
        let (s, dy) = self.xf(); let k = self.k.f();
        let (ax, ay) = (PAD + self.cw * self.ax, PAD + self.ch * self.ay);
        self.win.opacity((k * 1.5).clamp(0.0, 1.0) * self.fade);
        let r = rc(ax + (PAD - ax) * s, ay + (PAD - ay) * s + dy, self.cw * s, self.ch * s);
        self.win.glass_rect(r, self.rad * s, if th().blur { 1.0 } else { 0.0 });
        let (card, rd, solid) = (self.card(), self.rad, self.solid);
        let ui = &mut self.ui; ui.begin(dt);
        let win = &self.win;
        self.due.track(|| win.draw(|c| {
            c.push(mmul(mmove(PAD, PAD), mmul(mscale(s, s, ax, ay), mmove(0.0, dy))));
            c.shadow(card, rd, 26.0, 8.0, 0.36, None);
            c.rr_grad(card, rd, &th().glass(solid), false); crate::fxbg::glass(c, card, Sh::Rr(card, rd), solid);
            body(c, ui);
            c.stroke_grad(card, rd, &th().edge(), 1.0);
            c.pop();
        }));
        ui.end();
        self.dirty = ui.moving;
        moving || self.dirty
    }
}

impl Popup {
    /// The same card, but one shape with a neck that reaches down to the dock; it can also grow out of it like a drop.
    fn frame_flow(&mut self, dt: f64, (tx, gap): (f32, f32), moving: bool, body: impl FnOnce(&Cv, &mut Ui)) -> bool {
        let k = self.k.f(); let (s, dy) = self.xf(); let (cw, ch) = (self.cw, self.ch); let (ax, ay) = (cw * self.ax, ch * self.ay);
        let (r, ca) = if self.grow {
            let kw = k.max(0.0); let kh = kw.powf(1.25); let w = (70.0 + (cw - 70.0) * kw).max(24.0); let h = (6.0 + (ch - 6.0) * kh).max(4.0); let x = tx + (cw / 2.0 - tx) * kw.min(1.0); (rc(x - w / 2.0, ch - h, w, h), ((k - 0.38) / 0.5).clamp(0.0, 1.0))
        } else { (rc(ax - ax * s, ay - ay * s + dy, cw * s, ch * s), 1.0) };
        let q = (self.rad * s).min(r.w / 2.0).min(r.h / 2.0).max(0.01); let dep = gap + 2.0 + if self.grow { 0.0 } else { ch - r.b() }; let pts = bubble(r, q, tx.clamp(r.x, r.r()), dep.max(0.0));
        let Some(geo) = path(&pts, true) else { return false }; let win: Vec<(f32, f32)> = pts.iter().map(|p| (p.0 + PAD, p.1 + PAD)).collect(); self.win.opacity((k * if self.grow { 5.0 } else { 1.5 }).clamp(0.0, 1.0) * self.fade);
        if let Some(g) = path(&win, true) { self.win.glass_path(&g, if th().blur { 1.0 } else { 0.0 }); }
        let (solid, grow) = (self.solid, self.grow); let ui = &mut self.ui; ui.begin(dt); let win = &self.win; let bot = r.b() + dep;
        self.due.track(|| win.draw(|c| {
            c.push(mmove(PAD, PAD)); c.shadow(r, q, 24.0, 6.0, 0.36, Some(&geo)); c.fill_path(&geo, r.y, bot, &th().glass(solid)); crate::fxbg::glass(c, rc(r.x, r.y, r.w, r.h + dep), Sh::Path(&geo), solid);
            if grow { c.clip(r); if ca < 1.0 { c.layer(ca); } c.push(mmove(0.0, dy)); body(c, ui); c.pop(); if ca < 1.0 { c.unlayer(); } c.unclip(); } else { c.push(mmul(mscale(s, s, ax, ay), mmove(0.0, dy))); body(c, ui); c.pop(); }
            // the outline fades away where the neck melts into the dock
            let e = th().edge(); let z = r.h + dep; let p = (r.h + dep * 0.35) / z; c.stroke_path(&geo, r.y, bot, &[(0.0, e[0].1), (0.35 * p, e[1].1), (p, e[2].1), (1.0, e[2].1.a(0.0))], 1.0); c.pop();
        }));
        ui.end(); self.dirty = ui.moving; moving || self.dirty
    }
}
/// Rounded card whose bottom edge runs down into a soft neck at `tx`.
pub fn bubble(r: Rc4, q: f32, tx: f32, dep: f32) -> Vec<(f32, f32)> {
    let mut v = Vec::with_capacity(90); let mut arc = |cx: f32, cy: f32, a0: f32| for i in 0..=8 { let a = (a0 + 90.0 * i as f32 / 8.0).to_radians(); v.push((cx + q * a.cos(), cy + q * a.sin())); };
    let (l, t, rr, b) = (r.x, r.y, r.r(), r.b()); arc(l + q, b - q, 90.0); arc(l + q, t + q, 180.0); arc(rr - q, t + q, 270.0); arc(rr - q, b - q, 0.0);
    if dep > 0.5 {
        let (lo, hi) = (l + q * 0.6, rr - q * 0.6); let wide = |room: f32| room.clamp(14.0, 74.0); let (wl, wr) = (wide(tx - lo), wide(hi - tx));
        for i in 0..=48 { let u = 1.0 - i as f32 / 24.0; let x = tx + u * if u > 0.0 { wr } else { wl }; let n = ((u.abs() - 0.16) / 0.84).clamp(0.0, 1.0); let y = b + dep * (1.0 - n * n * n * (n * (n * 6.0 - 15.0) + 10.0)); if x > lo - 2.0 && x < hi + 2.0 { v.push((x, y)); } }
    }
    v
}

// ================================================================ context menu
pub enum Mi { Head(String), Sep, Item { text: String, glyph: &'static str, check: Option<bool>, danger: bool, run: Option<Box<dyn FnOnce(&mut crate::App)>> } }
pub fn mi(text: impl Into<String>, glyph: &'static str, f: impl FnOnce(&mut crate::App) + 'static) -> Mi { Mi::Item { text: text.into(), glyph, check: None, danger: false, run: Some(Box::new(f)) } }
pub fn mi_check(text: impl Into<String>, on: bool, f: impl FnOnce(&mut crate::App) + 'static) -> Mi { Mi::Item { text: text.into(), glyph: "", check: Some(on), danger: false, run: Some(Box::new(f)) } }
pub struct Menu { pub pop: Popup, items: Vec<Mi>, sel: Option<usize> }
const MT: Ts = ts(13.0);
impl Menu {
    pub fn new(items: Vec<Mi>, px: i32, py: i32) -> Option<Menu> {
        let m = mon_at(px, py); let s = m.scale;
        let w = items.iter().map(|i| match i { Mi::Head(t) => text_w(t, MT.semi()) + 30.0, Mi::Item { text, .. } => text_w(text, MT) + 72.0, _ => 0.0 }).fold(190.0, f32::max).min(420.0);
        let h = items.iter().map(Self::ih).sum::<f32>() + 12.0;
        let (wp, hp) = ((w * s) as i32, (h * s) as i32);
        let up = py + hp > m.full.bottom - 8;
        let x = px.min(m.full.right - wp - 8).max(m.full.left + 8); let y = if up { py - hp } else { py }.max(m.full.top + 8);
        let mut pop = Popup::new("Mistral Shell Menu", w, h, x, y, s, 0.1, if up { 1.0 } else { 0.0 }, WinOpts { activate: true, ..Default::default() })?;
        pop.rad = rad(16.0).min(16.0); pop.k = Spring::new(0.0, 520.0, 30.0); pop.k.to = 1.0; pop.slide = if up { 10.0 } else { -10.0 };
        pop.win.show(true); activate(pop.h());
        Some(Menu { pop, items, sel: None })
    }
    fn ih(i: &Mi) -> f32 { match i { Mi::Head(_) => 32.0, Mi::Sep => 9.0, _ => 34.0 } }
    pub fn frame(&mut self, dt: f64) -> bool {
        let w = self.pop.cw; let items = &mut self.items; let sel = &mut self.sel; let closing = self.pop.closing;
        let mut done = false;
        let r = self.pop.frame(dt, |c, u| {
            let t = th();
            let live: Vec<usize> = items.iter().enumerate().filter(|(_, i)| matches!(i, Mi::Item { .. })).map(|x| x.0).collect();
            let mut fire = None;
            for k in u.keys.clone() {
                let p = sel.and_then(|s| live.iter().position(|x| *x == s));
                match VIRTUAL_KEY(k) { VK_ESCAPE => done = true, VK_DOWN => *sel = live.get(p.map_or(0, |p| (p + 1) % live.len())).copied(), VK_UP => *sel = live.get(p.map_or(live.len() - 1, |p| (p + live.len() - 1) % live.len())).copied(), VK_RETURN => fire = *sel, _ => {} }
            }
            let mut y = 6.0;
            for (n, it) in items.iter().enumerate() {
                let r = rc(6.0, y, w - 12.0, Self::ih(it)); y += r.h;
                match it {
                    Mi::Head(s) => c.text(s, rc(r.x + 10.0, r.y, r.w - 20.0, r.h), MT.semi(), t.text),
                    Mi::Sep => c.rr(rc(r.x + 8.0, r.cy(), r.w - 16.0, 1.0), 0.0, t.line()),
                    Mi::Item { text, glyph, check, danger, .. } => {
                        let h = u.hit(id("mi", n), r); if h.over { *sel = Some(n); }
                        if h.click || h.rclick { fire = Some(n); }
                        let k = u.anim(id("ms", n), if *sel == Some(n) { 1.0 } else { 0.0 }, 700.0, 50.0).clamp(0.0, 1.0);
                        c.rr(r, ri(8.0), if *danger { RED.a(0.22 * k) } else { t.ov(0.10 * k) });
                        let col = if *danger { RED } else { t.text };
                        if *check == Some(true) { c.glyph("\u{E73E}", r.x + 18.0, r.cy(), 13.0, t.accent); } else { c.glyph(glyph, r.x + 18.0, r.cy(), 14.0, col.a(0.8)); }
                        c.text(text, rc(r.x + 38.0, r.y, r.w - 46.0, r.h), MT, col);
                    }
                }
            }
            if let (Some(n), false) = (fire, closing) { if let Mi::Item { run, .. } = &mut items[n] { if let Some(f) = run.take() { later(f); } } done = true; }
        });
        if done { self.pop.close(); }
        r
    }
}

// ================================================================ small text prompt (city, note)
pub struct Prompt { pub pop: Popup, field: Field, title: String, multi: bool, done: Option<Box<dyn FnOnce(&mut crate::App, String)>> }
impl Prompt {
    pub fn new(title: &str, value: &str, multi: bool, done: Box<dyn FnOnce(&mut crate::App, String)>) -> Option<Prompt> {
        let (x, y) = cursor(); let m = mon_at(x, y); let s = m.scale; let (w, h) = if multi { (420.0, 262.0) } else { (360.0, 164.0) };
        let px = m.work.left + ((m.work.right - m.work.left) - (w * s) as i32) / 2; let py = m.work.top + ((m.work.bottom - m.work.top) - (h * s) as i32) / 2;
        let pop = Popup::new("Mistral Shell", w, h, px, py, s, 0.5, 0.5, WinOpts { activate: true, ..Default::default() })?;
        pop.win.show(true); activate(pop.h());
        Some(Prompt { pop, field: Field::new(value, multi), title: title.into(), multi, done: Some(done) })
    }
    pub fn finish(&mut self, save: bool) { if let Some(f) = self.done.take() { if save { let v = self.field.get(); later(move |a| f(a, v)); } } self.pop.close(); }
    pub fn frame(&mut self, dt: f64) -> bool {
        let (w, h, multi) = (self.pop.cw, self.pop.ch, self.multi); let (f, title) = (&mut self.field, &self.title); let mut end = None;
        let r = self.pop.frame(dt, |c, u| {
            let t = th();
            for k in &u.keys { match VIRTUAL_KEY(*k) { VK_ESCAPE => end = Some(false), VK_RETURN if !multi || key_down(VK_CONTROL) => end = Some(true), _ => {} } }
            c.text(title, rc(22.0, 16.0, w - 44.0, 26.0), ts(16.0).semi(), t.text);
            let b = rc(20.0, 52.0, w - 40.0, h - 52.0 - 62.0); c.rr(b, ri(10.0), if t.light { WHITE.a(0.7) } else { rgba(0, 0, 0, 0.28) }); c.stroke(b, ri(10.0), t.accent.a(0.55), 1.5);
            f.draw(c, u, rc(b.x + 12.0, b.y + 9.0, b.w - 24.0, b.h - 18.0), ts(14.0), "");
            let bw = text_w(crate::base::t("s.save"), ts(13.0).semi()) + 40.0; let br = rc(w - 20.0 - bw, h - 48.0, bw, 32.0); let hr = u.hit(id("ok", 0), br);
            squish(c, br, hr.k(), || { c.rr(br, ri(10.0), t.accent.mix(WHITE, 0.18 * hr.hov)); c.text(crate::base::t("s.save"), br, ts(13.0).semi().c(), t.on_accent); });
            if hr.click { end = Some(true); }
        });
        if let Some(s) = end { self.finish(s); }
        r
    }
}
