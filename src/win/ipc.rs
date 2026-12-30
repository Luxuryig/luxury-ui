use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

pub const HOST_CLASS: PCWSTR = w!("LuxuryShellHost");
pub const GUARD_CLASS: PCWSTR = w!("LuxuryGuard");

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Verb {
    Apply = 1,
    Reload = 2,
    Stop = 3,
    Icons = 4,
    Standby = 5,
    Seek = 6,
}

impl Verb {
    pub fn from(v: usize) -> Option<Self> {
        [Verb::Apply, Verb::Reload, Verb::Stop, Verb::Icons, Verb::Standby, Verb::Seek].into_iter().find(|x| *x as usize == v)
    }
}

pub fn host() -> Option<HWND> {
    unsafe { FindWindowW(HOST_CLASS, PCWSTR::null()).ok() }
}

pub fn guard() -> Option<HWND> {
    unsafe { FindWindowW(GUARD_CLASS, PCWSTR::null()).ok() }
}

pub fn stop() -> bool {
    let guard = guard().is_some_and(|h| post(h, Verb::Stop, ""));
    send(Verb::Stop, "") || guard
}

pub fn send(verb: Verb, body: &str) -> bool {
    host().is_some_and(|h| post(h, verb, body))
}

pub fn post(h: HWND, verb: Verb, body: &str) -> bool {
    let data = COPYDATASTRUCT { dwData: verb as usize, cbData: body.len() as u32, lpData: body.as_ptr() as _ };
    let mut reply = 0usize;
    let ok = unsafe { SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&data as *const _ as isize), SMTO_ABORTIFHUNG, 2000, Some(&mut reply)) };
    ok.0 != 0 && reply == 1
}

pub fn alive() -> bool {
    host().is_some_and(|h| unsafe { SendMessageTimeoutW(h, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 3000, None).0 != 0 })
}
