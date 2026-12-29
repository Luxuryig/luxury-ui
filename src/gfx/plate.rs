use super::image::Image;

const SEEN: u8 = 26;
const FINE: usize = 3;

struct Ink {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    full: f32,
    mean: [f32; 3],
    edge: [f32; 3],
    pale: bool,
}

type Span = (usize, usize, usize, usize);

fn bounds(img: &Image, (l0, t0, r0, b0): Span) -> Option<Span> {
    let (mut l, mut t, mut r, mut b) = (r0, b0, 0, 0);
    for y in t0..b0 {
        for x in l0..r0 {
            if img.data[(y * img.w as usize + x) * 4 + 3] > SEEN {
                (l, t, r, b) = (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1));
            }
        }
    }
    (r > l && b > t).then_some((l, t, r, b))
}

fn inside_frame(img: &Image, (l, t, r, b): Span) -> Option<Span> {
    let gap = (r - l).min(b - t) / 16;
    if gap < 2 {
        return None;
    }
    let (l, t, r, b) = (l + gap, t + gap, r - gap, b - gap);
    let empty = |x: usize, y: usize| img.data[(y * img.w as usize + x) * 4 + 3] <= SEEN;
    let ring = (l..r).all(|x| empty(x, t) && empty(x, b - 1)) && (t..b).all(|y| empty(l, y) && empty(r - 1, y));
    if ring { bounds(img, (l, t, r, b)) } else { None }
}

fn study(img: &Image) -> Option<Ink> {
    let (w, h) = (img.w as usize, img.h as usize);
    let px = |x: usize, y: usize| &img.data[(y * w + x) * 4..(y * w + x) * 4 + 4];
    let all = bounds(img, (0, 0, w, h))?;
    let (l, t, r, b) = inside_frame(img, all).unwrap_or(all);
    let (bw, bh) = (r - l, b - t);
    let rim = (bw.min(bh) / 14).max(1);
    let (mut sum, mut all, mut side, mut sides) = ([0.0f32; 3], 0.0f32, [0.0f32; 3], 0.0f32);
    let (mut light, mut colour) = (0.0f32, 0.0f32);
    for y in t..b {
        for x in l..r {
            let p = px(x, y);
            let a = p[3] as f32 / 255.0;
            let c = [0, 1, 2].map(|i| p[i] as f32 / 255.0);
            (0..3).for_each(|i| sum[i] += c[i]);
            all += a;
            if a > 0.5 {
                let (hi, lo) = (c[0].max(c[1]).max(c[2]) / a, c[0].min(c[1]).min(c[2]) / a);
                light += lo;
                colour += hi - lo;
            }
            if a > 0.9 && (x < l + rim || x >= r - rim || y < t + rim || y >= b - rim) {
                (0..3).for_each(|i| side[i] += c[i] / a);
                sides += 1.0;
            }
        }
    }
    let mean = sum.map(|s| s / all.max(1e-3));
    Some(Ink {
        x: l as f32,
        y: t as f32,
        w: bw as f32,
        h: bh as f32,
        full: all / (bw * bh) as f32,
        mean,
        edge: if sides > 0.0 { side.map(|s| s / sides) } else { mean },
        pale: light / all.max(1.0) > 0.72 && colour / all.max(1.0) < 0.16,
    })
}

