pub mod apps;
pub mod audio;
pub mod borders;
pub mod brightness;
pub mod clipboard;
pub mod bin;
pub mod clock;
pub mod desktops;
pub mod keyboard;
pub mod devices;
pub mod dialog;
pub mod dropper;
pub mod files;
pub mod games;
pub mod helper;
pub mod hotkey;
pub mod icons;
pub mod install;
pub mod ipc;
pub mod media;
pub mod monitor;
pub mod power;
pub mod rates;
pub mod recent;
pub mod registry;
pub mod safety;
pub mod search;
pub mod sensors;
pub mod specs;
pub mod surface;
pub mod taskbar;
pub mod tiler;
pub mod update;
pub mod wallpaper;
pub mod watched;
pub mod weather;
pub mod web;
pub mod windows;

use ::windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoFreeUnusedLibraries, CoInitializeEx, CoUninitialize};
use ::windows::Win32::System::Memory::{HeapOptimizeResources, HeapSetInformation};
use ::windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, ERROR_CANCELLED, GetLastError, WAIT_ABANDONED, WAIT_OBJECT_0};
use ::windows::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
use ::windows::Win32::UI::Shell::{SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW};
use ::windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use ::windows::core::{HSTRING, PCWSTR, w};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn animates() -> bool {
    use ::windows::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW};
    let mut on = 1i32;
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut i32 as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) }.is_err() || on != 0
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
    start(verb, target, "")
}

pub fn start(verb: PCWSTR, target: &str, with: &str) -> bool {
    let short = std::thread::current().name() != Some("main");
    let (file, with) = (HSTRING::from(target), HSTRING::from(with));
    let mut i = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: if short { SEE_MASK_NOASYNC } else { 0 },
        lpVerb: verb,
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(with.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    let r = unsafe { ShellExecuteExW(&mut i) };
    let stopped = r.as_ref().is_err_and(|e| e.code() == ERROR_CANCELLED.to_hresult());
    if let Err(e) = r.as_ref().map_err(|e| e.to_string()) {
        crate::store::log("open", format!("{target}: {e}"));
    }
    r.is_ok() || stopped
}

pub fn show_code(file: &str) {
    start(w!("open"), "notepad.exe", &format!("\"{file}\""));
}

pub fn spawn_self(args: &[&str]) -> std::io::Result<std::process::Child> {
    let mut c = std::process::Command::new(std::env::current_exe()?);
    c.args(args);
    c.spawn()
}

pub fn thread(name: &str, f: impl FnOnce() + Send + 'static) {
    let r = std::thread::Builder::new().name(name.into()).stack_size(1 << 20).spawn(move || {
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
