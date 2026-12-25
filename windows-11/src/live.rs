//! Live data: music (media sessions + loopback capture), CPU/RAM, network speed, weather, radios, brightness, app notifications.
use crate::base::*;
use crate::gfx::*;
use crate::sys::*;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::*;
use windows::Storage::Streams::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::GetSystemTimes;

// ================================================================ music
#[derive(Clone, Default)]
pub struct Media { pub on: bool, pub title: String, pub artist: String, pub app: String, pub playing: bool, pub art: Option<Pic>, pub ver: u32, pub pos: f64, pub len: f64, pub at: Option<Instant>, pub apps: Vec<(String, bool)>, pub pal: Option<[Col; 3]> }
impl Media {
    pub fn now_pos(&self) -> f64 { self.pos + if self.playing { self.at.map_or(0.0, |a| a.elapsed().as_secs_f64()) } else { 0.0 } }
    pub fn frac(&self) -> f32 { if self.len < 1.0 { return 0.0; } (self.now_pos() / self.len).clamp(0.0, 1.0) as f32 }
}
pub enum Mc { Next, Prev, Play, Refresh, Props, App(String, i8) }
static MTX: OnceLock<Sender<Mc>> = OnceLock::new();
pub fn media(c: Mc) { if let Some(t) = MTX.get() { let _ = t.send(c); } }
const SPOTIFY: &str = "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify";
pub fn open_player(id: &str) { let id = if id.is_empty() { SPOTIFY } else { id }; if id.to_lowercase().ends_with(".exe") { open(id, None) } else { open("explorer.exe", Some(&apps_path(id))) } }
fn stream_bytes(r: &IRandomAccessStreamReference) -> Result<Vec<u8>> {
    let s = r.OpenReadAsync()?.join()?; let n = s.Size()?.min(20_000_000) as u32; let d = DataReader::CreateDataReader(&s.GetInputStreamAt(0)?)?;
    let got = d.LoadAsync(n)?.join()?; let mut b = vec![0u8; got as usize]; d.ReadBytes(&mut b)?; Ok(b)
}
pub fn start_media() {
    let (tx, rx) = channel(); let _ = MTX.set(tx);
    std::thread::spawn(move || {
        com_mta();
        let Ok(mgr) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().and_then(|o| o.join()) else { return };
        let _ = mgr.SessionsChanged(&TypedEventHandler::new(|_, _| { media(Mc::Refresh); Ok(()) }));
        let _ = mgr.CurrentSessionChanged(&TypedEventHandler::new(|_, _| { media(Mc::Refresh); Ok(()) }));
        let mut cur: Option<GlobalSystemMediaTransportControlsSession> = None; let mut tok = (0i64, 0i64, 0i64); let mut key = String::new(); let mut had_art = false; let mut pal = None;
        let mut c = Mc::Refresh;
        loop {
            match c {
                Mc::Next => { if let Some(s) = &cur { let _ = s.TrySkipNextAsync().and_then(|o| o.join()); } }
                Mc::Prev => { if let Some(s) = &cur { let _ = s.TrySkipPreviousAsync().and_then(|o| o.join()); } }
                Mc::Play => { if let Some(s) = &cur { let _ = s.TryTogglePlayPauseAsync().and_then(|o| o.join()); } else { open_player(""); } }
                Mc::Refresh => {
                    let all: Vec<_> = mgr.GetSessions().map(|v| v.into_iter().collect()).unwrap_or_default();
                    let id = |s: &GlobalSystemMediaTransportControlsSession| s.SourceAppUserModelId().map(|h| h.to_string_lossy()).unwrap_or_default();
                    let new = all.iter().find(|s| id(s).to_lowercase().contains("spotify")).cloned().or_else(|| mgr.GetCurrentSession().ok()).or_else(|| all.first().cloned());
                    if new != cur {
                        if let Some(o) = &cur { let _ = o.RemoveMediaPropertiesChanged(tok.0); let _ = o.RemovePlaybackInfoChanged(tok.1); let _ = o.RemoveTimelinePropertiesChanged(tok.2); }
                        if let Some(n) = &new {
                            tok.0 = n.MediaPropertiesChanged(&TypedEventHandler::new(|_, _| { media(Mc::Props); Ok(()) })).unwrap_or(0);
                            tok.1 = n.PlaybackInfoChanged(&TypedEventHandler::new(|_, _| { media(Mc::Props); Ok(()) })).unwrap_or(0);
                            tok.2 = n.TimelinePropertiesChanged(&TypedEventHandler::new(|_, _| { media(Mc::Props); Ok(()) })).unwrap_or(0);
                        }
                        cur = new; key.clear(); had_art = false;
                    }
                }
                Mc::Props => {}
                // buttons in a window preview: that player, whichever one the widget shows
                Mc::App(k, d) => { if let Some(s) = mgr.GetSessions().ok().and_then(|v| v.into_iter().find(|s| s.SourceAppUserModelId().is_ok_and(|h| h.to_string_lossy() == k))) { let r = match d { 1 => s.TrySkipNextAsync(), -1 => s.TrySkipPreviousAsync(), _ => s.TryTogglePlayPauseAsync() }; let _ = r.and_then(|o| o.join()); std::thread::sleep(Duration::from_millis(250)); } }
            }
            let mut m = Media::default(); let mut art: Option<Option<Raw>> = None;
            let on = |s: &GlobalSystemMediaTransportControlsSession| s.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).is_ok_and(|p| p == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
            m.apps = mgr.GetSessions().map(|v| v.into_iter().map(|s| (s.SourceAppUserModelId().map(|h| h.to_string_lossy()).unwrap_or_default(), on(&s))).collect()).unwrap_or_default();
            if let Some(s) = &cur {
                m.on = true; m.app = s.SourceAppUserModelId().map(|h| h.to_string_lossy()).unwrap_or_default();
                m.playing = s.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).is_ok_and(|p| p == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
                if let Ok(t) = s.GetTimelineProperties() {
                    let sec = |r: Result<windows::Foundation::TimeSpan>| r.map(|t| t.duration as f64 / 1e7).unwrap_or(0.0);
                    m.len = sec(t.EndTime()) - sec(t.StartTime()); m.pos = sec(t.Position()) - sec(t.StartTime());
                    // the player reports a position now and then; add the time that passed since
                    if let (Ok(u), true) = (t.LastUpdatedTime(), m.playing) { let ft = unsafe { GetSystemTimeAsFileTime() }; let n = ((ft.dwHighDateTime as i64) << 32) | ft.dwLowDateTime as i64; let d = (n - u.universal_time) as f64 / 1e7; if (0.0..36000.0).contains(&d) { m.pos += d; } }
                }
                if let Ok(p) = s.TryGetMediaPropertiesAsync().and_then(|o| o.join()) {
                    m.title = p.Title().unwrap_or_default().to_string_lossy(); m.artist = p.Artist().unwrap_or_default().to_string_lossy();
                    let k = format!("{}|{}", m.title, m.artist);
                    if k != key || !had_art { if k != key { art = Some(None); } key = k; if let Some(r) = p.Thumbnail().ok().and_then(|t| stream_bytes(&t).ok()).and_then(|b| decode(&b, 160)) { had_art = true; pal = Some(r.palette()); art = Some(Some(r)); } else { had_art = false; } }
                }
            } else { art = Some(None); }
            m.pal = pal; let m = Sent(m); on_ui(move |a| a.on_media(m.get(), art));
            c = match rx.recv() { Ok(c) => c, Err(_) => break };
            // a burst of "something changed" costs one refresh
            if matches!(c, Mc::Props) { std::thread::sleep(Duration::from_millis(60)); while let Ok(n) = rx.try_recv() { if !matches!(n, Mc::Props) { c = n; break; } } }
        }
    });
}

// ================================================================ bass & spectrum (WASAPI loopback, own thread; no packets during silence)
#[derive(Default)]
struct Pulse { kick: f64, bands: [f32; 8], last: Option<Instant> }
static PULSE: Mutex<Pulse> = Mutex::new(Pulse { kick: 0.0, bands: [0.0; 8], last: None });
static PULSE_USERS: AtomicI32 = AtomicI32::new(0); static PULSE_RUN: AtomicBool = AtomicBool::new(false);
pub fn pulse_users(n: i32) { PULSE_USERS.store(n, Ordering::SeqCst); if n > 0 && !PULSE_RUN.swap(true, Ordering::SeqCst) { std::thread::spawn(|| { com_mta(); while PULSE_USERS.load(Ordering::SeqCst) > 0 { if capture().is_err() { std::thread::sleep(Duration::from_secs(3)); } } PULSE_RUN.store(false, Ordering::SeqCst); }); } }
pub fn pulse_active() -> bool { PULSE.lock().unwrap().last.is_some_and(|l| l.elapsed().as_millis() < 300) }
pub fn take_kick() -> f64 { std::mem::take(&mut PULSE.lock().unwrap().kick) }
pub fn bands() -> [f32; 8] { PULSE.lock().unwrap().bands }
fn capture() -> Result<()> {
    unsafe {
        let (d, id) = default_dev()?; let c: IAudioClient = d.Activate(CLSCTX_ALL, None)?; let f = c.GetMixFormat()?; let wf = *f;
        let (ch, rate, bits) = (wf.nChannels as usize, wf.nSamplesPerSec as f64, wf.wBitsPerSample);
        let r = c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 2_000_000, 0, f, None); CoTaskMemFree(Some(f as _)); r?;
        if bits != 32 || ch == 0 { std::thread::sleep(Duration::from_secs(30)); return Ok(()); }
        let cap: IAudioCaptureClient = c.GetService()?; c.Start()?;
        let a = 1.0 - (-std::f64::consts::TAU * 140.0 / rate).exp(); const HZ: [f64; 8] = [55.0, 110.0, 220.0, 440.0, 900.0, 1800.0, 3600.0, 7200.0];
        let bf = HZ.map(|h| 2.0 * (std::f64::consts::PI * h.min(rate / 6.0) / rate).sin()); let (mut bl, mut bb, mut env) = ([0f64; 8], [0f64; 8], [0f64; 8]);
        let (mut l1, mut l2, mut fast, mut slow, mut all, mut clock, mut beat) = (0f64, 0f64, 0f64, 0f64, 0f64, 0f64, 0f64); let mut check = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(16));
            if PULSE_USERS.load(Ordering::Relaxed) <= 0 { break; }
            if check.elapsed().as_secs() >= 4 { check = Instant::now(); if default_dev().map(|x| x.1).unwrap_or_default() != id { break; } }
            while cap.GetNextPacketSize()? > 0 {
                let (mut p, mut n, mut fl) = (std::ptr::null_mut(), 0u32, 0u32); cap.GetBuffer(&mut p, &mut n, &mut fl, None, None)?;
                let silent = fl & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0; let s = std::slice::from_raw_parts(p as *const f32, if silent { 0 } else { n as usize * ch });
                let (mut sum, mut sa, mut peak, mut en) = (0f64, 0f64, 0f64, [0f64; 8]);
                for fr in s.chunks_exact(ch) {
                    let m = fr.iter().sum::<f32>() as f64 / ch as f64; l1 += a * (m - l1); l2 += a * (l1 - l2); sum += l2 * l2; sa += m * m; peak = peak.max(m.abs());
                    for b in 0..8 { let hp = m - bl[b] - 0.7 * bb[b]; bb[b] += bf[b] * hp; bl[b] += bf[b] * bb[b]; en[b] += bb[b] * bb[b]; }
                }
                cap.ReleaseBuffer(n)?; if silent || n == 0 { continue; }
                let nf = n as f64; let (rms, ra, dt) = ((sum / nf).sqrt(), (sa / nf).sqrt(), nf / rate); clock += dt;
                fast += (rms - fast) * (1.0 - (-dt / if rms > fast { 0.010 } else { 0.120 }).exp()); slow += (rms - slow) * (1.0 - (-dt / 1.2).exp()); all += (ra - all) * (1.0 - (-dt / 2.5).exp());
                let share = if all > 0.0002 { fast / all } else { 0.0 }; let mut kick = 0.0;
                if all > 0.0002 && fast > slow * 1.28 && share > 0.12 && clock - beat > 0.16 { beat = clock; let punch = ((fast / slow.max(1e-6) - 1.0) * 1.1).clamp(0.15, 1.0); kick = (punch * (share * 1.7).clamp(0.2, 1.5)).clamp(0.1, 1.5); }
                let mut o = PULSE.lock().unwrap();
                for b in 0..8 { let e = (en[b] / nf).sqrt(); env[b] += (e - env[b]) * (1.0 - (-dt / if e > env[b] { 0.02 } else { 0.18 }).exp()); let q = if ra > 1e-5 { env[b] / (ra + 1e-6) } else { 0.0 }; o.bands[b] = (q * (0.42 + b as f64 * 0.14)).powf(1.6).clamp(0.0, 1.0) as f32; }
                let was = o.last.is_some_and(|l| l.elapsed().as_millis() < 300);
                if peak > 0.0005 { o.last = Some(Instant::now()); }
                if kick > o.kick { o.kick = kick; }
                drop(o);
                if kick > 0.0 || (!was && peak > 0.0005) { post(Ev::Again); }
            }
        }
        let _ = c.Stop(); Ok(())
    }
}

// ================================================================ CPU / RAM / network speed
#[derive(Default)]
pub struct Meter { pub cpu: f32, pub ram: f32, pub used: f32, pub total: f32, pub down: f64, pub up: f64, last: (u64, u64, u64), net: Option<(u64, u64, Instant)>, next: Option<Instant> }
impl Meter {
    /// Samples about once a second while a widget needs it.
    pub fn tick(&mut self, sys: bool, net: bool) -> bool {
        if !sys && !net { self.net = None; return false; }
        let n = Instant::now(); if let Some(x) = self.next { if n < x { wake((x - n).as_millis() as u64 + 1); return false; } }
        self.next = Some(n + Duration::from_millis(1200)); wake(1200);
        unsafe {
            if sys {
                let (mut i, mut k, mut u) = Default::default(); let _ = GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)); let q = |f: windows::Win32::Foundation::FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
                let c = (q(i), q(k), q(u)); let tot = (c.1 - self.last.1.min(c.1)) + (c.2 - self.last.2.min(c.2)); if self.last.1 != 0 && tot > 0 { self.cpu = ((tot.saturating_sub(c.0 - self.last.0)) as f32 / tot as f32 * 100.0).clamp(0.0, 100.0); LOAD.store(self.cpu as u32, Ordering::Relaxed); } self.last = c;
                let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() }; let _ = GlobalMemoryStatusEx(&mut m); self.ram = m.dwMemoryLoad as f32; self.total = m.ullTotalPhys as f32 / 1073741824.0; self.used = (m.ullTotalPhys - m.ullAvailPhys) as f32 / 1073741824.0;
            }
            if net {
                let mut t = std::ptr::null_mut(); if GetIfTable2(&mut t).is_ok() {
                    let (mut rx, mut tx) = (0u64, 0u64); let s = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize);
                    // hardware adapters only, otherwise filter layers count the same bytes several times
                    for r in s { if r.OperStatus.0 == 1 && matches!(r.Type, 6 | 71) && r.InterfaceAndOperStatusFlags._bitfield & 1 != 0 { rx += r.InOctets; tx += r.OutOctets; } }
                    FreeMibTable(t as _);
                    if let Some(p) = self.net { let s = p.2.elapsed().as_secs_f64().max(0.2); self.down = rx.saturating_sub(p.0) as f64 / s; self.up = tx.saturating_sub(p.1) as f64 / s; } self.net = Some((rx, tx, n));
                }
            }
        }
        true
    }
}
pub fn fmt_speed(b: f64) -> String { if b >= 1048576.0 { format!("{:.1} MB/s", b / 1048576.0) } else if b >= 1024.0 { format!("{:.0} KB/s", b / 1024.0) } else { format!("{b:.0} B/s") } }

// ================================================================ weather (Open-Meteo, no account)
#[derive(Clone, Debug)]
pub struct Wx { pub temp: f64, pub code: i64, pub day: bool, pub place: String }
pub fn load_weather() {
    let (city, code) = (cfg().weather_city.clone().unwrap_or_default().trim().to_string(), CODES[lang()]);
    std::thread::spawn(move || {
        com_mta();
        let get = |host: &str, path: String| -> Option<serde_json::Value> { match crate::http::get(host, &path) { Ok(s) => serde_json::from_str(&s).ok(), Err(e) => { log(&format!("weather: {e}")); None } } };
        let load = || -> Option<Wx> {
            let (lat, lon, place);
            if !city.is_empty() {
                let e: String = city.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
                let j = get("geocoding-api.open-meteo.com", format!("/v1/search?count=1&language={code}&name={e}"))?; let r = &j["results"][0];
                (lat, lon, place) = (r["latitude"].as_f64()?, r["longitude"].as_f64()?, r["name"].as_str().unwrap_or("").to_string());
            } else {
                use windows::Devices::Geolocation::*;
                if Geolocator::RequestAccessAsync().ok()?.join().ok()? != GeolocationAccessStatus::Allowed { return None; }
                let p = Geolocator::new().ok()?.GetGeopositionAsync().ok()?.join().ok()?.Coordinate().ok()?.Point().ok()?.Position().ok()?; (lat, lon, place) = (p.Latitude, p.Longitude, String::new());
            }
            let j = get("api.open-meteo.com", format!("/v1/forecast?latitude={lat:.2}&longitude={lon:.2}&current=temperature_2m,weather_code,is_day&timezone=auto"))?; let c = &j["current"];
            Some(Wx { temp: c["temperature_2m"].as_f64()?, code: c["weather_code"].as_i64()?, day: c["is_day"].as_i64() == Some(1), place })
        };
        let w = load(); on_ui(move |a| { a.dock.live.wx = w; a.repaint(); });
    });
}
pub fn wx_text(c: i64, day: bool) -> (&'static str, &'static str) {
    match c { 0 => (if day { "☀️" } else { "🌙" }, "wx.clear"), 1 | 2 => ("⛅", "wx.partly"), 45 | 48 => ("🌫️", "wx.fog"), 51..=57 => ("🌦️", "wx.drizzle"), 61..=67 | 80..=82 => ("🌧️", "wx.rain"), 71..=77 | 85 | 86 => ("❄️", "wx.snow"), 95.. => ("⛈️", "wx.storm"), _ => ("☁️", "wx.cloudy") }
}

// ================================================================ Wi-Fi / Bluetooth switches and screen brightness (quick panel)
pub fn load_quick() {
    std::thread::spawn(|| {
        com_mta(); let b = brightness(); on_ui(move |a| { if let Some(q) = &mut a.quick { q.bright = b; q.pop.dirty = true; } });
        let r = radios(); on_ui(move |a| { if let Some(q) = &mut a.quick { q.radio = r; q.pop.dirty = true; } });
    });
}
fn radios() -> [Option<bool>; 2] {
    use windows::Devices::Radios::*; let mut o = [None, None];
    let _ = Radio::RequestAccessAsync().and_then(|x| x.join());
    if let Ok(v) = Radio::GetRadiosAsync().and_then(|x| x.join()) { for r in v { let on = r.State().is_ok_and(|s| s == RadioState::On); match r.Kind() { Ok(RadioKind::WiFi) => o[0] = Some(on), Ok(RadioKind::Bluetooth) => o[1] = Some(on), _ => {} } } }
    o
}
pub fn set_radio(which: usize, on: bool) {
    std::thread::spawn(move || {
        use windows::Devices::Radios::*; com_mta(); let k = if which == 0 { RadioKind::WiFi } else { RadioKind::Bluetooth };
        let go = || -> Result<bool> { Radio::RequestAccessAsync()?.join()?; for r in Radio::GetRadiosAsync()?.join()? { if r.Kind()? == k { return Ok(r.SetStateAsync(if on { RadioState::On } else { RadioState::Off })?.join()? == RadioAccessStatus::Allowed); } } Ok(false) };
        if !go().unwrap_or(false) { open(if which == 0 { "ms-settings:network-wifi" } else { "ms-settings:bluetooth" }, None); }
        let r = radios(); on_ui(move |a| { if let Some(q) = &mut a.quick { q.radio = r; q.pop.dirty = true; } }); cmd(Cmd::Refresh);
    });
}
fn wmi() -> Result<windows::Win32::System::Wmi::IWbemServices> {
    use windows::Win32::System::{Rpc::*, Wmi::*};
    unsafe {
        let l: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?; let e = BSTR::new();
        let s = l.ConnectServer(&BSTR::from("root\\WMI"), &e, &e, &e, 0, &e, None::<&IWbemContext>)?;
        CoSetProxyBlanket(&s, RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE, None, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE)?; Ok(s)
    }
}
fn wmi_first(s: &windows::Win32::System::Wmi::IWbemServices, q: &str) -> Option<windows::Win32::System::Wmi::IWbemClassObject> {
    use windows::Win32::System::Wmi::*;
    unsafe { let e = s.ExecQuery(&BSTR::from("WQL"), &BSTR::from(q), WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY, None::<&IWbemContext>).ok()?; let mut o = [None]; let mut n = 0; let _ = e.Next(3000, &mut o, &mut n); o[0].take() }
}
fn brightness() -> Option<u8> { unsafe { let s = wmi().ok()?; let o = wmi_first(&s, "SELECT CurrentBrightness FROM WmiMonitorBrightness")?; let mut v = Default::default(); o.Get(w!("CurrentBrightness"), 0, &mut v, None, None).ok()?; i32::try_from(&v).ok().or_else(|| v.to_string().parse().ok()).map(|x| x as u8) } }
pub fn set_brightness(v: u8) {
    use windows::Win32::System::Wmi::*;
    let go = || -> Option<()> { unsafe {
        let s = wmi().ok()?; let o = wmi_first(&s, "SELECT * FROM WmiMonitorBrightnessMethods")?; let mut p = Default::default(); o.Get(w!("__PATH"), 0, &mut p, None, None).ok()?;
        let cn = BSTR::from("WmiMonitorBrightnessMethods"); let mut cls = None; s.GetObject(&cn, WBEM_GENERIC_FLAG_TYPE(0), None::<&IWbemContext>, Some(&mut cls), None).ok()?;
        let (mut i, mut out) = (None, None); cls?.GetMethod(w!("WmiSetBrightness"), 0, &mut i, &mut out).ok()?; let i = i?.SpawnInstance(0).ok()?;
        i.Put(w!("Timeout"), 0, &1i32.into(), 0).ok()?; i.Put(w!("Brightness"), 0, &v.min(100).into(), 0).ok()?;
        s.ExecMethod(&BSTR::from(p.to_string()), &BSTR::from("WmiSetBrightness"), WBEM_GENERIC_FLAG_TYPE(0), None::<&IWbemContext>, &i, None, None).ok()
    } };
    if go().is_none() { log("brightness: could not set"); }
}

// ================================================================ other apps' notifications
pub static NOTIF_DENIED: AtomicBool = AtomicBool::new(false);
pub static NOTIF_ON: AtomicBool = AtomicBool::new(false);
pub static NOTIF_LIVE: AtomicBool = AtomicBool::new(false);
pub fn start_notifs() {
    std::thread::spawn(|| {
        use windows::UI::Notifications::{Management::*, *}; com_mta();
        let go = || -> Result<()> {
            let l = UserNotificationListener::Current()?;
            if l.RequestAccessAsync()?.join()? != UserNotificationListenerAccessStatus::Allowed { NOTIF_DENIED.store(true, Ordering::Relaxed); return Ok(()); }
            let list = || l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|o| o.join()); let mut seen: Vec<u32> = list()?.into_iter().filter_map(|n| n.Id().ok()).collect(); NOTIF_LIVE.store(true, Ordering::Relaxed); on_ui(|_| quiet_sync());
            loop {
                std::thread::sleep(Duration::from_millis(1500)); if !NOTIF_ON.load(Ordering::Relaxed) { continue; }
                let Ok(v) = list() else { continue }; let mut ids = vec![];
                for n in v {
                    let i = n.Id()?; ids.push(i); if seen.contains(&i) { continue; }
                    let info = n.AppInfo().and_then(|a| a.DisplayInfo()); let app = info.as_ref().ok().and_then(|d| d.DisplayName().ok()).unwrap_or_default().to_string_lossy();
                    let texts: Vec<String> = n.Notification().and_then(|x| x.Visual()).and_then(|v| v.GetBinding(&KnownNotificationBindings::ToastGeneric()?)).and_then(|b| b.GetTextElements()).map(|t| t.into_iter().filter_map(|x| x.Text().ok()).map(|h| h.to_string_lossy()).collect()).unwrap_or_default();
                    let title = texts.first().cloned().unwrap_or_default(); let body = texts.get(1..).unwrap_or(&[]).join("\n"); if title.trim().is_empty() && body.trim().is_empty() { continue; }
                    let id = n.AppInfo().and_then(|a| a.AppUserModelId()).unwrap_or_default().to_string_lossy();
                    let logo = info.ok().and_then(|d| d.GetLogo(windows::Foundation::Size { Width: 64.0, Height: 64.0 }).ok()).and_then(|r| stream_bytes(&r.cast().ok()?).ok()).and_then(|b| decode(&b, 96));
                    on_ui(move |a| a.toast(logo.map(Img::new), &app, &title, &body, "\u{EA8F}", (!id.is_empty()).then(|| Box::new(move |_: &mut crate::App| open("explorer.exe", Some(&apps_path(&id)))) as _)));
                }
                seen = ids;
            }
        };
        if let Err(e) = go() { NOTIF_LIVE.store(false, Ordering::Relaxed); on_ui(|_| quiet_sync()); NOTIF_DENIED.store(true, Ordering::Relaxed); log(&format!("notifications: {e}")); }
    });
}
/// The cover travels separately as raw pixels, so `art` is always empty here and moving this to the UI thread is safe.
struct Sent(Media);
unsafe impl Send for Sent {}
impl Sent { fn get(self) -> Media { debug_assert!(self.0.art.is_none()); self.0 } }
