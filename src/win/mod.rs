pub mod apps;
pub mod audio;
pub mod borders;
pub mod brightness;
pub mod clipboard;
pub mod bin;
pub mod clock;
pub mod desktops;
pub mod keyboard;
pub mod dialog;
pub mod files;
pub mod hotkey;
pub mod icons;
pub mod install;
pub mod ipc;
pub mod media;
pub mod monitor;
pub mod power;
pub mod registry;
pub mod safety;
pub mod sensors;
pub mod specs;
pub mod surface;
pub mod taskbar;
pub mod tiler;
pub mod update;
pub mod wallpaper;
pub mod weather;
pub mod web;
pub mod windows;

use ::windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoFreeUnusedLibraries, CoInitializeEx, CoUninitialize};
use ::windows::Win32::System::Memory::{HeapOptimizeResources, HeapSetInformation};
use ::windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, WAIT_ABANDONED, WAIT_OBJECT_0};
use ::windows::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
use ::windows::Win32::UI::Shell::ShellExecuteW;
use ::windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use ::windows::core::{HSTRING, PCWSTR, w};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn from_wide(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())])
}

pub fn com() -> bool {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok()
}

pub fn give_back_memory() {
    #[repr(C)]
    struct Request {
        version: u32,
        flags: u32,
    }
    let r = Request { version: 1, flags: 0 };
    unsafe {
        CoFreeUnusedLibraries();
        let _ = HeapSetInformation(None, HeapOptimizeResources, Some(&r as *const Request as _), size_of::<Request>());
    }
}

pub fn only_one(name: PCWSTR) -> bool {
    unsafe {
        let Ok(h) = CreateMutexW(None, true, name) else { return true };
        GetLastError() != ERROR_ALREADY_EXISTS || matches!(WaitForSingleObject(h, 6000), WAIT_OBJECT_0 | WAIT_ABANDONED)
    }
}

pub fn open_settings(page: &str) {
    shell_open(&format!("ms-settings:{page}"));
}

pub fn shell_open(target: &str) {
    shell_do(w!("open"), target);
}

pub fn shell_do(verb: PCWSTR, target: &str) -> bool {
    let r = unsafe { ShellExecuteW(None, verb, &HSTRING::from(target), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    if r.0 as isize <= 32 {
        crate::store::log("open", format!("{target}: code {}", r.0 as isize));
    }
    r.0 as isize > 32 || r.0 as isize == 5
}

pub fn show_code(file: &str) {
    let r = unsafe { ShellExecuteW(None, w!("open"), w!("notepad.exe"), &HSTRING::from(format!("\"{file}\"")), PCWSTR::null(), SW_SHOWNORMAL) };
    if r.0 as isize <= 32 {
        crate::store::log("open", format!("{file}: code {}", r.0 as isize));
    }
}

pub fn spawn_self(arg: Option<&str>) -> std::io::Result<std::process::Child> {
    let mut c = std::process::Command::new(std::env::current_exe()?);
    c.args(arg);
    c.spawn()
}

pub fn thread(name: &str, f: impl FnOnce() + Send + 'static) {
    let r = std::thread::Builder::new().name(name.into()).stack_size(512 * 1024).spawn(move || {
        struct Leave;
        impl Drop for Leave {
            fn drop(&mut self) {
                unsafe { CoUninitialize() }
            }
        }
        let _leave = com().then_some(Leave);
        f();
    });
    if let Err(e) = r {
        crate::store::log("thread", e);
    }
}
