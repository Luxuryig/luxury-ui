use super::from_wide;
use crate::events::{self, Event, WinChange};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::core::{BOOL, GUID, PCWSTR, PWSTR, w};

#[derive(Clone, Debug, PartialEq)]
pub struct Win {
    pub hwnd: isize,
    pub title: String,
    pub app_id: String,
    pub exe: String,
}

pub fn title(h: HWND) -> String {
    let mut b = [0u16; 512];
    let n = unsafe { GetWindowTextW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

pub fn class(h: HWND) -> String {
    let mut b = [0u16; 256];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

pub fn style(h: HWND) -> u32 {
    unsafe { GetWindowLongPtrW(h, GWL_STYLE) as u32 }
}

pub fn is_app(h: HWND) -> bool {
    looks_like_app(h) && !cloaked(h)
}

pub fn elsewhere(h: HWND) -> bool {
    looks_like_app(h) && cloaked(h)
}

fn cloaked(h: HWND) -> bool {
    let mut on = 0u32;
    unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut on as *mut u32 as _, 4) }.is_ok() && on != 0
}

fn looks_like_app(h: HWND) -> bool {
    unsafe {
        if h.is_invalid() || !IsWindowVisible(h).as_bool() {
            return false;
        }
        let ex = WINDOW_EX_STYLE(GetWindowLongPtrW(h, GWL_EXSTYLE) as u32);
        let owned = GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid());
        if !ex.contains(WS_EX_APPWINDOW) && (ex.contains(WS_EX_TOOLWINDOW) || ex.contains(WS_EX_NOACTIVATE) || owned) {
            return false;
        }
        GetWindowTextLengthW(h) > 0 && !matches!(class(h).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Windows.UI.Core.CoreWindow")
    }
}

unsafe extern "system" fn collect(h: HWND, out: LPARAM) -> BOOL {
    if is_app(h) {
        unsafe { (*(out.0 as *mut Vec<HWND>)).push(h) };
    }
    true.into()
}

pub fn app_windows() -> Vec<HWND> {
    let mut list: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut list as *mut _ as isize));
    }
    list
}

unsafe extern "system" fn gather(h: HWND, out: LPARAM) -> BOOL {
    unsafe { (*(out.0 as *mut Vec<HWND>)).push(h) };
    true.into()
}

pub fn every() -> Vec<HWND> {
    let mut list: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(gather), LPARAM(&mut list as *mut _ as isize));
    }
    list
}

pub fn pid(h: HWND) -> u32 {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(h, Some(&mut pid));
    }
    pid
}

pub fn exe_of(h: HWND) -> String {
    exe_by_pid(pid(h))
}

pub fn exe_by_pid(pid: u32) -> String {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(p);
        if ok { from_wide(&b) } else { String::new() }
    }
}

pub fn exe_name(h: HWND) -> String {
    std::path::Path::new(&exe_of(h)).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

const APP_ID: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3), pid: 5 };

fn app_id(h: HWND) -> String {
    unsafe {
        let Ok(store) = SHGetPropertyStoreForWindow::<IPropertyStore>(h) else { return String::new() };
        let Ok(v) = store.GetValue(&APP_ID) else { return String::new() };
        if v.is_empty() {
            return String::new();
        }
        PropVariantToStringAlloc(&v).map_or(String::new(), |p| {
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            s
        })
    }
}

pub fn snapshot() -> Vec<Win> {
    app_windows().into_iter().map(|h| Win { hwnd: h.0 as isize, title: title(h), app_id: app_id(h), exe: exe_of(h) }).collect()
}

pub fn hwnd(v: isize) -> HWND {
    HWND(v as *mut core::ffi::c_void)
}

pub fn take_focus(h: HWND) {
    unsafe {
        let _ = SetForegroundWindow(h);
        let front = GetForegroundWindow();
        if front == h || front.is_invalid() || IsHungAppWindow(front).as_bool() {
            return;
        }
        let (me, other) = (GetCurrentThreadId(), GetWindowThreadProcessId(front, None));
        if AttachThreadInput(me, other, true).as_bool() {
            let _ = SetForegroundWindow(h);
            let _ = AttachThreadInput(me, other, false);
        }
    }
}

pub fn activate(h: HWND) {
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindowAsync(h, SW_RESTORE);
        }
        let _ = SetForegroundWindow(h);
    }
}

pub fn minimize(h: HWND) {
    unsafe {
        let _ = ShowWindowAsync(h, SW_MINIMIZE);
    }
}

pub fn minimized(h: HWND) -> bool {
    unsafe { IsIconic(h).as_bool() }
}

fn movable(h: HWND) -> bool {
    unsafe { SetWindowPos(h, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS) }.is_ok()
}

pub fn clear_away() -> Vec<isize> {
    let list: Vec<HWND> = app_windows().into_iter().filter(|h| !minimized(*h) && movable(*h) && !unsafe { IsHungAppWindow(*h).as_bool() }).collect();
    list.iter().for_each(|h| minimize(*h));
    list.into_iter().map(|h| h.0 as isize).collect()
}

pub fn bring_back(list: Vec<isize>) {
    for h in list.into_iter().rev().map(hwnd) {
        unsafe {
            if IsIconic(h).as_bool() {
                let _ = ShowWindowAsync(h, SW_RESTORE);
            }
        }
    }
}

pub fn is_above(a: HWND, b: HWND) -> bool {
    let mut at = b;
    for _ in 0..4000 {
        match unsafe { GetWindow(at, GW_HWNDPREV) } {
            Ok(h) if h == a => return true,
            Ok(h) => at = h,
            Err(_) => break,
        }
    }
    false
}

pub fn is_desktop(h: HWND) -> bool {
    matches!(class(h).as_str(), "WorkerW" | "Progman")
}

