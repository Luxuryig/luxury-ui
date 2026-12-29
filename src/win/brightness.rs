use std::sync::Mutex;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFOEXW};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::IO::DeviceIoControl;
use windows::core::w;

const QUERY_PANEL: u32 = 0x23_0498;
const SET_PANEL: u32 = 0x23_049C;
const ON_BATTERY: u8 = 2;
const BOTH_POWER_STATES: u8 = 3;

static WAITING: Mutex<(bool, Option<(isize, f32)>)> = Mutex::new((false, None));

fn on_monitor<T>(monitor: isize, f: impl Fn(HANDLE) -> Option<T>) -> Option<T> {
    let monitor = HMONITOR(monitor as _);
    let mut n = 0;
    unsafe {
        GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &mut n).ok()?;
        let mut list = vec![PHYSICAL_MONITOR::default(); n as usize];
        GetPhysicalMonitorsFromHMONITOR(monitor, &mut list).ok()?;
        let out = list.iter().find_map(|m| f(m.hPhysicalMonitor));
        let _ = DestroyPhysicalMonitors(&list);
        out
    }
}

fn range(h: HANDLE) -> Option<(u32, u32, u32)> {
    let (mut low, mut now, mut high) = (0, 0, 0);
    (unsafe { GetMonitorBrightness(h, &mut low, &mut now, &mut high) } != 0 && high > low).then_some((low, now, high))
}

fn built_in(monitor: isize) -> bool {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    unsafe {
        let (mut paths, mut modes) = (0, 0);
        if !GetMonitorInfoW(HMONITOR(monitor as _), &mut info.monitorInfo).as_bool() || GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths, &mut modes) != ERROR_SUCCESS {
            return false;
        }
        let mut list = vec![DISPLAYCONFIG_PATH_INFO::default(); paths as usize];
        let mut rest = vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize];
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut paths, list.as_mut_ptr(), &mut modes, rest.as_mut_ptr(), None) != ERROR_SUCCESS {
            return false;
        }
        list.iter().take(paths as usize).any(|p| {
            let mut name = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            name.header = DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, size: size_of_val(&name) as u32, adapterId: p.sourceInfo.adapterId, id: p.sourceInfo.id };
            let inside = [DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED];
            inside.contains(&p.targetInfo.outputTechnology) && DisplayConfigGetDeviceInfo(&mut name.header) == 0 && name.viewGdiDeviceName == info.szDevice
        })
    }
}

fn on_panel<T>(f: impl Fn(HANDLE) -> Option<T>) -> Option<T> {
    unsafe {
        let h = CreateFileW(w!(r"\\.\LCD"), FILE_GENERIC_READ.0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).ok()?;
        let out = f(h);
        let _ = CloseHandle(h);
        out
    }
}

pub fn read(monitor: isize) -> Option<f32> {
    let outside = on_monitor(monitor, range).map(|(low, now, high)| now.saturating_sub(low) as f32 / (high - low) as f32);
    outside.or_else(|| {
        if !built_in(monitor) {
            return None;
        }
        on_panel(|h| {
            let mut level = [0u8; 3];
            let mut n = 0;
            unsafe { DeviceIoControl(h, QUERY_PANEL, None, 0, Some(level.as_mut_ptr() as _), 3, Some(&mut n), None) }.ok()?;
            (n == 3).then(|| level[if level[0] == ON_BATTERY { 2 } else { 1 }].min(100) as f32 / 100.0)
        })
    })
}

fn write(monitor: isize, v: f32) {
    let outside = on_monitor(monitor, |h| {
        let (low, _, high) = range(h)?;
        let level = low + ((high - low) as f32 * v).round() as u32;
        (unsafe { SetMonitorBrightness(h, level) } != 0).then_some(())
    });
    if outside.is_none() && built_in(monitor) {
        let percent = (v * 100.0).round() as u8;
        let level = [BOTH_POWER_STATES, percent, percent];
        on_panel(|h| unsafe { DeviceIoControl(h, SET_PANEL, Some(level.as_ptr() as _), 3, None, 0, None, None) }.ok());
    }
}

pub fn set(monitor: isize, v: f32) {
    let Ok(mut w) = WAITING.lock() else { return };
    w.1 = Some((monitor, v));
    if std::mem::replace(&mut w.0, true) {
        return;
    }
    drop(w);
    super::thread("brightness", || {
        loop {
            let Ok(mut w) = WAITING.lock() else { return };
            let Some((monitor, v)) = w.1.take() else {
                w.0 = false;
                return;
            };
            drop(w);
            write(monitor, v);
        }
    });
}
