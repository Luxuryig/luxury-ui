use crate::events::{self, Button, Event, Mods};
use crate::win::ipc::Verb;
use crate::win::{from_wide, safety};
use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{BLACK_BRUSH, BeginPaint, EndPaint, FillRect, GetMonitorInfoW, GetStockObject, HBRUSH, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, PAINTSTRUCT, ValidateRect};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{DragFinish, DragQueryFileW, DragQueryPoint, HDROP};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

pub const BOTTOM: isize = 1;
pub const PASSIVE: isize = 2;
pub const HOST: isize = 4;
pub const APP: isize = 8;
pub const SHEET: isize = 16;

pub const SURFACE_CLASS: PCWSTR = w!("LuxurySurface");
pub const STUDIO_CLASS: PCWSTR = w!("LuxuryStudio");

static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static SHELL_HOOK: AtomicU32 = AtomicU32::new(0);
const CALLS: usize = 0x8006;

thread_local! {
    static CURSOR: Cell<PCWSTR> = const { Cell::new(IDC_ARROW) };
    static TRACKED: Cell<isize> = const { Cell::new(0) };
    static LETTING_GO: Cell<bool> = const { Cell::new(false) };
    static HIGH: Cell<u16> = const { Cell::new(0) };
    static MIN_SIZE: Cell<(i32, i32)> = const { Cell::new((0, 0)) };
    static LIFTED: Cell<bool> = const { Cell::new(false) };
    static ALT_SPACE: Cell<bool> = const { Cell::new(false) };
    static ATE_SPACE: Cell<bool> = const { Cell::new(false) };
}

pub fn pressing() -> bool {
    [VK_LBUTTON, VK_RBUTTON].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0)
}

pub fn held_now(vk: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(vk.0 as i32) < 0 }
}

pub fn lift(on: bool) {
    LIFTED.set(on);
}

pub fn take_alt_space(on: bool) {
    ALT_SPACE.set(on);
}

fn smallest(h: HWND) -> POINT {
    let (w, t) = MIN_SIZE.get();
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe {
        let k = GetDpiForWindow(h).max(96) as i32;
        let (mut x, mut y) = (w * k / 96, t * k / 96);
        if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut info).as_bool() {
            x = x.min(info.rcWork.right - info.rcWork.left);
            y = y.min(info.rcWork.bottom - info.rcWork.top);
        }
        POINT { x, y }
    }
}

pub fn release_mouse() {
    LETTING_GO.set(true);
    unsafe {
        let _ = ReleaseCapture();
    }
    LETTING_GO.set(false);
}

pub fn set_cursor(c: PCWSTR) {
    if CURSOR.replace(c) != c {
        unsafe {
            SetCursor(LoadCursorW(None, c).ok());
        }
    }
}

pub fn set_min_size(w: i32, h: i32) {
    MIN_SIZE.set((w, h));
}

fn mods() -> Mods {
    Mods { ctrl: key_down(VK_CONTROL), shift: key_down(VK_SHIFT), alt: key_down(VK_MENU) }
}

fn point(l: LPARAM) -> (i32, i32) {
    ((l.0 & 0xFFFF) as i16 as i32, (l.0 >> 16 & 0xFFFF) as i16 as i32)
}

fn track(h: HWND) {
    let id = h.0 as isize;
    if TRACKED.replace(id) != id {
        let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
        unsafe {
            let _ = TrackMouseEvent(&mut t);
        }
    }
}

