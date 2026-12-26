//! The dock itself: glass that waves, icons that squish, widgets and floating islands.
use crate::base::*;
use crate::gfx::*;
use crate::live::*;
use crate::sys::*;
use crate::ui::*;
use crate::widgets::{self, Live};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;

pub const WH: f32 = 230.0;
const MARGIN: f32 = 10.0; const INSET: f32 = 10.0; const GAP: f32 = 10.0; const PADX: f32 = 9.0;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum K { Start, App, Sep, Search, Tray, Net, Vol, Mic, Bat, Clock, Custom, Gap, Folder, Shelf }
pub struct Item {
    pub uid: u32, pub kind: K, pub pin: Option<Pin>, pub name: String, pub exe: Option<String>, pub aumid: Option<String>, pub key: String, pub icon: String, pub wins: Vec<H>, pub ty: String,
    pub active: bool, pub attention: bool, hop_at: Option<Instant>, mag: Spring, pub sx: Spring, pub sy: Spring, pub appear: Spring, hop: Spring, dot: Spring, plate: Spring,
    delay: f64, pub removing: bool, launch: Option<Instant>, next_hop: f64, pub cx: f32, slot: f32, pub top: f32, ww: f32, off: Spring, pub kids: Vec<Item>, merge: bool,
}
impl Item {
    fn is_icon(&self) -> bool { matches!(self.kind, K::Start | K::App | K::Folder | K::Shelf) }
    fn is_app(&self) -> bool { matches!(self.kind, K::App | K::Folder) }
    fn hoverable(&self) -> bool { !matches!(self.kind, K::Sep | K::Gap) }
    fn base_w(&self, s: f32) -> f32 { match self.kind { K::Sep => 15.0, K::Start | K::App | K::Folder | K::Shelf => s + GAP, _ => self.ww } }
    fn slot_w(&self, s: f32) -> f32 { let a = self.appear.f().max(0.0); if self.is_icon() { (s * self.mag.f() + GAP) * a } else { self.base_w(s) * a } }
    fn off2(&self) -> f32 { self.merge as u8 as f32 }
    fn vanish(&mut self) { self.removing = true; self.appear.to = 0.0; }
}
struct Ripple { x: f32, t: f32, a: f32 }
#[derive(PartialEq, Clone, Copy)]
enum Drag { No, Maybe(u32, f32, f32), Out, Sort(u32) }
/// What the layout preview in the settings shows, in whole DIP from the monitor's corner.
#[derive(PartialEq, Clone, Default, Debug)]
pub struct Snap { pub sw: f32, pub sh: f32, pub bar: Option<Rc4>, pub dock: Rc4, pub w: Vec<(usize, Rc4, bool)>, pub toast: Rc4, pub toast_up: bool, pub isl: Option<Rc4> }

pub struct Dock {
    pub win: Win, pub ui: Ui, pub items: Vec<Item>, pub live: Live, next: u32, s: f32, ph: f32, mon: Mon,
    rip: Vec<Ripple>, amp: Spring, wx: Spring, ww: Spring, rise: Spring, jelly: Spring, hide: Spring, lx: Spring, lo: Spring, ls: Spring, hlx: Spring, hlw: Spring, hlo: Spring, label: String,
    pub hovered: Option<u32>, pressed: Option<u32>, drag: Drag, pub hov: bool, pub left: f32, pub pw: f32, pub top: f32, pub bot: f32, hover_top: f32, pub dirty: bool, last: Instant, ambient: bool,
    pub islands: Vec<Island>, pub ab_full: bool, pub fg_full: bool, minute: (u16, String, String), dwell: Option<(u32, Instant)>, keep: Instant, place_at: Option<Instant>, due: Due, shape0: (Vec<(f32, f32)>, bool), pub hold: Option<f32>, merge: Option<(u32, Instant)>, drop_on: bool, pub snow: crate::snow::Snow,
}
fn eqi(a: &Option<String>, b: &Option<String>) -> bool { matches!((a, b), (Some(a), Some(b)) if a.eq_ignore_ascii_case(b)) }
fn generic_dir(d: &str) -> bool {
    let e = |v: &str| std::env::var(v).unwrap_or_default().to_lowercase(); let w = e("windir");
    d == w || d.starts_with(&format!("{w}\\")) || [e("ProgramFiles"), e("ProgramFiles(x86)"), e("LOCALAPPDATA"), e("APPDATA")].iter().any(|x| x == d) || d.ends_with("\\windowsapps")
}
fn family(exe: &str) -> Option<String> { let i = exe.find("\\windowsapps\\")?; let f = exe[i + 13..].split('\\').next()?; Some(format!("{}_{}", &f[..f.find('_')?], &f[f.rfind("__")? + 2..])) }
fn matches_app(it: &Item, exe: &Option<String>, aumid: &Option<String>) -> bool {
    if !it.kids.is_empty() { return it.kids.iter().any(|k| matches_app(k, exe, aumid)); }
    if eqi(&it.aumid, aumid) || (it.exe.is_some() && it.exe == *exe) { return true; }
    let Some(x) = exe else { return false };
    if let Some(a) = &it.aumid {
        if a.eq_ignore_ascii_case("Microsoft.Windows.Explorer") && x.ends_with("\\windows\\explorer.exe") { return true; }
        if family(x).is_some_and(|f| f.eq_ignore_ascii_case(a.split('!').next().unwrap_or(a))) { return true; }
    }
    if let Some(d) = it.exe.as_ref().and_then(|e| e.rfind('\\').map(|i| &e[..i])) { if d.len() > 3 && !generic_dir(d) && x.starts_with(&format!("{d}\\")) { return true; } }
    false
}

/// Icons under 40 px: the whole dock shrinks with them, texts and widgets too.
fn small() -> f32 { (cfg().icon_size.clamp(18.0, 96.0) as f32 / 40.0).min(1.0) }
impl Drop for Dock { fn drop(&mut self) { crate::grid::refuse(self.win.hwnd); } }
impl Dock {
    pub fn new(live: Live) -> Option<Dock> {
        let mon = target_mon(); let s = cfg().icon_size.clamp(40.0, 96.0) as f32; let ph = s + 22.0;
        let win = Win::new("Mistral Shell Dock", mon.work.left, mon.work.bottom - 300, 900, (WH * mon.scale * small()) as i32, mon.scale * small(), WinOpts::default()).map_err(|e| log(&format!("dock: {e}"))).ok()?;
        let mut rise = Spring::new(180.0, 150.0, 16.0); rise.to = 0.0;
        let mut d = Dock {
            win, ui: Ui::default(), items: vec![], live, next: 1, s, ph, mon, rip: vec![], amp: Spring::new(0.0, 230.0, 13.0), wx: Spring::new(0.0, 260.0, 17.0), ww: Spring::new(1.0, 200.0, 12.0), rise, jelly: Spring::new(1.0, 520.0, 11.0),
            hide: Spring::new(0.0, 260.0, 24.0), lx: Spring::new(0.0, 560.0, 34.0), lo: Spring::new(0.0, 500.0, 34.0), ls: Spring::new(0.7, 520.0, 17.0), hlx: Spring::new(0.0, 520.0, 30.0), hlw: Spring::new(30.0, 520.0, 26.0), hlo: Spring::new(0.0, 500.0, 34.0), label: String::new(),
            hovered: None, pressed: None, drag: Drag::No, hov: false, left: 0.0, pw: 100.0, top: 0.0, bot: WH, hover_top: 0.0, dirty: true, last: Instant::now(), ambient: false, islands: vec![], ab_full: false, fg_full: false, minute: (99, String::new(), String::new()), dwell: None, keep: Instant::now(), place_at: None, due: Due::default(), shape0: (vec![], false), hold: None, merge: None, drop_on: false, snow: Default::default(),
        };
        let mut st = d.item(K::Start); st.delay = 0.25; d.items.push(st);
        for (i, p) in cfg().pins.clone().into_iter().enumerate() { let mut it = d.pin_item(p); it.delay = 0.28 + (i + 1) as f64 * 0.045; d.items.push(it); }
        cfg().shelf.retain(|p| std::path::Path::new(p).exists()); d.build_hud(true); d.sync_widgets(); d.shelf_sync(false); d.bounds(); d.win.show(false); crate::grid::accept(d.win.hwnd, false); Some(d)
    }
    fn item(&mut self, kind: K) -> Item {
        self.next += 1; let sq = || Spring::new(1.0, 600.0, 13.0);
        Item { uid: self.next, kind, pin: None, name: String::new(), exe: None, aumid: None, key: String::new(), icon: String::new(), wins: vec![], ty: String::new(), active: false, attention: false, hop_at: None, mag: Spring::new(1.0, 420.0, 25.0), sx: sq(), sy: sq(), appear: Spring::new(0.0, 240.0, 16.0), hop: Spring::new(0.0, 260.0, 10.0), dot: Spring::new(0.0, 380.0, 20.0), plate: Spring::new(0.0, 300.0, 24.0), delay: 0.0, removing: false, launch: None, next_hop: 0.0, cx: 0.0, slot: 0.0, top: 0.0, ww: 36.0, off: Spring::new(0.0, 480.0, 30.0), kids: vec![], merge: false }
    }
    fn pin_item(&mut self, p: Pin) -> Item {
        if let Some(l) = p.items.clone() { let mut it = self.item(K::Folder); it.name = p.name.clone().unwrap_or_else(|| t("f.new").into()); it.key = format!("pin:{}", p.aumid.as_deref().unwrap_or("")); it.kids = l.into_iter().map(|k| self.pin_item(k)).collect(); it.pin = Some(p); return it; }
        let mut it = self.item(K::App); it.name = p.name.clone().unwrap_or_default(); it.aumid = p.aumid.clone();
        if let Some(f) = p.path.as_deref().filter(|f| !f.is_empty()) { if f.to_lowercase().ends_with(".lnk") { it.exe = resolve_lnk(f); if it.aumid.is_none() { it.aumid = file_aumid(f); } } else { it.exe = Some(f.to_lowercase()); } }
        it.icon = [p.aumid.as_deref().map(apps_path), p.path.clone(), it.exe.clone()].into_iter().flatten().collect::<Vec<_>>().join("|"); it.key = format!("pin:{}", it.icon); it.pin = Some(p); it
    }
    pub fn idx(&self, uid: u32) -> Option<usize> { self.items.iter().position(|i| i.uid == uid) }
    fn find(&self, k: K) -> Option<usize> { self.items.iter().position(|i| i.kind == k && !i.removing) }
    fn sep1(&self) -> usize { self.items.iter().position(|i| i.key == "sep1").unwrap_or(self.items.len()) }
    fn sep2(&self) -> usize { self.items.iter().position(|i| i.key == "sep2").unwrap_or(self.items.len()) }

