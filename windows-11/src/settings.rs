//! Settings window: sections on the left, cards with switches and sliders on the right. Every change is live.
use crate::base::*;
use crate::dock::Snap;
use crate::gfx::*;
use crate::fxbg::Fx;
use crate::live::NOTIF_DENIED;
use crate::panels::{scroll, sspring};
use crate::ui::*;
use crate::update::{self, Up};
use std::sync::atomic::Ordering;
use std::time::Instant;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const W: f32 = 1380.0; const H_: f32 = 664.0; const SIDE: f32 = 214.0;
/// Width of the part with the ordinary settings; the layout preview takes the rest.
const MID: f32 = 880.0;
type B = Box<dyn Fn(&mut Cfg) -> &mut bool>;
type F = Box<dyn Fn(&mut Cfg) -> &mut f64>;
enum Row { Sw(&'static str, &'static str, Option<&'static str>, B), Sl(&'static str, &'static str, f64, f64, f64, fn(f64) -> String, F, bool), Act(&'static str, &'static str, Option<&'static str>, fn(&mut crate::App)), Auto }
enum Card { Mode, Rows(&'static str, Vec<Row>), Themes(bool), Accents, Langs, Mons, Reset, About, Update }
pub struct Settings { pub pop: Popup, pub sec: usize, scr: Spring, drag: Option<(i32, i32)>, pub rebuild_at: Option<Instant>, armed: Option<Instant>, part: usize, mons: Vec<Mon>, auto: bool, board: crate::layout::Board, snap: Snap }
const SECS: [(&str, &str); 9] = [("\u{E790}", "s.look"), ("\u{E8A9}", "s.hud"), ("\u{ECA5}", "s.widgets"), ("\u{E80F}", "s.shell"), ("\u{EA8F}", "s.notif"), ("\u{EC4F}", "s.musicSec"), ("\u{F272}", "s.island"), ("\u{EB51}", "s.pets"), ("\u{E770}", "s.system")];
fn pct(v: f64) -> String { format!("{}%", (v * 100.0).round()) }
fn sw(g: &'static str, t: &'static str, s: Option<&'static str>, f: impl Fn(&mut Cfg) -> &mut bool + 'static) -> Row { Row::Sw(g, t, s, Box::new(f)) }
fn cards(sec: usize) -> Vec<Card> {
    use Row::*;
    match sec {
        0 => vec![Card::Mode, Card::Themes(true), Card::Themes(false), Card::Accents, Card::Rows("", vec![
            Sl("\u{E740}", "s.iconSize", 18.0, 64.0, 1.0, |v| format!("{} px", v.round()), Box::new(|c| &mut c.icon_size), true), Sl("\u{E71E}", "s.magnify", 1.0, 1.9, 0.01, |v| pct(v - 1.0), Box::new(|c| &mut c.magnification), false),
            Sl("\u{E71A}", "s.round", 0.0, 40.0, 1.0, |v| if v < 0.5 { t("s.square").into() } else { format!("{} px", v.round()) }, Box::new(|c| &mut c.corner_radius), false), Sl("\u{E9E9}", "s.wave", 0.0, 2.0, 0.01, |v| if v < 0.02 { t("s.off").into() } else { pct(v) }, Box::new(|c| &mut c.wave_strength), false),
        ]), Card::Rows("", vec![sw("\u{E945}", "s.launchAnim", Some("s.launchAnimSub"), |c| &mut c.launch_animation), sw("\u{E737}", "s.windowAnim", Some("s.windowAnimSub"), |c| &mut c.window_animations), sw("\u{E790}", "s.themeAnim", Some("s.themeAnimSub"), |c| &mut c.theme_anim), sw("\u{EB42}", "s.liquid", Some("s.liquidSub"), |c| &mut c.liquid), sw("\u{E753}", "s.snow", Some("s.snowSub"), |c| &mut c.snow)])],
        1 => vec![Card::Rows("", vec![sw("\u{E721}", "s.search", None, |c| &mut c.show_search), sw("\u{E70E}", "s.tray", Some("s.traySub"), |c| &mut c.show_tray), sw("\u{E701}", "s.network", Some("s.networkSub"), |c| &mut c.show_network), sw("\u{E995}", "s.volume", Some("s.volumeSub"), |c| &mut c.show_volume), sw("\u{E8B7}", "s.shelf", Some("s.shelfSub"), |c| &mut c.show_shelf), sw("\u{E720}", "mic.title", Some("mic.sub"), |c| &mut c.show_mic), sw("\u{E83F}", "s.battery", Some("s.batterySub"), |c| &mut c.show_battery)]),
            Card::Rows("", vec![sw("\u{E823}", "s.clock", None, |c| &mut c.show_clock), sw("\u{E787}", "s.date", None, |c| &mut c.show_date), sw("\u{E916}", "s.seconds", None, |c| &mut c.show_seconds)]), Card::Rows("", vec![sw("\u{E7B3}", "s.previews", Some("s.previewsSub"), |c| &mut c.show_previews)])],
        2 => vec![Card::Rows("", WIDGETS.iter().map(|w| { let ty = w.ty; sw(w.glyph, w.title, Some(w.sub), move |c| { let i = c.widgets.iter().position(|x| x.r#type == ty).unwrap_or(0); &mut c.widgets[i].enabled }) }).collect()), Card::Rows("", vec![Act("\u{E72C}", "w.reset", Some("w.resetSub"), |a| { for w in &mut cfg().widgets { w.docked = false; w.x = None; w.y = None; } cfg().dock_x = 0.5; cfg().toast_x = 1.0; cfg().toast_y = 1.0; cfg().save(); a.rebuild_dock(); })])],
        3 => vec![Card::Rows("", vec![sw("\u{E8FC}", "s.customStart", Some("s.customStartSub"), |c| &mut c.custom_start), sw("\u{E765}", "s.winKey", Some("s.winKeySub"), |c| &mut c.win_key_opens_start), sw("\u{E9E9}", "s.customQp", Some("s.customQpSub"), |c| &mut c.custom_quick_panel)])],
        4 => vec![Card::Rows("", vec![sw("\u{EA8F}", "s.notifOn", Some("s.notifOnSub"), |c| &mut c.notifications), sw("\u{E8BD}", "s.notifApps", Some(if NOTIF_DENIED.load(Ordering::Relaxed) { "s.notifAppsDenied" } else { "s.notifAppsSub" }), |c| &mut c.notify_apps), sw("\u{E7ED}", "s.quiet", Some("s.quietSub"), |c| &mut c.quiet_windows), sw("\u{E83F}", "s.notifSystem", None, |c| &mut c.notify_system)]),
            Card::Rows("", vec![Act("\u{E7E7}", "s.notifTest", None, |a| a.toast(None, "Mistral Shell", "Mistral Shell", t("n.test"), "\u{E735}", None))])],
        5 => vec![Card::Rows("", vec![sw("\u{E9E9}", "s.bass", Some("s.bassSub"), |c| &mut c.bass_react), Sl("\u{E995}", "s.bassAmount", 0.2, 2.0, 0.01, pct, Box::new(|c| &mut c.bass_strength), false), sw("\u{E8D6}", "s.bassOnlyMusic", Some("s.bassOnlyMusicSub"), |c| &mut c.bass_only_music)])],
        6 => vec![Card::Rows("", vec![sw("\u{F272}", "s.island", Some("s.islandSub"), |c| &mut c.island), Sl("\u{E740}", "i.size", 60.0, 160.0, 5.0, |v| format!("{} %", v.round()), Box::new(|c| &mut c.isl_size), true), sw("\u{E8D6}", "i.music", Some("i.musicSub"), |c| &mut c.isl_music), sw("\u{E8BD}", "i.lyrics", Some("i.lyricsSub"), |c| &mut c.isl_lyrics), sw("\u{E995}", "i.sys", Some("i.sysSub"), |c| &mut c.isl_sys), sw("\u{E8A5}", "i.files", Some("i.filesSub"), |c| &mut c.isl_files), sw("\u{E99A}", "i.ai", Some("i.aiSub"), |c| &mut c.isl_ai), sw("\u{EA8F}", "i.notif", Some("i.notifSub"), |c| &mut c.isl_notif)]),
            Card::Rows("", vec![Act("\u{E7E7}", "s.notifTest", None, |a| a.pill_test(0))])],
        7 => vec![Card::Rows("", vec![sw("\u{EB51}", "p.rabbit", Some("p.rabbitSub"), |c| &mut c.pet_rabbit), sw("\u{EB51}", "p.panda", Some("p.pandaSub"), |c| &mut c.pet_panda), sw("\u{EB51}", "p.capy", Some("p.capySub"), |c| &mut c.pet_capy)]),
            Card::Rows("", vec![Sl("\u{E740}", "p.size", 60.0, 180.0, 5.0, |v| format!("{} %", v.round()), Box::new(|c| &mut c.pet_size), false), Act("\u{E82F}", "p.how", Some("p.howSub"), |a| for p in &mut a.pets { p.force(8) })])],
        _ => vec![Card::Update, Card::Langs, Card::Mons, Card::Rows("", vec![sw("\u{E8A0}", "menu.hideTaskbar", Some("s.hideTaskbarSub"), |c| &mut c.hide_windows_taskbar), Act("\u{E765}", "s.barKey", Some("s.barKeySub"), |a| a.toggle_bar()), Row::Auto]), Card::Reset, Card::About],
    }
}
const CW: f32 = MID - SIDE - 48.0; const CX: f32 = SIDE + 24.0;
fn sub_h(s: &Option<&'static str>) -> f32 { s.map_or(0.0, |s| measure(t(s), ts(11.5).wrap(), CW - 140.0).1) }
fn row_h(r: &Row) -> f32 { match r { Row::Sw(_, _, s, _) | Row::Act(_, _, s, _) => 48.0 + if s.is_some() { sub_h(s) } else { 0.0 }, Row::Sl(..) => 66.0, Row::Auto => 48.0 } }
fn lang_rows() -> Vec<Vec<(String, String, f32)>> { let mut v = vec![("auto".to_string(), t1("s.langAuto", NATIVE[sys_lang()]))]; v.extend(CODES.iter().zip(NATIVE).map(|(c, n)| (c.to_string(), n.to_string()))); let mut out = vec![vec![]]; let mut x = 0.0; for (c, n) in v { let w = text_w(&n, ts(13.0).semi()) + 32.0; if x + w > CW - 32.0 { out.push(vec![]); x = 0.0; } x += w + 8.0; out.last_mut().unwrap().push((c, n, w)); } out }
impl Settings {
    pub fn new(sec: usize) -> Option<Settings> {
        let (x, y) = cursor(); let m = mon_at(x, y); let s = m.scale.min((m.work.bottom - m.work.top) as f32 / (H_ + 20.0)).min((m.work.right - m.work.left) as f32 / (W + 20.0)); let px = m.work.left + ((m.work.right - m.work.left) - (W * s) as i32) / 2; let py = m.work.top + ((m.work.bottom - m.work.top) - (H_ * s) as i32) / 2;
        let mut pop = Popup::new("Mistral Shell", W, H_, px, py, s, 0.5, 0.5, WinOpts { activate: true, topmost: false, taskbar: true, ..Default::default() })?; pop.win.show(true); activate(pop.h()); pop.rad = rad(22.0);
        Some(Settings { pop, sec, scr: sspring(), drag: None, rebuild_at: None, armed: None, part: day_part(), mons: monitors(), auto: autostart(), board: Default::default(), snap: Default::default() })
    }
    pub fn input(&mut self, e: &Ev) {
        self.pop.input(e); let u = &self.pop.ui; match e { Ev::Down(_, 0, x, y) if u.my < 56.0 && u.mx < W - 60.0 && u.my > 0.0 => { self.drag = Some((*x as i32, *y as i32)); } Ev::Move(..) => if let Some(d) = self.drag { let c = cursor(); let w = &mut self.pop.win; let (a, b) = (w.w, w.h); w.place(c.0 - d.0, c.1 - d.1, a, b); }, Ev::Up(..) | Ev::Lost(_) => self.drag = None, _ => {} }
    }
    pub fn displays(&mut self) { self.mons = monitors(); self.pop.dirty = true; }
    pub fn frame(&mut self, dt: f64, snap: Snap) -> bool {
        if snap != self.snap { self.snap = snap; self.pop.dirty = true; } let (snap, board) = (&self.snap, &mut self.board);
        self.pop.rad = rad(22.0); if self.armed.is_some_and(|a| a.elapsed().as_secs() >= 4) { self.armed = None; self.pop.dirty = true; } else if self.armed.is_some() { wake(500); }
        let part = &mut self.part; let (sec, scr, armed, rebuild, mons, auto) = (&mut self.sec, &mut self.scr, &mut self.armed, &mut self.rebuild_at, &self.mons, &mut self.auto); let mut close = false; let mut changed = false; let rd = self.pop.rad;
        let r = self.pop.frame(dt, |c, u| {
            let t = th(); if u.keys.contains(&VK_ESCAPE.0) { close = true; }
            // sidebar
            c.clip(rc(0.0, 0.0, SIDE, H_)); c.rr(rc(0.0, 0.0, SIDE + 60.0, H_), rd, if t.light { rgba(20, 24, 40, 0.05) } else { rgba(0, 0, 0, 0.20) }); c.unclip(); c.rr(rc(SIDE, 0.0, 1.0, H_), 0.0, t.line());
            if let Some(p) = crate::layout::logo() { c.img(&p, rc(12.0, 14.0, 54.0, 54.0), 1.0); }
            c.text("Mistral Shell", rc(72.0, 21.0, 140.0, 24.0), ts(16.0).bold().disp(), t.text); c.text(&update::short(update::VER), rc(72.0, 42.0, 140.0, 16.0), ts(11.0), t.sub);
            let my = u.anim(id("navy", 0), *sec as f32, 420.0, 28.0); c.rr(rc(12.0, 84.0 + my * 44.0, SIDE - 24.0, 40.0), ri(12.0), t.accent.a(0.17)); c.rr(rc(12.0, 95.0 + my * 44.0, 3.0, 18.0), 1.5, t.accent);
            for (n, (g, k)) in SECS.iter().enumerate() { let r = rc(12.0, 84.0 + n as f32 * 44.0, SIDE - 24.0, 40.0); let h = u.hit(id("nav", n), r); let on = *sec == n; squish(c, r, 1.0 - 0.03 * h.press, || { if !on { c.rr(r, ri(12.0), t.ov(0.07 * h.hov)); } c.glyph(g, r.x + 25.0, r.cy(), 16.0, if on { t.accent } else { t.text.a(0.8) }); c.text(crate::base::t(k), rc(r.x + 48.0, r.y, r.w - 52.0, r.h), if on { ts(13.5).semi() } else { ts(13.5) }, t.text); }); if h.click && !on { *sec = n; scr.snap(0.0); u.start_anim(id("page", 0), 26.0, 0.0, 280.0, 24.0); } }
            c.text(crate::base::t(SECS[*sec].1), rc(CX, 20.0, 480.0, 34.0), ts(21.0).semi().disp(), t.text);
            let x = rc(W - 48.0, 18.0, 32.0, 32.0); let xh = u.hit(id("close", 0), x); squish(c, x, xh.k(), || { c.rr(x, ri(10.0), RED.a(0.9 * xh.hov)); c.glyph("\u{E8BB}", x.cx(), x.cy(), 11.0, t.text); }); if xh.click { close = true; }
            // content
            crate::layout::draw(c, u, rc(MID, 0.0, W - MID, H_), snap, board, &mut changed);
            let area = rc(SIDE + 1.0, 64.0, MID - SIDE - 1.0, H_ - 66.0); c.clip(area); u.set_clip(Some(area)); let cs = cards(*sec); let lr = lang_rows(); let cd = |c: &Cv, r: Rc4| { c.rr(r, ri(15.0), t.ov(0.055)); c.stroke(r, ri(15.0), t.ov(0.06), 1.0); };
            let daily = cfg().theme_mode == "daily"; let ch = |k: &Card| match k { Card::Mode => 34.0 + 36.0 + 24.0 + if daily { 96.0 } else { 0.0 }, Card::Rows(_, r) => r.iter().map(row_h).sum::<f32>() + 8.0, Card::Themes(a) => 34.0 + (PRESETS.iter().filter(|p| (p.fx != Fx::No) == *a).count() as f32 / 4.0).ceil() * 92.0, Card::Accents => 34.0 + 44.0, Card::Langs => 34.0 + lr.len() as f32 * 40.0, Card::Mons => 34.0 + 62.0 + if mons.len() > 1 { 110.0 } else { -20.0 }, Card::Reset => 64.0, Card::About => 24.0, Card::Update => 116.0 + if let Up::New { notes, .. } = update::state() { if notes.trim().is_empty() { 0.0 } else { 64.0 } } else { 0.0 } };
            let tot: f32 = cs.iter().map(|k| ch(k) + 14.0).sum::<f32>() + 12.0; let off = scroll(c, u, area, tot, scr); let slide = u.anim(id("page", 0), 0.0, 280.0, 24.0); c.push(mmove(0.0, slide)); let mut y = area.y + 4.0 - off;
            let title = |c: &Cv, k: &str, y: f32| c.text(crate::base::t(k), rc(CX + 2.0, y, CW, 26.0), ts(12.5).semi(), t.sub);
            for (ci, k) in cs.iter().enumerate() {
                let h = ch(k); let r = rc(CX, y, CW, h); y += h + 14.0; if r.b() < area.y - 30.0 || r.y > area.b() + 30.0 { continue; }
                match k {
                    Card::Rows(_, rows) => { cd(c, r); let mut ry = r.y + 4.0; for (ri_, row) in rows.iter().enumerate() {
                        let rr = rc(r.x, ry, r.w, row_h(row)); ry += rr.h; if ri_ > 0 { c.rr(rc(r.x + 50.0, rr.y, r.w - 66.0, 1.0), 0.0, t.ov(0.055)); } let i = id("set", *sec * 1000 + ci * 100 + ri_);
                        let lab = |c: &Cv, g: &str, k: &str, s: &Option<&'static str>| { c.glyph(g, rr.x + 27.0, rr.cy(), 16.0, t.text.a(0.85)); let sh = if s.is_some() { rr.h - 48.0 } else { 0.0 }; let ty = rr.cy() - (19.0 + sh) / 2.0; c.text(crate::base::t(k), rc(rr.x + 52.0, ty, CW - 140.0, 19.0), ts(13.5), t.text); if let Some(s) = s { c.text(crate::base::t(s), rc(rr.x + 52.0, ty + 19.5, CW - 140.0, sh + 2.0), ts(11.5).wrap(), t.sub); } };
                        match row {
                            Row::Sw(g, k, s, f) => { let hh = u.hit(i, rr); c.rr(rr.grow(-3.0), ri(12.0), t.ov(0.035 * hh.hov)); lab(c, g, k, s); let v = f(cfg()); if hh.click { *v = !*v; changed = true; } switch(c, u, i, rr.r() - 58.0, rr.cy(), *v, hh); }
                            Row::Auto => { let hh = u.hit(i, rr); c.rr(rr.grow(-3.0), ri(12.0), t.ov(0.035 * hh.hov)); lab(c, "\u{E7E8}", "menu.autostart", &None); if hh.click { *auto = !*auto; set_autostart(*auto); } switch(c, u, i, rr.r() - 58.0, rr.cy(), *auto, hh); }
                            Row::Act(g, k, s, f) => { let hh = u.hit(i, rr); squish(c, rr, 1.0 - 0.02 * hh.press, || { c.rr(rr.grow(-3.0), ri(12.0), t.ov(0.06 * hh.hov)); lab(c, g, k, s); c.glyph("\u{E76C}", rr.r() - 30.0, rr.cy(), 11.0, t.sub); }); if hh.click { later(*f); } }
                            Row::Sl(g, k, lo, hi, st, fmt, f, rb) => { c.glyph(g, rr.x + 27.0, rr.y + 23.0, 16.0, t.text.a(0.85)); c.text(crate::base::t(k), rc(rr.x + 52.0, rr.y + 12.0, 320.0, 22.0), ts(13.5), t.text); let v = f(cfg()); if let Some(n) = slider(c, u, i, rc(rr.x + 54.0, rr.y + 40.0, rr.w - 78.0, 16.0), ((*v - lo) / (hi - lo)) as f32) { let q = ((lo + (hi - lo) * n as f64) / st).round() * st; let q = (q * 100.0).round() / 100.0; if q != *v { *v = q; if *rb { *rebuild = Some(Instant::now() + std::time::Duration::from_millis(350)); } else { changed = true; } } } c.text(&fmt(*v), rc(rr.r() - 124.0, rr.y + 12.0, 100.0, 22.0), ts(12.5).semi().r(), t.sub); }
                        }
                    } }
                    Card::Mode => {
                        title(c, "tm.title", r.y); let mut x = CX;
                        for (n, (m, k)) in [("manual", "tm.manual"), ("daily", "tm.daily"), ("cover", "tm.cover")].into_iter().enumerate() { let l = crate::base::t(k); let w = text_w(l, ts(13.0).semi()) + 32.0; if chip(c, u, id("tmode", n), rc(x, r.y + 30.0, w, 32.0), l, cfg().theme_mode == m) && cfg().theme_mode != m { cfg().theme_mode = m.into(); *part = day_part(); changed = true; } x += w + 8.0; }
                        c.text(crate::base::t(match cfg().theme_mode.as_str() { "daily" => "tm.dailySub", "cover" => "tm.coverSub", _ => "tm.manualSub" }), rc(CX + 2.0, r.y + 66.0, CW, 20.0), ts(11.5), t.sub);
                        if daily { let tw = (CW - 30.0) / 4.0; let now_ = day_part(); for n in 0..4 {
                            let b = rc(CX + n as f32 * (tw + 10.0), r.y + 94.0, tw, 92.0); let h = u.hit(id("tslot", n), b); let k = u.anim(id("tslk", n), (*part == n) as u8 as f32, 420.0, 30.0).clamp(0.0, 1.0); let p = PRESETS.iter().find(|p| p.name == cfg().day_themes[n]).unwrap_or(&PRESETS[0]);
                            squish(c, b, h.k(), || { c.rr(b, ri(14.0), t.ov(0.055 + 0.05 * h.hov)); let s = rc(b.x + 7.0, b.y + 7.0, b.w - 14.0, 34.0); c.rr_diag(s, ri(10.0), p.accent.mix(p.bot, 0.55), p.top.mix(p.accent2(), 0.25)); crate::fxbg::paint(c, s, Sh::Rr(s, ri(10.0)), p.fx, &p.c, 0.95, 0.42, cfg().theme_anim);
                                c.glyph(["\u{EC8A}", "\u{E706}", "\u{EA80}", "\u{E708}"][n], s.cx(), s.cy(), 17.0, WHITE.a(0.95)); c.text(&format!("{}  {}–{}", crate::base::t(["tm.d0", "tm.d1", "tm.d2", "tm.d3"][n]), DAY_AT[n], DAY_AT[n + 1]), rc(b.x, b.y + 45.0, b.w, 20.0), ts(12.0).semi().c(), if now_ == n { t.accent } else { t.text }); c.text(crate::base::t(&format!("theme.{}", p.name)), rc(b.x, b.y + 65.0, b.w, 18.0), ts(11.0).c(), t.sub); if k > 0.0 { c.stroke(b, ri(14.0), t.accent.a(k), 2.0); } });
                            if h.click { *part = n; } } }
                    }
                    Card::Themes(live) => { title(c, if *live { "s.themeLive" } else { "s.theme" }, r.y); let tw = (CW - 30.0) / 4.0; for (n, (ix, p)) in PRESETS.iter().enumerate().filter(|(_, p)| (p.fx != Fx::No) == *live).enumerate() {
                        let b = rc(CX + (n % 4) as f32 * (tw + 10.0), r.y + 30.0 + (n / 4) as f32 * 92.0, tw, 84.0); if b.b() < area.y || b.y > area.b() { continue; } let n = ix; let h = u.hit(id("theme", n), b); let on = if daily { cfg().day_themes[*part] == p.name } else { cfg().theme.as_deref() == Some(p.name) }; let k = u.anim(id("thk", n), on as u8 as f32, 420.0, 30.0).clamp(0.0, 1.0); let q = Theme::preset(p, None, true);
                        squish(c, b, h.k(), || { c.rr(b, ri(14.0), t.ov(0.055 + 0.05 * h.hov)); let s = rc(b.x + 7.0, b.y + 7.0, b.w - 14.0, 48.0); c.rr_diag(s, ri(10.0), p.accent.mix(p.bot, 0.55), p.top.mix(p.accent2(), 0.25)); crate::fxbg::paint(c, s, Sh::Rr(s, ri(10.0)), p.fx, &p.c, 0.95, 0.42, cfg().theme_anim); let d = rc(s.x + 12.0, s.b() - 24.0, s.w - 24.0, 17.0); c.rr_grad(d, ri(6.0), &q.glass(1.0), false); c.stroke(d, ri(6.0), q.ov(0.25), 1.0); for (i, cl) in [q.accent, q.text.a(0.9), q.text.a(0.6), q.text.a(0.35)].into_iter().enumerate() { c.rr(rc(d.x + 7.0 + i as f32 * 12.0, d.y + 5.0, 7.0, 7.0), 2.2, cl); } c.text(crate::base::t(&format!("theme.{}", p.name)), rc(b.x, b.y + 58.0, b.w, 22.0), ts(12.0).semi().c(), t.text); if k > 0.0 { c.stroke(b, ri(14.0), t.accent.a(k), 2.0); } });
                        if h.click { if daily { cfg().day_themes[*part] = p.name.into(); } else { cfg().theme = Some(p.name.into()); cfg().accent = None; } changed = true; } } }
                    Card::Accents => { title(c, "s.accent", r.y); for (n, a) in ACCENTS.iter().enumerate() { let col = Col::hex(a).unwrap(); let (cx, cy) = (CX + 18.0 + n as f32 * 44.0, r.y + 50.0); let h = u.hit(id("acc", n), rc(cx - 19.0, cy - 19.0, 38.0, 38.0)); let on = cfg().accent.as_deref().is_some_and(|x| x.eq_ignore_ascii_case(a)); let k = u.anim(id("ack", n), on as u8 as f32, 420.0, 22.0); let q = 13.0 + 1.5 * h.hov - 2.0 * h.press; c.circle(cx, cy, q - 1.5 * k, col); c.ring(cx, cy, q, t.ov(0.18), 1.0); if k > 0.02 { c.ring(cx, cy, q + 3.5, t.text.a(k.min(1.0)), 2.0); } if h.click { cfg().accent = Some(a.to_string()); changed = true; } } }
                    Card::Langs => { title(c, "s.language", r.y); let mut n = 0; for (l, v) in lr.iter().enumerate() { let mut x = CX; for (code, label, w) in v { if chip(c, u, id("lang", n), rc(x, r.y + 30.0 + l as f32 * 40.0, *w, 32.0), label, cfg().language.as_deref().unwrap_or("auto") == code) { cfg().language = Some(code.clone()); changed = true; } x += w + 8.0; n += 1; } } }
                    Card::Mons => { title(c, "s.monitor", r.y); let b = rc(r.x, r.y + 30.0, r.w, r.h - 34.0); cd(c, b); c.text(crate::base::t(if mons.len() > 1 { "s.monitorSub" } else { "s.oneMonitor" }), rc(b.x + 18.0, b.y + 10.0, b.w - 36.0, 40.0), ts(12.0).wrap(), t.sub);
                        if mons.len() > 1 { let (x0, y0) = (mons.iter().map(|m| m.full.left).min().unwrap() as f32, mons.iter().map(|m| m.full.top).min().unwrap() as f32); let (x1, y1) = (mons.iter().map(|m| m.full.right).max().unwrap() as f32, mons.iter().map(|m| m.full.bottom).max().unwrap() as f32); let k = (420.0 / (x1 - x0)).min(108.0 / (y1 - y0)); let ox = b.cx() - (x1 - x0) * k / 2.0; let cur = target_mon().dev;
                            for (n, m) in mons.iter().enumerate() { let q = rc(ox + (m.full.left as f32 - x0) * k, b.y + 42.0 + (m.full.top as f32 - y0) * k, (m.full.right - m.full.left) as f32 * k, (m.full.bottom - m.full.top) as f32 * k).grow(-3.0); let h = u.hit(id("mon", n), q); let on = m.dev == cur; squish(c, q, h.k(), || { c.rr(q, ri(9.0), if on { t.accent } else { t.ov(0.10 + 0.08 * h.hov) }); let col = if on { t.on_accent } else { t.text }; c.text(&m.num.to_string(), rc(q.x, q.y, q.w, q.h - 14.0), ts(24.0).bold().c(), col); let s = if m.primary { crate::base::t("s.primary").to_string() } else { m.name.clone().unwrap_or_default() }; c.text(&s, rc(q.x + 4.0, q.b() - 24.0, q.w - 8.0, 16.0), ts(10.5).c(), col); }); if h.click && !on { cfg().monitor = if m.primary { None } else { Some(m.dev.clone()) }; cfg().save(); later(|a| a.rebuild_dock()); } } } }
                    Card::Update => {
                        cd(c, r); let st = update::state(); let b = rc(r.x, r.y, r.w, 62.0); if let Some(p) = crate::layout::logo() { c.img(&p, rc(b.x + 10.0, b.y + 10.0, 42.0, 42.0), 1.0); } let new = matches!(st, Up::New { .. });
                        let (hd, sb) = match &st { Up::New { ver, .. } => (t1("u.new", update::short(ver)), t1("u.have", update::short(update::VER))), Up::Load(v) => (t1("u.new", update::short(v)), t1("u.load", update::PCT.load(Ordering::Relaxed))), Up::Busy => (format!("Mistral Shell {}", update::short(update::VER)), crate::base::t("u.busy").into()), Up::Latest => (format!("Mistral Shell {}", update::short(update::VER)), crate::base::t("u.latest").into()), Up::Fail(k) => (format!("Mistral Shell {}", update::short(update::VER)), crate::base::t(k).into()), Up::Idle => (format!("Mistral Shell {}", update::short(update::VER)), crate::base::t("u.idle").into()) };
                        c.text(&hd, rc(b.x + 64.0, b.y + 11.0, 330.0, 21.0), ts(14.0).semi(), t.text); c.text(&sb, rc(b.x + 64.0, b.y + 32.0, CW - 250.0, 18.0), ts(11.5), t.sub);
                        if let Up::Load(_) = st { let k = u.anim(id("upk", 0), update::PCT.load(Ordering::Relaxed) as f32 / 100.0, 200.0, 28.0).clamp(0.0, 1.0); let z = rc(b.r() - 176.0, b.cy() - 3.0, 160.0, 6.0); c.rr(z, 3.0, t.ov(0.14)); c.rr(rc(z.x, z.y, z.w * k, 6.0), 3.0, t.accent); }
                        else { let l = crate::base::t(if new { "u.install" } else { "u.check" }); let w = text_w(l, ts(13.0).semi()) + 36.0; let z = rc(b.r() - w - 14.0, b.cy() - 16.0, w, 32.0); let h = u.hit(id("upd", 0), z); let k = u.anim(id("updk", 0), new as u8 as f32, 300.0, 28.0).clamp(0.0, 1.0); squish(c, z, h.k(), || { c.rr(z, ri(11.0), t.ov(0.09 + 0.06 * h.hov).mix(t.accent.mix(WHITE, 0.14 * h.hov), k)); c.text(l, z, ts(13.0).semi().c(), t.text.mix(t.on_accent, k)); }); if h.click { if new { update::install(); } else { update::check(false); } } }
                        let mut y = b.b(); if let Up::New { notes, .. } = &st { if !notes.trim().is_empty() { c.clip(rc(r.x, y, r.w, 58.0)); c.text(notes.trim(), rc(r.x + 64.0, y, r.w - 84.0, 58.0), ts(11.5).wrap(), t.sub); c.unclip(); y += 64.0; } }
                        c.rr(rc(r.x + 50.0, y, r.w - 66.0, 1.0), 0.0, t.ov(0.055)); let z = rc(r.x, y + 1.0, r.w, 50.0); let hh = u.hit(id("upa", 0), z); c.rr(z.grow(-3.0), ri(12.0), t.ov(0.035 * hh.hov)); c.glyph("\u{E895}", z.x + 27.0, z.cy(), 16.0, t.text.a(0.85)); c.text(crate::base::t("u.auto"), rc(z.x + 52.0, z.y, CW - 140.0, z.h), ts(13.5), t.text); if hh.click { cfg().update_auto = !cfg().update_auto; changed = true; } switch(c, u, id("upa", 0), z.r() - 58.0, z.cy(), cfg().update_auto, hh);
                    }
                    Card::Reset => { let h = u.hit(id("reset", 0), r); squish(c, r, h.k(), || { c.rr(r, ri(15.0), RED.a(if armed.is_some() { 0.45 } else { 0.13 + 0.08 * h.hov })); c.stroke(r, ri(15.0), RED.a(0.55), 1.0); c.text(crate::base::t(if armed.is_some() { "s.resetConfirm" } else { "s.reset" }), rc(r.x, r.y + 10.0, r.w, 22.0), ts(14.0).semi().c(), t.text); c.text(crate::base::t("s.resetSub"), rc(r.x + 10.0, r.y + 33.0, r.w - 20.0, 18.0), ts(11.5).c(), t.sub); }); if h.click { if armed.take().is_some() { *auto = false; later(|a| a.reset_all()); } else { *armed = Some(Instant::now()); } } }
                    Card::About => c.text(&format!("Mistral Shell {} · Rust · Direct2D", update::short(update::VER)), r, ts(11.0).c(), t.faint),
                }
            }
            c.pop(); c.unclip(); u.set_clip(None);
        });
        if changed { later(|a| a.apply()); } if self.rebuild_at.is_some_and(|t| Instant::now() >= t) { self.rebuild_at = None; later(|a| { cfg().save(); a.rebuild_dock(); }); } else if self.rebuild_at.is_some() { wake(60); }
        if close { self.pop.close(); } r
    }
}
impl Preset { fn accent2(&self) -> Col { Theme::preset(self, None, true).accent2 } }
