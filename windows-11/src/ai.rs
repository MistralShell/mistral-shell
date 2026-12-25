//! What Claude Code and Codex are doing right now. Reads only the status files they keep on this PC; nothing is sent anywhere and no keys are touched.
use crate::base::*;
use serde::Deserialize;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum St { #[default] Off, Idle, Busy, Wait }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Info { pub st: St, pub since: u64, pub tokens: u64, pub h5: Option<f32>, pub week: Option<f32>, pub r5: u64, pub rw: u64, pub at: u64 }
impl Info { /// Percent still left of the 5-hour and the weekly limit.
    pub fn left(&self) -> (Option<f32>, Option<f32>) { let f = |v: Option<f32>| v.map(|p| (100.0 - p).clamp(0.0, 100.0).round()); (f(self.h5), f(self.week)) } }
/// 1 = Claude, 2 = Codex, 3 = both.
static WANT: AtomicU8 = AtomicU8::new(0); static RUN: AtomicU8 = AtomicU8::new(0);
pub fn now_ms() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }
pub fn want(n: u8) { WANT.store(n, Ordering::SeqCst); if n > 0 && RUN.swap(1, Ordering::SeqCst) == 0 { std::thread::spawn(run); } }
fn home() -> PathBuf { PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default()) }
fn run() {
    let mut c = Claude::default(); let mut x = Codex::default(); let mut last = [Info::default(), Info::default()];
    loop {
        let w = WANT.load(Ordering::SeqCst); if w == 0 { RUN.store(0, Ordering::SeqCst); return; }
        let v = [if w & 1 != 0 { c.read() } else { Info::default() }, if w & 2 != 0 { x.read() } else { Info::default() }];
        if v != last { last = v.clone(); on_ui(move |a| a.on_ai(v)); }
        std::thread::sleep(Duration::from_millis(2000));
    }
}
fn mtime(p: &Path) -> u64 { p.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64) }
fn midnight() -> u64 { let n = now(); now_ms() - ((n.wHour as u64 * 60 + n.wMinute as u64) * 60 + n.wSecond as u64) * 1000 }
/// "2026-12-25T17:11:05.123Z" → milliseconds.
fn iso(s: &str) -> u64 { let g = |a: usize, b: usize| s.get(a..b).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0); let (y, m, d) = (g(0, 4), g(5, 7), g(8, 10)); let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) }; let era = y / 400; let yoe = y - era * 400; let days = era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + (153 * m + 2) / 5 + d - 1 - 719468; ((days * 86400 + g(11, 13) * 3600 + g(14, 16) * 60 + g(17, 19)).max(0) * 1000) as u64 }
/// Reads whole new lines after `off` (at most `cap` bytes, newest first when there is more).
fn lines(p: &Path, off: &mut u64, cap: u64) -> Vec<u8> {
    let Ok(mut f) = std::fs::File::open(p) else { return vec![] }; let n = f.metadata().map_or(0, |m| m.len()); if n < *off { *off = 0; } let from = if n - *off > cap { n - cap } else { *off }; let skip = from > *off; let mut b = vec![]; if n == from || f.seek(SeekFrom::Start(from)).is_err() || f.take(n - from).read_to_end(&mut b).is_err() { return vec![]; }
    let end = b.iter().rposition(|c| *c == b'\n').map_or(0, |i| i + 1); *off = from + end as u64; b.truncate(end); if skip { let s = b.iter().position(|c| *c == b'\n').map_or(0, |i| i + 1); b.drain(..s); } b
}

