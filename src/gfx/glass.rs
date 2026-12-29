use super::canvas::{Color, cover_rect};
use super::image::Image;
use super::text::Font;
use crate::model::Rect;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq)]
pub struct Pane {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub radius: f32,
    pub scale: f32,
    pub tint: [Color; 2],
    pub angle: f32,
    pub strength: f32,
    pub rim: f32,
    pub frost: f32,
    pub text: Color,
}

pub struct View<'a> {
    pub img: &'a Image,
    pub step: f32,
    pub left: f32,
    pub top: f32,
    pub room: Rect,
}

#[derive(Clone, PartialEq)]
pub enum Piece {
    Pane(Pane),
    Word { text: String, font: Font, scale: f32, ink: Color, x: i32, y: i32 },
}

struct Kept {
    piece: Piece,
    img: Rc<Image>,
    used: Cell<bool>,
}

pub struct Behind {
    pub img: Rc<Image>,
    pub at: (i32, i32),
    pub size: (i32, i32),
    kept: RefCell<Vec<Kept>>,
}

impl Behind {
    pub fn new(img: Rc<Image>, size: (i32, i32), at: (i32, i32)) -> Self {
        Self { img, at, size, kept: RefCell::default() }
    }

    pub fn fits(&self, img: &Rc<Image>, size: (i32, i32), at: (i32, i32)) -> bool {
        Rc::ptr_eq(&self.img, img) && self.size == size && self.at == at
    }

    pub fn tidy(&self) {
        self.kept.borrow_mut().retain(|k| k.used.replace(false));
    }

    pub fn piece(&self, piece: Piece, make: impl FnOnce(&View) -> Image) -> Rc<Image> {
        if let Some(k) = self.kept.borrow().iter().find(|k| k.piece == piece) {
            k.used.set(true);
            return k.img.clone();
        }
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        let (x, y) = (self.at.0 as f32, self.at.1 as f32);
        let part = cover_rect(&self.img, Rect::new(0.0, 0.0, w, h));
        let step = part.w / w;
        let view = View { img: &self.img, step, left: part.x + x * step, top: part.y + y * step, room: Rect::new(-x, -y, w, h) };
        let img = Rc::new(make(&view));
        self.kept.borrow_mut().push(Kept { piece, img: img.clone(), used: Cell::new(true) });
        img
    }
}

impl View<'_> {
    fn at(&self, x: f32, y: f32, c: usize) -> f32 {
        let (w, h) = (self.img.w as usize, self.img.h as usize);
        let x = (self.left + x * self.step - 0.5).clamp(0.0, (w - 1) as f32);
        let y = (self.top + y * self.step - 0.5).clamp(0.0, (h - 1) as f32);
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
        let get = |x: usize, y: usize| self.img.data[(y * w + x) * 4 + 2 - c] as f32 / 255.0;
        blend(get(x0, y0), get(x1, y0), get(x0, y1), get(x1, y1), x - x0 as f32, y - y0 as f32)
    }
}

struct Sheet {
    w: usize,
    h: usize,
    grow: f32,
    step: f32,
    px: Vec<[f32; 3]>,
}

impl Sheet {
    fn behind(v: &View, p: Rect, frost: f32) -> Self {
        let step = (frost / 3.0).floor().clamp(1.0, 5.0);
        let r = (frost / step).round().max(1.0) as usize;
        let grow = 2.0 * frost + 2.0 * step;
        let (w, h) = (((p.w + 2.0 * grow) / step).ceil() as usize + 1, ((p.h + 2.0 * grow) / step).ceil() as usize + 1);
        let mut px = Vec::with_capacity(w * h);
        for y in 0..h {
            let sy = p.y - grow + (y as f32 + 0.5) * step;
            for x in 0..w {
                let sx = p.x - grow + (x as f32 + 0.5) * step;
                px.push([0, 1, 2].map(|c| v.at(sx, sy, c)));
            }
        }
        let mut line = Vec::with_capacity(w.max(h));
        for _ in 0..2 {
            for y in 0..h {
                smear(&mut px, y * w, 1, w, r, &mut line);
            }
            for x in 0..w {
                smear(&mut px, x, w, h, r, &mut line);
            }
        }
        Self { w, h, grow, step, px }
    }

    fn at(&self, x: f32, y: f32) -> [f32; 3] {
        let x = ((x + self.grow) / self.step - 0.5).clamp(0.0, (self.w - 1) as f32);
        let y = ((y + self.grow) / self.step - 0.5).clamp(0.0, (self.h - 1) as f32);
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let [a, b, c, d] = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)].map(|(x, y)| self.px[y * self.w + x]);
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        [0, 1, 2].map(|i| blend(a[i], b[i], c[i], d[i], fx, fy))
    }
}

