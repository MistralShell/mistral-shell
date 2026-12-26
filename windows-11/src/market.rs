//! Prices of coins, shares, currencies and metals (Yahoo Finance, coins also from Binance; no account). Only symbols are sent, never what the user owns.
use crate::base::*;
use crate::gfx::*;
use crate::lyrics::enc;
use crate::ui::*;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct Hold { pub sym: String, pub n: f64, #[serde(skip_serializing_if = "Option::is_none")] pub paid: Option<f64> }
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "PascalCase", default)]
pub struct Alarm { pub sym: String, pub above: bool, pub price: f64 }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Quote { pub price: f64, pub pct: f64, pub pts: Vec<f32> }
#[derive(Default)]
struct State { q: HashMap<String, Quote>, asked: Vec<String>, at: Option<Instant>, fear: Option<(u32, Option<u32>)>, fear_at: Option<Instant>, busy: bool, ok: bool, ver: u32 }
static S: Mutex<Option<State>> = Mutex::new(None);
fn st<R>(f: impl FnOnce(&mut State) -> R) -> R { let mut g = S.lock().unwrap_or_else(|e| e.into_inner()); f(g.get_or_insert_with(State::default)) }
fn quote(s: &str) -> Option<Quote> { st(|x| x.q.get(s).cloned()) }

const UP: Col = rgba(82, 220, 140, 1.0); const AMBER: Col = rgba(255, 190, 70, 1.0);
const COINS: [(&str, &str); 24] = [("bitcoin", "BTC"), ("ethereum", "ETH"), ("ether", "ETH"), ("solana", "SOL"), ("dogecoin", "DOGE"), ("doge", "DOGE"), ("ripple", "XRP"), ("cardano", "ADA"), ("litecoin", "LTC"), ("polkadot", "DOT"), ("tron", "TRX"), ("avalanche", "AVAX"), ("chainlink", "LINK"), ("monero", "XMR"), ("stellar", "XLM"), ("binance", "BNB"), ("shiba", "SHIB"), ("shiba inu", "SHIB"), ("pepe", "PEPE"), ("toncoin", "TON"), ("bitcoin cash", "BCH"), ("tether", "USDT"), ("usdc", "USDC"), ("cosmos", "ATOM")];
const SHARES: [(&str, &str); 22] = [("apple", "AAPL"), ("tesla", "TSLA"), ("nvidia", "NVDA"), ("roblox", "RBLX"), ("microsoft", "MSFT"), ("google", "GOOGL"), ("alphabet", "GOOGL"), ("amazon", "AMZN"), ("meta", "META"), ("facebook", "META"), ("netflix", "NFLX"), ("spotify", "SPOT"), ("amd", "AMD"), ("intel", "INTC"), ("nike", "NKE"), ("disney", "DIS"), ("cd projekt", "CDR.WA"), ("cdprojekt", "CDR.WA"), ("orlen", "PKN.WA"), ("allegro", "ALE.WA"), ("pko", "PKO.WA"), ("coca-cola", "KO")];
const METALS: [(&str, &str); 6] = [("gold", "GC=F"), ("złoto", "GC=F"), ("zloto", "GC=F"), ("silver", "SI=F"), ("srebro", "SI=F"), ("золото", "GC=F")];
fn alias(l: &[(&str, &str)], w: &str) -> Option<String> { let w = w.trim().to_lowercase(); l.iter().find(|a| a.0 == w || a.1.to_lowercase() == w).map(|a| a.1.to_string()) }