/// The next whole lines after `off`, about 4 MB at a time.
fn part(p: &Path, off: &mut u64) -> Vec<u8> {
    let Ok(mut f) = std::fs::File::open(p) else { return vec![] }; let n = f.metadata().map_or(0, |m| m.len()); if n < *off { *off = 0; } let mut cap = 4u64 << 20;
    loop { let mut b = vec![]; if f.seek(SeekFrom::Start(*off)).is_err() || (&mut f).take(cap).read_to_end(&mut b).is_err() || b.is_empty() { return vec![]; } if let Some(i) = b.iter().rposition(|c| *c == b'\n') { b.truncate(i + 1); *off += b.len() as u64; return b; } if (b.len() as u64) < cap { return vec![]; } cap *= 2; }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
struct Sess { pid: u32, status: String, updated_at: f64, status_updated_at: f64, prompted_at: f64 }
#[derive(Deserialize)] struct L { timestamp: Option<String>, message: Option<M> }
#[derive(Deserialize)] struct M { id: Option<String>, usage: Option<U> }
#[derive(Deserialize, Default)] #[serde(default)] struct U { input_tokens: u64, cache_creation_input_tokens: u64, output_tokens: u64 }
#[derive(Default)]
struct Claude { lim: Info, seen: (u64, u64), off: HashMap<PathBuf, u64>, uses: HashMap<String, (u64, u64)>, n: u32 }
impl Claude {
    fn read(&mut self) -> Info {
        let mut o = Info::default(); let dir = home().join(".claude"); let mut best = (0u8, 0.0f64);
        for e in std::fs::read_dir(dir.join("sessions")).into_iter().flatten().flatten() {
            let p = e.path(); if p.extension().is_none_or(|x| x != "json") { continue; } let Some(s) = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice::<Sess>(&b).ok()) else { continue };
            if s.pid == 0 || exe_of(s.pid).is_none() { continue; } let k = s.status.to_lowercase(); let st = if k.contains("wait") || k.contains("permission") { St::Wait } else if k == "busy" || k.contains("work") || k.contains("run") { St::Busy } else { St::Idle };
            let r = (match st { St::Wait => 3, St::Busy => 2, _ => 1 }, s.updated_at); if r > best { best = r; o.st = st; o.since = if s.prompted_at > 0.0 { s.prompted_at } else { s.status_updated_at } as u64; }
        }
        // counting tokens is slower, so every fifth round is enough
        if self.n % 5 == 0 {
            let day = midnight();
            for d in std::fs::read_dir(dir.join("projects")).into_iter().flatten().flatten() { for e in std::fs::read_dir(d.path()).into_iter().flatten().flatten() {
                let p = e.path(); if p.extension().is_none_or(|x| x != "jsonl") || mtime(&p) < day { continue; } let off = self.off.entry(p.clone()).or_insert(0);
                // the whole file once (in pieces, it can be over 100 MB), later only what was added
                loop { let b = part(&p, off); if b.is_empty() { break; } for l in b.split(|c| *c == b'\n') { if l.len() < 40 || !has(l, b"\"output_tokens\":") { continue; } let Ok(j) = serde_json::from_slice::<L>(l) else { continue }; let (Some(t), Some(M { id: Some(id), usage: Some(u) })) = (j.timestamp, j.message) else { continue }; let t = iso(&t); if t >= day { let n = u.input_tokens + u.cache_creation_input_tokens + u.output_tokens; let e = self.uses.entry(id).or_insert((t, n)); e.1 = e.1.max(n); } } }
            } }
            self.uses.retain(|_, u| u.0 >= day);
        }
        self.n = self.n.wrapping_add(1); self.limits(); let l = &self.lim; (o.h5, o.week, o.r5, o.rw, o.at) = (l.h5, l.week, l.r5, l.rw, l.at); if o.r5 > 0 && o.r5 < now_ms() { o.h5 = o.h5.map(|_| 0.0); } if o.rw > 0 && o.rw < now_ms() { o.week = o.week.map(|_| 0.0); } o.tokens = self.uses.values().map(|u| u.1).sum(); o
    }
}
/// Claude Code keeps the last known plan usage in its own settings file; with the live connection it also hands us fresh numbers.
#[derive(Deserialize)] #[serde(rename_all = "camelCase")] struct CC { cached_usage_utilization: Option<CU> }
#[derive(Deserialize)] #[serde(rename_all = "camelCase")] struct CU { fetched_at_ms: f64, utilization: Option<UU> }
#[derive(Deserialize)] struct UU { five_hour: Option<UW>, seven_day: Option<UW> }
#[derive(Deserialize)] struct UW { utilization: Option<f32>, resets_at: Option<String> }
#[derive(Deserialize, serde::Serialize, Default)] #[serde(default)] struct Live { at: u64, h5: Option<f32>, week: Option<f32>, r5: u64, rw: u64 }
fn live_file() -> PathBuf { data_dir().join("claude-usage.json") }
impl Claude {
    fn limits(&mut self) {
        let (a, b) = (home().join(".claude.json"), live_file()); let m = (mtime(&a), mtime(&b));
        if m.0 != self.seen.0 { self.seen.0 = m.0; if let Some(u) = std::fs::read(&a).ok().and_then(|b| serde_json::from_slice::<CC>(&b).ok()).and_then(|c| c.cached_usage_utilization) { let at = u.fetched_at_ms as u64; if let (Some(v), true) = (u.utilization, at > self.lim.at) { let g = |w: &Option<UW>| w.as_ref().map_or((None, 0), |w| (w.utilization, w.resets_at.as_deref().map_or(0, iso))); let (x, y) = (g(&v.five_hour), g(&v.seven_day)); self.lim = Info { h5: x.0, r5: x.1, week: y.0, rw: y.1, at, ..Default::default() }; } } }
        if m.1 != self.seen.1 { self.seen.1 = m.1; if let Some(l) = std::fs::read(&b).ok().and_then(|b| serde_json::from_slice::<Live>(&b).ok()) { if l.at > self.lim.at { self.lim = Info { h5: l.h5, week: l.week, r5: l.r5, rw: l.rw, at: l.at, ..Default::default() }; } } }
    }
}
/// `--claude-usage`: Claude Code runs this as its status line and pipes its state in. Only the limit percentages are kept.
pub fn status_line() {
    let mut s = String::new(); let _ = std::io::stdin().read_to_string(&mut s); let v: serde_json::Value = serde_json::from_str(&s).unwrap_or_default(); let g = |k: &str| { let w = &v["rate_limits"][k]; (w["used_percentage"].as_f64().map(|x| x as f32), w["resets_at"].as_u64().unwrap_or(0) * 1000) };
    let ((h5, r5), (week, rw)) = (g("five_hour"), g("seven_day")); if h5.is_none() && week.is_none() { return; } let l = Live { at: now_ms(), h5, week, r5, rw };
    let tmp = live_file().with_extension(format!("{}.tmp", std::process::id())); let _ = std::fs::create_dir_all(data_dir()); if serde_json::to_vec(&l).ok().and_then(|b| std::fs::write(&tmp, b).ok()).is_none() || std::fs::rename(&tmp, live_file()).is_err() { let _ = std::fs::remove_file(&tmp); }
    let f = |v: Option<f32>| v.map_or("?".into(), |p| format!("{}%", (100.0 - p).clamp(0.0, 100.0).round())); println!("5h: {} / 100%  |  7d: {} / 100%", f(h5), f(week));
}
fn cc_file() -> PathBuf { home().join(".claude").join("settings.json") }
fn cc_read() -> Option<serde_json::Map<String, serde_json::Value>> { let b = match std::fs::read(cc_file()) { Ok(b) => b, Err(e) if e.kind() == std::io::ErrorKind::NotFound => b"{}".to_vec(), Err(_) => return None }; serde_json::from_slice(&b).ok() }
fn ours(m: &serde_json::Map<String, serde_json::Value>) -> bool { m.get("statusLine").and_then(|s| s["command"].as_str()).is_some_and(|c| c.contains("--claude-usage")) }
pub fn is_live() -> bool { cc_read().is_some_and(|m| ours(&m)) }
/// Adds or removes our status line in Claude Code's settings. Never replaces one the user made; the old file is kept as a copy.
pub fn set_live(on: bool) -> bool {
    let Some(mut m) = cc_read() else { return false }; if on == ours(&m) { return true; } if on && m.contains_key("statusLine") { return false; }
    if on { let e = std::env::current_exe().unwrap_or_default().display().to_string().replace('\\', "/"); let c = if e.contains(' ') { format!("\"{e}\" --claude-usage") } else { format!("{e} --claude-usage") }; m.insert("statusLine".into(), serde_json::json!({ "type": "command", "command": c })); } else { m.remove("statusLine"); }
    let f = cc_file(); if f.exists() && std::fs::copy(&f, f.with_file_name("settings.before-mistral.json")).is_err() { return false; } let t = f.with_file_name("settings.mistral.tmp"); serde_json::to_string_pretty(&m).ok().and_then(|s| std::fs::write(&t, s).ok()).is_some() && std::fs::rename(&t, &f).is_ok()
}
fn has(h: &[u8], n: &[u8]) -> bool { h.windows(n.len()).any(|w| w == n) }