fn blend(a: f32, b: f32, c: f32, d: f32, fx: f32, fy: f32) -> f32 {
    let top = a + (b - a) * fx;
    let low = c + (d - c) * fx;
    top + (low - top) * fy
}

fn smear(px: &mut [[f32; 3]], from: usize, step: usize, len: usize, r: usize, line: &mut Vec<[f32; 3]>) {
    line.clear();
    line.extend((0..len).map(|i| px[from + i * step]));
    let get = |i: isize| line[i.clamp(0, len as isize - 1) as usize];
    let r = r as isize;
    let share = 1.0 / (2 * r + 1) as f32;
    let mut sum = [0.0f32; 3];
    for i in -r..=r {
        let v = get(i);
        (0..3).for_each(|c| sum[c] += v[c]);
    }
    for i in 0..len as isize {
        px[from + i as usize * step] = sum.map(|s| s * share);
        let (new, old) = (get(i + r + 1), get(i - r));
        (0..3).for_each(|c| sum[c] += new[c] - old[c]);
    }
}

fn edge(x: f32, y: f32, r: Rect, round: f32) -> (f32, f32, f32) {
    let (dx, dy) = (x - r.cx(), y - r.cy());
    let (qx, qy) = (dx.abs() - (r.w / 2.0 - round), dy.abs() - (r.h / 2.0 - round));
    if qx > 0.0 && qy > 0.0 {
        let d = (qx * qx + qy * qy).sqrt();
        return (round - d, qx / d * dx.signum(), qy / d * dy.signum());
    }
    if qx > qy { (round - qx, dx.signum(), 0.0) } else { (round - qy, 0.0, dy.signum()) }
}

fn luma(c: [f32; 3]) -> f32 {
    c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114
}

fn readable(soft: &Sheet, p: &Pane) -> (f32, f32) {
    let n = soft.px.len() as f32;
    let mean = soft.px.iter().map(|c| luma(*c)).sum::<f32>() / n;
    let spread = (soft.px.iter().map(|c| (luma(*c) - mean).powi(2)).sum::<f32>() / n).sqrt();
    let tint = p.tint[0].luma();
    if p.text.luma() > 0.5 {
        let (goal, worst) = (0.5, mean + spread + (tint - mean - spread) * p.strength);
        return (p.strength, if tint < goal { (goal / worst.max(goal)).max(0.4) } else { 1.0 });
    }
    let (worst, goal) = (mean - spread, 0.66);
    let off = worst < goal && tint > goal;
    (if off { p.strength.max(((goal - worst) / (tint - worst)).min(0.86)) } else { p.strength }, 1.0)
}

