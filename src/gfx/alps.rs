use super::art::{hash, noise};
use std::cell::OnceCell;
use std::sync::Mutex;

pub const SHORE: f32 = 0.7;
const NEAR: f32 = 1.45;
const FAR: f32 = 7.0;
const LENS: f32 = 1.25;
const SUN: [f32; 3] = [-0.803, 0.341, -0.492];
const FACES: usize = 1920;

type Pair = (f32, f32);
type Skyline = (u32, u32, u32, Vec<f32>);

static LAST: Mutex<Option<Skyline>> = Mutex::new(None);

fn mixed(x: f32, y: f32, seed: u32, layers: u32) -> f32 {
    let (mut sum, mut size, mut all, mut x, mut y) = (0.0, 1.0, 0.0, x, y);
    for i in 0..layers {
        sum += noise(x, y, seed.wrapping_add(i * 7919)) * size;
        all += size;
        size *= 0.5;
        (x, y) = (x * 1.62 - y * 1.21 + 3.7, x * 1.21 + y * 1.62 - 1.9);
    }
    sum / all
}

fn ridges(x: f32, y: f32, seed: u32) -> f32 {
    let (mut sum, mut size, mut keep, mut x, mut y) = (0.0, 0.5, 1.0, x, y);
    for i in 0..9 {
        let r = (1.0 - noise(x, y, seed.wrapping_add(i * 7919)).abs() * 1.9).clamp(0.0, 1.0).powi(2);
        sum += r * size * keep;
        keep = (r * 1.7).min(1.0);
        size *= 0.5;
        (x, y) = (x * 1.62 - y * 1.21 + 3.7, x * 1.21 + y * 1.62 - 1.9);
    }
    sum
}

fn mass(x: f32, z: f32) -> (f32, f32) {
    let hill = |at: f32, away: f32, wide: f32, deep: f32| (-((x - at).powi(2) / wide + (z - away).powi(2) / deep)).exp();
    let big = 0.92 * hill(0.02, 3.1, 0.62, 0.7) + 0.72 * hill(-1.75, 3.7, 0.5, 0.8) + 0.7 * hill(2.2, 3.9, 0.6, 0.9) + 0.62 * (-(z - 4.6).powi(2) / 0.5).exp();
    let rise = ((z - 1.55) / 1.1).clamp(0.0, 1.0);
    (big, rise * rise * (3.0 - 2.0 * rise))
}

fn height((big, rise): (f32, f32), r: f32) -> f32 {
    (big * (0.3 + 1.05 * r) + 0.16 * r) * rise - 0.02
}

fn land(x: f32, z: f32, seed: u32) -> f32 {
    let bend = mixed(x * 0.9, z * 0.9, seed.wrapping_add(90), 2) * 0.35;
    height(mass(x, z), ridges(x * 0.62 + bend, z * 0.62 + bend * 0.6, seed))
}

fn walk(x: f32, high: f32, seed: u32, mut seen: impl FnMut(f32, f32, f32, f32, f32)) -> f32 {
    let steps = (high * 1.4).clamp(220.0, 2600.0);
    let grow = (FAR / NEAR).powf(1.0 / steps);
    let (mut z, mut top) = (NEAR, SHORE);
    for _ in 0..steps as u32 {
        let on = x * z / LENS;
        let line = |h: f32| SHORE - h / z * LENS;
        if line(height(mass(on, z), 1.0)) < top {
            let h = land(on, z, seed);
            let up = line(h).max(0.0);
            if up < top {
                seen(up, top, on, z, h);
                top = up;
            }
        }
        z *= grow;
    }
    top
}

fn sky(v: f32) -> Pair {
    let d = ((SHORE - v) / SHORE).clamp(0.0, 1.0);
    (0.03 + 0.9 * (-d * 2.7).exp(), 0.8 * (-d * 5.4).exp())
}

