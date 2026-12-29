use super::{from_wide, wide};
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{CreateEventW, INFINITE, RegisterWaitForSingleObject, UnregisterWaitEx, WT_EXECUTEDEFAULT};
use windows::core::{PCWSTR, PWSTR};

const STORE: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";
const PLACES: [&str; 2] = ["webcam", "microphone"];
const DESKTOP: &str = "NonPackaged";

#[derive(Clone, Debug, PartialEq)]
pub struct Use {
    pub camera: bool,
    pub app: String,
}

impl Use {
    pub fn glyph(&self) -> &'static str {
        if self.camera { "\u{E722}" } else { "\u{E720}" }
    }
}

struct Key(HKEY);

impl Key {
    fn open(root: HKEY, path: &str, rights: REG_SAM_FLAGS) -> Option<Self> {
        let (path, mut key) = (wide(path), HKEY::default());
        (unsafe { RegOpenKeyExW(root, PCWSTR(path.as_ptr()), None, rights, &mut key) } == ERROR_SUCCESS).then_some(Self(key))
    }

    fn kids(&self) -> Vec<String> {
        let mut out = Vec::new();
        loop {
            let (mut name, mut n) = ([0u16; 256], 256);
            let r = unsafe { RegEnumKeyExW(self.0, out.len() as u32, Some(PWSTR(name.as_mut_ptr())), &mut n, None, None, None, None) };
            if r != ERROR_SUCCESS || out.len() > 500 {
                return out;
            }
            out.push(from_wide(&name));
        }
    }