pub fn render(v: &View, p: &Pane) -> Image {
    let mut out = Image::blank(p.w.max(1) as u32, p.h.max(1) as u32);
    if p.w < 1 || p.h < 1 || v.img.w == 0 || v.img.h == 0 {
        return out;
    }
    let (w, h, k) = (p.w as f32, p.h as f32, p.scale);
    let short = w.min(h);
    let frost = ((0.5 + 14.0 * p.frost) * k).min(short * 0.12 + 14.0 * k * (p.frost - 0.5).max(0.0)).round().max(1.0);
    let soft = Sheet::behind(v, Rect::new(p.x as f32, p.y as f32, w, h), frost);
    let (strength, dim) = readable(&soft, p);
    let clearest = 0.92 * (1.0 - (p.frost / 0.8).powi(2)).max(0.0);

    let bevel = (30.0 * k).min(short * 0.5);
    let bend = (38.0 * k).min(short * 0.6);
    let far = 4.0 * bevel;
    let (l, t, r, b) = (p.x as f32, p.y as f32, p.x as f32 + w, p.y as f32 + h);
    let stretch = |touches: bool| if touches { far } else { 0.0 };
    let (sl, st) = (stretch(l <= v.room.x + 1.0), stretch(t <= v.room.y + 1.0));
    let (sr, sb) = (stretch(r >= v.room.right() - 1.0), stretch(b >= v.room.bottom() - 1.0));
    let lens = Rect::new(-sl, -st, w + sl + sr, h + st + sb);
    let shape = Rect::new(0.0, 0.0, w, h);
    let round = p.radius.min(short / 2.0);
    let curve = round.max(bevel).min(lens.w.min(lens.h) / 2.0);
    let calm = lens.inset(curve);
    let (ax, ay) = (p.angle.to_radians().cos(), p.angle.to_radians().sin());
    let reach = (w * ax.abs() + h * ay.abs()).max(1.0);
    let line = 0.62 * k * p.rim.clamp(0.0, 4.0).max(0.6);
    let shine = if p.rim > 0.0 { 1.0 } else { 0.0 };
    let bright = if p.tint[0].luma() > 0.5 { 0.95 } else { 0.8 };

    let rich_by = 1.3 + 1.1 * (1.0 - dim);
    let paint = |y: usize, row: &mut [u8]| {
        for x in 0..p.w as usize {
            let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
            let inner = calm.contains(cx, cy);
            let line_at = if inner { bevel } else { edge(cx, cy, shape, round).0 };
            let cover = (line_at + 0.5).clamp(0.0, 1.0);
            if cover <= 0.0 {
                continue;
            }
            let (deep, nx, ny) = if inner { (bevel, 0.0, 0.0) } else { edge(cx, cy, lens, curve) };
            let near = (1.0 - deep / bevel).clamp(0.0, 1.0);
            let c = if near > 0.0 {
                let push = bend * (1.0 - (1.0 - near * near).sqrt());
                let clear = clearest * near * near * (3.0 - 2.0 * near);
                let mut c = [0.0; 3];
                for (i, split) in [1.14, 1.0, 0.86].into_iter().enumerate() {
                    let (sx, sy) = (cx - nx * push * split, cy - ny * push * split);
                    let s = soft.at(sx, sy)[i];
                    c[i] = s + (v.at(l + sx, t + sy, i) - s) * clear;
                }
                c
            } else {
                soft.at(cx, cy)
            };
            let mut c = c;
            let grey = luma(c);
            let along = (((cx - w / 2.0) * ax + (cy - h / 2.0) * ay) / reach + 0.5).clamp(0.0, 1.0);
            let tint = p.tint[0].mix(p.tint[1], along);
            let mix = strength * (1.0 - 0.3 * near * near);
            for (v, t) in c.iter_mut().zip([tint.r, tint.g, tint.b]) {
                let rich = grey + (*v - grey) * rich_by;
                *v = (rich + (t - rich) * mix) * dim;
            }
            let facing = -(nx * 0.62 + ny * 0.785);
            let shade = 0.12 * near.powi(2) * (-facing).max(0.0);
            let glow = 0.13 * near.powi(4) * (0.35 + 0.65 * facing.max(0.0)) + 0.05 * (1.0 - cy / h).powi(3);
            let band = if inner { 0.0 } else { (-((edge(cx, cy, lens, round).0 - line) / line).powi(2)).exp() };
            let spark = ((facing.abs() - 0.8) / 0.2).clamp(0.0, 1.0);
            let spark = spark * spark * (3.0 - 2.0 * spark);
            let rim = shine * bright * band * (0.2 + 0.22 * facing.abs().powf(1.5) + 0.5 * spark) * if facing > 0.0 { 1.0 } else { 0.8 };
            let light = (glow + rim).min(1.0);
            let grain = ((x * 13 + y * 37 + (x * y) % 11) % 17) as f32 / 17.0 - 0.5;
            let at = x * 4;
            for i in 0..3 {
                let v = (c[i] * (1.0 - shade)).clamp(0.0, 1.0);
                let v = v + (1.0 - v) * light;
                row[at + 2 - i] = ((v * 255.0 + grain).clamp(0.0, 255.0) * cover + 0.5) as u8;
            }
            row[at + 3] = (cover * 255.0 + 0.5) as u8;
        }
    };
    let row = p.w as usize * 4;
    let hands = if p.w * p.h > 40_000 { std::thread::available_parallelism().map_or(1, |n| n.get()).min(4) } else { 1 };
    let share = (p.h as usize).div_ceil(hands);
    let work = |n: usize, part: &mut [u8]| part.chunks_exact_mut(row).enumerate().for_each(|(i, line)| paint(n * share + i, line));
    if hands == 1 {
        work(0, &mut out.data);
    } else {
        std::thread::scope(|s| {
            for (n, part) in out.data.chunks_mut(share * row).enumerate() {
                let work = &work;
                s.spawn(move || work(n, part));
            }
        });
    }
    out
}

