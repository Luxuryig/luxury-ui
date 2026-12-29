use super::depth::Front;
use super::glass::{self, Behind, Pane, Piece, View};
use super::image::Image;
use super::text::{self, Font};
use crate::model::Rect;
use std::rc::Rc;
use tiny_skia as sk;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const WHITE: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
    pub const BLACK: Color = Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
    pub const CLEAR: Color = Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };

    pub const fn rgb(v: u32) -> Self {
        Self {
            r: (v >> 16 & 255) as f32 / 255.0,
            g: (v >> 8 & 255) as f32 / 255.0,
            b: (v & 255) as f32 / 255.0,
            a: 1.0,
        }
    }
    pub fn hex(s: &str) -> Self {
        let body = s.trim_start_matches('#');
        let Ok(v) = u32::from_str_radix(body, 16) else { return Self::CLEAR };
        let c = Self::rgb(v);
        if body.len() == 8 { c.with_alpha((v >> 24) as f32 / 255.0) } else { c }
    }
    pub fn to_hex(self) -> String {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        match q(self.a) {
            255 => format!("#{:02X}{:02X}{:02X}", q(self.r), q(self.g), q(self.b)),
            a => format!("#{a:02X}{:02X}{:02X}{:02X}", q(self.r), q(self.g), q(self.b)),
        }
    }
    pub const fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }
    pub fn fade(self, k: f32) -> Self {
        Self { a: self.a * k, ..self }
    }
    pub fn mix(self, o: Color, k: f32) -> Self {
        let f = |a: f32, b: f32| a + (b - a) * k;
        Self { r: f(self.r, o.r), g: f(self.g, o.g), b: f(self.b, o.b), a: f(self.a, o.a) }
    }
    pub fn luma(self) -> f32 {
        0.299 * self.r + 0.587 * self.g + 0.114 * self.b
    }
    pub fn contrast(self, o: Color) -> f32 {
        let light = |c: Color| {
            let f = |v: f32| if v <= 0.04 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
            0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
        };
        let (a, b) = (light(self), light(o));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    pub fn clear_on(self, back: &[Color], goal: f32) -> Color {
        let worst = |c: Color| back.iter().map(|b| c.contrast(*b)).fold(f32::MAX, f32::min);
        let end = if worst(Color::WHITE) > worst(Color::rgb(0)) { Color::WHITE } else { Color::rgb(0) };
        (0..=20).map(|n| Color::hex(&self.mix(end, n as f32 / 20.0).to_hex())).find(|c| worst(*c) >= goal).unwrap_or(end)
    }
    pub fn readable(self) -> Color {
        if self.luma() > 0.55 { Color::rgb(0x1A1012) } else { Color::WHITE }
    }
    pub fn from_hsv(h: f32, s: f32, v: f32) -> Self {
        let f = |n: f32| {
            let k = (n + h / 60.0) % 6.0;
            v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
        };
        Self { r: f(5.0), g: f(3.0), b: f(1.0), a: 1.0 }
    }
    pub fn to_hsv(self) -> (f32, f32, f32) {
        let (r, g, b) = (self.r, self.g, self.b);
        let max = r.max(g).max(b);
        let d = max - r.min(g).min(b);
        let h = if d == 0.0 {
            0.0
        } else if max == r {
            60.0 * ((g - b) / d).rem_euclid(6.0)
        } else if max == g {
            60.0 * ((b - r) / d + 2.0)
        } else {
            60.0 * ((r - g) / d + 4.0)
        };
        (h, if max == 0.0 { 0.0 } else { d / max }, max)
    }
    fn sk(self) -> sk::Color {
        let c = |v: f32| v.clamp(0.0, 1.0);
        sk::Color::from_rgba(c(self.b), c(self.g), c(self.r), c(self.a)).unwrap_or(sk::Color::TRANSPARENT)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paint {
    Solid(Color),
    Linear(Color, Color, f32),
}

impl From<Color> for Paint {
    fn from(c: Color) -> Self {
        Paint::Solid(c)
    }
}

impl Paint {
    pub fn fade(self, k: f32) -> Self {
        match self {
            Paint::Solid(c) => Paint::Solid(c.fade(k)),
            Paint::Linear(a, b, g) => Paint::Linear(a.fade(k), b.fade(k), g),
        }
    }
    pub fn first(self) -> Color {
        match self {
            Paint::Solid(c) | Paint::Linear(c, _, _) => c,
        }
    }
    fn axis(angle: f32, r: Rect) -> (sk::Point, sk::Point) {
        let (s, c) = angle.to_radians().sin_cos();
        let (dx, dy) = (c * r.w / 2.0, s * r.h / 2.0);
        (sk::Point::from_xy(r.cx() - dx, r.cy() - dy), sk::Point::from_xy(r.cx() + dx, r.cy() + dy))
    }
    fn shader(self, r: Rect) -> sk::Shader<'static> {
        match self {
            Paint::Solid(c) => sk::Shader::SolidColor(c.sk()),
            Paint::Linear(a, b, angle) => {
                let (p, q) = Self::axis(angle, r);
                let stops = vec![sk::GradientStop::new(0.0, a.sk()), sk::GradientStop::new(1.0, b.sk())];
                sk::LinearGradient::new(p, q, stops, sk::SpreadMode::Pad, sk::Transform::identity()).unwrap_or(sk::Shader::SolidColor(a.sk()))
            }
        }
    }
    fn at(self, r: Rect, x: f32, y: f32) -> Color {
        match self {
            Paint::Solid(c) => c,
            Paint::Linear(a, b, angle) => {
                let (p, q) = Self::axis(angle, r);
                let (dx, dy) = (q.x - p.x, q.y - p.y);
                let len = (dx * dx + dy * dy).max(1e-3);
                a.mix(b, (((x - p.x) * dx + (y - p.y) * dy) / len).clamp(0.0, 1.0))
            }
        }
    }
}

fn rounded(r: Rect, radius: f32) -> Option<sk::Path> {
    let rect = sk::Rect::from_xywh(r.x, r.y, r.w, r.h)?;
    let q = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    if q < 0.1 {
        return Some(sk::PathBuilder::from_rect(rect));
    }
    let k = q * 0.447_715;
    let (l, t, rr, b) = (r.x, r.y, r.right(), r.bottom());
    let mut p = sk::PathBuilder::new();
    p.move_to(l + q, t);
    p.line_to(rr - q, t);
    p.cubic_to(rr - k, t, rr, t + k, rr, t + q);
    p.line_to(rr, b - q);
    p.cubic_to(rr, b - k, rr - k, b, rr - q, b);
    p.line_to(l + q, b);
    p.cubic_to(l + k, b, l, b - k, l, b - q);
    p.line_to(l, t + q);
    p.cubic_to(l, t + k, l + k, t, l + q, t);
    p.close();
    p.finish()
}

pub struct Canvas<'a> {
    pix: sk::PixmapMut<'a>,
    pub scale: f32,
    pub ox: f32,
    pub oy: f32,
    pub alpha: f32,
    pub behind: Option<Rc<Behind>>,
    clip: Rect,
    mask: Option<(Rect, sk::Mask)>,
}

