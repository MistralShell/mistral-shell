//! Two small widgets: free space on the drives and an internet speed test (speed.cloudflare.com, only after a click).
use crate::base::*;
use crate::gfx::*;
use crate::ui::*;
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, PartialEq, Debug)]
pub struct Disk { pub c: char, pub free: u64, pub all: u64 }
thread_local! { static DISKS: RefCell<Vec<Disk>> = const { RefCell::new(vec![]) }; static DAT: Cell<Option<Instant>> = const { Cell::new(None) }; }
static BUSY: AtomicBool = AtomicBool::new(false);
pub fn disk_n() -> usize { DISKS.with(|d| d.borrow().len()).clamp(1, 4) }
/// A sleeping drive can take seconds to answer, so this runs on its own thread.
fn look() {
    if DAT.with(|d| d.get()).is_some_and(|a| a.elapsed().as_secs() < 30) || BUSY.swap(true, Relaxed) { return; } DAT.with(|d| d.set(Some(Instant::now())));
    std::thread::spawn(|| {
        use windows::{core::HSTRING, Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives}}; let mut v = vec![];
        unsafe { let m = GetLogicalDrives(); for i in 0..26u8 { if m >> i & 1 == 0 { continue; } let c = (b'A' + i) as char; let p = HSTRING::from(format!("{c}:\\")); if GetDriveTypeW(&p) != 3 { continue; } let (mut free, mut all) = (0u64, 0u64); if GetDiskFreeSpaceExW(&p, Some(&mut free), Some(&mut all), None).is_ok() && all > 0 { v.push(Disk { c, free, all }); } } }
        on_ui(move |a| { BUSY.store(false, Relaxed); let (n, same) = DISKS.with(|d| { let n = d.borrow().len(); let s = *d.borrow() == v; let k = v.len(); *d.borrow_mut() = v; (n != k, s) }); if n { a.dock.reload(); } if !same { a.repaint(); } });
    });
}
pub fn size(b: u64) -> String { let g = b as f64 / 1_073_741_824.0; let s = if g >= 1000.0 { format!("{:.1} TB", g / 1024.0) } else if g >= 10.0 { format!("{} GB", g.round()) } else { format!("{g:.1} GB") }; if lang() == 0 { s } else { s.replace('.', ",") } }
pub fn disk_label() -> Option<String> { DISKS.with(|d| { let d = d.borrow(); (!d.is_empty()).then(|| d.iter().map(|d| format!("{}:  {} / {}", d.c, size(d.free), size(d.all))).collect::<Vec<_>>().join("   ·   ")) }) }
pub fn disk(c: &Cv, u: &mut Ui, r: Rc4) {
    look(); wake(30_000); let t_ = th(); let v = DISKS.with(|d| d.borrow().clone()); let w = r.w / v.len().clamp(1, 4) as f32;
    for (i, d) in v.iter().take(4).enumerate() {
        let b = rc(r.x + w * i as f32, r.y, w, r.h); let h = u.hit(id("disk", i), b); c.rr(b.grow(-2.0), ri(10.0), t_.ov(0.05 * h.hov)); let used = 1.0 - d.free as f32 / d.all as f32; let k = u.anim(id("diskk", i), used, 200.0, 28.0); let (cx, cy) = (b.x + 22.0, b.cy());
        c.ring(cx, cy, 13.0, t_.ov(0.11), 3.2); c.arc(cx, cy, 13.0, k, if used > 0.92 { RED } else { t_.accent }, 3.2); c.text(&d.c.to_string(), rc(cx - 12.0, cy - 9.0, 24.0, 17.0), ts(11.5).semi().c(), t_.text);
        c.text(&size(d.free), rc(b.x + 42.0, cy - 17.0, w - 42.0, 18.0), ts(13.0).semi(), t_.text); c.text(t("m.free"), rc(b.x + 42.0, cy + 1.0, w - 42.0, 15.0), ts(11.0), t_.sub); if h.click { open(&format!("{}:\\", d.c), None); }
    }
}

