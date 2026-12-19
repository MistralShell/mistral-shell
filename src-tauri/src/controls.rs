//! Control Center: volume, monitor brightness, Wi-Fi / Bluetooth radios, dark mode.
//! Everything here is the user's own settings (no system files are touched).

use serde::Serialize;

#[derive(Debug, Clone, Serialize, Default)]
pub struct CcState {
    /// 0..1, None = no audio device
    pub volume: Option<f32>,
    pub muted: bool,
    /// 0..100, None = monitor does not support it
    pub brightness: Option<u32>,
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
    pub wifi_name: Option<String>,
    pub dark: bool,
}

fn com() {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
}

// ---------- volume ----------

fn endpoint() -> Option<windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume> {
    use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
    com();
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let dev = en.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        dev.Activate(CLSCTX_ALL, None).ok()
    }
}

fn volume() -> (Option<f32>, bool) {
    let Some(v) = endpoint() else { return (None, false) };
    unsafe {
        let level = v.GetMasterVolumeLevelScalar().ok();
        let muted = v.GetMute().map(|b| b.as_bool()).unwrap_or(false);
        (level, muted)
    }
}

// ---------- brightness (DDC/CI, external monitors) ----------

fn with_monitor<T>(f: impl FnOnce(windows_sys::Win32::Foundation::HANDLE) -> Option<T>) -> Option<T> {
    use windows_sys::Win32::Devices::Display::*;
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTOPRIMARY};
    unsafe {
        let hmon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut n = 0u32;
        if GetNumberOfPhysicalMonitorsFromHMONITOR(hmon, &mut n) == 0 || n == 0 {
            return None;
        }
        let mut mons: Vec<PHYSICAL_MONITOR> = vec![std::mem::zeroed(); n as usize];
        if GetPhysicalMonitorsFromHMONITOR(hmon, n, mons.as_mut_ptr()) == 0 {
            return None;
        }
        let out = f(mons[0].hPhysicalMonitor);
        DestroyPhysicalMonitors(n, mons.as_ptr());
        out
    }
}

fn brightness() -> Option<u32> {
    use windows_sys::Win32::Devices::Display::GetMonitorBrightness;
    with_monitor(|h| unsafe {
        let (mut min, mut cur, mut max) = (0u32, 0u32, 0u32);
        if GetMonitorBrightness(h, &mut min, &mut cur, &mut max) == 0 || max <= min {
            return None;
        }
        Some((cur - min) * 100 / (max - min))
    })
}

fn set_brightness_now(pct: u32) {
    use windows_sys::Win32::Devices::Display::{GetMonitorBrightness, SetMonitorBrightness};
    let _ = with_monitor(|h| unsafe {
        let (mut min, mut cur, mut max) = (0u32, 0u32, 0u32);
        if GetMonitorBrightness(h, &mut min, &mut cur, &mut max) == 0 {
            return None;
        }
        SetMonitorBrightness(h, min + (max - min) * pct.min(100) / 100);
        Some(())
    });
}

// ---------- radios ----------

fn radios() -> Vec<windows::Devices::Radios::Radio> {
    use windows::Devices::Radios::Radio;
    com();
    let Ok(op) = Radio::GetRadiosAsync() else { return vec![] };
    let Ok(list) = op.get() else { return vec![] };
    list.into_iter().collect()
}

fn radio_state(kind: windows::Devices::Radios::RadioKind) -> Option<bool> {
    use windows::Devices::Radios::RadioState;
    radios().into_iter().find(|r| r.Kind().ok() == Some(kind)).and_then(|r| r.State().ok()).map(|s| s == RadioState::On)
}

fn wifi_name() -> Option<String> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("netsh")
        .args(["wlan", "show", "interfaces"])
        .creation_flags(0x0800_0000) // no console window
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .map(str::trim)
        .find(|l| l.starts_with("SSID") && !l.starts_with("SSID BSSID") && !l.to_lowercase().starts_with("bssid"))
        .and_then(|l| l.split_once(':'))
        .map(|(_, v)| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

// ---------- dark mode ----------

const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

fn dark() -> bool {
    let key = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    key.open_subkey(PERSONALIZE)
        .and_then(|k| k.get_value::<u32, _>("AppsUseLightTheme"))
        .map(|v| v == 0)
        .unwrap_or(true)
}

fn set_dark_now(on: bool) {
    let key = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    if let Ok((k, _)) = key.create_subkey(PERSONALIZE) {
        let v: u32 = if on { 0 } else { 1 };
        let _ = k.set_value("AppsUseLightTheme", &v);
        let _ = k.set_value("SystemUsesLightTheme", &v);
    }
    // Tell open apps the colours changed.
    use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE};
    let s = crate::winapi::wide("ImmersiveColorSet");
    unsafe {
        let mut r = 0usize;
        SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, s.as_ptr() as isize, SMTO_ABORTIFHUNG, 200, &mut r);
    }
}

// ---------- commands (all run off the main thread) ----------

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    tauri::async_runtime::spawn_blocking(f).await.ok()
}

#[tauri::command]
pub async fn cc_state(full: bool) -> CcState {
    blocking(move || {
        use windows::Devices::Radios::RadioKind;
        let (volume, muted) = volume();
        let mut s = CcState { volume, muted, dark: dark(), ..Default::default() };
        if full {
            s.brightness = brightness();
            s.wifi = radio_state(RadioKind::WiFi);
            s.bluetooth = radio_state(RadioKind::Bluetooth);
            if s.wifi == Some(true) {
                s.wifi_name = wifi_name();
            }
        }
        s
    })
    .await
    .unwrap_or_default()
}

#[tauri::command]
pub async fn cc_set_volume(value: f32) {
    blocking(move || {
        if let Some(v) = endpoint() {
            unsafe {
                let _ = v.SetMasterVolumeLevelScalar(value.clamp(0.0, 1.0), std::ptr::null());
                if value > 0.0 {
                    let _ = v.SetMute(false, std::ptr::null());
                }
            }
        }
    })
    .await;
}

#[tauri::command]
pub async fn cc_set_mute(muted: bool) {
    blocking(move || {
        if let Some(v) = endpoint() {
            unsafe {
                let _ = v.SetMute(muted, std::ptr::null());
            }
        }
    })
    .await;
}

#[tauri::command]
pub async fn cc_set_brightness(value: u32) {
    blocking(move || set_brightness_now(value)).await;
}

#[tauri::command]
pub async fn cc_set_radio(kind: String, on: bool) -> Option<bool> {
    blocking(move || {
        use windows::Devices::Radios::{RadioKind, RadioState};
        let want = if kind == "bluetooth" { RadioKind::Bluetooth } else { RadioKind::WiFi };
        let r = radios().into_iter().find(|r| r.Kind().ok() == Some(want))?;
        let _ = r.SetStateAsync(if on { RadioState::On } else { RadioState::Off }).ok()?.get();
        r.State().ok().map(|s| s == RadioState::On)
    })
    .await
    .flatten()
}

#[tauri::command]
pub async fn cc_set_dark(on: bool) {
    blocking(move || set_dark_now(on)).await;
}