fn heaven(x: f32, v: f32, high: f32, seed: u32) -> Pair {
    let (b, c) = sky(v);
    let band = (-((v - 0.4) / 0.17).powi(2)).exp();
    let puff = if band < 0.01 { 0.0 } else { ((mixed(x * 1.1, v * 7.5 + x * 0.6, seed.wrapping_add(300), 5) - 0.02) * 3.2).clamp(0.0, 1.0) * band };
    let (b, mut c) = (b + (0.8 - b) * puff * 0.55, c + puff * 0.42 * (0.4 + 0.6 * v / SHORE));
    if v < 0.42 && puff < 0.1 {
        let (cx, cy) = ((x * 26.0).floor(), (v * 26.0).floor());
        let n = cx as i32 * 131 + cy as i32 * 7919;
        if hash(n, seed) < 0.62 - v {
            let (sx, sy) = ((cx + 0.1 + 0.8 * hash(n + 1, seed)) / 26.0, (cy + 0.1 + 0.8 * hash(n + 2, seed)) / 26.0);
            let away = (x - sx).hypot(v - sy) * high.max(700.0);
            c = c.max((0.25 + 0.6 * hash(n + 3, seed)) * (1.15 - away).clamp(0.0, 1.0));
        }
    }
    (b, c)
}

fn slope(x: f32, z: f32, h: f32, seed: u32) -> Pair {
    let e = 0.002 * z;
    let at = |x: f32, z: f32| land(x, z, seed);
    let (gx, gz) = ((at(x + e, z) - at(x - e, z)) / (2.0 * e), (at(x, z + e) - at(x, z - e)) / (2.0 * e));
    let up = 1.0 / (1.0 + gx * gx + gz * gz).sqrt();
    let light = ((SUN[1] - gx * SUN[0] - gz * SUN[2]) * up).max(0.0);
    let snow = ((0.7 - (1.0 - up) + 0.35 * mixed(x * 9.0, z * 9.0, seed.wrapping_add(5), 3)) * 5.0).clamp(0.0, 1.0) * ((h - 0.1) * 7.0).clamp(0.0, 1.0);
    let lit = ((light - 0.1) * 1.25).clamp(0.0, 1.0).powf(1.35) * ((h - 0.12) * 2.4).clamp(0.0, 1.0);
    let (b, c) = (0.05 + (0.17 + 0.17 * up) * snow + 0.05 * up + 0.25 * lit, (0.05 + 0.93 * snow) * lit);
    let (fb, fc) = sky(SHORE - 0.1);
    let mist = ((1.0 - (-(z - 1.5) * 0.17).exp()) * 0.55 + 0.35 * (-h * 9.0).exp()).clamp(0.0, 0.9);
    (b + (fb * 0.62 - b) * mist, c + (fc * 0.42 - c) * mist)
}

fn put(px: &mut [u8], (b, c): Pair) {
    let whole = |t: f32| ((t.clamp(0.0, 1.0) * 65535.0) as u16).to_le_bytes();
    px[..2].copy_from_slice(&whole(b));
    px[2..4].copy_from_slice(&whole(c));
}

pub fn get(px: &[u8]) -> Pair {
    let part = |a: u8, b: u8| u16::from_le_bytes([a, b]) as f32 / 65535.0;
    (part(px[0], px[1]), part(px[2], px[3]))
}

fn edge(u: f32) -> f32 {
    1.0 - 0.3 * ((u - 0.5).abs() * 2.0).powi(3)
}

fn column(rows: &mut [&mut [u8]], at: usize, u: f32, aspect: f32, high: f32, seed: u32) {
    let x = (u - 0.5) * aspect;
    let mut sums = vec![(0.0f32, 0.0f32, 0.0f32); (SHORE * high) as usize + 1];
    walk(x, high, seed, |up, top, on, z, h| {
        let (b, c) = slope(on, z, h, seed);
        let (from, to) = (up * high, top * high);
        for (y, s) in sums.iter_mut().enumerate().take(to.ceil() as usize).skip(from as usize) {
            let part = (to.min(y as f32 + 1.0) - from.max(y as f32)).max(0.0);
            *s = (s.0 + b * part, s.1 + c * part, s.2 + part);
        }
    });
    let dim = edge(u);
    for (y, (row, (mut b, mut c, full))) in rows.iter_mut().zip(sums).enumerate() {
        let left = 1.0 - full;
        if left > 0.002 {
            let (sb, sc) = heaven(x, (y as f32 + 0.5) / high, high, seed);
            (b, c) = (b + sb * left, c + sc * left);
        }
        put(&mut row[at * 4..at * 4 + 4], (b * dim, c * dim));
    }
}

struct Pine {
    x: f32,
    top: f32,
    foot: f32,
    n: i32,
}

fn forest(aspect: f32, seed: u32) -> impl Iterator<Item = Pine> {
    (0..140).map(move |n| {
        let r = |k: i32| hash(n * 11 + k, seed.wrapping_add(500));
        let a = r(0);
        let from = a.powf(1.5) * 0.27;
        let foot = SHORE + 0.012 + 0.05 * (1.0 - a).powi(2);
        let tall = 0.045 + 0.12 * (1.0 - a).powf(1.7) * (0.55 + 0.6 * r(1));
        Pine { x: (if n % 2 == 0 { from } else { 1.0 - from }) * aspect, top: foot - tall, foot, n }
    })
}

