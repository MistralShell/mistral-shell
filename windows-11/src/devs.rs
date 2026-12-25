//! Batteries of wireless things: Bluetooth devices (what Windows knows about them) and Xbox pads.
use crate::base::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use windows::core::{GUID, HSTRING};

#[derive(Clone, PartialEq, Debug)]
pub struct Dev { pub id: String, pub name: String, pub pct: u8, pub glyph: &'static str }
#[repr(C)]
struct Key { g: GUID, pid: u32 }
#[link(name = "cfgmgr32")]
unsafe extern "system" {
    fn CM_Get_Device_ID_List_SizeW(n: *mut u32, filter: *const u16, flags: u32) -> u32;
    fn CM_Get_Device_ID_ListW(filter: *const u16, buf: *mut u16, n: u32, flags: u32) -> u32;
    fn CM_Locate_DevNodeW(d: *mut u32, id: *const u16, flags: u32) -> u32;
    fn CM_Get_DevNode_PropertyW(d: u32, k: *const Key, ty: *mut u32, buf: *mut u8, n: *mut u32, flags: u32) -> u32;
}
#[link(name = "xinput1_4", kind = "raw-dylib")]
unsafe extern "system" { fn XInputGetBatteryInformation(user: u32, ty: u8, out: *mut [u8; 2]) -> u32; }
const NAME: Key = Key { g: GUID::from_u128(0xb725f130_47ef_101a_a5f1_02608c9eebac), pid: 10 };
const PCT: Key = Key { g: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5), pid: 2 };
const LINKED: Key = Key { g: GUID::from_u128(0x83da6326_97a6_4088_9453_a1923f573b29), pid: 15 };

fn ids(en: &str) -> Vec<String> {
    unsafe { let f = HSTRING::from(en); let mut n = 0; if CM_Get_Device_ID_List_SizeW(&mut n, f.as_ptr(), 0x101) != 0 || n == 0 { return vec![]; } let mut b = vec![0u16; n as usize]; if CM_Get_Device_ID_ListW(f.as_ptr(), b.as_mut_ptr(), n, 0x101) != 0 { return vec![]; } b.split(|c| *c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect() }
}
fn node(id: &str) -> Option<u32> { let mut d = 0; (unsafe { CM_Locate_DevNodeW(&mut d, HSTRING::from(id).as_ptr(), 0) } == 0).then_some(d) }
fn get(d: u32, k: &Key) -> Option<Vec<u8>> { let mut b = vec![0u8; 512]; let (mut ty, mut n) = (0, 512u32); (unsafe { CM_Get_DevNode_PropertyW(d, k, &mut ty, b.as_mut_ptr(), &mut n, 0) } == 0 && ty != 0 && n > 0).then(|| { b.truncate(n as usize); b }) }
fn byte(d: u32, k: &Key) -> Option<u8> { get(d, k).map(|v| v[0]) }
/// The Bluetooth address inside a device id: twelve hex digits standing alone.
fn addr(id: &str) -> Option<String> { id.split(['\\', '&', '_', '#']).filter(|p| p.len() == 12 && p.bytes().all(|b| b.is_ascii_hexdigit())).next_back().map(|s| s.to_uppercase()) }
fn read() -> Vec<Dev> {
    let mut v: Vec<Dev> = vec![]; let classic = ids("BTHENUM"); let le = ids("BTHLE");
    for (l, is_le) in [(&classic, false), (&le, true)] {
        for id in l.iter().filter(|i| i.to_uppercase().contains("\\DEV_")) {
            // a value from a link that is not up right now is an old one
            let (Some(d), Some(a)) = (node(id), addr(id)) else { continue }; if byte(d, &LINKED).unwrap_or(0) == 0 || v.iter().any(|x| x.id == a) { continue; }
            let hf = !is_le && classic.iter().any(|x| x != id && addr(x).as_ref() == Some(&a) && x.to_uppercase().contains("{0000111E")); let pct = byte(d, &PCT).or_else(|| if is_le { None } else { classic.iter().filter(|x| *x != id && addr(x).as_ref() == Some(&a)).filter_map(|x| byte(node(x)?, &PCT)).next() }); let Some(pct) = pct.filter(|p| *p <= 100) else { continue };
            let name = get(d, &NAME).map(|b| String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect::<Vec<_>>())).unwrap_or_default(); let n = name.to_lowercase(); let has = |l: &[&str]| l.iter().any(|x| n.contains(x));
            let glyph = if has(&["controller", "gamepad", "dualsense", "dualshock", "xbox", "joy-con"]) { "\u{E7FC}" } else if has(&["mouse", "mysz", "mx master", "mx anywhere"]) { "\u{E962}" } else if has(&["keyboard", "klawiatura", "keychron", "mx keys"]) { "\u{E92E}" } else if hf || has(&["buds", "pods", "headphone", "headset", "arctis", "wh-", "wf-"]) { "\u{E7F6}" } else if has(&["phone", "galaxy", "pixel"]) { "\u{E8EA}" } else { "\u{E702}" };
            v.push(Dev { id: a, name, pct, glyph });
        }
    }
    for i in 0..4u32 { let mut b = [0u8; 2]; if unsafe { XInputGetBatteryInformation(i, 0, &mut b) } == 0 && matches!(b[0], 2 | 3) { v.push(Dev { id: format!("pad{i}"), name: if i == 0 { "Xbox".into() } else { format!("Xbox {}", i + 1) }, pct: [5, 35, 70, 100][b[1].min(3) as usize], glyph: "\u{E7FC}" }); } }
    v
}
static RUN: AtomicBool = AtomicBool::new(false);
pub fn start() {
    if RUN.swap(true, Ordering::SeqCst) { return; }
    std::thread::spawn(|| { let mut last: Option<Vec<Dev>> = None; loop { let v = read(); if last.as_ref() != Some(&v) { last = Some(v.clone()); on_ui(move |a| a.on_devs(v)); } std::thread::sleep(Duration::from_secs(12)); } });
}
