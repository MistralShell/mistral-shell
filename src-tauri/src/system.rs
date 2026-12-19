//! Detects Windows 10 vs Windows 11 so one build works on both.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct SystemInfo {
    /// "Windows 10" or "Windows 11"
    pub os: String,
    pub build: u32,
    pub is_win11: bool,
    /// Window material used: "mica" (Win11) or "acrylic" (Win10)
    pub material: String,
    pub version: String,
}

pub fn build_number() -> u32 {
    #[cfg(windows)]
    {
        use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
        RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
            .and_then(|k| k.get_value::<String, _>("CurrentBuildNumber"))
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
    }
    #[cfg(not(windows))]
    {
        0
    }
}

pub fn is_win11() -> bool {
    build_number() >= 22000
}

pub fn info() -> SystemInfo {
    let build = build_number();
    let win11 = build >= 22000;
    SystemInfo {
        os: if win11 { "Windows 11" } else { "Windows 10" }.into(),
        build,
        is_win11: win11,
        material: if win11 { "mica" } else { "acrylic" }.into(),
        version: env!("CARGO_PKG_VERSION").into(),
    }
}

pub fn is_polish() -> bool {
    sys_locale::get_locale()
        .map(|l| l.to_lowercase().starts_with("pl"))
        .unwrap_or(false)
}
