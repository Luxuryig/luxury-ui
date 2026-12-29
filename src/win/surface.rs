use crate::gfx::{Canvas, Image};
use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};

pub struct Bitmap {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    pub w: i32,
    pub h: i32,
}

impl Bitmap {
    pub fn new(w: i32, h: i32) -> Option<Self> {
        if w <= 0 || h <= 0 || w > 32_000 || h > 32_000 {
            return None;
        }
        unsafe {
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            let dc = CreateCompatibleDC(None);
            let old = SelectObject(dc, bmp.into());
            Some(Self { dc, bmp, old, bits: bits as *mut u8, w, h })
        }
    }

    pub fn bytes(&mut self) -> &mut [u8] {
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, self.w as usize * self.h as usize * 4)
        }
    }

    pub fn draw(&mut self, w: i32, h: i32, scale: f32, f: impl FnOnce(&mut Canvas)) {
        self.paint(w, h, scale, None, f);
    }

    pub fn touch_up(&mut self, scale: f32, f: impl FnOnce(&mut Canvas)) {
        let (w, h) = (self.w as u32, self.h as u32);
        if let Some(mut c) = Canvas::new(self.bytes(), w, h, scale) {
            f(&mut c);
        }
    }

    pub fn draw_over(&mut self, base: &Image, scale: f32, f: impl FnOnce(&mut Canvas)) {
        self.paint(self.w, self.h, scale, Some(base), f);
    }

    fn paint(&mut self, w: i32, h: i32, scale: f32, base: Option<&Image>, f: impl FnOnce(&mut Canvas)) {
        let stride = self.w as u32;
        let rows = h.min(self.h) as u32;
        let used = stride as usize * rows as usize * 4;
        let bytes = &mut self.bytes()[..used];
        if let Some(b) = base.filter(|b| b.data.len() == used) {
            bytes.copy_from_slice(&b.data);
        } else {
            bytes.fill(0);
        }
        if let Some(mut c) = Canvas::new(bytes, stride, rows, scale) {
            c.limit(w as f32, rows as f32);
            f(&mut c);
        }
    }

    pub fn copy(&mut self) -> Image {
        Image { w: self.w as u32, h: self.h as u32, data: self.bytes().to_vec() }
    }

    pub fn present(&self, hwnd: HWND, x: i32, y: i32, w: i32, h: i32, alpha: u8) {
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8 };
        let (at, size, src) = (POINT { x, y }, SIZE { cx: w.min(self.w), cy: h.min(self.h) }, POINT::default());
        unsafe {
            if let Err(e) = UpdateLayeredWindow(hwnd, None, Some(&at), Some(&size), Some(self.dc), Some(&src), COLORREF(0), Some(&blend), ULW_ALPHA) {
                crate::store::log("present", e);
            }
        }
    }

    pub fn seen(area: RECT) -> Option<Image> {
        let mut b = Self::new(area.right - area.left, area.bottom - area.top)?;
        let taken = unsafe {
            let _ = DwmFlush();
            let screen = GetDC(None);
            let r = BitBlt(b.dc, 0, 0, b.w, b.h, Some(screen), area.left, area.top, SRCCOPY);
            ReleaseDC(None, screen);
            r
        };
        taken.inspect_err(|e| crate::store::log("glass", e)).ok()?;
        let mut img = b.copy();
        img.data.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        Some(img)
    }

    pub fn blit(&self, to: HDC) {
        unsafe {
            let _ = BitBlt(to, 0, 0, self.w, self.h, Some(self.dc), 0, 0, SRCCOPY);
        }
    }
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}
