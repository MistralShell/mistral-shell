//! Everything that opens above the dock: window previews, quick panel, Start menu, notifications.
use crate::base::*;

use crate::fx::Thumb;
use crate::gfx::*;
use crate::live;
use crate::mixer::{send, Mx};
use crate::sys::*;
use crate::ui::*;
use crate::widgets::{self, Live};
use std::rc::Rc;
use std::time::Instant;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// Vertical scroll with a spring and a thin thumb. Returns the offset to subtract from y.
pub fn scroll(c: &Cv, u: &mut Ui, r: Rc4, h: f32, s: &mut Spring) -> f32 {
    let max = (h - r.h).max(0.0) as f64; if u.wheel != 0.0 && u.is_over(r) { s.to -= u.wheel as f64 * 96.0; u.wheel = 0.0; } s.to = s.to.clamp(0.0, max); if s.step(u.dt) { u.moving = true; }
    if max > 0.5 { let k = (r.h / h * r.h).max(28.0); c.rr(rc(r.r() - 5.0, r.y + (r.h - k) * (s.v / max).clamp(0.0, 1.0) as f32, 3.0, k), 1.5, th().ov(0.22)); } s.f()
}
pub fn sspring() -> Spring { Spring::new(0.0, 260.0, 32.0) }

// ================================================================ window previews
/// Buttons under the picture, like the ones Windows shows: a player's or a Discord call's.
#[derive(Clone, PartialEq, Default)]
pub enum Tools { #[default] No, Media(String, bool), Call(H, crate::calls::Call) }
const TOOLS_H: f32 = 42.0;
pub struct Preview { pub tools: Tools, pub pop: Popup, pub uid: u32, pub wins: Vec<H>, tiles: Vec<(H, Option<Thumb>, Rc4, String)>, icon: String }
impl Preview {
    pub fn new(uid: u32, wins: &[H], icon: &str, cx: i32, bottom: i32, s: f32, quick: bool) -> Option<Preview> {
        let m = mon_at(cx, bottom); let maxw = (((m.full.right - m.full.left) as f32 / s - 40.0) / wins.len().max(1) as f32 - 16.0).clamp(96.0, 230.0);
        let mut pop = Popup::new("Mistral Shell Preview", 40.0, 40.0, cx, bottom, s, 0.5, 1.0, WinOpts { visual_top: false, ..Default::default() })?;
        let (mut x, mut mh) = (6.0, 60.0f32); let mut tiles = vec![];
        for h in wins { let t = Thumb::new(pop.win.hwnd, *h); let (a, b) = t.as_ref().map_or((0, 0), |t| t.size()); let (w, hh) = if a > 0 && b > 0 { let k = (maxw / a as f32).min(140.0 / b as f32); ((a as f32 * k).max(96.0), (b as f32 * k).max(60.0)) } else { (maxw, 120.0) }; tiles.push((*h, t, rc(x + 8.0, 42.0, w, hh), title_of(*h))); x += w + 16.0; mh = mh.max(hh); }
        let (w, h) = (x + 6.0, mh + 56.0); let p = (PAD * s).round() as i32; let left = (cx - (w * s / 2.0) as i32).clamp(m.full.left + 6, (m.full.right - (w * s) as i32 - 6).max(m.full.left + 6));
        pop.cw = w; pop.ch = h; pop.win.place(left - p, bottom - (h * s) as i32 - p, ((w + 2.0 * PAD) * s) as i32, ((h + 2.0 * PAD) * s) as i32); pop.win.hit_area(rc(PAD, PAD, w, h + 16.0)); pop.rad = rad(16.0).min(20.0); pop.k = Spring::new(if quick { 0.85 } else { 0.0 }, 420.0, 25.0); pop.k.to = 1.0; pop.slide = 14.0; pop.attach((cx - left) as f32 / s, 9.0, false); pop.win.show(false);
        Some(Preview { tools: Tools::No, pop, uid, wins: wins.to_vec(), tiles, icon: icon.into() })
    }
    pub fn set_tools(&mut self, t: Tools) {
        if t == self.tools { return; } let d = (t != Tools::No) as i32 - (self.tools != Tools::No) as i32; self.tools = t; self.pop.dirty = true; if d == 0 { return; }
        let p = &mut self.pop; p.ch += d as f32 * TOOLS_H; let q = (d as f32 * TOOLS_H * p.win.scale).round() as i32; let (x, y, w, h) = (p.win.x, p.win.y, p.win.w, p.win.h); p.win.place(x, y - q, w, h + q); p.win.hit_area(rc(PAD, PAD, p.cw, p.ch + 16.0));
    }
    pub fn inside(&self) -> bool { let (x, y) = cursor(); let w = &self.pop.win; let p = (PAD * w.scale) as i32; !self.pop.closing && x >= w.x + p - 8 && x <= w.x + w.w - p + 8 && y >= w.y + p - 8 && y <= w.y + w.h }
    pub fn frame(&mut self, dt: f64) -> bool {
        let (tiles, ic, tools, cw, h) = (&self.tiles, &self.icon, &self.tools, self.pop.cw, self.pop.ch);
        let r = self.pop.frame(dt, |c, u| {
            let t = th();
            for (n, (h, th_, b, ti)) in tiles.iter().enumerate() {
                let h = *h; let r = rc(b.x - 8.0, 6.0, b.w + 16.0, b.b() + 2.0); let x = rc(b.r() - 22.0, 12.0, 24.0, 24.0); let xh = u.hit(id("px", n), x); let rh = u.hit(id("pt", n), r);
                c.rr(r, ri(11.0), t.ov(0.10 * rh.hov.max(xh.hov))); if let Some(p) = icon(ic, 96) { c.img(&p, rc(b.x, 16.0, 16.0, 16.0), 1.0); } c.text(ti, rc(b.x + 23.0, 12.0, b.w - 48.0, 24.0), ts(12.0).semi(), t.text);
                c.rr(x, ri(7.0), RED.a(0.95 * xh.hov)); c.glyph("\u{E8BB}", x.cx(), x.cy(), 9.5, t.text); if th_.is_none() { c.rr(*b, 6.0, t.well()); }
                if xh.click || rh.mclick { close_win(h); later(move |a| a.preview_drop(h)); } else if rh.click { later(move |a| { activate(h); a.preview_hide(); }); }
            }
            let (cx, cy) = (cw / 2.0, h - 6.0 - TOOLS_H / 2.0 + 1.0);
            match tools {
                Tools::No => {}
                Tools::Media(k, on) => { let go = |d: i8| live::media(live::Mc::App(k.clone(), d)); if icon_btn(c, u, id("tl", 0), cx - 42.0, cy, 32.0, "\u{E892}", 13.5, t.text) { go(-1); } if widgets::play_btn(c, u, id("tl", 1), cx, cy, 32.0, *on) { go(0); } if icon_btn(c, u, id("tl", 2), cx + 42.0, cy, 32.0, "\u{E893}", 13.5, t.text) { go(1); } }
                Tools::Call(w, s) => { use crate::calls::{ask, Act}; for (n, (g, off, act)) in [("\u{E720}", s.mute, Act::Mute), ("\u{E7F6}", s.deaf, Act::Deaf), ("\u{E778}", false, Act::Leave)].into_iter().enumerate() {
                    let b = rc(cx - 63.0 + n as f32 * 44.0, cy - 16.0, 38.0, 32.0); let q = u.hit(id("tl", 10 + n), b); let red = off || act == Act::Leave;
                    squish(c, b, q.k(), || { c.rr(b, ri(10.0), if act == Act::Leave { RED.a(0.75 + 0.25 * q.hov) } else if off { RED.a(0.20 + 0.12 * q.hov) } else { t.ov(0.07 + 0.08 * q.hov) }); let k = if act == Act::Leave { WHITE } else if red { RED } else { t.text }; c.glyph(g, b.cx(), b.cy(), 15.0, k); if off { c.line(b.cx() - 8.0, b.cy() - 8.0, b.cx() + 8.0, b.cy() + 8.0, k, 1.8); } });
                    if q.click { ask(*w, act); }
                } }
            }
        });
        if r { let op = self.pop.k.f(); for (_, t, b, _) in &self.tiles { if let Some(t) = t { t.set(self.pop.to_px(*b), op); } } } r
    }
}

// ================================================================ quick panel
pub struct Quick { pub pop: Popup, pub radio: [Option<bool>; 2], pub bright: Option<u8>, bset: Option<Instant>, pub mixer: bool, scr: Spring }
impl Quick {
    pub fn new(cx: i32, bottom: i32, s: f32) -> Option<Quick> {
        let (w, h) = (364.0, 470.0); let m = mon_at(cx, bottom); let x = (cx - (w * s / 2.0) as i32).clamp(m.full.left + 10, m.full.right - (w * s) as i32 - 10);
        let mut pop = Popup::new("Mistral Shell Quick Panel", w, h, x, bottom - (h * s) as i32, s, ((cx - x) as f32 / s / w).clamp(0.0, 1.0), 1.0, WinOpts { activate: true, ..Default::default() })?; pop.rad = rad(22.0); pop.attach((cx - x) as f32 / s, 12.0, true); pop.win.show(true); activate(pop.h()); live::load_quick(); Some(Quick { pop, radio: [None, None], bright: None, bset: None, mixer: false, scr: sspring() })
    }
    pub fn frame(&mut self, dt: f64, lv: &mut Live) -> bool {
        let (radio, bright, bset, w, h, mixer, scr) = (&mut self.radio, &mut self.bright, &mut self.bset, self.pop.cw, self.pop.ch, &mut self.mixer, &mut self.scr); let mut close = false;
        let r = self.pop.frame(dt, |c, u| {
            let t = th(); if u.keys.contains(&VK_ESCAPE.0) { if *mixer { *mixer = false; } else { close = true; } }
            let slide = u.anim(id("qpage", 0), 0.0, 280.0, 25.0); c.push(mmove(slide, 0.0)); if *mixer { sound_page(c, u, w, h, lv, mixer, scr); c.pop(); return; }
            let m = rc(14.0, 14.0, w - 28.0, 64.0); c.rr(m, ri(16.0), t.well()); if let Some(a) = &lv.m.art { c.rr_grad(m, ri(16.0), &[(0.0, a.avg.a(0.34)), (0.8, a.avg.a(0.0))], true); } c.stroke(m, ri(16.0), t.ov(0.05), 1.0); widgets::draw("media", c, u, m.grow(-3.0), lv);
            let net = if lv.st.net == Net::Wifi && !lv.st.ssid.is_empty() { lv.st.ssid.clone() } else { "Wi-Fi".into() }; let tw = (w - 28.0 - 10.0) / 2.0;
            // two big switches with a label, then four small shortcuts
            for (n, (g, l)) in [("\u{E701}", net.as_str()), ("\u{E702}", "Bluetooth")].into_iter().enumerate() {
                let r = rc(14.0 + n as f32 * (tw + 10.0), 90.0, tw, 58.0); let h = u.hit(id("rad", n), r); let on = radio[n] == Some(true); let k = u.anim(id("radk", n), on as u8 as f32, 420.0, 30.0).clamp(0.0, 1.0); let col = t.text.mix(t.on_accent, k);
                squish(c, r, h.k(), || { c.rr(r, ri(15.0), t.ov(0.07 + 0.05 * h.hov)); if k > 0.0 { c.rr_diag(r, ri(15.0), t.accent.a(k), t.accent.mix(t.accent2, 0.35).a(k)); } c.glyph(g, r.x + 27.0, r.cy(), 18.0, col); c.text(l, rc(r.x + 50.0, r.y, r.w - 58.0, r.h), ts(13.0).semi(), col); });
                if h.click { match radio[n] { Some(v) => { radio[n] = Some(!v); live::set_radio(n, !v); } None => { open(["ms-settings:network-wifi", "ms-settings:bluetooth"][n], None); close = true; } } }
            }
            let sw = (w - 28.0 - 30.0) / 4.0;
            for (n, (g, l, uri)) in [("\u{E709}", "qp.airplane", "ms-settings:network-airplanemode"), ("\u{EC0A}", "qp.saver", "ms-settings:batterysaver"), ("\u{E708}", "qp.night", "ms-settings:nightlight"), ("\u{E776}", "qp.access", "ms-settings:easeofaccess")].into_iter().enumerate() {
                let r = rc(14.0 + n as f32 * (sw + 10.0), 160.0, sw, 50.0); let h = u.hit(id("qt", n), r); squish(c, r, h.k(), || { c.rr(r, ri(14.0), t.ov(0.07 + 0.06 * h.hov)); c.glyph(g, r.cx(), r.cy(), 17.0, t.text); });
                c.text(crate::base::t(l), rc(r.x - 4.0, r.b() + 5.0, r.w + 8.0, 30.0), ts(10.5).wrap().c(), t.sub); if h.click { open(uri, None); close = true; }
            }
            let mut y = 258.0;
            let v = lv.st.vol.max(0.0); if let Some(n) = bar(c, u, id("vol", 0), rc(14.0, y, w - 28.0 - 56.0, 46.0), if lv.st.muted { 0.0 } else { v }, widgets::vol_glyph(&lv.st)) { lv.st.vol = n; lv.st.muted = false; cmd(Cmd::Vol(n)); }
            let mb = rc(w - 60.0, y, 46.0, 46.0); let mh = u.hit(id("mix", 0), mb); squish(c, mb, mh.k(), || { c.rr(mb, ri(14.0), t.ov(0.08 + 0.06 * mh.hov)); c.glyph("\u{E9E9}", mb.cx(), mb.cy(), 17.0, t.text); }); if mh.click { *mixer = true; scr.snap(0.0); u.start_anim(id("qpage", 0), 46.0, 0.0, 280.0, 25.0); } y += 56.0;
            let b = rc(14.0, y, w - 28.0, 46.0); if let Some(v) = *bright { if let Some(n) = bar(c, u, id("bri", 0), b, v as f32 / 100.0, "\u{E706}") { *bright = Some((n * 100.0).round() as u8); if bset.is_none_or(|t| t.elapsed().as_millis() > 60) { *bset = Some(Instant::now()); cmd(Cmd::Bright((n * 100.0) as u8)); } } if u.up && bset.is_some() { *bset = None; cmd(Cmd::Bright(bright.unwrap())); } } else { c.rr(b, ri(14.0), t.ov(0.05)); c.glyph("\u{E706}", b.x + 22.0, b.cy(), 16.0, t.faint); }
            let l = rc(14.0, 376.0, w - 28.0, 1.0); c.rr(l, 0.0, t.line()); let fy = 376.0 + 47.0;
            let s = &lv.st; let txt = if s.bat { widgets::bat_icon(c, 34.0, fy, s); format!("{}%{}", s.pct, if s.chg { format!(" · {}", crate::base::t("hud.charging")) } else { String::new() }) } else if s.net == Net::None { crate::base::t("qp.noNetwork").into() } else { s.ssid.clone() };
            c.text(&txt, rc(if s.bat { 58.0 } else { 20.0 }, fy - 12.0, 180.0, 24.0), ts(13.0), t.text);
            for (n, (g, set)) in [("\u{E713}", true), ("\u{E770}", false)].into_iter().enumerate() { let cx = w - 34.0 - n as f32 * 44.0; c.rr(rc(cx - 19.0, fy - 19.0, 38.0, 38.0), ri(19.0), t.ov(0.05)); if icon_btn(c, u, id("qf", n), cx, fy, 38.0, g, 16.0, t.text) { close = true; if set { later(|a| a.open_settings(None)); } else { open("ms-settings:", None); } } }
            c.pop();
        });
        if close { self.pop.close(); } r
    }
}

/// Second page of the quick panel: where the sound goes and how loud each app is.
fn sound_page(c: &Cv, u: &mut Ui, w: f32, h: f32, lv: &mut Live, mixer: &mut bool, scr: &mut Spring) {
    let t = th(); if icon_btn(c, u, id("mxb", 0), 32.0, 34.0, 34.0, "\u{E72B}", 14.0, t.text) { *mixer = false; u.start_anim(id("qpage", 0), -46.0, 0.0, 280.0, 25.0); } c.text(crate::base::t("mx.title"), rc(56.0, 18.0, w - 110.0, 32.0), ts(16.0).semi().disp(), t.text);
    if icon_btn(c, u, id("mxs", 0), w - 32.0, 34.0, 34.0, "\u{E713}", 15.0, t.text) { open("ms-settings:sound", None); }
    let area = rc(0.0, 60.0, w, h - 70.0); c.clip(area); u.set_clip(Some(area)); let (outs, apps) = (lv.mix.outs.len() as f32, lv.mix.apps.len().max(1) as f32); let off = scroll(c, u, area, 56.0 + 30.0 + outs * 42.0 + 40.0 + apps * 50.0 + 6.0, scr); let mut y = area.y - off;
    let v = lv.st.vol.max(0.0); if let Some(n) = bar(c, u, id("vol", 0), rc(14.0, y, w - 28.0, 46.0), if lv.st.muted { 0.0 } else { v }, widgets::vol_glyph(&lv.st)) { lv.st.vol = n; lv.st.muted = false; cmd(Cmd::Vol(n)); } y += 56.0;
    c.text(crate::base::t("mx.output"), rc(18.0, y, w - 36.0, 26.0), ts(12.5).semi(), t.sub); y += 30.0;
    for (n, o) in lv.mix.outs.iter_mut().enumerate() { let r = rc(14.0, y, w - 28.0, 38.0); y += 42.0; let hh = u.hit(id("out", n), r); let k = u.anim(id("outk", n), o.on as u8 as f32, 420.0, 30.0).clamp(0.0, 1.0); squish(c, r, 1.0 - 0.02 * hh.press, || { c.rr(r, ri(12.0), t.ov(0.05 + 0.05 * hh.hov).mix(t.accent.a(0.22), k)); c.glyph(if o.name.to_lowercase().contains("słuch") || o.name.to_lowercase().contains("head") { "\u{E7F6}" } else { "\u{E7F5}" }, r.x + 21.0, r.cy(), 15.0, t.text.mix(t.accent, k)); c.text(&o.name, rc(r.x + 42.0, r.y, r.w - 76.0, r.h), if o.on { ts(12.5).semi() } else { ts(12.5) }, t.text); if k > 0.05 { c.glyph("\u{E73E}", r.r() - 20.0, r.cy(), 13.0, t.accent.a(k)); } }); if hh.click && !o.on { send(Mx::Dev(o.id.clone())); } }
    y += 8.0; c.text(crate::base::t("mx.apps"), rc(18.0, y, w - 36.0, 26.0), ts(12.5).semi(), t.sub); y += 32.0; if lv.mix.apps.is_empty() { c.text(crate::base::t("mx.none"), rc(18.0, y, w - 36.0, 30.0), ts(12.5), t.sub); }
    for (n, a) in lv.mix.apps.iter_mut().enumerate() {
        let r = rc(14.0, y, w - 28.0, 46.0); y += 50.0; let ib = rc(r.x + 2.0, r.y + 5.0, 36.0, 36.0); let ih = u.hit(id("mxi", n), ib); let o = if a.muted { 0.4 } else { 1.0 };
        squish(c, ib, ih.k(), || { c.rr(ib, ri(10.0), t.ov(0.05 + 0.08 * ih.hov)); if a.key == "system" { c.glyph("\u{E7F4}", ib.cx(), ib.cy(), 17.0, t.text.a(o)); } else if let Some(p) = icon(&a.key, 96) { c.img(&p, ib.grow(-6.0), o); } if a.muted || ih.hov > 0.5 { let (x, y) = (ib.r() - 6.0, ib.b() - 6.0); c.circle(x, y, 7.5, t.bot.a(0.95)); c.glyph(widgets::glyph_of(a.vol, a.muted), x, y, 8.5, if a.muted { RED } else { t.text }); } }); if ih.click { a.muted = !a.muted; send(Mx::Mute(a.key.clone(), a.muted)); }
        let name = if a.key == "system" { crate::base::t("mx.system") } else { &a.name }; c.text(name, rc(r.x + 50.0, r.y + 3.0, r.w - 100.0, 18.0), ts(12.0), t.text.a(0.9)); let v = if a.muted { 0.0 } else { a.vol }; c.text(&format!("{}%", (v * 100.0).round()), rc(r.r() - 50.0, r.y + 3.0, 46.0, 18.0), ts(11.5).semi().r(), t.sub);
        if let Some(v) = slider(c, u, id("mxv", n), rc(r.x + 56.0, r.y + 25.0, r.w - 68.0, 14.0), v) { a.vol = (v * 100.0).round() / 100.0; a.muted = false; send(Mx::Vol(a.key.clone(), a.vol)); }
    }
    c.unclip(); u.set_clip(None);
}

// ================================================================ Start menu
#[derive(Clone)]
pub struct User { name: String, pic: Option<Pic> }
pub fn load_user() {
    std::thread::spawn(|| {
        com_sta(); use windows::Win32::Security::{Authentication::Identity::*, *}; use windows::core::PWSTR;
        let mut b = [0u16; 256]; let mut n = 256u32; let mut name = String::new(); unsafe { if GetUserNameExW(NameDisplay, Some(PWSTR(b.as_mut_ptr())), &mut n) != 0 { name = String::from_utf16_lossy(&b[..n as usize]); } } if name.trim().is_empty() { name = std::env::var("USERNAME").unwrap_or_default(); }
        let sid = || -> Option<String> { unsafe { let mut t = Default::default(); windows::Win32::System::Threading::OpenProcessToken(windows::Win32::System::Threading::GetCurrentProcess(), TOKEN_QUERY, &mut t).ok()?; let mut b = [0u64; 32]; let mut n = 0; GetTokenInformation(t, TokenUser, Some(b.as_mut_ptr() as _), 256, &mut n).ok()?; let mut s = PWSTR::null(); if ConvertSidToStringSidW((*(b.as_ptr() as *const TOKEN_USER)).User.Sid.0, &mut s) == 0 { return None; } s.to_string().ok() } };
        let raw = sid().and_then(|s| { let k = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\AccountPicture\Users\{s}"); ["Image96", "Image64", "Image208"].iter().find_map(|n| reg_str(windows::Win32::System::Registry::HKEY_LOCAL_MACHINE, &k, n)) }).and_then(|p| std::fs::read(p).ok()).and_then(|b| decode(&b, 96));
        on_ui(move |a| { a.user = User { name, pic: raw.map(Img::new) }; a.repaint(); });
    });
}
impl Default for User { fn default() -> Self { User { name: std::env::var("USERNAME").unwrap_or_default(), pic: None } } }
const SW: f32 = 652.0; const SH: f32 = 640.0;
pub struct Start { pub pop: Popup, field: Field, all: bool, sel: usize, scr: Spring, page: u32 }
fn rank(a: &AppEntry, q: &str) -> Option<u32> {
    let n = fold(&a.lower); if n.starts_with(q) { return Some(0); } if let Some(i) = n.find(q) { return Some(if matches!(n[..i].chars().last(), Some(' ' | '-' | '(')) { 1 } else { 2 }); }
    let ini: String = n.split([' ', '-']).filter_map(|w| w.chars().next()).collect(); (q.chars().count() >= 2 && ini.starts_with(q)).then_some(3)
}
fn pinned() -> Vec<AppEntry> {
    let ap = apps(); let same = |a: &str, b: &Option<String>| b.as_deref().is_some_and(|b| b.eq_ignore_ascii_case(a));
    if cfg().start_pins.is_none() && !ap.is_empty() {
        // first run: the dock's pins + a few Windows basics that exist on this PC
        let mut v: Vec<Pin> = cfg().pins.iter().flat_map(|p| p.items.as_ref().map_or(std::slice::from_ref(p), |l| l.as_slice())).filter_map(|p| ap.iter().find(|a| same(&a.id, &p.aumid) || p.name.as_ref().is_some_and(|n| n.to_lowercase() == a.lower))).map(|a| Pin { name: Some(a.name.clone()), aumid: Some(a.id.clone()), path: None, items: None }).collect();
        for i in ["windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", "Microsoft.WindowsStore_8wekyb3d8bbwe!App", "Microsoft.Windows.Photos_8wekyb3d8bbwe!App", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Microsoft.Paint_8wekyb3d8bbwe!App", "Microsoft.ScreenSketch_8wekyb3d8bbwe!App", "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"] { if let Some(a) = ap.iter().find(|a| a.id.eq_ignore_ascii_case(i)) { if !v.iter().any(|p| same(&a.id, &p.aumid)) { v.push(Pin { name: Some(a.name.clone()), aumid: Some(a.id.clone()), path: None, items: None }); } } }
        cfg().start_pins = Some(v); cfg().save();
    }
    cfg().start_pins.iter().flatten().map(|p| ap.iter().find(|a| same(&a.id, &p.aumid)).cloned().unwrap_or_else(|| { let (n, i) = (p.name.clone().unwrap_or_default(), p.aumid.clone().unwrap_or_default()); let f = cfg().pins.iter().find(|q| same(&i, &q.aumid) || q.name.as_ref() == Some(&n)).and_then(|q| q.path.clone()).filter(|f| std::path::Path::new(f).is_file()); AppEntry { lower: n.to_lowercase(), file: known_path(&i).or(f), name: n, id: i } })).collect()
}
impl Start {
    pub fn new(cx: i32, bottom: i32, s: f32) -> Option<Start> {
        let m = mon_at(cx, bottom); let sh = SH.min((bottom - m.full.top) as f32 / s - 20.0); let x = (cx - (56.0 * s) as i32).clamp(m.full.left + 10, m.full.right - (SW * s) as i32 - 10);
        let mut pop = Popup::new("Mistral Shell Start", SW, sh, x, bottom - (sh * s) as i32, s, 0.1, 1.0, WinOpts { activate: true, ..Default::default() })?; pop.slide = 34.0; pop.attach((cx - x) as f32 / s, 12.0, true); pop.win.show(true); activate(pop.h()); refresh_apps(); Some(Start { pop, field: Field::new("", false), all: false, sel: 0, scr: sspring(), page: 1 })
    }
    fn go(&self, a: &AppEntry, r: Rc4, off: f32) { let p = self.pop.to_px(rc(r.x, r.y - off, r.w, r.h)); let (x, y) = (self.pop.win.x + (p.left + p.right) / 2, self.pop.win.y + (p.top + p.bottom) / 2); let (a, s) = (a.clone(), self.pop.win.scale); later(move |q| q.start_app(&a, false, Some((x, y, s)))); }
    pub fn frame(&mut self, dt: f64, user: &User) -> bool {
        let sh = self.pop.ch; let (all0, page0) = (self.all, self.page); let (field, all, sel, scr, page) = (&mut self.field, &mut self.all, &mut self.sel, &mut self.scr, &mut self.page); let mut close = false; let mut run: Option<(AppEntry, Rc4, f32)> = None;
        let r = self.pop.frame(dt, |c, u| {
            let t = th(); let typed = !field.empty(); let mut nav = 0i32; let mut enter = false;
            u.keys.retain(|k| match VIRTUAL_KEY(*k) { VK_ESCAPE => { if typed { field.set(""); } else { close = true; } false } VK_RETURN => { enter = true; false } VK_DOWN => { nav = 1; false } VK_UP => { nav = -1; false } _ => true });
            // search
            let sb = rc(24.0, 22.0, SW - 48.0, 46.0); c.rr(sb, ri(23.0), if t.light { WHITE.a(0.75) } else { rgba(0, 0, 0, 0.26) }); c.stroke(sb, ri(23.0), t.accent.a(if typed { 0.8 } else { 0.35 }), 1.3); c.glyph("\u{E721}", sb.x + 24.0, sb.cy(), 15.0, if typed { t.accent } else { t.sub });
            if field.draw(c, u, rc(sb.x + 46.0, sb.y + 4.0, sb.w - 64.0, sb.h - 8.0), ts(14.5), crate::base::t("st.search")) { *sel = 0; scr.snap(0.0); }
            let q = fold(field.get().trim()); let ap: Rc<Vec<AppEntry>> = apps(); let area = rc(16.0, 84.0, SW - 32.0, sh - 84.0 - 68.0); let slide = u.anim(id("pg", *page as usize), 0.0, 260.0, 22.0);
            let mut row = |c: &Cv, u: &mut Ui, n: usize, a: &AppEntry, r: Rc4, off: f32, big: bool, on: Option<bool>| {
                let v = rc(r.x, r.y - off, r.w, r.h); if v.b() < area.y || v.y > area.b() { return false; } let h = u.hit(id("row", n), v); let k = if let Some(on) = on { u.anim(id("rs", n), on as u8 as f32, 700.0, 50.0).clamp(0.0, 1.0) } else { h.hov };
                let z = if big { 42.0 } else { 26.0 }; squish(c, v, 1.0 - 0.025 * h.press, || { c.rr(v, ri(12.0), if on.is_some() { t.accent.a(0.17 * k) } else { t.ov(0.08 * k) }); if let Some(p) = icon(&icon_key(a), 96) { c.img(&p, rc(v.x + 12.0, v.cy() - z / 2.0, z, z), 1.0); } else { c.rr(rc(v.x + 12.0, v.cy() - z / 2.0, z, z), ri(7.0), t.ov(0.07)); }
                    c.text(&a.name, rc(v.x + 24.0 + z, v.y - if big { 9.0 } else { 0.0 }, v.w - z - 40.0, v.h), if big { ts(15.5).semi() } else { ts(13.5) }, t.text); if big { c.text(crate::base::t("st.apps"), rc(v.x + 24.0 + z, v.y + 11.0, 300.0, v.h), ts(11.5), t.sub); } });
                if h.click { run = Some((a.clone(), r, off)); } if h.rclick { let a = a.clone(); later(move |q| q.app_menu(a)); } h.over && u.inside
            };
            let head = |c: &Cv, u: &mut Ui, txt: &str, btn: Option<&str>| { c.text(txt, rc(30.0, area.y, 300.0, 30.0), ts(14.0).semi(), t.text); let Some(b) = btn else { return false }; let w = text_w(b, ts(12.0).semi()) + 26.0; chip(c, u, id("hb", 0), rc(SW - 28.0 - w, area.y + 2.0, w, 27.0), b, false) };
            if typed {
                let mut v: Vec<(u32, usize, &AppEntry)> = ap.iter().filter_map(|a| rank(a, &q).map(|r| (r, a.name.len(), a))).collect(); v.sort_by_key(|x| (x.0, x.1)); v.truncate(9); let n = v.len() + 1; *sel = (*sel as i32 + nav).clamp(0, n as i32 - 1) as usize;
                c.clip(area); u.set_clip(Some(area)); let hh = 40.0 + 66.0 + 30.0 + n as f32 * 42.0; let off = scroll(c, u, area, hh, scr); let moved = u.inside && (u.mx, u.my) != u.grab; let mut y = area.y + 34.0;
                if v.is_empty() { c.text(crate::base::t(if ap.is_empty() { "st.loading" } else { "st.empty" }), rc(30.0, y - off, 400.0, 40.0), ts(13.5), t.sub); y += 44.0; } else { c.text(crate::base::t("st.results"), rc(30.0, area.y - off, 300.0, 30.0), ts(13.0).semi(), t.sub); }
                for (i, x) in v.iter().enumerate() { if i == 1 { c.text(crate::base::t("st.apps"), rc(30.0, y - off, 300.0, 30.0), ts(13.0).semi(), t.sub); y += 32.0; } let h = if i == 0 { 62.0 } else { 40.0 }; if row(c, u, i, x.2, rc(20.0, y, SW - 40.0, h), off, i == 0, Some(*sel == i)) && moved { *sel = i; } y += h + 2.0; }
                y += 6.0; let w = rc(20.0, y - off, SW - 40.0, 40.0); let h = u.hit(id("web", 0), w); if h.over && moved { *sel = n - 1; } let k = u.anim(id("rs", 99), (*sel == n - 1) as u8 as f32, 700.0, 50.0).clamp(0.0, 1.0); c.rr(w, ri(12.0), t.accent.a(0.17 * k)); c.glyph("\u{E774}", w.x + 25.0, w.cy(), 17.0, t.accent); let s = field.get(); c.text(&t1("st.web", s.trim()), rc(w.x + 50.0, w.y, w.w - 60.0, w.h), ts(13.5), t.text);
                if moved { u.grab = (u.mx, u.my); }
                if h.click || (enter && *sel == n - 1) { let e: String = s.trim().bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect(); open(&format!("https://www.google.com/search?q={e}"), None); close = true; } else if enter { if let Some(x) = v.get(*sel) { run = Some((x.2.clone(), rc(20.0, area.y + 40.0, 80.0, 60.0), 0.0)); } }
            } else if *all {
                if head(c, u, crate::base::t("st.all"), Some(crate::base::t("st.back"))) { *all = false; scr.snap(0.0); *page += 1; }
                let a2 = rc(area.x, area.y + 38.0, area.w, area.h - 38.0); c.clip(a2); u.set_clip(Some(a2)); c.push(mmove(slide, 0.0)); let let_ = |a: &AppEntry| { let ch = a.name.chars().next().unwrap_or('#'); if ch.is_alphabetic() { ch.to_uppercase().next().unwrap() } else { '#' } };
                let mut hh = 0.0; let mut last = None; for a in ap.iter() { if Some(let_(a)) != last { last = Some(let_(a)); hh += 34.0; } hh += 40.0; } let off = scroll(c, u, a2, hh + 10.0, scr); let mut y = a2.y; last = None;
                for (i, a) in ap.iter().enumerate() { if Some(let_(a)) != last { last = Some(let_(a)); if y - off > a2.y - 40.0 && y - off < a2.b() { c.text(&let_(a).to_string(), rc(34.0, y - off + 4.0, 40.0, 28.0), ts(13.5).semi(), t.accent); } y += 34.0; } row(c, u, i, a, rc(20.0, y, SW - 44.0, 38.0), off, false, None); y += 40.0; }
                if ap.is_empty() { c.text(crate::base::t("st.loading"), rc(34.0, a2.y, 300.0, 30.0), ts(13.5), t.sub); } c.pop();
            } else {
                if head(c, u, crate::base::t("st.pinned"), Some(crate::base::t("st.all"))) { *all = true; scr.snap(0.0); *page += 1; }
                let a2 = rc(area.x, area.y + 38.0, area.w, area.h - 38.0); c.clip(a2); u.set_clip(Some(a2)); let pins = pinned(); let cw = (SW - 40.0) / 6.0; let off = scroll(c, u, a2, (pins.len() as f32 / 6.0).ceil() * 108.0 + 6.0, scr);
                if pins.is_empty() && ap.is_empty() { c.text(crate::base::t("st.loading"), rc(34.0, a2.y, 300.0, 30.0), ts(13.5), t.sub); }
                for (i, a) in pins.iter().enumerate() {
                    let r = rc(20.0 + (i % 6) as f32 * cw + 2.0, a2.y + (i / 6) as f32 * 108.0, cw - 4.0, 104.0); let v = rc(r.x, r.y - off + slide * 0.02 * (8.0 + i as f32), r.w, r.h); if v.b() < a2.y || v.y > a2.b() { continue; } let h = u.hit(id("pin", i), v);
                    squish(c, v, h.k(), || { c.rr(v, ri(16.0), t.ov(0.09 * h.hov)); let z = 46.0 + 3.0 * h.hov; let b = rc(v.cx() - z / 2.0, v.y + 38.0 - z / 2.0, z, z); if let Some(p) = icon(&icon_key(a), 96) { c.img(&p, b, 1.0); } else { c.rr(b, ri(12.0), t.ov(0.07)); } let two = measure(&a.name, ts(11.5).wrap().c(), v.w - 12.0).1 > 18.0; c.text(&a.name, rc(v.x + 6.0, v.y + 67.0, v.w - 12.0, if two { 32.0 } else { 17.0 }), ts(11.5).wrap().c(), t.text.a(0.92)); });
                    if h.click { run = Some((a.clone(), r, off)); } if h.rclick { let a = a.clone(); later(move |q| q.app_menu(a)); }
                }
            }
            c.unclip(); u.set_clip(None);
            if *page != page0 || *all != all0 { u.start_anim(id("pg", *page as usize), if *all { 40.0 } else { 90.0 }, 0.0, 260.0, 22.0); }
            // footer
            let fy = sh - 62.0; c.rr(rc(0.0, fy, SW, 1.0), 0.0, t.line()); let cy = fy + 31.0; let av = rc(26.0, cy - 17.0, 34.0, 34.0); if let Some(p) = &user.pic { c.img_round(p, av, 17.0, 1.0); } else { c.rr_diag(av, 17.0, t.accent, t.accent2); c.text(&user.name.chars().next().unwrap_or('?').to_uppercase().to_string(), av, ts(15.0).semi().c(), t.on_accent); } c.text(&user.name, rc(72.0, fy, 300.0, 62.0), ts(13.5).semi(), t.text);
            for (n, g) in ["\u{E7E8}", "\u{E713}", "\u{EC50}"].into_iter().enumerate() { if icon_btn(c, u, id("ft", n), SW - 40.0 - n as f32 * 44.0, cy, 40.0, g, 16.5, t.text) { match n { 0 => later(|a| a.power_menu()), 1 => { open("ms-settings:", None); close = true; } _ => { open("explorer.exe", None); close = true; } } } }
        });
        if let Some((a, r, o)) = run { self.go(&a, r, o); close = true; } if close { self.pop.close(); } r
    }
}

// ================================================================ notifications
pub type Act = Option<Box<dyn FnOnce(&mut crate::App)>>;
pub const TOAST_W: f32 = 352.0;
pub struct Toast { pub pop: Popup, pub app: String, pub title: String, body: String, logo: Option<Pic>, glyph: &'static str, act: Act, until: Instant, y: Spring, shake: Spring, first: bool }
impl Toast {
    fn height(b: &str) -> f32 { 66.0 + if b.trim().is_empty() { 0.0 } else { measure(b, ts(12.5).wrap(), 264.0).1.min(52.0) } }
    pub fn new(logo: Option<Pic>, app: &str, title: &str, body: &str, glyph: &'static str, act: Act, s: f32) -> Option<Toast> {
        let mut pop = Popup::new("Mistral Shell Notification", TOAST_W, Self::height(body), -8000, 0, s, 0.85, 1.0, WinOpts::default())?; pop.rad = rad(20.0); pop.slide = if cfg().toast_y < 0.5 { -46.0 } else { 46.0 }; pop.k = Spring::new(0.0, 260.0, 17.0); pop.k.to = 1.0; pop.win.hit_area(rc(PAD, PAD, pop.cw, pop.ch));
        Some(Toast { pop, app: app.into(), title: title.into(), body: body.into(), logo, glyph, act, until: Instant::now() + std::time::Duration::from_secs(6), y: Spring::new(0.0, 260.0, 24.0), shake: Spring::new(1.0, 420.0, 12.0), first: true })
    }
    pub fn update(&mut self, logo: Option<Pic>, body: &str) { if logo.is_some() { self.logo = logo; } self.body = body.into(); let (w, s) = (self.pop.win.w, self.pop.win.scale); self.pop.ch = Self::height(body); let (x, y) = (self.pop.win.x, self.pop.win.y); self.pop.win.place(x, y, w, ((self.pop.ch + 2.0 * PAD) * s) as i32); self.pop.win.hit_area(rc(PAD, PAD, self.pop.cw, self.pop.ch)); self.until = Instant::now() + std::time::Duration::from_secs(6); self.shake.vel = 1.6; self.pop.dirty = true; }
    pub fn target(&mut self, right: i32, y: i32) { let p = (PAD * self.pop.win.scale) as i32; let (w, h) = (self.pop.win.w, self.pop.win.h); if self.first { self.first = false; self.y.snap(y as f64); self.pop.win.place(right - w + p, y - p, w, h); self.pop.win.show(false); } else { self.y.to = y as f64; let yy = self.pop.win.y; self.pop.win.place(right - w + p, yy, w, h); } }
    pub fn frame(&mut self, dt: f64) -> bool {
        if self.y.step(dt) { let p = (PAD * self.pop.win.scale) as i32; let w = &mut self.pop.win; let (x, ww, h) = (w.x, w.w, w.h); w.place(x, self.y.v as i32 - p, ww, h); self.pop.dirty = true; } if self.shake.step(dt) { self.pop.dirty = true; }
        let n = Instant::now(); if self.pop.ui.inside { self.until = self.until.max(n + std::time::Duration::from_secs(2)); } if n >= self.until { self.pop.close(); } else { wake((self.until - n).as_millis() as u64 + 1); }
        let (w, h, k, me) = (self.pop.cw, self.pop.ch, self.shake.f(), &self.title); let (app, body, logo, g) = (&self.app, &self.body, &self.logo, self.glyph); let (mut close, mut go) = (false, false);
        let r = self.pop.frame(dt, |c, u| { let t = th(); let b = rc(0.0, 0.0, w, h);
            let x = rc(w - 34.0, 9.0, 25.0, 25.0); let xh = u.hit(id("x", 0), x); let ah = u.hit(id("card", 0), b); c.rr(b, rad(20.0), t.ov(0.04 * ah.hov)); let i = rc(14.0, 13.0, 44.0, 44.0);
            squish(c, i, k, || match logo { Some(p) => c.img_round(p, i, ri(12.0), 1.0), None => { c.rr_diag(i, ri(13.0), t.accent, t.accent2); c.glyph(g, i.cx(), i.cy(), 20.0, t.on_accent); } });
            c.text(app, rc(70.0, 11.0, w - 112.0, 16.0), ts(11.0), t.sub); c.text(me, rc(70.0, 28.0, w - 88.0, 20.0), ts(14.0).semi(), t.text); if !body.is_empty() { c.text(body, rc(70.0, 50.0, 264.0, h - 60.0), ts(12.5).wrap(), t.text.a(0.82)); }
            c.rr(x, ri(12.0), t.ov(0.12 * xh.hov)); c.glyph("\u{E8BB}", x.cx(), x.cy(), 9.0, t.text.a(ah.hov.max(xh.hov))); if xh.click || ah.rclick { close = true; } else if ah.click { close = true; go = true; }
        });
        if go { if let Some(f) = self.act.take() { later(f); } } if close { self.pop.close(); } r
    }
}
#[link(name = "advapi32")]
unsafe extern "system" { fn ConvertSidToStringSidW(sid: *mut std::ffi::c_void, out: *mut windows::core::PWSTR) -> i32; }
