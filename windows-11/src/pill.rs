//! The dynamic island: a small dark pill at the top of the screen. It appears when there is something to show, grows for news and opens into a player.
use crate::base::*;
use crate::gfx::*;
use crate::live::*;
use crate::ui::*;
use crate::widgets::Live;
use std::time::{Duration, Instant};

const PW: f32 = 470.0; const PH: f32 = 336.0; const TOP: f32 = 7.0; const M: f32 = 22.0;
pub type Act = Option<Box<dyn FnOnce(&mut crate::App)>>;
/// Something that shows up for a few seconds.
pub struct Flash { pub key: &'static str, pub glyph: &'static str, pub col: Option<Col>, pub title: String, pub body: String, pub bar: Option<f32>, pub logo: Option<Pic>, pub secs: f32, pub act: Act }
impl Flash { pub fn new(key: &'static str, glyph: &'static str, title: &str, body: &str) -> Flash { Flash { key, glyph, col: None, title: title.into(), body: body.into(), bar: None, logo: None, secs: 2.6, act: None } } }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Md { Hid, Small, Flash, Open, Drop }
pub struct Pill {
    pub win: Win, pub ui: Ui, w: Spring, h: Spring, vis: Spring, open: bool, out: Option<Instant>, flash: Option<(Flash, Instant)>, md: Md, pub dirty: bool, last: Instant, due: Due, bars: [f32; 5],
    line: (usize, String), quiet: Option<Instant>, ver: u32, down: Option<((i32, i32), f64, bool)>, keep: Option<Instant>, mon: (i32, i32, i32), offer: Option<Instant>, near: bool, scr: Spring,
}
/// The user's size of the island, 1 = normal.
pub fn size() -> f32 { (cfg().isl_size / 100.0).clamp(0.6, 1.6) as f32 }
impl Drop for Pill { fn drop(&mut self) { crate::grid::refuse(self.win.hwnd); } }
/// A picture inside a box, not stretched.
fn fit(c: &Cv, p: &Pic, b: Rc4, op: f32) { let k = b.w / p.w.max(p.h).max(1) as f32; let (w, h) = (p.w as f32 * k, p.h as f32 * k); c.img(p, rc(b.cx() - w / 2.0, b.cy() - h / 2.0, w, h), op); }
impl Pill {
    pub fn new() -> Option<Pill> {
        let m = target_mon(); let s = m.scale * size(); let win = Win::new("Mistral Shell Island", m.full.left, m.full.top, ((PW + 2.0 * M) * s) as i32, (PH * s) as i32, s, WinOpts::default()).map_err(|e| log(&format!("island: {e}"))).ok()?; win.opacity(0.0);
        let sp = |v: f64| Spring::new(v, 300.0, 24.0); let mut p = Pill { win, ui: Ui::default(), w: sp(90.0), h: sp(30.0), vis: Spring::new(0.0, 260.0, 24.0), open: false, out: None, flash: None, md: Md::Hid, dirty: true, last: Instant::now(), due: Due::default(), bars: [0.0; 5], line: (usize::MAX, String::new()), quiet: None, ver: 0, down: None, keep: None, mon: (0, 0, 0), offer: None, near: false, scr: crate::panels::sspring() }; crate::grid::accept(p.win.hwnd, true); p.bounds(); Some(p)
    }
    pub fn bounds(&mut self) {
        let m = target_mon(); let s = m.scale * size(); self.win.scale = s; let w = ((PW + 2.0 * M) * s) as i32; let mw = m.full.right - m.full.left; self.mon = (m.full.left, m.full.top, mw);
        let x = m.full.left + ((mw - w) as f64 * cfg().isl_x.clamp(0.0, 1.0)) as i32; self.win.place(x, m.full.top, w, (PH * s) as i32); self.dirty = true;
    }
    /// Where the closed pill sits (DIP from the monitor's corner), for the layout preview.
    pub fn spot() -> Rc4 { let m = target_mon(); let sw = (m.full.right - m.full.left) as f32 / m.scale; let z = size(); let (w, full) = (190.0 * z, (PW + 2.0 * M) * z); let c = full / 2.0 + (sw - full) * cfg().isl_x.clamp(0.0, 1.0) as f32; rc(c - w / 2.0, TOP * z, w, 34.0 * z) }
    pub fn set_spot(cx: f32) { let m = target_mon(); let sw = (m.full.right - m.full.left) as f32 / m.scale; let full = (PW + 2.0 * M) * size(); let v = ((cx - full / 2.0) / (sw - full)).clamp(0.0, 1.0) as f64; cfg().isl_x = if (v - 0.5).abs() < 0.03 { 0.5 } else { v }; }
    pub fn show(&mut self, f: Flash) { let t = Instant::now() + Duration::from_millis((f.secs * 1000.0) as u64); if self.flash.as_ref().is_some_and(|o| o.0.key == f.key) { self.ui.kick(id("flk", 0), 3.0); } else { self.ui.start_anim(id("flk", 0), 0.7, 1.0, 420.0, 15.0); } self.flash = Some((f, t)); self.dirty = true; }
    /// Files are held above the island (or were let go / taken away).
    pub fn offer(&mut self, on: bool) { self.near = on; self.offer = None; self.w.vel += 80.0; self.dirty = true; }
    /// Someone started dragging something somewhere: come out and offer a place for it.
    pub fn lure(&mut self) { if cfg().isl_files { self.offer = Some(Instant::now()); self.dirty = true; } }
    /// Tests: keep it open without the mouse.
    pub fn hold(&mut self, s: u64) { self.open = true; self.keep = Some(Instant::now() + Duration::from_secs(s)); self.dirty = true; }
    pub fn input(&mut self, e: &Ev) {
        let s = self.win.scale; let hot = match e { Ev::Down(_, 0, x, y) | Ev::Up(_, 0, x, y) => self.ui.over_hot(x / s, y / s), _ => false }; self.dirty |= self.ui.input(e, s, 0.0, 0.0);
        match e {
            Ev::Down(_, 0, ..) if !hot => self.down = Some((cursor(), cfg().isl_x, false)),
            Ev::Move(..) => if let Some((c0, x0, mv)) = &mut self.down { let d = cursor().0 - c0.0; if *mv || d.abs() > 7 { *mv = true; let v = (*x0 + d as f64 / (self.mon.2 - self.win.w).max(1) as f64).clamp(0.0, 1.0); cfg().isl_x = if (v - 0.5).abs() < 0.03 { 0.5 } else { v }; self.bounds(); } },
            Ev::Up(_, 0, ..) => if let Some((_, _, mv)) = self.down.take() { if mv { cfg().save(); } else { self.click(); } },
            Ev::Up(_, 1, ..) => later(|a| a.pill_menu()), Ev::Lost(_) => self.down = None, _ => {}
        }
    }
    fn click(&mut self) {
        if self.md == Md::Flash { if let Some((f, t)) = &mut self.flash { *t = Instant::now(); if let Some(a) = f.act.take() { later(a); return; } } }
        self.open = !self.open; self.out = None; self.w.vel += 60.0; self.dirty = true;
    }
    pub fn tick(&mut self, lv: &mut Live, hidden: bool) -> bool {
        let n = Instant::now(); if self.due.due() { self.dirty = true; } let c = cfg();
        // what is worth showing
        if let Some((_, t)) = &self.flash { if n < *t { wake((*t - n).as_millis() as u64 + 1); } }
        let flash = self.flash.as_ref().is_some_and(|f| n < f.1); let timer = lv.ends.is_some();
        if lv.m.on && lv.m.playing { self.quiet = None; } else if self.quiet.is_none() { self.quiet = Some(n); } let left = self.quiet.map(|q| 12.0 - q.elapsed().as_secs_f32()); if let Some(l) = left.filter(|l| *l > 0.0) { wake((l * 1000.0) as u64 + 5); } let music = c.isl_music && lv.m.on && left.is_none_or(|l| l > 0.0);
        let files = c.isl_files && !c.shelf.is_empty();
        if self.offer.is_some() { if unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(1) } < 0 { wake(120); } else { self.offer = None; self.dirty = true; } }
        if self.open { let stay = self.ui.inside || self.keep.is_some_and(|k| n < k); if stay { self.out = None; if !self.ui.inside { wake(300); } } else { let o = *self.out.get_or_insert(n + Duration::from_millis(800)); if n >= o { self.open = false; self.out = None; self.dirty = true; } else { wake((o - n).as_millis() as u64 + 1); } } if !lv.m.on && !files { self.open = false; } }
        let md = if hidden || !c.island { Md::Hid } else if self.near || self.offer.is_some() { Md::Drop } else if self.open { Md::Open } else if flash { Md::Flash } else if music || timer || files { Md::Small } else { Md::Hid }; if md != self.md { self.md = md; self.dirty = true; if md != Md::Hid { self.w.vel += 40.0; } }
        if self.vis.v < 0.01 && md == Md::Hid { if self.win.shown.get() { self.win.hide(); } self.dirty = false; self.last = n; return false; }
        // new song: the cover hops, the title shows for a moment
        if lv.m.ver != self.ver { self.ver = lv.m.ver; self.ui.start_anim(id("pcov", 0), 0.6, 1.0, 300.0, 13.0); self.dirty = true; }
        if !self.dirty { self.last = n; return false; }
        let dt = n.duration_since(self.last).as_secs_f64().clamp(0.002, 1.0 / 30.0); self.last = n; self.dirty = false; let mut mv = false;
        // lyrics
        let show_ly = c.isl_lyrics && !lv.ly.lines.is_empty(); let cur = if show_ly { self.due.track(|| lv.ly.now(&lv.m).map(|x| (x.0, x.1.to_string()))) } else { None }; let ly_due = std::mem::take(&mut self.due);
        if let Some(l) = &cur { if *l != self.line { self.line = l.clone(); self.ui.start_anim(id("plin", 0), 13.0, 0.0, 240.0, 22.0); } } let lt = ts(12.5).semi();
        // size
        let fname = if files { let s = &c.shelf; if s.len() == 1 { crate::grid::base(&s[0]) } else { t1("sh.files", s.len()) } } else { String::new() };
        let hov = self.ui.inside as u8 as f32; let (tw, th_) = match md {
            Md::Open => (410.0, if lv.m.on { if show_ly { 206.0 } else { 122.0 } } else { 0.0 } + if files { 100.0 } else { 0.0 }),
            Md::Drop => if self.near { (250.0, 74.0) } else { (212.0, 46.0) },
            Md::Flash => { let f = &self.flash.as_ref().unwrap().0; if f.bar.is_some() { (236.0, 38.0) } else { let w = text_w(&f.title, ts(13.0).semi()).max(text_w(&f.body, ts(11.5))); ((w + 78.0).clamp(150.0, 410.0), if f.body.is_empty() { 38.0 } else { 54.0 }) } }
            Md::Small => { let text = if music { cur.as_ref().map_or(0.0, |l| text_w(&l.1, lt).min(320.0) + 12.0) } else { 0.0 }; let w = if music { 86.0 + text } else { 14.0 } + if timer { 62.0 } else { 0.0 } + if files { if music || timer { 34.0 } else { 36.0 + text_w(&fname, ts(12.0)).min(170.0) } } else { 0.0 }; (w + 8.0 * hov, 32.0 + 3.0 * hov) }
            Md::Hid => (70.0, 26.0),
        };
        self.w.to = tw as f64; self.h.to = th_ as f64; self.vis.to = (md != Md::Hid) as u8 as f64; mv |= self.w.step(dt) | self.h.step(dt) | self.vis.step(dt); let v = self.vis.f(); if !self.win.shown.get() { self.win.show(false); }
        let (w, h) = (self.w.f().clamp(20.0, PW), self.h.f().clamp(20.0, PH - TOP - 20.0)); let r = rc(M + (PW - w) / 2.0, TOP - (1.0 - v) * (h + 16.0), w, h); let q = (h / 2.0).min(26.0); self.win.opacity((v * 1.6).clamp(0.0, 1.0));
        // bars move at ~24 fps: looks the same, costs a third
        let dance = !FLYING.load(std::sync::atomic::Ordering::Relaxed) && music && lv.m.playing && md != Md::Flash; if dance { let b = if pulse_active() { bands() } else { [0.0; 8] }; for (i, k) in [1, 0, 2, 3, 5].into_iter().enumerate() { let to = b[k]; self.bars[i] += (to - self.bars[i]) * if to > self.bars[i] { 0.62 } else { 0.24 }; } } else { for b in &mut self.bars { *b *= 0.7; } }
        let Pill { win, ui, due, flash: fl, bars, line, scr, near, .. } = self; let near = *near; ui.begin(dt); let t = th(); let acc = if t.accent.luma() < 0.35 { t.accent.tone(0.6) } else { t.accent }; let ink = |a: f32| WHITE.a(a);
        let al: Vec<(Md, f32)> = [Md::Small, Md::Flash, Md::Open, Md::Drop].into_iter().enumerate().map(|(i, m)| (m, ui.anim(id("pmd", i), (m == md) as u8 as f32, 420.0, 42.0).clamp(0.0, 1.0))).collect(); let pop = ui.anim(id("pcov", 0), 1.0, 300.0, 13.0); let slide = ui.anim(id("plin", 0), 0.0, 240.0, 22.0); let fk = ui.anim(id("flk", 0), 1.0, 420.0, 15.0);
        due.track(|| win.draw(|c| { if dance { wake(if LOAD.load(std::sync::atomic::Ordering::Relaxed) > 80 { 84 } else { 42 }); }
            for i in 0..6 { c.rr(r.grow(i as f32 * 1.7), q + i as f32 * 1.7, rgba(0, 0, 0, 0.05)); }
            c.rr_grad(r, q, &[(0.0, t.bot.mix(rgba(0, 0, 0, 1.0), 0.72).a(0.975)), (1.0, t.bot.mix(t.top, 0.25).mix(rgba(0, 0, 0, 1.0), 0.60).a(0.975))], false); c.stroke(r, q, ink(0.13), 1.0); c.clip(r.grow(-1.0));
            let cover = |c: &Cv, a: Rc4, q: f32| squish(c, a, pop, || match &lv.m.art { Some(p) => c.img_round(p, a, q, 1.0), None => { c.rr_diag(a, q, t.accent, t.accent2); c.glyph("\u{E8D6}", a.cx(), a.cy(), a.h * 0.45, t.on_accent); } });
            let bar5 = |c: &Cv, x: f32, cy: f32, hh: f32| for (i, b) in bars.iter().enumerate() { let z = 3.0 + b.clamp(0.0, 1.0) * (hh - 3.0); c.rr(rc(x + i as f32 * 4.4, cy - z / 2.0, 2.8, z), 1.4, acc); };
            for (m, a) in al { if a < 0.01 { continue; } if a < 1.0 { c.layer(a); }
                match m {
                    Md::Small => {
                        let cy = r.cy(); let mut end = r.r() - 12.0;
                        if files { let l = &cfg().shelf; let z = rc(if music || timer { end - 22.0 } else { r.x + 8.0 }, cy - 11.0, 22.0, 22.0); if let Some(p) = l.last().and_then(|f| crate::sys::icon(&crate::grid::thumb(f), 96)) { fit(c, &p, z, 1.0); } else { c.glyph("\u{E8A5}", z.cx(), z.cy(), 14.0, ink(0.8)); }
                            if music || timer { if l.len() > 1 { let b = rc(z.r() - 10.0, z.y - 3.0, 14.0, 13.0); c.rr(b, 6.5, acc); c.text(&l.len().to_string(), b, ts(9.0).bold().c(), if acc.luma() > 0.55 { rgba(16, 16, 20, 1.0) } else { WHITE }); } end -= 34.0; } else { c.text(&fname, rc(z.r() + 8.0, r.y, r.r() - z.r() - 18.0, r.h), ts(12.0).semi(), ink(0.95)); } }
                        if let Some(e) = lv.ends { let s = e.saturating_duration_since(n).as_secs_f32().ceil() as u64; c.arc(end - 49.0, cy, 7.0, e.saturating_duration_since(n).as_secs_f32() / (lv.mins as f32 * 60.0), rgba(255, 170, 60, 1.0), 2.4); c.text(&format!("{:02}:{:02}", s / 60, s % 60), rc(end - 38.0, r.y, 40.0, r.h), ts(12.5).semi().r(), rgba(255, 184, 92, 1.0)); end -= 64.0; wake(500); }
                        if music { cover(c, rc(r.x + 5.0, r.y + 5.0, r.h - 10.0, r.h - 10.0), 6.0 + (r.h - 32.0)); bar5(c, end - 21.0, cy, 15.0); if cur.is_some() { let b = rc(r.x + r.h + 4.0, r.y, end - 30.0 - r.x - r.h - 4.0, r.h); c.text(&line.1, rc(b.x, b.y + slide, b.w, b.h), lt.c(), ink(0.95 * (1.0 - slide.abs() / 14.0).clamp(0.0, 1.0))); } }
                    }
                    Md::Flash => if let Some((f, _)) = fl {
                        let i = rc(r.x + 7.0, r.cy() - 12.0, 24.0, 24.0); let big = !f.body.is_empty(); let i = if big { rc(r.x + 10.0, r.cy() - 17.0, 34.0, 34.0) } else { i }; let col = f.col.unwrap_or(acc);
                        squish(c, i, fk, || match &f.logo { Some(p) => c.img_round(p, i, 9.0, 1.0), None => { c.circle(i.cx(), i.cy(), i.w / 2.0, col.a(0.22)); c.glyph(f.glyph, i.cx(), i.cy(), i.w * 0.54, col); } }); let x = i.r() + 10.0;
                        if let Some(v) = f.bar { let b = rc(x, r.cy() - 3.0, r.r() - x - 52.0, 6.0); let k = ui.anim(id("flb", 0), v, 700.0, 50.0).clamp(0.0, 1.0); c.rr(b, 3.0, ink(0.18)); c.rr(rc(b.x, b.y, b.w * k, b.h), 3.0, col); c.text(&f.title, rc(r.r() - 48.0, r.y, 36.0, r.h), ts(12.5).semi().r(), ink(0.95)); }
                        else { let w = r.r() - x - 14.0; if big { c.text(&f.title, rc(x, r.cy() - 18.0, w, 18.0), ts(13.0).semi(), ink(1.0)); c.text(&f.body, rc(x, r.cy(), w, 16.0), ts(11.5), ink(0.65)); } else { c.text(&f.title, rc(x, r.y, w, r.h), ts(13.0).semi(), ink(1.0)); } }
                    },
                    Md::Drop => { let k = ui.anim(id("pnr", 0), near as u8 as f32, 380.0, 24.0); let z = r.grow(-6.0); c.rr(z, (q - 6.0).max(4.0), acc.a(0.10 + 0.16 * k.clamp(0.0, 1.0))); c.stroke(z, (q - 6.0).max(4.0), acc.a(0.45 + 0.5 * k.clamp(0.0, 1.0)), 1.5); let l = crate::base::t(if near { "sh.drop" } else { "sh.here" }); let w = text_w(l, ts(13.0).semi()); let x = r.cx() - (w + 28.0) / 2.0; c.glyph("\u{E896}", x + 9.0, r.cy() + 2.0 * k, 17.0 + 3.0 * k, acc); c.text(l, rc(x + 28.0, r.y, w + 6.0, r.h), ts(13.0).semi(), ink(1.0)); }
                    Md::Open => {
                        let on = md == Md::Open;
                        if files {
                            let y = r.y + if lv.m.on { if show_ly { 206.0 } else { 122.0 } } else { 0.0 }; if lv.m.on { c.rr(rc(r.x + 18.0, y - 2.0, r.w - 36.0, 1.0), 0.0, ink(0.10)); } let l = &cfg().shelf; let z = rc(r.x + 12.0, y + 6.0, r.w - 60.0, 90.0); const CW: f32 = 70.0; let max = (l.len() as f32 * CW - z.w).max(0.0) as f64; if ui.wheel != 0.0 { scr.to -= ui.wheel as f64 * 140.0; ui.wheel = 0.0; } scr.to = scr.to.clamp(0.0, max); if scr.step(dt) { ui.moving = true; } let off = scr.f();
                            c.clip(z); ui.set_clip(Some(z));
                            for (i, f) in l.iter().enumerate() {
                                let b = rc(z.x + i as f32 * CW - off + 2.0, z.y, CW - 4.0, z.h - 6.0); if b.r() < z.x || b.x > z.r() { continue; } let x = rc(b.r() - 18.0, b.y + 2.0, 17.0, 17.0); let xh = ui.hit(id("pfx", i), x); let h = ui.hit(id("pf", i), b); let hv = h.hov.max(xh.hov);
                                squish(c, b, h.k(), || { c.rr(b, 13.0, ink(0.10 * hv)); let i = rc(b.cx() - 22.0, b.y + 8.0, 44.0, 44.0); if let Some(p) = crate::sys::icon(&crate::grid::thumb(f), 96) { fit(c, &p, i, 1.0); } else { c.rr(i, 10.0, ink(0.10)); } c.text(&crate::grid::base(f), rc(b.x + 3.0, b.y + 58.0, b.w - 6.0, 18.0), ts(10.5).c(), ink(0.85)); });
                                if hv > 0.05 { c.circle(x.cx(), x.cy(), 8.0, RED.a(hv * (0.7 + 0.3 * xh.hov))); c.glyph("\u{E8BB}", x.cx(), x.cy(), 7.0, ink(hv)); } if !on { continue; }
                                let far = (ui.mx - ui.grab.0).hypot(ui.my - ui.grab.1) > 7.0; let f = f.clone(); if xh.click { later(move |a| a.shelf_remove(&[f])); } else if h.held && ui.held && far { if let Some(p) = &h.held.then_some(f) { let p = p.clone(); ui.active = 0; ui.held = false; later(move |a| a.drag_out(vec![p])); } } else if h.click && !far { later(move |_| open(&f, None)); }
                            }
                            c.unclip(); ui.set_clip(None); let bx = r.r() - 27.0;
                            if l.len() > 1 { let a = rc(bx - 15.0, y + 14.0, 30.0, 30.0); let h = ui.hit(id("pfall", 0), a); c.circle(a.cx(), a.cy(), 15.0, ink(0.07 + 0.10 * h.hov)); c.glyph("\u{E7C2}", a.cx(), a.cy(), 13.0, ink(0.85)); if on && h.held && ui.held && (ui.mx - ui.grab.0).hypot(ui.my - ui.grab.1) > 6.0 { ui.active = 0; ui.held = false; later(|a| { let l = cfg().shelf.clone(); a.drag_out(l) }); } }
                            let a = rc(bx - 15.0, y + 52.0, 30.0, 30.0); let h = ui.hit(id("pfclr", 0), a); c.circle(a.cx(), a.cy(), 15.0, ink(0.07).mix(RED.a(0.8), h.hov)); c.glyph("\u{E74D}", a.cx(), a.cy(), 13.0, ink(0.85)); if on && h.click { later(|a| { let l = cfg().shelf.clone(); a.shelf_remove(&l) }); }
                        }
                        if !lv.m.on { if a < 1.0 { c.unlayer(); } continue; } let a = rc(r.x + 16.0, r.y + 16.0, 62.0, 62.0); cover(c, a, 13.0); if on && ui.hit(id("pcv", 0), a).click { open_player(&lv.m.app); }
                        let x = a.r() + 14.0; let w = r.r() - x - 18.0; c.text(&lv.m.title, rc(x, r.y + 15.0, w - 34.0, 21.0), ts(15.0).semi(), ink(1.0)); c.text(&lv.m.artist, rc(x, r.y + 36.0, w - 34.0, 17.0), ts(12.0), ink(0.62)); bar5(c, r.r() - 40.0, r.y + 30.0, 20.0);
                        let b = rc(x, r.y + 66.0, w, 4.0); let k = lv.m.frac(); c.rr(b, 2.0, ink(0.18)); c.rr(rc(b.x, b.y, b.w * k, 4.0), 2.0, acc); let f = |s: f64| format!("{}:{:02}", s as i64 / 60, s as i64 % 60);
                        c.text(&f(lv.m.now_pos()), rc(r.x + 16.0, r.y + 84.0, 60.0, 20.0), ts(11.0), ink(0.55)); c.text(&f(lv.m.len), rc(r.r() - 78.0, r.y + 84.0, 60.0, 20.0), ts(11.0).r(), ink(0.55)); if lv.m.playing { wake(500); }
                        for (i, (g, z, d)) in [("\u{F8AC}", 15.0, Mc::Prev), (if lv.m.playing { "\u{F8AE}" } else { "\u{F5B0}" }, 20.0, Mc::Play), ("\u{F8AD}", 15.0, Mc::Next)].into_iter().enumerate() { let e = rc(r.cx() - 17.0 + (i as f32 - 1.0) * 52.0, r.y + 77.0, 34.0, 34.0); let h = ui.hit(id("pbt", i), e); squish(c, e, 1.0 - 0.16 * h.press, || { c.circle(e.cx(), e.cy(), 17.0, ink(0.13 * h.hov)); c.glyph(g, e.cx(), e.cy(), z, ink(1.0)); }); if h.click && on { media(d); } }
                        if show_ly { let y = r.y + 124.0; c.rr(rc(r.x + 18.0, y - 4.0, r.w - 36.0, 1.0), 0.0, ink(0.10)); let i = lv.ly.at(lv.m.now_pos()); let i0 = i.map_or(-1, |i| i as i32); let z = rc(r.x + 18.0, y, r.w - 36.0, 74.0); c.clip(z);
                            for d in -1..=2 { let k = i0 + d; if k < 0 { continue; } let Some(l) = lv.ly.lines.get(k as usize) else { continue }; let s = if l.1.is_empty() { "♪" } else { &l.1 }; let yy = z.y + 24.0 + d as f32 * 25.0 + slide * 1.9; if yy > z.b() { continue; } let f = if d == 0 { 1.0 } else if d < 0 { 0.30 } else { 0.42 }; c.text(s, rc(z.x, yy, z.w, 25.0), if d == 0 { ts(15.0).semi().c() } else { ts(12.5).c() }, if d == 0 { ink(1.0) } else { ink(f) }); } c.unclip(); }
                    }
                    _ => {}
                }
                if a < 1.0 { c.unlayer(); }
            }
            c.unclip();
        }));
        ui.end(); win.hit_area(rc(r.x - 2.0, 0.0, r.w + 4.0, r.b().max(1.0) + 3.0)); due.join(ly_due); mv |= ui.moving; self.dirty = mv; mv
    }
}