unsafe extern "system" fn wndproc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let id = h.0 as isize;
    let flags = unsafe { GetWindowLongPtrW(h, GWLP_USERDATA) };
    let button = |b: Button, down: bool| {
        let (x, y) = point(l);
        events::push(if down { Event::Down(id, b, x, y) } else { Event::Up(id, b, x, y) });
        LRESULT(0)
    };
    match msg {
        WM_MOUSEMOVE => {
            track(h);
            let (x, y) = point(l);
            events::push(Event::Move(id, x, y));
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            TRACKED.set(0);
            events::push(Event::Leave(id));
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => return button(Button::Left, true),
        WM_LBUTTONUP => return button(Button::Left, false),
        WM_RBUTTONDOWN => return button(Button::Right, true),
        WM_RBUTTONUP => return button(Button::Right, false),
        WM_MBUTTONUP => return button(Button::Middle, false),
        WM_LBUTTONDBLCLK => {
            let (x, y) = point(l);
            events::push(Event::Down(id, Button::Left, x, y));
            events::push(Event::Double(id, x, y));
            return LRESULT(0);
        }
        WM_MOUSEWHEEL => {
            events::push(Event::Wheel(id, (w.0 >> 16 & 0xFFFF) as i16 as f32 / 120.0));
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            events::push(Event::Key(id, w.0 as u16, mods()));
            return LRESULT(0);
        }
        WM_SYSCOMMAND if flags & APP != 0 && w.0 as u32 & 0xFFF0 == SC_KEYMENU && l.0 != ' ' as isize => return LRESULT(0),
        WM_CAPTURECHANGED if !LETTING_GO.get() => events::push(Event::Up(id, Button::Left, -1, -1)),
        WM_SYSKEYDOWN if flags & APP != 0 && w.0 as u16 == VK_SPACE.0 && ALT_SPACE.get() => {
            ATE_SPACE.set(true);
            events::push(Event::Key(id, w.0 as u16, mods()));
            return LRESULT(0);
        }
        WM_SYSCHAR if w.0 == ' ' as usize && ATE_SPACE.replace(false) => return LRESULT(0),
        WM_SYSKEYDOWN if flags & HOST == 0 && !matches!(VIRTUAL_KEY(w.0 as u16), VK_F4 | VK_SPACE) => {
            events::push(Event::Key(id, w.0 as u16, mods()));
            return LRESULT(0);
        }
        WM_CHAR => {
            let unit = w.0 as u16;
            let high = HIGH.replace(if unit & 0xFC00 == 0xD800 { unit } else { 0 });
            let c = char::decode_utf16([high, unit].into_iter().skip((high == 0) as usize)).next().and_then(Result::ok);
            if let Some(c) = c.filter(|c| !c.is_control()) {
                events::push(Event::Char(id, c));
            }
            return LRESULT(0);
        }
        WM_DROPFILES => {
            let drop = HDROP(w.0 as _);
            let mut at = POINT::default();
            let files = unsafe {
                let _ = DragQueryPoint(drop, &mut at);
                let n = DragQueryFileW(drop, u32::MAX, None);
                let list = (0..n)
                    .map(|i| {
                        let mut b = vec![0u16; DragQueryFileW(drop, i, None) as usize + 1];
                        DragQueryFileW(drop, i, Some(&mut b));
                        from_wide(&b)
                    })
                    .collect();
                DragFinish(drop);
                list
            };
            events::push(Event::Drop(id, files, (at.x, at.y)));
            return LRESULT(0);
        }
        WM_SETCURSOR if l.0 & 0xFFFF == HTCLIENT as isize => unsafe {
            SetCursor(LoadCursorW(None, CURSOR.get()).ok());
            return LRESULT(1);
        },
        WM_MOUSEACTIVATE if flags & PASSIVE != 0 => return LRESULT(MA_NOACTIVATE as isize),
        WM_WINDOWPOSCHANGING if flags & BOTTOM != 0 && !LIFTED.get() => unsafe {
            let p = &mut *(l.0 as *mut WINDOWPOS);
            p.hwndInsertAfter = HWND_BOTTOM;
            p.flags &= !SWP_NOZORDER;
        },
        WM_GETMINMAXINFO if flags & APP != 0 => unsafe {
            (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = smallest(h);
            return LRESULT(0);
        },
        WM_ACTIVATE => events::push(Event::Active(id, w.0 & 0xFFFF != 0)),
        WM_SIZE => {
            let (x, y) = point(l);
            events::push(Event::Size(id, x, y));
        }
        WM_PAINT if flags & SHEET != 0 => {
            unsafe {
                let mut p = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut p);
                let _ = FillRect(dc, &p.rcPaint, HBRUSH(GetStockObject(BLACK_BRUSH).0));
                let _ = EndPaint(h, &p);
            }
            return LRESULT(0);
        }
        WM_PAINT => {
            unsafe {
                let _ = ValidateRect(Some(h), None);
            }
            events::push(Event::Paint(id));
            return LRESULT(0);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_CLOSE => {
            events::push(Event::Close(id));
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            if flags & APP != 0 {
                unsafe {
                    let r = &*(l.0 as *const RECT);
                    let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                }
            }
            events::push(Event::Dpi(id));
            return LRESULT(0);
        }
        WM_HOTKEY => {
            events::push(Event::Hotkey(w.0 as i32));
            return LRESULT(0);
        }
        WM_COPYDATA if flags & (HOST | APP) != 0 => unsafe {
            let c = &*(l.0 as *const COPYDATASTRUCT);
            if c.cbData > 4 << 20 || (c.lpData.is_null() && c.cbData > 0) {
                return LRESULT(0);
            }
            let body = if c.cbData == 0 { &[][..] } else { std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize) };
            let Some(verb) = Verb::from(c.dwData) else { return LRESULT(0) };
            events::push(Event::Command(verb, String::from_utf8_lossy(body).into_owned()));
            return LRESULT(1);
        },
        WM_DISPLAYCHANGE => events::push(Event::Display),
        WM_SETTINGCHANGE if w.0 as u32 == SPI_SETWORKAREA.0 => events::push(Event::WorkArea),
        WM_SETTINGCHANGE if w.0 as u32 == SPI_SETDESKWALLPAPER.0 => events::push(Event::Paper),
        WM_SETTINGCHANGE if w.0 as u32 == SPI_SETCLIENTAREAANIMATION.0 => events::push(Event::Motion),
        WM_CLIPBOARDUPDATE => events::push(Event::Copied),
        WM_TIMECHANGE => events::push(Event::Clock),
        WM_POWERBROADCAST if w.0 as u32 == PBT_APMRESUMEAUTOMATIC => events::push(Event::Resume),
        WM_POWERBROADCAST if w.0 as u32 == PBT_APMPOWERSTATUSCHANGE => events::push(Event::Power),
        WM_ENDSESSION if flags & HOST != 0 && w.0 != 0 => {
            safety::leave(l.0 as u32 & ENDSESSION_CLOSEAPP != 0)
        }
        _ if msg != 0 && msg == TASKBAR_CREATED.load(Relaxed) => events::push(Event::TaskbarCreated),
        _ if w.0 == CALLS && msg != 0 && msg == SHELL_HOOK.load(Relaxed) => events::push(Event::Window(crate::events::WinChange::Calls, l.0)),
        _ => {}
    }
    unsafe { DefWindowProcW(h, msg, w, l) }
}

