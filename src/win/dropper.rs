use super::{monitor, surface::Bitmap};
use crate::events::{self, Button, Event};
use crate::gfx::text::Weight;
use crate::gfx::{Canvas, Color, Font, Image};
use crate::model::Rect;
use crate::window;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{COLORREF, HANDLE, HWND, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

const SIDE: usize = 11;
const CELL: f32 = 12.0;
const PAD: f32 = 10.0;
const ROOM: f32 = 14.0;
pub const SIZE: (f32, f32) = (SIDE as f32 * CELL + 2.0 * PAD + 2.0 * ROOM, SIDE as f32 * CELL + 2.0 * PAD + 34.0 + 2.0 * ROOM);

fn hex(c: Color) -> String {
    c.with_alpha(1.0).to_hex()
}

fn color_at(img: &Image, x: usize, y: usize) -> Color {
    let i = (y * img.w as usize + x) * 4;
    let p = &img.data[i..i + 4];
    Color::rgb((p[2] as u32) << 16 | (p[1] as u32) << 8 | p[0] as u32)
}

pub fn draw(c: &mut Canvas, near: &Image) {
    let r = Rect::new(ROOM, ROOM, SIZE.0 - 2.0 * ROOM, SIZE.1 - 2.0 * ROOM);
    let mid = color_at(near, SIDE / 2, SIDE / 2);
    let ink = Color::rgb(0xF7EFF1);
    c.shadow(r, 14.0, 12.0, 3.0, Color::BLACK.with_alpha(0.5));
    c.fill(r, 14.0, Color::rgb(0x1C1619));
    c.stroke(r, 14.0, 1.0, ink.with_alpha(0.16));
    let grid = Rect::new(r.x + PAD, r.y + PAD, SIDE as f32 * CELL, SIDE as f32 * CELL);
    for y in 0..SIDE {
        for x in 0..SIDE {
            c.fill(Rect::new(grid.x + x as f32 * CELL, grid.y + y as f32 * CELL, CELL, CELL), 0.0, color_at(near, x, y));
        }
    }
    let one = Rect::new(grid.x + (SIDE / 2) as f32 * CELL, grid.y + (SIDE / 2) as f32 * CELL, CELL, CELL);
    c.stroke(one.inset(-1.0), 2.0, 2.0, if mid.luma() > 0.5 { Color::BLACK } else { Color::WHITE });
    let chip = Rect::new(grid.x, grid.bottom() + 10.0, 22.0, 22.0);
    c.fill(chip, 7.0, mid);
    c.stroke(chip, 7.0, 1.0, ink.with_alpha(0.25));
    c.text_center(&hex(mid), &Font::new("Segoe UI Variable Text", 14.0).weight(Weight::SemiBold), Rect::new(chip.right(), chip.y, grid.right() - chip.right(), chip.h), ink);
}

fn around(x: i32, y: i32) -> Option<Image> {
    let half = SIDE as i32 / 2;
    Bitmap::seen(RECT { left: x - half, top: y - half, right: x + half + 1, bottom: y + half + 1 })
}

struct Pane(HWND);

impl Drop for Pane {
    fn drop(&mut self) {
        window::destroy(self.0);
    }
}

fn catcher() -> Option<Pane> {
    unsafe {
        let [x, y, w, h] = [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN].map(|m| GetSystemMetrics(m));
        let at = RECT { left: x, top: y, right: x + w, bottom: y + h };
        let p = Pane(window::create(window::SURFACE_CLASS, "", WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST, WS_POPUP, at, window::SHEET).ok()?);
        let _ = SetPropW(p.0, w!("NonRudeHWND"), Some(HANDLE(1 as _)));
        SetLayeredWindowAttributes(p.0, COLORREF(0), 1, LWA_ALPHA).ok()?;
        let _ = SetWindowDisplayAffinity(p.0, WDA_EXCLUDEFROMCAPTURE);
        let _ = ShowWindow(p.0, SW_SHOW);
        let _ = SetForegroundWindow(p.0);
        Some(p)
    }
}

pub fn pick() -> Option<String> {
    window::register(window::SURFACE_CLASS);
    let sheet = catcher()?;
    let glass = Pane(window::create_sheet(WS_EX_TOPMOST | WS_EX_TRANSPARENT, RECT::default()).ok()?);
    window::set_cursor(IDC_CROSS);
    let end = Instant::now() + Duration::from_secs(45);
    let (mut at, mut taken, mut shown) = (None, None, false);
    while Instant::now() < end {
        if !window::pump() {
            return None;
        }
        while let Some(e) = events::pop() {
            match e {
                Event::Down(h, Button::Left, ..) if h == sheet.0.0 as isize => {
                    let (x, y) = window::cursor_pos();
                    taken = around(x, y).map(|i| hex(color_at(&i, SIDE / 2, SIDE / 2)));
                }
                Event::Up(_, Button::Left, ..) if taken.is_some() => return taken,
                Event::Up(_, Button::Right, ..) | Event::Close(_) => return None,
                Event::Key(_, k, m) => {
                    let step = if m.shift { 10 } else { 1 };
                    let (x, y) = window::cursor_pos();
                    let (dx, dy) = match VIRTUAL_KEY(k) {
                        VK_ESCAPE => return None,
                        VK_RETURN | VK_SPACE => return around(x, y).map(|i| hex(color_at(&i, SIDE / 2, SIDE / 2))),
                        VK_LEFT => (-step, 0),
                        VK_RIGHT => (step, 0),
                        VK_UP => (0, -step),
                        VK_DOWN => (0, step),
                        _ => continue,
                    };
                    unsafe {
                        let _ = SetCursorPos(x + dx, y + dy);
                    }
                }
                _ => {}
            }
        }
        let (x, y) = window::cursor_pos();
        if taken.is_none()
            && let Some(m) = monitor::at(x, y)
        {
            let near = around(x, y)?;
            let new = (x, y, near.data.clone());
            if at.as_ref() != Some(&new) {
                at = Some(new);
                let (w, h) = ((SIZE.0 * m.scale).ceil() as i32, (SIZE.1 * m.scale).ceil() as i32);
                let mut b = Bitmap::new(w, h)?;
                b.draw(w, h, m.scale, |c| draw(c, &near));
                let gap = (12.0 * m.scale) as i32;
                let left = if x + gap + w > m.bounds.right { x - gap - w } else { x + gap };
                let top = if y + gap + h > m.bounds.bottom { y - gap - h } else { y + gap };
                b.present(glass.0, left, top, w, h, 255);
                if !shown {
                    shown = true;
                    unsafe {
                        let _ = ShowWindow(glass.0, SW_SHOWNOACTIVATE);
                    }
                }
            }
        }
        window::wait(Some(Instant::now() + Duration::from_millis(16)));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_read_in_the_right_order() {
        let mut img = Image::blank(2, 1);
        img.data.copy_from_slice(&[0x10, 0x20, 0x30, 255, 0xA6, 0x8C, 0xF0, 255]);
        assert_eq!((hex(color_at(&img, 0, 0)), hex(color_at(&img, 1, 0))), ("#302010".into(), "#F08CA6".into()));
    }
}
