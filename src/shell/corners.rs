use crate::model::HotCorner;
use crate::win::monitor::Monitor;
use crate::win::surface::Bitmap;
use crate::window;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::WindowsAndMessaging::*;

const REACH: i32 = 3;

struct Piece {
    hwnd: HWND,
    monitor: isize,
    at: RECT,
    job: HotCorner,
    hidden: bool,
}

impl Drop for Piece {
    fn drop(&mut self) {
        window::destroy(self.hwnd);
    }
}

#[derive(Default)]
pub struct Corners {
    pieces: Vec<Piece>,
    made_for: Option<(f32, [HotCorner; 4], Vec<(isize, RECT, f32)>)>,
}

fn place(b: RECT, i: usize, d: i32) -> RECT {
    let left = if i % 2 == 0 { b.left } else { b.right - d };
    let top = if i < 2 { b.top } else { b.bottom - d };
    RECT { left, top, right: left + d, bottom: top + d }
}

fn paint(bytes: &mut [u8], d: usize, i: usize) {
    let r = d as f32;
    for (n, px) in bytes.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((n % d) as f32 + 0.5, (n / d) as f32 + 0.5);
        let (cx, cy) = (if i % 2 == 0 { r } else { 0.0 }, if i < 2 { r } else { 0.0 });
        let away = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
        px.copy_from_slice(&[0, 0, 0, ((away - r + 0.5).clamp(0.0, 1.0) * 255.0) as u8]);
    }
}

impl Corners {
    pub fn set(&mut self, radius: f32, jobs: [HotCorner; 4], monitors: &[Monitor]) {
        let made_for = Some((radius, jobs, monitors.iter().map(|m| (m.handle, m.bounds, m.scale)).collect()));
        if made_for == self.made_for {
            return;
        }
        self.made_for = made_for;
        self.pieces.clear();
        for m in monitors {
            let d = (radius * m.scale).round() as i32;
            for (i, job) in jobs.into_iter().enumerate() {
                if d > 1 {
                    self.add(m, place(m.bounds, i, d), HotCorner::Nothing, |b| paint(b, d as usize, i));
                }
                if job != HotCorner::Nothing {
                    self.add(m, place(m.bounds, i, REACH), job, |b| b.chunks_exact_mut(4).for_each(|p| p[3] = 1));
                }
            }
        }
    }

    fn add(&mut self, m: &Monitor, at: RECT, job: HotCorner, paint: impl FnOnce(&mut [u8])) {
        let mut ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
        if job == HotCorner::Nothing {
            ex |= WS_EX_TRANSPARENT;
        }
        let Ok(hwnd) = window::create(window::SURFACE_CLASS, "Luxury UI", ex, WS_POPUP, at, window::PASSIVE).inspect_err(|e| crate::store::log("corners", e)) else { return };
        let d = at.right - at.left;
        if let Some(mut b) = Bitmap::new(d, d) {
            paint(b.bytes());
            b.present(hwnd, at.left, at.top, d, d, 255);
        }
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        self.pieces.push(Piece { hwnd, monitor: m.handle, at, job, hidden: false });
    }

    pub fn raise(&self) {
        for p in &self.pieces {
            unsafe {
                let _ = SetWindowPos(p.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }

    pub fn touched(&self) -> bool {
        let mut p = POINT::default();
        unsafe { GetCursorPos(&mut p) }.is_err() || self.pieces.iter().any(|c| c.job != HotCorner::Nothing && p.x >= c.at.left && p.x < c.at.right && p.y >= c.at.top && p.y < c.at.bottom)
    }

    pub fn owns(&self, h: isize) -> bool {
        self.pieces.iter().any(|p| p.hwnd.0 as isize == h)
    }

    pub fn cover(&mut self, monitor: isize, on: bool) {
        for p in self.pieces.iter_mut().filter(|p| p.monitor == monitor && p.hidden != on) {
            p.hidden = on;
            unsafe {
                let _ = ShowWindow(p.hwnd, if on { SW_HIDE } else { SW_SHOWNOACTIVATE });
            }
        }
    }

    pub fn under_pointer(&self) -> HotCorner {
        let (x, y) = window::cursor_pos();
        let hit = |p: &&Piece| p.job != HotCorner::Nothing && !p.hidden && x >= p.at.left && x < p.at.right && y >= p.at.top && y < p.at.bottom;
        self.pieces.iter().find(hit).filter(|_| !window::pressing()).map_or(HotCorner::Nothing, |p| p.job)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_hug_the_screen() {
        let b = RECT { left: -100, top: 0, right: 100, bottom: 80 };
        assert_eq!(place(b, 0, 10), RECT { left: -100, top: 0, right: -90, bottom: 10 });
        assert_eq!(place(b, 3, 10), RECT { left: 90, top: 70, right: 100, bottom: 80 });
    }

    #[test]
    fn only_the_outside_is_dark() {
        let mut px = vec![9u8; 20 * 20 * 4];
        paint(&mut px, 20, 0);
        assert_eq!(px[3], 255);
        assert_eq!(px[(20 * 20 - 1) * 4 + 3], 0);
    }
}
