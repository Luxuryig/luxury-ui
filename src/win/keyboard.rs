use super::from_wide;
use windows::Win32::Globalization::{GetLocaleInfoW, LOCALE_SISO639LANGNAME, LOCALE_SISO639LANGNAME2};
use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

pub fn language() -> [String; 2] {
    let layout = unsafe {
        let thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
        GetKeyboardLayout(thread).0 as usize & 0xFFFF
    };
    [LOCALE_SISO639LANGNAME, LOCALE_SISO639LANGNAME2].map(|kind| {
        let mut b = [0u16; 16];
        unsafe {
            GetLocaleInfoW(layout as u32, kind, Some(&mut b));
        }
        from_wide(&b).to_uppercase()
    })
}
