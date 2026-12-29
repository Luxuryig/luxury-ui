use super::{safety, windows as wins};
use crate::gfx::Color;
use crate::model::{Corners, System};
use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard, PoisonError};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsWindow};

fn set(h: HWND, attr: DWMWINDOWATTRIBUTE, v: u32) {
    unsafe {
        let _ = DwmSetWindowAttribute(h, attr, &v as *const u32 as _, 4);
    }
}

fn colorref(hex: &str) -> u32 {
    let c = Color::hex(hex);
    let q = |v: f32| (v * 255.0).round() as u32;
    q(c.b) << 16 | q(c.g) << 8 | q(c.r)
}

pub fn wanted(s: &System) -> bool {
    s.borders || s.corners != Corners::Default
}

static PAINTED: Mutex<BTreeSet<isize>> = Mutex::new(BTreeSet::new());

fn painted() -> MutexGuard<'static, BTreeSet<isize>> {
    PAINTED.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn paint(h: HWND, s: &System, active: bool) {
    painted().insert(h.0 as isize);
    let full = wins::fills_a_screen(h);
    if s.borders {
        let color = if active { &s.active_border } else { &s.inactive_border };
        set(h, DWMWA_BORDER_COLOR, if full { DWMWA_COLOR_NONE } else { colorref(color) });
    }
    if s.corners != Corners::Default {
        set(h, DWMWA_WINDOW_CORNER_PREFERENCE, if full { DWMWCP_DONOTROUND.0 as u32 } else { s.corners.index() as u32 });
    }
}

pub fn paint_all(s: &System) {
    safety::record(|j| j.borders = true);
    painted().retain(|h| unsafe { IsWindow(Some(wins::hwnd(*h))) }.as_bool());
    let front = unsafe { GetForegroundWindow() };
    wins::app_windows().into_iter().for_each(|h| paint(h, s, h == front));
}

pub fn reset_all() {
    let mine = std::mem::take(&mut *painted());
    let list = if mine.is_empty() { wins::every() } else { mine.into_iter().map(wins::hwnd).collect() };
    for h in list {
        set(h, DWMWA_BORDER_COLOR, DWMWA_COLOR_DEFAULT);
        set(h, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DEFAULT.0 as u32);
    }
}