pub fn base() -> String { cfg().money.clone().unwrap_or_else(|| ["USD", "PLN", "EUR", "EUR", "EUR", "UAH"][lang()].into()) }
/// The money a symbol is priced in; empty when unknown.
fn money_of(s: &str) -> &'static str {
    if s.ends_with("-USD") || s.ends_with("=F") { return "USD"; }
    let Some((_, x)) = s.rsplit_once('.') else { return "USD" };
    match x { "WA" => "PLN", "DE" | "F" | "PA" | "MC" | "AS" | "MI" | "BR" | "LS" | "HE" | "VI" | "IR" => "EUR", "L" => "GBp", "SW" => "CHF", "TO" | "V" => "CAD", "T" => "JPY", "HK" => "HKD", "ST" => "SEK", "CO" => "DKK", "OL" => "NOK", "AX" => "AUD", "PR" => "CZK", "KS" | "KQ" => "KRW", _ => "" }
}
pub fn short(s: &str) -> String { match s { "GC=F" => t("m.gold").into(), "SI=F" => t("m.silver").into(), _ => s.strip_suffix("-USD").unwrap_or(s).split('.').next().unwrap_or(s).to_string() } }
pub fn num(v: f64, dec: usize) -> String {
    let s = format!("{:.*}", dec, v.abs()); let (i, f) = s.split_once('.').map_or((s.as_str(), ""), |x| x); let en = lang() == 0; let mut o = String::new();
    for (n, c) in i.chars().enumerate() { if n > 0 && (i.len() - n) % 3 == 0 && i.len() > 4 { o.push(if en { ',' } else { '\u{a0}' }); } o.push(c); }
    if !f.is_empty() { o.push(if en { '.' } else { ',' }); o += f; } if v < 0.0 && o.chars().any(|c| ('1'..='9').contains(&c)) { o.insert(0, '−'); } o
}
fn dec(v: f64) -> usize { let v = v.abs(); if v >= 10_000.0 { 0 } else if v >= 1.0 || v == 0.0 { 2 } else if v >= 0.01 { 4 } else { 8 } }
fn cash(v: f64, m: &str) -> String { cash_d(v, m, dec(v)) }
fn cash_d(v: f64, m: &str, d: usize) -> String { let n = num(v, d); match m { "USD" => format!("${n}").replace("$−", "−$"), "GBP" => format!("£{n}").replace("£−", "−£"), "PLN" => format!("{n} zł"), "EUR" => format!("{n} €"), "UAH" => format!("{n} ₴"), "GBp" => format!("{n} p"), "" => n, _ => format!("{n} {m}") } }
fn pct(p: f64) -> String { format!("{} {}%", if p >= 0.0 { "▲" } else { "▼" }, num(p.abs(), if p.abs() >= 100.0 { 0 } else { 1 })) }
fn tone(p: f64) -> Col { if p >= 0.0 { UP } else { RED } }
fn on(ty: &str) -> bool { cfg().widgets.iter().any(|w| w.enabled && w.r#type == ty) }
fn fx_list() -> Vec<String> { let b = base(); cfg().currencies.iter().filter(|c| **c != b).take(4).cloned().collect() }
fn coins() -> Vec<String> { cfg().crypto.iter().map(|c| format!("{c}-USD")).collect() }
/// How many of the money `m` one unit of the user's own money is worth, turned around: value in `m` × this = value at home.
fn rate(m: &str) -> Option<f64> { let b = base(); let (m, k) = if m == "GBp" { ("GBP", 0.01) } else { (m, 1.0) }; if m.is_empty() { None } else if m == b { Some(k) } else { quote(&format!("{m}{b}=X")).map(|q| q.price * k) } }
/// Every symbol the switched-on widgets need.
fn needs() -> Vec<String> {
    let c = cfg(); let b = base(); let mut v: Vec<String> = vec![]; let tick = on("ticker");
    if on("crypto") || tick { v.extend(coins()); } if on("stocks") || tick { v.extend(c.stocks.iter().cloned()); } if on("fx") || tick { v.extend(fx_list().iter().map(|x| format!("{x}{b}=X"))); }
    if on("metals") || tick { v.push("GC=F".into()); v.push("SI=F".into()); } if on("alarm") { v.extend(c.alarms.iter().map(|a| a.sym.clone())); }
    if on("folio") { for h in &c.holdings { v.push(h.sym.clone()); let m = money_of(&h.sym); let m = if m == "GBp" { "GBP" } else { m }; if !m.is_empty() && m != b { v.push(format!("{m}{b}=X")); } } }
    v.sort(); v.dedup(); v
}

// ---------------------------------------------------------------- loading (worker threads)
fn json(host: &str, path: &str) -> Result<serde_json::Value, String> { serde_json::from_str(&crate::http::get(host, path)?).map_err(|e| e.to_string()) }
fn spark(j: &serde_json::Value) -> Option<Quote> {
    let pts: Vec<f32> = j["close"].as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).map(|x| x as f32).collect()).unwrap_or_default();
    let price = j["fulldayPrice"].as_f64().or(pts.last().map(|p| *p as f64)).filter(|p| *p > 0.0)?;
    let pct = j["fulldayChangePercent"].as_f64().or_else(|| j["chartPreviousClose"].as_f64().filter(|p| *p > 0.0).map(|p| (price / p - 1.0) * 100.0)).unwrap_or(0.0); Some(Quote { price, pct, pts })
}
fn candles(j: &serde_json::Value) -> Option<Quote> {
    let a = j.as_array()?; let f = |x: &serde_json::Value| x.as_str().and_then(|s| s.parse::<f64>().ok()); let pts: Vec<f32> = a.iter().filter_map(|k| f(&k[4])).map(|x| x as f32).collect(); let price = f(&a.last()?[4])?; let open = f(&a.first()?[1])?;
    if open <= 0.0 || price <= 0.0 { return None; } Some(Quote { price, pct: (price / open - 1.0) * 100.0, pts })
}
/// Prices of these symbols and whether any server answered.
fn load(v: &[String]) -> (HashMap<String, Quote>, bool) {
    let mut o = HashMap::new(); let mut ok = false;
    for c in v.chunks(18) {
        let l = c.iter().map(|s| enc(s)).collect::<Vec<_>>().join(",");
        match json("query1.finance.yahoo.com", &format!("/v8/finance/spark?symbols={l}&range=1d&interval=15m")) { Ok(j) => { ok = true; for s in c { if let Some(q) = spark(&j[s.as_str()]) { o.insert(s.clone(), q); } } } Err(e) => log(&format!("prices: {e}")) }
    }
    for s in v.iter().filter(|s| s.ends_with("-USD")) {
        if o.contains_key(s) { continue; } let c = s.trim_end_matches("-USD");
        match json("data-api.binance.vision", &format!("/api/v3/klines?symbol={}USDT&interval=1h&limit=24", enc(c))) { Ok(j) => { ok = true; if let Some(q) = candles(&j) { o.insert(s.clone(), q); } } Err(e) => log(&format!("coins: {e}")) }
    }
    (o, ok)
}
/// Called every frame: loads what is needed once a minute.
pub fn tick(hidden: bool) {
    if hidden && !(on("alarm") && !cfg().alarms.is_empty()) { return; } let need = needs(); let fear = on("fear"); if need.is_empty() && !fear { return; }
    let go = st(|s| {
        let gap = if s.ok || s.at.is_none() { 60 } else { 20 }; let new = need.iter().any(|n| !s.asked.contains(n)); let left = |a: Option<Instant>, g: u64| a.map_or(0, |a| (Duration::from_secs(g).saturating_sub(a.elapsed())).as_millis() as u64);
        let q = !need.is_empty() && (new || left(s.at, gap) == 0); let f = fear && left(s.fear_at, if s.fear.is_some() { 3600 } else { 60 }) == 0; if s.busy { return None; }
        if q || f { s.busy = true; return Some((q, f)); } if !need.is_empty() { wake(left(s.at, gap) + 20); } if fear { wake(left(s.fear_at, 3600) + 20); } None
    });
    let Some((q, f)) = go else { return };
    std::thread::spawn(move || {
        let r = q.then(|| load(&need));
        let g = f.then(|| json("api.alternative.me", "/fng/?limit=2").map_err(|e| log(&format!("fear: {e}"))).ok().and_then(|j| { let v = |i: usize| j["data"][i]["value"].as_str().and_then(|s| s.parse::<u32>().ok()).map(|v| v.min(100)); v(0).map(|a| (a, v(1))) }));
        st(|s| { s.busy = false; s.ver += 1; let n = Some(Instant::now()); if let Some((m, ok)) = r { s.at = n; s.ok = ok; s.asked = need; s.q.extend(m); } if let Some(g) = g { s.fear_at = n; if g.is_some() { s.fear = g; } } });
        on_ui(|a| { check(a); a.repaint(); });
    });
}
/// Rings the alarms whose price was reached; each rings once.
fn check(a: &mut crate::App) {
    if !on("alarm") { return; } let v = std::mem::take(&mut cfg().alarms); let (hit, keep): (Vec<_>, Vec<_>) = v.into_iter().partition(|x| quote(&x.sym).is_some_and(|q| reached(x, q.price))); cfg().alarms = keep; if hit.is_empty() { return; } cfg().save();
    unsafe { let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(windows::Win32::UI::WindowsAndMessaging::MB_ICONASTERISK); }
    for x in hit { let p = quote(&x.sym).map_or(x.price, |q| q.price); let m = money_of(&x.sym); a.toast(None, t("w.alarm"), &format!("{}  {}", short(&x.sym), cash(p, m)), &format!("{} {}", t(if x.above { "m.above" } else { "m.below" }), cash(x.price, m)), "\u{EA8F}", None); }
}
fn reached(a: &Alarm, p: f64) -> bool { if a.above { p >= a.price } else { p <= a.price } }

