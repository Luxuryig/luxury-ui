use super::monitor::{self, Monitor};
use super::windows::{self as wins, app_windows, style};
use crate::model::{TileLayout, Tiling};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MonitorFromPoint, MonitorFromWindow};
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Snap {
    Left,
    Right,
    Top,
    Bottom,
    Center,
}

type Cell = [f32; 4];

fn next_cell(now: Option<Cell>, s: Snap) -> Cell {
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    let turned = |size: f32| if near(size, 0.5) { 1.0 / 3.0 } else if near(size, 1.0 / 3.0) { 2.0 / 3.0 } else { 0.5 };
    let [l, t, r, b] = now.unwrap_or([0.0, 0.0, 1.0, 1.0]);
    let (whole_w, whole_h) = (near(r - l, 1.0), near(b - t, 1.0));
    match s {
        Snap::Left if near(l, 0.0) && !whole_w => [0.0, t, turned(r), b],
        Snap::Right if near(r, 1.0) && !whole_w => [1.0 - turned(1.0 - l), t, 1.0, b],
        Snap::Left => [0.0, t, 0.5, b],
        Snap::Right => [0.5, t, 1.0, b],
        Snap::Top if near(t, 0.0) && !whole_h => [l, 0.0, r, 1.0],
        Snap::Bottom if near(b, 1.0) && !whole_h => [l, 0.0, r, 1.0],
        Snap::Top => [l, 0.0, r, 0.5],
        Snap::Bottom => [l, 0.5, r, 1.0],
        Snap::Center => [0.14, 0.09, 0.86, 0.91],
    }
}

