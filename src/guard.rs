use crate::store::{self, log};
use crate::events::{self, Event};
use crate::win::{self, hotkey, ipc, registry, safety, tiler, update};
use crate::window;
use std::process::Child;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::WindowsAndMessaging::{WS_EX_TOOLWINDOW, WS_POPUP};
use windows::core::{PCWSTR, w};

pub const PANIC_KEYS: &str = "Ctrl+Alt+Shift+R";
const LOOK: Duration = Duration::from_millis(1500);
const PING: Duration = Duration::from_secs(20);

const NAME: PCWSTR = w!("Local\\LuxuryUI.Guard");

fn finish(mut child: Child) -> i32 {
    if ipc::send(ipc::Verb::Stop, "") {
        for _ in 0..60 {
            if matches!(child.try_wait(), Ok(Some(_))) {
                return tidy();
            }
            window::wait(Some(Instant::now() + Duration::from_millis(100)));
            window::pump();
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    tidy()
}

fn tidy() -> i32 {
    safety::restore_all();
    let end = Instant::now() + Duration::from_secs(5);
    while safety::unfinished() && Instant::now() < end {
        window::wait(Some(Instant::now() + Duration::from_millis(500)));
        window::pump();
        safety::restore_all();
    }
    0
}

pub fn restore() -> i32 {
    tidy();
    safety::unfinished() as i32
}

fn told_to_stop() -> bool {
    let mut stop = !window::pump();
    while let Some(e) = events::pop() {
        stop |= matches!(e, Event::Hotkey(1) | Event::Command(ipc::Verb::Stop, _));
    }
    stop
}

pub fn recover() -> i32 {
    if safety::pending() && !registry::starts_at_login() && win::only_one(NAME) && ipc::host().is_none() {
        tidy();
    }
    0
}

pub fn run() -> i32 {
    let alone = ipc::guard().is_none() && ipc::host().is_none() && window::find("LuxuryStudio").is_none();
    if alone && store::load_state().updates && update::start(false, true, false) {
        return 0;
    }
    if !win::only_one(NAME) {
        return 0;
    }
    if safety::pending() && !ipc::alive() {
        log("guard", "restoring Windows after an earlier run that did not finish");
        safety::restore_all();
    } else if !ipc::alive() {
        tiler::restore_saved();
    }
    if store::load_state().autostart {
        registry::follow_moved_folder();
    }
    window::register(ipc::GUARD_CLASS);
    let Ok(hwnd) = window::create(ipc::GUARD_CLASS, "Luxury UI guard", WS_EX_TOOLWINDOW, WS_POPUP, RECT::default(), window::HOST) else { return 3 };
    if !hotkey::bind_always(hwnd, 1, PANIC_KEYS) {
        log("guard", format!("{PANIC_KEYS} is used by another app"));
    }
    let mut crashes: Vec<Instant> = Vec::new();
    loop {
        let mut child = match win::spawn_self(Some("--shell")) {
            Ok(c) => c,
            Err(e) => {
                log("guard", e);
                tidy();
                return 3;
            }
        };
        let mut ping = Instant::now() + PING;
        let mut missed = 0;
        let code = loop {
            window::wait(Some(Instant::now() + LOOK));
            if told_to_stop() {
                return finish(child);
            }
            if let Ok(Some(s)) = child.try_wait() {
                break s.code().unwrap_or(-1);
            }
            if Instant::now() >= ping {
                ping = Instant::now() + PING;
                missed = if ipc::alive() { 0 } else { missed + 1 };
                if missed >= 3 {
                    log("guard", "the desktop stopped answering");
                    let _ = child.kill();
                    let _ = child.wait();
                    break -2;
                }
            }
        };
        if code == 0 {
            return tidy();
        }
        log("guard", format!("the desktop ended with code {code}, restoring Windows"));
        safety::restore_all();
        let now = Instant::now();
        crashes.retain(|t| now.duration_since(*t) < Duration::from_secs(180));
        crashes.push(now);
        if crashes.len() >= 3 {
            tidy();
            if update::go_back() {
                return 1;
            }
            log("guard", "three crashes in three minutes, staying off");
            let _ = std::fs::write(store::root().join("crashed"), "");
            return 1;
        }
        let again = Instant::now() + Duration::from_secs(crashes.len() as u64 * 2);
        while Instant::now() < again {
            window::wait(Some(again));
            if told_to_stop() {
                return tidy();
            }
        }
    }
}
