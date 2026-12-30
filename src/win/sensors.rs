use super::from_wide;
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};
use windows::Wdk::Graphics::Direct3D::*;
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, LUID};
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives};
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

fn space(drive: &str) -> Option<(f32, f32)> {
    let (mut free, mut total) = (0u64, 0u64);
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(drive), None, Some(&mut total), Some(&mut free)) }.ok()?;
    let gb = |v: u64| v as f32 / (1u64 << 30) as f32;
    (total > 0).then(|| (gb(free), gb(total)))
}

pub fn disk() -> (f32, f32) {
    space(&(std::env::var("SystemDrive").unwrap_or("C:".into()) + "\\")).map_or((0.0, 0.0), |(free, total)| (1.0 - free / total, free))
}

pub fn drives() -> (Vec<(String, f32, f32)>, bool) {
    const FIXED: u32 = 3;
    let (send, wait) = std::sync::mpsc::channel();
    let mask = unsafe { GetLogicalDrives() };
    let all = (0..26u8).filter(|n| mask & 1 << n != 0).map(|n| format!("{}:\\", (b'A' + n) as char));
    for d in all.filter(|d| unsafe { GetDriveTypeW(&HSTRING::from(d.as_str())) } == FIXED) {
        let send = send.clone();
        super::thread("drives", move || {
            if let Some((free, total)) = space(&d) {
                let _ = send.send((d, free, total));
            }
        });
    }
    drop(send);
    let end = Instant::now() + Duration::from_millis(250);
    let mut out = Vec::new();
    let whole = loop {
        match wait.recv_timeout(end.saturating_duration_since(Instant::now())) {
            Ok(d) => out.push(d),
            Err(e) => break e == std::sync::mpsc::RecvTimeoutError::Disconnected,
        }
    };
    out.sort_by(|a: &(String, f32, f32), b| a.0.cmp(&b.0));
    (out, whole)
}

pub fn address() -> Option<String> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("9.9.9.9:53").ok()?;
    s.local_addr().ok().map(|a| a.ip().to_string()).filter(|a| a != "0.0.0.0")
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

pub fn saving() -> bool {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s) }.is_ok() && s.SystemStatusFlag == 1
}

pub fn on_battery() -> bool {
    battery().is_some_and(|b| !b.charging)
}

#[derive(Default)]
struct Cards {
    read: Option<std::time::Instant>,
    list: Vec<(LUID, Vec<i64>)>,
}

fn cards() -> Vec<LUID> {
    let mut found = [D3DKMT_ADAPTERINFO::default(); 16];
    let mut all = D3DKMT_ENUMADAPTERS2 { NumAdapters: found.len() as u32, pAdapters: found.as_mut_ptr() };
    if unsafe { D3DKMTEnumAdapters2(&mut all) }.is_err() {
        return Vec::new();
    }
    let list = &found[..(all.NumAdapters as usize).min(found.len())];
    for a in list {
        let _ = unsafe { D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: a.hAdapter }) };
    }
    list.iter().map(|a| a.AdapterLuid).collect()
}

fn engines(card: LUID) -> Vec<i64> {
    let ask = |kind: D3DKMT_QUERYSTATISTICS_TYPE, node: u32| {
        let mut q = D3DKMT_QUERYSTATISTICS { Type: kind, AdapterLuid: card, ..Default::default() };
        q.Anonymous.QueryNode = D3DKMT_QUERYSTATISTICS_QUERY_NODE { NodeId: node };
        unsafe { D3DKMTQueryStatistics(&raw mut q) }.is_ok().then_some(q)
    };
    let Some(whole) = ask(D3DKMT_QUERYSTATISTICS_ADAPTER, 0) else { return Vec::new() };
    let nodes = unsafe { whole.QueryResult.AdapterInformation.NodeCount }.min(64);
    (0..nodes).map(|n| ask(D3DKMT_QUERYSTATISTICS_NODE, n).map_or(0, |q| unsafe { q.QueryResult.NodeInformation.GlobalInformation.RunningTime })).collect()
}

pub fn gpu() -> f32 {
    thread_local!(static CARDS: RefCell<Cards> = RefCell::default());
    CARDS.with_borrow_mut(|c| {
        let now = std::time::Instant::now();
        let spent = c.read.replace(now).map_or(0.0, |t| now.duration_since(t).as_secs_f64() * 1e7);
        if c.list.is_empty() || spent > 6e8 {
            c.list = cards().into_iter().map(|l| (l, engines(l))).collect();
            return 0.0;
        }
        let mut most = 0.0f64;
        for (card, last) in &mut c.list {
            let fresh = engines(*card);
            if fresh.len() == last.len() && spent > 0.0 {
                most = fresh.iter().zip(last.iter()).map(|(a, b)| (a - b) as f64 / spent).fold(most, f64::max);
            }
            *last = fresh;
        }
        most.clamp(0.0, 1.0) as f32
    })
}

pub fn gpu_heat() -> Option<f32> {
    let read = |card: LUID| unsafe {
        let mut open = D3DKMT_OPENADAPTERFROMLUID { AdapterLuid: card, hAdapter: 0 };
        D3DKMTOpenAdapterFromLuid(&mut open).ok().ok()?;
        let mut data = D3DKMT_ADAPTER_PERFDATA::default();
        let mut q = D3DKMT_QUERYADAPTERINFO { hAdapter: open.hAdapter, Type: KMTQAITYPE_ADAPTERPERFDATA, pPrivateDriverData: (&raw mut data).cast(), PrivateDriverDataSize: size_of::<D3DKMT_ADAPTER_PERFDATA>() as u32 };
        let good = D3DKMTQueryAdapterInfo(&mut q).is_ok();
        let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: open.hAdapter });
        (good && (1..1500).contains(&data.Temperature)).then_some(data.Temperature as f32 / 10.0)
    };
    cards().into_iter().filter_map(read).reduce(f32::max)
}