fn cell_rect(c: Cell, a: RECT, g: i32) -> RECT {
    let (w, h) = ((a.right - a.left) as f32, (a.bottom - a.top) as f32);
    let edge = |v: f32, from: i32, size: f32, low: bool| {
        let at = from + (v * size).round() as i32;
        let inner = v > 0.001 && v < 0.999;
        if low { at + if inner { g - g / 2 } else { g } } else { at - if inner { g / 2 } else { g } }
    };
    RECT { left: edge(c[0], a.left, w, true), top: edge(c[1], a.top, h, true), right: edge(c[2], a.left, w, false), bottom: edge(c[3], a.top, h, false) }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Spot {
    window: isize,
    process: u32,
    outer: [i32; 4],
    normal: [i32; 4],
    full: bool,
    placed: [i32; 4],
}

#[derive(Default)]
pub struct Tiler {
    before: HashMap<isize, Spot>,
    unsaved: bool,
    last: Option<(Tiling, Vec<(RECT, f32)>, Vec<(isize, isize)>)>,
    order: Vec<isize>,
    cell: Option<(isize, Cell)>,
}

fn sides(r: RECT) -> [i32; 4] {
    [r.left, r.top, r.right, r.bottom]
}

fn rect([left, top, right, bottom]: [i32; 4]) -> RECT {
    RECT { left, top, right, bottom }
}

fn saved_file() -> PathBuf {
    crate::store::root().join("windows.json")
}

fn forget_saved() {
    let _ = std::fs::remove_file(saved_file());
}

fn above_file() -> PathBuf {
    crate::store::root().join("above.json")
}

fn kept_above() -> Vec<(isize, u32)> {
    std::fs::read_to_string(above_file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save_above(list: &[(isize, u32)]) {
    if list.is_empty() {
        let _ = std::fs::remove_file(above_file());
    } else if let Err(e) = serde_json::to_string(list).map_err(std::io::Error::from).and_then(|t| std::fs::write(above_file(), t)) {
        crate::store::log("above", e);
    }
}

fn set_above(h: HWND, on: bool) -> bool {
    unsafe { SetWindowPos(h, Some(if on { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS).is_ok() }
}

pub fn keep_above(windows: &[isize]) -> Option<bool> {
    let list: Vec<HWND> = windows.iter().map(|w| wins::hwnd(*w)).filter(|h| wins::is_app(*h) && unsafe { !IsHungAppWindow(*h).as_bool() }).collect();
    let on = !wins::floats(*list.first()?);
    let done: Vec<HWND> = list.into_iter().filter(|h| set_above(*h, on)).collect();
    let mut kept = kept_above();
    kept.retain(|(w, p)| !done.iter().any(|h| h.0 as isize == *w) && wins::pid(wins::hwnd(*w)) == *p);
    if on {
        kept.extend(done.iter().map(|h| (h.0 as isize, wins::pid(*h))));
    }
    save_above(&kept);
    (!done.is_empty()).then_some(on)
}

pub fn restore_saved() {
    let kept = kept_above();
    if !kept.is_empty() {
        save_above(&[]);
        kept.iter().map(|(w, p)| (wins::hwnd(*w), *p)).filter(|(h, p)| *p != 0 && wins::pid(*h) == *p && wins::floats(*h)).for_each(|(h, _)| _ = set_above(h, false));
    }
    let Ok(text) = std::fs::read_to_string(saved_file()) else { return };
    forget_saved();
    let spots: Vec<Spot> = serde_json::from_str(&text).unwrap_or_default();
    spots.iter().filter(|s| s.alive() && s.untouched()).for_each(Spot::put_back);
}

impl Spot {
    fn alive(&self) -> bool {
        let h = wins::hwnd(self.window);
        unsafe { IsWindow(Some(h)).as_bool() && wins::pid(h) == self.process }
    }

    fn untouched(&self) -> bool {
        let h = wins::hwnd(self.window);
        let mut now = RECT::default();
        let near = |a: i32, b: i32| (a - b).abs() <= 2;
        unsafe { IsIconic(h).as_bool() || (style(h) & WS_MAXIMIZE.0 == 0 && GetWindowRect(h, &mut now).is_ok() && near(now.left, self.placed[0]) && near(now.top, self.placed[1])) }
    }

    fn put_back(&self) {
        unsafe {
            let h = wins::hwnd(self.window);
            let small = IsIconic(h).as_bool();
            if self.full || small || style(h) & WS_MAXIMIZE.0 != 0 {
                let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                let _ = GetWindowPlacement(h, &mut p);
                p.flags = WPF_ASYNCWINDOWPLACEMENT;
                if small && self.full {
                    p.flags |= WPF_RESTORETOMAXIMIZED;
                }
                p.showCmd = if small { SW_SHOWMINNOACTIVE } else if self.full { SW_SHOWMAXIMIZED } else { SW_SHOWNOACTIVATE }.0 as u32;
                p.rcNormalPosition = rect(self.normal);
                let _ = SetWindowPlacement(h, &p);
            } else {
                let r = rect(self.outer);
                let mid = POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 };
                if MonitorFromPoint(mid, MONITOR_DEFAULTTONULL).is_invalid() {
                    return;
                }
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
            }
        }
    }
}

fn monitor_of(h: HWND) -> isize {
    unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST).0 as isize }
}

pub fn split(t: &Tiling, area: RECT, n: usize) -> Vec<RECT> {
    let RECT { left, top, right, bottom } = area;
    let (w, h) = (right - left, bottom - top);
    let r = |left, top, right, bottom| RECT { left, top, right, bottom };
    let part = |total: i32, i: usize, n: usize| (total as i64 * i as i64 / n as i64) as i32;
    if n <= 1 {
        return vec![area; n];
    }
    match t.layout {
        TileLayout::Columns => (0..n).map(|i| r(left + part(w, i, n), top, left + part(w, i + 1, n), bottom)).collect(),
        TileLayout::Grid => {
            let cols = (n as f32).sqrt().ceil() as usize;
            let rows = n.div_ceil(cols);
            (0..n)
                .map(|i| {
                    let (row, col) = (i / cols, i % cols);
                    let in_row = if row == rows - 1 { n - row * cols } else { cols };
                    r(left + part(w, col, in_row), top + part(h, row, rows), left + part(w, col + 1, in_row), top + part(h, row + 1, rows))
                })
                .collect()
        }
        TileLayout::Spiral => {
            let mut a = area;
            (0..n)
                .map(|i| {
                    let mut out = a;
                    if i < n - 1 {
                        let k = if i == 0 { t.ratio } else { 0.5 };
                        if a.right - a.left >= a.bottom - a.top {
                            out.right = a.left + ((a.right - a.left) as f32 * k) as i32;
                            a.left = out.right;
                        } else {
                            out.bottom = a.top + ((a.bottom - a.top) as f32 * k) as i32;
                            a.top = out.bottom;
                        }
                    }
                    out
                })
                .collect()
        }
        TileLayout::Main => {
            let main = left + (w as f32 * t.ratio) as i32;
            let rest = (0..n - 1).map(|i| r(main, top + part(h, i, n - 1), right, top + part(h, i + 1, n - 1)));
            std::iter::once(r(left, top, main, bottom)).chain(rest).collect()
        }
    }
}

fn tileable(t: &Tiling) -> Vec<HWND> {
    let skip: Vec<String> = t.skip.lines().map(|l| l.trim().trim_end_matches(".exe").to_lowercase()).filter(|l| !l.is_empty()).collect();
    let left_alone = |h: HWND| {
        let (exe, title) = (wins::exe_name(h).to_lowercase(), wins::title(h).to_lowercase());
        skip.iter().any(|s| *s == exe || title.contains(s.as_str()))
    };
    let full = |h: HWND| style(h) & WS_CAPTION.0 != WS_CAPTION.0 && wins::fills_a_screen(h);
    app_windows().into_iter().filter(|h| !full(*h) && !wins::floats(*h)).filter(|h| skip.is_empty() || !left_alone(*h)).filter(|h| style(*h) & WS_THICKFRAME.0 != 0 && unsafe { !IsIconic(*h).as_bool() && !IsHungAppWindow(*h).as_bool() }).collect()
}

impl Tiler {
    pub fn knows(&self, h: isize) -> bool {
        self.order.contains(&h)
    }

    pub fn moved_by_hand(&mut self, h: isize) {
        self.cell.take_if(|c| c.0 == h);
    }

    pub fn forget(&mut self) {
        self.last = None;
    }

    pub fn keep(&mut self, t: &Tiling) {
        let mut now: Vec<_> = tileable(t).into_iter().map(|h| (h.0 as isize, monitor_of(h))).collect();
        now.sort_unstable();
        let seen = Some((t.clone(), monitor::all().iter().map(|m| (m.work, m.scale)).collect(), now));
        if seen != self.last {
            self.last = seen;
            self.arrange(t);
        }
    }

    fn save(&mut self) {
        if !std::mem::take(&mut self.unsaved) {
            return;
        }
        let spots: Vec<&Spot> = self.before.values().collect();
        let done = serde_json::to_string(&spots).map_err(std::io::Error::from).and_then(|t| std::fs::write(saved_file(), t));
        if let Err(e) = done {
            crate::store::log("tiling", e);
        }
    }

    pub fn arrange(&mut self, t: &Tiling) {
        let now = tileable(t);
        self.cell = None;
        self.before.retain(|_, s| s.alive());
        self.order.retain(|h| unsafe { IsWindow(Some(wins::hwnd(*h))).as_bool() });
        for h in &now {
            let id = h.0 as isize;
            if !self.order.contains(&id) {
                self.order.push(id);
            }
        }
        for m in monitor::all() {
            let list: Vec<HWND> = self.order.iter().map(|h| wins::hwnd(*h)).filter(|h| now.contains(h) && monitor_of(*h) == m.handle).collect();
            self.arrange_on(t, &m, &list);
        }
        self.save();
    }

    fn arrange_on(&mut self, t: &Tiling, m: &Monitor, list: &[HWND]) {
        let g = (t.gap * m.scale) as i32;
        let area = RECT { left: m.work.left + g, top: m.work.top + g, ..m.work };
        for (h, mut r) in list.iter().zip(split(t, area, list.len())) {
            r.right -= g;
            r.bottom -= g;
            self.place(*h, r);
        }
    }

    fn place(&mut self, h: HWND, mut r: RECT) {
        unsafe {
            let mut outer = RECT::default();
            if GetWindowRect(h, &mut outer).is_err() {
                return;
            }
            let full = style(h) & WS_MAXIMIZE.0 != 0;
            let id = h.0 as isize;
            if !self.before.get(&id).is_some_and(Spot::alive) {
                let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                let _ = GetWindowPlacement(h, &mut p);
                self.before.insert(id, Spot { window: id, process: wins::pid(h), outer: sides(outer), normal: sides(p.rcNormalPosition), full, placed: sides(outer) });
            }
            if full {
                let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
                let _ = GetWindowRect(h, &mut outer);
            }
            let mut seen = RECT::default();
            if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut seen as *mut RECT as _, size_of::<RECT>() as u32).is_ok() {
                r.left -= seen.left - outer.left;
                r.top -= seen.top - outer.top;
                r.right += outer.right - seen.right;
                r.bottom += outer.bottom - seen.bottom;
            }
            if let Some(s) = self.before.get_mut(&id).filter(|s| s.placed != sides(r)) {
                s.placed = sides(r);
                self.unsaved = true;
            }
            if r != outer {
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
            }
        }
    }

    pub fn snap(&mut self, s: Snap, gap: f32) {
        let h = unsafe { GetForegroundWindow() };
        if !wins::is_app(h) || style(h) & WS_THICKFRAME.0 == 0 || unsafe { IsHungAppWindow(h).as_bool() } {
            return;
        }
        let id = monitor_of(h);
        let Some(m) = monitor::all().into_iter().find(|m| m.handle == id) else { return };
        let g = (gap * m.scale) as i32;
        let id = h.0 as isize;
        if self.before.get(&id).is_some_and(|s| !s.untouched()) {
            self.before.remove(&id);
            self.cell = None;
        }
        let now = self.cell.filter(|c| c.0 == id).map(|c| c.1);
        let cell = next_cell(now, s);
        self.cell = (s != Snap::Center).then_some((id, cell));
        self.place(h, cell_rect(cell, m.work, if s == Snap::Center { 0 } else { g }));
        self.save();
    }

    pub fn put_back(&mut self) {
        self.before.drain().filter(|(_, s)| s.alive() && s.untouched()).for_each(|(_, s)| s.put_back());
        forget_saved();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_walk_through_halves_thirds_and_quarters() {
        let third = 1.0 / 3.0;
        let left = next_cell(None, Snap::Left);
        assert_eq!(left, [0.0, 0.0, 0.5, 1.0]);
        let thin = next_cell(Some(left), Snap::Left);
        assert_eq!(thin, [0.0, 0.0, third, 1.0]);
        let wide = next_cell(Some(thin), Snap::Left);
        assert_eq!(wide, [0.0, 0.0, 2.0 * third, 1.0]);
        assert_eq!(next_cell(Some(wide), Snap::Left), left);
        let quarter = next_cell(Some(left), Snap::Top);
        assert_eq!(quarter, [0.0, 0.0, 0.5, 0.5]);
        assert_eq!(next_cell(Some(quarter), Snap::Right), [0.5, 0.0, 1.0, 0.5]);
        assert_eq!(next_cell(Some(quarter), Snap::Bottom), [0.0, 0.5, 0.5, 1.0]);
        assert_eq!(next_cell(Some(quarter), Snap::Top), left);
        assert_eq!(next_cell(None, Snap::Top), [0.0, 0.0, 1.0, 0.5]);
    }

    #[test]
    fn neighbours_leave_one_gap() {
        let work = RECT { left: 0, top: 40, right: 1920, bottom: 1080 };
        let (a, b) = (cell_rect([0.0, 0.0, 0.5, 1.0], work, 11), cell_rect([0.5, 0.0, 1.0, 1.0], work, 11));
        assert_eq!((a.left, a.top, a.bottom), (11, 51, 1069));
        assert_eq!((b.left - a.right, b.right), (11, 1909));
    }
}
