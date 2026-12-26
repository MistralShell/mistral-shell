//! Little animals that live in the corner of the screen or on the dock: they walk, sleep, eat, can be petted, picked up and dropped.
use crate::{base::*, gfx::*, ui::CURSOR};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;
use windows::Foundation::Numerics::Matrix3x2;

const W: f32 = 210.0; const H_: f32 = 200.0; const OX: f32 = 105.0; const OY: f32 = 188.0;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Rabbit, Panda, Capy }
use Kind::*;
#[derive(Clone, Copy, PartialEq, Debug)]
enum St { Sit, Walk, Lie, Sleep, Eat, Trick(u8), Held, Fall }
#[derive(Clone, Copy, PartialEq)]
enum Pk { Heart, Zed, Crumb, Star }
struct Part { k: Pk, x: f32, y: f32, vx: f32, vy: f32, t: f32, life: f32, s: f32, c: Col }
/// Body x, y, turn · head x, y, turn · front feet · back feet. Feet stand at y = 0, the animal looks right.
type Pose = [f32; 14];
const POSES: [Pose; 6] = [
    [-4.0, -25.0, 0.0, 19.0, -39.0, 0.0, 10.0, -4.0, 16.0, -4.0, -20.0, -4.0, -14.0, -4.0],      // stands
    [-4.0, -24.0, -58.0, 6.0, -51.0, 0.0, 11.0, -25.0, 14.0, -27.0, 11.0, -5.0, 5.0, -4.5],      // sits
    [-5.0, -16.0, 0.0, 20.0, -25.0, 0.0, 24.0, -4.0, 18.0, -4.0, -20.0, -4.5, -12.0, -4.5],      // lies
    [-5.0, -15.0, 4.0, 20.0, -15.0, 10.0, 28.0, -4.0, 22.0, -3.5, -18.0, -4.5, -10.0, -4.5],     // sleeps
    [0.0, -32.0, -86.0, 1.0, -60.0, 0.0, 14.0, -38.0, -13.0, -39.0, 7.0, -7.0, -6.0, -7.0],      // hangs
    [-4.0, -34.0, -8.0, 21.0, -47.0, -6.0, 41.0, -46.0, 13.0, -20.0, -37.0, -29.0, -35.0, -23.0], // flies like a hero
];
pub struct Pet {
    pub kind: Kind, pub win: Win, x: f32, y: f32, vx: f32, vy: f32, dir: f32, face: f32, st: St, t: f32, until: f32, w: [f32; 6], home: f32, goal: f32, ang: f32, angv: f32, sq: f32, sqv: f32, down: Option<(Instant, (i32, i32))>, hold: (f32, f32),
    air: f32, chute: f32, eat: f32, parts: Vec<Part>, clock: f32, ph: f32, blink: f32, seed: u32, size: f64, mon: Mon, last: Instant, next: Instant, shake: f32, dizzy: f32, orange: f32, happy: f32, fade: f32, pub out: bool, zed: f32, trick: u8,
}
fn mrot(deg: f32, cx: f32, cy: f32) -> Matrix3x2 { let (s, c) = deg.to_radians().sin_cos(); Matrix3x2 { m11: c, m12: s, m21: -s, m22: c, m31: cx - cx * c + cy * s, m32: cy - cx * s - cy * c } }
fn turn(x: f32, y: f32, deg: f32) -> (f32, f32) { let (s, c) = deg.to_radians().sin_cos(); (x * c - y * s, x * s + y * c) }
const fn rgb(r: u8, g: u8, b: u8) -> Col { rgba(r, g, b, 1.0) }
const INK: Col = rgb(38, 32, 34); const PINK: Col = rgb(246, 160, 176);
/// A soft shape: 2 = ellipse, more = squarer. Lighter on top, darker below, with a thin edge.
fn blob(c: &Cv, x: f32, y: f32, rx: f32, ry: f32, rot: f32, n: f32, col: Col) {
    let e = 2.0 / n; let v: Vec<(f32, f32)> = (0..36).map(|i| { let (s, k) = (i as f32 / 36.0 * std::f32::consts::TAU).sin_cos(); let p = turn(rx * k.abs().powf(e) * k.signum(), ry * s.abs().powf(e) * s.signum(), rot); (x + p.0, y + p.1) }).collect();
    let (a, b) = v.iter().fold((f32::MAX, f32::MIN), |m, p| (m.0.min(p.1), m.1.max(p.1))); let dark = rgba(46, 26, 40, col.a);
    if let Some(p) = path(&v, true) { c.fill_path(&p, a, b, &[(0.0, col.mix(WHITE.a(col.a), 0.10)), (0.5, col), (1.0, col.mix(dark, 0.13))]); let k = col.mix(dark, 0.42).a(0.55 * col.a); c.stroke_path(&p, a, b, &[(0.0, k), (1.0, k)], 0.9); }
}
fn flat(c: &Cv, v: &[(f32, f32)], col: Col) { if let Some(p) = path(v, true) { c.fill_path(&p, -200.0, 200.0, &[(0.0, col), (1.0, col)]); } }
fn oval(c: &Cv, x: f32, y: f32, rx: f32, ry: f32, rot: f32, col: Col) { let v: Vec<(f32, f32)> = (0..24).map(|i| { let (s, k) = (i as f32 / 24.0 * std::f32::consts::TAU).sin_cos(); let p = turn(rx * k, ry * s, rot); (x + p.0, y + p.1) }).collect(); flat(c, &v, col); }
fn curve(c: &Cv, a: (f32, f32), m: (f32, f32), b: (f32, f32), col: Col, w: f32) { let mut o = a; for i in 1..=6 { let t = i as f32 / 6.0; let u = 1.0 - t; let p = (u * u * a.0 + 2.0 * u * t * m.0 + t * t * b.0, u * u * a.1 + 2.0 * u * t * m.1 + t * t * b.1); c.line(o.0, o.1, p.0, p.1, col, w); o = p; } }
fn heart(c: &Cv, x: f32, y: f32, s: f32, col: Col) { let v: Vec<(f32, f32)> = (0..28).map(|i| { let a = i as f32 / 28.0 * std::f32::consts::TAU; (x + s * a.sin().powi(3), y - s * (13.0 * a.cos() - 5.0 * (2.0 * a).cos() - 2.0 * (3.0 * a).cos() - (4.0 * a).cos()) / 16.0) }).collect(); flat(c, &v, col); }
fn star(c: &Cv, x: f32, y: f32, s: f32, col: Col) { let v: Vec<(f32, f32)> = (0..10).map(|i| { let a = i as f32 * 0.6283 - 1.5708; let r = if i % 2 == 0 { s } else { s * 0.45 }; (x + r * a.cos(), y + r * a.sin()) }).collect(); flat(c, &v, col); }
fn smooth(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }

/// The animals the user wants. Adds and removes them, returns true while something moves.
pub fn tick_all(v: &mut Vec<Pet>, dock: RECT, hidden: bool) -> bool {
    let c = cfg(); for (k, on) in [(Rabbit, c.pet_rabbit), (Panda, c.pet_panda), (Capy, c.pet_capy)] {
        match v.iter_mut().find(|p| p.kind == k) { Some(p) => p.out = !on, None if on && !hidden => if let Some(p) = Pet::new(k, dock) { v.push(p); }, _ => {} }
    }
    let mut mv = false; for p in v.iter_mut() { mv |= p.tick(dock, hidden); } v.retain(|p| !(p.out && p.fade <= 0.01)); mv
}
impl Pet {
    pub fn new(kind: Kind, dock: RECT) -> Option<Pet> {
        let mon = target_mon(); let size = cfg().pet_size; let s = mon.scale * (size / 100.0).clamp(0.4, 2.5) as f32; let win = Win::new("Mistral Shell Pet", mon.work.left, -3000, (W * s) as i32, (H_ * s) as i32, s, WinOpts::default()).map_err(|e| log(&format!("pet: {e}"))).ok()?;
        let n = match kind { Rabbit => 0.0, Panda => 1.0, Capy => 2.0 }; let x = mon.work.right as f32 - (48.0 + n * 66.0) * s; let seed = Instant::now().elapsed().subsec_nanos() ^ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos()) ^ (n as u32 * 7919 + 13);
        let mut p = Pet { kind, win, x, y: 0.0, vx: 0.0, vy: 0.0, dir: -1.0, face: -1.0, st: St::Sit, t: 0.0, until: 2.0 + n, w: [0.0, 1.0, 0.0, 0.0, 0.0, 0.0], home: x, goal: x, ang: 0.0, angv: 0.0, sq: 0.0, sqv: 0.0, down: None, hold: (0.0, 0.0), air: 0.0, chute: 0.0, eat: 0.0, parts: vec![], clock: n * 1.7, ph: 0.0, blink: 0.0, seed, size, mon, last: Instant::now(), next: Instant::now(), shake: 0.0, dizzy: 0.0, orange: 0.0, happy: 0.0, fade: 0.0, out: false, zed: 0.0, trick: 0 };
        p.y = p.mon.work.bottom as f32 - 330.0 * p.mon.scale; if p.x < dock.right as f32 { p.y = p.y.min(dock.top as f32 - 60.0); } p.go(St::Fall, 0.0); p.win.opacity(0.0); p.put(); p.win.show(false); Some(p)
    }
    /// The screen or the size changed.
    pub fn bounds(&mut self) { self.mon = target_mon(); self.size = cfg().pet_size; let s = self.mon.scale * (self.size / 100.0).clamp(0.4, 2.5) as f32; self.win.scale = s; self.put(); self.next = Instant::now(); if self.st != St::Held { self.go(St::Fall, 0.0); } }
    fn put(&mut self) { let s = self.win.scale; let (w, h) = ((W * s) as i32, (H_ * s) as i32); self.win.place((self.x - OX * s).round() as i32, (self.y - OY * s).round() as i32, w, h); }
    fn rnd(&mut self) -> f32 { let mut x = self.seed | 1; x ^= x << 13; x ^= x >> 17; x ^= x << 5; self.seed = x; (x >> 8) as f32 / 16_777_216.0 }
    fn go(&mut self, st: St, until: f32) { self.st = st; self.t = 0.0; self.until = until; self.next = Instant::now(); }
    fn span(&self, dock: &RECT) -> (f32, f32) {
        let (m, s) = (24.0 * self.win.scale, &self.mon.work); let (l, r) = (s.left as f32 + m, s.right as f32 - m); let (dl, dr) = (dock.left as f32, dock.right as f32);
        if self.y <= dock.top as f32 + 3.0 && self.x > dl && self.x < dr { (dl + m, dr - m) } else if self.x >= dr { ((dr + m).min(r), r) } else if self.x <= dl { (l, (dl - m).max(l)) } else { (l, r) }
    }
    /// What is under the feet: the dock's glass or the bottom of the screen.
    fn floor(&self, dock: &RECT, from: f32) -> f32 { if self.x > dock.left as f32 && self.x < dock.right as f32 && from <= dock.top as f32 + 14.0 { dock.top as f32 + 1.0 } else { self.ground() } }
    /// Our dock hides the Windows taskbar, then its place is free too.
    fn ground(&self) -> f32 { if cfg().hide_windows_taskbar { self.mon.full.bottom as f32 } else { self.mon.work.bottom as f32 } }
    fn think(&mut self, dock: &RECT) {
        let r = self.rnd(); let night = { let h = now().wHour; !(7..23).contains(&h) }; let (l, h) = self.span(dock); let tired = if night { 0.42 } else { 0.18 };
        if r < tired && self.st != St::Sleep { let u = 25.0 + self.rnd() * 35.0; self.go(St::Sleep, u); } else if r < 0.60 && h - l > 20.0 {
            let k = 130.0 * self.win.scale; let g = self.home + (self.rnd() * 2.0 - 1.0) * k; self.goal = g.clamp(l, h); if (self.goal - self.x).abs() < 12.0 { self.goal = if self.x - l > h - self.x { (self.x - k * 0.6).max(l) } else { (self.x + k * 0.6).min(h) }; } self.dir = if self.goal < self.x { -1.0 } else { 1.0 }; self.go(St::Walk, 14.0);
        } else if r < 0.78 { self.go(St::Eat, 9.0); } else if r < 0.88 { let u = 7.0 + self.rnd() * 8.0; self.go(St::Lie, u); } else { let u = 3.0 + self.rnd() * 5.0; self.go(St::Sit, u); }
    }
    fn hearts(&mut self, n: usize) { for i in 0..n { let (a, b, d) = (self.rnd(), self.rnd(), self.rnd()); let c = [rgb(255, 92, 122), rgb(255, 138, 168), rgb(240, 60, 96)][i % 3]; self.parts.push(Part { k: Pk::Heart, x: (a - 0.5) * 46.0, y: -46.0 - b * 14.0, vx: (a - 0.5) * 50.0, vy: -46.0 - 40.0 * d, t: -(i as f32) * 0.07, life: 1.5, s: 5.0 + 4.0 * b, c }); } }
    fn click(&mut self) {
        if self.st == St::Fall { return; } self.hearts(7); self.sqv += 3.5; self.happy = 2.6; let own = match self.kind { Rabbit => 0, Panda => 1, Capy => 2 }; let n = if self.trick == own { let r = (self.rnd() * 3.0) as u8; r.min(2) } else { own }; self.trick = n; self.go(St::Trick(n), [0.95, 1.25, 1.9][n as usize]); if self.kind == Capy { self.orange = 7.0; }
    }
    pub fn input(&mut self, e: &Ev) {
        self.next = Instant::now(); CURSOR.store(1, std::sync::atomic::Ordering::Relaxed);
        match e {
            Ev::Down(_, 0, ..) => self.down = Some((Instant::now(), cursor())),
            Ev::Move(..) => if let (Some((_, c)), true) = (self.down, self.st != St::Held) { let n = cursor(); if (n.0 - c.0).abs().max((n.1 - c.1).abs()) > 6 { self.lift(); } },
            Ev::Up(_, 0, ..) => if self.down.take().is_some() { if self.st == St::Held { self.drop_it(); } else { self.click(); } },
            Ev::Lost(_) => if self.down.take().is_some() && self.st == St::Held { self.drop_it(); },
            Ev::Up(_, 1, ..) => if !matches!(self.st, St::Held | St::Fall) { self.go(St::Eat, 9.0); },
            _ => {}
        }
    }
    fn lift(&mut self) { let c = cursor(); let s = self.win.scale; self.hold = (self.x - c.0 as f32, self.y - c.1 as f32 - 62.0 * s); self.parts.retain(|p| p.k != Pk::Zed); (self.vx, self.vy, self.shake) = (0.0, 0.0, 0.0); self.go(St::Held, 0.0); }
    fn drop_it(&mut self) { let s = self.win.scale; self.vx = self.vx.clamp(-1500.0 * s, 1500.0 * s); self.vy = self.vy.clamp(-1300.0 * s, 1300.0 * s); self.air = 0.0; self.go(St::Fall, 0.0); }
    /// Tests: 0 sit, 1 walk, 2 lie, 3 sleep, 4 eat, 5-7 tricks, 8 thrown into the air.
    pub fn force(&mut self, n: usize) { let u = 60.0; match n { 0 => self.go(St::Sit, u), 1 => { self.until = 0.0; self.goal = self.x + self.dir * -90.0 * self.win.scale; self.dir = -self.dir; self.go(St::Walk, u); } 2 => self.go(St::Lie, u), 3 => self.go(St::Sleep, u), 4 => self.go(St::Eat, 9.0), 5..=7 => { self.trick = 9; self.click(); self.go(St::Trick(n as u8 - 5), [0.95, 1.25, 1.9][n - 5]); } _ => { self.vy = -1250.0 * self.win.scale; self.vx = -120.0; self.air = 0.0; self.go(St::Fall, 0.0); } } }
    fn calm(&self) -> Option<u64> {
        let to = self.want(); if self.parts.iter().any(|p| p.k != Pk::Zed) || self.down.is_some() || self.dizzy > 0.0 || (self.fade < 1.0) != self.out || (self.face - self.dir).abs() > 0.02 || self.sq.abs() > 0.004 || self.sqv.abs() > 0.06 || self.w.iter().enumerate().any(|(i, w)| (w - (i == to) as u8 as f32).abs() > 0.01) || self.chute > 0.01 { return None; }
        match self.st { St::Sleep => Some(90), St::Sit | St::Lie => Some(70), St::Eat => Some(40), _ => None }
    }
    fn want(&self) -> usize { match self.st { St::Walk => 0, St::Sit | St::Eat => 1, St::Trick(1) => 2, St::Trick(2) => 1, St::Trick(_) => 0, St::Lie => 2, St::Sleep => 3, St::Held => 4, St::Fall => if self.kind == Capy && self.chute > 0.1 { 5 } else { 4 } } }
    fn tick(&mut self, dock: RECT, hidden: bool) -> bool {
        let n = Instant::now(); if hidden { if self.win.shown.get() { self.win.hide(); if self.st == St::Held { self.down = None; self.drop_it(); } } self.last = n; return false; } if !self.win.shown.get() { self.win.show(false); self.next = n; }
        if self.size != cfg().pet_size { self.bounds(); }
        let grounded = !matches!(self.st, St::Held | St::Fall); let sc = self.win.scale; if grounded { let f = self.floor(&dock, self.y); if (f - self.y).abs() > 24.0 * sc { self.vy = 0.0; self.vx = 0.0; self.air = 0.0; self.go(St::Fall, 0.0); } else if (f - self.y).abs() > 0.4 { self.y = f; self.put(); } }
        if n < self.next { wake((self.next - n).as_millis() as u64 + 1); return false; }
        let dt = n.duration_since(self.last).as_secs_f32().clamp(0.002, 0.12); self.last = n; self.t += dt; self.clock += dt; let e = |k: f32| 1.0 - (-dt * k).exp();
        self.fade = if self.out { (self.fade - dt * 4.0).max(0.0) } else { (self.fade + dt * 4.0).min(1.0) }; self.win.opacity(self.fade);
        self.happy = (self.happy - dt).max(0.0); self.dizzy = (self.dizzy - dt).max(0.0); self.orange = (self.orange - dt).max(0.0); self.blink -= dt; if self.blink < -0.16 { self.blink = 1.6 + self.rnd() * 3.5; }
        if let (Some((t, _)), true) = (self.down, grounded) { if t.elapsed() > Duration::from_millis(230) { self.lift(); } }
        let mut spin = 0.0;
        match self.st {
            St::Walk => {
                let v = match self.kind { Rabbit => 62.0, Panda => 30.0, Capy => 34.0 } * sc; let (l, h) = self.span(&dock); self.goal = self.goal.clamp(l, h.max(l)); let d = self.goal - self.x; self.ph += dt * match self.kind { Rabbit => 8.5, _ => 7.0 };
                let k = if self.kind == Rabbit { (self.ph.sin().abs() * 1.5).min(1.2) } else { 1.0 }; if d.abs() < v * dt + 1.0 || self.t > self.until { self.x = if self.t > self.until { self.x } else { self.goal }; let u = 1.5 + self.rnd() * 3.0; self.go(St::Sit, u); } else { self.x += d.signum() * v * k * dt; }
            }
            St::Trick(k) => { let p = (self.t / self.until).min(1.0); if k == 1 { let (l, h) = self.span(&dock); let go = self.dir * 62.0 * sc * dt; if self.x + go > l && self.x + go < h { self.x += go; } else { self.dir = -self.dir; } spin = 360.0 * smooth(p); } else if k == 0 { spin = -360.0 * smooth((p - 0.12) / 0.72); } if p >= 1.0 { self.sqv += 3.0; self.go(St::Sit, 2.5); } }
            St::Held => {
                let c = cursor(); let (ox, oy) = (self.x, self.y); self.hold.0 *= 1.0 - e(10.0); self.hold.1 *= 1.0 - e(10.0); let (tx, ty) = (c.0 as f32 + self.hold.0, c.1 as f32 + 62.0 * sc + self.hold.1); self.x += (tx - self.x) * e(28.0); self.y += (ty - self.y) * e(28.0); let (nx, ny) = ((self.x - ox) / dt, (self.y - oy) / dt);
                self.angv += (nx - self.vx) * 0.32 / sc; self.shake = (self.shake + (nx - self.vx).abs() / sc * 0.0016 - dt * 2.2).clamp(0.0, 9.0); self.vx += (nx - self.vx) * 0.5; self.vy += (ny - self.vy) * 0.5; if nx.abs() > 90.0 * sc { self.dir = nx.signum(); } self.ph += dt * (7.0 + (nx.abs() / sc * 0.01).min(10.0));
            }
            St::Fall => {
                self.air += dt; let prev = self.y; let g = 2300.0 * sc; self.vy += g * dt; let f = self.floor(&dock, prev); let high = f - self.y > 150.0 * sc; if self.air > 0.16 && self.vy > 0.0 && (high || self.chute > 0.4) { self.chute = (self.chute + dt * 5.0).min(1.0); } if self.chute > 0.0 { let top = match self.kind { Rabbit => 190.0, Panda => 150.0, Capy => 230.0 } * sc; if self.vy > top { self.vy += (top - self.vy) * e(9.0 * self.chute); } if self.kind == Capy { self.vx += (self.dir * 210.0 * sc - self.vx) * e(3.0); } else { self.vx *= 1.0 - e(1.4); self.angv += (self.clock * 2.6).cos() * 60.0 * dt; } }
                self.x += self.vx * dt; self.y += self.vy * dt; self.ph += dt * 11.0; let (l, r) = (self.mon.work.left as f32 + 24.0 * sc, self.mon.work.right as f32 - 24.0 * sc); if self.x < l || self.x > r { self.x = self.x.clamp(l, r); self.vx *= -0.5; self.dir = -self.dir; } if self.vx.abs() > 60.0 * sc { self.dir = self.vx.signum(); }
                let f = self.floor(&dock, prev); if self.vy >= 0.0 && self.y >= f { self.y = f; let hit = self.vy / sc; self.sqv += (hit / 130.0).clamp(1.5, 7.0); (self.vx, self.vy, self.air) = (0.0, 0.0, 0.0); self.home = self.x; if self.shake > 2.5 { self.dizzy = 2.6; } self.shake = 0.0; if hit > 500.0 { for i in 0..6 { let a = self.rnd(); self.parts.push(Part { k: Pk::Crumb, x: (i as f32 - 2.5) * 7.0, y: -2.0, vx: (i as f32 - 2.5) * 26.0, vy: -40.0 - 40.0 * a, t: 0.0, life: 0.5, s: 2.0 + a, c: rgba(230, 226, 220, 0.8) }); } } let u = 2.0 + self.rnd() * 2.0; self.go(St::Sit, u); }
            }
            St::Sleep => { self.zed -= dt; if self.zed <= 0.0 { self.zed = 1.7; self.parts.push(Part { k: Pk::Zed, x: 24.0 * self.dir, y: -34.0, vx: 7.0 * self.dir, vy: -13.0, t: 0.0, life: 2.6, s: 1.0, c: WHITE }); } if self.t > self.until { self.go(St::Sit, 2.0); } }
            St::Eat => { if self.t < 7.8 && self.t > 0.8 && self.rnd() < dt * 5.0 { let c = match self.kind { Rabbit => rgb(245, 140, 50), Panda => rgb(120, 180, 70), Capy => rgb(235, 80, 90) }; let a = self.rnd(); self.parts.push(Part { k: Pk::Crumb, x: 16.0 * self.dir, y: -42.0, vx: (a - 0.3) * 40.0 * self.dir, vy: -20.0, t: 0.0, life: 0.6, s: 1.2 + a, c }); } if self.t > self.until { self.happy = 1.5; self.go(St::Sit, 2.5); } }
            _ => if self.t > self.until { self.think(&dock); }
        }
        if self.st != St::Fall { self.chute = (self.chute - dt * 6.0).max(0.0); }
        // everything eases into the new pose
        let to = self.want(); let k = e(if matches!(self.st, St::Held | St::Fall | St::Trick(_)) { 16.0 } else { 8.0 }); for (i, w) in self.w.iter_mut().enumerate() { *w += ((i == to) as u8 as f32 - *w) * k; } self.face += (self.dir - self.face) * e(13.0); self.eat += (((self.st == St::Eat) as u8 as f32) - self.eat) * e(9.0);
        let m = (dt / 0.008).ceil().max(1.0); let h = dt / m; for _ in 0..m as i32 { self.sqv += (-330.0 * self.sq - 17.0 * self.sqv) * h; self.sq += self.sqv * h; let air = matches!(self.st, St::Held | St::Fall); self.angv += (-if air { 95.0 } else { 240.0 } * self.ang - if air { 5.0 } else { 22.0 } * self.angv) * h; self.ang = (self.ang + self.angv * h).clamp(-75.0, 75.0); }
        for p in &mut self.parts { p.t += dt; if p.t < 0.0 { continue; } if p.k == Pk::Crumb { p.vy += 380.0 * dt; } p.x += p.vx * dt; p.y += p.vy * dt; } self.parts.retain(|p| p.t < p.life);
        self.put(); self.draw(spin);
        let calm = self.calm(); let busy = calm.is_none() || self.st == St::Eat; self.win.hit_areas(rc(OX - 36.0, OY - 74.0, 72.0, 76.0), &if busy { vec![rc(4.0, 0.0, W - 8.0, H_ - 4.0)] } else if self.st == St::Sleep { vec![rc(OX - 50.0, OY - 90.0, 100.0, 60.0)] } else { vec![] });
        if let Some(ms) = calm { self.next = n + Duration::from_millis(ms); wake(ms); false } else { true }
    }

    fn draw(&self, spin: f32) {
        let mut q: Pose = [0.0; 14]; for (w, p) in self.w.iter().zip(&POSES) { for i in 0..14 { q[i] += w * p[i]; } }
        let (k, t, ph) = (self.kind, self.clock, self.ph); let asleep = self.st == St::Sleep; let air = self.w[4] + self.w[5]; let mut lift = 0.0; let mut hr = 0.0; let br = (t * if asleep { 1.7 } else { 2.4 }).sin();
        match self.st {
            St::Walk => if k == Rabbit { let h = ph.sin().abs(); lift = h * 11.0; let s = ph.cos() * ph.sin().signum(); q[2] += -9.0 * s; for i in [6, 8] { q[i] += 7.0 * h; } for i in [10, 12] { q[i] -= 7.0 * h; } } else { for (i, f) in [(6, 0.0), (8, 3.1), (10, 2.2), (12, 5.3)] { q[i] += (ph + f).sin() * 6.0; q[i + 1] -= (ph + f).cos().max(0.0) * 4.5; } q[1] += (ph * 2.0).sin() * 0.9; q[4] += (ph * 2.0 + 0.6).sin() * 1.3; hr = (ph).sin() * 2.5; },
            St::Trick(n) => { let p = (self.t / self.until).min(1.0); match n { 0 => lift = (std::f32::consts::PI * ((p - 0.08) / 0.84).clamp(0.0, 1.0)).sin() * 54.0, 1 => { lift = 3.0 * (p * 9.0).sin().abs(); } _ => { let b = self.t * 11.0; lift = b.sin().abs() * 9.0; hr = (b * 0.5).sin() * 13.0; q[2] += (b * 0.5).sin() * 9.0; q[6] += 8.0; q[7] -= 14.0 + 9.0 * b.sin(); q[8] -= 26.0; q[9] -= 14.0 - 9.0 * b.sin(); } } }
            St::Held => for (i, f) in [(6, 0.0), (8, 2.0), (10, 1.0), (12, 4.0)] { q[i] += (ph + f).sin() * 5.0; q[i + 1] += (ph * 1.3 + f).cos() * 3.0; },
            St::Fall => for (i, f) in [(6, 0.0), (8, 2.0), (10, 1.0), (12, 4.0)] { let a = if self.chute > 0.5 { 2.0 } else { 6.0 }; q[i] += (ph * 1.6 + f).sin() * a; q[i + 1] += (ph * 1.9 + f).cos() * a * 0.6; if self.kind != Capy && i < 9 { q[i + 1] -= 12.0 * (1.0 - self.chute * 0.4); } },
            _ => {}
        }
        // breathing, chewing, looking around
        q[1] -= br * 0.5; q[4] -= br * if asleep { 1.0 } else { 0.7 }; if matches!(self.st, St::Sit | St::Lie) && self.happy <= 0.0 { hr += (t * 0.9).sin() * 4.0; q[3] += (t * 0.55).sin() * 1.6; } if self.happy > 0.0 { hr += (t * 9.0).sin() * 4.0; }
        let ew = self.eat; if ew > 0.01 { let r = (t * 11.0).sin(); q[4] += r * 0.9 * ew; let (fx, fy) = (q[3] + 12.0, q[4] + 13.0); for (i, o) in [(6, 0.0), (8, 5.0)] { q[i] += (fx + o - q[i]) * ew; q[i + 1] += (fy + o * 0.3 + r - q[i + 1]) * ew; } }
        if self.dizzy > 0.0 { hr += (t * 7.0).sin() * 10.0; }
        let near = self.face; let fc = if near.abs() < 0.16 { 0.16 * if near < 0.0 { -1.0 } else { 1.0 } } else { near }; let sq = self.sq.clamp(-0.28, 0.28); let z = match k { Rabbit => 0.92, Panda => 1.04, Capy => 1.04 };
        self.win.draw(|c| {
            c.push(mmove(OX, OY));
            if air < 0.5 { let w = 25.0 * (1.0 - lift / 110.0); oval(c, 0.0, -1.0, w, 2.6, 0.0, rgba(0, 0, 0, 0.20 * (1.0 - air * 2.0) * (1.0 - lift / 90.0))); }
            if self.chute > 0.01 && k == Panda { c.push(mrot(self.ang * 0.8, 0.0, -62.0)); self.canopy(c); c.pop(); }
            c.push(mmove(0.0, -lift)); c.push(mscale(fc * z, z, 0.0, 0.0)); if spin != 0.0 { c.push(mrot(spin, -1.0, if matches!(self.st, St::Trick(1)) { -20.0 } else { -28.0 })); } else { let a = self.ang * fc.signum(); c.push(mrot(a, 0.0, if air > 0.3 { -62.0 } else { 0.0 })); } c.push(mscale(1.0 + sq, 1.0 - sq, 0.0, if air > 0.5 { -62.0 } else { 0.0 }));
            self.body(c, &q, hr); c.pop(); c.pop(); c.pop(); c.pop();
            for p in self.parts.iter().filter(|p| p.t >= 0.0) { let f = p.t / p.life; let o = ((1.0 - f) * 2.5).min(1.0); match p.k {
                Pk::Heart => { let s = p.s * smooth(f * 7.0) * (1.0 + 0.15 * (p.t * 9.0).sin()); let x = p.x + (p.t * 4.0 + p.s).sin() * 5.0; heart(c, x, p.y, s + 1.3, WHITE.a(0.85 * o)); heart(c, x, p.y, s, p.c.a(o)); }
                Pk::Zed => { let o = (f * 5.0).min(1.0) * o; let s = 10.0 + 8.0 * f; for (d, col) in [(1.0, rgba(20, 24, 50, 0.7 * o)), (0.0, rgba(214, 228, 255, o))] { c.text("z", rc(p.x + (p.t * 2.4).sin() * 3.0 - 12.0 + d, p.y - 12.0 + d, 24.0, 24.0), ts(s).bold().c(), col); } }
                Pk::Crumb => c.circle(p.x, p.y, p.s, p.c.a(p.c.a * o)), Pk::Star => star(c, p.x, p.y, p.s, p.c.a(o)),
            } }
            if self.dizzy > 0.0 { let o = self.dizzy.min(1.0); for i in 0..4 { let a = t * 5.0 + i as f32 * 1.571; star(c, q[3] * fc + a.cos() * 22.0, q[4] - 20.0 + a.sin() * 5.0, 4.2, rgba(255, 208, 70, o)); } }
            c.pop();
        });
    }
    fn canopy(&self, c: &Cv) {
        let k = smooth(self.chute); let (w, h, y) = (44.0 * k, 34.0 * k, -104.0); let line = rgba(235, 235, 240, 0.9 * k); for x in [-1.0, -0.4, 0.4, 1.0f32] { c.line(x * w, y, x * 8.0, -66.0, line, 1.0); }
        for i in 0..5 { let (a, b) = (-1.0 + i as f32 * 0.4, -0.6 + i as f32 * 0.4); let mut v = vec![]; for j in 0..=6 { let u = a + (b - a) * j as f32 / 6.0; v.push((u * w, y - h * (1.0 - u * u).max(0.0).sqrt())); } v.push((b * w, y)); v.push(((a + b) / 2.0 * w, y - 5.0 * k)); v.push((a * w, y)); flat(c, &v, if i % 2 == 0 { rgb(235, 74, 84) } else { rgb(252, 246, 240) }); }
    }
    fn body(&self, c: &Cv, q: &Pose, hr: f32) {
        let k = self.kind; let (main, leg, bw, bh, lw) = match k { Rabbit => (rgb(246, 240, 236), rgb(240, 232, 228), 20.0, 15.5, 8.0), Panda => (rgb(250, 249, 246), rgb(48, 44, 50), 25.0, 19.0, 11.0), Capy => (rgb(178, 124, 80), rgb(142, 95, 60), 27.0, 18.5, 9.0) }; let far = leg.mix(rgb(30, 20, 30), 0.22); let edge = leg.mix(rgb(40, 22, 34), 0.42);
        let b = (q[0], q[1]); let at = |x: f32, y: f32| { let p = turn(x, y, q[2]); (b.0 + p.0, b.1 + p.1) }; let (sh, hp) = (at(bw * 0.5, 3.0), at(-bw * 0.55, 4.0)); let limb = |a: (f32, f32), i: usize, col: Col| { c.line(a.0, a.1, q[i], q[i + 1], edge, lw + 1.6); c.line(a.0, a.1, q[i], q[i + 1], col, lw); c.line(q[i], q[i + 1], q[i] + 2.5, q[i + 1] + 0.3, col, lw - 0.5); };
        // the hero's cape
        if k == Capy && self.chute > 0.01 { let n = smooth(self.chute); let s = at(8.0, -bh * 0.8); let f = |i: f32| ((self.clock * 13.0 + i).sin()) * 4.0; flat(c, &[(s.0 + 5.0, s.1 - 1.0), (s.0 - 24.0 * n, s.1 - 12.0 + f(0.0) * 0.6), (s.0 - 50.0 * n, s.1 - 7.0 + f(1.3)), (s.0 - 54.0 * n, s.1 + 9.0 + f(2.0)), (s.0 - 26.0 * n, s.1 + 7.0 + f(0.8) * 0.5), (s.0 + 3.0, s.1 + 6.0)], rgb(222, 52, 66)); }
        limb(hp, 12, far); limb(sh, 8, far);
        if k == Rabbit { let p = at(-bw * 0.95, 1.0); blob(c, p.0, p.1, 6.0, 6.0, 0.0, 2.0, WHITE); } else if k == Panda { let p = at(-bw * 0.95, 2.0); c.circle(p.0, p.1, 4.0, main); }
        blob(c, b.0, b.1, bw, bh, q[2], if k == Capy { 2.5 } else { 2.15 }, main);
        if k == Panda { let p = at(bw * 0.52, 0.0); oval(c, p.0, p.1, 7.5, bh * 0.86, q[2], leg); } else { let p = at(1.0, bh * 0.45); oval(c, p.0, p.1, bw * 0.66, bh * 0.42, q[2], if k == Rabbit { WHITE.a(0.8) } else { rgba(206, 156, 108, 0.75) }); }
        limb(hp, 10, leg); let paws = self.eat > 0.3 || matches!(self.st, St::Trick(2)); if !paws { limb(sh, 6, leg); }
        c.push(mmove(q[3], q[4])); c.push(mrot(q[5] + hr, 0.0, 6.0)); self.head(c, main); c.pop(); c.pop();
        if self.eat > 0.05 { let left = (1.0 - (self.t - 0.6).max(0.0) / 7.4).clamp(0.0, 1.0); if self.st == St::Eat && left > 0.03 { self.food(c, q[3] + 9.0, q[4] + 8.0, left, smooth(self.eat)); } }
        if paws { limb(sh, 6, leg); }
    }
    /// Held by the paws at (x, y) with its end in the mouth; gets shorter with every bite.
    fn food(&self, c: &Cv, x: f32, y: f32, left: f32, a: f32) {
        c.push(mmove(x, y)); c.push(mscale(a, a, 0.0, 0.0));
        match self.kind {
            Panda => { c.push(mrot(24.0, 0.0, 0.0)); let l = 8.0 + 34.0 * left; let g = rgb(122, 182, 68); let d = rgb(78, 134, 46); c.line(0.0, 0.0, l, 0.0, d, 6.6); c.line(0.0, 0.0, l, 0.0, g, 5.0); let mut i = l; while i > 2.0 { c.line(i, -2.6, i, 2.6, d, 1.4); i -= 10.0; } for (o, r) in [(2.0, -48.0), (8.0, 42.0), (0.0, -8.0)] { let p = turn(9.0, 0.0, r); oval(c, l - o + p.0, p.1, 9.0, 2.9, r, if r < 0.0 { rgb(96, 164, 58) } else { rgb(112, 178, 66) }); } c.pop(); }
            Rabbit => { c.push(mrot(30.0, 0.0, 0.0)); let l = 6.0 + 24.0 * left; for r in [-24.0, 0.0, 24.0f32] { let p = turn(6.0, 0.0, r); oval(c, l + p.0, p.1, 7.0, 2.1, r, rgb(92, 170, 66)); } let t = 2.0 + 3.6 * (1.0 - left); flat(c, &[(0.0, -t), (l - 2.0, -5.8), (l + 1.0, -3.0), (l + 1.0, 3.0), (l - 2.0, 5.8), (0.0, t)], rgb(246, 138, 44)); for i in [0.35, 0.62, 0.85f32] { c.line(l * i, -3.0, l * i, 0.2, rgb(214, 106, 26), 1.1); } c.pop(); }
            Capy => { c.push(mrot(-8.0, 0.0, 0.0)); let r = 9.0 + 9.0 * left; let arc = |r: f32| -> Vec<(f32, f32)> { (0..=14).map(|i| { let a = i as f32 / 14.0 * std::f32::consts::PI; (8.0 + r * a.cos(), 1.0 + r * a.sin()) }).collect() }; flat(c, &arc(r), rgb(64, 146, 62)); flat(c, &arc(r - 2.2), rgb(226, 240, 200)); flat(c, &arc(r - 3.6), rgb(238, 74, 86)); for (sx, sy) in [(-0.45, 0.28), (0.0, 0.5), (0.45, 0.28)] { oval(c, 8.0 + sx * r, 1.0 + sy * r, 0.9, 1.5, 0.0, INK); } c.pop(); }
        }
        c.pop(); c.pop();
    }
    fn eye(&self, c: &Cv, x: f32, y: f32, r: f32, line: Col) {
        let shut = self.st == St::Sleep; let glad = self.happy > 0.0 || matches!(self.st, St::Trick(_)); let blink = self.blink < 0.0 || (self.st == St::Lie && (self.clock * 0.3).sin() > 0.2); let wide = if matches!(self.st, St::Held | St::Fall) && !(self.kind == Capy) { 1.28 } else { 1.0 }; let w = r * 1.15;
        if self.dizzy > 0.0 { c.line(x - r, y - r, x + r, y + r, line, 1.5); c.line(x - r, y + r, x + r, y - r, line, 1.5); return; }
        if shut || blink && !glad { curve(c, (x - w, y), (x, y + r * 1.1), (x + w, y), line, 1.5); return; } if glad { curve(c, (x - w, y + r * 0.5), (x, y - r * 1.5), (x + w, y + r * 0.5), line, 1.6); return; }
        let r = r * wide; if self.kind == Panda { c.circle(x, y, r + 0.8, WHITE); } c.circle(x, y, r, INK); c.circle(x + r * 0.32, y - r * 0.38, r * 0.38, WHITE);
    }
    fn head(&self, c: &Cv, main: Col) {
        let t = self.clock; let asleep = self.w[3]; let fall = matches!(self.st, St::Fall); let chew = if self.st == St::Eat { (t * 11.0).sin() * 0.9 } else { 0.0 }; let shout = matches!(self.st, St::Held | St::Fall) && self.dizzy <= 0.0;
        match self.kind {
            Rabbit => {
                let fly = smooth(self.chute); if fly > 0.02 { c.line(0.0, -12.0, 0.0, -20.0, main, 5.0); for i in 0..2 { let a = (t * 34.0 + i as f32 * 3.14).cos(); let l = 27.0 * a; oval(c, l / 2.0, -21.0, (l / 2.0).abs().max(3.0), 4.0, 0.0, main.mix(rgb(120, 90, 100), 0.12 * i as f32)); oval(c, l / 2.0, -21.0, (l / 2.0).abs().max(3.0) * 0.7, 1.8, 0.0, PINK.a(0.8)); } oval(c, 0.0, -21.0, 28.0, 3.4, 0.0, WHITE.a(0.20)); }
                else { let tw = if (t * 0.7).sin() > 0.93 { (t * 26.0).sin() * 7.0 } else { 0.0 }; let hop = if self.st == St::Walk { -12.0 + self.ph.cos().abs() * -12.0 } else { 0.0 }; let up = if fall { 10.0 } else { 0.0 }; for (i, (x, a)) in [(-1.0, -24.0), (4.5, -4.0)].into_iter().enumerate() { let a = a + tw * i as f32 + hop + up - 62.0 * asleep - if self.st == St::Held { 10.0 } else { 0.0 }; let p = turn(0.0, -14.0, a); blob(c, x + p.0, -9.0 + p.1, 4.6, 14.5, a, 2.2, main); oval(c, x + p.0 * 1.02, -9.0 + p.1 * 1.02, 2.3, 10.5, a, PINK.a(0.75)); } }
                blob(c, 0.0, 0.0, 15.5, 13.5, 0.0, 2.15, main); oval(c, -4.0, 5.5, 3.2, 2.0, 0.0, PINK.a(0.55)); oval(c, 12.0, 5.0, 2.4, 2.0, 0.0, PINK.a(0.55)); self.eye(c, -1.0, -1.0, 2.5, INK); self.eye(c, 10.0, -1.0, 2.4, INK);
                oval(c, 5.6, 3.2, 1.9, 1.3, 0.0, rgb(232, 110, 134)); if shout { oval(c, 5.6, 7.8, 2.2, 2.6, 0.0, rgb(130, 50, 66)); } else { let y = 6.4 + chew * 0.5; curve(c, (5.6, 4.6), (4.6, y + 1.4), (2.6, y), INK, 1.1); curve(c, (5.6, 4.6), (6.8, y + 1.4), (8.8, y), INK, 1.1); if self.eat > 0.2 { c.rr(rc(4.4, 6.4 + chew * 0.4, 2.6, 2.8), 0.6, WHITE); } }
            }
            Panda => {
                let blk = rgb(48, 44, 50); for x in [-11.5, 11.0f32] { blob(c, x, -12.5, 6.2, 6.2, 0.0, 2.0, blk); oval(c, x, -12.0, 3.0, 3.0, 0.0, rgb(84, 76, 84)); } blob(c, 0.0, 0.0, 18.5, 16.0, 0.0, 2.2, main);
                oval(c, -4.6, 0.0, 4.9, 6.2, 24.0, blk); oval(c, 10.4, 0.0, 4.5, 6.0, -24.0, blk); let l = rgb(240, 238, 236); self.eye(c, -3.8, -0.6, 2.2, l); self.eye(c, 9.8, -0.6, 2.2, l); oval(c, -9.5, 7.0, 3.0, 1.9, 0.0, PINK.a(0.5)); oval(c, 14.0, 6.6, 2.0, 1.8, 0.0, PINK.a(0.5));
                oval(c, 3.6, 5.6, 2.6, 1.8, 0.0, INK); if shout { oval(c, 3.6, 10.4, 2.4, 2.6, 0.0, rgb(130, 50, 66)); } else { let y = 9.2 + chew * 0.6; curve(c, (3.6, 7.0), (2.4, y + 1.6), (0.2, y), INK, 1.2); curve(c, (3.6, 7.0), (4.8, y + 1.6), (7.0, y), INK, 1.2); }
            }
            Capy => {
                let dk = rgb(120, 78, 50); for x in [-9.0, 1.0f32] { blob(c, x, -12.0, 3.8, 4.2, -14.0, 2.0, dk); } blob(c, 0.0, 0.0, 16.0, 13.0, 0.0, 2.7, main); blob(c, 11.0, 3.6 + chew * 0.3, 11.0, 9.6, 0.0, 2.9, main.mix(dk, 0.16)); oval(c, 19.0, -1.6, 3.6, 3.0, 20.0, rgb(84, 54, 40)); c.circle(18.2, -1.8, 0.8, INK); c.circle(20.6, -1.4, 0.7, INK);
                self.eye(c, 0.0, -4.4, 2.3, INK); self.eye(c, 9.4, -5.0, 2.0, INK); if self.happy <= 0.0 && !matches!(self.st, St::Sleep | St::Trick(_)) && self.blink >= 0.0 && self.dizzy <= 0.0 { for (x, y) in [(0.0, -6.6), (9.4, -7.0)] { c.rr(rc(x - 3.2, y - 1.4, 6.4, 2.6), 1.2, main); c.line(x - 2.6, y + 1.2, x + 2.6, y + 1.2, dk, 1.0); } }
                curve(c, (9.0, 8.6 + chew), (14.0, 10.6 + chew), (19.0, 7.4 + chew), rgb(92, 58, 42), 1.3); oval(c, 2.0, 3.6, 2.8, 1.7, 0.0, rgba(236, 130, 110, 0.45));
                if self.orange > 0.0 { let o = smooth(self.orange * 3.0) * smooth((7.0 - self.orange) * 5.0 + 0.2); let y = -19.5 - (1.0 - o) * 14.0; blob(c, -3.0, y, 7.4 * o, 6.9 * o, 0.0, 2.0, rgb(250, 152, 40)); oval(c, 0.0, y - 7.4 * o, 3.8 * o, 1.6 * o, -24.0, rgb(92, 168, 62)); }
            }
        }
    }
}