    // ------------------------------------------------ fixed things: search, separators, status, clock
    fn build_hud(&mut self, init: bool) {
        let c = cfg(); let bat = c.show_battery && self.live.st.bat;
        let mut set = |d: &mut Dock, k: K, want: bool, w: f32, at: usize, n: f64| {
            match (d.find(k), want) {
                (None, true) => { let mut it = d.item(k); it.ww = w; if init { it.delay = 0.4 + n * 0.05; } else { it.appear.to = 1.0; it.sy.vel = 3.0; } let at = at.min(d.items.len()); d.items.insert(at, it); }
                (Some(i), false) => d.items[i].vanish(), (Some(i), true) => d.items[i].ww = w, _ => {}
            }
        };
        set(self, K::Search, c.show_search, 38.0, 1, 0.0);
        if self.sep1() == self.items.len() { let mut s = self.item(K::Sep); s.key = "sep1".into(); self.items.push(s); }
        if self.sep2() == self.items.len() { let mut s = self.item(K::Sep); s.key = "sep2".into(); if init { s.delay = 0.38; } else { s.appear.to = 1.0; } self.items.push(s); }
        let mut at = self.sep2() + 1;
        for (n, (k, w, ww)) in [(K::Tray, c.show_tray, 32.0), (K::Net, c.show_network, 34.0), (K::Vol, c.show_volume, 34.0), (K::Mic, c.show_mic && self.live.st.mic.is_some(), 32.0), (K::Bat, bat, 40.0), (K::Clock, c.show_clock, if c.show_seconds { 92.0 } else { 80.0 })].into_iter().enumerate() {
            set(self, k, w, ww, at, 1.0 + n as f64); if let Some(i) = self.find(k) { at = i + 1; }
        }
        let any = [K::Tray, K::Net, K::Vol, K::Mic, K::Bat, K::Clock].iter().any(|k| self.find(*k).is_some());
        if !init { let i = self.sep2(); self.items[i].appear.to = any as u8 as f64; }
        self.dirty = true;
    }
    pub fn reload(&mut self) { self.build_hud(false); self.sync_widgets(); let ph = self.ph; for i in &mut self.items { if i.kind == K::Custom { i.ww = wwidth(&i.ty) + 12.0; } } for i in &mut self.islands { i.fit(ph); } self.minute.0 = 99; self.bounds(); self.sync_pulse(); for i in &mut self.islands { i.dirty = true; } self.dirty = true; }
    pub fn sync_pulse(&self) {
        let w = |t: &str| cfg().widgets.iter().any(|w| w.enabled && w.r#type == t); pulse_users(cfg().bass_react as i32 + (cfg().island && cfg().isl_music) as i32 + w("viz") as i32 + cfg().widgets.iter().any(|w| w.enabled && wopt(&w.r#type, "bounce")) as i32);
        crate::ai::want(if w("ai") { wopt("ai", "claude") as u8 | (wopt("ai", "codex") as u8) << 1 } else { 0 });
    }
    pub fn status(&mut self) { if self.find(K::Bat).is_some() != (cfg().show_battery && self.live.st.bat) || self.find(K::Mic).is_some() != (cfg().show_mic && self.live.st.mic.is_some()) { self.build_hud(false); self.bounds(); } self.dirty = true; }

    // ------------------------------------------------ geometry
    pub fn bounds(&mut self) {
        self.mon = target_mon(); let (sc, r) = (self.mon.scale * small(), if cfg().hide_windows_taskbar { self.mon.full } else { self.mon.work });
        let tot: f32 = 2.0 * PADX + self.items.iter().filter(|i| !i.removing).map(|i| i.base_w(self.s)).sum::<f32>(); let mag = cfg().magnification.clamp(1.0, 2.2) as f32;
        let ww = (r.right - r.left) as f32 / sc; let w = ((tot + self.s * (mag - 1.0) * 3.0 + 260.0).min(ww) / 40.0).ceil() * 40.0;
        let (pw, ph) = ((w * sc).round() as i32, (WH * sc).round() as i32); self.win.scale = sc;
        let fx = cfg().dock_x.clamp(0.0, 1.0) as f32; let room = (ww - tot - 24.0).max(0.0) / 2.0; let shift = ((fx - 0.5) * 2.0 * room * sc) as i32; self.win.place(r.left + ((r.right - r.left) - pw) / 2 + shift, r.bottom - ph - ((MARGIN - INSET) * sc) as i32, pw, ph); self.dirty = true;
    }
    pub fn px(&self, x: f32, y: f32) -> (i32, i32) { (self.win.x + (x * self.win.scale) as i32, self.win.y + (y * self.win.scale) as i32) }
    /// Scale of the monitor (panels, floating widgets); the dock itself is drawn at `win.scale`.
    pub fn scale(&self) -> f32 { self.mon.scale }
    /// Where a window flies to/from: the app's icon, or the spot where a new icon will appear.
    pub fn icon_rect(&self, uid: Option<u32>) -> RECT {
        let cx = uid.and_then(|u| self.idx(u)).map(|i| self.items[i].cx).or_else(|| self.items.get(self.sep2()).map(|s| s.cx - self.s / 2.0)).unwrap_or(self.left + self.pw / 2.0);
        let y = self.bot - (self.ph + self.s) / 2.0; let (l, t) = self.px(cx - self.s / 2.0, y); let (r, b) = self.px(cx + self.s / 2.0, y + self.s); RECT { left: l, top: t, right: r, bottom: b }
    }
    pub fn pill_px(&self) -> RECT { let (l, t) = self.px(self.left, self.top); let (r, b) = self.px(self.left + self.pw, self.bot); RECT { left: l, top: t, right: r, bottom: b } }
    pub fn anchor(&self, k: K) -> (i32, i32) { let cx = self.find(k).map_or(self.left + self.pw / 2.0, |i| self.items[i].cx); self.px(cx, WH - INSET - self.ph) }
    fn ripple(&mut self, x: f32, a: f32) { if self.rip.len() >= 8 { self.rip.remove(0); } self.rip.push(Ripple { x, t: 0.0, a }); self.dirty = true; }
    fn wave(&self) -> f32 { cfg().wave_strength.clamp(0.0, 2.0) as f32 }
    fn rlift(rip: &[Ripple], s: f32, x: f32) -> f32 {
        let mut l = 0.0;
        for r in rip { let d = (x - r.x).abs(); let p = d * 0.11 - r.t * 17.0; if p <= 0.0 { l += 6.5 * r.a * (-r.t * 3.2).exp() * (-d / 170.0).exp() * p.cos(); } }
        let cap = s * 0.32; cap * (l / cap).tanh()
    }
    fn shape(&self) -> Vec<(f32, f32)> {
        let (l, r, t, b) = (self.left, self.left + self.pw, self.top, self.bot); let q = (cfg().corner_radius.max(0.0) as f32).min((b - t) / 2.0).max(0.01);
        let calm = self.rip.is_empty() && self.amp.v.abs() < 0.05; let (amp, wx, sig) = (self.amp.f(), self.wx.f(), self.s * 1.4 * self.ww.f().max(0.4)); let (rip, s) = (&self.rip, self.s);
        Self::wavy(l, r, t, b, q, calm, |x| amp * (-(x - wx).powi(2) / (2.0 * sig * sig)).exp() + Self::rlift(rip, s, x))
    }
    fn edge(s: &[(f32, f32)]) -> crate::snow::Edge { crate::snow::Edge(s[9..s.len() - 9].to_vec()) }
    /// The mouse is on the snow and not on an icon that has grown over it.
    fn on_snow(&self) -> bool {
        if !cfg().snow || !self.snow.any() { return false; } let (x, y) = (self.ui.mx, self.ui.my);
        if self.hov && self.at(x).is_some_and(|i| self.items[i].is_icon() && self.items[i].mag.v > 1.04 && y >= self.items[i].top) { return false; }
        self.snow.hit(&Self::edge(&self.shape()), self.win.dw() / 2.0, x, y)
    }
    /// Rounded glass whose top edge is lifted by `lift(x)`.
    fn wavy(l: f32, r: f32, t: f32, b: f32, q: f32, calm: bool, up: impl Fn(f32) -> f32) -> Vec<(f32, f32)> {
        let mut v = Vec::with_capacity(560);
        let mut arc = |cx: f32, cy: f32, a0: f32, v: &mut Vec<(f32, f32)>| for i in 0..=8 { let a = (a0 + 90.0 * i as f32 / 8.0).to_radians(); v.push((cx + q * a.cos(), cy + q * a.sin())); };
        arc(l + q, b - q, 90.0, &mut v); arc(l + q, t + q, 180.0, &mut v);
        let n = if calm { 2 } else { ((r - l - 2.0 * q) / 3.0).max(2.0) as i32 };
        for i in 1..n {
            let x = l + q + (r - l - 2.0 * q) * i as f32 / n as f32; let e = |d: f32| { let k = (d / (q.max(8.0) * 2.2)).clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) };
            let lift = if calm { 0.0 } else { up(x) * e(x - l - q) * e(r - q - x) }; v.push((x, t - lift));
        }
        arc(r - q, t + q, 270.0, &mut v); arc(r - q, b - q, 0.0, &mut v); v
    }

    pub fn anchor_of(&self, u: u32) -> (i32, i32) { let cx = self.idx(u).map_or(self.left + self.pw / 2.0, |i| self.items[i].cx); self.px(cx, WH - INSET - self.ph) }

