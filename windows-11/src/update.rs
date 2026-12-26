//! Updates from GitHub releases. The new program is taken only over HTTPS from the project's own release page and only if its SHA-256 matches what GitHub states.
use crate::base::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

/// "owner/name" on GitHub. Empty until the project is published.
const REPO: &str = match option_env!("MISTRAL_REPO") { Some(r) => r, None => "" };
pub const VER: &str = env!("CARGO_PKG_VERSION");
#[derive(Clone, PartialEq, Debug)]
pub enum Up { Idle, Busy, Latest, New { ver: String, notes: String, url: String, sha: String }, Load(String), Fail(&'static str) }
static STATE: Mutex<Up> = Mutex::new(Up::Idle); pub static PCT: AtomicU32 = AtomicU32::new(0);
pub fn state() -> Up { STATE.lock().unwrap().clone() }
fn set(u: Up) { *STATE.lock().unwrap() = u; on_ui(|a| a.repaint()); }
pub fn repo() -> String { std::env::var("MISTRAL_REPO").ok().filter(|_| !installed()).unwrap_or(REPO.into()) }
/// "3.2.0" → "3.2"
pub fn short(v: &str) -> String { v.strip_suffix(".0").filter(|s| s.contains('.')).unwrap_or(v).into() }
fn num(v: &str) -> Vec<u32> { v.trim_start_matches(['v', 'V']).split(['.', '-', '+']).map_while(|p| p.parse().ok()).chain([0, 0, 0]).take(3).collect() }
fn dir() -> PathBuf { data_dir().join("update") }

/// `quiet` = the daily look: says nothing unless there is something new.
pub fn check(quiet: bool) {
    let r = repo(); if r.is_empty() { if !quiet { set(Up::Fail("u.noRepo")); } return; } if matches!(state(), Up::Busy | Up::Load(_)) { return; } if !quiet { set(Up::Busy); }
    std::thread::spawn(move || {
        let look = || -> Result<Up, String> {
            let (code, b) = crate::http::fetch("api.github.com", &format!("/repos/{r}/releases/latest"), 3_000_000, |_, _| {})?; if code == 404 { return Ok(Up::Latest); } if code != 200 { return Err(format!("status {code}")); }
            let j: serde_json::Value = serde_json::from_slice(&b).map_err(|e| e.to_string())?; let tag = j["tag_name"].as_str().unwrap_or(""); if num(tag) <= num(VER) { return Ok(Up::Latest); }
            let f = j["assets"].as_array().and_then(|a| a.iter().find(|x| x["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case("MistralShell.exe")))).ok_or("no exe in the release")?; let sha = f["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).ok_or("no checksum")?;
            Ok(Up::New { ver: tag.trim_start_matches(['v', 'V']).into(), notes: j["body"].as_str().unwrap_or("").chars().take(1500).collect(), url: f["browser_download_url"].as_str().ok_or("no link")?.into(), sha: sha.to_lowercase() })
        };
        match look() { Ok(u) => { if let (Up::New { ver, .. }, true) = (&u, quiet) { let v = ver.clone(); on_ui(move |a| a.toast(None, "Mistral Shell", &t1("u.new", short(&v)), t("u.newSub"), "\u{E896}", Some(Box::new(|a| a.open_settings(Some(8)))))); } if !quiet || matches!(u, Up::New { .. }) { set(u); } } Err(e) => { log(&format!("update check: {e}")); if !quiet { set(Up::Fail("u.fail")); } } }
    });
}
/// Download, verify, put in place, start again.
pub fn install() {
    let Up::New { ver, url, sha, .. } = state() else { return }; PCT.store(0, Ordering::Relaxed); set(Up::Load(ver));
    std::thread::spawn(move || {
        let go = || -> Result<PathBuf, String> {
            let (host, path) = url.strip_prefix("https://").and_then(|u| u.split_once('/')).ok_or("odd link")?; if host != "github.com" { return Err(format!("unexpected host {host}")); }
            let (code, b) = crate::http::fetch(host, &format!("/{path}"), 60_000_000, |n, all| { let p = (n * 100 / all.max(1)) as u32; if PCT.swap(p, Ordering::Relaxed) != p { on_ui(|a| a.repaint()); } })?; if code != 200 { return Err(format!("status {code}")); }
            if !b.starts_with(b"MZ") { return Err("not a program".into()); } if sha256(&b) != sha { return Err("checksum does not match".into()); }
            std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?; let f = dir().join("MistralShell.exe"); std::fs::write(&f, &b).map_err(|e| e.to_string())?; Ok(f)
        };
        match go() { Ok(f) => on_ui(move |a| match swap(&f) { Ok(()) => a.restart(), Err(e) => { log(&format!("update: {e}")); set(Up::Fail("u.fail")); } }), Err(e) => { log(&format!("update: {e}")); set(Up::Fail("u.fail")); } }
    });
}
/// A running program can be renamed, not overwritten: ours steps aside and the new one takes its name.
fn swap(new: &std::path::Path) -> std::io::Result<()> {
    let me = std::env::current_exe()?; let old = me.with_extension("old.exe"); let _ = std::fs::remove_file(&old); std::fs::rename(&me, &old)?;
    if let Err(e) = std::fs::copy(new, &me) { let _ = std::fs::remove_file(&me); std::fs::rename(&old, &me)?; return Err(e); } let _ = std::fs::remove_file(new); Ok(())
}
/// After an update the previous program is still there; it goes once nothing uses it.
pub fn tidy() { std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_secs(20)); if let Ok(e) = std::env::current_exe() { let _ = std::fs::remove_file(e.with_extension("old.exe")); } }); }
#[link(name = "bcrypt")]
unsafe extern "system" { fn BCryptHash(alg: usize, key: *const u8, kl: u32, data: *const u8, n: u32, out: *mut u8, on: u32) -> i32; }
pub fn sha256(b: &[u8]) -> String { let mut o = [0u8; 32]; let r = unsafe { BCryptHash(0x41, std::ptr::null(), 0, b.as_ptr(), b.len() as u32, o.as_mut_ptr(), 32) }; if r != 0 { return format!("error {r:#x}"); } o.iter().map(|x| format!("{x:02x}")).collect() }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn checksum() { assert_eq!(sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"); }
    #[test] fn versions() { assert!(num("v3.10") > num("3.9.1")); assert!(num("v3.3") == num("3.3.0")); assert!(num("junk") < num(VER)); assert_eq!(short("3.3.0"), "3.3"); assert_eq!(short("3.3.1"), "3.3.1"); }
}