pub fn just_above(h: HWND) -> HWND {
    unsafe { GetWindow(h, GW_HWNDPREV) }.unwrap_or(HWND_TOP)
}

pub fn on_screen(h: HWND) -> bool {
    unsafe { IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() }
}

pub fn in_use(front: HWND) -> Option<HWND> {
    let (owner, top) = unsafe { (GetAncestor(front, GA_ROOTOWNER), GetAncestor(front, GA_ROOT)) };
    if is_app(owner) && on_screen(owner) {
        return Some(owner);
    }
    let own_owner = top != owner && !on_screen(owner) && unsafe { GetWindowLongPtrW(top, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 == 0 && GetWindowTextLengthW(top) > 0 };
    (on_screen(top) && (own_owner || class(top) == "#32770")).then_some(top)
}

pub fn floats(h: HWND) -> bool {
    unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 }
}

pub fn put_behind(h: HWND, after: HWND) {
    unsafe {
        let _ = SetWindowPos(h, Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

pub fn close(h: HWND) {
    unsafe {
        let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

pub fn seen_frame(h: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    unsafe {
        DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut RECT as _, size_of::<RECT>() as u32).or_else(|_| GetWindowRect(h, &mut r)).ok()?;
    }
    Some(r)
}

pub fn still_fills(h: HWND, m: &super::monitor::Monitor) -> bool {
    let here = |w: &HWND| unsafe { MonitorFromWindow(*w, MONITOR_DEFAULTTONEAREST) }.0 as isize == m.handle;
    covers(h, &m.bounds) && app_windows().into_iter().filter(|w| on_screen(*w)).find(here) == Some(h)
}

pub fn covers(h: HWND, b: &RECT) -> bool {
    let mut r = RECT::default();
    let known = unsafe { GetWindowRect(h, &mut r) }.is_ok();
    let fills = known && r.left <= b.left && r.top <= b.top && r.right >= b.right && r.bottom >= b.bottom;
    let whole = || super::monitor::all().iter().any(|m| m.bounds == *b && m.work == m.bounds);
    let framed = style(h) & WS_MAXIMIZE.0 != 0 && (style(h) & WS_CAPTION.0 == WS_CAPTION.0 || (style(h) & WS_THICKFRAME.0 != 0 && fills && whole()));
    fills && !framed && !is_snip(h)
}

pub fn fills_a_screen(h: HWND) -> bool {
    super::monitor::all().iter().any(|m| covers(h, &m.bounds))
}

fn is_snip(h: HWND) -> bool {
    let exe = exe_name(h).to_lowercase();
    ["snippingtool", "screenclippinghost", "sharex", "lightshot", "greenshot", "flameshot", "nvidia overlay", "lockapp"].contains(&exe.as_str())
}

pub fn restart_menus() -> usize {
    let mut pids = Vec::new();
    let mut after = None;
    while let Ok(h) = unsafe { FindWindowExW(None, after, w!("Windows.UI.Core.CoreWindow"), PCWSTR::null()) } {
        after = Some(h);
        let known = ["startmenuexperiencehost", "searchhost", "searchapp"].contains(&exe_name(h).to_lowercase().as_str());
        if known && !pids.contains(&pid(h)) {
            pids.push(pid(h));
        }
    }
    pids.retain(|p| unsafe {
        let Ok(process) = OpenProcess(PROCESS_TERMINATE, false, *p) else { return false };
        let done = TerminateProcess(process, 0).is_ok();
        let _ = CloseHandle(process);
        done
    });
    pids.len()
}

pub fn windows_menu_open() -> bool {
    let h = unsafe { GetForegroundWindow() };
    if h.is_invalid() || is_app(h) {
        return false;
    }
    if matches!(class(h).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "TopLevelWindowForOverflowXamlIsland" | "NotifyIconOverflowWindow" | "XamlExplorerHostIslandWindow" | "#32768") {
        return true;
    }
    let exe = exe_name(h).to_lowercase();
    ["startmenuexperiencehost", "searchhost", "searchapp", "shellexperiencehost", "shellhost", "textinputhost"].contains(&exe.as_str())
}

unsafe extern "system" fn hook(_: HWINEVENTHOOK, ev: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object != 0 || child != 0 || h.is_invalid() {
        return;
    }
    let root = unsafe { GetAncestor(h, GA_ROOT) };
    let gone = root.is_invalid() && matches!(ev, EVENT_OBJECT_DESTROY | EVENT_OBJECT_HIDE);
    if ev != EVENT_SYSTEM_FOREGROUND && root != h && !gone {
        return;
    }
    let change = match ev {
        _ if gone => WinChange::Gone,
        EVENT_SYSTEM_FOREGROUND => WinChange::Foreground,
        EVENT_OBJECT_NAMECHANGE => {
            if unsafe { GetForegroundWindow() } != h {
                return;
            }
            WinChange::Title
        }
        EVENT_OBJECT_SHOW => WinChange::Shown,
        EVENT_SYSTEM_MOVESIZEEND => WinChange::Moved,
        _ => WinChange::List,
    };
    events::push(Event::Window(change, h.0 as isize));
}

pub struct Tracker(Vec<HWINEVENTHOOK>);

impl Tracker {
    pub fn new() -> Self {
        let on = |a, b| unsafe { SetWinEventHook(a, b, None, Some(hook), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) };
        Self(vec![
            on(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            on(EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND),
            on(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            on(EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
            on(EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE),
            on(EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
        ])
    }
}

impl Drop for Tracker {
    fn drop(&mut self) {
        for h in self.0.drain(..) {
            unsafe {
                let _ = UnhookWinEvent(h);
            }
        }
    }
}