// ---------------------------------------------------------------- what the user types
fn split(s: &str) -> Vec<String> { let c = s.contains([',', ';', '\n']); s.split(|x: char| if c { matches!(x, ',' | ';' | '\n') } else { x.is_whitespace() }).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect() }
fn value(s: &str) -> Option<f64> { let s = s.trim_matches(|c: char| "$€£₴".contains(c)).to_lowercase(); let s = s.trim_end_matches("zł").replace(',', "."); let (s, k) = s.strip_suffix('k').map_or((s.as_str(), 1.0), |x| (x, 1000.0)); if !s.starts_with(|c: char| c.is_ascii_digit() || c == '.') { return None; } s.parse::<f64>().ok().map(|v| v * k).filter(|v| v.is_finite() && *v > 0.0) }
/// "Bitcoin 0,01 500" → name and its numbers; < and > are kept as a direction.
fn line(s: &str) -> Option<(String, Vec<f64>, Option<bool>)> {
    let s = s.replace('>', " > ").replace('<', " < "); let mut w = vec![]; let mut n = vec![]; let mut d = None;
    for x in s.split_whitespace() { match x { ">" => d = Some(true), "<" => d = Some(false), _ => match value(x) { Some(v) if !w.is_empty() => n.push(v), _ if n.is_empty() => w.push(x), _ => {} } } }
    if w.is_empty() || n.is_empty() { None } else { Some((w.join(" "), n, d)) }
}
/// Finds a symbol for a name. Err = no internet.
fn find(w: &str) -> Result<Option<String>, String> {
    if let Some(s) = alias(&METALS, w) { return Ok(Some(s)); } if let Some(s) = alias(&COINS, w) { return Ok(Some(format!("{s}-USD"))); } share(w)
}
fn share(w: &str) -> Result<Option<String>, String> {
    if let Some(s) = alias(&SHARES, w) { return Ok(Some(s)); } let j = json("query1.finance.yahoo.com", &format!("/v1/finance/search?q={}&quotesCount=6&newsCount=0", enc(w)))?;
    let v: Vec<&str> = j["quotes"].as_array().map(|a| a.iter().filter_map(|q| q["symbol"].as_str()).collect()).unwrap_or_default(); Ok(v.iter().find(|s| s.eq_ignore_ascii_case(w)).or(v.first()).map(|s| s.to_string()))
}
fn coin(w: &str) -> Result<Option<String>, String> { if let Some(s) = alias(&COINS, w) { return Ok(Some(s)); } let s = w.trim().to_uppercase(); let k = format!("{s}-USD"); let (q, ok) = load(&[k.clone()]); if !ok { return Err("offline".into()); } Ok(q.contains_key(&k).then_some(s)) }
/// Looks the names up in the background, then saves and says what was not found.
fn lookup<T: Send + 'static>(ty: &'static str, rows: Vec<(String, T)>, f: fn(&str) -> Result<Option<String>, String>, done: impl FnOnce(Vec<(String, T)>) + Send + 'static) {
    std::thread::spawn(move || {
        let (mut good, mut bad) = (vec![], vec![]);
        for (w, x) in rows { match f(&w) { Ok(Some(s)) => good.push((s, x)), Ok(None) => bad.push(w), Err(e) => { log(&format!("search: {e}")); on_ui(move |a| a.toast(None, t(winfo(ty).title), t(winfo(ty).title), t("m.offline"), "\u{EB55}", None)); return; } } }
        // fresh prices first: an alarm needs to know from which side the price comes
        let q = load(&good.iter().map(|g| if ty == "crypto" { format!("{}-USD", g.0) } else { g.0.clone() }).collect::<Vec<_>>()).0; st(|s| { s.q.extend(q); s.ver += 1; });
        on_ui(move |a| { done(good); cfg().save(); a.apply(); if !bad.is_empty() { a.toast(None, t(winfo(ty).title), t(winfo(ty).title), &t1("m.notFound", bad.join(", ")), "\u{E783}", None); } });
    });
}
fn uniq(v: Vec<(String, ())>) -> Vec<String> { let mut o: Vec<String> = vec![]; for (s, _) in v { if !o.contains(&s) && o.len() < 12 { o.push(s); } } o }
fn plain(v: f64) -> String { let s = format!("{v:.8}"); let s = s.trim_end_matches('0').trim_end_matches('.').to_string(); if lang() == 0 { s } else { s.replace('.', ",") } }
fn typed(s: &str) -> String { match s { "GC=F" | "SI=F" => short(s).to_lowercase(), _ => s.strip_suffix("-USD").unwrap_or(s).into() } }
pub fn editable(ty: &str) -> bool { matches!(ty, "crypto" | "stocks" | "ticker" | "fx" | "folio" | "alarm" | "stickers") }
/// Opens the window where the list of this widget is changed.
pub fn edit(a: &mut crate::App, ty: &str) {
    match ty {
        "crypto" => a.ask(t("m.askCoins"), &cfg().crypto.join(", "), false, Box::new(|_, s| lookup("crypto", split(&s).into_iter().map(|x| (x, ())).collect(), coin, |v| cfg().crypto = uniq(v)))),
        "stocks" | "ticker" => a.ask(t("m.askShares"), &cfg().stocks.join(", "), false, Box::new(|_, s| lookup("stocks", split(&s).into_iter().map(|x| (x, ())).collect(), share, |v| cfg().stocks = uniq(v)))),
        "fx" => a.ask(t("m.askFx"), &cfg().currencies.join(", "), false, Box::new(|a, s| { let mut v: Vec<String> = vec![]; for x in split(&s) { let x = x.to_uppercase(); if x.len() == 3 && x.chars().all(|c| c.is_ascii_alphabetic()) && !v.contains(&x) { v.push(x); } } cfg().currencies = v; cfg().save(); a.apply(); })),
        "folio" => { let v = cfg().holdings.iter().map(|h| format!("{} {}{}", typed(&h.sym), plain(h.n), h.paid.map(|p| format!(" {}", plain(p))).unwrap_or_default())).collect::<Vec<_>>().join("\n"); a.ask(&t1("m.askFolio", base()), &v, true, Box::new(|_, s| { let r = s.lines().filter_map(line).map(|(w, n, _)| (w, (n[0], n.get(1).copied()))).collect(); lookup("folio", r, find, |v| cfg().holdings = v.into_iter().map(|(sym, (n, paid))| Hold { sym, n, paid }).collect()); })) }
        "alarm" => { let v = cfg().alarms.iter().map(|x| format!("{} {} {}", typed(&x.sym), if x.above { ">" } else { "<" }, plain(x.price))).collect::<Vec<_>>().join("\n"); a.ask(t("m.askAlarm"), &v, true, Box::new(|_, s| {
            let r = s.lines().filter_map(line).map(|(w, n, d)| (w, (n[0], d))).collect(); lookup("alarm", r, find, |v: Vec<(String, (f64, Option<bool>))>| {
                cfg().alarms = v.into_iter().map(|(sym, (price, d))| { let above = d.unwrap_or_else(|| quote(&sym).is_none_or(|q| price >= q.price)); Alarm { sym, above, price } }).collect(); });
        })) }
        "stickers" => crate::stick::menu(a), _ => {}
    }
}
pub fn menu(ty: &str) -> Vec<Mi> {
    let mut v = vec![]; if !editable(ty) { return v; } let k = winfo(ty).ty; if ty == "stickers" { v.push(mi(t("k.add"), "\u{E710}", |a| later_menu(a))); return v; }
    if ty == "ticker" { v.push(mi(t("w.crypto"), "\u{E70F}", |a| edit(a, "crypto"))); v.push(mi(t("w.stocks"), "\u{E70F}", |a| edit(a, "stocks"))); v.push(mi(t("w.fx"), "\u{E70F}", |a| edit(a, "fx"))); return v; }
    v.push(mi(t("m.edit"), "\u{E70F}", move |a| edit(a, k)));
    if matches!(ty, "fx" | "folio") { let mut l: Vec<&str> = vec!["PLN", "USD", "EUR", "GBP"]; if lang() == 5 { l.push("UAH"); } let b = base(); v.push(Mi::Sep); for m in l { v.push(mi_check(t1("m.in", m), b == m, move |a| { cfg().money = Some(m.into()); cfg().save(); a.apply(); })); } } v
}
fn later_menu(_: &mut crate::App) { later(|a| crate::stick::menu(a)); }

