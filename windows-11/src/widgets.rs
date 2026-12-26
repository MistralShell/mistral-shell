//! What each widget looks like. The same drawing is used inside the dock, on floating islands and in the quick panel.
use crate::base::*;
use crate::gfx::*;
use crate::live::*;
use crate::mixer::{send, Mx};
use crate::sys::*;
use crate::ui::*;
use std::time::{Duration, Instant};

pub struct Live { pub st: Status, pub m: Media, pub meter: Meter, pub wx: Option<Wx>, pub wx_at: Option<Instant>, pub mins: u64, pub ends: Option<Instant>, pub left: Duration, pub mix: crate::mixer::Mix, pub ai: [crate::ai::Info; 2], pub ly: crate::lyrics::Lyrics, pub devs: Vec<crate::devs::Dev>, line: usize, song: Option<Instant>, bars: [(f32, f32); 16], ver: u32 }
impl Default for Live { fn default() -> Self { let (bat, pct, chg) = battery(); Live { st: Status { vol: -1.0, bat, pct, chg, ..Default::default() }, m: Media::default(), meter: Meter::default(), wx: None, wx_at: None, mins: 25, ends: None, left: Duration::from_secs(1500), mix: Default::default(), ai: Default::default(), ly: Default::default(), devs: vec![], line: usize::MAX, song: None, bars: [(0.0, 0.0); 16], ver: 0 } } }

pub fn cover(c: &Cv, u: &mut Ui, r: Rc4, q: f32, m: &Media) -> bool {
    let h = u.hit(id("art", r.w as usize), r); let t = th(); let pop = u.anim(id("artpop", r.w as usize), 1.0, 420.0, 15.0);
    squish(c, r, h.k() * pop, || match &m.art { Some(a) => { c.img_round(a, r, q, 1.0); c.stroke(r, q, WHITE.a(0.14), 1.0); } None => { c.rr_diag(r, q, t.accent, t.accent2); c.glyph("\u{E8D6}", r.cx(), r.cy(), r.h * 0.42, t.on_accent); } });
    h.click
}
pub fn play_btn(c: &Cv, u: &mut Ui, i: u64, cx: f32, cy: f32, d: f32, playing: bool) -> bool {
    let t = th(); let r = rc(cx - d / 2.0, cy - d / 2.0, d, d); let h = u.hit(i, r); let col = t.text;
    squish(c, r, 1.0 - 0.14 * h.press, || {
        c.circle(cx, cy, d / 2.0, col.a(0.92 + 0.08 * h.hov)); let ink = if t.light { WHITE } else { t.bot.mix(rgba(0, 0, 0, 1.0), 0.3).a(1.0) };
        c.glyph(if playing { "\u{F8AE}" } else { "\u{F5B0}" }, cx + if playing { 0.0 } else { 0.5 }, cy, d * 0.42, ink);
    });
    h.click
}

