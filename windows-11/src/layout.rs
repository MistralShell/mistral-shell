//! Right side of the settings window: a small picture of the screen where everything can be dragged around, options of the picked thing, and profiles.
use crate::ai;
use crate::base::*;
use crate::dock::Snap;
use crate::gfx::*;
use crate::ui::*;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Sel { #[default] No, Dock, Toast, Isl, W(usize) }
/// Switches of the dynamic island: used here and in the settings.
pub static ISL: [(&str, fn(&mut Cfg) -> &mut bool); 7] = [("l.show", |c| &mut c.island), ("i.music", |c| &mut c.isl_music), ("i.lyrics", |c| &mut c.isl_lyrics), ("i.sys", |c| &mut c.isl_sys), ("i.files", |c| &mut c.isl_files), ("i.ai", |c| &mut c.isl_ai), ("i.notif", |c| &mut c.isl_notif)];
#[derive(Default)]
pub struct Board { pub sel: Sel, drag: Option<(Sel, f32, f32, bool)>, pos: (f32, f32), scr: f32, opt: Option<Spring>, live: Option<bool> }

pub fn logo() -> Option<Pic> { thread_local! { static L: Option<Pic> = crate::sys::decode(include_bytes!("../assets/logo128.png"), 128).map(Img::new); } L.with(|l| l.clone()) }
pub fn ai_label(v: &[ai::Info; 2]) -> String {
    let mut o = vec![]; for n in 0..2 { let i = &v[n]; if !wopt("ai", ["claude", "codex"][n]) { continue; } let mut s = String::from(["Claude", "Codex"][n]); if i.tokens > 0 { s += &format!("  {} {}", ai::short(i.tokens), t("ai.today")); } let (a, b) = i.left(); let when = |r: u64| if r > ai::now_ms() { format!(" ({} {})", t("ai.resets"), ai::span(r - ai::now_ms())) } else { String::new() }; if let Some(p) = a { s += &format!("  {} {p}% / 5 h{}", t("ai.left"), when(i.r5)); } if let Some(p) = b { s += &format!("  {p}% / {}{}", t("ai.week"), when(i.rw)); } o.push(s); } if o.is_empty() { t("w.ai").into() } else { o.join("   ·   ") }
}
fn toggle(c: &Cv, u: &mut Ui, i: u64, r: Rc4, label: &str, on: bool) -> bool { let t = th(); let h = u.hit(i, r); c.rr(r, ri(10.0), t.ov(0.04 + 0.04 * h.hov)); c.text(label, rc(r.x + 11.0, r.y, r.w - 62.0, r.h), ts(12.0), t.text); switch(c, u, i, r.r() - 48.0, r.cy(), on, h); h.click }

pub fn draw(c: &Cv, u: &mut Ui, r: Rc4, s: &Snap, b: &mut Board, changed: &mut bool) {
    let th_ = th(); let tt = crate::base::t; let x0 = r.x + 8.0; let w = r.w - 32.0; c.rr(rc(r.x - 8.0, 20.0, 1.0, r.h - 40.0), 0.0, th_.line());
    c.text(tt("l.title"), rc(x0 + 2.0, 20.0, w - 60.0, 34.0), ts(21.0).semi().disp(), th_.text);
    if s.sw < 10.0 { return; } let k = (w / s.sw).min(272.0 / s.sh); let (mw, mh) = (s.sw * k, s.sh * k); let m = rc(x0 + (w - mw) / 2.0, 64.0, mw, mh); let q = ri(12.0);
    // the screen
    c.rr(m.grow(4.0), q + 4.0, rgba(0, 0, 0, 0.45)); c.rr_diag(m, q, th_.top.mix(th_.accent, 0.10).a(1.0), th_.bot.mix(rgba(0, 0, 0, 1.0), 0.45).a(1.0)); c.stroke(m.grow(4.0), q + 4.0, th_.ov(0.14), 1.0);
    for i in 1..12 { c.rr(rc(m.x + mw * i as f32 / 12.0, m.y, 0.6, mh), 0.0, th_.ov(0.03)); } for i in 1..7 { c.rr(rc(m.x, m.y + mh * i as f32 / 7.0, mw, 0.6), 0.0, th_.ov(0.03)); }
    let to = |a: Rc4| rc(m.x + a.x * k, m.y + a.y * k, a.w * k, a.h * k); if let Some(a) = s.bar { let a = to(a); c.rr(a, 0.0, rgba(20, 20, 24, 0.75)); for i in 0..5 { c.rr(rc(a.cx() - 24.0 + i as f32 * 10.0, a.cy() - 3.0, 6.0, 6.0), 2.0, WHITE.a(0.35)); } }
    let mut el: Vec<(Sel, Rc4)> = vec![(Sel::Dock, s.dock)]; el.extend(s.w.iter().map(|x| (Sel::W(x.0), x.1))); el.push((Sel::Toast, s.toast)); if let Some(i) = s.isl { el.push((Sel::Isl, i)); }
    // dragging: the top-most thing under the mouse
    let mp = ((u.mx - m.x) / k, (u.my - m.y) / k); if u.down && u.is_over(m) { b.sel = Sel::No; if let Some((e, a)) = el.iter().rev().find(|(_, a)| a.grow(3.0).has(mp.0, mp.1)) { b.sel = *e; b.drag = Some((*e, mp.0 - a.x, mp.1 - a.y, false)); b.pos = (a.x, a.y); } }
    let bh = u.hit(id("board", 0), m); if bh.over && b.drag.is_none() && el.iter().any(|(_, a)| a.has(mp.0, mp.1)) { u.cursor(3); }
    if let Some((e, gx, gy, moved)) = b.drag {
        let a = el.iter().find(|x| x.0 == e).map_or(rc(0.0, 0.0, 200.0, 60.0), |x| x.1); let (mut x, mut y) = (mp.0 - gx, mp.1 - gy); let mv = moved || (x - a.x).abs() + (y - a.y).abs() > 7.0; b.drag = Some((e, gx, gy, mv)); u.cursor(3);
        if mv {
            // sticks to the edges, the middle and the row of the dock
            let near = |v: f32, l: &[f32]| l.iter().copied().find(|p| (v - p).abs() < 9.0).unwrap_or(v); let base = s.bar.map_or(s.sh, |b| b.y); x = near(x, &[12.0, (s.sw - a.w) / 2.0, s.sw - a.w - 12.0]).clamp(0.0, (s.sw - a.w).max(0.0)); y = near(y, &[12.0, (s.sh - a.h) / 2.0, base - a.h - 12.0, s.dock.y]).clamp(0.0, (s.sh - a.h).max(0.0)); if e == Sel::Isl { y = a.y; } b.pos = (x, y);
            let docked = matches!(e, Sel::W(n) if s.w.iter().any(|w| w.0 == n && w.2)); if !docked && u.held { later(move |q| q.board(e, x, y, false)); }
            if matches!(e, Sel::W(_)) { let over = rc(x, y, a.w, a.h); if over.b() > s.dock.y && over.cx() > s.dock.x - 30.0 && over.cx() < s.dock.r() + 30.0 { c.stroke(to(s.dock).grow(2.5), ri(8.0), th_.accent, 1.6); } }
        }
        if u.up || !u.held { b.drag = None; if mv { let (x, y) = b.pos; later(move |q| q.board(e, x, y, true)); } }
    }
    for (e, a) in &el {
        let drag = b.drag.is_some_and(|d| d.0 == *e && d.3); let on = b.sel == *e; let a = to(if drag { rc(b.pos.0, b.pos.1, a.w, a.h) } else { *a }); let hot = u.is_over(a) && b.drag.is_none(); let q = (cfg().corner_radius as f32 * k).clamp(1.0, 7.0);
        match e {
            Sel::Dock => { c.rr_grad(a, q, &[(0.0, th_.top.mix(WHITE, 0.10).a(0.96)), (1.0, th_.bot.a(0.96))], false); crate::fxbg::paint(c, a, Sh::Rr(a, q), th_.fx, &th_.c, 0.6, k, false); c.stroke(a, q, th_.ov(0.30), 0.8); }
            Sel::Toast => { c.rr(a, q, th_.top.mix(WHITE, 0.14).a(0.94)); c.rr(rc(a.x + 4.0, a.cy() - 6.0, 12.0, 12.0), 3.5, th_.accent); c.glyph("\u{EA8F}", a.x + 10.0, a.cy(), 7.0, th_.on_accent); c.rr(rc(a.x + 21.0, a.cy() - 5.0, a.w * 0.45, 3.0), 1.5, th_.text.a(0.75)); c.rr(rc(a.x + 21.0, a.cy() + 1.5, a.w * 0.62, 2.5), 1.2, th_.text.a(0.35)); c.stroke(a, q, th_.ov(0.25), 0.8); }
            Sel::Isl => { let q = a.h / 2.0; c.rr(a, q, rgba(0, 0, 0, 0.95)); c.stroke(a, q, WHITE.a(0.25), 0.8); c.circle(a.x + q, a.cy(), 2.8, th_.accent); for i in 0..3 { c.rr(rc(a.r() - q - 6.0 + i as f32 * 3.0, a.cy() - 1.5 - (i % 2) as f32, 1.6, 3.0 + 2.0 * (i % 2) as f32), 0.8, th_.accent); } }
            Sel::W(n) => { let i = &WIDGETS[*n]; c.rr(a, q, th_.accent.mix(th_.bot, 0.62).a(0.96)); c.stroke(a, q, th_.accent.a(0.55), 0.8); c.glyph(i.glyph, a.cx(), a.cy(), (a.h * 0.72).min(11.0), th_.text); }
            _ => {}
        }
        if on || hot || drag { c.stroke(a.grow(1.8), q + 2.0, th_.accent.a(if on || drag { 1.0 } else { 0.5 }), 1.6); }
    }
    // everything that can be placed, as a row of buttons
    let mut y = m.b() + 16.0; let n = WIDGETS.len() + 3; let per = n.div_ceil(2); let bw = ((w - (per as f32 - 1.0) * 6.0) / per as f32).min(40.0);
    for i in 0..n {
        let (e, g, on) = if i == 0 { (Sel::Dock, "\u{E75B}", true) } else if i == 1 { (Sel::Toast, "\u{EA8F}", cfg().notifications) } else if i == 2 { (Sel::Isl, "\u{F272}", cfg().island) } else { let x = &WIDGETS[i - 3]; (Sel::W(i - 3), x.glyph, wcfg(x.ty).is_some_and(|w| w.enabled)) };
        let a = rc(x0 + (i % per) as f32 * (bw + 6.0), y + (i / per) as f32 * 37.0, bw, 32.0); let h = u.hit(id("bpick", i), a); let kk = u.anim(id("bpk", i), (b.sel == e) as u8 as f32, 420.0, 30.0).clamp(0.0, 1.0); squish(c, a, h.k(), || { c.rr(a, ri(10.0), th_.ov(0.05 + 0.06 * h.hov).mix(th_.accent.a(0.30), kk)); c.glyph(g, a.cx(), a.cy(), 14.0, th_.text.a(if on { 0.95 } else { 0.32 })); }); if h.click { b.sel = e; }
    }
    y += 81.0;
    // options of the picked thing
    let card = rc(x0, y, w, r.h - 92.0 - y); c.rr(card, ri(14.0), th_.ov(0.045)); let half = (w - 28.0) / 2.0; let cell = |i: usize| rc(x0 + 10.0 + (i % 2) as f32 * (half + 8.0), card.y + 36.0 + (i / 2) as f32 * 33.0, half, 29.0);
    let head = |g: &str, s: &str| { c.glyph(g, card.x + 21.0, card.y + 19.0, 14.0, th_.accent); c.text(s, rc(card.x + 38.0, card.y + 4.0, w - 50.0, 30.0), ts(13.5).semi(), th_.text); };
    match b.sel {
        Sel::No => c.text(tt("l.hint"), rc(card.x + 24.0, card.cy() - 20.0, w - 48.0, 42.0), ts(12.5).wrap().c(), th_.sub),
        Sel::Dock => { head("\u{E75B}", tt("l.dock")); let v = cfg().dock_x; for (i, (l, p)) in [("l.left", 0.0), ("l.center", 0.5), ("l.right", 1.0)].into_iter().enumerate() { let z = (w - 36.0) / 3.0; if chip(c, u, id("dkx", i), rc(x0 + 10.0 + i as f32 * (z + 8.0), card.y + 38.0, z, 32.0), tt(l), (v - p).abs() < 0.01) { cfg().dock_x = p; *changed = true; } } if toggle(c, u, id("dkb", 0), cell(2).off(8.0), tt("o.bounce"), cfg().bass_react) { cfg().bass_react = !cfg().bass_react; *changed = true; } if toggle(c, u, id("dkb", 1), cell(3).off(8.0), tt("s.liquid"), cfg().liquid) { cfg().liquid = !cfg().liquid; *changed = true; } }
        Sel::Toast => { head("\u{EA8F}", tt("s.notif")); for i in 0..6 { let (x, y) = ([0.0, 0.5, 1.0][i % 3], [0.0, 1.0][i / 3]); let a = rc(x0 + 12.0 + (i % 3) as f32 * 54.0, card.y + 38.0 + (i / 3) as f32 * 40.0, 48.0, 34.0); let on = (cfg().toast_x - x).abs() < 0.01 && (cfg().toast_y - y).abs() < 0.01; let h = u.hit(id("tpos", i), a); squish(c, a, h.k(), || { c.rr(a, ri(8.0), th_.ov(0.07 + 0.06 * h.hov)); if on { c.stroke(a, ri(8.0), th_.accent, 1.6); } c.rr(rc(a.x + 6.0 + (a.w - 30.0) * x as f32, a.y + 6.0 + (a.h - 20.0) * y as f32, 18.0, 8.0), 2.5, if on { th_.accent } else { th_.text.a(0.5) }); }); if h.click { let (cx, cy) = (x, y); later(move |q| { cfg().toast_x = cx; cfg().toast_y = cy; let r = q.board_toast(); q.board(Sel::Toast, r.x, r.y, true); }); } }
            let a = rc(x0 + 182.0, card.y + 38.0, w - 192.0, 34.0); if toggle(c, u, id("tno", 0), a, tt("s.notifOn"), cfg().notifications) { cfg().notifications = !cfg().notifications; *changed = true; } if toggle(c, u, id("tno", 1), rc(a.x, a.y + 40.0, a.w, a.h), tt("s.notifApps"), cfg().notify_apps) { cfg().notify_apps = !cfg().notify_apps; *changed = true; } }
        Sel::Isl => { head("\u{F272}", tt("s.island")); for (i, (k, f)) in ISL.iter().enumerate() { let v = f(cfg()); if toggle(c, u, id("isl", i), cell(i), tt(k), *v) { *v = !*v; *changed = true; } } }
        Sel::W(n) => {
            let i = &WIDGETS[n]; head(i.glyph, tt(i.title)); let ex = (i.ty == "ai" || crate::market::editable(i.ty)) as usize; let Some(wc) = wcfg(i.ty) else { return }; let rows = WOPTS.iter().filter(|o| o.0 == i.ty).count() + 2 + ex; let area = rc(card.x, card.y + 34.0, card.w, card.h - 38.0); c.clip(area); u.set_clip(Some(area)); let off = crate::panels::scroll(c, u, area, ((rows + 1) / 2) as f32 * 33.0 + 4.0, b.opt.get_or_insert_with(crate::panels::sspring)); let cell = |i: usize| cell(i).off(-off);
            if toggle(c, u, id("we", n), cell(0), tt("l.show"), wc.enabled) { wc.enabled = !wc.enabled; *changed = true; } if toggle(c, u, id("wd", n), cell(1), tt("l.inDock"), wc.docked) { wc.docked = !wc.docked; if wc.docked { wc.dock_slot = 99; } *changed = true; }
            for (j, o) in WOPTS.iter().filter(|o| o.0 == i.ty).enumerate() { let v = wopt(o.0, o.1); let a = cell(j + 2 + ex); if toggle(c, u, id("wo", n * 16 + j), a, tt(o.2), v) { wc.opts.insert(o.1.into(), (!v).into()); *changed = true; } }
            if crate::market::editable(i.ty) && chip(c, u, id("wedit", n), cell(2), tt(if i.ty == "stickers" { "k.add" } else { "m.edit" }), false) { let k = i.ty; later(move |a| crate::market::edit(a, k)); }
            if i.ty == "ai" { let v = *b.live.get_or_insert_with(ai::is_live); if toggle(c, u, id("wlive", 0), cell(2), tt("o.aiLive"), v) { if ai::set_live(!v) { b.live = Some(!v); if !v { later(|a| a.toast(None, "Claude", "Claude", crate::base::t("ai.liveOn"), "\u{E99A}", None)); } } else { later(|a| a.toast(None, "Claude", "Claude", crate::base::t("ai.liveFail"), "\u{E783}", None)); } } }
            c.unclip(); u.set_clip(None);
        }
    }
    // profiles
    let y = r.h - 80.0; c.text(tt("p.title"), rc(x0 + 2.0, y, 200.0, 24.0), ts(12.5).semi(), th_.sub); let (y, cur) = (y + 28.0, cfg().profile.clone()); let dirty = cur.is_none() || cfg().profile_dirty();
    let sl = tt("s.save"); let sw = text_w(sl, ts(13.0).semi()) + 50.0; let sb = rc(x0 + w - sw, y, sw, 34.0); let h = u.hit(id("psave", 0), sb); let kk = u.anim(id("psk", 0), dirty as u8 as f32, 300.0, 28.0).clamp(0.0, 1.0); squish(c, sb, h.k(), || { c.rr(sb, ri(11.0), th_.ov(0.08).mix(th_.accent.mix(WHITE, 0.14 * h.hov), kk)); let col = th_.sub.mix(th_.on_accent, kk); c.glyph(if dirty { "\u{E74E}" } else { "\u{E73E}" }, sb.x + 20.0, sb.cy(), 13.0, col); c.text(sl, rc(sb.x + 34.0, sb.y, sw - 40.0, 34.0), ts(13.0).semi(), col); }); if h.click { later(|a| a.profile_save()); }
    let lim = sb.x - 8.0; let mut x = x0; let area = rc(x0, y - 2.0, lim - x0, 38.0); let tot: f32 = cfg().profiles.iter().map(|p| pw(&p.name) + 6.0).sum::<f32>() + 34.0; let max = (tot - area.w).max(0.0); let off = { let i = id("pscr", 0); if u.wheel != 0.0 && u.is_over(area) { b.scr = (b.scr - u.wheel * 90.0).clamp(0.0, max); u.wheel = 0.0; } b.scr = b.scr.min(max); u.anim(i, b.scr, 260.0, 30.0) };
    c.clip(area); u.set_clip(Some(area)); x -= off;
    for (i, p) in cfg().profiles.iter().enumerate() { let z = pw(&p.name); let a = rc(x, y, z, 34.0); x += z + 6.0; let on = cur.as_ref() == Some(&p.name); let h = u.hit(id("prof", i), a); let kk = u.anim(id("prk", i), on as u8 as f32, 420.0, 30.0).clamp(0.0, 1.0); squish(c, a, h.k(), || { c.rr(a, ri(11.0), th_.ov(0.07 + 0.06 * h.hov).mix(th_.accent.a(0.28), kk)); if on { c.stroke(a, ri(11.0), th_.accent.a(0.8), 1.3); } c.text(&p.name, rc(a.x + 6.0, a.y, a.w - 12.0, a.h), ts(12.5).semi().c(), th_.text); }); let n = p.name.clone(); if h.click { later(move |q| q.profile_pick(n)); } else if h.rclick { later(move |q| q.profile_menu(n)); } }
    if icon_btn(c, u, id("pnew", 0), x + 17.0, y + 17.0, 32.0, "\u{E710}", 13.0, th_.text) { later(|a| a.profile_new()); }
    if cfg().profiles.is_empty() { c.text(tt("p.empty"), rc(x + 38.0, y, (lim - x - 40.0).max(0.0), 34.0), ts(11.5), th_.sub); } c.unclip(); u.set_clip(None);
}
fn pw(n: &str) -> f32 { (text_w(n, ts(12.5).semi()) + 26.0).min(150.0) }
impl Rc4 { fn off(self, dy: f32) -> Rc4 { rc(self.x, self.y + dy, self.w, self.h) } }