impl<'a> Canvas<'a> {
    pub fn new(data: &'a mut [u8], w: u32, h: u32, scale: f32) -> Option<Self> {
        let pix = sk::PixmapMut::from_bytes(data, w, h)?;
        Some(Self { pix, scale, ox: 0.0, oy: 0.0, alpha: 1.0, behind: None, clip: Rect::new(0.0, 0.0, w as f32, h as f32), mask: None })
    }

    pub fn limit(&mut self, w: f32, h: f32) {
        self.clip = Rect::new(0.0, 0.0, w, h);
    }

    pub fn px(&self, r: Rect) -> Rect {
        Rect::new(r.x * self.scale + self.ox, r.y * self.scale + self.oy, r.w * self.scale, r.h * self.scale)
    }

    pub fn copy_part(&mut self, (x, y): (i32, i32), (w, h): (i32, i32)) -> Image {
        let (wide, high) = (self.pix.width() as i32, self.pix.height() as i32);
        let mut out = Image::blank(w.max(0) as u32, h.max(0) as u32);
        let data = self.pix.data_mut();
        let (left, right) = (x.max(0), (x + w).min(wide));
        for row in y.max(0)..(y + h).min(high) {
            if left < right {
                let (from, to) = ((row * wide + left) as usize * 4, ((row - y) * w + left - x) as usize * 4);
                let len = (right - left) as usize * 4;
                out.data[to..to + len].copy_from_slice(&data[from..from + len]);
            }
        }
        out
    }

