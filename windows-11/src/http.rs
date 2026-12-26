//! Minimal HTTPS GET through WinHTTP (certificates are checked by Windows as usual).
use std::ffi::c_void;
use windows::core::HSTRING;
type P = *mut c_void;
#[link(name = "winhttp")]
unsafe extern "system" {
    fn WinHttpOpen(agent: *const u16, access: u32, proxy: *const u16, bypass: *const u16, flags: u32) -> P;
    fn WinHttpSetTimeouts(h: P, resolve: i32, connect: i32, send: i32, receive: i32) -> i32;
    fn WinHttpConnect(s: P, host: *const u16, port: u16, r: u32) -> P;
    fn WinHttpOpenRequest(c: P, verb: *const u16, path: *const u16, ver: *const u16, refr: *const u16, types: *const *const u16, flags: u32) -> P;
    fn WinHttpSendRequest(r: P, h: *const u16, hl: u32, o: *const c_void, ol: u32, tl: u32, ctx: usize) -> i32;
    fn WinHttpReceiveResponse(r: P, x: P) -> i32;
    fn WinHttpQueryHeaders(r: P, level: u32, name: *const u16, b: P, n: *mut u32, i: *mut u32) -> i32;
    fn WinHttpReadData(r: P, b: P, n: u32, got: *mut u32) -> i32;
    fn WinHttpCloseHandle(h: P) -> i32;
}
struct Hd(P);
impl Drop for Hd { fn drop(&mut self) { if !self.0.is_null() { unsafe { WinHttpCloseHandle(self.0); } } } }
pub fn get(host: &str, path: &str) -> Result<String, String> { String::from_utf8(fetch(host, path, 2_000_000, |_, _| {})?.1).map_err(|e| e.to_string()) }
/// Status and body; `step` hears about (bytes so far, bytes in all).
pub fn fetch(host: &str, path: &str, max: usize, step: impl Fn(u64, u64)) -> Result<(u32, Vec<u8>), String> {
    let mut out = vec![]; let (code, all) = run(host, path, |b, all| { out.extend_from_slice(b); step(out.len() as u64, all); if out.len() > max { Err("too long".into()) } else { Ok(true) } })?;
    if all > 0 && out.len() != all as usize { return Err("cut off".into()); } Ok((code, out))
}
/// Only counts the bytes, until `more` says stop. Returns the status.
pub fn drain(host: &str, path: &str, more: impl Fn(usize) -> bool) -> Result<u32, String> { Ok(run(host, path, |b, _| Ok(more(b.len())))?.0) }
fn run(host: &str, path: &str, mut sink: impl FnMut(&[u8], u64) -> Result<bool, String>) -> Result<(u32, u32), String> {
    unsafe {
        let nul = std::ptr::null(); let err = |w: &str| format!("{w}: {}", std::io::Error::last_os_error());
        let s = Hd(WinHttpOpen(HSTRING::from("MistralShell").as_ptr(), 4, nul, nul, 0)); if s.0.is_null() { return Err(err("open")); } WinHttpSetTimeouts(s.0, 8000, 8000, 8000, 12000);
        let c = Hd(WinHttpConnect(s.0, HSTRING::from(host).as_ptr(), 443, 0)); if c.0.is_null() { return Err(err("connect")); }
        let r = Hd(WinHttpOpenRequest(c.0, HSTRING::from("GET").as_ptr(), HSTRING::from(path).as_ptr(), nul, nul, std::ptr::null(), 0x0080_0000)); if r.0.is_null() { return Err(err("request")); }
        if WinHttpSendRequest(r.0, nul, 0, std::ptr::null(), 0, 0, 0) == 0 { return Err(err("send")); } if WinHttpReceiveResponse(r.0, std::ptr::null_mut()) == 0 { return Err(err("receive")); }
        let num = |what: u32| { let (mut v, mut n) = (0u32, 4u32); if WinHttpQueryHeaders(r.0, what | 0x2000_0000, nul, &mut v as *mut _ as P, &mut n, std::ptr::null_mut()) == 0 { 0 } else { v } }; let (code, all) = (num(19), num(5));
        let mut b = vec![0u8; 65536];
        loop { let mut n = 0; if WinHttpReadData(r.0, b.as_mut_ptr() as P, 65536, &mut n) == 0 { return Err(err("read")); } if n == 0 || !sink(&b[..n as usize], all as u64)? { break; } }
        Ok((code, all))
    }
}
