#![windows_subsystem = "windows"]

mod agenda;
mod board;
mod catalog;
mod custom;
mod events;
mod feeds;
mod gallery;
mod gfx;
mod guard;
mod dates;
mod habits;
mod headlines;
mod lang;
mod layout;
mod model;
mod modules;
mod moods;
mod presets;
mod privacy;
mod ready;
mod script;
mod seelen;
mod share;
mod shell;
mod store;
mod studio;
mod view;
mod win;
mod window;

use studio::setup::{self, Job};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};

fn main() {
    std::panic::set_hook(Box::new(|p| {
        store::log("panic", p);
        std::process::abort();
    }));
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    win::com();
    let mode = std::env::args().nth(1);
    if mode.as_deref() != Some("--shots")
        && let Some(home) = std::env::var_os("USERPROFILE")
    {
        let _ = std::env::set_current_dir(home);
    }
    let code = match mode.as_deref() {
        Some("--shell") => shell::run(),
        Some("--guard") => guard::run(),
        Some("--restore") => {
            win::ipc::stop();
            for _ in 0..50 {
                if win::ipc::host().is_none() && win::ipc::guard().is_none() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            guard::restore()
        }
        Some("--recover") => guard::recover(),
        Some("--shots") => {
            lang::whole();
            lang::choose(&std::env::args().nth(4).unwrap_or("en".into()));
            studio::export_shots(std::env::args_os().nth(2).unwrap_or_default().as_ref(), &std::env::args().nth(3).unwrap_or_default())
        }
        Some("--update") => match std::env::args_os().nth(2).map(std::path::PathBuf::from).filter(|p| p.is_file()) {
            Some(target) => win::install::replace(&target, std::env::args().any(|a| a == "--on"), std::env::args().any(|a| a == "--open")),
            None => 1,
        },
        Some("--find") => win::search::answer(&std::env::args().nth(2).unwrap_or_default()),
        Some("--icons") => win::helper::give_icons(),
        Some("--apps") => win::helper::give_apps(),
        Some("--uninstall") => setup::run(Job::Remove),
        _ if win::install::is_setup() => setup::run(Job::Install),
        Some("--setting") => studio::run(std::env::args().nth(2)),
        _ => studio::run(None),
    };
    std::process::exit(code);
}