    pub fn go_behind(&mut self, front: &Front, (x, y): (i32, i32), under: Option<&Image>) {
        let (wide, high) = (self.pix.width() as i32, self.pix.height() as i32);
        let data = self.pix.data_mut();
        for row in y.max(0)..(y + front.h).min(high) {
            for col in x.max(0)..(x + front.w).min(wide) {
                let m = front.at(col - x, row - y) as f32 / 255.0;
                if m > 0.0 {
                    let (at, from) = ((row * wide + col) as usize * 4, ((row - y) * front.w + col - x) as usize * 4);
                    for i in 0..4 {
                        let old = under.map_or(0.0, |u| u.data[from + i] as f32);
                        let now = data[at + i] as f32;
                        data[at + i] = (now + (old - now) * m + 0.5) as u8;
                    }
                }
            }
        }
    }

    pub fn push_clip(&mut self, r: Rect) -> Rect {
        let p = self.px(r);
        let (x, y) = (p.x.round(), p.y.round());
        let p = Rect::new(x, y, p.right().round() - x, p.bottom().round() - y);
        let old = self.clip;
        self.clip = old.intersect(&p);
        old
    }

    pub fn pop_clip(&mut self, old: Rect) {
        self.clip = old;
    }

    pub fn clipped<R>(&mut self, r: Rect, f: impl FnOnce(&mut Self) -> R) -> R {
        let old = self.push_clip(r);
        let out = f(self);
        self.pop_clip(old);
        out
    }

    pub fn sees(&self, x: f32, y: f32) -> bool {
        self.clip.contains(x * self.scale + self.ox, y * self.scale + self.oy)
    }

    pub fn shown(&self, r: Rect) -> Rect {
        self.clip.intersect(&self.px(r))
    }

    fn visible(&self, r: Rect) -> bool {
        let i = self.clip.intersect(&r);
        i.w > 0.0 && i.h > 0.0
    }

    fn needs_mask(&self, r: Rect) -> bool {
        r.x < self.clip.x || r.y < self.clip.y || r.right() > self.clip.right() || r.bottom() > self.clip.bottom()
    }

    fn prepare_mask(&mut self, bounds: Rect) -> bool {
        if !self.needs_mask(bounds) {
            return false;
        }
        let (w, h) = (self.pix.width(), self.pix.height());
        if self.clip.x <= 0.0 && self.clip.y <= 0.0 && self.clip.right() >= w as f32 && self.clip.bottom() >= h as f32 {
            return false;
        }
        if self.mask.as_ref().is_none_or(|(r, _)| *r != self.clip) {
            let mut m = match self.mask.take() {
                Some((_, mut m)) => {
                    m.clear();
                    m
                }
                None => match sk::Mask::new(w, h) {
                    Some(m) => m,
                    None => return false,
                },
            };
            if let Some(p) = rounded(self.clip, 0.0) {
                m.fill_path(&p, sk::FillRule::Winding, false, sk::Transform::identity());
            }
            self.mask = Some((self.clip, m));
        }
        true
    }

    fn fill_px(&mut self, path: &sk::Path, paint: Paint, box_: Rect) {
        let b = path.bounds();
        let bounds = Rect::new(b.x(), b.y(), b.width(), b.height());
        if !self.visible(bounds.inset(-1.0)) {
            return;
        }
        let p = sk::Paint { shader: paint.fade(self.alpha).shader(box_), anti_alias: true, ..Default::default() };
        let masked = self.prepare_mask(bounds.inset(-1.0));
        let mask = if masked { self.mask.as_ref().map(|m| &m.1) } else { None };
        self.pix.fill_path(path, &p, sk::FillRule::Winding, sk::Transform::identity(), mask);
    }

    pub fn fill(&mut self, r: Rect, radius: f32, paint: impl Into<Paint>) {
        let b = self.px(r);
        if let Some(p) = rounded(b, radius * self.scale) {
            self.fill_px(&p, paint.into(), b);
        }
    }

    pub fn stroke(&mut self, r: Rect, radius: f32, width: f32, paint: impl Into<Paint>) {
        let w = width * self.scale;
        if w <= 0.0 {
            return;
        }
        let b = self.px(r).inset(w / 2.0);
        if let Some(p) = rounded(b, (radius * self.scale - w / 2.0).max(0.0)) {
            self.stroke_px(&p, w, paint.into(), b, false);
        }
    }

    fn stroke_px(&mut self, path: &sk::Path, width: f32, paint: Paint, box_: Rect, round: bool) {
        let b = path.bounds();
        let bounds = Rect::new(b.x(), b.y(), b.width(), b.height()).inset(-width);
        if !self.visible(bounds) {
            return;
        }
        let p = sk::Paint { shader: paint.fade(self.alpha).shader(box_), anti_alias: true, ..Default::default() };
        let cap = if round { sk::LineCap::Round } else { sk::LineCap::Butt };
        let join = if round { sk::LineJoin::Round } else { sk::LineJoin::Miter };
        let s = sk::Stroke { width, line_cap: cap, line_join: join, ..Default::default() };
        let masked = self.prepare_mask(bounds);
        let mask = if masked { self.mask.as_ref().map(|m| &m.1) } else { None };
        self.pix.stroke_path(path, &p, &s, sk::Transform::identity(), mask);
    }

    pub fn polyline(&mut self, points: &[(f32, f32)], closed: bool, width: f32, paint: impl Into<Paint>) {
        if points.len() < 2 {
            return;
        }
        let mut b = sk::PathBuilder::new();
        for (i, (x, y)) in points.iter().enumerate() {
            let (x, y) = (x * self.scale + self.ox, y * self.scale + self.oy);
            if i == 0 { b.move_to(x, y) } else { b.line_to(x, y) }
        }
        if closed {
            b.close();
        }
        if let Some(p) = b.finish() {
            let q = p.bounds();
            let r = Rect::new(q.x(), q.y(), q.width().max(1.0), q.height().max(1.0));
            self.stroke_px(&p, width * self.scale, paint.into(), r, true);
        }
    }

    pub fn polygon(&mut self, points: &[(f32, f32)], paint: impl Into<Paint>) {
        let mut b = sk::PathBuilder::new();
        for (i, (x, y)) in points.iter().enumerate() {
            let (x, y) = (x * self.scale + self.ox, y * self.scale + self.oy);
            if i == 0 { b.move_to(x, y) } else { b.line_to(x, y) }
        }
        b.close();
        if let Some(p) = b.finish() {
            let r = p.bounds();
            self.fill_px(&p, paint.into(), Rect::new(r.x(), r.y(), r.width(), r.height()));
        }
    }

    pub fn curve(&mut self, points: &[(f32, f32)], width: f32, paint: impl Into<Paint>) {
        if points.len() < 2 {
            return;
        }
        let at = |p: (f32, f32)| (p.0 * self.scale + self.ox, p.1 * self.scale + self.oy);
        let mut b = sk::PathBuilder::new();
        let (x, y) = at(points[0]);
        b.move_to(x, y);
        for w in points.windows(2) {
            let ((ax, ay), (bx, by)) = (at(w[0]), at(w[1]));
            let mx = (ax + bx) / 2.0;
            b.cubic_to(mx, ay, mx, by, bx, by);
        }
        if let Some(p) = b.finish() {
            let q = p.bounds();
            let r = Rect::new(q.x(), q.y(), q.width().max(1.0), q.height().max(1.0));
            self.stroke_px(&p, width * self.scale, paint.into(), r, true);
        }
    }

    pub fn arc(&mut self, cx: f32, cy: f32, radius: f32, from: f32, sweep: f32, width: f32, paint: impl Into<Paint>) {
        let steps = ((sweep.abs() / 0.12).ceil() as usize).max(2);
        let pts: Vec<_> = (0..=steps)
            .map(|i| {
                let a = from + sweep * i as f32 / steps as f32;
                (cx + radius * a.cos(), cy + radius * a.sin())
            })
            .collect();
        self.curve_through(&pts, width, paint.into());
    }

    fn curve_through(&mut self, pts: &[(f32, f32)], width: f32, paint: Paint) {
        self.polyline(pts, false, width, paint);
    }

    pub fn shadow(&mut self, r: Rect, radius: f32, blur: f32, dy: f32, color: Color) {
        if color.a * self.alpha <= 0.002 || blur <= 0.0 {
            return;
        }
        let b = self.px(r.shift(0.0, dy));
        let blur = blur * self.scale;
        let q = (radius * self.scale).min(b.w / 2.0).min(b.h / 2.0);
        let area = b.inset(-blur).intersect(&self.clip);
        if area.w <= 0.0 || area.h <= 0.0 {
            return;
        }
        let stride = self.pix.width() as usize * 4;
        let c = [color.b, color.g, color.r];
        let top = color.a * self.alpha;
        let (cx, cy, hw, hh) = (b.cx(), b.cy(), b.w / 2.0 - q, b.h / 2.0 - q);
        let drop = dy * self.scale;
        let data = self.pix.data_mut();
        for y in area.y.floor() as usize..(area.bottom().ceil() as usize).min(data.len() / stride) {
            let py = ((y as f32 + 0.5 - cy).abs() - hh).max(0.0);
            let row = &mut data[y * stride..(y + 1) * stride];
            for x in area.x.floor() as usize..(area.right().ceil() as usize).min(stride / 4) {
                let px = ((x as f32 + 0.5 - cx).abs() - hw).max(0.0);
                let d = (px * px + py * py).sqrt() - q;
                let k = ((blur - d) / (2.0 * blur)).clamp(0.0, 1.0);
                let own = ((y as f32 + 0.5 - cy + drop).abs() - hh).max(0.0);
                let outside = ((px * px + own * own).sqrt() - q + 0.5).clamp(0.0, 1.0);
                let a = top * outside * k * k * (3.0 - 2.0 * k);
                if a > 0.002 {
                    blend(&mut row[x * 4..x * 4 + 4], c, a);
                }
            }
        }
    }

    pub fn image(&mut self, img: &Image, r: Rect, radius: f32, opacity: f32, cover: bool) {
        self.image_part(img, r, radius, opacity, if cover { cover_rect(img, r) } else { Rect::new(0.0, 0.0, img.w as f32, img.h as f32) });
    }