// ---------------------------------------------------------------- drawing
thread_local! { static AT: RefCell<HashMap<&'static str, (usize, Option<Instant>)>> = RefCell::new(HashMap::new()); static TAPE: RefCell<(u32, Vec<(String, String, f64, f32, f32)>, f32, Option<Instant>)> = const { RefCell::new((u32::MAX, vec![], 0.0, None)) }; }
fn badge(c: &Cv, s: &str, x: f32, y: f32, r: f32) {
    let (g, col) = match s { "BTC" => ("₿", rgba(247, 147, 26, 1.0)), "ETH" => ("Ξ", rgba(98, 126, 234, 1.0)), "SOL" => ("S", rgba(153, 69, 255, 1.0)), "DOGE" => ("Ð", rgba(194, 166, 51, 1.0)), "XRP" => ("X", rgba(60, 130, 190, 1.0)), "AAPL" => ("A", rgba(120, 124, 132, 1.0)), "TSLA" => ("T", rgba(204, 0, 0, 1.0)), "NVDA" => ("N", rgba(96, 150, 0, 1.0)), "RBLX" => ("R", rgba(226, 35, 26, 1.0)),
        _ => { let h = s.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)); (s.get(..1).unwrap_or("?"), [rgba(46, 134, 222, 1.0), rgba(192, 80, 140, 1.0), rgba(28, 140, 120, 1.0), rgba(190, 100, 40, 1.0), rgba(110, 90, 200, 1.0)][h as usize % 5]) } };
    c.circle(x, y, r, col); c.text(g, rc(x - r, y - r, 2.0 * r, 2.0 * r - 1.0), ts(r * 1.05).semi().c(), WHITE);
}
fn chart(c: &Cv, r: Rc4, p: &[f32], col: Col) {
    if p.len() < 2 { return; } let (a, b) = p.iter().fold((f32::MAX, f32::MIN), |m, v| (m.0.min(*v), m.1.max(*v))); let d = (b - a).max(b.abs() * 1e-5).max(1e-9); let v: Vec<(f32, f32)> = p.iter().enumerate().map(|(i, y)| (r.x + r.w * i as f32 / (p.len() - 1) as f32, r.b() - r.h * (y - a) / d)).collect();
    let mut f = v.clone(); f.push((r.r(), r.b() + 4.0)); f.push((r.x, r.b() + 4.0)); if let Some(g) = path(&f, true) { c.fill_path(&g, r.y, r.b() + 4.0, &[(0.0, col.a(0.30)), (1.0, col.a(0.0))]); }
    for w in v.windows(2) { c.line(w[0].0, w[0].1, w[1].0, w[1].1, col, 1.6); } let e = v[v.len() - 1]; c.circle(e.0, e.1, 2.3, col);
}
fn empty(c: &Cv, u: &mut Ui, r: Rc4, ty: &'static str, g: &str, s: &str) {
    let t = th(); let h = u.hit(id(ty, 900), r); c.rr(r, ri(10.0), t.ov(0.05 * h.hov)); c.glyph(g, r.x + 22.0, r.cy(), 17.0, t.accent); let w = r.w - 48.0; let hh = measure(s, ts(11.5).wrap(), w).1.min(32.0); c.text(s, rc(r.x + 42.0, r.cy() - hh / 2.0, w, 33.0), ts(11.5).wrap(), t.sub); if h.click { later(move |a| edit(a, ty)); }
}
pub fn draw(ty: &str, c: &Cv, u: &mut Ui, r: Rc4) {
    let t_ = th(); let cy = r.cy();
    match ty {
        "crypto" | "stocks" => {
            let ty = winfo(ty).ty; let l = if ty == "crypto" { coins() } else { cfg().stocks.clone() }; if l.is_empty() { empty(c, u, r, ty, winfo(ty).glyph, t("m.empty")); return; }
            let h = u.hit(id(ty, 0), r); c.rr(r, ri(10.0), t_.ov(0.05 * h.hov)); let n = l.len(); let mut mv = 0i32; if h.click { mv = 1; } if u.wheel != 0.0 && u.is_over(r) { mv = if u.wheel < 0.0 { 1 } else { -1 }; u.wheel = 0.0; }
            let i = AT.with(|a| { let mut a = a.borrow_mut(); let e = a.entry(ty).or_insert((0, None)); let now = Instant::now(); if mv != 0 { e.1 = Some(now); } if n > 1 && wopt(ty, "rotate") { let s = e.1.get_or_insert(now).elapsed().as_millis() as u64; if s >= 8000 { e.1 = Some(now); if !u.is_over(r) { mv = 1; } wake(8005); } else { wake(8005 - s); } } e.0 = ((e.0 % n) as i32 + mv).rem_euclid(n as i32) as usize; e.0 });
            if mv != 0 && n > 1 { u.start_anim(id(ty, 1), 13.0 * mv as f32, 0.0, 300.0, 22.0); } let s = u.anim(id(ty, 1), 0.0, 300.0, 22.0); let op = 1.0 - (s.abs() / 16.0).min(1.0); let sym = &l[i]; let nm = short(sym); let x = r.x + 44.0; let gw = if r.w > 150.0 { 58.0 } else { 0.0 };
            c.clip(r); c.push(mmove(0.0, s)); badge(c, &nm, r.x + 22.0, cy, 14.0);
            match quote(sym) {
                Some(q) => { let k = tone(q.pct); c.text(&cash(q.price, money_of(sym)), rc(x, cy - 18.0, r.r() - x - gw - 8.0, 19.0), ts(14.0).semi(), t_.text.a(op)); let w = text_w(&nm, ts(11.0)); c.text(&nm, rc(x, cy + 1.0, w + 4.0, 15.0), ts(11.0), t_.sub.a(t_.sub.a * op)); c.text(&pct(q.pct), rc(x + w + 6.0, cy + 1.0, 70.0, 15.0), ts(11.0).semi(), k.a(op)); chart(c, rc(r.r() - gw - 2.0, cy - 11.0, gw - 6.0, 20.0), &q.pts, k.a(op)); }
                None => { c.text(&nm, rc(x, cy - 18.0, r.r() - x, 19.0), ts(14.0).semi(), t_.text.a(op)); c.text(t(if st(|s| s.at.is_some()) { "m.none" } else { "m.wait" }), rc(x, cy + 1.0, r.r() - x, 15.0), ts(11.0), t_.sub); }
            }
            c.pop(); c.unclip(); if n > 1 { let w = n.min(12) as f32 * 5.0; for k in 0..n.min(12) { c.circle(r.cx() - w / 2.0 + 2.5 + k as f32 * 5.0, r.b() - 1.5, 1.3, t_.text.a(if k == i { 0.85 } else { 0.22 })); } }
        }
        "ticker" => TAPE.with(|tp| {
            let mut tp = tp.borrow_mut(); let l = { let b = base(); let mut v = coins(); v.extend(cfg().stocks.iter().cloned()); v.extend(fx_list().iter().map(|x| format!("{x}{b}=X"))); v.push("GC=F".into()); v.push("SI=F".into()); v }; let key = l.iter().fold(st(|s| s.ver), |a, s| s.bytes().fold(a.wrapping_mul(31), |a, b| a.wrapping_mul(33).wrapping_add(b as u32))).wrapping_add(lang() as u32) & 0x7fff_ffff;
            if tp.0 != key { tp.0 = key; tp.1 = l.iter().filter_map(|s| { let q = quote(s)?; let n = if s.ends_with("=X") { s[..3].to_string() } else { short(s) }; let p = cash(q.price, if s.ends_with("=X") { &s[3..6] } else { money_of(s) }); let a = text_w(&n, ts(12.5).semi()); let b = text_w(&p, ts(12.5)); Some((n, p, q.pct, a, b)) }).collect(); }
            let h = u.hit(id("tape", 0), r); if tp.1.is_empty() { c.text(t(if st(|s| s.at.is_some()) { "m.none" } else { "m.wait" }), r, ts(11.5).c(), t_.sub); return; } let gap = 74.0; let tot: f32 = tp.1.iter().map(|e| e.3 + e.4 + gap).sum();
            let n = Instant::now(); let dt = tp.3.map_or(0.0, |l| (n - l).as_secs_f32().min(0.1)); tp.3 = Some(n); tp.2 = (tp.2 + dt * 30.0 * (1.0 - h.hov.clamp(0.0, 1.0)) - if h.over { u.wheel * 40.0 } else { 0.0 }).rem_euclid(tot); if h.over { u.wheel = 0.0; }
            c.clip(rc(r.x + 6.0, r.y, r.w - 12.0, r.h)); let mut x = r.x + 10.0 - tp.2; while x < r.r() { for e in &tp.1 { let w = e.3 + e.4 + gap; if x + w > r.x && x < r.r() { c.text(&e.0, rc(x, cy - 10.0, e.3 + 4.0, 20.0), ts(12.5).semi(), t_.text); c.text(&e.1, rc(x + e.3 + 6.0, cy - 10.0, e.4 + 4.0, 20.0), ts(12.5), t_.sub); c.text(&pct(e.2), rc(x + e.3 + e.4 + 11.0, cy - 9.0, 58.0, 18.0), ts(11.0).semi(), tone(e.2)); } x += w; } } c.unclip();
            use std::sync::atomic::Ordering::Relaxed; wake(if FLYING.load(Relaxed) { 250 } else if LOAD.load(Relaxed) > 80 { 80 } else { 33 }); if h.click { later(|a| edit(a, "stocks")); }
        }),
        "fx" => {
            let l = fx_list(); let b = base(); if l.is_empty() { empty(c, u, r, "fx", "\u{E8AB}", t("m.empty")); return; } let h = u.hit(id("fx", 0), r); c.rr(r, ri(10.0), t_.ov(0.05 * h.hov)); let w = r.w / l.len() as f32;
            for (i, m) in l.iter().enumerate() { let x = r.x + w * i as f32; if i > 0 { c.rr(rc(x, r.y + 10.0, 1.0, r.h - 20.0), 0.0, t_.ov(0.10)); } let q = quote(&format!("{m}{b}=X")); let col = q.as_ref().map_or(t_.sub, |q| tone(q.pct)); c.text(&q.as_ref().map_or("—".into(), |q| num(q.price, if q.price < 0.1 { 4 } else { 2 })), rc(x, cy - 18.0, w, 19.0), ts(14.0).semi().c(), t_.text); let a = q.as_ref().map_or("", |q| if q.pct >= 0.0 { "▲" } else { "▼" }); let z = text_w(m, ts(10.5).semi()); c.text(m, rc(x + (w - z) / 2.0 - 6.0, cy + 1.0, z + 4.0, 14.0), ts(10.5).semi(), t_.sub); c.text(a, rc(x + (w + z) / 2.0 - 3.0, cy + 1.0, 16.0, 14.0), ts(9.0), col); }
            if h.click { later(|a| edit(a, "fx")); }
        }
        "folio" => {
            if cfg().holdings.is_empty() { empty(c, u, r, "folio", "\u{E8C7}", t("m.folioEmpty")); return; } let h = u.hit(id("folio", 0), r); c.rr(r, ri(10.0), t_.ov(0.05 * h.hov)); let hide = wopt("folio", "hide"); let b = base();
            c.circle(r.x + 22.0, cy, 14.0, t_.accent); c.glyph(if hide { "\u{ED1A}" } else { "\u{E8C7}" }, r.x + 22.0, cy, 13.0, t_.on_accent); let x = r.x + 44.0; let w = r.r() - x - 4.0;
            match worth() { Some((v, d, all)) => { let p = if v - d > 0.0 { d / (v - d) * 100.0 } else { 0.0 }; c.text(&if hide { "••••••".into() } else { cash_d(v, &b, if v.abs() >= 100_000.0 { 0 } else { 2 }) }, rc(x, cy - 18.0, w, 19.0), ts(14.5).semi(), t_.text); let s = format!("{}  {}", if hide { pct(p) } else { format!("{} ({})", pct(p), cash_d(d, &b, if d.abs() >= 1000.0 { 0 } else { 2 })) }, if all { "" } else { t("m.today") }); c.text(&s, rc(x, cy + 1.0, w, 15.0), ts(11.0).semi(), tone(d)); }, None => { c.text("—", rc(x, cy - 18.0, w, 19.0), ts(14.5).semi(), t_.text); c.text(t(if st(|s| s.at.is_some()) { "m.none" } else { "m.wait" }), rc(x, cy + 1.0, w, 15.0), ts(11.0), t_.sub); } }
            if h.click { if let Some(w) = wcfg("folio") { w.opts.insert("hide".into(), (!hide).into()); } cfg().save(); }
        }
        "alarm" => {
            let far = |a: &Alarm| quote(&a.sym).map(|q| ((a.price / q.price - 1.0) * 100.0, q)); let mut l: Vec<_> = cfg().alarms.iter().map(|a| (a, far(a))).collect(); l.sort_by(|a, b| { let k = |x: &Option<(f64, Quote)>| x.as_ref().map_or(1e9, |v| v.0.abs()); k(&a.1).total_cmp(&k(&b.1)) });
            let Some((a, f)) = l.first() else { empty(c, u, r, "alarm", "\u{EA8F}", t("m.alarmEmpty")); return }; let h = u.hit(id("alarm", 0), r); c.rr(r, ri(10.0), t_.ov(0.05 * h.hov)); let (cx, near) = (r.x + 22.0, f.as_ref().map_or(0.0, |f| (1.0 - f.0.abs() as f32 / 20.0).clamp(0.03, 1.0))); let k = u.anim(id("alk", 0), near, 200.0, 26.0);
            c.ring(cx, cy, 14.0, t_.ov(0.11), 3.0); c.arc(cx, cy, 14.0, k, if near > 0.9 { AMBER } else { t_.accent }, 3.0); c.glyph("\u{EA8F}", cx, cy, 12.0, t_.text); let x = r.x + 44.0; let w = r.r() - x - 4.0;
            c.text(&format!("{} {} {}", short(&a.sym), if a.above { "▲" } else { "▼" }, cash(a.price, money_of(&a.sym))), rc(x, cy - 18.0, w, 19.0), ts(13.0).semi(), t_.text); let more = if l.len() > 1 { format!("  ·  +{}", l.len() - 1) } else { String::new() }; c.text(&(f.as_ref().map_or(t("m.wait").to_string(), |f| t1("m.away", num(f.0.abs(), 1))) + &more), rc(x, cy + 1.0, w, 15.0), ts(11.0), t_.sub); if h.click { later(|a| edit(a, "alarm")); }
        }
        "fear" => {
            let v = st(|s| s.fear); let cx = r.x + 25.0; let n = v.map_or(0, |v| v.0); let k = u.anim(id("fear", 0), n as f32 / 100.0, 90.0, 18.0).clamp(0.0, 1.0); let col = if k < 0.5 { RED.mix(AMBER, k * 2.0) } else { AMBER.mix(UP, k * 2.0 - 1.0) }; c.ring(cx, cy, 16.0, t_.ov(0.11), 3.6); c.arc(cx, cy, 16.0, k, col, 3.6);
            c.text(&v.map_or("—".into(), |v| v.0.to_string()), rc(cx - 16.0, cy - 10.0, 32.0, 19.0), ts(13.0).semi().c(), t_.text); let x = r.x + 50.0; let w = r.r() - x - 2.0; c.text(v.map_or(t("m.wait"), |v| t(FEAR[mood(v.0)])), rc(x, cy - 17.0, w, 18.0), ts(12.5).semi(), t_.text);
            c.text(&v.and_then(|v| v.1.map(|y| t1("m.yesterday", y))).unwrap_or_else(|| t("m.mood").into()), rc(x, cy + 1.0, w, 15.0), ts(11.0), t_.sub);
        }
        "metals" => for (i, (s, col)) in [("GC=F", rgba(255, 200, 60, 1.0)), ("SI=F", rgba(190, 200, 214, 1.0))].into_iter().enumerate() {
            let w = r.w / 2.0; let x = r.x + w * i as f32; if i > 0 { c.rr(rc(x, r.y + 10.0, 1.0, r.h - 20.0), 0.0, t_.ov(0.10)); } c.rr_diag(rc(x + 9.0, cy - 7.0, 17.0, 14.0), 3.5, col.mix(WHITE, 0.45), col.mix(rgba(60, 40, 0, 1.0), 0.18)); let z = x + 33.0;
            match quote(s) { Some(q) => { c.text(&cash_d(q.price, "USD", if q.price >= 1000.0 { 0 } else { 2 }), rc(z, cy - 18.0, w - 33.0, 19.0), ts(13.0).semi(), t_.text); c.text(&pct(q.pct), rc(z, cy + 1.0, w - 33.0, 15.0), ts(11.0).semi(), tone(q.pct)); } None => { c.text(&short(s), rc(z, cy - 18.0, w - 34.0, 19.0), ts(12.5).semi(), t_.text); c.text("—", rc(z, cy + 1.0, 40.0, 15.0), ts(11.0), t_.sub); } }
        },
        _ => {}
    }
}
const FEAR: [&str; 5] = ["m.fear0", "m.fear1", "m.fear2", "m.fear3", "m.fear4"];
fn mood(v: u32) -> usize { match v { 0..=24 => 0, 25..=44 => 1, 45..=55 => 2, 56..=75 => 3, _ => 4 } }
/// Worth of everything at home, the change, and whether the change is against what was paid (otherwise: today).
fn worth() -> Option<(f64, f64, bool)> { sum(&cfg().holdings, quote, rate) }
fn sum(l: &[Hold], q: impl Fn(&str) -> Option<Quote>, r: impl Fn(&str) -> Option<f64>) -> Option<(f64, f64, bool)> {
    let all = l.iter().all(|h| h.paid.is_some()); let (mut v, mut d) = (0.0, 0.0);
    for h in l { let x = q(&h.sym)?; let w = h.n * x.price * r(money_of(&h.sym))?; v += w; d += match h.paid { Some(p) if all => w - p, _ => w - w / (1.0 + x.pct.max(-99.0) / 100.0) }; } Some((v, d, all))
}
pub fn label(ty: &str) -> Option<String> {
    let one = |s: &String| quote(s).map(|q| format!("{} {} {}", short(s), cash(q.price, money_of(s)), pct(q.pct))); let j = |v: Vec<String>| (!v.is_empty()).then(|| v.into_iter().take(5).collect::<Vec<_>>().join("   ·   "));
    match ty { "crypto" => j(coins().iter().filter_map(one).collect()), "stocks" => j(cfg().stocks.iter().filter_map(one).collect()), "alarm" => j(cfg().alarms.iter().map(|a| format!("{} {} {}", short(&a.sym), if a.above { "▲" } else { "▼" }, cash(a.price, money_of(&a.sym)))).collect()), "metals" => Some(t("m.ounce").into()), "fx" => Some(t1("m.in", base())), "folio" => Some(t("m.folioTip").into()), _ => None }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn typing() {
        assert_eq!(split("apple, cd projekt;TSLA"), ["apple", "cd projekt", "TSLA"]); assert_eq!(split("BTC eth"), ["BTC", "eth"]);
        assert_eq!(line("Bitcoin 0,01 500"), Some(("Bitcoin".into(), vec![0.01, 500.0], None))); assert_eq!(line("cd projekt<250zł"), Some(("cd projekt".into(), vec![250.0], Some(false)))); assert_eq!(line("BTC > 60k"), Some(("BTC".into(), vec![60000.0], Some(true)))); assert_eq!(line("BTC"), None); assert_eq!(line(""), None); assert_eq!(value("inf"), None);
        assert_eq!(alias(&COINS, " Bitcoin "), Some("BTC".into())); assert_eq!(alias(&COINS, "eth"), Some("ETH".into())); assert_eq!(alias(&SHARES, "CD Projekt"), Some("CDR.WA".into()));
    }
    #[test] fn money() { assert_eq!(money_of("AAPL"), "USD"); assert_eq!(money_of("CDR.WA"), "PLN"); assert_eq!(money_of("BTC-USD"), "USD"); assert_eq!(money_of("X.QQ"), ""); assert_eq!(dec(49960.0), 0); assert_eq!(dec(0.5), 4); }
    #[test] fn portfolio() {
        let q = |s: &str| Some(Quote { price: if s == "AAPL" { 100.0 } else { 50.0 }, pct: 25.0, pts: vec![] }); let r = |m: &str| match m { "USD" => Some(4.0), "PLN" => Some(1.0), _ => None }; let h = |s: &str, n, p| Hold { sym: s.into(), n, paid: p };
        assert_eq!(sum(&[h("AAPL", 2.0, Some(500.0)), h("CDR.WA", 1.0, Some(100.0))], q, r), Some((850.0, 250.0, true))); assert_eq!(sum(&[h("AAPL", 2.0, None)], q, r), Some((800.0, 160.0, false))); assert_eq!(sum(&[h("X.QQ", 1.0, None)], q, r), None);
    }
    #[test] fn alarms() { let a = |above| Alarm { sym: "BTC-USD".into(), above, price: 100.0 }; assert!(reached(&a(true), 100.0) && !reached(&a(true), 99.0) && reached(&a(false), 99.0) && !reached(&a(false), 101.0)); }
    #[test] fn answers() {
        let j = serde_json::json!({"close": [1.0, null, 3.0], "fulldayPrice": 3.5, "fulldayChangePercent": -2.0}); assert_eq!(spark(&j), Some(Quote { price: 3.5, pct: -2.0, pts: vec![1.0, 3.0] })); assert_eq!(spark(&serde_json::Value::Null), None);
        let k = serde_json::json!([[0, "10", "0", "0", "11"], [0, "11", "0", "0", "15"]]); assert_eq!(candles(&k).map(|q| (q.price, q.pct.round())), Some((15.0, 50.0))); assert_eq!(candles(&serde_json::json!({"code": -1121})), None);
    }
}