    // ------------------------------------------------ folders and the shelf
    /// `over` = files are being held above the dock right now.
    pub fn shelf_sync(&mut self, over: bool) {
        self.drop_on = over; let want = cfg().show_shelf && (over || !cfg().shelf.is_empty()); self.dirty = true;
        match self.find(K::Shelf) { None if want => { let mut it = self.item(K::Shelf); it.appear.to = 1.0; it.sy.vel = 3.0; let at = self.sep2(); self.items.insert(at, it); self.bounds(); } Some(i) if !want => { self.items[i].vanish(); self.bounds(); } Some(i) => { let k = if over { 1.12 } else { 1.0 }; let it = &mut self.items[i]; (it.sx.to, it.sy.to) = (k, k); } _ => {} }
    }
    pub fn shelf_hop(&mut self) { if let Some(i) = self.find(K::Shelf) { let it = &mut self.items[i]; it.hop.vel = -300.0; it.sx.vel += 3.0; let x = it.cx; let w = self.wave().max(0.6); self.ripple(x, w); self.jelly.vel -= 0.7; } }
    /// Drop one icon on another: they become a folder, or the folder gets one more.
    fn merge_into(&mut self, u: u32, target: u32) {
        let (Some(i), Some(_)) = (self.idx(u), self.idx(target)) else { return }; let Some(p) = self.items[i].pin.clone() else { return }; self.items.remove(i); let Some(j) = self.idx(target) else { return }; let Some(q) = self.items[j].pin.clone() else { return };
        let f = if let Some(mut l) = q.items.clone() { l.push(p); Pin { items: Some(l), ..q } } else { let ms = crate::ai::now_ms(); Pin { name: Some(t("f.new").into()), path: None, aumid: Some(format!("folder:{ms}")), items: Some(vec![q, p]) } };
        self.replace(j, vec![f]); self.pins_from_items(); let (x, w) = (self.items[j].cx, self.wave().max(0.6)); self.ripple(x, w);
    }
    /// Put pins in place of the item at `i` without the others noticing.
    fn replace(&mut self, i: usize, pins: Vec<Pin>) { let cx = self.items[i].cx; self.items.remove(i); for (n, p) in pins.into_iter().enumerate() { let mut it = self.pin_item(p); it.appear.snap(1.0); it.sx.vel = 4.0; it.sy.vel = -3.0; it.cx = cx; self.items.insert(i + n, it); } self.dirty = true; self.bounds(); }
    fn pins_from_items(&mut self) { cfg().pins = self.items.iter().filter(|i| !i.removing).filter_map(|i| i.pin.clone()).collect(); self.save_order(); }
    pub fn folder_set(&mut self, u: u32, f: impl FnOnce(&mut Pin)) { let Some(i) = self.idx(u) else { return }; let it = &mut self.items[i]; if let Some(p) = &mut it.pin { f(p); it.name = p.name.clone().unwrap_or_default(); } self.pins_from_items(); self.dirty = true; }
    /// Take one app out (None = all). `keep` puts it next to the folder, otherwise it leaves the dock. One app alone needs no folder.
    pub fn folder_out(&mut self, u: u32, k: Option<usize>, keep: bool) {
        let Some(i) = self.idx(u) else { return }; let Some(p) = self.items[i].pin.clone() else { return }; let Some(mut l) = p.items.clone() else { return };
        let v = match k { None => l, Some(k) if k < l.len() => { let o = l.remove(k); let mut v = if l.len() > 1 { vec![Pin { items: Some(l), ..p }] } else { l }; if keep { v.push(o); } v } _ => return }; self.replace(i, v); self.pins_from_items();
    }
    pub fn kid_open(&mut self, u: u32, k: usize) {
        let Some(i) = self.idx(u) else { return }; let Some(it) = self.items[i].kids.get(k) else { return }; if let Some(h) = it.wins.iter().copied().find(|h| alive(*h)) { later(move |a| a.fly_restore(h, Some(u))); return; }
        if let Some(p) = it.pin.as_ref().and_then(|p| p.path.clone()).filter(|p| !p.is_empty()) { open(&p, None) } else if let Some(a) = &it.aumid { open("explorer.exe", Some(&apps_path(a))) } else { return }
        let ic = it.icon.clone(); let (x, top, s) = (self.items[i].cx, self.items[i].top, self.s); self.items[i].hop.vel = -480.0; self.dirty = true; if cfg().launch_animation { let (px, py) = self.px(x, top + s / 2.0); let sc = self.win.scale; later(move |a| a.launch_fx(icon(&ic, 128), px, py, s, sc)); }
    }
    /// Is the dragged icon held over the middle of another one?
    fn merge_look(&mut self, u: u32) {
        let mx = self.ui.mx; let free = self.idx(u).is_some_and(|i| self.items[i].kind == K::App && self.items[i].pin.is_some()); let c = if free { self.items.iter().find(|i| i.uid != u && !i.removing && i.pin.is_some() && i.is_app() && (mx - i.cx).abs() < i.slot * 0.27).map(|i| i.uid) } else { None };
        if self.merge.map(|m| m.0) != c { self.merge = c.map(|c| (c, Instant::now())); } let on = self.merge.filter(|m| m.1.elapsed().as_millis() >= 320).map(|m| m.0); if self.merge.is_some() && on.is_none() { wake(40); self.dirty = true; }
        for i in &mut self.items { let m = Some(i.uid) == on; if m != i.merge { i.merge = m; let k = if m { 1.16 } else { 1.0 }; (i.sx.to, i.sy.to) = (k, k); if m { i.sy.vel += 3.0; } } } if let Some(i) = self.idx(u) { let k = if on.is_some() { 0.72 } else { 1.16 }; (self.items[i].sx.to, self.items[i].sy.to) = (k, k); }
    }

    // ------------------------------------------------ apps
    pub fn owner(&self, h: H, id: (Option<String>, Option<String>)) -> Option<u32> {
        let ap = || self.items.iter().filter(|i| i.is_app() && !i.removing); ap().find(|i| i.wins.contains(&h)).or_else(|| ap().find(|i| matches_app(i, &id.0, &id.1))).map(|i| i.uid)
    }
    pub fn landed(&mut self, u: Option<u32>) { if let Some(i) = u.and_then(|u| self.idx(u)) { self.items[i].sx.vel += 2.5; self.items[i].sy.vel -= 2.0; self.dirty = true; } }
    pub fn swallowed(&mut self, u: Option<u32>) { if let Some(i) = u.and_then(|u| self.idx(u)) { self.items[i].sy.vel -= 5.0; self.items[i].sx.vel += 4.0; let (x, w) = (self.items[i].cx, self.wave().max(0.6)); self.ripple(x, w); } self.jelly.vel -= 0.5; self.dirty = true; }
    pub fn sync_running(&mut self, mut run: Vec<Running>) {
        for i in &mut self.items { if i.is_app() { i.wins.clear(); for k in &mut i.kids { k.wins.clear(); } } }
        run.retain(|a| { if let Some(p) = self.items.iter_mut().find(|i| i.pin.is_some() && !i.removing && matches_app(i, &a.exe, &a.aumid)) { p.wins.extend(&a.wins); for k in &mut p.kids { if matches_app(k, &a.exe, &a.aumid) { k.wins.extend(&a.wins); } } p.launch = None; false } else { true } });
        for i in self.items.iter_mut().filter(|i| i.kind == K::App && i.pin.is_none() && !i.removing) { if let Some(n) = run.iter().position(|a| format!("run:{}", a.key) == i.key) { i.wins = run.remove(n).wins; } else { i.vanish(); } }
        for a in run {
            let mut it = self.item(K::App); it.key = format!("run:{}", a.key); it.icon = [a.aumid.as_deref().map(apps_path), a.exe.clone(), a.wins.first().map(|h| format!("hwnd:{h}"))].into_iter().flatten().collect::<Vec<_>>().join("|");
            (it.name, it.exe, it.aumid, it.wins) = (a.name, a.exe, a.aumid, a.wins); it.appear.to = 1.0; it.sy.vel = 2.0; let at = self.sep2(); self.items.insert(at, it);
        }
        let any = self.items.iter().any(|i| i.kind == K::App && i.pin.is_none() && !i.removing); let s = self.sep1(); self.items[s].delay = 0.0; self.items[s].appear.to = any as u8 as f64;
        for i in &mut self.items { if i.wins.is_empty() { i.attention = false; } }
        self.set_active(fg()); self.bounds();
    }
    pub fn set_active(&mut self, h: H) { for i in &mut self.items { if i.is_app() { i.active = i.wins.contains(&h); if i.active { i.attention = false; } } } self.dirty = true; }
    pub fn attention(&mut self, h: H) {
        if let Some(i) = self.items.iter_mut().find(|i| i.wins.contains(&h) && !i.active) { if !i.attention { i.sx.vel += 2.0; } if !i.attention || i.hop_at.is_none_or(|t| t.elapsed().as_secs() > 20) { i.hop_at = Some(Instant::now()); i.hop.vel = -380.0; } i.attention = true; self.dirty = true; }
    }
    pub fn update_hidden(&mut self) { let h = self.ab_full || self.fg_full; self.hide.to = if h { WH as f64 + 40.0 } else { 0.0 }; for i in &mut self.islands { i.hidden = h; i.dirty = true; } self.dirty = true; }
    pub fn hidden(&self) -> bool { self.hide.to > 0.0 }
    pub fn pin(&mut self, p: Pin) {
        if cfg().pins.iter().any(|x| eqi(&x.aumid, &p.aumid) || eqi(&x.path, &p.path)) { return; }
        cfg().pins.push(p.clone()); cfg().save(); let mut n = self.pin_item(p); n.appear.to = 1.0; n.sy.vel = 4.0; let at = self.sep1(); self.items.insert(at, n); self.bounds();
    }
    pub fn toggle_pin(&mut self, uid: u32) {
        let Some(i) = self.idx(uid) else { return };
        if let Some(p) = self.items[i].pin.clone() { cfg().pins.retain(|x| x.aumid != p.aumid || x.path != p.path); cfg().save(); self.items[i].vanish(); self.bounds(); return; }
        let it = &mut self.items[i]; let store = it.exe.as_ref().is_none_or(|e| e.contains("\\windowsapps\\")); let p = Pin { name: Some(it.name.clone()), aumid: it.aumid.clone(), path: if it.aumid.is_some() && store { None } else { it.exe.clone() }, items: None };
        if p.path.is_none() && p.aumid.is_none() { return; } it.vanish(); it.key.clear(); self.pin(p);
    }
    fn launch(&mut self, i: usize) {
        let (x, top, w, s) = (self.items[i].cx, self.items[i].top, self.wave().max(0.6), self.s); let it = &mut self.items[i]; let path = it.pin.as_ref().and_then(|p| p.path.clone()).filter(|p| !p.is_empty());
        if let Some(p) = path { open(&p, None) } else if let (Some(a), true) = (&it.aumid, it.pin.is_some() || it.exe.as_ref().is_none_or(|e| e.contains("\\windowsapps\\"))) { open("explorer.exe", Some(&apps_path(a))) } else if let Some(e) = &it.exe { open(e, None) } else { return }
        if it.wins.is_empty() { it.launch = Some(Instant::now() + Duration::from_secs(5)); } it.hop.vel = -480.0; it.next_hop = 0.9; let ic = it.icon.clone();
        if cfg().launch_animation { let (px, py) = self.px(x, top + s / 2.0); let sc = self.win.scale; later(move |a| a.launch_fx(icon(&ic, 128), px, py, s, sc)); self.jelly.vel -= 1.0; self.ripple(x, w * 1.4); } self.dirty = true;
    }
    fn activate(&mut self, i: usize) {
        let uid = self.items[i].uid;
        match self.items[i].kind {
            K::Start => if cfg().custom_start { later(|a| a.open_start()) } else { win_combo(0) },
            K::Search => if cfg().custom_start { later(|a| a.open_start()) } else { win_combo(0x53) },
            K::Tray => { let (x, y) = self.px(self.items[i].cx, self.top - 8.0); tray_flyout(x, y); }
            K::Clock => win_combo(0x4E), K::Mic => cmd(Cmd::Mic),
            k @ (K::Net | K::Vol | K::Bat) => if cfg().custom_quick_panel { later(move |a| a.open_quick(k)) } else { win_combo(0x41) },
            K::Custom => if self.items[i].ty == "media" { open_player(&self.live.m.app) },
            K::Folder => later(move |a| a.open_grid(crate::grid::Of::Folder(uid))), K::Shelf => later(|a| a.open_grid(crate::grid::Of::Shelf)),
            K::App => {
                self.items[i].wins.retain(|h| alive(*h)); if self.items[i].wins.is_empty() { self.launch(i); return; }
                let (w, f) = (self.items[i].wins.clone(), fg());
                if w.contains(&f) && !iconic(f) { if w.len() > 1 { activate(*w.last().unwrap()); } else { later(move |a| { a.fly_min(f, Some(uid)); minimize(f); }); } }
                else { let h = w[0]; later(move |a| a.fly_restore(h, Some(uid))); }
            }
            _ => {}
        }
    }