    fn moment(&self, kid: &str, name: &str) -> Option<u64> {
        let (kid, name) = (wide(kid), wide(name));
        let (mut v, mut size) = (0u64, 8u32);
        let r = unsafe { RegGetValueW(self.0, PCWSTR(kid.as_ptr()), PCWSTR(name.as_ptr()), RRF_RT_REG_QWORD, None, Some(&mut v as *mut u64 as _), Some(&mut size)) };
        (r == ERROR_SUCCESS).then_some(v)
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

fn name_of(key: &str) -> String {
    let last = key.rsplit('#').next().unwrap_or(key);
    let bare = match last.len().checked_sub(4).and_then(|n| last.split_at_checked(n)) {
        Some((name, end)) if end.eq_ignore_ascii_case(".exe") => name,
        _ if key.contains('#') => last,
        _ => {
            let parts = last.split('_').next().unwrap_or(last).rsplit('.');
            parts.into_iter().find(|p| !p.is_empty() && !["stable", "beta", "dev", "app"].contains(&p.to_lowercase().as_str())).unwrap_or(last)
        }
    };
    let mut letters = bare.chars();
    letters.next().map_or(String::new(), |c| c.to_uppercase().chain(letters).collect())
}

pub fn list() -> Vec<Use> {
    let since = super::clock::unix().saturating_sub(unsafe { GetTickCount64() } / 1000);
    let started = (since + 11_644_473_600) * 10_000_000;
    let mut out = Vec::new();
    for (n, place) in PLACES.iter().enumerate() {
        for folder in [format!(r"{STORE}\{place}"), format!(r"{STORE}\{place}\{DESKTOP}")] {
            let Some(key) = Key::open(HKEY_CURRENT_USER, &folder, KEY_READ) else { continue };
            for kid in key.kids().iter().filter(|k| *k != DESKTOP) {
                let now = key.moment(kid, "LastUsedTimeStop") == Some(0) && key.moment(kid, "LastUsedTimeStart").is_some_and(|t| t >= started);
                let one = Use { camera: n == 0, app: name_of(kid) };
                if now && !out.contains(&one) {
                    out.push(one);
                }
            }
        }
    }
    out
}

type Tell = (Box<dyn Fn(usize) + Send>, usize);

struct One {
    key: Key,
    event: HANDLE,
    wait: HANDLE,
    tell: *mut Tell,
}

pub struct Watch(Vec<One>);

unsafe extern "system" fn changed(tell: *mut core::ffi::c_void, _: bool) {
    let (tell, n) = unsafe { &*(tell as *const Tell) };
    tell(*n);
}

impl One {
    fn new(key: Key, tell: Tell) -> Option<Self> {
        unsafe {
            let event = CreateEventW(None, false, false, PCWSTR::null()).ok()?;
            let mut me = Self { key, event, wait: HANDLE::default(), tell: Box::into_raw(Box::new(tell)) };
            me.arm();
            RegisterWaitForSingleObject(&mut me.wait, event, Some(changed), Some(me.tell as _), INFINITE, WT_EXECUTEDEFAULT).ok()?;
            Some(me)
        }
    }

    fn arm(&self) {
        unsafe {
            let _ = RegNotifyChangeKeyValue(self.key.0, true, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_THREAD_AGNOSTIC, Some(self.event), true);
        }
    }
}

impl Watch {
    pub fn new(tell: impl Fn(usize) + Clone + Send + 'static) -> Option<Self> {
        Self::on(PLACES.map(|p| format!(r"{STORE}\{p}")), tell)
    }

    fn on(paths: impl IntoIterator<Item = String>, tell: impl Fn(usize) + Clone + Send + 'static) -> Option<Self> {
        let keys = paths.into_iter().filter_map(|p| Key::open(HKEY_CURRENT_USER, &p, KEY_NOTIFY));
        let mut all = Vec::new();
        for k in keys {
            all.extend(One::new(k, (Box::new(tell.clone()), all.len())));
        }
        (!all.is_empty()).then_some(Self(all))
    }

    pub fn arm(&self, n: usize) {
        if let Some(one) = self.0.get(n) {
            one.arm();
        }
    }
}

impl Drop for One {
    fn drop(&mut self) {
        unsafe {
            if !self.wait.is_invalid() {
                let _ = UnregisterWaitEx(self.wait, Some(INVALID_HANDLE_VALUE));
            }
            let _ = CloseHandle(self.event);
            drop(Box::from_raw(self.tell));
        }
    }
}

pub fn sample() -> Vec<Use> {
    vec![Use { camera: true, app: "Discord".into() }, Use { camera: false, app: "Discord".into() }]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn names_are_short() {
        assert_eq!(name_of("C:#Program Files#Google#Chrome#Application#chrome.exe"), "Chrome");
        assert_eq!(name_of("Microsoft.WindowsCamera_8wekyb3d8bbwe"), "WindowsCamera");
        assert_eq!(name_of("Microsoft.MicrosoftEdge.Stable_8wekyb3d8bbwe"), "MicrosoftEdge");
        assert_eq!((name_of(""), name_of("C:#a\u{E9}"), name_of("\u{E9}xe")), (String::new(), "A\u{E9}".into(), "\u{C9}xe".into()));
    }

    #[test]
    #[ignore]
    fn a_change_is_told() {
        static TOLD: AtomicUsize = AtomicUsize::new(0);
        let path = r"Software\LuxuryUITest";
        super::super::registry::set_u32(path, "a", 1);
        let w = Watch::on([path.to_string()], |_| {
            TOLD.fetch_add(1, Ordering::SeqCst);
        });
        let w = w.unwrap();
        let wait = |n: usize| (0..200).any(|_| TOLD.load(Ordering::SeqCst) >= n || { std::thread::sleep(std::time::Duration::from_millis(10)); false });
        super::super::registry::set_u32(path, "a", 2);
        assert!(wait(1));
        w.arm(0);
        super::super::registry::set_u32(path, "a", 3);
        assert!(wait(2));
        drop(w);
        unsafe {
            let path = wide(path);
            let _ = RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(path.as_ptr()));
        }
    }

    #[test]
    fn reading_does_no_harm() {
        assert!(list().len() < 50);
    }
}
