use crate::gfx::Font;
use crate::gfx::text::{Weight, fit, measure};
use crate::model::{Edge, Rect};
use crate::view::{ICONS, Look};
use crate::win::monitor::Monitor;
use crate::win::surface::Bitmap;
use crate::win::windows as wins;
use crate::window;
use windows::Win32::Foundation::{HWND, RECT, SIZE};
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::{GetDC, ReleaseDC};
use windows::Win32::UI::WindowsAndMessaging::*;

struct Tile {
    hwnd: isize,
    rect: Rect,
    thumb: isize,
}

pub struct Previews {
    pub hwnd: HWND,
    pub key: u64,
    tiles: Vec<Tile>,
    scale: f32,
    bitmap: Option<Bitmap>,
    layered: bool,
}

const HEAD: f32 = 30.0;
const GAP: f32 = 8.0;

fn place(from: RECT, edge: Edge, m: &Monitor, w: i32, h: i32) -> (i32, i32) {
    let gap = (12.0 * m.scale) as i32;
    let (cx, cy) = ((from.left + from.right) / 2, (from.top + from.bottom) / 2);
    let (x, y) = match edge {
        Edge::Top => (cx - w / 2, from.bottom + gap),
        Edge::Bottom => (cx - w / 2, from.top - gap - h),
        Edge::Left => (from.right + gap, cy - h / 2),
        Edge::Right => (from.left - gap - w, cy - h / 2),
    };
    let b = m.bounds;
    (x.min(b.right - w - 8).max(b.left + 8), y.min(b.bottom - h - 8).max(b.top + 8))
}

impl Previews {
    pub fn label(key: u64, name: &str, look: &Look, m: &Monitor, from: RECT, edge: Edge) -> Option<Self> {
        let hwnd = window::create_layered("", true, window::PASSIVE).ok()?;
        let k = m.scale;
        let font = look.font(12.5, Weight::Regular);
        let name = fit(name, &font, k, 260.0);
        let (tw, th) = measure(&name, &font, k, None);
        let (w, h) = (((tw + 22.0) * k).ceil() as i32, ((th + 12.0) * k).ceil() as i32);
        let mut bmp = Bitmap::new(w, h)?;
        let l = look.clone();
        bmp.draw(w, h, k, |c| {
            let r = Rect::new(0.0, 0.0, w as f32 / k, h as f32 / k);
            let round = l.radius.min(9.0);
            c.fill(r, round, l.surface.with_alpha(0.98));
            c.stroke(r, round, 1.0, l.text.with_alpha(0.12));
            c.text_center(&name, &font, r, l.text);
        });
        let (x, y) = place(from, edge, m, w, h);
        bmp.present(hwnd, x, y, w, h, 255);
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        Some(Self { hwnd, key, tiles: Vec::new(), scale: k, bitmap: None, layered: true })
    }

    pub fn windows(key: u64, list: &[isize], look: &Look, m: &Monitor, from: RECT, edge: Edge) -> Option<Self> {
        let k = m.scale;
        let ex = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
        let hwnd = window::create(window::SURFACE_CLASS, "", ex, WS_POPUP, RECT::default(), window::PASSIVE).ok()?;
        let mut me = Self { hwnd, key, tiles: Vec::new(), scale: k, bitmap: None, layered: false };
        let room = (m.bounds.right - m.bounds.left) as f32 / k - 16.0;
        let mut x = GAP;
        for h in list.iter().take(5) {
            let Ok(thumb) = (unsafe { DwmRegisterThumbnail(hwnd, wins::hwnd(*h)) }) else { continue };
            let s = unsafe { DwmQueryThumbnailSourceSize(thumb) }.unwrap_or(SIZE { cx: 160, cy: 100 });
            let (sw, sh) = (s.cx.max(1) as f32, s.cy.max(1) as f32);
            let fit = (210.0 / sw).min(130.0 / sh);
            let (w, th) = ((sw * fit).max(120.0), (sh * fit).max(40.0));
            if !me.tiles.is_empty() && x + w + GAP > room {
                unsafe {
                    let _ = DwmUnregisterThumbnail(thumb);
                }
                break;
            }
            me.tiles.push(Tile { hwnd: *h, rect: Rect::new(x, HEAD, w, th), thumb });
            x += w + GAP;
        }
        if me.tiles.is_empty() {
            return None;
        }
        let tall = me.tiles.iter().map(|t| t.rect.h).fold(0.0, f32::max);
        let (w, h) = ((x * k).ceil() as i32, ((HEAD + tall + GAP) * k).ceil() as i32);
        let mut bmp = Bitmap::new(w, h)?;
        let font = look.font(12.0, Weight::Regular);
        bmp.draw(w, h, k, |c| {
            c.fill(Rect::new(0.0, 0.0, w as f32 / k, h as f32 / k), 0.0, look.surface.with_alpha(1.0));
            for t in &mut me.tiles {
                t.rect.h = tall;
                let name = fit(&wins::title(wins::hwnd(t.hwnd)), &font, k, t.rect.w - 28.0);
                c.text(&name, &font, t.rect.x + 2.0, 7.0, look.text);
                c.text_center("\u{E8BB}", &Font::new(ICONS, 9.0), Rect::new(t.rect.right() - 20.0, 5.0, 20.0, 20.0), look.muted);
                c.fill(t.rect, 0.0, look.text.with_alpha(0.05));
            }
        });
        me.bitmap = Some(bmp);
        for t in &me.tiles {
            let s = unsafe { DwmQueryThumbnailSourceSize(t.thumb) }.unwrap_or(SIZE { cx: 160, cy: 100 });
            let fit = (t.rect.w / s.cx.max(1) as f32).min(t.rect.h / s.cy.max(1) as f32);
            let (tw, th) = (s.cx as f32 * fit, s.cy as f32 * fit);
            let r = Rect::new(t.rect.cx() - tw / 2.0, t.rect.cy() - th / 2.0, tw, th);
            let p = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
                rcDestination: RECT { left: (r.x * k) as i32, top: (r.y * k) as i32, right: (r.right() * k) as i32, bottom: (r.bottom() * k) as i32 },
                opacity: 255,
                fVisible: true.into(),
                ..Default::default()
            };
            unsafe {
                let _ = DwmUpdateThumbnailProperties(t.thumb, &p);
            }
        }
        let (x, y) = place(from, edge, m, w, h);
        unsafe {
            let round = DWMWCP_ROUND.0;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const i32 as _, 4);
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        me.paint();
        Some(me)
    }

    pub fn paint(&self) {
        if self.layered {
            return;
        }
        if let Some(b) = &self.bitmap {
            unsafe {
                let dc = GetDC(Some(self.hwnd));
                b.blit(dc);
                ReleaseDC(Some(self.hwnd), dc);
            }
        }
    }

    pub fn click(&self, x: i32, y: i32) -> Option<(isize, bool)> {
        let (x, y) = (x as f32 / self.scale, y as f32 / self.scale);
        let t = self.tiles.iter().find(|t| x >= t.rect.x && x < t.rect.right())?;
        Some((t.hwnd, y < HEAD && x > t.rect.right() - 24.0))
    }
}

impl Drop for Previews {
    fn drop(&mut self) {
        for t in &self.tiles {
            unsafe {
                let _ = DwmUnregisterThumbnail(t.thumb);
            }
        }
        window::destroy(self.hwnd);
    }
}
