use super::from_wide;
use crate::model::Rect;
use windows::Win32::Foundation::{LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use std::sync::atomic::{AtomicU32, Ordering};
use windows::core::BOOL;

static SIZE: AtomicU32 = AtomicU32::new(100);
pub const SIZES: [u32; 7] = [80, 90, 100, 110, 125, 150, 175];

pub fn resize(percent: u32) -> bool {
    let percent = percent.clamp(SIZES[0], SIZES[SIZES.len() - 1]);
    SIZE.swap(percent, Ordering::Relaxed) != percent
}

fn sized(k: f32, percent: u32, (w, h): (f32, f32)) -> f32 {
    let most = (w.max(h) / 1088.0).min(w.min(h) / 680.0).max(k);
    (k * percent as f32 / 100.0).min(most)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    pub handle: isize,
    pub device: String,
    pub primary: bool,
    pub bounds: RECT,
    pub work: RECT,
    pub scale: f32,
}

unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
    unsafe {
        let list = &mut *(out.0 as *mut Vec<Monitor>);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(m, &mut info as *mut _ as *mut MONITORINFO).as_bool() {
            let (mut x, mut y) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            let b = info.monitorInfo.rcMonitor;
            list.push(Monitor {
                handle: m.0 as isize,
                device: from_wide(&info.szDevice),
                primary: info.monitorInfo.dwFlags & 1 != 0,
                bounds: info.monitorInfo.rcMonitor,
                work: info.monitorInfo.rcWork,
                scale: sized(x as f32 / 96.0, SIZE.load(Ordering::Relaxed), ((b.right - b.left) as f32, (b.bottom - b.top) as f32)),
            });
        }
        true.into()
    }
}

pub fn all() -> Vec<Monitor> {
    let mut list: Vec<Monitor> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut list as *mut _ as isize));
    }
    list.sort_by_key(|m| (!m.primary, m.bounds.left));
    list
}

pub fn at(x: i32, y: i32) -> Option<Monitor> {
    let h = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) }.0 as isize;
    let list = all();
    list.iter().find(|m| m.handle == h).or(list.first()).cloned()
}

impl Monitor {
    pub fn matches(&self, target: &str) -> bool {
        match target {
            "all" => true,
            "primary" => self.primary,
            name => self.device == name,
        }
    }
    pub fn size(&self) -> (i32, i32) {
        (self.bounds.right - self.bounds.left, self.bounds.bottom - self.bounds.top)
    }
    pub fn to_dips(&self, r: RECT) -> Rect {
        let k = self.scale;
        Rect::new((r.left - self.bounds.left) as f32 / k, (r.top - self.bounds.top) as f32 / k, (r.right - r.left) as f32 / k, (r.bottom - r.top) as f32 / k)
    }
    pub fn dips(&self) -> Rect {
        let (w, h) = self.size();
        Rect::new(0.0, 0.0, w as f32 / self.scale, h as f32 / self.scale)
    }
    pub fn name(&self) -> String {
        let n = self.device.trim_start_matches(r"\\.\DISPLAY");
        format!("Display {n}")
    }
}

#[cfg(test)]
mod tests {
    use super::sized;

    #[test]
    fn a_big_size_leaves_room_on_a_small_screen() {
        assert_eq!(sized(1.25, 100, (1920.0, 1080.0)), 1.25);
        assert_eq!(sized(1.0, 150, (3840.0, 2160.0)), 1.5);
        assert_eq!(sized(1.0, 80, (1366.0, 768.0)), 0.8);
        assert!(sized(1.0, 175, (1366.0, 768.0)) < 1.2);
        assert_eq!(sized(2.0, 175, (1280.0, 800.0)), 2.0);
    }
}
