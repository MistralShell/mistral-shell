//! Mute, deafen and hang up for Discord in its window preview. Reads the state of Discord's own buttons through Windows'
//! accessibility interface and presses exactly those buttons; anything that is not recognised for sure is left out.
use crate::base::*;
use crate::sys::com_mta;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Call { pub mute: bool, pub deaf: bool }
#[derive(Clone, Copy, PartialEq)]
pub enum Act { Look, Mute, Deaf, Leave }
const LEAVE: [&str; 14] = ["Disconnect", "Rozłącz", "Rozłącz się", "Trennen", "Verbindung trennen", "Verbindung beenden", "Desconectar", "Desconectarse", "Déconnecter", "Se déconnecter", "Déconnexion", "Від'єднатися", "Відключитися", "Від’єднатися"];
static BUSY: AtomicBool = AtomicBool::new(false);
pub fn is_discord(exe: &str) -> bool { exe.rsplit('\\').next().unwrap_or("").to_lowercase().starts_with("discord") }
struct Btns { mute: IUIAutomationElement, deaf: IUIAutomationElement, leave: IUIAutomationElement, st: Call }

pub fn ask(h: H, act: Act) {
    std::thread::spawn(move || {
        for _ in 0..30 { if !BUSY.swap(true, Ordering::SeqCst) { let r = work(h, act); BUSY.store(false, Ordering::SeqCst); on_ui(move |a| a.on_call(h, r)); return; } if act == Act::Look { return; } std::thread::sleep(Duration::from_millis(100)); }
    });
}
fn work(h: H, act: Act) -> Option<Call> {
    unsafe {
        com_mta(); let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        // the first question only wakes Discord's accessibility tree up, so a few tries are normal
        let mut b = None; for n in 0..6 { b = find(&ui, h); if b.is_some() { break; } std::thread::sleep(Duration::from_millis(150 + n * 60)); } let b = b?;
        let tog = |e: &IUIAutomationElement| e.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId).and_then(|p| p.Toggle());
        let r = match act { Act::Look => return Some(b.st), Act::Mute => tog(&b.mute), Act::Deaf => tog(&b.deaf), Act::Leave => b.leave.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).and_then(|p| p.Invoke()) };
        if let Err(e) = r { log(&format!("discord button: {e}")); } std::thread::sleep(Duration::from_millis(350)); find(&ui, h).map(|b| b.st)
    }
}
unsafe fn find(ui: &IUIAutomation, h: H) -> Option<Btns> {
    unsafe {
        let c = ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &UIA_ButtonControlTypeId.0.into()).ok()?; let q = ui.CreateCacheRequest().ok()?; for p in [UIA_NamePropertyId, UIA_ClassNamePropertyId, UIA_BoundingRectanglePropertyId, UIA_ToggleToggleStatePropertyId, UIA_IsTogglePatternAvailablePropertyId] { q.AddProperty(p).ok()?; }
        let l = ui.ElementFromHandle(hw(h)).ok()?.FindAllBuildCache(TreeScope_Descendants, &c, &q).ok()?; let (mut t, mut leave) = (vec![], None);
        for i in 0..l.Length().ok()? {
            let Ok(e) = l.GetElement(i) else { continue }; let name = e.CachedName().map(|s| String::from_utf16_lossy(&s)).unwrap_or_default(); if leave.is_none() && LEAVE.contains(&name.as_str()) { leave = Some(e); continue; }
            if e.CachedClassName().is_ok_and(|s| String::from_utf16_lossy(&s).contains("audioButton")) && e.GetCachedPropertyValue(UIA_IsTogglePatternAvailablePropertyId).is_ok_and(|v| bool::try_from(&v).unwrap_or(false)) { let on = e.GetCachedPropertyValue(UIA_ToggleToggleStatePropertyId).ok().and_then(|v| i32::try_from(&v).ok()) == Some(ToggleState_On.0); let x = e.CachedBoundingRectangle().map_or(0, |r| r.left); t.push((x, e, on)); }
        }
        // the panel under the channel list: microphone first, headphones second
        if t.len() != 2 { return None; } t.sort_by_key(|x| x.0); let (d, m) = (t.pop()?, t.pop()?); Some(Btns { st: Call { mute: m.2, deaf: d.2 }, mute: m.1, deaf: d.1, leave: leave? })
    }
}