impl Pine {
    fn half(&self, v: f32, seed: u32) -> f32 {
        let (tall, t) = (self.foot - self.top, (v - self.top) / (self.foot - self.top));
        if !(0.0..1.0).contains(&t) {
            return 0.0;
        }
        let twig = (t * 46.0).floor() as i32;
        t.powf(0.9) * tall * 0.2 * (0.55 + 0.6 * (t * 7.0).fract()) * (0.75 + 0.5 * hash(self.n * 97 + twig, seed)) + 0.0006
    }
}

fn bank(u: f32) -> Option<(f32, f32)> {
    let a = u.min(1.0 - u);
    let q = 1.0 - a / 0.3;
    let top = SHORE + 0.004 + 0.004 * (a * 96.0).sin();
    (q > 0.0).then(|| (top, top + (0.016 * (q * 5.0).min(1.0) + 0.078 * q.powf(1.8)) * (1.0 + 0.05 * (a * 40.0).sin())))
}

fn water(row: &mut [u8], above: &[u8], y: usize, (wide, high, shore): (usize, f32, usize), aspect: f32, seed: u32) {
    let deep = y as f32 / (high - shore as f32);
    let far = 1.0 / (deep + 0.045);
    let (slow, quick) = (1.0 + deep * 13.0, 0.4 + deep * 5.0);
    for (i, px) in row.chunks_exact_mut(4).enumerate() {
        let x = ((i as f32 + 0.5) / wide as f32 - 0.5) * aspect;
        let wave = noise(x * 3.0 * (1.0 + far * 0.35), far * 7.0, seed.wrapping_add(70)) * slow + noise(x * 9.0 * (1.0 + far * 0.3), far * 19.0, seed.wrapping_add(71)) * quick;
        let from = (shore as f32 - 1.0 - y as f32 + wave * 1.6 * high / 1080.0).clamp(0.0, shore as f32 - 1.0);
        let one = |n: usize| get(&above[(n * wide + i) * 4..]);
        let (a, b, t) = (one(from as usize), one((from as usize + 1).min(shore - 1)), from.fract());
        let (b, c) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        put(px, (b * (0.8 - 0.34 * deep) + 0.015, c * (0.72 - 0.4 * deep)));
    }
}

fn front(row: &mut [u8], v: f32, (wide, high): (usize, f32), trees: &[Pine], seed: u32) {
    let mist = (-((v - SHORE) / 0.012).powi(2)).exp();
    let inside = |from: f32, to: f32| ((v - from).min(to - v) * high + 0.5).clamp(0.0, 1.0);
    for (i, px) in row.chunks_exact_mut(4).enumerate() {
        let (mut b, mut c) = get(px);
        (b, c) = (b + (0.55 - b) * mist * 0.45, c + (0.22 - c) * mist * 0.35);
        let k = bank((i as f32 + 0.5) / wide as f32).map_or(0.0, |(top, low)| inside(top, low));
        put(px, (b + (0.016 - b) * k, c * (1.0 - k)));
    }
    for tree in trees {
        let half = tree.half(v, seed);
        if half <= 0.0 {
            continue;
        }
        let (l, r) = ((tree.x - half) * high, (tree.x + half) * high);
        for i in l.max(0.0) as usize..(r.ceil().max(0.0) as usize).min(wide) {
            let k = (r.min(i as f32 + 1.0) - l.max(i as f32)).clamp(0.0, 1.0);
            let px = &mut row[i * 4..i * 4 + 4];
            let (b, c) = get(px);
            put(px, (b + (0.018 - b) * k, c * (1.0 - k)));
        }
    }
}

