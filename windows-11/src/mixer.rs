//! Volume of single apps and the list of sound outputs. Own thread; it only polls while something on screen needs it.
use crate::base::*;
use crate::sys::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::OnceLock;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct AppVol { pub key: String, pub name: String, pub vol: f32, pub muted: bool, pub active: bool }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Out { pub id: String, pub name: String, pub on: bool }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Mix { pub apps: Vec<AppVol>, pub outs: Vec<Out> }
impl Mix {
    /// The app behind the music widget: player ids look like "SpotifyAB.SpotifyMusic_x!Spotify", "Spotify.exe" or "Brave".
    pub fn player(&self, id: &str) -> Option<usize> { let id = if id.is_empty() { "spotify".into() } else { id.to_lowercase() }; self.apps.iter().position(|a| { let s = stem(&a.key); s.len() > 2 && id.contains(&s) }) }
}
pub enum Mx { Vol(String, f32), Mute(String, bool), Dev(String), Poke }
static TX: OnceLock<Sender<Mx>> = OnceLock::new(); static WANT: AtomicU8 = AtomicU8::new(0);
pub fn send(m: Mx) { let _ = TX.get_or_init(start).send(m); }
/// 0 = nobody looks, 1 = the music widget shows a volume, 2 = the mixer is open.
pub fn want(n: u8) { if WANT.swap(n, Ordering::SeqCst) != n && n > 0 { send(Mx::Poke); } }
fn stem(p: &str) -> String { p.rsplit('\\').next().unwrap_or(p).trim_end_matches(".exe").to_lowercase() }

fn start() -> Sender<Mx> {
    let (tx, rx) = channel::<Mx>();
    std::thread::spawn(move || {
        com_mta(); let mut names: HashMap<String, String> = HashMap::new(); let mut exes: HashMap<u32, Option<String>> = HashMap::new(); let mut last = Mix::default();
        loop {
            let w = WANT.load(Ordering::SeqCst); let wait = match w { 0 => Duration::from_secs(3600), 1 => Duration::from_millis(2500), _ => Duration::from_millis(700) };
            let mut c = match rx.recv_timeout(wait) { Ok(c) => Some(c), Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None, Err(_) => return };
            // dragging a slider sends many values: only the newest one per app matters
            let mut vols: Vec<(String, f32)> = vec![]; let mut acted = false;
            while let Some(x) = c { match x { Mx::Vol(k, v) => { vols.retain(|a| a.0 != k); vols.push((k, v)); } Mx::Mute(k, m) => each(&mut exes, |a, s| if a == k { unsafe { let _ = s.SetMute(m, std::ptr::null()); } }), Mx::Dev(id) => { if let Err(e) = set_default(&id) { log(&format!("sound output: {e}")); } cmd(Cmd::Refresh); } Mx::Poke => {} } c = rx.try_recv().ok(); }
            if !vols.is_empty() { acted = true; each(&mut exes, |a, s| if let Some((_, v)) = vols.iter().find(|x| x.0 == a) { unsafe { let _ = s.SetMasterVolume(v.clamp(0.0, 1.0), std::ptr::null()); if *v > 0.0 { let _ = s.SetMute(false, std::ptr::null()); } } }); }
            if acted || WANT.load(Ordering::SeqCst) == 0 { if acted { std::thread::sleep(Duration::from_millis(15)); } if acted { continue; } }
            let m = read(&mut exes, &mut names); if exes.len() > 200 { exes.clear(); }
            if m != last { last = m.clone(); on_ui(move |a| a.on_mix(m)); }
        }
    });
    tx
}
fn devices() -> Result<Vec<(IMMDevice, String)>> { unsafe { let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?; let c = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?; let mut v = vec![]; for i in 0..c.GetCount()? { let d = c.Item(i)?; let p = d.GetId()?; let id = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); v.push((d, id)); } Ok(v) } }
/// Calls `f` for every living audio session on every output: (exe path or "system", its volume).
fn sessions(exes: &mut HashMap<u32, Option<String>>, mut f: impl FnMut(&str, &ISimpleAudioVolume, bool)) {
    unsafe {
        for (d, _) in devices().unwrap_or_default() {
            let Ok(m) = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue }; let Ok(l) = m.GetSessionEnumerator() else { continue };
            for i in 0..l.GetCount().unwrap_or(0) {
                let Ok(s) = l.GetSession(i).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue }; let st = s.GetState().unwrap_or(AudioSessionStateExpired); if st == AudioSessionStateExpired { continue; }
                let key = if s.IsSystemSoundsSession() == windows::Win32::Foundation::S_OK { "system".to_string() } else { let pid = s.GetProcessId().unwrap_or(0); if pid == 0 || pid == std::process::id() { continue; } let Some(e) = exes.entry(pid).or_insert_with(|| exe_of(pid)).clone() else { continue }; if stem(&e) == "audiodg" { continue; } e };
                if let Ok(v) = s.cast::<ISimpleAudioVolume>() { f(&key, &v, st == AudioSessionStateActive); }
            }
        }
    }
}
fn each(exes: &mut HashMap<u32, Option<String>>, f: impl Fn(&str, &ISimpleAudioVolume)) { sessions(exes, |k, v, _| f(k, v)); }
fn read(exes: &mut HashMap<u32, Option<String>>, names: &mut HashMap<String, String>) -> Mix {
    let mut apps: Vec<AppVol> = vec![];
    sessions(exes, |k, v, on| unsafe {
        let (vol, muted) = ((v.GetMasterVolume().unwrap_or(1.0) * 100.0).round() / 100.0, v.GetMute().is_ok_and(|b| b.as_bool()));
        if let Some(a) = apps.iter_mut().find(|a| a.key == k) { if on && !a.active { (a.vol, a.muted, a.active) = (vol, muted, true); } return; }
        let name = if k == "system" { String::new() } else { names.entry(k.into()).or_insert_with(|| file_prop(k, &PK_DESC).unwrap_or_else(|| { let s = stem(k); let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() })).clone() };
        apps.push(AppVol { key: k.into(), name, vol, muted, active: on });
    });
    apps.sort_by_key(|a| (a.key == "system", a.name.to_lowercase()));
    let def = default_dev().map(|d| d.1).unwrap_or_default(); let outs = devices().unwrap_or_default().into_iter().map(|(d, id)| Out { name: unsafe { d.OpenPropertyStore(STGM_READ).ok() }.and_then(|s| prop(&s, &PK_DEVNAME)).unwrap_or_default(), on: id == def, id }).collect();
    Mix { apps, outs }
}
/// Windows has no public call for "use this output"; every mixer app uses this same internal interface.
#[windows_core::interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: windows_core::IUnknown {
    fn a0(&self) -> HRESULT; fn a1(&self) -> HRESULT; fn a2(&self) -> HRESULT; fn a3(&self) -> HRESULT; fn a4(&self) -> HRESULT; fn a5(&self) -> HRESULT; fn a6(&self) -> HRESULT; fn a7(&self) -> HRESULT; fn a8(&self) -> HRESULT; fn a9(&self) -> HRESULT;
    fn SetDefaultEndpoint(&self, id: PCWSTR, role: i32) -> HRESULT;
}
fn set_default(id: &str) -> Result<()> { unsafe { let p: IPolicyConfig = CoCreateInstance(&GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9), None, CLSCTX_ALL)?; let id = HSTRING::from(id); for r in 0..3 { p.SetDefaultEndpoint(PCWSTR(id.as_ptr()), r).ok()?; } Ok(()) } }
