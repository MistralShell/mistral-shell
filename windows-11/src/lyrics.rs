//! Song words with timing from lrclib.net (free, no account). Only the song's title, artist and length are sent.
use crate::base::*;
use crate::live::Media;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

#[derive(Default, Clone)]
pub struct Lyrics { pub key: String, pub lines: Rc<Vec<(f64, String)>>, at: Option<Instant> }
thread_local! { static SEEN: RefCell<HashMap<String, Rc<Vec<(f64, String)>>>> = RefCell::new(HashMap::new()); }
/// Is there any place that shows them?
pub fn wanted() -> bool { (cfg().island && cfg().isl_lyrics) || cfg().widgets.iter().any(|w| w.enabled && w.r#type == "media") && wopt("media", "lyrics") }
impl Lyrics {
    /// Line being sung at `pos` seconds.
    pub fn at(&self, pos: f64) -> Option<usize> { self.lines.partition_point(|l| l.0 <= pos + 0.15).checked_sub(1) }
    /// Text of that line; None in instrumental parts. Comes back by itself when the next line starts.
    pub fn now(&self, m: &Media) -> Option<(usize, &str)> {
        if self.lines.is_empty() || !m.on { return None; } let p = m.now_pos(); let i = self.at(p); let n = i.map_or(0, |i| i + 1);
        if let (Some(l), true) = (self.lines.get(n), m.playing) { wake(((l.0 - p - 0.15).max(0.0) * 1000.0) as u64 + 5); }
        i.map(|i| (i, self.lines[i].1.as_str())).filter(|x| !x.1.is_empty())
    }
    /// Called every loop: a new song is looked up once it has stayed for a moment (players change title and length separately).
    pub fn tick(&mut self, m: &Media) {
        let k = if m.on && !m.title.trim().is_empty() && !m.artist.trim().is_empty() { format!("{}|{}", m.title, m.artist) } else { String::new() };
        if k != self.key { self.key = k; self.lines = SEEN.with(|s| s.borrow().get(&self.key).cloned()).unwrap_or_default(); self.at = (self.lines.is_empty() && !self.key.is_empty()).then(|| Instant::now() + Duration::from_millis(900)); }
        let Some(t) = self.at else { return }; if !wanted() { return; } let n = Instant::now(); if n < t { wake((t - n).as_millis() as u64 + 1); return; } self.at = None;
        let (key, title, artist, len) = (self.key.clone(), m.title.clone(), m.artist.clone(), m.len);
        std::thread::spawn(move || { let v = find(&title, &artist, len); on_ui(move |a| { let v = Rc::new(v.unwrap_or_default()); SEEN.with(|s| { let mut s = s.borrow_mut(); if s.len() > 60 { s.clear(); } s.insert(key.clone(), v.clone()); }); let l = &mut a.dock.live.ly; if l.key == key { l.lines = v; a.repaint(); } }); });
    }
}
pub fn enc(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
/// "Song (feat. X) - 2011 Remaster" → "Song"
fn plain(s: &str) -> String {
    let l = s.to_lowercase(); let mut end = s.len(); for k in [" (feat", " (with ", " (ft", " [feat", " - remaster", " - 19", " - 20", " - radio", " - single", " - live", " - bonus", " (remaster", " feat."] { if let Some(i) = l.find(k).filter(|i| *i > 0 && s.is_char_boundary(*i)) { end = end.min(i); } } s[..end].trim().into()
}
fn find(title: &str, artist: &str, len: f64) -> Option<Vec<(f64, String)>> {
    let first = artist.split([',', ';', '/', '&']).next().unwrap_or(artist).trim(); let ti = plain(title);
    let ask = |p: String| -> Option<serde_json::Value> { serde_json::from_str(&crate::http::get("lrclib.net", &p).ok()?).ok() }; let synced = |v: &serde_json::Value| v["syncedLyrics"].as_str().map(parse).filter(|l| l.len() > 2);
    if len > 1.0 { if let Some(l) = ask(format!("/api/get?track_name={}&artist_name={}&duration={}", enc(title), enc(artist), len.round())).as_ref().and_then(synced) { return Some(l); } }
    // the same song under a slightly different name, but never a version of another length: the words would run away
    let off = |v: &serde_json::Value| if len > 1.0 { (v["duration"].as_f64().unwrap_or(0.0) - len).abs() } else { 0.0 };
    let v = ask(format!("/api/search?track_name={}&artist_name={}", enc(&ti), enc(first)))?; v.as_array()?.iter().filter(|v| off(v) < 3.5 && v["syncedLyrics"].is_string()).min_by(|a, b| off(a).total_cmp(&off(b))).and_then(synced)
}
/// "[01:02.34] text" (also several times before one text)
fn parse(s: &str) -> Vec<(f64, String)> {
    let mut v = vec![];
    for l in s.lines() {
        let mut r = l.trim(); let mut t = vec![];
        while let Some((a, b)) = r.strip_prefix('[').and_then(|x| x.split_once(']')) { let Some((m, s)) = a.split_once(':') else { break }; let (Ok(m), Ok(s)) = (m.parse::<f64>(), s.parse::<f64>()) else { break }; t.push(m * 60.0 + s); r = b.trim_start(); }
        for t in t { v.push((t, r.trim().to_string())); }
    }
    v.sort_by(|a, b| a.0.total_cmp(&b.0)); v
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn lrc() { let v = parse("[ar: X]\n[00:12.50] Hej\n[00:05.00][01:05.00]Ref\n[00:20.00]\n"); assert_eq!(v, vec![(5.0, "Ref".into()), (12.5, "Hej".into()), (20.0, "".into()), (65.0, "Ref".into())]); }
    #[test] fn names() { assert_eq!(plain("Song (feat. X) - 2011 Remaster"), "Song"); assert_eq!(plain("Zażółć"), "Zażółć"); assert_eq!(enc("ż a"), "%C5%BC%20a"); }
}
