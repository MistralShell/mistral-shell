//! Snow that grows on top of the dock. It can be rolled into balls, and balls stacked into a snowman.
use crate::{base::*, gfx::*};
use std::time::Instant;
const N: usize = 300; const DEEP: f32 = 14.0; const TAU: f32 = 110.0;

/// Top edge of the glass, left to right.
pub struct Edge(pub Vec<(f32, f32)>);
impl Edge {
    pub fn at(&self, x: f32) -> f32 {
        let v = &self.0; let i = v.partition_point(|p| p.0 < x); if i == 0 { return v[0].1; } if i >= v.len() { return v[v.len() - 1].1; }
        let (a, b) = (v[i - 1], v[i]); a.1 + (b.1 - a.1) * ((x - a.0) / (b.0 - a.0).max(0.001)).clamp(0.0, 1.0)
    }
    fn l(&self) -> f32 { self.0[0].0 } fn w(&self) -> f32 { (self.0[self.0.len() - 1].0 - self.l()).max(1.0) }
}
/// `x` counts from the middle of the dock, so the balls stay put when it gets wider.
struct Ball { id: u32, x: f32, y: f32, r: f32, vx: f32, vy: f32, rot: f32, on: Option<u32>, rest: bool, foot: f32, squash: f32, sv: f32, face: f32 }
struct Bit { x: f32, y: f32, vx: f32, vy: f32, r: f32, t: f32 }
struct Held { id: u32, dx: f32, dy: f32, lift: bool, moved: bool }
pub struct Snow { h: Vec<f32>, aim: Vec<f32>, balls: Vec<Ball>, bits: Vec<Bit>, held: Option<Held>, next: u32, look: (f32, f32), look_to: (f32, f32), at: Instant, fresh: bool, seed: u32 }