#[derive(Deserialize)] struct CL { timestamp: Option<String>, payload: Option<CP> }
#[derive(Deserialize)] struct CP { r#type: Option<String>, rate_limits: Option<CR>, info: Option<CI> }
#[derive(Deserialize)] struct CI { total_token_usage: Option<CT> }
#[derive(Deserialize)] struct CT { total_tokens: Option<u64> }
#[derive(Deserialize)] struct CR { primary: Option<CW>, secondary: Option<CW> }
#[derive(Deserialize, Clone)] struct CW { used_percent: Option<f32>, resets_at: Option<u64> }
#[derive(Default)]
struct Codex { file: PathBuf, off: u64, busy: bool, since: u64, tokens: u64, lim: [Option<CW>; 2], alive: bool, n: u32 }
impl Codex {
    fn read(&mut self) -> Info {
        if self.n % 5 == 0 {
            let sub = |p: PathBuf| { let mut v: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect(); v.sort(); v.reverse(); v };
            let days: Vec<PathBuf> = sub(home().join(".codex").join("sessions")).into_iter().flat_map(&sub).flat_map(&sub).take(4).collect(); let f = days.into_iter().flat_map(&sub).max_by_key(|p| mtime(p)); if let Some(f) = f { if f != self.file { *self = Codex { file: f, lim: std::mem::take(&mut self.lim), n: self.n, ..Default::default() }; } }
            self.alive = procs().iter().any(|e| e.contains("codex"));
        }
        self.n = self.n.wrapping_add(1); let b = lines(&self.file, &mut self.off, 3 << 20);
        for l in b.split(|c| *c == b'\n') {
            if !(has(&l[..l.len().min(400)], b"event_msg")) { continue; } let Ok(j) = serde_json::from_slice::<CL>(l) else { continue }; let Some(p) = j.payload else { continue };
            match p.r#type.as_deref() { Some("task_started") => { self.busy = true; self.since = j.timestamp.as_deref().map_or(0, iso); } Some("task_complete" | "turn_aborted" | "turn_complete") => self.busy = false, _ => {} }
            if let Some(r) = p.rate_limits { if r.primary.is_some() { self.lim = [r.primary, r.secondary]; } } if let Some(t) = p.info.and_then(|i| i.total_token_usage).and_then(|t| t.total_tokens) { self.tokens = t; }
        }
        let m = mtime(&self.file); let lim = |w: &Option<CW>| w.as_ref().and_then(|w| Some(if w.resets_at.is_some_and(|r| r * 1000 < now_ms()) { 0.0 } else { w.used_percent? }));
        Info { st: if !self.alive { St::Off } else if self.busy && now_ms().saturating_sub(m) < 600_000 { St::Busy } else { St::Idle }, since: self.since, tokens: if m >= midnight() { self.tokens } else { 0 }, h5: lim(&self.lim[0]), week: lim(&self.lim[1]), r5: self.lim[0].as_ref().and_then(|w| w.resets_at).unwrap_or(0) * 1000, rw: self.lim[1].as_ref().and_then(|w| w.resets_at).unwrap_or(0) * 1000, at: m }
    }
}
fn procs() -> Vec<String> { let mut p = vec![0u32; 2048]; let mut n = 0u32; unsafe { let _ = windows::Win32::System::ProcessStatus::K32EnumProcesses(p.as_mut_ptr(), 8192, &mut n); } p.truncate(n as usize / 4); p.into_iter().filter(|p| *p > 4).filter_map(exe_of).map(|e| e.rsplit('\\').next().unwrap_or("").to_string()).collect() }
pub fn short(n: u64) -> String { let d = if lang() == 0 { "." } else { "," }; if n >= 10_000_000 { format!("{}M", n / 1_000_000) } else if n >= 1_000_000 { format!("{:.1}M", n as f64 / 1e6).replace('.', d) } else if n >= 1000 { format!("{}k", n / 1000) } else { n.to_string() } }
/// "2 h 15 min", "3 d 4 h"
pub fn span(ms: u64) -> String { let m = ms / 60000; if m >= 1440 { format!("{} d {} h", m / 1440, m / 60 % 24) } else if m >= 60 { format!("{} h {} min", m / 60, m % 60) } else { format!("{} min", m.max(1)) } }
pub fn clock(ms: u64) -> String { let s = ms / 1000; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }
