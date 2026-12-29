use super::{from_wide, wide};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::*;
use windows::core::PCWSTR;

pub const USER: HKEY = HKEY_CURRENT_USER;
pub const MACHINE: HKEY = HKEY_LOCAL_MACHINE;

pub fn get_u32(root: HKEY, key: &str, name: &str) -> Option<u32> {
    let (k, n) = (wide(key), wide(name));
    let (mut v, mut size) = (0u32, 4u32);
    let r = unsafe { RegGetValueW(root, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr()), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as _), Some(&mut size)) };
    (r == ERROR_SUCCESS).then_some(v)
}

pub fn get_str(root: HKEY, key: &str, name: &str) -> Option<String> {
    let (k, n) = (wide(key), wide(name));
    let mut buf = [0u16; 512];
    let mut size = size_of_val(&buf) as u32;
    let r = unsafe { RegGetValueW(root, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr()), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as _), Some(&mut size)) };
    (r == ERROR_SUCCESS).then(|| from_wide(&buf))
}

pub fn get_bytes(root: HKEY, key: &str, name: &str) -> Option<Vec<u8>> {
    let (k, n) = (wide(key), wide(name));
    let mut buf = vec![0u8; 16 * 64];
    let mut size = buf.len() as u32;
    let r = unsafe { RegGetValueW(root, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr()), RRF_RT_REG_BINARY, None, Some(buf.as_mut_ptr() as _), Some(&mut size)) };
    buf.truncate(size as usize);
    (r == ERROR_SUCCESS).then_some(buf)
}

pub fn set_u32(key: &str, name: &str, v: u32) {
    let (k, n) = (wide(key), wide(name));
    unsafe {
        let _ = RegSetKeyValueW(USER, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr()), REG_DWORD.0, Some(&v as *const u32 as _), 4);
    }
}

pub fn set_str(key: &str, name: &str, v: &str) {
    let (k, n, v) = (wide(key), wide(name), wide(v));
    unsafe {
        let _ = RegSetKeyValueW(USER, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr()), REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2);
    }
}

pub fn delete(key: &str, name: &str) {
    let (k, n) = (wide(key), wide(name));
    unsafe {
        let _ = RegDeleteKeyValueW(USER, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr()));
    }
}

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

pub fn autostart(on: bool) {
    match std::env::current_exe() {
        Ok(exe) if on => set_str(RUN, "LuxuryUI", &format!("\"{}\" --guard", exe.display())),
        _ => delete(RUN, "LuxuryUI"),
    }
}

const RUN_ONCE: &str = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";

const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

pub fn switch_autostart(on: bool) {
    if on {
        delete(APPROVED, "LuxuryUI");
    }
    autostart(on);
}

pub fn recover_at_login(on: bool) {
    match std::env::current_exe() {
        Ok(exe) if on => set_str(RUN_ONCE, "LuxuryUI", &format!("\"{}\" --recover", exe.display())),
        _ => delete(RUN_ONCE, "LuxuryUI"),
    }
}

pub fn starts_at_login() -> bool {
    let switched_off = get_bytes(USER, APPROVED, "LuxuryUI").and_then(|b| b.first().copied()).is_some_and(|b| b & 1 == 1);
    !switched_off && run_entry().is_some_and(|v| Some(v) == own_command("--guard"))
}

fn run_entry() -> Option<String> {
    get_str(USER, RUN, "LuxuryUI").map(|v| v.to_lowercase())
}

fn own_command(mode: &str) -> Option<String> {
    std::env::current_exe().ok().map(|exe| format!("\"{}\" {mode}", exe.display()).to_lowercase())
}

pub fn follow_moved_folder() {
    if run_entry().is_some_and(|v| Some(v) != own_command("--guard")) {
        autostart(true);
    }
}

pub fn move_autostart(exe: &std::path::Path) {
    if run_entry().is_some() {
        set_str(RUN, "LuxuryUI", &format!("\"{}\" --guard", exe.display()));
    }
}

pub fn forget_startup() {
    delete(APPROVED, "LuxuryUI");
    delete(RUN_ONCE, "LuxuryUI");
}

pub fn delete_tree(key: &str) {
    let k = wide(key);
    unsafe {
        let _ = RegDeleteTreeW(USER, PCWSTR(k.as_ptr()));
    }
}

const THEMES: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

pub fn color_mode() -> (u32, u32) {
    (get_u32(USER, THEMES, "AppsUseLightTheme").unwrap_or(1), get_u32(USER, THEMES, "SystemUsesLightTheme").unwrap_or(1))
}

pub fn write_color_mode(apps: u32, system: u32) -> bool {
    if color_mode() == (apps, system) {
        return false;
    }
    set_u32(THEMES, "AppsUseLightTheme", apps);
    set_u32(THEMES, "SystemUsesLightTheme", system);
    true
}

pub fn announce_color_mode() {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE};
    let name = wide("ImmersiveColorSet");
    unsafe {
        SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(name.as_ptr() as isize), SMTO_ABORTIFHUNG, 200, None);
    }
}