// ---------------------------------------------------------------- speed test
static RUN: AtomicBool = AtomicBool::new(false); static MBPS: AtomicU32 = AtomicU32::new(0); static PART: AtomicU32 = AtomicU32::new(0);
#[derive(Clone, Copy, PartialEq)]
enum Res { No, Bad, Ok(f32, u32, u16, u16) }
static RES: Mutex<Res> = Mutex::new(Res::No);
const HOST: &str = "speed.cloudflare.com"; const SECS: f32 = 6.0; const CAP: u64 = 250_000_000;
fn ping() -> Option<u32> { use std::net::{TcpStream, ToSocketAddrs}; let a = (HOST, 443).to_socket_addrs().ok()?.next()?; (0..4).filter_map(|_| { let n = Instant::now(); TcpStream::connect_timeout(&a, Duration::from_secs(2)).ok().map(|_| n.elapsed().as_millis().max(1) as u32) }).min() }
/// Four downloads side by side; the first moments, when connections speed up, do not count.
fn measure_net() -> Option<f32> {
    let got = Arc::new(AtomicU64::new(0)); let end = Arc::new(AtomicBool::new(false)); let t0 = Instant::now();
    let th: Vec<_> = (0..4).map(|_| { let (g, e) = (got.clone(), end.clone()); std::thread::spawn(move || while !e.load(Relaxed) { let r = crate::http::drain(HOST, "/__down?bytes=25000000", |n| { g.fetch_add(n as u64, Relaxed); !e.load(Relaxed) }); if r != Ok(200) { if let Err(e) = r { log(&format!("speed test: {e}")); } break; } }) }).collect();
    let (mut b0, mut t1) = (0, None); let mut last = 0.0;
    loop {
        std::thread::sleep(Duration::from_millis(100)); let s = t0.elapsed().as_secs_f32(); let b = got.load(Relaxed); if t1.is_none() && (s > 1.0 && b > 0) { (b0, t1) = (b, Some(Instant::now())); }
        if let Some(t) = t1 { let d = t.elapsed().as_secs_f32(); if d > 0.25 { last = (b - b0) as f32 * 8.0 / 1e6 / d; MBPS.store((last * 10.0) as u32, Relaxed); } } PART.store((s / SECS * 1000.0).max(b as f32 / CAP as f32 * 1000.0).min(1000.0) as u32, Relaxed); on_ui(|a| a.repaint());
        if s >= SECS || b >= CAP || th.iter().all(|t| t.is_finished()) { break; }
    }
    end.store(true, Relaxed); if last > 0.0 { Some(last) } else { None }
}
fn start() {
    if RUN.swap(true, Relaxed) { return; } MBPS.store(0, Relaxed); PART.store(0, Relaxed);
    std::thread::spawn(|| { let p = ping(); let r = p.and_then(|p| measure_net().map(|m| (m, p))); let n = now(); *RES.lock().unwrap_or_else(|e| e.into_inner()) = r.map_or(Res::Bad, |(m, p)| Res::Ok(m, p, n.wHour, n.wMinute)); RUN.store(false, Relaxed); on_ui(|a| a.repaint()); });
}
fn mbps(v: f32) -> String { let s = if v >= 1000.0 { format!("{:.2} Gb/s", v / 1000.0) } else if v >= 100.0 { format!("{} Mb/s", v.round()) } else { format!("{v:.1} Mb/s") }; if lang() == 0 { s } else { s.replace('.', ",") } }
pub fn speed(c: &Cv, u: &mut Ui, r: Rc4) {
    let t_ = th(); let run = RUN.load(Relaxed); let res = *RES.lock().unwrap_or_else(|e| e.into_inner()); let h = u.hit(id("speed", 0), r); c.rr(r, ri(10.0), t_.ov(0.05 * h.hov)); let (cx, cy) = (r.x + 23.0, r.cy());
    let k = u.anim(id("speedk", 0), if run { PART.load(Relaxed) as f32 / 1000.0 } else { 0.0 }, 160.0, 26.0).clamp(0.0, 1.0); c.ring(cx, cy, 15.0, t_.ov(0.11), 3.2); if k > 0.002 { c.arc(cx, cy, 15.0, k, t_.accent, 3.2); } squish(c, r, h.k(), || c.glyph(if run { "\u{E74B}" } else { "\u{EC4A}" }, cx, cy, 14.0, if run { t_.accent } else { t_.text })); let x = r.x + 47.0; let w = r.r() - x - 3.0;
    let (a, b) = if run { (mbps(MBPS.load(Relaxed) as f32 / 10.0), t("m.testing").to_string()) } else { match res { Res::No => (t("w.speed").into(), t("m.clickTest").into()), Res::Bad => (t("m.offline").into(), t("m.clickTest").into()), Res::Ok(m, p, hh, mm) => (mbps(m), format!("ping {p} ms · {hh:02}:{mm:02}")) } };
    c.text(&a, rc(x, cy - 18.0, w, 19.0), ts(if run || matches!(res, Res::Ok(..)) { 14.0 } else { 12.5 }).semi(), t_.text); c.text(&b, rc(x, cy + 1.0, w, 15.0), ts(11.0), t_.sub); if h.click { start(); }
}
#[cfg(test)]
mod tests { use super::*; #[test] fn sizes() { assert_eq!(size(94 << 30), "94 GB"); assert_eq!(size(3 << 29), "1.5 GB"); assert_eq!(size(2 << 40), "2.0 TB"); assert_eq!(mbps(93.44), "93.4 Mb/s"); } }
