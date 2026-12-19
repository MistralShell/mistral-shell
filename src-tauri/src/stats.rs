//! Live computer stats for dock widgets: CPU, RAM, network, battery, disk.

use serde::Serialize;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::GetSystemTimes;

#[derive(Debug, Clone, Serialize, Default)]
pub struct Stats {
    pub cpu: f64,        // %
    pub ram: f64,        // %
    pub ram_used_gb: f64,
    pub ram_total_gb: f64,
    pub net_down: f64,   // bytes/s
    pub net_up: f64,     // bytes/s
    pub battery: Option<u8>, // %, None = no battery
    pub charging: bool,
    pub disk_free_gb: f64,
    pub disk_total_gb: f64,
}

fn ft(f: FILETIME) -> u64 {
    ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
}

fn cpu_times() -> (u64, u64) {
    let z = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut idle, mut kernel, mut user) = (z, z, z);
    unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
    // kernel time includes idle time
    (ft(idle), ft(kernel) + ft(user))
}

fn net_octets() -> (u64, u64) {
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    if unsafe { GetIfTable2(&mut table) } != 0 || table.is_null() {
        return (0, 0);
    }
    let (mut down, mut up) = (0u64, 0u64);
    unsafe {
        let n = (*table).NumEntries as usize;
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), n);
        for r in rows {
            let hardware = r.InterfaceAndOperStatusFlags._bitfield & 1 != 0;
            if hardware && r.Type != 24 {
                down += r.InOctets;
                up += r.OutOctets;
            }
        }
        FreeMibTable(table as _);
    }
    (down, up)
}

fn memory() -> (f64, f64, f64) {
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    unsafe { GlobalMemoryStatusEx(&mut m) };
    let gb = 1024.0 * 1024.0 * 1024.0;
    let total = m.ullTotalPhys as f64 / gb;
    let used = (m.ullTotalPhys - m.ullAvailPhys) as f64 / gb;
    (m.dwMemoryLoad as f64, used, total)
}

fn battery() -> (Option<u8>, bool) {
    let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    if unsafe { GetSystemPowerStatus(&mut s) } == 0 || s.BatteryFlag & 128 != 0 || s.BatteryLifePercent > 100 {
        return (None, false);
    }
    (Some(s.BatteryLifePercent), s.ACLineStatus == 1)
}

fn disk() -> (f64, f64) {
    let root: Vec<u16> = "C:\\\0".encode_utf16().collect();
    let (mut free, mut total, mut _tf) = (0u64, 0u64, 0u64);
    unsafe { GetDiskFreeSpaceExW(root.as_ptr(), &mut free, &mut total, &mut _tf) };
    let gb = 1024.0 * 1024.0 * 1024.0;
    (free as f64 / gb, total as f64 / gb)
}

/// Sends "stats" to the dock every second (only while the dock exists).
pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let (mut last_idle, mut last_total) = cpu_times();
        let (mut last_down, mut last_up) = net_octets();
        let mut tick = 0u32;
        let mut cached_disk = disk();
        loop {
            std::thread::sleep(Duration::from_secs(1));
            if app.get_webview_window("dock").is_none() {
                continue;
            }
            let (idle, total) = cpu_times();
            let (di, dt) = (idle.saturating_sub(last_idle), total.saturating_sub(last_total));
            let cpu = if dt > 0 { (1.0 - di as f64 / dt as f64) * 100.0 } else { 0.0 };
            last_idle = idle;
            last_total = total;
            let (down, up) = net_octets();
            let (nd, nu) = (down.saturating_sub(last_down), up.saturating_sub(last_up));
            last_down = down;
            last_up = up;
            tick += 1;
            if tick % 30 == 0 {
                cached_disk = disk();
            }
            let (ram, used, total_gb) = memory();
            let (battery, charging) = battery();
            let s = Stats {
                cpu: cpu.clamp(0.0, 100.0),
                ram,
                ram_used_gb: used,
                ram_total_gb: total_gb,
                net_down: nd as f64,
                net_up: nu as f64,
                battery,
                charging,
                disk_free_gb: cached_disk.0,
                disk_total_gb: cached_disk.1,
            };
            let _ = app.emit_to("dock", "stats", s);
        }
    });
}