    // ------------------------------------------------ input
    fn at(&self, x: f32) -> Option<usize> { self.items.iter().position(|i| i.hoverable() && !i.removing && (x - i.cx).abs() <= i.slot / 2.0) }
    pub fn input(&mut self, e: &Ev) {
        let s = self.win.scale; let hot = matches!(e, Ev::Down(..) | Ev::Up(..)) && self.ui.over_hot(match e { Ev::Down(_, _, x, _) | Ev::Up(_, _, x, _) => x / s, _ => 0.0 }, match e { Ev::Down(_, _, _, y) | Ev::Up(_, _, _, y) => y / s, _ => 0.0 });
        self.dirty |= self.ui.input(e, s, 0.0, 0.0); let (mx, my) = (self.ui.mx, self.ui.my);
        if cfg().snow {
            let c0 = self.win.dw() / 2.0;
            match *e {
                Ev::Down(_, 0, ..) if self.on_snow() => { let g = Self::edge(&self.shape()); if self.snow.grab(&g, c0, mx, my) { self.dirty = true; later(|a| a.preview_hide()); return; } }
                Ev::Move(..) if self.snow.holding() => { self.dirty = true; return; }
                Ev::Up(_, 0, ..) | Ev::Lost(_) if self.snow.holding() => { self.snow.release(); self.dirty = true; return; }
                Ev::Up(_, 1, ..) if self.on_snow() => { self.snow.smash(c0, mx, my); self.dirty = true; return; }
                // empty space beside a snowman is not the icon below it
                Ev::Down(..) | Ev::Up(_, 1 | 2, ..) if my < self.hover_top - 8.0 => return,
                _ => {}
            }
        }
        match *e {
            Ev::Down(_, 0, ..) => if let (Some(i), false) = (self.at(mx), hot) {
                let it = &mut self.items[i]; self.pressed = Some(it.uid);
                if it.is_app() || it.kind == K::Shelf { self.drag = Drag::Maybe(it.uid, mx, my); } if it.kind == K::Custom { self.drag = Drag::Maybe(it.uid, mx, my); (it.sx.to, it.sy.to) = (1.02, 0.96); } else { (it.sx.to, it.sy.to) = (1.14, 0.80); }
                later(|a| a.preview_hide());
            },
            Ev::Move(..) => match self.drag {
                Drag::Maybe(u, x, y) if self.ui.held && ((mx - x).abs() > 9.0 || (my - y).abs() > 14.0) => if self.idx(u).is_some_and(|i| self.items[i].kind == K::Shelf) { self.drag = Drag::No; self.pressed = None; if let Some(i) = self.idx(u) { let it = &mut self.items[i]; (it.sx.to, it.sy.to) = (1.0, 1.0); } later(|a| { let l = cfg().shelf.last().cloned().into_iter().collect(); a.drag_out(l) }); } else if self.idx(u).is_some_and(|i| self.items[i].is_app()) { self.drag = Drag::Sort(u); if let Some(i) = self.idx(u) { let it = &mut self.items[i]; (it.sx.to, it.sy.to) = (1.16, 1.16); } self.sort_step(u); } else { self.detach(u) },
                Drag::Sort(u) => self.sort_step(u),
                Drag::Out => { let c = cursor(); if let Some(n) = self.islands.iter().position(|i| i.ext) { self.islands[n].follow(c); self.island_over(n, c); } }
                _ => {}
            },
            Ev::Up(_, 0, ..) => {
                if let Drag::Sort(u) = self.drag { self.sort_end(u); return; }
                if self.drag == Drag::Out { self.drag = Drag::No; if let Some(n) = self.islands.iter().position(|i| i.ext) { self.islands[n].ext = false; self.island_drop(n, cursor()); } self.pressed = None; return; }
                self.drag = Drag::No; let over = self.at(mx).map(|i| self.items[i].uid); let Some(u) = self.pressed.take() else { return }; let Some(i) = self.idx(u) else { return };
                let it = &mut self.items[i]; (it.sx.to, it.sy.to) = (1.0, 1.0); it.sy.vel += 5.5; it.sx.vel -= 3.0; let x = it.cx; self.jelly.vel -= 0.9; let w = self.wave(); self.ripple(x, w);
                if over == Some(u) && !hot { self.activate(i); }
            }
            Ev::Lost(_) => { if let Drag::Sort(u) = self.drag { self.sort_end(u); } if self.drag == Drag::Out { self.drag = Drag::No; if let Some(n) = self.islands.iter().position(|i| i.ext) { self.islands[n].ext = false; self.island_drop(n, cursor()); } } if let Some(i) = self.pressed.take().and_then(|u| self.idx(u)) { self.items[i].sx.to = 1.0; self.items[i].sy.to = 1.0; } self.drag = Drag::No; }
            Ev::Up(_, 1, ..) => { if let Some(ty) = self.at(mx).filter(|i| self.items[*i].kind == K::Custom).map(|i| self.items[i].ty.clone()) { later(move |a| { a.preview_hide(); a.island_menu(ty) }); return; } if let Some(u) = self.at(mx).filter(|i| matches!(self.items[*i].kind, K::Folder | K::Shelf)).map(|i| self.items[i].uid) { later(move |a| { a.preview_hide(); a.folder_menu(u) }); return; } let u = self.at(mx).filter(|i| self.items[*i].kind == K::App).map(|i| self.items[i].uid); later(move |a| { a.preview_hide(); a.dock_menu(u) }); }
            Ev::Up(_, 2, ..) => if let Some(i) = self.at(mx) { match self.items[i].kind { K::App => self.launch(i), K::Vol => { cmd(Cmd::Mute); self.items[i].sx.vel += 4.0; } _ => {} } },
            Ev::Wheel(_, d) => if let Some(i) = self.at(mx).filter(|i| self.items[*i].kind == K::Vol && self.live.st.vol >= 0.0) { let v = (self.live.st.vol + d.signum() * 0.02).clamp(0.0, 1.0); self.live.st.vol = v; cmd(Cmd::Vol(v)); self.items[i].sy.vel += d.signum() as f64 * 1.5; },
            _ => {}
        }
    }
    /// The dragged icon follows the mouse; the ones it passes slide to the other side.
    fn sort_step(&mut self, u: u32) {
        let mx = self.ui.mx; self.dirty = true; let lone = self.idx(u).is_some_and(|i| self.items[i].kind == K::App && self.items[i].pin.is_some()); let z = |i: &Item| if lone && i.pin.is_some() { i.slot * 0.28 } else { 0.0 }; // the middle of an icon means "make a folder"
        for _ in 0..40 {
            let Some(i) = self.idx(u) else { return }; let (lo, hi) = if self.items[i].pin.is_some() { (self.find(K::Search).or(self.find(K::Start)).unwrap_or(0) + 1, self.sep1()) } else { (self.sep1() + 1, self.sep2()) };
            let w = self.items[i].slot as f64; let ok = |j: usize| !self.items[j].removing && self.items[j].kind != K::Gap; let right = (i + 1..hi).find(|j| ok(*j)).filter(|j| mx > self.items[*j].cx + z(&self.items[*j])); let left = (lo..i).rev().find(|j| ok(*j)).filter(|j| mx < self.items[*j].cx - z(&self.items[*j]));
            let Some(j) = right.or(left) else { return }; self.items[j].off.v += if j > i { w } else { -w }; self.items[j].sy.vel += 1.5; let it = self.items.remove(i); self.items.insert(j, it);
        }
    }
    fn sort_end(&mut self, u: u32) {
        self.drag = Drag::No; self.pressed = None; let to = self.items.iter().find(|i| i.merge).map(|i| i.uid); self.merge = None; for i in &mut self.items { if std::mem::take(&mut i.merge) { (i.sx.to, i.sy.to) = (1.0, 1.0); } } if let Some(z) = to { self.merge_into(u, z); later(|a| a.tracker.poke()); return; }
        if let Some(i) = self.idx(u) { let it = &mut self.items[i]; it.off.to = 0.0; (it.sx.to, it.sy.to) = (1.0, 1.0); it.sy.vel -= 3.0; it.sx.vel += 2.0; let x = it.cx; let w = self.wave(); self.ripple(x, w); } self.jelly.vel -= 0.6; self.save_order(); }
    /// Writes what is on screen back to the settings: order of pins and where the docked widgets sit between them.
    fn save_order(&mut self) {
        let pins: Vec<Pin> = self.items.iter().filter(|i| !i.removing).filter_map(|i| i.pin.clone()).collect(); if pins.len() == cfg().pins.len() { cfg().pins = pins; }
        let mut n = 0; let mut order = vec![]; for i in self.items.iter().filter(|i| !i.removing) { if i.pin.is_some() { n += 1; } else if i.kind == K::Custom { order.push(i.ty.clone()); if let Some(w) = wcfg(&i.ty) { w.dock_slot = n; } } }
        cfg().widgets.sort_by_key(|w| order.iter().position(|t| *t == w.r#type).unwrap_or(99)); cfg().save();
    }
    /// Tests only: keep a preview open without the mouse.
    pub fn hold_preview(&mut self, s: u64) { self.keep = Instant::now() + Duration::from_secs(s); }
    pub fn item_launch(&mut self, u: u32) { if let Some(i) = self.idx(u) { self.launch(i); } }

    // ------------------------------------------------ widgets: docked or floating
    pub fn sync_widgets(&mut self) {
        for w in cfg().widgets.clone() {
            let it = self.items.iter().position(|i| i.kind == K::Custom && i.ty == w.r#type && !i.removing); let isl = self.islands.iter().position(|i| i.ty == w.r#type && !i.closing);
            if !(w.enabled && w.docked) { if let Some(i) = it { self.items[i].vanish(); } } else if it.is_none() { let at = self.slot_index(w.dock_slot); self.add_custom(&w.r#type, at, true); }
            if !w.enabled || w.docked { if let Some(i) = isl { self.islands[i].close(); } } else if isl.is_none() { if let Some(i) = Island::new(&w.r#type, self.ph, self.scale()) { self.islands.push(i); let n = self.islands.len() - 1; self.place_island(n, &w); } }
        }
    }
    fn add_custom(&mut self, ty: &str, at: usize, pop: bool) -> usize { let mut it = self.item(K::Custom); it.ty = ty.into(); it.ww = wwidth(ty) + 12.0; it.appear.to = 1.0; if pop { it.sy.vel = 3.0; } let at = at.clamp(1, self.items.len()); self.items.insert(at, it); at }
    fn slot_index(&self, slot: i32) -> usize { let first = self.find(K::Search).unwrap_or(0) + 1; let mut n = 0; for i in first..self.items.len() { if self.items[i].key == "sep1" { return i; } if self.items[i].pin.is_some() && !self.items[i].removing { if n == slot { return i; } n += 1; } } self.sep1() }
    fn place_island(&mut self, n: usize, w: &WCfg) {
        let s = self.scale(); let r = self.mon.work; let i = &self.islands[n]; let (iw, ih) = (i.win.w, i.win.h); let p = (PAD * s) as i32; let (cw, ch) = (iw - 2 * p, ih - 2 * p);
        // positions are stored like before: DIP of the old window, whose shadow margin was 18
        let (x, y) = match (w.x, w.y) { (Some(x), Some(y)) => (((x + 18.0) * s as f64) as i32, ((y + 18.0) * s as f64) as i32), _ => { self.place_at = Some(Instant::now() + Duration::from_millis(800)); (-4000, 0) } };
        let f = mon_at(x, y).full; let (x, y) = if x == -4000 { self.free_spot(n, cw, ch) } else { (x.clamp(f.left, (f.right - cw).max(f.left)), y.clamp(f.top, (f.bottom - ch).max(f.top))) }; let _ = r; self.islands[n].win.place(x - p, y - p, iw, ih);
    }
    fn free_spot(&self, me: usize, w: i32, h: i32) -> (i32, i32) {
        let s = self.scale(); let r = self.mon.work; let tot: f32 = self.items.iter().filter(|i| !i.removing).map(|i| i.base_w(self.s)).sum::<f32>() + 2.0 * PADX; let ds = self.win.scale; let pl = self.win.x + ((self.win.dw() - tot) / 2.0 * ds) as i32; let p = (PAD * s) as i32; let g = (12.0 * s) as i32;
        let y0 = self.win.y + ((WH - INSET - self.ph) * ds) as i32; let (mut x, mut y) = (r.left + 2 * g, y0);
        for _ in 0..80 {
            let lim = if y == y0 { pl - g } else { r.right - g }; if x + w > lim { x = r.left + 2 * g; y -= h + g; if x + w > r.right { break; } continue; }
            let hit = self.islands.iter().enumerate().find(|(i, o)| *i != me && !o.closing && x < o.win.x + o.win.w - p && x + w > o.win.x + p && y < o.win.y + o.win.h - p && y + h > o.win.y + p); match hit { Some((_, o)) => x = o.win.x + o.win.w - p + g, None => break }
        }
        (x, y)
    }
    fn near(&self, c: (i32, i32)) -> Option<f32> { let s = self.win.scale; let (x, y) = ((c.0 - self.win.x) as f32 / s, (c.1 - self.win.y) as f32 / s); (x >= self.left - 50.0 && x <= self.left + self.pw + 50.0 && y >= self.top - 75.0 && y <= self.bot + 40.0).then_some(x) }
    fn island_over(&mut self, n: usize, c: (i32, i32)) {
        let gap = self.find(K::Gap); let w = wwidth(&self.islands[n].ty) + 12.0;
        if let Some(x) = self.near(c) {
            self.islands[n].magnet(true); let (first, last) = (self.find(K::Search).unwrap_or(0) + 1, self.sep1()); let mut to = last; for i in first..last { let it = &self.items[i]; if it.kind != K::Gap && !it.removing && x < it.cx { to = i; break; } }
            match gap { None => { let mut g = self.item(K::Gap); g.ww = w; g.appear.to = 1.0; self.items.insert(to, g); self.jelly.vel += 0.6; } Some(g) if to != g && to != g + 1 => { let it = self.items.remove(g); self.items.insert(if to > g { to - 1 } else { to }, it); } _ => {} }
        } else { self.islands[n].magnet(false); if let Some(g) = gap { self.items[g].vanish(); } }
        self.dirty = true;
    }
    fn island_drop(&mut self, n: usize, c: (i32, i32)) {
        let ty = self.islands[n].ty.clone(); let gap = self.find(K::Gap);
        if let (Some(g), Some(_)) = (gap, self.near(c)) {
            let ap = self.items[g].appear.v; self.items.remove(g); let slot = self.items[..g].iter().filter(|i| i.pin.is_some() && !i.removing).count() as i32; if let Some(w) = cfg().widgets.iter_mut().find(|w| w.r#type == ty) { w.docked = true; w.dock_slot = slot; }
            let i = self.add_custom(&ty, g, false); self.save_order(); let it = &mut self.items[i]; it.appear.v = ap; it.sx.vel = -4.0; it.sy.vel = 5.0; self.jelly.vel -= 1.1; let (x, w) = (self.left + self.pw / 2.0, self.wave()); self.ripple(x, w); self.islands[n].close();
        } else {
            if let Some(g) = gap { self.items[g].vanish(); } self.islands[n].magnet(false); self.islands[n].jelly(); let (s, w) = (self.scale() as f64, &self.islands[n].win); let p = PAD as f64; let (x, y) = (w.x as f64 / s + p - 18.0, w.y as f64 / s + p - 18.0);
            if let Some(w) = cfg().widgets.iter_mut().find(|w| w.r#type == ty) { w.docked = false; w.x = Some(x); w.y = Some(y); }
        }
        cfg().save(); self.bounds();
    }
    pub fn board(&self, toast: Rc4, up: bool) -> Snap {
        let s = self.scale(); let m = &self.mon; let ro = |r: Rc4| rc(r.x.round(), r.y.round(), r.w.round(), r.h.round()); let (ox, oy) = (m.full.left as f32 / s, m.full.top as f32 / s); let (wx, wy) = (self.win.x as f32 / s - ox, self.win.y as f32 / s - oy); let q = self.win.scale / s; let top = (WH - INSET - self.ph) * q;
        let (sw, sh) = ((m.full.right - m.full.left) as f32 / s, (m.full.bottom - m.full.top) as f32 / s); let bar = (m.work.bottom < m.full.bottom && !cfg().hide_windows_taskbar).then(|| { let y = m.work.bottom as f32 / s - oy; ro(rc(0.0, y, sw, sh - y)) });
        let mut w = vec![]; for (n, i) in WIDGETS.iter().enumerate() {
            if let Some(it) = self.items.iter().find(|x| x.kind == K::Custom && x.ty == i.ty && !x.removing) { w.push((n, ro(rc(wx + (it.cx - it.ww / 2.0 + 4.0) * q, wy + top + 6.0 * q, (it.ww - 8.0) * q, (self.ph - 12.0) * q)), true)); }
            else if let Some(l) = self.islands.iter().find(|x| x.ty == i.ty && !x.closing) { w.push((n, ro(rc(l.win.x as f32 / s + PAD - ox, l.win.y as f32 / s + PAD - oy, l.cw, l.ch)), false)); }
        }
        Snap { sw: sw.round(), sh: sh.round(), bar, dock: ro(rc(wx + self.left * q, wy + top, self.pw * q, self.ph * q)), w, toast: ro(toast), toast_up: up, isl: cfg().island.then(|| ro(crate::pill::Pill::spot())) }
    }
    /// Layout preview: put a widget at this spot (DIP from the monitor's corner). `drop` decides whether it lands in the dock.
    pub fn board_put(&mut self, ty: &str, x: f32, y: f32, drop: bool) {
        let s = self.scale(); let (ox, oy) = (self.mon.full.left as f32 / s, self.mon.full.top as f32 / s); let (cw, ph) = (wwidth(ty) + 12.0, self.ph); let Some(w) = wcfg(ty) else { return };
        if drop {
            let q = self.win.scale / s; let (dx, dy) = (((ox + x + cw / 2.0) - self.win.x as f32 / s) / q, ((oy + y + ph / 2.0) - self.win.y as f32 / s) / q); let over = dx > self.left - 30.0 && dx < self.left + self.pw + 30.0 && dy > self.bot - ph - 26.0;
            if over { let at = self.items.iter().filter(|i| i.pin.is_some() && !i.removing && i.cx < dx).count() as i32; let moved = !w.docked || !w.enabled || w.dock_slot != at; (w.enabled, w.docked, w.dock_slot) = (true, true, at); if moved { if let Some(i) = self.items.iter().position(|i| i.kind == K::Custom && i.ty == ty && !i.removing) { self.items.remove(i); } self.sync_widgets(); self.save_order(); } self.jelly.vel -= 0.8; self.bounds(); return; }
        }
        (w.enabled, w.docked, w.x, w.y) = (true, false, Some((ox + x - 18.0) as f64), Some((oy + y - 18.0) as f64)); let w = w.clone(); self.sync_widgets(); if let Some(n) = self.islands.iter().position(|i| i.ty == ty && !i.closing) { self.place_island(n, &w); if drop { self.islands[n].jelly(); } } if drop { cfg().save(); self.bounds(); }
    }
    fn detach(&mut self, u: u32) {
        let Some(i) = self.idx(u) else { return }; let it = self.items.remove(i); self.pressed = None; let mut g = self.item(K::Gap); g.ww = it.ww; g.appear.snap(1.0); self.items.insert(i, g);
        if let Some(w) = cfg().widgets.iter_mut().find(|w| w.r#type == it.ty) { w.docked = false; }
        if let Some(mut n) = Island::new(&it.ty, self.ph, self.scale()) { n.ext = true; n.grab = (n.win.w / 2, n.win.h / 2); n.follow(cursor()); self.islands.push(n); self.drag = Drag::Out; }
    }
    pub fn island_input(&mut self, n: usize, e: &Ev) {
        let i = &mut self.islands[n]; let s = i.win.scale; let hot = match e { Ev::Down(_, 0, x, y) => i.ui.over_hot(x / s - PAD, y / s - PAD), _ => false }; i.dirty |= i.ui.input(e, s, PAD, PAD);
        match *e {
            Ev::Down(_, 0, x, y) if !hot => { i.grab = (x as i32, y as i32); i.down = Some(cursor()); i.sx.to = 1.05; i.sy.to = 0.95; }
            Ev::Move(..) => if let Some(d) = i.down { let c = cursor(); if !i.dragging && ((c.0 - d.0).abs() > 4 || (c.1 - d.1).abs() > 4) { i.dragging = true; } if i.dragging { i.follow(c); self.island_over(n, c); } },
            Ev::Up(_, 0, ..) | Ev::Lost(_) => if i.down.take().is_some() { i.jelly(); if std::mem::take(&mut i.dragging) { self.island_drop(n, cursor()); } },
            Ev::Up(_, 1, ..) => { let ty = i.ty.clone(); later(move |a| a.island_menu(ty)); }
            _ => {}
        }
    }

    // ------------------------------------------------ previews
    pub fn preview_tick(&mut self, showing: Option<u32>, inside: bool) -> Option<Option<u32>> {
        let n = Instant::now(); let cand = self.hovered.filter(|u| self.hov && self.pressed.is_none() && cfg().show_previews && self.idx(*u).is_some_and(|i| self.items[i].kind == K::App && !self.items[i].wins.is_empty()));
        if self.dwell.map(|d| d.0) != cand { self.dwell = cand.map(|u| (u, n)); }
        if let Some((u, t)) = self.dwell { self.keep = n; let need = if showing.is_some() { 80 } else { 450 }; let e = t.elapsed().as_millis() as u64; if showing == Some(u) { return None; } if e >= need { return Some(Some(u)); } wake(need - e + 2); }
        else if showing.is_some() { if inside { self.keep = n; } wake(60); if Instant::now().saturating_duration_since(self.keep).as_millis() > 280 { return Some(None); } }
        None
    }

    // ------------------------------------------------ one frame
    pub fn tick(&mut self, preview_of: Option<u32>) -> bool {
        let now_i = Instant::now();
        if self.place_at.is_some_and(|t| now_i >= t) { self.place_at = None; for n in 0..self.islands.len() { let ty = self.islands[n].ty.clone(); if cfg().widgets.iter().any(|w| w.r#type == ty && w.x.is_none()) { let p = (PAD * self.scale()) as i32; let (w, h) = (self.islands[n].win.w, self.islands[n].win.h); let (x, y) = self.free_spot(n, w - 2 * p, h - 2 * p); self.islands[n].win.place(x - p, y - p, w, h); } } } else if self.place_at.is_some() { wake(100); }
        let has = |t: &str| cfg().widgets.iter().any(|w| w.enabled && w.r#type == t); if self.live.meter.tick(true, has("net")) && (has("sysmon") || has("net")) { self.dirty = true; for i in &mut self.islands { i.dirty = true; } }
        if self.due.due() { self.dirty = true; } let mut mv = false;
        for i in &mut self.islands { mv |= i.tick(&mut self.live); } self.islands.retain(|i| !(i.closing && i.op.v < 0.02));
        // clock: wakes exactly when the text changes
        let n = now(); let key = if cfg().show_seconds { n.wSecond + 100 } else { n.wMinute }; if self.minute.0 != key { self.minute = (key, if cfg().show_seconds { format!("{:02}:{:02}:{:02}", n.wHour, n.wMinute, n.wSecond) } else { format!("{:02}:{:02}", n.wHour, n.wMinute) }, date(Df::Short)); self.dirty = true; }
        wake(if cfg().show_seconds { 1003 - n.wMilliseconds as u64 } else { (60 - n.wSecond as u64) * 1000 - n.wMilliseconds as u64 + 5 });
        let bass = cfg().bass_react && pulse_active() && self.hide.v < 1.0 && (!cfg().bass_only_music || self.live.m.playing); let kick = take_kick() * cfg().bass_strength.clamp(0.0, 2.0);
        if kick > 0.05 && pulse_active() && self.hide.v < 1.0 && (!cfg().bass_only_music || self.live.m.playing) {
            for i in self.items.iter_mut().filter(|i| i.kind == K::Custom && wopt(&i.ty, "bounce")) { i.sy.vel += kick * 1.6; i.sx.vel -= kick * 0.8; } for i in self.islands.iter_mut().filter(|i| wopt(&i.ty, "bounce")) { i.kick(kick); }
        }
        if bass && kick > 0.05 { tally(5);
            let src = self.items.iter().position(|i| i.kind == K::Custom && i.ty == "media" && !i.removing).or_else(|| self.items.iter().position(|i| i.kind == K::App && !i.wins.is_empty() && i.name.to_lowercase().contains("spotify")));
            let x = src.map_or(self.left + self.pw / 2.0, |i| self.items[i].cx); if self.wave() > 0.0 { self.ripple(x, (0.3 + kick.min(2.0) as f32 * 0.6) * self.wave().min(1.4)); } self.jelly.vel += kick * 0.25; if let Some(i) = src.filter(|i| self.items[*i].kind == K::App) { self.items[i].sy.vel += kick * 1.6; self.items[i].sx.vel -= kick * 0.8; } self.dirty = true;
        }
        // out of sight (a fullscreen app): no drawing at all, whatever the theme animates
        if self.hide.to > 0.0 && (self.hide.v - self.hide.to).abs() < 2.0 { self.dirty = false; self.last = now_i; return mv; }
        let (wx, wy, sc, c0) = (self.win.x, self.win.y, self.win.scale, self.win.dw() / 2.0); if self.snow.idle(cfg().snow, || { let c = cursor(); ((c.0 - wx) as f32 / sc - c0, (c.1 - wy) as f32 / sc) }) { self.dirty = true; }
        if !self.dirty { self.last = now_i; return mv; }
        // a window is flying: leave the time to it
        if FLYING.load(std::sync::atomic::Ordering::Relaxed) && !self.hov && self.pressed.is_none() && self.last.elapsed().as_millis() < 600 { return true; }
        // ambient music waves run at ~30 fps: looks the same, half the work
        let el = now_i.duration_since(self.last).as_secs_f64(); if self.ambient && !self.hov && !self.snow.holding() && self.pressed.is_none() && el < 1.0 / 34.0 { return true; }
        self.last = now_i; self.dirty = false; let dt = el.clamp(0.002, 1.0 / 30.0); let mut du = std::mem::take(&mut self.due); let mut m = du.track(|| self.frame(dt, preview_of)); self.due = du; tally(2); if m { tally(3); } if self.ui.moving { tally(4); } m |= self.ui.moving; self.dirty |= m; self.dirty | mv
    }
    fn frame(&mut self, dt: f64, preview_of: Option<u32>) -> bool {
        if let Drag::Sort(u) = self.drag { self.merge_look(u); }
        let mut mv = self.rise.step(dt) | self.jelly.step(dt) | self.hide.step(dt); let (s, ph) = (self.s, self.ph); let c0 = self.win.dw() / 2.0; let sort = if let Drag::Sort(u) = self.drag { Some(u) } else { None }; let sig = s * 0.78; let maxm = cfg().magnification.clamp(1.0, 2.2) as f32; let (mx, my) = (self.ui.mx, self.ui.my);
        self.hov = self.ui.inside && mx >= self.left - 6.0 && mx <= self.left + self.pw + 6.0 && my >= self.hover_top - 6.0 && my <= self.bot + 8.0 && !self.snow.holding() && !self.on_snow(); let hov = self.hov; let now_i = Instant::now();
        let bt: f32 = 2.0 * PADX + self.items.iter().map(|i| i.base_w(s) * i.appear.f().max(0.0)).sum::<f32>(); let mut bx = c0 - bt / 2.0 + PADX; let hov_uid = self.hovered;
        for it in &mut self.items {
            if it.delay > 0.0 { it.delay -= dt; mv = true; if it.delay <= 0.0 { it.delay = 0.0; it.appear.to = 1.0; it.sy.vel += 2.5; } }
            let bw = it.base_w(s) * it.appear.f().max(0.0); let bc = bx + bw / 2.0; bx += bw;
            if it.is_icon() {
                let d = mx - bc; it.mag.to = if hov && !it.removing { 1.0 + (maxm - 1.0) as f64 * (-(d * d) / (2.0 * sig * sig)).exp() as f64 } else { 1.0 }; it.dot.to = if it.wins.is_empty() { 0.0 } else if it.active { 16.0 } else { 5.0 }; it.plate.to = it.active as u8 as f64;
                mv |= it.dot.step(dt) | it.hop.step(dt) | it.plate.step(dt);
                if let Some(l) = it.launch { if now_i < l { mv = true; it.next_hop -= dt; if it.next_hop <= 0.0 { it.hop.vel = -420.0; it.next_hop = 1.0; } } else { it.launch = None; } }
            } else if it.hoverable() { it.mag.to = if hov && hov_uid == Some(it.uid) && it.kind != K::Custom && it.kind != K::Clock { 1.12 } else { 1.0 }; }
            mv |= it.mag.step(dt) | it.sx.step(dt) | it.sy.step(dt) | it.appear.step(dt);
        }
        let tot: f32 = 2.0 * PADX + self.items.iter().map(|i| i.slot_w(s)).sum::<f32>(); let hgt = ph * self.jelly.f(); self.bot = WH - INSET + (self.rise.v + self.hide.v) as f32; self.top = self.bot - hgt; self.pw = tot.max(ph); self.left = c0 - self.pw / 2.0;
        // waves
        let on = hov && mx >= self.left && mx <= self.left + self.pw; let wk = self.wave(); if on && wk > 0.0 { if self.amp.v < 0.5 && self.amp.to == 0.0 { self.wx.snap(mx as f64); } self.wx.to = mx as f64; self.amp.to = (s * (maxm - 1.0).max(0.12) * 0.62 * wk) as f64; self.ww.to = 1.0; } else if let Some(x) = self.hold { if self.amp.v < 0.5 && self.amp.to == 0.0 { self.wx.snap(x as f64); } self.wx.to = x as f64; self.amp.to = 6.0; self.ww.to = 0.62; } else { self.amp.to = 0.0; self.ww.to = 1.6; }
        mv |= self.amp.step(dt) | self.wx.step(dt) | self.ww.step(dt); self.rip.retain_mut(|r| { r.t += dt as f32; r.t < 1.6 }); mv |= !self.rip.is_empty(); self.ambient = !self.rip.is_empty() && pulse_active();
        // layout
        let ib = self.bot - (ph - s) / 2.0 - 1.0; let my_ = self.top + hgt / 2.0; let mut x = self.left + PADX; let mut top = self.top; let mut h_new = None; let rip = &self.rip; let bot = self.bot;
        for it in &mut self.items {
            let w = it.slot_w(s); it.cx = x + w / 2.0; x += w; it.slot = w; if sort == Some(it.uid) { it.off.snap((mx.clamp(self.left + s * 0.6, self.left + self.pw - s * 0.6) - it.cx) as f64); } mv |= it.off.step(dt); it.cx += it.off.f(); let ap = it.appear.f().max(0.0);
            it.top = if it.is_icon() { ib - s * it.mag.f() * ap + it.hop.f().min(2.5) - if rip.is_empty() { 0.0 } else { Self::rlift(rip, s, it.cx) * 0.6 } } else { my_ - (ph - 14.0) / 2.0 }; top = top.min(it.top);
            if hov && it.hoverable() && !it.removing && (mx - it.cx).abs() <= w / 2.0 && my <= bot + 6.0 { h_new = Some(it.uid); }
        }
        self.hover_top = top;
        // highlight that slides between status icons
        let hi = h_new.and_then(|u| self.idx(u)); if let Some(i) = hi.filter(|i| matches!(self.items[*i].kind, K::Search | K::Tray | K::Net | K::Vol | K::Mic | K::Bat | K::Clock)) { let (cx, w) = (self.items[i].cx as f64, self.items[i].slot as f64 - 2.0); if self.hlo.v < 0.05 { self.hlx.snap(cx); self.hlw.snap(w); } (self.hlx.to, self.hlw.to, self.hlo.to) = (cx, w, 1.0); } else { self.hlo.to = 0.0; } mv |= self.hlx.step(dt) | self.hlw.step(dt) | self.hlo.step(dt);
        // name label
        if h_new != self.hovered { if let Some(i) = hi { self.items[i].sy.vel += 1.0; self.items[i].sx.vel -= 0.5; if self.hovered.is_some() { self.amp.vel += 30.0 * wk as f64; self.ww.vel -= 0.8; } if self.lo.v < 0.05 { let c = self.items[i].cx as f64; self.lx.snap(c); self.ls.snap(0.6); } mv = true; } self.hovered = h_new; }
        if let Some(i) = hi { self.label = self.label_of(i); }
        if let (Some(i), None, true) = (hi, self.pressed, preview_of.is_none() || preview_of != h_new) { self.lx.to = self.items[i].cx as f64; self.lo.to = 1.0; self.ls.to = 1.0; } else { self.lo.to = 0.0; self.ls.to = 0.75; } mv |= self.lx.step(dt) | self.lo.step(dt) | self.ls.step(dt);
        if cfg().snow || self.snow.any() { let g = Self::edge(&self.shape()); mv |= self.snow.step(cfg().snow, &g, c0, WH - INSET - ph, (mx, my), dt as f32); }
        self.draw(hi, ib, my_, hgt, dt); self.items.retain(|i| !(i.removing && i.appear.v <= 0.01 && i.appear.vel.abs() < 0.05)); mv
    }
    fn label_of(&self, i: usize) -> String {
        let s = &self.live.st;
        match self.items[i].kind {
            K::Shelf => t1("sh.label", cfg().shelf.len()), K::Start => t("hud.start").into(), K::Search => t("hud.search").into(), K::Tray => t("hud.tray").into(), K::Clock => date(Df::Long),
            K::Net => match s.net { Net::Eth => t("hud.ethernet").into(), Net::Wifi => s.ssid.clone(), Net::None => t("hud.noInternet").into() },
            K::Vol => if s.vol < 0.0 { t("hud.noAudio").into() } else { format!("{}{}", if s.muted { t("hud.muted").into() } else { t1("hud.volume", (s.vol * 100.0).round()) }, if s.dev.is_empty() { String::new() } else { format!("  ·  {}", s.dev) }) },
            K::Mic => format!("{}  ·  {}", t(if s.mic == Some(true) { "mic.off" } else { "mic.on" }), crate::guard::MIC),
            K::Bat => format!("{}{}", t1("hud.battery", s.pct), if s.chg { format!(" ({})", t("hud.charging")) } else { String::new() }) + &self.live.devs.iter().map(|d| format!("   ·   {} {}%", d.name, d.pct)).collect::<String>(),
            K::Custom => match self.items[i].ty.as_str() { "media" if self.live.m.on => format!("{} — {}", self.live.m.title, self.live.m.artist), "sysmon" => format!("RAM: {:.1} / {:.1} GB", self.live.meter.used, self.live.meter.total), "ai" => crate::layout::ai_label(&self.live.ai), "devs" if !self.live.devs.is_empty() => self.live.devs.iter().map(|d| format!("{}: {}%", d.name, d.pct)).collect::<Vec<_>>().join("   ·   "), "disk" => crate::extras::disk_label().unwrap_or_else(|| t("w.disk").into()), ty => crate::market::label(ty).unwrap_or_else(|| t(winfo(ty).title).into()) }, _ => self.items[i].name.clone(),
        }
    }
    fn draw(&mut self, hi: Option<usize>, ib: f32, my: f32, hgt: f32, dt: f64) {
        let sort = if let Drag::Sort(u) = self.drag { Some(u) } else { None }; let t = th(); let (l, tp, pw, b, s, ph) = (self.left, self.top, self.pw, self.bot, self.s, self.ph); let shape = self.shape(); let Some(geo) = path(&shape, true) else { return }; let drop_on = self.drop_on; let q = (cfg().corner_radius.max(0.0) as f32).min(hgt / 2.0); let pill = rc(l, tp, pw, hgt);
        let snow = self.snow.any().then(|| Self::edge(&shape)); let c0 = self.win.dw() / 2.0; let sn = &self.snow;
        if self.shape0.0 != shape || self.shape0.1 != t.blur { self.win.glass_path(&geo, if t.blur { 1.0 } else { 0.0 }); self.shape0 = (shape, t.blur); }
        let ripl = |x: f32| if self.rip.is_empty() { 0.0 } else { Self::rlift(&self.rip, s, x) }; let (items, ui, live) = (&self.items, &mut self.ui, &mut self.live); let (lo, lx, ls, label) = (self.lo.f(), self.lx.f(), self.ls.f(), &self.label); let (hlx, hlw, hlo) = (self.hlx.f(), self.hlw.f(), self.hlo.f().clamp(0.0, 1.0)); let minute = &self.minute;
        let lw = text_w(label, ts(12.5).semi()).min(pw.max(300.0) - 40.0) + 24.0; let ly = hi.map_or(tp, |i| items[i].top).min(tp) - 40.0; let lab = rc((lx - lw / 2.0).clamp(4.0, (self.win.dw() - lw - 4.0).max(4.0)), ly, lw, 30.0); let mut area = pill.grow(16.0);
        ui.begin(dt);
        self.win.draw(|c| {
            c.shadow(pill, q, 20.0, 5.0, 0.34, Some(&geo)); c.fill_path(&geo, tp - 6.0, b, &t.glass(0.0)); crate::fxbg::glass(c, rc(l, tp - 8.0, pw, hgt + 8.0), Sh::Path(&geo), 0.0);
            if let Some(g) = &snow { c.stroke_path(&geo, tp - 6.0, b, &t.edge(), 1.0); sn.layer(c, g); sn.balls(c, c0, t.accent); }
            // status icons sit together in one well
            let st: Vec<&Item> = items.iter().filter(|i| matches!(i.kind, K::Tray | K::Net | K::Vol | K::Mic | K::Bat) && i.appear.v > 0.02).collect();
            if let (Some(a), Some(z)) = (st.first(), st.last()) { let r = rc(a.cx - a.slot / 2.0 - 2.0, my - 17.0, z.cx + z.slot / 2.0 - a.cx + a.slot / 2.0 + 4.0, 34.0); c.rr(r, ri(17.0), t.well().a(t.well().a * a.appear.f().clamp(0.0, 1.0))); }
            if hlo > 0.002 { c.rr(rc(hlx - hlw / 2.0, my - 17.0, hlw, 34.0), ri(17.0), t.ov(0.09 * hlo)); }
            for it in items.iter().filter(|i| Some(i.uid) != sort).chain(items.iter().filter(|i| Some(i.uid) == sort)) {
                let ap = it.appear.f().max(0.0); let op = (ap * 1.4).min(1.0); let cx = it.cx;
                if it.is_icon() {
                    let k = it.mag.f() * ap; let st = ((it.hop.vel.abs() / 2600.0) as f32).min(0.14); let (kx, ky) = (k * it.sx.f() * (1.0 - st * 0.55), k * it.sy.f() * (1.0 + st)); let bt = ib + it.hop.f().min(2.5) - ripl(cx) * 0.6; let r = rc(cx - s / 2.0 * kx, bt - s * ky, s * kx, s * ky); area = rc(area.x, area.y.min(r.y - 8.0), area.w, 0.0); area.h = b + 14.0 - area.y;
                    let pl = it.plate.f().clamp(0.0, 1.2); if pl > 0.01 && it.is_app() { let g = 4.0 * pl; let y = my - ph / 2.0 + 5.0; let pr = rc(r.x - g, r.y.min(y + 2.0) - g + 1.0, r.w + 2.0 * g, 0.0); let pr = rc(pr.x, pr.y, pr.w, b - 5.0 - pr.y); c.rr_grad(pr, ri(11.0), &[(0.0, t.ov(0.13 * pl.min(1.0) * op)), (1.0, t.accent.a(0.20 * pl.min(1.0) * op))], false); }
                    if it.kind == K::Start { let (z, g) = (r.w * 0.29, r.w * 0.05); for (n, (ix, iy)) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].into_iter().enumerate() { let zz = rc(r.cx() + ix * (z + g) / 2.0 - z / 2.0, r.cy() + iy * (z * ky / kx.max(0.01) + g) / 2.0 - z / 2.0, z, z); c.rr(zz, z * 0.28, t.accent.mix(t.accent2, [0.0, 0.35, 0.35, 0.8][n]).a(op)); } }
                    else if it.kind == K::Folder {
                        let j = it.off2(); c.rr_grad(r, r.w * 0.27, &[(0.0, t.ov((0.20 + 0.14 * j) * op)), (1.0, t.ov((0.11 + 0.10 * j) * op))], false); c.stroke(r, r.w * 0.27, t.ov(0.20 * op).mix(t.accent, j), 1.0 + j); let z = r.w * 0.345; let g = r.w * 0.075; let zy = r.h * 0.345;
                        for (n, k) in it.kids.iter().take(4).enumerate() { let q = rc(r.cx() + if n % 2 == 0 { -z - g / 2.0 } else { g / 2.0 }, r.cy() + if it.kids.len() < 3 { -zy / 2.0 } else if n < 2 { -zy - g / 2.0 } else { g / 2.0 }, z, zy); if let Some(p) = icon(&k.icon, 96) { c.img(&p, q, op); } else { c.rr(q, z * 0.25, t.ov(0.16 * op)); } }
                    }
                    else if it.kind == K::Shelf {
                        let l = &cfg().shelf; let on = drop_on; c.rr(r, r.w * 0.27, t.accent.a(if on { 0.30 } else { 0.13 } * op)); c.stroke(r, r.w * 0.27, t.accent.a(if on { 0.95 } else { 0.40 } * op), if on { 1.8 } else { 1.0 });
                        if l.is_empty() { c.glyph("\u{E896}", r.cx(), r.cy(), r.w * 0.42, t.accent.a(op)); }
                        for (n, p) in l.iter().rev().take(2).enumerate().collect::<Vec<_>>().into_iter().rev() { let z = r.w * if n == 0 { 0.66 } else { 0.56 }; let d = n as f32 * r.w * 0.13; if let Some(p) = icon(&crate::grid::thumb(p), 96) { let k = z / p.w.max(p.h).max(1) as f32; let (w, h) = (p.w as f32 * k, p.h as f32 * k); c.img(&p, rc(r.cx() - w / 2.0 + d, r.cy() - h / 2.0 - d * 0.8, w, h), op * if n == 0 { 1.0 } else { 0.6 }); } }
                        if l.len() > 1 { let s = l.len().to_string(); let w = 14.0 + (s.len() as f32 - 1.0) * 6.0; let q = rc(r.r() - w * 0.72, r.y - 4.0, w, 15.0); c.rr(q, 7.5, t.accent.a(op)); c.text(&s, q, ts(10.0).bold().c(), t.on_accent.a(op)); }
                    }
                    else if let Some(p) = icon(&it.icon, 96) { if it.merge { let z = r.grow(5.0); c.rr(z, r.w * 0.30, t.accent.a(0.24 * op)); c.stroke(z, r.w * 0.30, t.accent.a(0.9 * op), 1.5); } c.img(&p, r, op); } else { c.rr(r.grow(-r.w * 0.08), s * 0.22, t.ov(0.12 * op)); c.text(&it.name.chars().next().unwrap_or(' ').to_uppercase().to_string(), r, ts(s * 0.44).semi().c(), t.sub); }
                    let d = it.dot.f().max(0.0); if d > 0.05 { let o = (d / 5.0).min(1.0) * ap.min(1.0); let col = if it.active { t.accent } else { t.text.a(0.55) }; if it.active { c.rr(rc(cx - d / 2.0 - 2.0, b - 6.5, d + 4.0, 7.0), 3.5, t.accent.a(0.22 * o)); } c.rr(rc(cx - d / 2.0, b - 4.5, d, 3.0), 1.5, col.a(col.a * o)); }
                    if it.attention { let z = s * 0.14; let (x, y) = (r.r() - z * 0.6, r.y + z * 0.6); c.circle(x, y, z + 1.6, t.bot); c.circle(x, y, z, RED); }
                    continue;
                }
                let k = it.mag.f() * ap.min(1.3); let ry = ripl(cx) * 0.45; if k < 0.02 { continue; } let g = rc(cx - it.ww / 2.0, my - ry - ph / 2.0, it.ww, ph);
                c.push(mmul(mscale(k * it.sx.f(), k * it.sy.f(), cx, my), mmove(0.0, -ry))); let (gy, st) = (my, &live.st); let col = t.text.a(op);
                match it.kind {
                    K::Sep => c.rr_grad(rc(cx - 0.5, my - ph / 2.0 + 14.0, 1.0, ph - 28.0), 0.5, &[(0.0, t.ov(0.02)), (0.5, t.ov(0.26)), (1.0, t.ov(0.02))], false),
                    K::Search => c.glyph("\u{E721}", cx, gy, 16.0, col), K::Tray => c.glyph("\u{E70E}", cx, gy, 13.0, col), K::Net => c.glyph(widgets::net_glyph(st), cx, gy, 16.0, if st.net == Net::None { t.faint } else { col }), K::Vol => c.glyph(widgets::vol_glyph(st), cx, gy, 16.0, col), K::Bat => widgets::bat_icon(c, cx, gy, st),
                    K::Mic => { let off = st.mic == Some(true); let k = ui.anim(id("micx", 0), off as u8 as f32, 420.0, 26.0).clamp(0.0, 1.0); if k > 0.01 { c.circle(cx, gy, 13.0 * k, RED.a(0.92 * op)); } c.glyph(if off { "\u{F781}" } else { "\u{E720}" }, cx, gy, 15.0, col.mix(WHITE.a(op), k)); }
                    K::Clock => if cfg().show_date { c.text(&minute.1, rc(g.x, my - 18.0, g.w, 19.0), ts(15.0).semi().disp().c(), col); c.text(&minute.2, rc(g.x, my + 1.0, g.w, 15.0), ts(11.0).c(), t.sub); } else { c.text(&minute.1, g, ts(17.0).semi().disp().c(), col); },
                    K::Gap => { let r = rc(g.x + 4.0, my - ph / 2.0 + 7.0, g.w - 8.0, ph - 14.0); c.rr(r, ri(12.0), t.accent.a(0.14)); c.stroke(r, ri(12.0), t.accent.a(0.65), 1.5); }
                    _ => { let r = rc(g.x + 4.0, my - (ph - 12.0) / 2.0, g.w - 8.0, ph - 12.0); c.rr(r, ri(11.0), t.well()); if it.ty == "media" { if let Some(a) = &live.m.art { c.rr_grad(r, ri(11.0), &[(0.0, a.avg.a(0.34)), (0.75, a.avg.a(0.0))], true); } } c.stroke(r, ri(11.0), t.ov(0.05), 1.0); widgets::draw(&it.ty, c, ui, r, live); }
                }
                c.pop();
            }
            if snow.is_none() { c.stroke_path(&geo, tp - 6.0, b, &t.edge(), 1.0); }
            if lo > 0.01 && !label.is_empty() {
                let r = lab; let o = lo.clamp(0.0, 1.0); c.push(mscale(ls, ls, r.cx(), r.b())); for i in 0..5 { c.rr(r.grow(i as f32 * 1.6), ri(10.0) + i as f32, rgba(0, 0, 0, 0.05 * o)); }
                c.rr(r, ri(10.0), t.top.mix(if t.light { WHITE } else { t.bot }, 0.4).a(0.97 * o)); c.stroke(r, ri(10.0), t.ov(0.14 * o), 1.0); c.text(label, rc(r.x + 8.0, r.y - 0.5, r.w - 16.0, r.h), ts(12.5).semi().c(), t.text.a(o)); c.pop();
                area = rc(area.x, area.y.min(r.y - 8.0), area.w, 0.0); area.h = b + 14.0 - area.y;
            }
        });
        ui.end(); let base = if hi.is_some() || self.hov { area } else { rc(area.x + 10.0, area.y + 8.0, area.w - 20.0, area.h - 8.0) };
        self.win.hit_areas(base, &snow.map(|g| self.snow.rects(&g, c0)).unwrap_or_default());
        if self.ui.inside && (self.snow.holding() || self.on_snow()) { CURSOR.store(1, std::sync::atomic::Ordering::Relaxed); }
    }
    pub fn popped(&mut self) { self.jelly.vel += 0.8; if let Some(i) = self.find(K::Clock) { self.items[i].sy.vel += 3.0; let (x, w) = (self.items[i].cx, self.wave()); self.ripple(x, w); } self.dirty = true; }
    pub fn nudge_start(&mut self) { self.jelly.vel += 0.7; if let Some(i) = self.find(K::Start) { self.items[i].sy.vel += 4.0; self.items[i].sx.vel -= 2.0; } self.dirty = true; }
}

// ================================================================ a floating widget
pub struct Island { pub win: Win, pub ui: Ui, pub ty: String, ch: f32, cw: f32, sx: Spring, sy: Spring, pub op: Spring, pub closing: bool, pub hidden: bool, pub dirty: bool, pub ext: bool, grab: (i32, i32), down: Option<(i32, i32)>, dragging: bool, mag: bool, last: Instant, due: Due, rip: Vec<Ripple> }
impl Island {
    fn new(ty: &str, ph: f32, s: f32) -> Option<Island> {
        let cw = wwidth(ty) + 12.0; let p = 2.0 * PAD; let win = Win::new("Mistral Shell Widget", -4000, 0, ((cw + p) * s).round() as i32, ((ph + p) * s).round() as i32, s, WinOpts::default()).ok()?; let sp = || { let mut k = Spring::new(0.6, 420.0, 17.0); k.to = 1.0; k }; let mut op = Spring::new(0.0, 420.0, 40.0); op.to = 1.0;
        win.opacity(0.0); win.hit_area(rc(PAD, PAD, cw, ph)); win.show(false); Some(Island { win, ui: Ui::default(), ty: ty.into(), ch: ph, cw, sx: sp(), sy: sp(), op, closing: false, hidden: false, dirty: true, ext: false, grab: (0, 0), down: None, dragging: false, mag: false, last: Instant::now(), due: Due::default(), rip: vec![] })
    }
    /// Options can change the width.
    fn fit(&mut self, ph: f32) { let cw = wwidth(&self.ty) + 12.0; if cw != self.cw || ph != self.ch { (self.cw, self.ch) = (cw, ph); let (s, p) = (self.win.scale, 2.0 * PAD); let (x, y) = (self.win.x, self.win.y); self.win.place(x, y, ((cw + p) * s).round() as i32, ((ph + p) * s).round() as i32); self.win.hit_area(rc(PAD, PAD, cw, ph)); self.sx.vel += 1.5; } self.dirty = true; }
    fn kick(&mut self, k: f64) { self.sy.vel += k * 1.5; self.sx.vel -= k * 0.7; if self.rip.len() >= 6 { self.rip.remove(0); } let x = if self.ty == "media" { self.ch / 2.0 } else { self.cw / 2.0 }; self.rip.push(Ripple { x, t: 0.0, a: (0.3 + k.min(2.0) as f32 * 0.6) * cfg().wave_strength.clamp(0.0, 1.4) as f32 }); self.dirty = true; }
    pub fn close(&mut self) { self.closing = true; self.sx.to = 0.7; self.sy.to = 0.7; self.dirty = true; }
    fn follow(&mut self, c: (i32, i32)) { let (w, h) = (self.win.w, self.win.h); self.win.place(c.0 - self.grab.0, c.1 - self.grab.1, w, h); }
    fn magnet(&mut self, on: bool) { if on != self.mag { self.mag = on; let k = if on { 0.88 } else { 1.0 }; self.sx.to = k; self.sy.to = k; self.dirty = true; } }
    fn jelly(&mut self) { self.sx.to = 1.0; self.sy.to = 1.0; self.sx.vel -= 3.0; self.sy.vel += 3.0; self.dirty = true; }
    fn tick(&mut self, lv: &mut Live) -> bool {
        if self.due.due() { self.dirty = true; }
        if self.ty == "viz" && pulse_active() { self.dirty = true; } if !self.dirty { return false; } if self.hidden && self.op.v < 0.01 { self.dirty = false; return false; }
        // music waves at ~30 fps, like the dock
        if !self.rip.is_empty() && !self.ui.inside && !self.dragging && self.last.elapsed().as_secs_f64() < 1.0 / 34.0 { return true; }
        let dt = self.last.elapsed().as_secs_f64().clamp(0.002, 1.0 / 30.0); self.last = Instant::now(); self.dirty = false; self.op.to = if self.closing || self.hidden { 0.0 } else if self.mag { 0.6 } else { 1.0 };
        let mut mv = self.sx.step(dt) | self.sy.step(dt) | self.op.step(dt); self.rip.retain_mut(|r| { r.t += dt as f32; r.t < 1.6 }); mv |= !self.rip.is_empty(); let o = self.op.f().clamp(0.0, 1.0); self.win.opacity(o); if (o > 0.01) != self.win.shown.get() && !self.closing { if o > 0.01 { self.win.show(false) } else { self.win.hide() } }
        let (kx, ky) = (self.sx.f(), self.sy.f()); let (w, h) = (self.cw, self.ch); let q = rad(24.0).min(h / 2.0); let t = th(); let wave = (!self.rip.is_empty()).then(|| Dock::wavy(0.0, w, 0.0, h, q.max(0.01), false, |x| Dock::rlift(&self.rip, 42.0, x))); let geo = wave.as_ref().and_then(|v| path(v, true)); if let Some(g) = wave.as_ref().and_then(|v| path(&v.iter().map(|p| (PAD + w / 2.0 + (p.0 - w / 2.0) * kx, PAD + h / 2.0 + (p.1 - h / 2.0) * ky)).collect::<Vec<_>>(), true)) { self.win.glass_path(&g, if t.blur { 1.0 } else { 0.0 }); } else { self.win.glass_rect(rc(PAD + w / 2.0 * (1.0 - kx), PAD + h / 2.0 * (1.0 - ky), w * kx, h * ky), q, if t.blur { 1.0 } else { 0.0 }); }
        let (ui, ty) = (&mut self.ui, &self.ty); ui.begin(dt); let r = rc(0.0, 0.0, w, h);
        let win = &self.win; self.due.track(|| win.draw(|c| { c.push(mmul(mscale(kx, ky, w / 2.0, h / 2.0), mmove(PAD, PAD))); let sh = match &geo { Some(g) => { c.shadow(r, q, 18.0, 5.0, 0.32, Some(g)); c.fill_path(g, -4.0, h, &t.glass(0.0)); Sh::Path(g) } None => { c.shadow(r, q, 18.0, 5.0, 0.32, None); c.rr_grad(r, q, &t.glass(0.0), false); Sh::Rr(r, q) } }; crate::fxbg::glass(c, rc(0.0, if geo.is_some() { -8.0 } else { 0.0 }, w, if geo.is_some() { h + 8.0 } else { h }), sh, 0.0); if ty == "media" { if let Some(a) = &lv.m.art { c.rr_grad(r, q, &[(0.0, a.avg.a(0.30)), (0.75, a.avg.a(0.0))], true); } } widgets::draw(ty, c, ui, rc(6.0, 6.0, w - 12.0, h - 12.0), lv); match &geo { Some(g) => c.stroke_path(g, -4.0, h, &t.edge(), 1.0), None => c.stroke_grad(r, q, &t.edge(), 1.0) } c.pop(); }));
        ui.end(); if ui.inside && !ui.over_hot(ui.mx, ui.my) { CURSOR.store(3, std::sync::atomic::Ordering::Relaxed); } self.dirty = mv | ui.moving; self.dirty
    }
}