fn cx_(r: Rc4) -> f32 { r.cx() }
pub fn draw(ty: &str, c: &Cv, u: &mut Ui, r: Rc4, lv: &mut Live) {
    let t = th(); let cy = r.cy();
    match ty {
        "media" => {
            if lv.m.ver != lv.ver { lv.ver = lv.m.ver; lv.song = Some(Instant::now()); u.start_anim(id("art", 0) ^ 1, 14.0, 0.0, 260.0, 17.0); u.start_anim(id("artpop", (r.h - 8.0) as usize), 0.72, 1.0, 300.0, 13.0); }
            let slide = u.anim(id("art", 0) ^ 1, 0.0, 260.0, 17.0); let a = rc(r.x + 4.0, r.y + 4.0, r.h - 8.0, r.h - 8.0);
            let (vo, bt) = (wopt("media", "volume"), wopt("media", "buttons")); let bx = r.r() - 8.0 - if vo { 28.0 } else { 0.0 };
            // speaker: point at it and a slider for this player's own volume takes the place of the title
            let mut open = 0.0; let app = if vo { lv.mix.player(&lv.m.app) } else { None };
            if vo {
                let v = rc(r.r() - 33.0, cy - 14.0, 28.0, 28.0); let h = u.hit(id("mv", 0), v); let f = id("mvo", 0); let was = u.flags.get(&f).copied().unwrap_or(false); let on = app.is_some() && (h.over || was) && (u.is_over(r) || u.held); u.flags.insert(f, on); open = u.anim(f, on as u8 as f32, 460.0, 34.0).clamp(0.0, 1.0);
                let a = app.map(|i| &mut lv.mix.apps[i]); let g = a.as_ref().map_or("\u{E74F}", |a| glyph_of(a.vol, a.muted)); squish(c, v, h.k(), || { c.rr(v, ri(14.0), t.ov(0.13 * h.hov)); c.glyph(g, v.cx(), v.cy(), 13.5, t.text.a(if a.is_some() { 0.85 } else { 0.35 })); });
                if let Some(a) = a { if h.click { a.muted = !a.muted; send(Mx::Mute(a.key.clone(), a.muted)); } if u.wheel != 0.0 && u.is_over(r) { a.vol = (a.vol + u.wheel.signum() * 0.04).clamp(0.0, 1.0); a.muted = false; send(Mx::Vol(a.key.clone(), a.vol)); u.wheel = 0.0; u.flags.insert(f, true); } }
            }
            if bt && icon_btn(c, u, id("next", 0), bx - 12.0, cy, 26.0, "\u{F8AD}", 12.0, t.text.a(0.85)) { media(Mc::Next); }
            if play_btn(c, u, id("play", 0), bx - if bt { 41.0 } else { 13.5 }, cy, 27.0, lv.m.playing) { media(Mc::Play); }
            if bt && icon_btn(c, u, id("prev", 0), bx - 70.0, cy, 26.0, "\u{F8AC}", 12.0, t.text.a(0.85)) { media(Mc::Prev); }
            if cover(c, u, a, ri(8.0), &lv.m) { open_player(&lv.m.app); }
            let (x, w) = (a.r() + 10.0, bx - if bt { 90.0 } else { 34.0 } - a.r() - 10.0);
            if let (Some(i), true) = (app, open > 0.02) {
                let o = open; let a = &mut lv.mix.apps[i]; c.layer(o); if let Some(n) = slider(c, u, id("mvs", 0), rc(x + 7.0, cy - 8.0, w - 48.0, 16.0), if a.muted { 0.0 } else { a.vol }) { a.vol = (n * 100.0).round() / 100.0; a.muted = false; send(Mx::Vol(a.key.clone(), a.vol)); }
                c.text(&format!("{}%", if a.muted { 0.0 } else { (a.vol * 100.0).round() }), rc(x + w - 38.0, cy - 10.0, 38.0, 20.0), ts(11.5).semi().r(), t.text); c.unlayer();
            }
            if open >= 0.98 { return; } let mut fade = 1.0 - open;
            // words of the song; the title comes back when the mouse is over the widget and right after the song changed
            let ly = if wopt("media", "lyrics") { lv.ly.now(&lv.m).map(|l| (l.0, l.1.to_string())) } else { None }; let new = lv.song.map(|s| 4500 - s.elapsed().as_millis() as i64).filter(|l| *l > 0); if let Some(l) = new { wake(l as u64 + 5); }
            let k = u.anim(id("lyk", 0), (ly.is_some() && new.is_none() && !u.is_over(r)) as u8 as f32, 300.0, 34.0).clamp(0.0, 1.0);
            if let (Some((i, s)), true) = (&ly, k > 0.01) {
                if *i != lv.line { lv.line = *i; u.start_anim(id("lyl", 0), 14.0, 0.0, 240.0, 22.0); } let sl = u.anim(id("lyl", 0), 0.0, 240.0, 22.0); let st = ts(12.0).semi().wrap(); let hh = measure(s, st, w).1.min(32.0);
                c.clip(rc(x, r.y, w, r.h)); c.text(s, rc(x, cy - 2.0 - hh / 2.0 + sl, w, 33.0), st, t.text.a((1.0 - sl.abs() / 20.0) * k * fade)); c.unclip();
            }
            fade *= 1.0 - k;
            let (ti, ar): (&str, &str) = if !lv.m.on { (crate::base::t("w.nothing"), crate::base::t("w.clickPlay")) } else { (if lv.m.title.trim().is_empty() { crate::base::t("w.unknown") } else { &lv.m.title }, &lv.m.artist) };
            c.clip(rc(x, r.y, w, r.h)); c.push(mmove(0.0, slide));
            c.text(ti, rc(x, cy - 17.0, w, 17.0), ts(12.5).semi(), t.text.a((1.0 - slide.abs() / 20.0) * fade)); c.text(ar, rc(x, cy - 1.0, w, 15.0), ts(11.0), t.sub.a(t.sub.a * fade));
            c.pop(); c.unclip();
            if lv.m.on && lv.m.len > 1.0 && open < 0.5 && wopt("media", "progress") {
                let b = rc(x, r.b() - 6.0, w, 2.0); c.rr(b, 1.0, t.ov(0.14)); c.rr(rc(b.x, b.y, b.w * lv.m.frac(), 2.0), 1.0, t.accent);
                if lv.m.playing { wake(1000); }
            }
        }
        "sysmon" => {
            let l: Vec<_> = [("CPU", lv.meter.cpu, "cpu"), ("RAM", lv.meter.ram, "ram")].into_iter().filter(|x| wopt("sysmon", x.2)).collect(); let k = l.len().max(1) as f32;
            for (n, (l, v, _)) in l.into_iter().enumerate() {
                let x = r.x + r.w / k * n as f32; let a = u.anim(id("sm", n), (v / 2.0).round() / 50.0, 420.0, 40.0); let rr = 12.5; let (cx, col) = (x + 23.0, if v > 88.0 { RED } else { t.accent });
                c.ring(cx, cy, rr, t.ov(0.11), 3.5); c.arc(cx, cy, rr, a, col, 3.5);
                c.text(&format!("{}%", v.round()), rc(x + 42.0, cy - 16.0, 36.0, 18.0), ts(12.5).semi(), t.text); c.text(l, rc(x + 42.0, cy, 36.0, 13.0), ts(9.5).semi(), t.sub);
            }
        }
        "clock" => {
            let n = now(); let (cx, q) = (r.x + 25.0, 15.5); let (an, dt) = (wopt("clock", "analog"), wopt("clock", "date")); if an { c.circle(cx, cy, q, t.ov(0.07)); c.ring(cx, cy, q, t.ov(0.30), 1.4);
            for i in 0..4 { let a = i as f32 * std::f32::consts::FRAC_PI_2; c.circle(cx + (q - 3.2) * a.sin(), cy - (q - 3.2) * a.cos(), 0.8, t.ov(0.5)); }
            let mut hand = |deg: f32, l: f32, w: f32, col: Col| { let a = deg.to_radians(); c.line(cx, cy, cx + l * a.sin(), cy - l * a.cos(), col, w); };
            hand((n.wHour % 12) as f32 * 30.0 + n.wMinute as f32 * 0.5, 7.5, 2.2, t.text); hand(n.wMinute as f32 * 6.0 + n.wSecond as f32 * 0.1, 11.0, 1.7, t.text);
            let s = u.anim(id("sec", 0), if n.wSecond == 0 { 360.0 } else { n.wSecond as f32 * 6.0 }, 600.0, 22.0); if n.wSecond == 1 && s > 180.0 { u.start_anim(id("sec", 0), 0.0, 6.0, 600.0, 22.0); }
            hand(s, 12.0, 1.0, t.accent); c.circle(cx, cy, 1.6, t.accent); } let x = if an { r.x + 50.0 } else { r.x + 12.0 }; let dy = if dt { 0.0 } else { 8.0 };
            c.text(&format!("{:02}:{:02}", n.wHour, n.wMinute), rc(x, cy - 19.0 + dy, r.r() - x - 2.0, 22.0), ts(18.0).semi().disp(), t.text);
            if dt { c.text(&date(Df::Pat("ddd, d MMM")), rc(x, cy + 2.0, r.r() - x - 4.0, 14.0), ts(11.0), t.sub); } wake(1005 - n.wMilliseconds as u64);
        }
        "weather" => {
            if lv.wx_at.is_none_or(|a| a.elapsed().as_secs() > 900) { lv.wx_at = Some(Instant::now()); load_weather(); } wake(900_000);
            let h = u.hit(id("wx", 0), r); c.rr(r, ri(10.0), t.ov(0.05 * h.hov));
            let (e, big, small) = match &lv.wx { None => ("🌍", "—".to_string(), crate::base::t("w.weatherCity").to_string()), Some(w) => { let (e, k) = wx_text(w.code, w.day); (e, format!("{}°", w.temp.round()), format!("{}{}", crate::base::t(k), if w.place.is_empty() || !wopt("weather", "place") { String::new() } else { format!(" · {}", w.place) })) } };
            c.emoji(e, r.x + 24.0, cy, 22.0, t.accent); c.text(&big, rc(r.x + 48.0, cy - 19.0, r.w - 50.0, 22.0), ts(18.0).semi().disp(), t.text); c.text(&small, rc(r.x + 48.0, cy + 2.0, r.w - 54.0, 14.0), ts(11.0), t.sub);
            if h.click { later(|a| { let v = cfg().weather_city.clone().unwrap_or_default(); a.ask(crate::base::t("w.cityPrompt"), &v, false, Box::new(|a, s| { cfg().weather_city = Some(s.trim().into()); cfg().save(); a.dock.live.wx_at = None; a.repaint(); })) }); }
        }
        "notes" => {
            let h = u.hit(id("note", 0), r); let s = cfg().note_text.clone().unwrap_or_default(); let e = s.trim().is_empty();
            squish(c, r, h.k(), || { c.rr(rc(r.x + 9.0, r.y + 9.0, 3.0, r.h - 18.0), 1.5, t.accent.a(0.7 + 0.3 * h.hov)); let tx = if e { crate::base::t("w.notesEmpty") } else { s.trim() }; let hh = measure(tx, ts(12.0).wrap(), r.w - 30.0).1.min(32.0); c.text(tx, rc(r.x + 20.0, cy - hh / 2.0, r.w - 28.0, 33.0), ts(12.0).wrap(), if e { t.sub } else { t.text }); });
            if h.click { later(|a| { let v = cfg().note_text.clone().unwrap_or_default(); a.ask(crate::base::t("w.notes"), &v, true, Box::new(|a, s| { cfg().note_text = Some(s); cfg().save(); a.repaint(); })) }); }
        }
        "net" => for (g, v, y, col) in [("\u{E74B}", lv.meter.down, -9.0, t.accent), ("\u{E74A}", lv.meter.up, 9.0, t.sub)] { c.glyph(g, r.x + 18.0, cy + y, 10.5, col); c.text(&fmt_speed(v), rc(r.x + 32.0, cy + y - 9.0, r.w - 34.0, 18.0), ts(12.5).semi(), t.text); },
        "timer" => {
            let run = lv.ends.is_some(); let mut left = lv.ends.map_or(lv.left, |e| e.saturating_duration_since(Instant::now()));
            if run && left.is_zero() { lv.ends = None; lv.left = Duration::ZERO; left = Duration::ZERO; unsafe { let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(windows::Win32::UI::WindowsAndMessaging::MB_ICONASTERISK); } let m = lv.mins; later(move |a| a.toast(None, crate::base::t("w.timer"), crate::base::t("w.timerDone"), &format!("{m} min"), "\u{E916}", None)); }
            let q = r.h / 2.0 - 7.0; let f = left.as_secs_f32() / (lv.mins as f32 * 60.0); c.ring(r.x + q + 7.0, cy, q, t.ov(0.11), 3.5); c.arc(r.x + q + 7.0, cy, q, f, t.accent, 3.5);
            if icon_btn(c, u, id("tp", 0), r.x + q + 7.0, cy, 2.0 * q - 6.0, if run { "\u{F8AE}" } else { "\u{F5B0}" }, 11.0, t.text) { if run { lv.left = left; lv.ends = None; } else { if lv.left.is_zero() { lv.left = Duration::from_secs(lv.mins * 60); } lv.ends = Some(Instant::now() + lv.left); } }
            if icon_btn(c, u, id("tr", 0), r.r() - 18.0, cy, 26.0, "\u{E72C}", 12.0, t.sub) { lv.ends = None; lv.left = Duration::from_secs(lv.mins * 60); }
            let k = u.anim(id("tk", 0), 0.0, 500.0, 16.0); let tr = rc(r.x + 2.0 * q + 22.0, r.y, 62.0, r.h); let s = left.as_secs_f32().ceil() as u64;
            squish(c, tr, 1.0 + 0.1 * k, || c.text(&format!("{:02}:{:02}", s / 60, s % 60), tr, ts(17.0).semi().disp(), t.text));
            if u.wheel != 0.0 && !run && u.is_over(r) { let st = if lv.mins + (u.wheel > 0.0) as u64 > 10 { 5 } else { 1 }; lv.mins = if u.wheel > 0.0 { (lv.mins + st).min(180) } else { lv.mins.saturating_sub(st).max(1) }; lv.left = Duration::from_secs(lv.mins * 60); u.wheel = 0.0; u.start_anim(id("tk", 0), 1.0, 0.0, 500.0, 16.0); }
            if run { wake(250); }
        }
        "viz" => {
            let on = pulse_active(); let b = if on { bands() } else { [0.0; 8] }; let n = lv.bars.len(); let dt = (u.dt as f32).min(0.034); let mut mv = false; let w = (r.w - 28.0) / n as f32;
            for i in 0..n {
                let p = i as f32 * 7.0 / (n - 1) as f32; let a = p as usize; let to = b[a] + (b[(a + 1).min(7)] - b[a]) * p.fract(); let (v, ve) = &mut lv.bars[i];
                *ve += ((to - *v) * 420.0 - *ve * 24.0) * dt; *v += *ve * dt; if ve.abs() > 0.01 || *v > 0.01 { mv = true; }
                let h = 3.0 + v.clamp(0.0, 1.1) * (r.h - 12.0); c.rr_grad(rc(r.x + 14.0 + i as f32 * w + 1.2, cy - h / 2.0, w - 2.4, h), 3.0, &[(0.0, t.text), (1.0, t.accent)], false);
            }
            if on || mv { u.moving = true; }
        }
        "devs" => {
            if lv.devs.is_empty() { c.glyph("\u{E83F}", cx_(r), cy - 7.0, 15.0, t.sub); c.text(crate::base::t("w.devsNone"), rc(r.x, cy + 4.0, r.w, 14.0), ts(9.5).c(), t.sub); return; } let n = lv.devs.len().min(4); let w = r.w / n as f32;
            for (i, d) in lv.devs.iter().take(n).enumerate() { let x = r.x + w * i as f32; let b = rc(x, r.y, w, r.h); let h = u.hit(id("dev", i), b); c.rr(b.grow(-2.0), ri(10.0), t.ov(0.05 * h.hov)); let col = if d.pct <= 20 { RED } else { t.accent }; let k = u.anim(id("devk", i), d.pct as f32 / 100.0, 300.0, 34.0); let cx = x + 22.0; c.ring(cx, cy, 13.0, t.ov(0.11), 3.0); c.arc(cx, cy, 13.0, k, col, 3.0); c.glyph(d.glyph, cx, cy, 11.5, t.text); c.text(&format!("{}%", d.pct), rc(x + 41.0, r.y, w - 41.0, r.h), ts(13.0).semi(), t.text); }
        }
        "ai" => {
            use crate::ai::*; let l: Vec<usize> = [0, 1].into_iter().filter(|n| wopt("ai", ["claude", "codex"][*n])).collect(); if l.is_empty() { c.text(crate::base::t("w.aiNone"), r, ts(11.5).c(), t.sub); return; } let w = r.w / l.len() as f32; let n_ = now_ms();
            for (i, s) in l.iter().enumerate() {
                let (s, v) = (*s, &lv.ai[*s]); let b = rc(r.x + w * i as f32, r.y, w, r.h); if i > 0 { c.rr(rc(b.x, b.y + 10.0, 1.0, b.h - 20.0), 0.0, t.ov(0.10)); }
                let busy = v.st == St::Busy; let k = u.anim(id("aib", s), busy as u8 as f32, 120.0, 20.0).clamp(0.0, 1.0); if k > 0.0 { wake(45); } let spin = if k > 0.0 { (n_ % 60_000) as f32 / 1000.0 } else { 0.0 }; ai_logo(c, s, b.x + 21.0, cy, 12.5, spin, k, if v.st == St::Off { 0.45 } else { 1.0 });
                let dot = match v.st { St::Off => t.faint, St::Idle => rgba(82, 220, 140, 1.0), St::Busy => t.accent, St::Wait => rgba(255, 190, 70, 1.0) }; let pu = if busy { 0.5 + 0.5 * (spin * 4.0).sin() } else { 0.0 }; c.circle(b.x + 32.5, cy + 9.5, 4.6, t.bot.mix(t.top, 0.5)); c.circle(b.x + 32.5, cy + 9.5, 3.1 + 0.5 * pu, dot);
                let (l5, lw) = v.left(); let lim = l5.or(lw).filter(|_| wopt("ai", "limits")); let tok = v.tokens > 0 && wopt("ai", "tokens"); let side = if lim.is_some() { 78.0 } else if tok { 40.0 } else { 6.0 }; let x = b.x + 42.0; let tw = b.r() - side - x;
                c.text(["Claude", "Codex"][s], rc(x, cy - 17.0, tw, 17.0), ts(12.5).semi(), t.text);
                let time = wopt("ai", "time") && v.since > 0 && matches!(v.st, St::Busy | St::Wait); if time { wake(1000 - (n_.saturating_sub(v.since)) % 1000 + 5); }
                let st = crate::base::t(match v.st { St::Off => "ai.off", St::Idle => "ai.idle", St::Busy => "ai.busy", St::Wait => "ai.wait" }); c.text(&if time { format!("{st} · {}", clock(n_.saturating_sub(v.since))) } else { st.to_string() }, rc(x, cy - 1.0, tw + if side > 10.0 { 2.0 } else { 0.0 }, 15.0), ts(11.0), if v.st == St::Wait { dot } else { t.sub });
                if let Some(p) = lim {
                    // how much of the plan is LEFT, the way the user reads it: "79% z 100%"
                    let q = u.anim(id("ail", s), p / 100.0, 200.0, 26.0).clamp(0.0, 1.0); let col = if p <= 10.0 { RED } else if p <= 25.0 { rgba(255, 190, 70, 1.0) } else { t.accent }; let z = rc(b.r() - 80.0, cy, 74.0, 3.5);
                    c.text(&t1("ai.of", p), rc(z.x - 6.0, cy - 18.0, z.w + 6.0, 16.0), ts(12.0).semi().r(), t.text); c.rr(z, 1.75, t.ov(0.13)); c.rr(rc(z.x, z.y, (z.w * q).max(3.5), z.h), 1.75, col);
                    let s = match lw { Some(x) if wopt("ai", "week") && l5.is_some() => t1("ai.weekLeft", x), _ => crate::base::t("ai.left").to_string() }; c.text(&s, rc(z.x - 6.0, cy + 5.0, z.w + 6.0, 13.0), ts(10.0).r(), t.sub);
                }
                else if tok { c.text(&short(v.tokens), rc(b.r() - 44.0, cy - 16.0, 40.0, 16.0), ts(12.0).semi().r(), t.text); c.text(crate::base::t("ai.tokens"), rc(b.r() - 48.0, cy - 1.0, 44.0, 14.0), ts(9.5).r(), t.sub); }
            }
        }
        "crypto" | "stocks" | "ticker" | "fx" | "folio" | "alarm" | "fear" | "metals" => crate::market::draw(ty, c, u, r), "disk" => crate::extras::disk(c, u, r), "speed" => crate::extras::speed(c, u, r), "stickers" => crate::stick::draw(c, u, r),
        _ => {}
    }
}
/// Claude: a sunburst that turns while it works. Codex: a prompt in a ring with a running light.
pub fn ai_logo(c: &Cv, which: usize, cx: f32, cy: f32, q: f32, spin: f32, k: f32, op: f32) {
    let t = th();
    if which == 0 { let col = rgba(217, 119, 87, op); for i in 0..11 { let a = i as f32 * std::f32::consts::TAU / 11.0 + spin * 0.9 * k; let l = q * (0.86 + 0.14 * ((i * 7 % 5) as f32 / 4.0) + 0.12 * k * (spin * 5.0 + i as f32 * 1.7).sin()); c.line(cx + q * 0.16 * a.cos(), cy + q * 0.16 * a.sin(), cx + l * a.cos(), cy + l * a.sin(), col, q * 0.19); } }
    else { let col = t.text.a(op); c.ring(cx, cy, q * 0.94, col.a(0.30 * op), 1.6); if k > 0.0 { for i in 0..5 { let a = spin * 3.2 - i as f32 * 0.22; c.circle(cx + q * 0.94 * a.cos(), cy + q * 0.94 * a.sin(), 1.5 - 0.16 * i as f32, t.accent.a(k * (1.0 - i as f32 * 0.18))); } } let p = q * 0.32; c.line(cx - p * 1.1, cy - p, cx - p * 0.1, cy, col, 1.8); c.line(cx - p * 0.1, cy, cx - p * 1.1, cy + p, col, 1.8); c.line(cx + p * 0.35, cy + p, cx + p * 1.35, cy + p, col, 1.8); }
}
pub fn glyph_of(v: f32, m: bool) -> &'static str { if v < 0.005 || m { "\u{E74F}" } else if v < 0.33 { "\u{E993}" } else if v < 0.66 { "\u{E994}" } else { "\u{E995}" } }
pub fn vol_glyph(s: &Status) -> &'static str { if s.vol < 0.005 || s.muted { "\u{E74F}" } else if s.vol < 0.33 { "\u{E993}" } else if s.vol < 0.66 { "\u{E994}" } else { "\u{E995}" } }
pub fn net_glyph(s: &Status) -> &'static str { match s.net { Net::Eth => "\u{E839}", Net::None => "\u{EB55}", Net::Wifi => ["\u{E872}", "\u{E872}", "\u{E873}", "\u{E874}", "\u{E701}"][s.bars.min(4) as usize] } }
pub fn bat_icon(c: &Cv, cx: f32, cy: f32, s: &Status) {
    let t = th(); let r = rc(cx - 12.5, cy - 6.0, 23.0, 12.0); let col = if s.chg { rgba(82, 220, 140, 1.0) } else if s.pct <= 15 { RED } else { t.text };
    c.stroke(r, 3.6, t.text.a(0.55), 1.2); c.rr(rc(r.r() + 1.2, cy - 2.2, 1.8, 4.4), 0.9, t.text.a(0.55)); c.rr(rc(r.x + 2.4, r.y + 2.4, (r.w - 4.8) * (s.pct as f32 / 100.0).max(0.08), r.h - 4.8), 1.9, col);
    if s.chg { c.glyph("\u{E945}", r.cx() + 0.8, cy + 0.6, 10.5, rgba(0, 0, 0, 0.55)); c.glyph("\u{E945}", r.cx(), cy, 9.5, WHITE); }
}