    pub fn image_part(&mut self, img: &Image, r: Rect, radius: f32, opacity: f32, part: Rect) {
        let b = self.px(r);
        if !self.visible(b) || part.w <= 0.0 || part.h <= 0.0 {
            return;
        }
        let (Some(src), Some(path)) = (sk::PixmapRef::from_bytes(&img.data, img.w, img.h), rounded(b, radius * self.scale)) else { return };
        let (kx, ky) = (b.w / part.w, b.h / part.h);
        let t = sk::Transform::from_row(kx, 0.0, 0.0, ky, b.x - part.x * kx, b.y - part.y * ky);
        let quality = if (kx - 1.0).abs() < 1e-3 && (ky - 1.0).abs() < 1e-3 { sk::FilterQuality::Nearest } else { sk::FilterQuality::Bilinear };
        let p = sk::Paint { shader: sk::Pattern::new(src, sk::SpreadMode::Pad, quality, (opacity * self.alpha).clamp(0.0, 1.0), t), anti_alias: radius > 0.0, ..Default::default() };
        let masked = self.prepare_mask(b);
        let mask = if masked { self.mask.as_ref().map(|m| &m.1) } else { None };
        self.pix.fill_path(&path, &p, sk::FillRule::Winding, sk::Transform::identity(), mask);
    }

    pub fn stamp(&mut self, img: &Image, x: f32, y: f32) {
        let part = Rect::new(0.0, 0.0, img.w as f32, img.h as f32);
        let k = self.scale;
        self.image_part(img, Rect::new((x - self.ox) / k, (y - self.oy) / k, part.w / k, part.h / k), 0.0, 1.0, part);
    }

    pub fn pane(&self, p: Pane) -> Option<Rc<Image>> {
        self.through(Piece::Pane(p), [p.x, p.y, p.w, p.h], |v| glass::render(v, &p))
    }

    pub fn glass_text(&mut self, s: &str, font: &Font, x: f32, y: f32, ink: Color) {
        let run = text::run(s, font, self.scale, None);
        let (px, py) = ((x * self.scale + self.ox).round() as i32 + run.mx, (y * self.scale + self.oy).round() as i32 + run.my);
        let piece = Piece::Word { text: s.into(), font: font.clone(), scale: self.scale, ink, x: px, y: py };
        let size = (run.mw as usize, run.mh as usize);
        let made = self.through(piece, [px, py, run.mw as i32, run.mh as i32], |v| glass::word(v, (px, py), size, &run.mask, font.size * self.scale, ink));
        let Some(img) = made else {
            self.text(s, font, x, y, ink);
            return;
        };
        let depth = (font.size * 0.02).max(1.0);
        for (drop, alpha) in [(depth * 0.5, 0.12), (depth, 0.1), (depth * 1.8, 0.06)] {
            self.text(s, font, x, y + drop, Color::BLACK.with_alpha(alpha));
        }
        self.stamp(&img, px as f32, py as f32);
    }

    fn through(&self, piece: Piece, area: [i32; 4], make: impl FnOnce(&View) -> Image) -> Option<Rc<Image>> {
        match &self.behind {
            Some(b) => Some(b.piece(piece, make)),
            None => self.under(area, make),
        }
    }

    fn under(&self, [x, y, pw, ph]: [i32; 4], make: impl FnOnce(&View) -> Image) -> Option<Rc<Image>> {
        let (w, h) = (self.pix.width() as i32, self.pix.height() as i32);
        let near = (32.0 * self.scale) as i32 + 4;
        let (l, t) = ((x - near).max(0), (y - near).max(0));
        let (r, b) = ((x + pw + near).min(w), (y + ph + near).min(h));
        if r <= l || b <= t {
            return None;
        }
        let data = self.pix.as_ref().data();
        let mut img = Image::blank((r - l) as u32, (b - t) as u32);
        let row = (r - l) as usize * 4;
        for (n, line) in img.data.chunks_exact_mut(row).enumerate() {
            let from = ((t as usize + n) * w as usize + l as usize) * 4;
            line.copy_from_slice(&data[from..from + row]);
        }
        let middle = (img.h as usize / 2 * img.w as usize + img.w as usize / 2) * 4 + 3;
        if img.data[middle] < 255 {
            return None;
        }
        let view = View { img: &img, step: 1.0, left: -l as f32, top: -t as f32, room: Rect::new(0.0, 0.0, w as f32, h as f32) };
        Some(Rc::new(make(&view)))
    }