pub fn instance() -> HINSTANCE {
    unsafe { GetModuleHandleW(None).map(|m| m.into()).unwrap_or_default() }
}

pub fn register(class: PCWSTR) {
    unsafe {
        TASKBAR_CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")), Relaxed);
        let c = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(wndproc),
            hInstance: instance(),
            lpszClassName: class,
            hIcon: LoadIconW(Some(instance()), PCWSTR(1 as _)).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassExW(&c);
    }
}

pub fn hear_calls(h: HWND) {
    unsafe {
        SHELL_HOOK.store(RegisterWindowMessageW(w!("SHELLHOOK")), Relaxed);
        let _ = RegisterShellHookWindow(h);
    }
}

pub fn create(class: PCWSTR, title: &str, ex: WINDOW_EX_STYLE, style: WINDOW_STYLE, r: RECT, flags: isize) -> windows::core::Result<HWND> {
    unsafe {
        let h = CreateWindowExW(ex, class, &HSTRING::from(title), style, r.left, r.top, r.right - r.left, r.bottom - r.top, None, None, Some(instance()), None)?;
        SetWindowLongPtrW(h, GWLP_USERDATA, flags);
        Ok(h)
    }
}

pub fn see_through(h: HWND, on: bool) {
    unsafe {
        let old = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let bit = WS_EX_TRANSPARENT.0 as isize;
        let new = if on { old | bit } else { old & !bit };
        if new != old {
            SetWindowLongPtrW(h, GWL_EXSTYLE, new);
        }
    }
}

pub fn create_sheet(ex: WINDOW_EX_STYLE, at: RECT) -> windows::core::Result<HWND> {
    let h = create(SURFACE_CLASS, "", WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | ex, WS_POPUP, at, PASSIVE | SHEET)?;
    unsafe {
        let _ = SetPropW(h, w!("NonRudeHWND"), Some(HANDLE(1 as _)));
    }
    Ok(h)
}

pub fn create_layered(title: &str, topmost: bool, flags: isize) -> windows::core::Result<HWND> {
    let mut ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW;
    if flags & PASSIVE != 0 {
        ex |= WS_EX_NOACTIVATE;
    }
    if topmost {
        ex |= WS_EX_TOPMOST;
    }
    create(SURFACE_CLASS, title, ex, WS_POPUP, RECT::default(), flags)
}

pub fn find(class: &str) -> Option<HWND> {
    unsafe { FindWindowW(&HSTRING::from(class), PCWSTR::null()).ok() }
}

pub fn destroy(h: HWND) {
    if TRACKED.get() == h.0 as isize {
        TRACKED.set(0);
    }
    unsafe {
        let _ = DestroyWindow(h);
    }
}

pub fn pump() -> bool {
    let mut m = MSG::default();
    unsafe {
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
            if m.message == WM_QUIT {
                return false;
            }
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
    true
}

pub fn wait(until: Option<Instant>) {
    wait_with(until, None);
}

pub fn wait_with(until: Option<Instant>, also: Option<HANDLE>) {
    let ms = until.map_or(INFINITE_WAIT, |t| {
        let d = t.saturating_duration_since(Instant::now());
        (d.as_micros().div_ceil(1000) as u32).min(60 * 60 * 1000)
    });
    if ms > 0 {
        unsafe {
            MsgWaitForMultipleObjectsEx(also.as_ref().map(std::slice::from_ref), ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
    }
}

const INFINITE_WAIT: u32 = u32::MAX;

pub fn key_down(vk: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(vk.0 as i32) < 0 }
}

pub fn cursor_pos() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}
