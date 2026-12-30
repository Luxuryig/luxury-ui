use windows::Win32::System::Power::{CallNtPowerInformation, SystemExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, GetPwrCapabilities, SYSTEM_POWER_CAPABILITIES, SetSuspendState, SetThreadExecutionState};
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Power {
    Lock,
    Sleep,
    Hibernate,
    SignOut,
    Restart,
    ShutDown,
}

fn shutdown(args: &[&str]) {
    use std::os::windows::process::CommandExt;
    let own = std::env::var_os("SystemRoot").map_or_else(|| r"C:\Windows".into(), std::path::PathBuf::from).join(r"System32\shutdown.exe");
    let r = std::process::Command::new(own).args(args).creation_flags(0x0800_0000).spawn();
    if let Err(e) = r {
        crate::store::log("power", e);
    }
}

impl Power {
    pub fn run(self) {
        match self {
            Power::Lock => unsafe {
                let _ = LockWorkStation();
            },
            Power::Sleep => super::thread("sleep", || unsafe {
                let _ = SetSuspendState(false, false, false);
            }),
            Power::Hibernate => super::thread("hibernate", || unsafe {
                let _ = SetSuspendState(true, false, false);
            }),
            Power::SignOut => shutdown(&["/l"]),
            Power::Restart => shutdown(&["/r", "/t", "0"]),
            Power::ShutDown => shutdown(&["/s", "/t", "0"]),
        }
    }
}

pub fn may_hibernate() -> bool {
    let mut can = SYSTEM_POWER_CAPABILITIES::default();
    unsafe { GetPwrCapabilities(&mut can) && can.SystemS4 && can.HiberFilePresent }
}

pub fn idle() -> std::time::Duration {
    let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, ..Default::default() };
    let ms = unsafe { if GetLastInputInfo(&mut last).as_bool() { GetTickCount().wrapping_sub(last.dwTime) } else { 0 } };
    std::time::Duration::from_millis(ms as u64)
}

pub fn screen_in_use() -> bool {
    let mut state = 0u32;
    let read = unsafe { CallNtPowerInformation(SystemExecutionState, None, 0, Some(&mut state as *mut u32 as _), size_of::<u32>() as u32) };
    read.is_err() || state & ES_DISPLAY_REQUIRED.0 != 0
}

pub fn stay_awake(on: bool) {
    let mut state = ES_CONTINUOUS;
    if on {
        state |= ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED;
    }
    unsafe {
        SetThreadExecutionState(state);
    }
}

pub fn win_key(key: u8) {
    let press = |vk: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } },
    };
    let k = VIRTUAL_KEY(key as u16);
    let keys = [press(VK_LWIN, false), press(k, false), press(k, true), press(VK_LWIN, true)];
    unsafe {
        SendInput(&keys, size_of::<INPUT>() as i32);
    }
}