fn look(img: &Image, x: f32, y: f32) -> [f32; 4] {
    let (x, y) = (x - 0.5, y - 0.5);
    let (x0, y0) = (x.floor(), y.floor());
    let get = |x: f32, y: f32| {
        if x < 0.0 || y < 0.0 || x >= img.w as f32 || y >= img.h as f32 {
            return [0.0; 4];
        }
        let at = (y as usize * img.w as usize + x as usize) * 4;
        [0, 1, 2, 3].map(|i| img.data[at + i] as f32 / 255.0)
    };
    let [a, b, c, d] = [get(x0, y0), get(x0 + 1.0, y0), get(x0, y0 + 1.0), get(x0 + 1.0, y0 + 1.0)];
    let (fx, fy) = (x - x0, y - y0);
    [0, 1, 2, 3].map(|i| (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy)
}

fn squircle(x: f32, y: f32) -> f32 {
    (x.abs().powi(5) + y.abs().powi(5)).powf(0.2)
}

pub fn plate(img: &Image, side: u32) -> Image {
    let Some(ink) = study(img) else { return img.clone() };
    let n = side.max(16) as usize;
    let half = n as f32 / 2.0;
    let square = ink.w / ink.h;
    let bleeds = ink.full > 0.9 && (0.92..1.09).contains(&square);
    let [top, low] = if bleeds {
        [ink.edge; 2]
    } else if ink.pale {
        [[0.27, 0.23, 0.22], [0.12, 0.1, 0.09]]
    } else {
        let hint = |k: f32, c: f32| ink.mean.map(|m| k + (m - k) * c);
        [hint(1.0, 0.03), hint(0.96, 0.2)]
    };
    let span = if bleeds { 1.0 } else { 0.78 };
    let scale = (ink.w.max(ink.h) / (n as f32 * span)).max(0.4);
    let (ox, oy) = (ink.x + ink.w / 2.0 - half * scale, ink.y + ink.h / 2.0 - half * scale);
    let (sx, sy) = if bleeds { (ink.w / n as f32, ink.h / n as f32) } else { (scale, scale) };
    let (ox, oy) = if bleeds { (ink.x, ink.y) } else { (ox, oy) };
    let mut out = Image::blank(n as u32, n as u32);
    for y in 0..n {
        for x in 0..n {
            let (ux, uy) = ((x as f32 + 0.5 - half) / half, (y as f32 + 0.5 - half) / half);
            let far = squircle(ux, uy);
            let cover = ((1.0 - far) * half + 0.5).clamp(0.0, 1.0);
            if cover <= 0.0 {
                continue;
            }
            let mut c = [0.0f32; 4];
            let within = |x: f32, y: f32| x >= ink.x - 0.5 && y >= ink.y - 0.5 && x <= ink.x + ink.w + 0.5 && y <= ink.y + ink.h + 0.5;
            for j in 0..FINE {
                for i in 0..FINE {
                    let (fx, fy) = ((i as f32 + 0.5) / FINE as f32, (j as f32 + 0.5) / FINE as f32);
                    let (px, py) = (ox + (x as f32 + fx) * sx, oy + (y as f32 + fy) * sy);
                    if !within(px, py) {
                        continue;
                    }
                    let p = look(img, px, py);
                    (0..4).for_each(|k| c[k] += p[k] / (FINE * FINE) as f32);
                }
            }
            let down = (y as f32 + 0.5) / n as f32;
            let deep = (1.0 - far) * half;
            let line = (-(deep - 0.9).powi(2) / 1.1).exp();
            let shine = line * (0.12 + 0.34 * (-uy).max(0.0));
            let shade = line * 0.12 * uy.max(0.0);
            let at = (y * n + x) * 4;
            for k in 0..3 {
                let back = top[k] + (low[k] - top[k]) * down;
                let v = c[k] + back * (1.0 - c[3]);
                let v = (v + (1.0 - v) * shine) * (1.0 - shade);
                out.data[at + k] = (v.clamp(0.0, 1.0) * cover * 255.0 + 0.5) as u8;
            }
            out.data[at + 3] = (cover * 255.0 + 0.5) as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dot(n: u32, r: f32, c: [u8; 4]) -> Image {
        let mut img = Image::blank(n, n);
        for y in 0..n {
            for x in 0..n {
                let (dx, dy) = (x as f32 + 0.5 - n as f32 / 2.0, y as f32 + 0.5 - n as f32 / 2.0);
                if dx.abs().max(dy.abs()) < r {
                    let at = ((y * n + x) * 4) as usize;
                    img.data[at..at + 4].copy_from_slice(&c);
                }
            }
        }
        img
    }

    #[test]
    fn every_icon_gets_the_same_shape() {
        let small = plate(&dot(64, 8.0, [200, 40, 30, 255]), 64);
        let full = plate(&dot(64, 32.0, [200, 40, 30, 255]), 64);
        let alpha = |i: &Image| i.data.iter().skip(3).step_by(4).copied().collect::<Vec<_>>();
        assert_eq!(alpha(&small), alpha(&full));
        assert_eq!((small.data[3], small.data[(32 * 64 + 32) * 4 + 3]), (0, 255));
    }

    #[test]
    fn a_thin_frame_is_left_out() {
        let mut img = dot(64, 8.0, [10, 10, 200, 255]);
        for i in 0..64usize {
            for (x, y) in [(i, 0), (i, 63), (0, i), (63, i)] {
                img.data[(y * 64 + x) * 4 + 3] = 255;
            }
        }
        assert_eq!(study(&img).map(|i| (i.w, i.h)), Some((16.0, 16.0)));
    }

    #[test]
    fn an_empty_icon_stays_empty() {
        assert!(plate(&Image::blank(32, 32), 32).data.iter().all(|v| *v == 0));
    }
}