pub fn fill(data: &mut [u8], wide: u32, high: u32, seed: u32) {
    let (w, h) = (wide as usize, high as f32);
    let (aspect, shore) = (wide as f32 / h, (SHORE * h) as usize);
    if w == 0 || shore < 2 {
        return;
    }
    let (above, below) = data.split_at_mut(shore * w * 4);
    let bands = std::thread::available_parallelism().map_or(2, |n| n.get()).min(8);
    let each = w.div_ceil(bands);
    let mut parts: Vec<Vec<&mut [u8]>> = (0..w.div_ceil(each)).map(|_| Vec::with_capacity(shore)).collect();
    above.chunks_exact_mut(w * 4).for_each(|row| row.chunks_mut(each * 4).zip(&mut parts).for_each(|(piece, part)| part.push(piece)));
    std::thread::scope(|s| {
        for (n, mut rows) in parts.into_iter().enumerate() {
            let _ = std::thread::Builder::new().stack_size(128 * 1024).spawn_scoped(s, move || {
                for i in 0..rows[0].len() / 4 {
                    column(&mut rows, i, ((n * each + i) as f32 + 0.5) / w as f32, aspect, h, seed);
                }
            });
        }
    });
    let above = &*above;
    let many = (high as usize - shore).div_ceil(bands).max(1);
    std::thread::scope(|s| {
        for (n, rows) in below.chunks_mut(many * w * 4).enumerate() {
            let _ = std::thread::Builder::new().stack_size(128 * 1024).spawn_scoped(s, move || {
                rows.chunks_exact_mut(w * 4).enumerate().for_each(|(i, row)| water(row, above, n * many + i, (w, h, shore), aspect, seed));
            });
        }
    });
    let trees: Vec<Pine> = forest(aspect, seed).collect();
    let from = (0.45 * h) as usize;
    for (y, row) in data.chunks_exact_mut(w * 4).enumerate().skip(from) {
        front(row, (y as f32 + 0.5) / h, (w, h), &trees, seed);
    }
}

fn skyline(aspect: f32, high: f32, seed: u32) -> Vec<f32> {
    let key = (seed, aspect.to_bits(), high.to_bits());
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(l) = last.as_ref().filter(|l| (l.0, l.1, l.2) == key) {
        return l.3.clone();
    }
    let mut tops = vec![SHORE; FACES];
    let each = FACES.div_ceil(std::thread::available_parallelism().map_or(2, |n| n.get()).min(8));
    std::thread::scope(|s| {
        for (n, part) in tops.chunks_mut(each).enumerate() {
            let _ = std::thread::Builder::new().stack_size(128 * 1024).spawn_scoped(s, move || {
                for (i, top) in part.iter_mut().enumerate() {
                    let u = ((n * each + i) as f32 + 0.5) / FACES as f32;
                    *top = walk((u - 0.5) * aspect, high, seed, |_, _, _, _, _| {});
                }
            });
        }
    });
    *last = Some((key.0, key.1, key.2, tops.clone()));
    tops
}

pub fn ahead(aspect: f32, pixel: f32, seed: u32) -> impl Fn(f32, f32) -> f32 {
    let tops = OnceCell::new();
    let trees: Vec<Pine> = forest(aspect, seed).collect();
    move |u, v| {
        let tops = tops.get_or_init(|| skyline(aspect, 1.4 / pixel, seed));
        let at = (u * FACES as f32 - 0.5).clamp(0.0, FACES as f32 - 1.0);
        let (a, b) = (tops[at as usize], tops[(at as usize + 1).min(FACES - 1)]);
        let hill = ((v - a - (b - a) * at.fract()) / pixel * 1.4 + 0.5).clamp(0.0, 1.0);
        if hill >= 1.0 || v < 0.45 {
            return hill;
        }
        trees.iter().map(|t| ((t.half(v, seed) - (u * aspect - t.x).abs()) / pixel * 1.4 + 0.5).clamp(0.0, 1.0)).fold(hill, f32::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_skyline_is_the_painted_one() {
        let mut data = vec![0u8; 480 * 270 * 4];
        fill(&mut data, 480, 270, 7);
        let front = ahead(480.0 / 270.0, 1.4 / 270.0, 7);
        assert!(front(0.5, 0.05) == 0.0 && front(0.5, 0.6) == 1.0);
        for i in (8..472).step_by(9) {
            let u = (i as f32 + 0.5) / 480.0;
            let top = (0..189).find(|y| front(u, (*y as f32 + 0.5) / 270.0) > 0.9).unwrap();
            assert!(top > 10, "{i} {top}");
        }
        assert!(data.chunks_exact(4).all(|p| get(p) != (0.0, 0.0)));
    }

    #[test]
    fn any_size_can_be_painted() {
        for (w, h) in [(1, 1), (1, 40), (40, 1), (3, 5), (7, 4), (64, 9), (9, 64), (33, 21)] {
            let mut data = vec![0u8; (w * h * 4) as usize];
            fill(&mut data, w, h, u32::MAX - 3);
        }
    }
}
