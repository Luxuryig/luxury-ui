use super::registry;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

fn list() -> Option<HWND> {
    unsafe {
        let direct = FindWindowW(w!("Progman"), PCWSTR::null()).ok().and_then(|p| FindWindowExW(Some(p), None, w!("SHELLDLL_DefView"), PCWSTR::null()).ok());
        let view = direct.or_else(|| {
            let mut after = None;
            while let Ok(h) = FindWindowExW(None, after, w!("WorkerW"), PCWSTR::null()) {
                if let Ok(v) = FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), PCWSTR::null()) {
                    return Some(v);
                }
                after = Some(h);
            }
            None
        })?;
        FindWindowExW(Some(view), None, w!("SysListView32"), PCWSTR::null()).ok()
    }
}

fn hidden_by_user() -> bool {
    registry::get_u32(registry::USER, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "HideIcons") == Some(1)
}

pub fn show(on: bool) {
    if on && hidden_by_user() {
        return;
    }
    if let Some(h) = list() {
        unsafe {
            if on || IsWindowVisible(h).as_bool() {
                let _ = ShowWindowAsync(h, if on { SW_SHOWNA } else { SW_HIDE });
            }
        }
    }
}