pub fn word(v: &View, at: (i32, i32), size: (usize, usize), mask: &[u8], px: f32, ink: Color) -> Image {
    let (w, h) = size;
    let mut out = Image::blank(w as u32, h as u32);
    if w == 0 || h == 0 || v.img.w == 0 || v.img.h == 0 {
        return out;
    }
    let bevel = (px * 0.02).round().max(1.0) as usize;
    let mut rise: Vec<[f32; 3]> = mask.iter().map(|m| [*m as f32 / 255.0; 3]).collect();
    let mut line = Vec::with_capacity(w.max(h));
    for _ in 0..2 {
        (0..h).for_each(|y| smear(&mut rise, y * w, 1, w, bevel, &mut line));
        (0..w).for_each(|x| smear(&mut rise, x, w, h, bevel, &mut line));
    }
    let soft = Sheet::behind(v, Rect::new(at.0 as f32, at.1 as f32, w as f32, h as f32), (px * 0.03).round().max(1.0));
    let light = ink.luma() > 0.5;
    let (tint, body, shine) = if light { (Color::WHITE, 0.4, 0.9) } else { (Color::BLACK, 0.46, 0.5) };
    let high = |x: usize, y: usize| rise[y.min(h - 1) * w + x.min(w - 1)][0];
    for y in 0..h {
        for x in 0..w {
            let cover = mask[y * w + x] as f32 / 255.0;
            if cover <= 0.0 {
                continue;
            }
            let (gx, gy) = (high(x + 1, y) - high(x.saturating_sub(1), y), high(x, y + 1) - high(x, y.saturating_sub(1)));
            let steep = (gx * gx + gy * gy).sqrt().max(1e-5);
            let near = (steep * bevel as f32 * 1.15).min(1.0).powi(2);
            let (nx, ny) = (-gx / steep, -gy / steep);
            let push = px * 0.09 * near;
            let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
            let mut c = [1.16, 1.0, 0.84].map(|s| (cx - nx * push * s, cy - ny * push * s));
            let c: [f32; 3] = std::array::from_fn(|i| {
                let (sx, sy) = std::mem::take(&mut c[i]);
                let s = soft.at(sx, sy)[i];
                s + (v.at(at.0 as f32 + sx, at.1 as f32 + sy, i) - s) * 0.35
            });
            let grey = luma(c);
            let facing = -(nx * 0.55 + ny * 0.835);
            let rim = shine * near * near * (0.12 + 0.88 * facing.abs().powf(1.5)) * if facing > 0.0 { 1.0 } else { 0.6 };
            let fall = 0.16 * (1.0 - cy / h as f32);
            let mixed = [tint.r, tint.g, tint.b];
            let spot = (y * w + x) * 4;
            for i in 0..3 {
                let rich = grey + (c[i] - grey) * 1.25;
                let v = (rich + (mixed[i] - rich) * (body + fall)).clamp(0.0, 1.0);
                let v = v + (1.0 - v) * rim;
                out.data[spot + 2 - i] = (v * cover * 255.0 + 0.5) as u8;
            }
            out.data[spot + 3] = (cover * 255.0 + 0.5) as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pane(strength: f32, text: Color) -> Pane {
        Pane { x: 10, y: 10, w: 80, h: 40, radius: 20.0, scale: 1.0, tint: [Color::WHITE; 2], angle: 0.0, strength, rim: 1.0, frost: 0.2, text }
    }

    #[test]
    fn corners_are_cut_and_the_middle_is_solid() {
        let img = Image { w: 100, h: 60, data: vec![120; 100 * 60 * 4] };
        let view = View { img: &img, step: 1.0, left: 0.0, top: 0.0, room: Rect::new(0.0, 0.0, 100.0, 60.0) };
        let out = render(&view, &pane(0.2, Color::BLACK));
        assert_eq!((out.w, out.h, out.data[3]), (80, 40, 0));
        assert_eq!(out.data[(20 * 80 + 40) * 4 + 3], 255);
    }

    #[test]
    fn dark_text_gets_a_bright_enough_pane() {
        let img = Image { w: 100, h: 60, data: vec![10; 100 * 60 * 4] };
        let view = View { img: &img, step: 1.0, left: 0.0, top: 0.0, room: Rect::new(0.0, 0.0, 100.0, 60.0) };
        let out = render(&view, &pane(0.1, Color::BLACK));
        assert!(out.data[(20 * 80 + 40) * 4] > 150);
    }

    #[test]
    fn a_pane_is_only_worked_out_once() {
        let img = Rc::new(Image { w: 100, h: 60, data: vec![90; 100 * 60 * 4] });
        let b = Behind::new(img, (200, 120), (5, 5));
        let make = |b: &Behind| b.piece(Piece::Pane(pane(0.2, Color::BLACK)), |v| render(v, &pane(0.2, Color::BLACK)));
        let first = make(&b);
        assert!(Rc::ptr_eq(&first, &make(&b)));
        b.tidy();
        b.tidy();
        assert!(!Rc::ptr_eq(&first, &make(&b)));
    }
}