pub type Busy = [Vec<(String, f32)>; 2];

fn app_name(exe: &str) -> Option<String> {
    let name = exe.strip_suffix(".exe").or(exe.strip_suffix(".EXE")).unwrap_or(exe);
    let known = match name.to_ascii_lowercase().as_str() {
        "" | "system" | "registry" | "memory compression" | "secure system" => return None,
        "svchost" => "Windows services",
        "dwm" => "Windows effects",
        "explorer" => "File Explorer",
        "msedge" => "Edge",
        "msedgewebview2" => "Web views",
        "code" => "VS Code",
        "msmpeng" => "Windows Security",
        "steamwebhelper" => "Steam",
        "searchhost" | "searchindexer" => "Windows Search",
        "luxury" => "Luxury UI",
        _ => {
            let mut c = name.chars();
            return c.next().map(|f| f.to_uppercase().chain(c).collect());
        }
    };
    Some(known.into())
}

pub fn busy() -> Busy {
    #[link(name = "ntdll", kind = "raw-dylib")]
    unsafe extern "system" {
        fn NtQuerySystemInformation(class: u32, to: *mut u8, size: u32, needed: *mut u32) -> i32;
    }
    thread_local!(static SPENT: RefCell<(u64, Vec<(u32, u64)>)> = const { RefCell::new((0, Vec::new())) });
    let mut buf: Vec<u64> = Vec::new();
    let mut needed = 640 << 10;
    for _ in 0..4 {
        buf = vec![0; (needed as usize + (64 << 10)).div_ceil(8)];
        let size = (buf.len() * 8) as u32;
        match unsafe { NtQuerySystemInformation(5, buf.as_mut_ptr().cast(), size, &mut needed) } {
            0 => break,
            _ => buf.clear(),
        }
    }
    let base = buf.as_ptr().cast::<u8>();
    let end = buf.len() * 8;
    let now = unsafe { GetTickCount64() };
    let (then, last) = SPENT.take();
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f32;
    let whole = now.saturating_sub(then) as f32 * 10_000.0 * cores;
    let (mut seen, mut all): (Vec<(u32, u64)>, Vec<(String, f32, f32)>) = (Vec::new(), Vec::new());
    let mut at = 0usize;
    while at + 96 <= end {
        let long = |o: usize| unsafe { base.add(at + o).cast::<u64>().read_unaligned() };
        let (next, memory, spent, pid) = (long(0) as u32, long(8), long(40) + long(48), long(80) as u32);
        let (bytes, chars) = (long(56) as u16 as usize, long(64) as usize);
        let inside = chars >= base as usize && chars + bytes <= base as usize + end;
        if pid != 0 && inside && chars.is_multiple_of(2) {
            let exe = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(chars as *const u16, bytes / 2) });
            let before = last.iter().find(|l| l.0 == pid).map_or(spent, |l| l.1);
            seen.push((pid, spent));
            if let Some(name) = app_name(&exe) {
                let load = if then == 0 || whole <= 0.0 { 0.0 } else { spent.saturating_sub(before) as f32 / whole };
                let memory = memory as f32 / (1 << 20) as f32;
                match all.iter_mut().find(|a| a.0 == name) {
                    Some(a) => (a.1, a.2) = (a.1 + memory, a.2 + load),
                    None => all.push((name, memory, load)),
                }
            }
        }
        if next == 0 {
            break;
        }
        at += next as usize;
    }
    SPENT.set((now, seen));
    let mut top = |by: fn(&(String, f32, f32)) -> f32| {
        all.sort_by(|a, b| by(b).total_cmp(&by(a)));
        all.iter().take(8).map(|a| (a.0.clone(), by(a))).collect()
    };
    [top(|a| a.1), top(|a| a.2)]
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_busiest_apps_come_first() {
        let [memory, _] = busy();
        assert!(!memory.is_empty() && memory.len() <= 8);
        assert!(memory.windows(2).all(|w| w[0].1 >= w[1].1) && memory[0].1 > 1.0 && memory[0].1 < 4e6);
        std::thread::sleep(std::time::Duration::from_millis(60));
        let [_, load] = busy();
        assert!(load.iter().all(|a| (0.0..=1.5).contains(&a.1)), "{load:?}");
    }

    #[test]
    fn the_graphics_card_answers() {
        gpu();
        std::thread::sleep(std::time::Duration::from_millis(80));
        assert!((0.0..=1.0).contains(&gpu()));
        assert!(gpu_heat().is_none_or(|h| (1.0..150.0).contains(&h)));
        println!("cards {}, load {}, heat {:?}", cards().len(), gpu(), gpu_heat());
    }

    #[test]
    fn apps_have_readable_names() {
        assert_eq!(app_name("chrome.exe").as_deref(), Some("Chrome"));
        assert_eq!(app_name("svchost.exe").as_deref(), Some("Windows services"));
        assert_eq!(app_name("Registry"), None);
    }
}
