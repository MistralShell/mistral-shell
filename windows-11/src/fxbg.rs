//! Animated theme backgrounds. A tiny software "shader" paints a coarse picture that Direct2D scales up smoothly; sparks, snow and stars are drawn on top.
use crate::base::*;
use crate::gfx::*;
use std::cell::RefCell;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fx { No, Lava, Plasma, Aurora, Nebula, Fire, Waves, Matrix, Snow, Holo }
thread_local! { static T0: Instant = Instant::now(); static BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) }; }
const FRAME: u64 = 42;
fn h(n: i32, k: i32) -> f32 { let mut x = (n.wrapping_mul(374761393)).wrapping_add(k.wrapping_mul(668265263)) as u32; x = (x ^ (x >> 13)).wrapping_mul(1274126177); ((x ^ (x >> 16)) & 0xffff) as f32 / 65535.0 }
fn sm(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn noise(x: f32, y: f32) -> f32 { let (i, j) = (x.floor(), y.floor()); let (u, v) = (x - i, y - j); let (u, v) = (u * u * (3.0 - 2.0 * u), v * v * (3.0 - 2.0 * v)); let (i, j) = (i as i32, j as i32); let (a, b, c, d) = (h(i, j), h(i + 1, j), h(i, j + 1), h(i + 1, j + 1)); a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v }

/// Paint the current theme's effect into a glass shape. `solid` 0 = dock (vivid) … 1 = panel with text (calm).
pub fn glass(c: &Cv, r: Rc4, sh: Sh, solid: f32) { let t = th(); if t.fx != Fx::No { paint(c, r, sh, t.fx, &t.c, (0.80 - 0.54 * solid) * t.fxo, 1.0, cfg().theme_anim); } }
/// `zoom` < 1 shows the same pattern smaller (theme tiles in the settings).
pub fn paint(c: &Cv, r: Rc4, sh: Sh, fx: Fx, k: &[Col; 3], op: f32, zoom: f32, live: bool) {
    if fx == Fx::No || r.w < 4.0 || r.h < 4.0 { return; }
    let t = if live { wake(if FLYING.load(std::sync::atomic::Ordering::Relaxed) { 250 } else if LOAD.load(std::sync::atomic::Ordering::Relaxed) > 80 { 2 * FRAME } else { FRAME }); T0.with(|t| t.elapsed().as_secs_f32()) } else { 7.0 }; let (w, hh) = (r.w / zoom, r.h / zoom);
    let st = if hh < 100.0 { 3.4 } else { (hh / 84.0).clamp(4.0, 8.0) }; let (gw, gh) = ((w / st).ceil() as usize + 1, (hh / st).ceil() as usize + 1);
    if fx != Fx::Matrix && fx != Fx::Snow {
        BUF.with(|b| {
            let mut b = b.borrow_mut(); b.clear(); b.resize(gw * gh * 4, 0); field(&mut b, gw, gh, st, w, hh, fx, k, t); c.field(&b, gw as u32, gh as u32, r, st * zoom, sh, op);
        });
    }
    sparks(c, r, fx, k, op, zoom, t);
}
fn field(b: &mut [u8], gw: usize, gh: usize, st: f32, w: f32, hh: f32, fx: Fx, k: &[Col; 3], t: f32) {
    let mut blobs: Vec<(f32, f32, f32)> = vec![];
    if fx == Fx::Lava {
        let q = (hh * 0.30).clamp(11.0, 46.0); let n = ((w * hh) / (q * q * 13.0)).clamp(4.0, 18.0) as i32;
        for i in 0..n { let (a, b, d) = (h(i, 1), h(i, 2), h(i, 3)); let sp = 0.13 + 0.17 * b; let x = w * ((i as f32 + 0.5) / n as f32) + q * 1.4 * (t * (0.10 + 0.1 * a) + a * 6.3).sin(); let y = hh * (0.5 - 0.56 * (t * sp + d * 6.3).cos()); let z = q * (0.55 + 0.6 * d) * (1.0 + 0.10 * (t * 0.7 + a * 6.3).sin()); blobs.push((x, y, z * z)); }
    }
    for j in 0..gh {
        let y = j as f32 * st;
        for i in 0..gw {
            let x = i as f32 * st;
            let (c, a) = match fx {
                Fx::Lava => {
                    let mut f = 0.0; for (bx, by, q) in &blobs { let (dx, dy) = (x - bx, y - by); f += q / (dx * dx + dy * dy + 6.0); }
                    let v = y / hh; f += 0.9 * v.powi(10) + 0.35 * (1.0 - v).powi(10); let e = sm(0.86, 1.12, f);
                    (k[0].mix(k[1], sm(0.9, 1.9, f)).mix(k[2], sm(1.9, 5.0, f)), (e * 0.95).max(sm(0.12, 0.95, f) * 0.42))
                }
                Fx::Plasma => { let s = 0.011; let v = (x * s + t * 0.5).sin() + (y * s * 2.2 - t * 0.42).sin() + ((x + y) * s * 0.8 + t * 0.31).sin() + ((x - w * 0.5).hypot(y - hh * 0.5) * s * 1.5 - t * 0.6).sin(); let u = v * 0.125 + 0.5; (k[0].mix(k[1], sm(0.30, 0.62, u)).mix(k[2], sm(0.62, 0.92, u)), 0.55 + 0.35 * (v * 1.6).sin().abs()) }
                Fx::Aurora => {
                    let (mut c, mut a) = (Col::default(), 0.0f32); for n in 0..3 { let m = n as f32; let yc = hh * (0.42 + 0.26 * (x * 0.0052 * (1.0 + 0.45 * m) + t * (0.32 - 0.07 * m) + m * 2.1).sin()); let d = (y - yc) / (hh * 0.40); let v = (if d < 0.0 { (-d * d * 9.0).exp() } else { (-d * d * 3.0).exp() }) * (0.62 + 0.38 * (x * 0.034 + t * 0.8 + m * 1.9 + 1.6 * (x * 0.011 - t * 0.3).sin()).sin()); c.r += k[n].r * v; c.g += k[n].g * v; c.b += k[n].b * v; a += v; }
                    let q = a.max(0.001); (Col { r: c.r / q, g: c.g / q, b: c.b / q, a: 1.0 }, (a * 0.8).min(0.95))
                }
                Fx::Nebula => { let s = 0.010; let wx = noise(x * s + t * 0.05, y * s); let v = 0.65 * noise(x * s + wx * 1.8 - t * 0.04, y * s * 1.2 + t * 0.03) + 0.35 * noise(x * s * 2.7 + t * 0.07, y * s * 2.7 + 9.0); (k[0].mix(k[1], sm(0.32, 0.62, v)).mix(k[2], sm(0.40, 0.8, wx) * 0.55), sm(0.22, 0.85, v) * 0.95) }
                Fx::Fire => { let fh = hh.min(170.0); let v = ((y - (hh - fh)) / fh).max(0.0); let n = 0.62 * noise(x * 0.036, y * 0.040 + t * 1.5) + 0.38 * noise(x * 0.085 + 5.0, y * 0.09 + t * 2.6); let f = v * 0.92 + (n - 0.5) * 1.1; (k[0].mix(k[1], sm(0.35, 0.75, f)).mix(k[2], sm(0.78, 1.2, f)), sm(0.18, 0.72, f) * 0.95) }
                Fx::Waves => { let (mut c, mut a) = (Col::default(), 0.0f32); for n in 0..3 { let m = n as f32; let q = (hh * 0.12).min(26.0); let l = hh * (0.26 + 0.24 * m) + q * (x * 0.0125 * (1.0 + 0.35 * m) + t * (0.75 - 0.2 * m) + m * 2.0).sin() + q * 0.4 * (x * 0.031 - t * 0.5 + m).sin(); let e = sm(-1.5, 2.5, y - l); let v = e * (0.40 + 0.45 * (-(y - l).max(0.0) / (hh * 0.22)).exp()); c = c.mix(k[n], v); a += (1.0 - a) * v; } (c.a(1.0), a) }
                Fx::Holo => { let u = (x + y * 0.7) * 0.0046 - t * 0.14 + 0.25 * (x * 0.008 + t * 0.2).sin(); let p = u.rem_euclid(1.0) * 3.0; let i = p as usize % 3; let sh = ((x - y * 0.5) * 0.006 - t * 0.35).sin().max(0.0).powi(24); (k[i].mix(k[(i + 1) % 3], sm(0.0, 1.0, p.fract())).mix(WHITE, sh * 0.7), 0.42 + 0.4 * sh) }
                _ => (Col::default(), 0.0),
            };
            let a = a.clamp(0.0, 1.0); let q = (j * gw + i) * 4; let z = |v: f32| (v.clamp(0.0, 1.0) * a * 255.0) as u8; b[q] = z(c.b); b[q + 1] = z(c.g); b[q + 2] = z(c.r); b[q + 3] = (a * 255.0) as u8;
        }
    }
}
fn sparks(c: &Cv, r: Rc4, fx: Fx, k: &[Col; 3], op: f32, zoom: f32, t: f32) {
    // everything stays a little inside the shape, so no clipping is needed
    let b = r.grow(-4.0 * zoom); let area = b.w * b.h / (zoom * zoom);
    match fx {
        Fx::Nebula => for i in 0..(area / 1500.0).clamp(10.0, 70.0) as i32 { let tw = 0.5 + 0.5 * (t * (0.6 + 1.6 * h(i, 9)) + h(i, 8) * 6.3).sin(); c.circle(b.x + b.w * h(i, 5), b.y + b.h * h(i, 6), (0.5 + 0.8 * h(i, 7)) * zoom.max(0.7), WHITE.a(op * (0.12 + 0.8 * tw * tw))); },
        Fx::Fire => { let fh = b.h.min(150.0 * zoom); for i in 0..(b.w / zoom / 26.0).clamp(8.0, 40.0) as i32 { let p = (t * (0.22 + 0.35 * h(i, 4)) + h(i, 5)).fract(); let x = b.x + b.w * h(i, 6) + 5.0 * zoom * (t * 1.7 + i as f32).sin(); c.circle(x.clamp(b.x, b.r()), b.b() - fh * p, (0.7 + 0.9 * h(i, 7)) * zoom.max(0.6), k[2].a(op * (1.0 - p) * 0.95)); } }
        Fx::Lava => for i in 0..(area / 5200.0).clamp(4.0, 24.0) as i32 { let p = (t * (0.05 + 0.08 * h(i, 14)) + h(i, 15)).fract(); c.circle(b.x + b.w * h(i, 16), b.b() - b.h * p, (0.6 + 1.1 * h(i, 17)) * zoom.max(0.6), k[2].a(op * 0.55 * (p * 3.14).sin())); },
        Fx::Snow => for i in 0..(area / 1100.0).clamp(14.0, 150.0) as i32 { let (d, p) = (h(i, 3), (t * (0.022 + 0.055 * h(i, 4)) * (90.0 / (b.h / zoom)).clamp(0.35, 2.0) + h(i, 5)).fract()); let x = b.x + ((h(i, 6) + 0.012 * (t * (0.5 + d) + i as f32).sin() + t * 0.004).rem_euclid(1.0)) * b.w; c.circle(x, b.y + b.h * p, (0.8 + 1.7 * d) * zoom.max(0.55), k[if d > 0.5 { 2 } else { 1 }].a(op * (0.35 + 0.6 * d) * (p * 12.0).min(1.0) * ((1.0 - p) * 12.0).min(1.0))); },
        Fx::Matrix => { let dx = 11.0 * zoom; let dy = 7.5 * zoom; let n = (b.w / dx) as i32; let len = 7; let rows = b.h / dy + len as f32; for i in 0..n { if h(i, 21) < 0.28 { continue; } let p = (t * (2.6 + 5.0 * h(i, 22)) + h(i, 23) * 90.0) % (rows + 6.0 * h(i, 24)); let x = b.x + (i as f32 + 0.5) * dx; for s in 0..len { let y = b.y + (p.floor() - s as f32) * dy; if y < b.y || y > b.b() - dy { continue; } let g = h(i * 31 + ((y - b.y) / dy) as i32, 25 + (t * 2.0) as i32); let v = 1.0 - s as f32 / len as f32; c.rr(rc(x - 1.8 * zoom, y, (2.0 + 2.6 * g) * zoom, 1.6 * zoom), 0.8 * zoom, if s == 0 { k[2].a(op) } else { k[1].mix(k[0], 1.0 - v).a(op * v * 0.85) }); c.rr(rc(x - 1.8 * zoom, y + 2.6 * zoom, (1.4 + 3.0 * (1.0 - g)) * zoom, 1.6 * zoom), 0.8 * zoom, k[1].a(op * v * 0.7)); } } }
        _ => {}
    }
}