    pub fn round_off(&mut self, r: Rect, radius: f32) {
        let b = self.px(r);
        let k = radius * self.scale;
        if k < 1.0 {
            return;
        }
        let (Some(inner), Some(outer)) = (rounded(b, k), sk::Rect::from_xywh(b.x, b.y, b.w, b.h)) else { return };
        let mut path = sk::PathBuilder::from_rect(outer);
        let mut both = sk::PathBuilder::new();
        both.push_path(&path);
        both.push_path(&inner);
        path = match both.finish() {
            Some(p) => p,
            None => return,
        };
        let mut paint = sk::Paint { anti_alias: true, ..Default::default() };
        paint.set_color(sk::Color::BLACK);
        self.pix.fill_path(&path, &paint, sk::FillRule::EvenOdd, sk::Transform::identity(), None);
    }

    pub fn copy_from(&mut self, img: &Image) {
        let data = self.pix.data_mut();
        if data.len() == img.data.len() {
            data.copy_from_slice(&img.data);
        }
    }

    pub fn text(&mut self, s: &str, font: &Font, x: f32, y: f32, paint: impl Into<Paint>) -> (f32, f32) {
        self.text_in(s, font, x, y, None, paint)
    }

    pub fn text_in(&mut self, s: &str, font: &Font, x: f32, y: f32, wrap: Option<f32>, paint: impl Into<Paint>) -> (f32, f32) {
        let run = text::run(s, font, self.scale, wrap);
        let paint = paint.into().fade(self.alpha);
        let (px, py) = ((x * self.scale + self.ox).round(), (y * self.scale + self.oy).round());
        let full = Rect::new(px, py, run.w, run.h);
        let (mx, my) = (px as i32 + run.mx, py as i32 + run.my);
        let (cl, ct, cr, cb) = (self.clip.x as i32, self.clip.y as i32, self.clip.right() as i32, self.clip.bottom() as i32);
        let stride = self.pix.width() as usize * 4;
        let dark = paint.first().luma() < 0.4;
        let data = self.pix.data_mut();
        for row in 0..run.mh as i32 {
            let ty = my + row;
            if ty < ct.max(0) || ty >= cb {
                continue;
            }
            for col in 0..run.mw as i32 {
                let tx = mx + col;
                if tx < cl.max(0) || tx >= cr {
                    continue;
                }
                let cov = run.mask[(row as u32 * run.mw + col as u32) as usize];
                if cov == 0 {
                    continue;
                }
                let mut k = cov as f32 / 255.0;
                if dark {
                    k = k.sqrt() * 0.4 + k * 0.6;
                }
                let c = paint.at(full, tx as f32, ty as f32);
                let at = ty as usize * stride + tx as usize * 4;
                if let Some(px) = data.get_mut(at..at + 4) {
                    blend(px, [c.b, c.g, c.r], c.a * k);
                }
            }
        }
        (run.w / self.scale, run.h / self.scale)
    }

    pub fn text_center(&mut self, s: &str, font: &Font, r: Rect, paint: impl Into<Paint>) {
        let (w, h) = text::measure(s, font, self.scale, None);
        self.text(s, font, r.cx() - w / 2.0, r.cy() - h / 2.0, paint);
    }
}

pub fn cover_rect(img: &Image, r: Rect) -> Rect {
    let (iw, ih) = (img.w as f32, img.h as f32);
    let k = (r.w / iw).max(r.h / ih).max(1e-6);
    let (w, h) = (r.w / k, r.h / k);
    Rect::new((iw - w) / 2.0, (ih - h) / 2.0, w, h)
}

fn blend(px: &mut [u8], c: [f32; 3], a: f32) {
    let inv = 1.0 - a;
    for i in 0..3 {
        px[i] = (c[i] * a * 255.0 + px[i] as f32 * inv + 0.5) as u8;
    }
    px[3] = (a * 255.0 + px[3] as f32 * inv + 0.5) as u8;
}
