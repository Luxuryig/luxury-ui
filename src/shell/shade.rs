use crate::win::monitor::Monitor;
use crate::win::windows as wins;
use crate::window;
use windows::Win32::Foundation::{COLORREF, HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::*;

const STEP: f32 = 0.16;

struct Sheet {
    hwnd: HWND,
    at: RECT,
}

impl Drop for Sheet {
    fn drop(&mut self) {
        window::destroy(self.hwnd);
    }
}

#[derive(Default)]
pub struct Shade {
    sheets: Vec<Sheet>,
    strength: f32,
    shown: f32,
    behind: isize,
}

impl Shade {
    pub fn set(&mut self, strength: f32, monitors: &[Monitor]) {
        self.strength = strength;
        if strength <= 0.0 {
            self.sheets.clear();
            (self.behind, self.shown) = (0, 0.0);
            return;
        }
        if !self.sheets.iter().map(|s| s.at).eq(monitors.iter().map(|m| m.bounds)) {
            self.sheets.clear();
            (self.behind, self.shown) = (0, 0.0);
            for m in monitors {
                match window::create_sheet(WS_EX_TRANSPARENT, m.bounds) {
                    Ok(hwnd) => self.sheets.push(Sheet { hwnd, at: m.bounds }),
                    Err(e) => crate::store::log("shade", e),
                }
            }
        }
        if self.shown > 0.0 {
            self.paint();
        }
    }

    pub fn on(&self) -> bool {
        self.strength > 0.0
    }

    pub fn follow(&mut self, front: HWND) -> bool {
        let desktop = matches!(wins::class(front).as_str(), "Progman" | "WorkerW");
        let root = match wins::in_use(front) {
            Some(h) => h,
            None if desktop || (self.behind != 0 && !wins::on_screen(wins::hwnd(self.behind))) => HWND::default(),
            None => return false,
        };
        let bare = root.is_invalid() || wins::floats(root) || self.sheets.iter().any(|s| wins::covers(root, &s.at));
        let behind = if bare { 0 } else { root.0 as isize };
        if behind == self.behind {
            return false;
        }
        self.behind = behind;
        if !bare {
            self.sheets.iter().for_each(|s| wins::put_behind(s.hwnd, root));
        }
        true
    }

    pub fn step(&mut self, at_once: bool) -> bool {
        let goal = if self.behind == 0 { 0.0 } else { 1.0 };
        let was = self.shown;
        self.shown = if at_once { goal } else if goal > was { (was + STEP).min(goal) } else { (was - STEP).max(goal) };
        if self.shown == was {
            return false;
        }
        self.paint();
        if (was == 0.0) != (self.shown == 0.0) {
            for s in &self.sheets {
                unsafe {
                    let _ = ShowWindow(s.hwnd, if was == 0.0 { SW_SHOWNOACTIVATE } else { SW_HIDE });
                }
            }
            if was == 0.0 {
                let root = wins::hwnd(self.behind);
                self.sheets.iter().for_each(|s| wins::put_behind(s.hwnd, root));
            }
        }
        self.shown != goal
    }

    fn paint(&self) {
        let alpha = (self.strength * self.shown * 255.0) as u8;
        for s in &self.sheets {
            unsafe {
                let _ = SetLayeredWindowAttributes(s.hwnd, COLORREF(0), alpha, LWA_ALPHA);
            }
        }
    }
}
