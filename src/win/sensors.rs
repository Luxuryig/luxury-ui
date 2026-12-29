use super::from_wide;
use std::cell::{Cell, RefCell};
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::core::{HSTRING, s, w};

thread_local! {
    static CPU: Cell<(u64, u64)> = const { Cell::new((0, 0)) };
    static NET: RefCell<(u64, Vec<(u32, u64, u64)>)> = const { RefCell::new((0, Vec::new())) };
}

pub fn cpu() -> f32 {
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    if unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.is_err() {
        return 0.0;
    }
    let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    let (idle, total) = (n(idle), n(kernel) + n(user));
    let (last_idle, last_total) = CPU.replace((idle, total));
    let dt = total.saturating_sub(last_total);
    if last_total == 0 || dt == 0 {
        return 0.0;
    }
    (1.0 - idle.saturating_sub(last_idle) as f32 / dt as f32).clamp(0.0, 1.0)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Memory {
    pub load: f32,
    pub used: f32,
    pub total: f32,
}

pub fn memory() -> Memory {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_err() {
        return Memory::default();
    }
    let gb = |v: u64| v as f32 / (1u64 << 30) as f32;
    Memory { load: m.dwMemoryLoad as f32 / 100.0, used: gb(m.ullTotalPhys - m.ullAvailPhys), total: gb(m.ullTotalPhys) }
}

pub fn disk() -> (f32, f32) {
    let (mut free, mut total) = (0u64, 0u64);
    let drive = HSTRING::from(std::env::var("SystemDrive").unwrap_or("C:".into()) + "\\");
    if unsafe { GetDiskFreeSpaceExW(&drive, None, Some(&mut total), Some(&mut free)) }.is_err() || total == 0 {
        return (0.0, 0.0);
    }
    (1.0 - free as f32 / total as f32, free as f32 / (1u64 << 30) as f32)
}

pub fn bluetooth() -> bool {
    type Find = unsafe extern "system" fn(*const u32, *mut HANDLE) -> HANDLE;
    type Close = unsafe extern "system" fn(HANDLE) -> i32;
    unsafe {
        let Ok(lib) = LoadLibraryExW(w!("bluetoothapis.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return false };
        let (Some(find), Some(close)) = (GetProcAddress(lib, s!("BluetoothFindFirstRadio")), GetProcAddress(lib, s!("BluetoothFindRadioClose"))) else { return false };
        let (find, close) = (std::mem::transmute::<_, Find>(find), std::mem::transmute::<_, Close>(close));
        let size = [4u32];
        let mut radio = HANDLE::default();
        let search = find(size.as_ptr(), &mut radio);
        if search.is_invalid() {
            return false;
        }
        close(search);
        let _ = CloseHandle(radio);
        true
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Network {
    pub online: bool,
    pub wifi: bool,
    pub name: String,
    pub down: f32,
    pub up: f32,
}

pub fn network() -> Network {
    let mut out = Network::default();
    let mut seen: Vec<(u32, u64, u64)> = Vec::new();
    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut table).is_err() || table.is_null() {
            return out;
        }
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        for r in rows.iter().filter(|r| r.OperStatus == IfOperStatusUp && r.InterfaceAndOperStatusFlags._bitfield & 1 != 0 && matches!(r.Type, 6 | 71 | 243 | 244)) {
            seen.push((r.InterfaceIndex, r.InOctets, r.OutOctets));
            if !out.online || (out.wifi && r.Type == 6) {
                out = Network { online: true, wifi: r.Type == 71, name: from_wide(&r.Alias), ..out };
            }
        }
        FreeMibTable(table as _);
        let now = GetTickCount64();
        let (then, last) = NET.replace((now, seen.clone()));
        if then != 0 && now > then {
            let s = (now - then) as f32 / 1000.0;
            for (id, rx, tx) in seen {
                if let Some((_, r, t)) = last.iter().find(|l| l.0 == id) {
                    out.down += rx.saturating_sub(*r) as f32 / s;
                    out.up += tx.saturating_sub(*t) as f32 / s;
                }
            }
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Battery {
    pub level: f32,
    pub charging: bool,
    pub minutes: Option<u32>,
}

pub fn battery() -> Option<Battery> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s) }.ok()?;
    (s.BatteryFlag & 128 == 0 && s.BatteryLifePercent <= 100).then(|| Battery { level: s.BatteryLifePercent as f32 / 100.0, charging: s.ACLineStatus == 1, minutes: (s.BatteryLifeTime != u32::MAX).then_some(s.BatteryLifeTime / 60) })
}

pub fn on_battery() -> bool {
    battery().is_some_and(|b| !b.charging)
}

pub fn process_memory(pid: u32) -> Option<usize> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut c = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
        let ok = GetProcessMemoryInfo(p, &mut c as *mut _ as *mut PROCESS_MEMORY_COUNTERS, c.cb).is_ok();
        let _ = CloseHandle(p);
        ok.then_some(c.PrivateUsage)
    }
}