fn hash(n: u32) -> f32 { let mut x = n.wrapping_mul(0x9E37_79B1) ^ 0x5bd1_e995; x ^= x >> 15; x = x.wrapping_mul(0x85EB_CA77); x ^= x >> 13; (x & 0xffff) as f32 / 65535.0 }
fn noise(x: f32, s: u32) -> f32 { let i = x.floor(); let f = x - i; let k = f * f * (3.0 - 2.0 * f); let h = |n: f32| hash((n as i32 as u32).wrapping_add(s * 7919)); h(i) + (h(i + 1.0) - h(i)) * k }
impl Default for Snow {
    fn default() -> Self {
        let aim = (0..N).map(|i| { let x = i as f32; let e = (i.min(N - 1 - i) as f32 / 5.0).min(1.0); DEEP * (0.62 + 0.28 * noise(x / 26.0, 1) + 0.10 * noise(x / 7.0, 2)) * (1.0 - (1.0 - e) * (1.0 - e)).sqrt() }).collect();
        Snow { h: vec![0.0; N], aim, balls: vec![], bits: vec![], held: None, next: 1, look: (0.0, 0.0), look_to: (0.0, 0.0), at: Instant::now(), fresh: true, seed: 1 }
    }
}
impl Snow {
    fn rnd(&mut self) -> f32 { self.seed = self.seed.wrapping_add(1); hash(self.seed) }
    fn col(e: &Edge, x: f32) -> usize { ((((x - e.l()) / e.w()) * N as f32) as i32).clamp(0, N as i32 - 1) as usize }
    pub fn any(&self) -> bool { !self.balls.is_empty() || !self.bits.is_empty() || self.h.iter().any(|h| *h > 0.05) }
    /// Test help: all the snow at once.
    pub fn fill(&mut self) { self.h = self.aim.clone(); self.fresh = false; }
    pub fn holding(&self) -> bool { self.held.is_some() }
    fn rmax(room: f32) -> f32 { (room / 6.4).clamp(9.0, 22.0) }
    fn ball(&self, id: u32) -> Option<usize> { self.balls.iter().position(|b| b.id == id) }
    fn above(&self, id: u32) -> Option<usize> { self.balls.iter().position(|b| b.on == Some(id)) }
    /// Balls from the ground up.
    fn stack(&self, base: usize) -> Vec<usize> { let mut v = vec![base]; while let Some(n) = self.above(self.balls[v[v.len() - 1]].id) { if v.contains(&n) { break; } v.push(n); } v }
    fn height_under(&self, id: u32) -> usize { let (mut n, mut at) = (1, self.ball(id)); while let Some(p) = at.and_then(|i| self.balls[i].on) { n += 1; at = self.ball(p); if n > 5 { break; } } n }
    fn moving(&self, on: bool) -> bool {
        self.held.is_some() || !self.bits.is_empty() || self.balls.iter().any(|b| !b.rest || b.squash.abs() > 0.004 || b.sv.abs() > 0.05) || (!on && self.any()) || (self.look.0 - self.look_to.0).abs() + (self.look.1 - self.look_to.1).abs() > 0.02
            || self.balls.iter().any(|b| b.face > 0.0 && b.face < 1.0) || (self.fresh && on)
    }
    /// Asks for a frame only when something visible changed; growing needs one every second or two.
    pub fn idle(&mut self, on: bool, mouse: impl Fn() -> (f32, f32)) -> bool {
        if !on && !self.any() { self.fresh = true; self.at = Instant::now(); return false; }
        if self.moving(on) { return true; }
        if let Some(b) = self.balls.iter().find(|b| b.face > 0.5) {
            let (x, y) = mouse(); let q = |v: f32| (v * 3.0).round() / 3.0; let (dx, dy) = (x - b.x, y - b.y); let to = (q((dx / 260.0).clamp(-1.0, 1.0)), q((dy / 260.0).clamp(-1.0, 1.0)));
            if to != self.look_to { self.look_to = to; return true; } wake(300);
        }
        if self.h.iter().zip(&self.aim).any(|(h, a)| a - h > 0.35) { let el = self.at.elapsed().as_millis() as u64; if el >= 1500 { return true; } wake(1500 - el); }
        false
    }
    fn on_snow(&self, e: &Edge, x: f32, y: f32) -> bool { if x < e.l() || x > e.l() + e.w() { return false; } let (h, t) = (self.h[Self::col(e, x)], e.at(x)); h > 1.6 && y > t - h - 4.0 && y < t + 2.0 }
    fn ball_at(&self, c0: f32, x: f32, y: f32) -> Option<usize> { self.balls.iter().rposition(|b| { let (dx, dy) = (x - c0 - b.x, y - b.y); dx * dx + dy * dy < (b.r + 2.0).powi(2) }) }
    pub fn hit(&self, e: &Edge, c0: f32, x: f32, y: f32) -> bool { self.ball_at(c0, x, y).is_some() || self.on_snow(e, x, y) }
    pub fn grab(&mut self, e: &Edge, c0: f32, x: f32, y: f32) -> bool {
        let i = if let Some(i) = self.ball_at(c0, x, y) { i } else if self.on_snow(e, x, y) {
            let id = self.next; self.next += 1; self.balls.push(Ball { id, x: x - c0, y: e.at(x) - 5.0, r: 4.5, vx: 0.0, vy: 0.0, rot: 0.0, on: None, rest: false, foot: 0.0, squash: 0.25, sv: 0.0, face: 0.0 }); self.balls.len() - 1
        } else { return false };
        let b = &mut self.balls[i]; b.on = None; b.rest = false; (b.vx, b.vy) = (0.0, 0.0); self.held = Some(Held { id: b.id, dx: b.x - (x - c0), dy: b.y - y, lift: false, moved: false }); true
    }
    pub fn release(&mut self) {
        let Some(h) = self.held.take() else { return }; let Some(i) = self.ball(h.id) else { return };
        if self.balls[i].r < 5.5 { let b = self.balls.remove(i); self.puff(b.x, b.y, b.r, 5); return; }
        let b = &mut self.balls[i]; b.vx = b.vx.clamp(-420.0, 420.0); b.vy = b.vy.clamp(-420.0, 420.0); if !h.moved { (b.vx, b.vy) = (0.0, 0.0); }
    }
    /// Right click: the ball falls apart and its snow goes back on the dock.
    pub fn smash(&mut self, c0: f32, x: f32, y: f32) -> bool { let Some(i) = self.ball_at(c0, x, y) else { return false }; let b = self.balls.remove(i); self.puff(b.x, b.y, b.r, (b.r * 2.2) as usize); true }
    fn puff(&mut self, x: f32, y: f32, r: f32, n: usize) {
        for _ in 0..n.min(200usize.saturating_sub(self.bits.len())) { let (a, d, s, q) = (self.rnd() * 6.283, self.rnd().sqrt() * r, self.rnd(), self.rnd()); self.bits.push(Bit { x: x + a.cos() * d, y: y + a.sin() * d, vx: a.cos() * (30.0 + 90.0 * s), vy: a.sin() * 70.0 - 60.0 - 60.0 * s, r: 0.8 + 1.8 * q, t: 0.0 }); }
    }
    /// One frame. `room` = free height above the glass.
    pub fn step(&mut self, on: bool, e: &Edge, c0: f32, room: f32, (mx, my): (f32, f32), dt: f32) -> bool {
        let el = self.at.elapsed().as_secs_f32(); self.at = Instant::now(); let dt = dt.min(0.033); let cw = e.w() / N as f32; let rmax = Self::rmax(room);
        if !on {
            self.held = None; let k = (-dt * 3.5).exp(); for h in &mut self.h { *h = if *h < 0.12 { 0.0 } else { *h * k }; } for b in &mut self.balls { b.r -= dt * 16.0; } self.balls.retain(|b| b.r > 1.5);
        } else {
            let k = 1.0 - (-el / TAU).exp(); for (h, a) in self.h.iter_mut().zip(&self.aim) { *h += (a - *h) * k; }
            if self.fresh { let k = 1.0 - (-dt * 1.6).exp(); let mut left = false; for (h, a) in self.h.iter_mut().zip(&self.aim) { let g = a * 0.3; if *h < g { *h += (g - *h) * k; left |= g - *h > 0.15; } } self.fresh = left; }
        }
        // the ball in the hand: rolls and picks snow up, or hangs in the air
        if let Some(mut hd) = self.held.take() { if let Some(i) = self.ball(hd.id) {
            let ease = 1.0 - (-dt * 16.0).exp(); hd.dx *= 1.0 - ease * 0.4; hd.dy *= 1.0 - ease * 0.4; let b = &mut self.balls[i]; let (ox, oy) = (b.x, b.y); let half = e.w() / 2.0 + 40.0; let (tx, ty) = ((mx - c0 + hd.dx).clamp(-half, half), (my + hd.dy).max(b.r + 2.0));
            let over = |x: f32| x + c0 > e.l() && x + c0 < e.l() + e.w(); let floor = |x: f32, r: f32| e.at(x + c0) - r - 0.5;
            if hd.lift { if over(b.x) && ty > floor(b.x, b.r) - 3.0 { hd.lift = false; } } else if ty < floor(b.x, b.r) - b.r * 0.9 - 5.0 || !over(tx) { hd.lift = true; }
            if (tx - b.x).abs() > 1.5 { hd.moved = true; }
            b.x += (tx - b.x) * ease;
            if hd.lift { b.y += (ty - b.y) * ease; if over(b.x) { b.y = b.y.min(floor(b.x, b.r)); } hd.moved = true; } else {
                b.y += (floor(b.x, b.r) - b.y) * (1.0 - (-dt * 30.0).exp()); let d = b.x - ox; b.rot += d / b.r;
                if d.abs() > 0.01 && b.r < rmax {
                    let (a, z) = (ox.min(b.x) + c0 - b.r * 0.45, ox.max(b.x) + c0 + b.r * 0.45); let mut got = 0.0;
                    for c in Self::col(e, a)..=Self::col(e, z) { let keep = 0.7 + 0.8 * hash(c as u32 + 91); let g = (self.h[c] - keep).max(0.0) * 0.8; self.h[c] -= g; got += g * cw; }
                    b.r = (b.r * b.r + got * 0.55 / std::f32::consts::PI).sqrt().min(rmax);
                }
            }
            if dt > 0.0 { b.vx += ((b.x - ox) / dt - b.vx) * 0.35; b.vy += ((b.y - oy) / dt - b.vy) * 0.35; } self.held = Some(hd);
        } }
        let held = self.held.as_ref().map(|h| h.id); let ids: Vec<u32> = self.balls.iter().map(|b| b.id).collect(); let mut dents = vec![];
        for id in ids {
            let i = self.ball(id).unwrap(); let b = &mut self.balls[i]; let (s0, dts) = (b.squash, dt); b.sv += (-420.0 * s0 - 20.0 * b.sv) * dts; b.squash += b.sv * dts; if held == Some(id) { continue; }
            // standing on another ball
            if let Some(p) = self.balls[i].on {
                if let (Some(j), true) = (self.ball(p), held != Some(p)) { let (px, py, pr) = (self.balls[j].x, self.balls[j].y, self.balls[j].r); let b = &mut self.balls[i]; let k = 1.0 - (-dt * 18.0).exp(); b.x += (px - b.x) * k; b.y = py - (pr + b.r) * 0.84; b.rest = (px - b.x).abs() < 0.1; continue; }
                let b = &mut self.balls[i]; b.on = None; b.rest = false;
            }
            let (x, r) = (self.balls[i].x, self.balls[i].r); let over = x + c0 > e.l() + 3.0 && x + c0 < e.l() + e.w() - 3.0; let gy = if over { e.at(x + c0) - self.balls[i].foot - r + 1.0 } else { f32::MAX };
            if self.balls[i].rest { if over { self.balls[i].y = gy; } else { self.balls[i].rest = false; } continue; }
            let (py, vy) = { let b = &mut self.balls[i]; let p = b.y; b.vy += 1700.0 * dt; b.y += b.vy * dt; b.x += b.vx * dt; b.rot += b.vx * dt / b.r; (p, b.vy) };
            if vy > 0.0 {
                let y = self.balls[i].y; let free: Vec<usize> = (0..self.balls.len()).filter(|j| *j != i && self.balls[*j].rest && held != Some(self.balls[*j].id) && self.above(self.balls[*j].id).is_none()).collect();
                if let Some(j) = free.into_iter().find(|j| { let q = &self.balls[*j]; let d = (q.r + r) * 0.84; (q.x - x).abs() < q.r * 0.85 && py < q.y && y >= q.y - d }) {
                    let (qid, qx, qr) = (self.balls[j].id, self.balls[j].x, self.balls[j].r);
                    if self.height_under(qid) < 3 && r < qr * 1.3 { let b = &mut self.balls[i]; b.on = Some(qid); (b.vx, b.vy) = (0.0, 0.0); b.sv = 3.2; self.balls[j].sv += 2.0; let y = self.balls[i].y + r * 0.8; self.puff(qx, y, r * 0.6, 5); continue; }
                    let b = &mut self.balls[i]; b.vx = if x < qx { -130.0 } else { 130.0 }; b.vy = -120.0;
                }
            }
            let b = &mut self.balls[i]; if over && b.y >= gy {
                if b.vy > 160.0 { b.sv = (b.vy / 170.0).min(4.5); let c = Self::col(e, x + c0); b.foot = self.h[c].min(2.5); dents.push((x, r)); }
                b.y = gy; b.vy = 0.0; b.vx *= (-dt * 5.0).exp();
                let near = self.balls.iter().enumerate().find(|(j, q)| *j != i && q.on.is_none() && q.rest && (q.x - self.balls[i].x).abs() < (q.r + r) * 0.93).map(|(_, q)| (q.x, q.r));
                let b = &mut self.balls[i]; if let Some((qx, qr)) = near { let s = if b.x < qx { -1.0 } else { 1.0 }; b.x += s * (((qr + r) * 0.93 - (b.x - qx).abs()) * 0.3 + 0.2); b.rot += s * 0.05; } else if b.vx.abs() < 6.0 { b.vx = 0.0; b.rest = true; }
            }
        }
        for (x, r) in dents { let (a, z) = (Self::col(e, x + c0 - r * 0.7), Self::col(e, x + c0 + r * 0.7)); let mut lost = 0.0; for c in a..=z { let g = (self.h[c] - 2.5).max(0.0); self.h[c] -= g; lost += g; } if lost > 6.0 { let y = e.at(x + c0) - 2.0; self.puff(x, y, r, 8); } }
        self.balls.retain(|b| b.y < room + 400.0);
        // loose bits fall back and become snow again
        let mut land = vec![]; self.bits.retain_mut(|p| { p.t += dt; p.vy += 900.0 * dt; p.x += p.vx * dt; p.y += p.vy * dt; let x = p.x + c0; if x > e.l() && x < e.l() + e.w() { let c = Self::col(e, x); if p.vy > 0.0 && p.y > e.at(x) - self.h[c] { land.push((c, p.r)); return false; } } p.t < 1.6 });
        if on { for (c, r) in land { for (o, k) in [(-1i32, 0.25), (0, 0.5), (1, 0.25)] { let c = (c as i32 + o).clamp(0, N as i32 - 1) as usize; self.h[c] = (self.h[c] + r * r * 3.0 / cw * k).min(DEEP * 1.3); } } }
        // steep edges slide down
        let lim = cw * 0.85; for _ in 0..3 { for i in 1..N { let d = self.h[i] - self.h[i - 1]; if d.abs() > lim { let m = (d.abs() - lim) * 0.25 * d.signum(); self.h[i] -= m; self.h[i - 1] += m; } } }
        // whoever stands on top of at least one ball gets a face
        for i in 0..self.balls.len() { let b = &self.balls[i]; let top = b.on.is_some() && b.rest && self.above(b.id).is_none(); let b = &mut self.balls[i]; b.face = if top { (b.face + dt * 3.0).min(1.0) } else { (b.face - dt * 6.0).max(0.0) }; }
        let k = 1.0 - (-dt * 9.0).exp(); self.look.0 += (self.look_to.0 - self.look.0) * k; self.look.1 += (self.look_to.1 - self.look.1) * k;
        self.moving(on)
    }
    /// Parts of the window that must stay visible and take the mouse.
    pub fn rects(&self, e: &Edge, c0: f32) -> Vec<Rc4> {
        let mut v: Vec<Rc4> = vec![]; let m = self.h.iter().cloned().fold(0.0, f32::max);
        if m > 1.0 { let t = e.0.iter().map(|p| p.1).fold(f32::MAX, f32::min); v.push(rc(e.l(), t - m - 2.0, e.w(), m + 12.0)); }
        for b in &self.balls { v.push(rc(b.x + c0 - b.r * 1.8, b.y - b.r - 4.0, b.r * 3.6, b.r * 2.0 + 10.0)); }
        for p in &self.bits { v.push(rc(p.x + c0 - 6.0, p.y - 6.0, 12.0, 12.0)); }
        v
    }
    pub fn layer(&self, c: &Cv, e: &Edge) {
        if !self.h.iter().any(|h| *h > 0.05) { return; } let x = |i: usize| e.l() + e.w() * (i as f32 + 0.5) / N as f32; let mut v = Vec::with_capacity(2 * N);
        for i in 0..N { v.push((x(i), e.at(x(i)) - self.h[i])); }
        for i in (0..N).rev() { let h = self.h[i]; v.push((x(i), e.at(x(i)) + (h * 0.5).min(1.0) * (1.2 + 2.6 * noise(i as f32 / 11.0, 5)))); }
        let t = e.0.iter().map(|p| p.1).fold(f32::MAX, f32::min);
        if let Some(p) = path(&v, true) { c.fill_path(&p, t - DEEP, t + 5.0, &[(0.0, rgba(255, 255, 255, 1.0)), (0.6, rgba(240, 245, 252, 1.0)), (1.0, rgba(205, 217, 236, 1.0))]); let k = rgba(70, 90, 130, 0.20); c.stroke_path(&p, t - DEEP, t + 5.0, &[(0.0, k), (1.0, k)], 0.8); }
    }
    pub fn balls(&self, c: &Cv, c0: f32, scarf: Col) {
        for b in 0..self.balls.len() { if self.balls[b].on.is_none() || self.ball(self.balls[b].on.unwrap()).is_none() { self.man(c, c0, &self.stack(b), scarf); } }
        for p in &self.bits { c.circle(p.x + c0, p.y, p.r, rgba(240, 245, 252, (1.6 - p.t).clamp(0.0, 1.0))); }
    }
    fn man(&self, c: &Cv, c0: f32, st: &[usize], scarf: Col) {
        let top = &self.balls[st[st.len() - 1]]; let f = if st.len() > 1 { top.face } else { 0.0 }; let n = st.len();
        for (k, i) in st.iter().enumerate() {
            let b = &self.balls[*i]; let (x, y, r) = (b.x + c0, b.y, b.r); let q = b.squash.clamp(-0.25, 0.25);
            // twig arms, behind the ball under the head
            if f > 0.0 && k + 2 == n { for s in [-1.0f32, 1.0] { let col = rgba(104, 74, 52, f); let (ax, ay) = (x + s * r * 0.85, y - r * 0.15); let (bx, by) = (x + s * r * (0.85 + 0.75 * f), y - r * 0.62); let w = (r * 0.09).max(1.1); c.line(ax, ay, bx, by, col, w); let (mx, my) = (ax + (bx - ax) * 0.62, ay + (by - ay) * 0.62); c.line(mx, my, mx + s * r * 0.08, my - r * 0.30, col, w * 0.8); c.line(mx, my, mx + s * r * 0.32, my + r * 0.02, col, w * 0.8); } }
            let v: Vec<(f32, f32)> = (0..40).map(|j| { let a = j as f32 / 40.0 * std::f32::consts::TAU; let w = a - b.rot; let o = b.id as f32; let l = 1.0 + 0.022 * (3.0 * w + o).sin() + 0.014 * (5.0 * w + 2.0 * o).sin(); (x + a.cos() * r * l * (1.0 + q), y + a.sin() * r * l * (1.0 - q) + r * q) }).collect();
            if let Some(p) = path(&v, true) { c.fill_path(&p, y - r, y + r, &[(0.0, rgba(255, 255, 255, 1.0)), (0.55, rgba(240, 245, 252, 1.0)), (1.0, rgba(196, 209, 231, 1.0))]); let e = rgba(70, 90, 130, 0.22); c.stroke_path(&p, y - r, y + r, &[(0.0, e), (1.0, e)], 0.8); }
        }
        if f <= 0.0 { return; }
        let (x, y, r) = (top.x + c0, top.y + top.r * top.squash.clamp(-0.25, 0.25), top.r); let (gx, gy) = self.look; let coal = rgba(38, 40, 48, f);
        if n > 2 {
            let (w, h) = (r * 1.62, r * 0.42); let sy = y + r * 0.66; let d = scarf.mix(rgba(0, 0, 0, scarf.a), 0.22); c.rr(rc(x + r * 0.22, sy + h * 0.3, r * 0.42, r * 1.05), r * 0.10, d.a(f)); c.rr(rc(x - w / 2.0, sy, w, h), h / 2.0, scarf.a(f));
        } else { for k in 0..2 { let m = &self.balls[st[0]]; c.circle(x + gx * 0.8, m.y - m.r * 0.34 + k as f32 * m.r * 0.42, (m.r * 0.075).max(0.9), coal); } }
        let (fx, fy) = (x + gx * r * 0.36, y - r * 0.18 + gy * r * 0.16); for s in [-1.0f32, 1.0] { c.circle(fx + s * r * 0.32 * (1.0 - 0.18 * gx.abs()), fy, (r * 0.105).max(0.9), coal); }
        let (nx, ny) = (x + gx * r * 0.42, y + r * 0.10 + gy * r * 0.18); let (px, py) = (nx + gx * r * 0.85, ny + r * (0.10 + 0.26 * (1.0 - gx.abs())) + gy * r * 0.12); let (dx, dy) = (px - nx, py - ny); let l = (dx * dx + dy * dy).sqrt().max(0.01); let (ux, uy) = (-dy / l * r * 0.13, dx / l * r * 0.13);
        if let Some(p) = path(&[(nx + ux, ny + uy), (px, py), (nx - ux, ny - uy)], true) { let o = rgba(240, 128, 48, f); c.fill_path(&p, ny - r, ny + r, &[(0.0, o), (1.0, o)]); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn edge() -> Edge { Edge(vec![(100.0, 160.0), (110.0, 150.0), (1090.0, 150.0), (1100.0, 160.0)]) }
    fn run(s: &mut Snow, m: (f32, f32), n: usize) { for _ in 0..n { s.step(true, &edge(), 600.0, 150.0, m, 1.0 / 60.0); } }
    fn full() -> Snow { let mut s = Snow::default(); s.h = s.aim.clone(); s.fresh = false; s }
    fn make(s: &mut Snow, from: f32, to: f32) { assert!(s.grab(&edge(), 600.0, from, 146.0)); let n = 90; for i in 0..=n { run(s, (from + (to - from) * i as f32 / n as f32, 146.0), 1); } run(s, (to, 146.0), 30); }
    #[test] fn rolls_grows_and_stacks() {
        let mut s = full(); make(&mut s, 200.0, 420.0); s.release(); run(&mut s, (0.0, 0.0), 60); assert_eq!(s.balls.len(), 1); let r = s.balls[0].r; assert!(r > 12.0, "r {r}"); assert!(s.balls[0].rest); let x0 = s.balls[0].x + 600.0;
        for (a, z) in [(600.0, 760.0), (900.0, 1000.0)] { make(&mut s, a, z); run(&mut s, (z, 40.0), 40); run(&mut s, (x0, 20.0), 60); s.release(); run(&mut s, (0.0, 0.0), 120); }
        assert_eq!(s.stack(0).len(), 3, "snowman"); assert!(s.balls[2].face > 0.9); assert!(!s.moving(true) || s.look != s.look_to);
        assert!(s.smash(600.0, x0, s.balls[0].y)); run(&mut s, (0.0, 0.0), 200); assert_eq!(s.balls.len(), 2); assert!(s.balls.iter().all(|b| b.rest && b.y < 160.0 && b.y > 80.0));
    }
    #[test] fn off_the_edge_and_melting() {
        let mut s = full(); make(&mut s, 300.0, 180.0); run(&mut s, (60.0, 60.0), 60); s.release(); run(&mut s, (0.0, 0.0), 120); assert!(s.balls.is_empty());
        for _ in 0..400 { s.step(false, &edge(), 600.0, 150.0, (0.0, 0.0), 1.0 / 60.0); } assert!(!s.any()); assert!(!s.idle(false, || (0.0, 0.0)));
    }
    #[test] fn starts_thin_and_a_click_leaves_nothing() { let mut s = Snow::default(); run(&mut s, (0.0, 0.0), 300); let m = s.h.iter().cloned().fold(0.0, f32::max); assert!(m > 2.0 && m < 6.0, "{m}"); assert!(!s.moving(true)); let mut s = full(); assert!(s.grab(&edge(), 600.0, 500.0, 146.0)); s.release(); run(&mut s, (0.0, 0.0), 120); assert!(s.balls.is_empty() && s.bits.is_empty()); }
}
