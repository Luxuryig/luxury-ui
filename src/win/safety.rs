use super::{borders, icons, registry, taskbar, tiler, wallpaper};
use crate::store;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_ABANDONED_0, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Original {
    pub taskbar: Option<u32>,
    pub color: Option<(u32, u32)>,
    pub color_set: Option<(u32, u32)>,
    pub wallpapers: Option<BTreeMap<String, Paper>>,
    pub borders: bool,
    pub icons: bool,
    pub bars: Vec<isize>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Paper {
    pub path: String,
    pub copy: String,
    pub ours: Vec<String>,
    pub set: bool,
}

pub struct Held(Option<HANDLE>);

impl Held {
    pub fn sure(&self) -> bool {
        self.0.is_some()
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if let Some(h) = self.0 {
            unsafe {
                let _ = ReleaseMutex(h);
                let _ = CloseHandle(h);
            }
        }
    }
}

pub fn lock() -> Held {
    let Ok(h) = (unsafe { CreateMutexW(None, false, w!("Local\\LuxuryUI.Journal")) }) else { return Held(None) };
    let end = Instant::now() + Duration::from_secs(8);
    loop {
        let left = end.saturating_duration_since(Instant::now()).as_millis() as u32;
        let r = unsafe { MsgWaitForMultipleObjectsEx(Some(&[h]), left, QS_SENDMESSAGE, MSG_WAIT_FOR_MULTIPLE_OBJECTS_EX_FLAGS(0)) };
        if r == WAIT_OBJECT_0 || r == WAIT_ABANDONED_0 {
            return Held(Some(h));
        }
        if r.0 != WAIT_OBJECT_0.0 + 1 || left == 0 {
            store::log("journal", "another part of Luxury UI is holding it");
            unsafe {
                let _ = CloseHandle(h);
            }
            return Held(None);
        }
        unsafe {
            let _ = PeekMessageW(&mut MSG::default(), None, 0, 0, PM_NOREMOVE | PM_QS_SENDMESSAGE);
        }
    }
}

pub fn load() -> Option<Original> {
    let file = store::journal_file();
    for _ in 0..8 {
        match std::fs::read_to_string(&file) {
            Ok(text) => return Some(serde_json::from_str(&text).ok().or_else(|| store::read_json(&file)).unwrap_or_default()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(Original::default()),
            Err(_) => std::thread::sleep(Duration::from_millis(40)),
        }
    }
    store::log("journal", "another program is holding it");
    None
}

pub fn read() -> Original {
    load().unwrap_or_default()
}

pub fn write(_held: &Held, o: &Original) -> bool {
    if *o == Original::default() {
        if !store::remove_json(&store::journal_file()) && store::write_json(&store::journal_file(), o).inspect_err(|e| store::log("journal", e)).is_err() {
            return false;
        }
        registry::recover_at_login(false);
        return true;
    }
    registry::recover_at_login(true);
    if pending() && read() == *o {
        return true;
    }
    store::write_json(&store::journal_file(), o).inspect_err(|e| store::log("journal", e)).is_ok()
}

fn change(held: &Held, f: impl FnOnce(&mut Original)) -> bool {
    let Some(mut o) = load() else { return false };
    f(&mut o);
    write(held, &o)
}

pub fn record(f: impl FnOnce(&mut Original)) -> bool {
    let held = lock();
    held.sure() && change(&held, f)
}

pub fn pending() -> bool {
    let empty = |t: String| serde_json::from_str::<Original>(&t).is_ok_and(|o| o == Original::default());
    store::journal_file().exists() && !std::fs::read_to_string(store::journal_file()).is_ok_and(empty)
}

pub fn unfinished() -> bool {
    pending() && load().is_none_or(|o| Original { wallpapers: None, ..o } != Original::default())
}

fn put_color_back(o: &mut Original) -> bool {
    let (before, set) = (o.color.take(), o.color_set.take());
    before.filter(|_| set.is_none_or(|s| s == registry::color_mode())).is_some_and(|(apps, system)| registry::write_color_mode(apps, system))
}

pub fn restore_all() {
    tiler::restore_saved();
    let held = lock();
    let Some(mut o) = load() else {
        taskbar::show(None);
        return;
    };
    std::mem::take(&mut o.bars).into_iter().for_each(taskbar::forget_bar);
    if taskbar::show(o.taskbar) {
        o.taskbar = None;
    }
    icons::show(true);
    o.icons = false;
    if std::mem::take(&mut o.borders) {
        borders::reset_all();
    }
    o.wallpapers = o.wallpapers.map(|w| wallpaper::restore(&w)).filter(|left| !left.is_empty());
    let recolored = put_color_back(&mut o);
    write(&held, &o);
    drop(held);
    if recolored {
        registry::announce_color_mode();
    }
}

pub fn hide_icons(on: bool) {
    let held = lock();
    if on && held.sure() && change(&held, |j| j.icons = true) {
        icons::show(false);
    } else if !on {
        icons::show(true);
        change(&held, |j| j.icons = false);
    }
}

pub fn restore_taskbar() {
    let held = lock();
    let Some(o) = load() else {
        taskbar::show(None);
        return;
    };
    if taskbar::show(o.taskbar) {
        change(&held, |j| j.taskbar = j.taskbar.filter(|s| Some(*s) != o.taskbar));
    }
}

pub fn restore_color() {
    let held = lock();
    let mut changed = false;
    if read().color.is_some() {
        change(&held, |j| changed = put_color_back(j));
    }
    drop(held);
    if changed {
        registry::announce_color_mode();
    }
}

pub fn choose_color(dark: bool) {
    let held = lock();
    let want = if dark { 0 } else { 1 };
    if read().color.is_some() {
        change(&held, |j| (j.color, j.color_set) = (None, None));
    }
    registry::write_color_mode(want, want);
    drop(held);
    registry::announce_color_mode();
}

pub fn set_color(dark: bool) {
    let held = lock();
    let now = registry::color_mode();
    let want = if dark { 0 } else { 1 };
    let note = |j: &mut Original| {
        if j.color.is_none() || j.color_set.is_some_and(|s| s != now) {
            j.color = Some(now);
        }
        j.color_set = Some((want, want));
    };
    if now != (want, want) && held.sure() && change(&held, note) {
        registry::write_color_mode(want, want);
        drop(held);
        registry::announce_color_mode();
    }
}

pub fn leave(session_goes_on: bool) -> ! {
    let (done, wait) = std::sync::mpsc::channel();
    super::thread("leave", move || {
        if !session_goes_on && store::load_state().autostart && registry::starts_at_login() { restore_taskbar() } else { restore_all() }
        let _ = done.send(());
    });
    let end = Instant::now() + Duration::from_secs(4);
    while wait.recv_timeout(Duration::from_millis(10)).is_err() && Instant::now() < end {
        unsafe {
            let _ = PeekMessageW(&mut MSG::default(), None, 0, 0, PM_NOREMOVE | PM_QS_SENDMESSAGE);
        }
    }
    std::process::exit(0)
}

pub fn restore_wallpaper(still: &dyn Fn() -> bool) {
    let held = lock();
    if let Some(w) = read().wallpapers.filter(|_| still()) {
        let left = wallpaper::restore(&w);
        change(&held, |j| j.wallpapers = Some(left).filter(|l| !l.is_empty()));
    }
}
