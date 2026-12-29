use super::monitor::Monitor;
use super::safety;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::UI::Shell::{ABM_GETSTATE, ABM_REMOVE, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA, SHAppBarMessage};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

pub fn windows() -> Vec<HWND> {
    let mut list = Vec::new();
    unsafe {
        list.extend(FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()));
        let mut after = None;
        while let Ok(h) = FindWindowExW(None, after, w!("Shell_SecondaryTrayWnd"), PCWSTR::null()) {
            list.push(h);
            after = Some(h);
        }
    }
    list
}

fn data() -> Option<APPBARDATA> {
    let hwnd = unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) }.ok()?;
    Some(APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: hwnd, ..Default::default() })
}

fn state() -> Option<u32> {
    let mut d = data()?;
    Some(unsafe { SHAppBarMessage(ABM_GETSTATE, &mut d) } as u32)
}

fn set_state(v: u32) {
    if let Some(mut d) = data() {
        d.lParam = LPARAM(v as isize);
        unsafe { SHAppBarMessage(ABM_SETSTATE, &mut d) };
    }
}

pub fn hide() -> bool {
    let Some(now) = state() else { return false };
    if !safety::record(|j| _ = j.taskbar.get_or_insert(now)) {
        return false;
    }
    if now & ABS_AUTOHIDE == 0 {
        set_state(now | ABS_AUTOHIDE);
    }
    conceal();
    true
}

pub fn conceal() {
    for h in windows() {
        unsafe {
            let _ = ShowWindowAsync(h, SW_HIDE);
        }
    }
}

pub fn on_show() -> bool {
    windows().into_iter().any(|h| unsafe { IsWindowVisible(h).as_bool() })
}

pub fn reveal() {
    for h in windows() {
        unsafe {
            let _ = ShowWindowAsync(h, SW_SHOWNA);
            let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }
}

pub fn forget_bar(h: isize) {
    let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: HWND(h as _), ..Default::default() };
    unsafe { SHAppBarMessage(ABM_REMOVE, &mut d) };
}

pub fn show(original: Option<u32>) -> bool {
    let bars = windows();
    if bars.is_empty() {
        return false;
    }
    for h in bars {
        unsafe {
            let _ = ShowWindowAsync(h, SW_SHOWNA);
        }
    }
    if let Some(s) = original
        && state() != Some(s)
    {
        set_state(s);
        return state() == Some(s);
    }
    true
}

pub fn usable(m: &Monitor) -> RECT {
    let mut b = m.bounds;
    if state().is_some_and(|s| s & ABS_AUTOHIDE != 0) {
        return b;
    }
    for h in windows() {
        let mut t = RECT::default();
        if unsafe { !IsWindowVisible(h).as_bool() || GetWindowRect(h, &mut t).is_err() } {
            continue;
        }
        let (cx, cy) = ((t.left + t.right) / 2, (t.top + t.bottom) / 2);
        if cx < b.left || cx >= b.right || cy < b.top || cy >= b.bottom {
            continue;
        }
        if t.right - t.left >= t.bottom - t.top {
            if t.top > (b.top + b.bottom) / 2 { b.bottom = t.top } else { b.top = t.bottom }
        } else if t.left > (b.left + b.right) / 2 {
            b.right = t.left
        } else {
            b.left = t.right
        }
    }
    b
}
