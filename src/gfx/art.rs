use super::canvas::Color;
use super::image::Image;
use crate::model::{ArtStyle, PaperMode, Wallpaper};
use crate::store;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }
}

fn linear(hex: &str) -> [f32; 3] {
    let c = Color::hex(hex);
    [c.b.powf(2.2), c.g.powf(2.2), c.r.powf(2.2)]
}

fn bell(x: f32) -> f32 {
    (-x * x).exp()
}

pub fn hash(n: i32, seed: u32) -> f32 {
    let mut x = (n as u32).wrapping_mul(0x9E37_79B1) ^ seed.wrapping_mul(0x85EB_CA77);
    x = (x ^ (x >> 15)).wrapping_mul(0x2C1B_3C6D);
    x = (x ^ (x >> 12)).wrapping_mul(0x297A_2D39);
    ((x ^ (x >> 15)) >> 8) as f32 / (1u32 << 24) as f32
}

fn ridge(x: f32, seed: u32) -> f32 {
    let (mut sum, mut size, mut freq) = (0.0, 0.5, 1.0);
    for o in 0..6 {
        let at = x * freq;
        let (n, t) = (at.floor(), at.fract());
        let t = if o < 2 { t * t * (3.0 - 2.0 * t) } else { t };
        let (l, r) = (hash(n as i32, seed.wrapping_add(o)), hash(n as i32 + 1, seed.wrapping_add(o)));
        sum += (l + (r - l) * t) * size;
        size *= 0.46;
        freq *= 2.1;
    }
    sum
}

struct Tower {
    near: f32,
    many: f32,
    seed: u32,
    n: i32,
    t: f32,
    wide: f32,
    tall: f32,
    cover: f32,
}

fn tower(i: u32, u: f32, up: f32, aspect: f32, pixel: f32, seed: u32) -> Tower {
    let near = i as f32 / 3.0;
    let s = seed.wrapping_mul(131).wrapping_add(i * 977);
    let many = aspect * (26.0 - near * 12.0);
    let x = u * many + near * 7.3;
    let (n, t) = (x.floor() as i32, x.fract());
    let here = (n as f32 + 0.5 - near * 7.3) / many;
    let middle = bell((here - 0.5 - 0.25 * (hash(i as i32, s) - 0.5)) * 1.9);
    let wide = 0.86 + 0.14 * hash(n, s.wrapping_add(3));
    let tall = 0.05 + (0.2 + 0.32 * hash(n, s)) * (0.35 + 0.65 * middle) * (1.0 - near * 0.42);
    let mast = hash(n, s.wrapping_add(5)) > 0.8 && (t - wide / 2.0).abs() < 0.018;
    let top = if mast { tall + 0.05 } else { tall };
    let cover = if t > wide { 0.0 } else { ((top - up) / pixel + 0.5).clamp(0.0, 1.0) };
    Tower { near, many, seed: s, n, t, wide, tall, cover }
}

const SHORE: f32 = 0.86;

fn city(u: f32, v: f32, aspect: f32, pixel: f32, seed: u32, sun: f32) -> (f32, f32) {
    let water = v > SHORE;
    let depth = (v - SHORE).max(0.0);
    let (u, v) = if water { (u + 0.0022 * (v * 260.0).sin() * (depth * 12.0).min(1.0), SHORE - depth * 1.7) } else { (u, v) };
    let glow = bell((u - sun) * 1.5);
    let up = (SHORE - v).max(0.0);
    let mut mb = 0.05 + (0.35 + 0.6 * glow) * (-up * 2.3).exp();
    let mut mc = 0.55 * glow * (-up * 6.5).exp();
    for i in 0..4u32 {
        let Tower { near, many, seed: s, n, t, wide, tall, cover } = tower(i, u, up, aspect, pixel, seed);
        if cover == 0.0 {
            continue;
        }
        let wall = 0.4 * (1.0 - near).powf(1.4) + 0.035 + 0.1 * (1.0 - near) * (-up * 9.0).exp();
        let size = 0.0062 + near * 0.0034;
        let room = wide / many * aspect;
        let across = (room / size).floor().max(1.0);
        let (cx, cy) = (t / wide * across, (tall - up) / (size * 1.35));
        let id = (cx.floor() as i32 + n * 64).wrapping_mul(7919).wrapping_add(cy.floor() as i32 * 104_729);
        let busy = 0.34 * hash(n, s.wrapping_add(9));
        let pane = (cx.fract() - 0.5).abs() < 0.27 && (cy.fract() - 0.5).abs() < 0.3 && cy > 1.0;
        let light = if pane && i > 0 && hash(id, s) < busy { 0.25 + 0.65 * hash(id, s.wrapping_add(1)) } else { 0.0 };
        mb += (wall - mb) * cover;
        mc += (light * (0.45 + 0.55 * near) - mc) * cover;
    }
    if water {
        let fade = (-depth * 6.0).exp() * (0.6 + 0.2 * (depth * 520.0 + (u * 34.0).sin() * 2.4).sin());
        (mb * fade + 0.03, mc * fade)
    } else {
        (mb, mc)
    }
}

fn smooth(x: f32, seed: u32) -> f32 {
    let (n, t) = (x.floor(), x.fract());
    let t = t * t * (3.0 - 2.0 * t);
    let (l, r) = (hash(n as i32, seed), hash(n as i32 + 1, seed));
    l + (r - l) * t
}

fn pines(x: f32, up: f32, many: f32, tall: f32, pixel: f32, seed: u32) -> f32 {
    let mut cover: f32 = 0.0;
    let at = (x * many).floor() as i32;
    for n in at - 1..=at + 1 {
        let size = tall * (0.45 + 0.55 * hash(n, seed));
        let from = (x * many - n as f32 - 0.2 - 0.6 * hash(n, seed + 1)).abs() / many;
        let y = up / size;
        if (0.0..1.0).contains(&y) {
            let layer = (y * 9.0).fract();
            let half = size * 0.2 * (1.0 - y) * (1.12 - 0.55 * layer) + pixel * 0.4;
            cover = cover.max(((half - from) / pixel + 0.5).clamp(0.0, 1.0));
        }
    }
    cover
}

fn hill(i: u32, u: f32, v: f32, aspect: f32, pixel: f32, seed: u32) -> f32 {
    let f = i as f32;
    let hill = 0.84 + f * 0.055 - 0.13 * (1.0 - f * 0.22) * (smooth(u * 2.6 + f * 9.0, seed + 40 + i) - 0.4);
    let up = hill - v;
    let ground = (0.5 - up / pixel).clamp(0.0, 1.0);
    let trees = pines(u * aspect, up + 0.004, 30.0 - f * 8.0, 0.05 + f * 0.032, pixel, seed + 60 + i * 5);
    ground.max(trees)
}

fn aurora(u: f32, v: f32, aspect: f32, pixel: f32, seed: u32, p: [f32; 3]) -> (f32, f32) {
    let (mut mb, mut mc) = (0.02 + 0.08 * bell((v - 0.8) * 2.4), 0.0);
    for i in 0..3u32 {
        let f = i as f32;
        let sway = 0.085 * (u * (3.6 + f) + p[i as usize]).sin() + 0.03 * (u * (9.0 - f * 1.4) + p[(i as usize + 1) % 3]).sin();
        let foot = 0.62 - f * 0.13 + sway;
        let fold = u * (1.0 + 0.4 * f) + 0.22 * sway;
        let rays = 0.35 + 0.65 * smooth(fold * 34.0, seed + i * 11) * (0.55 + 0.45 * smooth(fold * 120.0, seed + i * 17));
        let wide = 0.25 + 0.75 * smooth(u * 2.6 + f * 3.1, seed + i * 23);
        let up = foot - v;
        let body = if up > 0.0 { (-up * (5.6 + f * 1.8)).exp() } else { (up * 20.0).exp() };
        let edge = if up > 0.0 { (-up * 13.0).exp() } else { (up * 30.0).exp() };
        let power = rays * wide * (1.0 - f * 0.24);
        mb += 0.86 * body * power;
        mc += 0.46 * edge * power;
    }
    let cell = (u * aspect * 70.0, v * 70.0);
    let id = (cell.0.floor() as i32).wrapping_mul(7919).wrapping_add(cell.1.floor() as i32 * 104_729);
    if hash(id, seed) > 0.9 {
        let (x, y) = (0.2 + 0.6 * hash(id, seed + 1), 0.2 + 0.6 * hash(id, seed + 2));
        let d = ((cell.0.fract() - x).powi(2) + (cell.1.fract() - y).powi(2)).sqrt() / 70.0;
        mc += (1.2 - d / pixel).clamp(0.0, 1.0) * (0.2 + 0.6 * hash(id, seed + 3)) * (1.0 - v).max(0.0);
    }
    for i in 0..3u32 {
        let t = hill(i, u, v, aspect, pixel, seed);
        let wall = 0.13 * (1.0 - i as f32 / 2.0) + 0.012;
        mb += (wall - mb) * t;
        mc -= mc * t;
    }
    (mb, mc)
}

fn lamps(x: f32, y: f32, seed: u32) -> (f32, f32) {
    let (mut mb, mut mc) = (0.05 + 0.15 * bell((y - 0.62) * 2.2), 0.0);
    for i in 0..3u32 {
        let many = 3.4 + i as f32 * 2.3;
        let (gx, gy) = (x * many + i as f32 * 0.37, y * many);
        for n in 0..9 {
            let (cx, cy) = (gx.floor() as i32 + n % 3 - 1, gy.floor() as i32 + n / 3 - 1);
            let id = cx.wrapping_mul(7919).wrapping_add(cy * 104_729).wrapping_add(i as i32 * 31);
            let middle = bell((cy as f32 / many - 0.52) * 2.4);
            if hash(id, seed) > 0.12 + 0.5 * middle {
                continue;
            }
            let (px, py) = (cx as f32 + 0.2 + 0.6 * hash(id, seed + 1), cy as f32 + 0.2 + 0.6 * hash(id, seed + 2));
            let r = 0.24 + 0.32 * hash(id, seed + 3);
            let d = ((gx - px).powi(2) + (gy - py).powi(2)).sqrt() / r;
            let disc = ((1.0 - d) * 3.2).clamp(0.0, 1.0) * (0.72 + 0.28 * d.min(1.0).powi(4));
            let power = disc * (0.1 + 0.34 * hash(id, seed + 4).powi(2)) * middle;
            if hash(id, seed + 5) > 0.38 { mb += power } else { mc += power }
        }
    }
    (mb, mc)
}

fn rain(u: f32, v: f32, aspect: f32, seed: u32) -> (f32, f32) {
    let x = u * aspect;
    let mut out = lamps(x, v, seed);
    for i in 0..3u32 {
        let many = 40.0 - i as f32 * 13.5;
        let (gx, gy) = (x * many + i as f32 * 0.5, v * many);
        let (cx, cy) = (gx.floor() as i32, gy.floor() as i32);
        let id = cx.wrapping_mul(7919).wrapping_add(cy * 104_729).wrapping_add(i as i32 * 77);
        if hash(id, seed + 20) > 0.3 - i as f32 * 0.03 {
            continue;
        }
        let r = 0.09 + 0.24 * hash(id, seed + 21).powi(2);
        let room = |h: f32| r * 1.25 + (1.0 - r * 2.5) * h;
        let (px, py) = (cx as f32 + room(hash(id, seed + 22)), cy as f32 + room(hash(id, seed + 23)));
        let (dx, dy) = ((gx - px) / r, (gy - py) / (r * (1.0 + 0.22 * hash(id, seed + 24))));
        let d = (dx * dx + dy * dy).sqrt();
        let inside = ((1.0 - d) * r * 22.0 / (1.0 + i as f32 * 0.3)).clamp(0.0, 1.0);
        if inside == 0.0 {
            continue;
        }
        let bend = 0.16 + 0.24 * d * d;
        let seen = lamps((px - i as f32 * 0.5) / many - dx * bend, py / many - dy * bend, seed);
        let rim = 1.0 - 0.72 * d.powi(5);
        let spark = bell(((dx + 0.36).powi(2) + (dy + 0.42).powi(2)).sqrt() * 5.0) * 0.5;
        let drop = ((seen.0 * 1.25 + 0.03) * rim, seen.1 * 1.25 * rim + spark);
        out = (out.0 + (drop.0 - out.0) * inside, out.1 + (drop.1 - out.1) * inside);
    }
    out
}

fn contours(x: f32, y: f32, pixel: f32, freq: f32, p: [f32; 3]) -> (f32, f32) {
    let land = |x: f32, y: f32| {
        let (sx, sy) = (x + 0.16 * (y * 3.1 + p[1]).sin(), y + 0.13 * (x * 2.7 + p[2]).sin());
        let wide = (sx * 2.6 * freq + p[0]).sin() * (sy * 3.4 * freq + p[1]).cos();
        let fine = (sx * 5.7 + sy * 3.9 + p[2]).sin() * (sy * 6.3 - sx * 2.2 + p[0]).cos();
        0.5 + 0.36 * wide + 0.13 * fine
    };
    let h = land(x, y);
    let step = pixel * 2.0;
    let slope = ((land(x + step, y) - h).powi(2) + (land(x, y + step) - h).powi(2)).sqrt() / step;
    let level = h * 17.0;
    let near = level.round();
    let away = (level - near).abs() / (17.0 * slope).max(0.4);
    let main = near as i32 % 5 == 0;
    let half = pixel * if main { 1.15 } else { 0.5 };
    let line = ((half - away) / pixel + 0.5).clamp(0.0, 1.0);
    (0.1 + 0.62 * level.floor() / 17.0, line * if main { 0.85 } else { 0.42 })
}

const SEA: f32 = 0.6;
const ISLANDS: [(u32, f32, f32); 2] = [(0, 0.2, 0.2), (1, 0.12, 0.09)];

fn moon(p: [f32; 3]) -> (f32, f32) {
    (0.5 + 0.2 * p[0].sin(), 0.27 + 0.04 * p[1].sin())
}

fn island(i: u32, tall: f32, u: f32, v: f32, pixel: f32, seed: u32, p: [f32; 3]) -> f32 {
    let top = SEA - tall * (ridge(u * (2.0 + i as f32) + i as f32 * 17.0, seed + 20 + i) - 0.12) * ((u - moon(p).0).abs() * 2.6 - 0.24).clamp(0.0, 1.0);
    ((v - top) / pixel + 0.5).clamp(0.0, 1.0)
}

fn tide(u: f32, v: f32, aspect: f32, pixel: f32, seed: u32, p: [f32; 3]) -> (f32, f32) {
    let (sea, moon) = (SEA, moon(p));
    let x = (u - moon.0) * aspect;
    if v < sea {
        let d = (x * x + (v - moon.1).powi(2)).sqrt();
        let disc = ((0.074 - d) / pixel + 0.5).clamp(0.0, 1.0);
        let marks = 0.84 + 0.16 * smooth(90.0 + x * 34.0 + v * 21.0, seed + 5) * smooth(60.0 + v * 41.0 - x * 13.0, seed + 6);
        let sky = 0.06 + 0.42 * (-(sea - v) * 4.6).exp() + 0.34 * (-d * 4.2).exp();
        let haze = 0.3 * (-(d - 0.074).max(0.0) * 13.0).exp();
        let (mut mb, mut mc) = (sky, haze.max(disc * marks * 0.95));
        for (i, tall, tone) in ISLANDS {
            let t = island(i, tall, u, v, pixel, seed, p);
            mb += (tone - mb) * t;
            mc -= mc * t;
        }
        return (mb, mc);
    }
    let depth = (v - sea) / (1.0 - sea);
    let far = 1.0 / (depth + 0.05);
    let row = far * 9.0 + (1.0 - depth) * 24.0;
    let glint = |n: i32| {
        let long = 8.0 + 1.3 * far;
        let s = smooth(u * aspect * long + 90.0 * hash(n, seed + 31), seed + (n as u32 & 0xFF) * 3);
        let reach = 0.05 + 0.24 * depth.sqrt() * (0.5 + hash(n, seed + 32));
        ((s - 0.42) * 4.0).clamp(0.0, 1.0) * bell(x / reach)
    };
    let (n, t) = (row.floor(), row.fract());
    let t = t * t * (3.0 - 2.0 * t);
    let light = glint(n as i32) * (1.0 - t) + glint(n as i32 + 1) * t;
    let calm = 0.3 * (-depth * 3.0).exp() + 0.05;
    let swell = 0.75 + 0.25 * smooth(row * 1.3 + u * aspect * 3.0, seed + 40);
    (calm * swell + 0.42 * light, 0.78 * light.powf(1.6) * (1.0 - 0.45 * depth))
}

fn cloud(x: f32, y: f32, seed: u32) -> f32 {
    let (n, t) = (y.floor(), y.fract());
    let t = t * t * (3.0 - 2.0 * t);
    let row = |n: i32| smooth(x, seed.wrapping_add((n as u32).wrapping_mul(57)));
    let (l, r) = (row(n as i32), row(n as i32 + 1));
    l + (r - l) * t
}

fn forest(u: f32, v: f32, aspect: f32, pixel: f32, seed: u32, p: [f32; 3]) -> (f32, f32) {
    const LAYERS: u32 = 5;
    let x = (u - 0.5 - 0.1 * p[0].sin()) * aspect + 40.0;
    let sun = x - 40.12;
    let slant = x + v * 0.6;
    let shaft = 0.6 * smooth(slant * 6.0, seed + 1) + 0.4 * smooth(slant * 15.0, seed + 2);
    let beam = ((shaft - 0.42).max(0.0) * 2.2).min(1.0) * bell(sun * 1.2) * (1.0 - v * 0.75);
    let light = bell(sun * 1.25) * bell((v - 0.4) * 1.7);
    let air = 0.85 + 0.3 * cloud(x * 2.2, v * 3.0, seed + 3);
    let mut mb = (0.09 + 0.74 * light + 0.34 * beam) * air;
    let mut mc = 0.1 * light + 0.16 * beam;
    for i in 0..LAYERS {
        let near = i as f32 / (LAYERS - 1) as f32;
        let s = seed + 100 + i * 41;
        let foot = 0.69 + near * 0.21;
        let dark = 0.34 * (1.0 - near).powf(1.6) * (0.35 + 0.65 * light.sqrt()) + 0.02;
        let bank = foot + 0.03 * (smooth(x * 2.4, s) - 0.5);
        let blade = 1.0 - (2.0 * (x * (64.0 - near * 30.0) + 3.0 * smooth(x * 9.0, s + 21)).fract() - 1.0).abs();
        let fern = (0.05 * ridge(x * (13.0 - near * 5.0), s + 5) + 0.02 * blade * smooth(x * 21.0, s + 22)) * (0.4 + 0.9 * smooth(x * 3.1, s + 6));
        let ground = ((v - bank + fern) / pixel + 0.5).clamp(0.0, 1.0);
        if ground > 0.0 {
            let down = (v - bank).max(0.0);
            let patch = ((cloud(x * 3.4 + v * 5.0, v * 22.0, s + 7) - 0.45) * 3.4).clamp(0.0, 1.0);
            let leaf = 0.62 + 0.3 * cloud(x * 46.0, v * 110.0, s + 8) + 0.32 * cloud(x * 170.0, v * 330.0, s + 20);
            let glow = bell(sun * 1.15) * (0.25 + 0.75 * patch) * leaf * (0.35 + 0.65 * (down * 16.0).min(1.0));
            mb += (dark * leaf + 0.5 * glow - mb) * ground;
            mc += (0.3 * glow * patch - mc) * ground;
        }
        let many = 5.2 - near * 3.4;
        let cell = (x * many).floor() as i32;
        for n in cell - 1..=cell + 1 {
            let at = (n as f32 + 0.2 + 0.6 * hash(n, s + 9)) / many;
            let main = i == 3 && n == (40.0 * many).floor() as i32;
            let (at, wide) = if main { (40.0, 0.088) } else { (at, (0.012 + 0.052 * near) * (0.6 + 0.7 * hash(n, s + 10))) };
            if !main && i > 1 && (at - 40.0).abs() < 0.14 + near * 0.42 {
                continue;
            }
            let base = foot + 0.034;
            let lean = (base - v) * 0.09 * (hash(n, s + 11) - 0.5);
            let bend = wide * 0.22 * (smooth(v * 5.0 + n as f32 * 3.7 + 300.0, s + 12) - 0.5);
            let off = x - at - lean - bend;
            let side = off / wide;
            let root = 0.55 + 0.9 * smooth(side.clamp(-4.0, 4.0) * 1.7 + 60.0, s + 13);
            let half = wide * (0.9 + 0.12 * smooth(v * 34.0, s + 14) + 1.5 * root * (-(base - v).max(0.0) * 17.0).exp());
                        let end = base + 0.02 * root - 0.05 * (off / half).powi(4);
            let below = ((end - v) / (pixel * 2.0) + 0.5).clamp(0.0, 1.0);
            let cover = ((half - off.abs()) / pixel + 0.5).clamp(0.0, 1.0) * below;
            if cover == 0.0 {
                continue;
            }
            let round = (off / half).clamp(-1.0, 1.0);
            let toward = if main { 1.0 } else { (40.12 - at).signum() };
            let bark = 0.45 + 0.95 * cloud(side * 5.0 + 80.0 + 0.8 * smooth(v * 9.0, s + 15), v * 13.0, s + 16) * (0.6 + 0.6 * smooth(side * 17.0 + 200.0, s + 17));
            let rim = (0.5 + 0.5 * round * toward).powi(3) * bell((at - 40.12) * 0.95);
            let moss = (0.5 * cloud(side * 4.0 + 120.0, v * 11.0, s + 18) + 0.45 * cloud(side * 19.0 + 90.0, v * 74.0, s + 19) + 0.4 * cloud(side * 52.0 + 300.0, v * 210.0, s + 23) - 0.2).clamp(0.0, 1.0);
            let power = if main { 1.0 } else { 0.35 * near };
            let tall = 0.45 + 0.55 * bell((v - 0.5) * 2.1);
            mb += (dark * bark + (0.16 + 0.44 * power) * rim * bark * tall - mb) * cover;
            mc += (power * tall * rim * (0.12 + 0.62 * moss) - mc) * cover;
        }
    }
    let crown = cloud(x * 4.0, v * 9.0, seed + 31) * 0.4 + cloud(x * 26.0 + v * 14.0, v * 40.0, seed + 32) * 0.35 + cloud(x * 90.0 - v * 60.0, v * 110.0, seed + 33) * 0.4;
    let leaves = ((crown - 0.42 - v * 3.4 - 0.1 * bell(sun * 1.6)) * 7.0).clamp(0.0, 0.9);
    let edge = 1.0 - 0.55 * ((u - 0.5).abs() * 2.0).powi(3);
    ((mb + (0.035 - mb) * leaves) * edge, (mc * (1.0 - leaves)) * edge)
}

fn ribbons(u: f32, v: f32, aspect: f32, pixel: f32, p: [f32; 3]) -> (f32, f32) {
    let (x, y) = ((u - 0.5) * aspect, v - 0.5);
    let turn = 0.5 + 0.16 * p[0].sin();
    let (along, over) = (x * turn.cos() + y * turn.sin(), y * turn.cos() - x * turn.sin());
    let wave = 0.17 * (along * 2.1 + p[1]).sin() + 0.06 * (along * 4.7 + p[2]).sin();
    let pinch = 1.0 + 0.45 * (along * 1.5 + p[2]).sin();
    let at = (over + wave) * 7.0 * pinch;
    let (band, inside) = (at.floor(), at - at.floor());
    let soft = (pixel * 7.0 * pinch).min(0.5);
    let tone = |n: f32| 0.5 + 0.5 * (n * 1.9 + p[0]).sin();
    let fold = |t: f32, n: f32| {
        let lit = (1.0 - t).powf(1.6);
        (0.1 + 0.78 * tone(n) * (0.35 + 0.65 * lit) + 0.1 * lit, (0.62 * tone(n + 1.7).powi(2) * lit + 0.34 * (-t * 16.0).exp()).min(1.0))
    };
    let (a, b) = (fold(inside, band), fold(1.0, band - 1.0));
    let k = (inside / soft.max(1e-4)).clamp(0.0, 1.0);
    let shade = 1.0 - 0.38 * ((inside - 1.0) * 7.0).exp();
    (((b.0 + (a.0 - b.0) * k) * shade).clamp(0.0, 1.0), ((b.1 + (a.1 - b.1) * k) * shade).clamp(0.0, 1.0))
}

fn bubbles(u: f32, v: f32, aspect: f32, pixel: f32, seed: u32, p: [f32; 3]) -> (f32, f32) {
    let (x, y) = ((u - 0.5) * aspect, v - 0.5);
    let far = ((x - 0.5 * p[0].sin()).powi(2) + (y + 0.55).powi(2)).sqrt();
    let (mut mb, mut mc) = (0.1 + 0.5 * bell(far * 1.1), 0.14 * bell(far * 1.9));
    for i in 0..13i32 {
        let near = i as f32 / 12.0;
        let size = 0.05 + 0.25 * near * near * (0.55 + 0.45 * hash(i * 7 + 3, seed));
        let (cx, cy) = ((hash(i * 5 + 1, seed) - 0.5) * aspect * 1.12, (hash(i * 3 + 2, seed) - 0.5) * 1.15);
        let (dx, dy) = ((x - cx) / size, (y - cy) / size);
        let d = (dx * dx + dy * dy).sqrt();
        if d > 1.35 {
            continue;
        }
        let drop = ((dx - 0.12).powi(2) + (dy - 0.18).powi(2)).sqrt();
        let under = 1.0 - 0.3 * near * (1.0 - ((drop - 0.8) / 0.55).clamp(0.0, 1.0));
        let cover = ((1.0 - d) * size / pixel + 0.5).clamp(0.0, 1.0);
        mb *= under + (1.0 - under) * cover;
        mc *= under + (1.0 - under) * cover;
        if cover > 0.0 {
            let rise = (1.0 - d * d).max(0.0).sqrt();
            let lit = (0.5 * rise - 0.45 * dx - 0.62 * dy).clamp(0.0, 1.0);
            let rim = d.powi(8) * (0.35 + 0.65 * (0.5 + 0.5 * (dx * 0.6 + dy * 0.8)));
            let glint = bell(((dx + 0.38).powi(2) + (dy + 0.48).powi(2)).sqrt() * 3.6);
            let warm = 0.5 + 0.5 * (i as f32 * 2.4 + p[1]).sin();
            let (b, c) = (0.16 + 0.66 * lit + 0.3 * rim, (0.5 * lit * warm + 0.62 * rim * warm + 0.42 * glint).min(1.0));
            mb += (b.min(1.0) - mb) * cover;
            mc += (c - mc) * cover;
        }
    }
    (mb.clamp(0.0, 1.0), mc.clamp(0.0, 1.0))
}

fn petals(u: f32, v: f32, aspect: f32, pixel: f32, seed: u32, p: [f32; 3]) -> (f32, f32) {
    let x = (u - 0.5) * aspect;
    let y = v - 0.5;
    let far = ((x + 0.9).powi(2) + (y + 0.7).powi(2)).sqrt();
    let (mut mb, mut mc) = (0.18 + 0.3 * bell(far * 0.9), 0.1 * bell(far * 1.3));
    for i in 0..6u32 {
        let f = i as f32;
        let turn = 0.55 + f * 0.42 + 0.22 * p[(i % 3) as usize].sin() + 0.12 * hash(i as i32, seed);
        let size = 1.02 - f * 0.085;
        let away = 1.16 - f * 0.06;
        let (dx, dy) = (x + 0.16 - turn.cos() * away, y + 0.1 - turn.sin() * away);
        let wide = (dx * dx + dy * dy).sqrt();
        let hold = (wide * 1.8).min(1.0);
        let hold = hold * hold * (3.0 - 2.0 * hold);
        let bend = 0.045 * hold * (dy.atan2(dx) * 3.0 + p[((i + 1) % 3) as usize]).sin();
        let inside = size + bend - wide;
        let cover = (inside / pixel + 0.5).clamp(0.0, 1.0);
        if cover < 1.0 {
            let shade = 1.0 - 0.5 * (inside.min(0.0) * 11.0).exp();
            mb *= shade + (1.0 - shade) * cover;
            mc *= shade + (1.0 - shade) * cover;
        }
        if cover > 0.0 {
            let deep = inside.max(0.0);
            let along = 0.5 + 0.5 * hold * (dy.atan2(dx) + f * 1.3 + p[0] + 0.5).sin();
            let body = 0.16 + 0.84 * (-deep * 2.6).exp() * (0.45 + 0.55 * along);
            let warm = (0.12 + 0.78 * along * along) * (-deep * 4.2).exp() + 0.3 * (-deep * 60.0).exp();
            mb += (body - mb) * cover;
            mc += (warm.min(1.0) - mc) * cover;
        }
    }
    (mb, mc)
}

fn swell(u: f32, v: f32, aspect: f32, pixel: f32, p: [f32; 3]) -> (f32, f32) {
    let (x, y) = ((u - 0.5) * aspect, v - 0.5);
    let low = (0.5 - x * 0.35 + y * 0.9).clamp(0.0, 1.0);
    let (mut mb, mut mc) = (0.96 - 0.12 * low - 0.4 * (1.0 - v).powi(3), 0.02 + 0.82 * low.powi(3));
    for i in 0..5 {
        let f = i as f32;
        let (a, b) = (p[i % 3], p[(i + 1) % 3]);
        let lean = [-0.62, 0.34, -0.3, 0.52, -0.18][i] + 0.08 * a.sin();
        let speed = 1.15 + 0.22 * f;
        let phase = b * 0.35 + f * 1.9;
        let line = -0.12 + f * 0.15 + lean * x + 0.2 * (x * speed + phase).sin();
        let slope = lean + 0.2 * speed * (x * speed + phase).cos();
        let deep = (y - line) / (1.0 + slope * slope).sqrt();
        let cover = (deep / pixel + 0.5).clamp(0.0, 1.0);
        if cover < 1.0 {
            let shade = 1.0 - 0.42 * (deep.min(0.0) * 13.0).exp();
            mb *= shade + (1.0 - shade) * cover;
            mc *= shade + (1.0 - shade) * cover;
        }
        if cover > 0.0 {
            let t = deep.max(0.0);
            let along = x * 1.1 + f * 1.3 + a;
            let s = t * (5.2 + 1.1 * f) + 0.5 * (along * 1.25).sin();
            let wave = 0.5 + 0.5 * (s * 2.3 + 1.25 * (s * 1.3 + along * 0.7).sin()).sin();
            let sheen = wave * wave * (3.0 - 2.0 * wave);
            let light = 0.5 + 0.5 * (along * 1.7 + b).sin();
            let fine = 0.5 + 0.5 * (s * 17.0 + 2.2 * (along * 1.9 + s * 3.0).sin()).sin();
            let body = 0.05 + 0.88 * sheen * (0.42 + 0.58 * light) + 0.07 * fine * sheen + 0.35 * (-t * 7.0).exp();
            let crest = (0.35 + 0.6 * light) * (-t / (pixel * 2.6)).exp();
            let silver = 0.72 * sheen.powi(3) * light * light + 0.1 * fine * sheen * light + 0.3 * light * (-t * 9.0).exp();
            mb += (body.min(1.0) - mb) * cover;
            mc += (silver.max(crest).min(1.0) - mc) * cover;
        }
    }
    (mb, mc)
}

fn slope(x: i32, y: i32, seed: u32) -> (f32, f32) {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0xC2B2_AE3D) ^ seed.wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    ((h & 0xFFFF) as f32 / 32768.0 - 1.0, (h >> 16) as f32 / 32768.0 - 1.0)
}

pub fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (nx, ny, tx, ty) = (x.floor(), y.floor(), x - x.floor(), y - y.floor());
    let ease = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let corner = |i: i32, j: i32| {
        let (s, c) = slope(nx as i32 + i, ny as i32 + j, seed);
        s * (tx - i as f32) + c * (ty - j as f32)
    };
    let (ex, ey) = (ease(tx), ease(ty));
    let (top, low) = (corner(0, 0) + (corner(1, 0) - corner(0, 0)) * ex, corner(0, 1) + (corner(1, 1) - corner(0, 1)) * ex);
    top + (low - top) * ey
}

fn patch(x: f32, y: f32, seed: u32) -> f32 {
    (0.5 + 0.86 * noise(x, y, seed)).clamp(0.0, 1.0)
}

fn field(x: f32, y: f32, seed: u32, layers: u32) -> f32 {
    let (mut sum, mut size, mut all) = (0.0, 1.0, 0.0);
    let (mut x, mut y) = (x, y);
    for i in 0..layers {
        sum += patch(x, y, seed.wrapping_add(i * 7919)) * size;
        all += size;
        size *= 0.55;
        (x, y) = (x * 1.62 - y * 1.21 + 3.7, x * 1.21 + y * 1.62 - 1.9);
    }
    sum / all
}

fn reef(u: f32, v: f32, aspect: f32, seed: u32, p: [f32; 3]) -> (f32, f32) {
    let (x, y) = (u * aspect, v);
    let coast = field(x * 1.7, y * 1.7, seed, 6) - 0.5;
    let deep = (0.45 + (v - 0.5) * 0.9 + (u - 0.5) * (0.62 + 0.1 * p[0].sin()) + coast * 1.5).clamp(0.0, 1.0);
    let deep = deep * deep * (3.0 - 2.0 * deep);
    let shallow = 1.0 - deep;
    let (wx, wy) = (field(x * 9.0, y * 9.0, seed + 11, 3) - 0.5, field(x * 9.0 + 40.0, y * 9.0, seed + 23, 3) - 0.5);
    let (a, b) = (x * 27.0 + y * 9.0 + wx * 5.0, y * 41.0 - x * 8.0 + wy * 5.0);
    let net = 1.0 - (2.0 * field(a, b, seed + 31, 2) - 1.0).abs() * 2.6;
    let fine = 1.0 - (2.0 * field(a * 2.4, b * 2.4, seed + 47, 3) - 1.0).abs() * 2.6;
    let (net, fine) = (net.max(0.0), fine.max(0.0));
    let roll = field(a * 0.62, b * 1.15, seed + 131, 3) - 0.5;
    let sand = field(x * 5.0 + wx, y * 5.0 + wy, seed + 61, 6);
    let rock = ((0.47 - field(x * 7.0 + 3.0, y * 7.0, seed + 97, 5)) * 6.0).clamp(0.0, 1.0);
    let chop = field(a * 3.4, b * 4.6, seed + 71, 2) - 0.5;
    let mb = 0.05 + shallow * (0.34 + 0.72 * sand) - 0.2 * shallow * rock + (0.03 + 0.13 * shallow) * (0.7 * net * net + 0.6 * fine * fine) + (0.13 + 0.3 * shallow) * roll + (0.1 + 0.2 * shallow) * chop;
    let far = field(x * 1.9 + 7.0 + wx * 0.7, y * 3.1 + x * 0.9 + wy * 0.7, seed + 83, 5);
    let streak = ((far - 0.575) * 9.0).clamp(0.0, 1.0) * (0.35 + 0.65 * shallow);
    let broken = ((field(a * 1.4, b * 0.9, seed + 113, 3) - 0.52) * 5.0).clamp(0.0, 1.0);
    let foam = streak * broken * (0.3 + 0.7 * fine) * (0.7 + chop).clamp(0.0, 1.0);
    let pale = shallow * shallow * (0.24 * net * fine * (0.5 + roll).max(0.0) + 0.2 * (sand - 0.5).max(0.0));
    (mb.max(0.0), (foam * 0.9 + pale).max(0.0))
}

const CELLS: f32 = 200.0;

fn pixels(u: f32, v: f32, aspect: f32, seed: u32, p: [f32; 3]) -> (f32, f32) {
    let wide = CELLS * aspect;
    let (cx, cy) = ((u * wide).floor(), (v * CELLS).floor());
    let (x, y) = ((cx + 0.5) / CELLS, (cy + 0.5) / CELLS);
    const DITHER: [f32; 16] = [0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0];
    let grid = (DITHER[(cy as usize % 4) * 4 + cx as usize % 4] + 0.5) / 16.0 - 0.5;
    let steps = |t: f32, n: f32| ((t * n + grid).round() / n).clamp(0.0, 1.0);
    let (mx, my) = (aspect * (0.72 + 0.2 * p[0].sin()), 0.19);
    let from = ((x - mx).powi(2) + (y - my).powi(2)).sqrt();
    let t = steps((y / 0.8).min(1.0), 15.0);
    let glow = steps((-from * from * 7.0).exp() * 0.5, 9.0);
    let mut mb = 0.1 + 0.72 * t.powf(1.25) + 0.24 * glow;
    let mut mc = 0.5 * steps(((y - 0.42) / 0.42).clamp(0.0, 1.0), 9.0).powf(1.7) + 0.2 * glow;
    let id = (cx as i32).wrapping_mul(7919).wrapping_add((cy as i32).wrapping_mul(104_729));
    if y < 0.5 && hash(id, seed) > 0.9965 + 0.003 * y {
        mc = 0.35 + 0.55 * hash(id, seed + 1);
    }
    if from < 0.105 {
        let (dx, dy) = (x - mx, y - my);
        let sea = [(-0.035, -0.03, 0.03), (0.02, -0.052, 0.018), (0.03, 0.012, 0.034), (-0.045, 0.034, 0.02), (0.004, 0.062, 0.016)].iter().any(|(sx, sy, r)| (dx - sx).powi(2) + (dy - sy).powi(2) < r * r);
        let rim = ((dx + 0.03).powi(2) + (dy + 0.03).powi(2)).sqrt() > 0.108;
        (mb, mc) = (1.0, if sea { 0.7 } else if rim { 0.8 } else { 0.97 });
    }
    for i in 0..4u32 {
        let f = i as f32;
        let s = seed.wrapping_add(200 + i * 31);
        let gap = 132.0 - 14.0 * f;
        let slot = (cx / gap).floor();
        let mut best = 0.0f32;
        for n in [slot - 1.0, slot, slot + 1.0] {
            let k = n as i32 * 16;
            if hash(k, s) < 0.38 {
                continue;
            }
            let size = 0.7 + 0.6 * hash(k + 1, s);
            let (mid, base) = ((n + 0.2 + 0.6 * hash(k + 2, s)) * gap, (0.34 + 0.11 * f + 0.05 * hash(k + 3, s)) * CELLS);
            if cy >= base.floor() {
                continue;
            }
            for (j, (at, r)) in [(-21.0, 4.5), (-12.0, 8.0), (-1.0, 12.5), (11.0, 9.5), (20.0, 5.5)].iter().enumerate() {
                let r = (r + 3.0 * hash(k + 5 + j as i32, s)) * size;
                let far = ((cx - mid - at * size).powi(2) + (cy - base).powi(2)).sqrt();
                if far < r {
                    best = best.max(1.0 - ((base - cy) / (13.0 * size)).min(1.0) * (far / r).powi(2) * 0.999).max(0.001);
                }
            }
        }
        if best > 0.0 {
            let lit = steps(1.0 - best, 4.0);
            (mb, mc) = (0.5 + 0.09 * f + 0.2 * lit, 0.1 + 0.07 * f + 0.46 * lit);
        }
    }
    let hill = |n: u32, s: f32| {
        let k = cx / CELLS;
        ((ridge(k * s + n as f32 * 5.3, seed + 300 + n) - 0.5) * CELLS).floor() / CELLS
    };
    for i in 0..4u32 {
        let f = i as f32;
        let line = 0.68 + 0.085 * f - hill(i, 2.3 - 0.35 * f) * (0.34 - 0.05 * f);
        let mut top = line;
        if i > 0 {
            let gap = 5.0 + 2.0 * f;
            let slot = (cx / gap).floor();
            for n in [slot - 1.0, slot, slot + 1.0] {
                let r = hash(n as i32, seed + 400 + i);
                if r < 0.34 {
                    continue;
                }
                let foot = (n + 0.5) * gap + (hash(n as i32, seed + 440 + i) - 0.5) * gap * 0.7;
                let tall = (0.02 + 0.03 * r) * (0.7 + 0.42 * f);
                let up = (line + 0.01 - y) / tall;
                if (0.0..1.0).contains(&up) {
                    let tier = (up * 4.0).fract();
                    let half = (1.0 - up) * tall * CELLS * 0.36 * (1.15 - 0.5 * tier) + 0.5;
                    if (cx - foot.floor()).abs() <= half {
                        top = top.min(y);
                    }
                }
            }
        }
        if y >= top {
            let down = steps(((y - line) * 3.2).clamp(0.0, 1.0), 6.0);
            let near = f / 3.0;
            mb = 0.46 * (1.0 - near).powf(1.2) + 0.05 + 0.13 * (1.0 - near) * down;
            mc = 0.16 * (1.0 - near).powi(2) * (1.0 - down);
        }
    }
    (mb, mc)
}

fn chance(w: &Wallpaper) -> ([f32; 3], f32, f32) {
    let mut rng = Rng(w.seed as u64 * 7919 + 17);
    let p = std::array::from_fn(|_| rng.next() * std::f32::consts::TAU);
    let freq = 0.8 + rng.next() * 0.7;
    (p, freq, -0.35 + rng.next() * 0.7)
}

fn mixed(w: &Wallpaper) -> u32 {
    let (times, plus) = match w.art {
        ArtStyle::Aurora => (131, 7),
        ArtStyle::Rain => (97, 3),
        ArtStyle::Tide => (53, 11),
        ArtStyle::Forest => (61, 5),
        ArtStyle::Bubbles => (31, 5),
        ArtStyle::Petals => (43, 9),
        _ => return w.seed,
    };
    w.seed.wrapping_mul(times).wrapping_add(plus) & 0x0FFF_FFFF
}

fn dune(i: usize, u: f32, freq: f32, p: [f32; 3]) -> f32 {
    let f = i as f32;
    0.34 + f * 0.135 + 0.055 * (u * (2.3 + f * 0.6) * freq + p[i % 3] + f * 1.7).sin() + 0.02 * (u * 6.1 + p[(i + 1) % 3] * f).sin()
}

fn peak(i: u32, u: f32, freq: f32, seed: u32) -> f32 {
    let f = i as f32;
    0.66 + f * 0.085 - (0.34 - f * 0.035) * (ridge(u * (2.2 + f * 0.8) * freq + 40.0 + f * 13.0, seed.wrapping_mul(31).wrapping_add(i * 7)) - 0.36)
}

fn planet(p: [f32; 3]) -> (f32, f32, f32) {
    (0.5 + 0.2 * p[0].sin(), 0.54 + 0.06 * p[1].sin(), 0.3)
}

type Silhouette = Box<dyn Fn(u32, f32, f32) -> f32>;

pub fn silhouette(w: &Wallpaper, aspect: f32, pixel: f32) -> Option<(u32, Silhouette)> {
    let ((p, freq, _), seed) = (chance(w), mixed(w));
    let below = move |v: f32, top: f32| ((v - top) / pixel + 0.5).clamp(0.0, 1.0);
    Some(match w.art {
        ArtStyle::Dunes => (5, Box::new(move |i, u, v| below(v, dune(i as usize, u, freq, p)))),
        ArtStyle::Peaks => (5, Box::new(move |i, u, v| below(v, peak(i, u, freq, seed)))),
        ArtStyle::Horizon => {
            let cx = 0.5 + 0.16 * p[0].sin();
            (1, Box::new(move |_, u, v| below(v, 0.7 + 0.32 * (u - cx) * (u - cx))))
        }
        ArtStyle::City => (4, Box::new(move |i, u, v| if v > SHORE { 1.0 } else { tower(i, u, SHORE - v, aspect, pixel, seed).cover })),
        ArtStyle::Aurora => (3, Box::new(move |i, u, v| hill(i, u, v, aspect, pixel, seed))),
        ArtStyle::Tide => (2, Box::new(move |i, u, v| if v > SEA { 1.0 } else { island(i, ISLANDS[i as usize].1, u, v, pixel, seed, p) })),
        ArtStyle::Orbit => {
            let (cx, cy, r) = planet(p);
            (1, Box::new(move |_, u, v| ((r - ((u - cx) * aspect).hypot(v - cy)) / pixel + 0.5).clamp(0.0, 1.0)))
        }
        ArtStyle::Alps => {
            let front = super::alps::ahead(aspect, pixel, seed);
            (1, Box::new(move |_, u, v| front(u, v)))
        }
        _ => return None,
    })
}

pub fn render(w: &Wallpaper, width: u32, height: u32) -> Image {
    let mut img = Image::blank(width, height);
    let (a, b, c) = (linear(&w.a), linear(&w.b), linear(&w.c));
    let ((p, freq, tilt), seed) = (chance(w), mixed(w));
    let aspect = width as f32 / height as f32;

    let pixel = 1.4 / height as f32;
    let shade = |u: f32, v: f32| -> (f32, f32) {
        match w.art {
            ArtStyle::Silk => {
                let s = v + tilt * (u - 0.5) + 0.16 * (u * 3.1 * freq + p[0]).sin() + 0.07 * (u * 7.3 + v * 3.0 + p[1]).sin();
                let fold = 0.5 + 0.5 * (s * 11.0 + 1.6 * (s * 4.2 + u * 2.4 + p[2]).sin()).sin();
                let body = bell((s - 0.58) / 0.34);
                (body * (0.12 + 0.88 * fold * fold), body * fold.powi(9) * (0.25 + 0.6 * u))
            }
            ArtStyle::Glow => {
                let d = |x: f32, y: f32| (((u - x) * aspect).powi(2) + (v - y).powi(2)).sqrt();
                let d1 = d(0.22 + 0.12 * p[0].sin(), 0.25 + 0.1 * p[0].cos());
                let d2 = d(0.78 + 0.1 * p[1].sin(), 0.72 + 0.1 * p[1].cos());
                let d3 = d(0.55 + 0.2 * p[2].sin(), 1.02);
                (0.9 * (-d1 * d1 * 3.2).exp() + 0.55 * (-d2 * d2 * 5.0).exp(), 0.75 * (-d3 * d3 * 5.5).exp() + 0.35 * (-d2 * d2 * 12.0).exp())
            }
            ArtStyle::Horizon => {
                let cx = 0.5 + 0.16 * p[0].sin();
                let h = 0.7 + 0.32 * (u - cx) * (u - cx) - v;
                let side = bell((u - cx) * 2.1);
                let up = h.max(0.0);
                let sky = (side * (-up * 5.2).exp(), side * (-up * 26.0).exp());
                let ground = side * 0.16 * (h.min(0.0) * 9.0).exp();
                let t = (h / pixel + 0.5).clamp(0.0, 1.0);
                (ground + (sky.0 - ground) * t, sky.1 * t)
            }
            ArtStyle::Dunes => {
                let (mut mb, mut mc) = (0.10 * (1.0 - v), 0.0);
                for i in 0..5 {
                    let f = i as f32;
                    let depth = v - dune(i, u, freq, p);
                    let t = (depth / pixel + 0.5).clamp(0.0, 1.0);
                    if t > 0.0 {
                        let depth = depth.max(0.0);
                        let lit = (-depth * (9.0 - f)).exp();
                        let crest = 0.62 * (-depth * 34.0).exp() * (0.25 + 0.75 * bell((u - 0.5 - 0.3 * (p[0] + f).sin()) * 2.2));
                        mb += (0.16 + 0.72 * lit * (1.0 - f * 0.13) - mb) * t;
                        mc += (crest - mc) * t;
                    }
                }
                (mb, mc)
            }
            ArtStyle::Peaks => {
                let (sx, sy) = (0.5 + 0.24 * p[0].sin(), 0.36 + 0.05 * p[1].sin());
                let d = (((u - sx) * aspect).powi(2) + (v - sy).powi(2)).sqrt();
                let disc = ((0.085 - d) / pixel + 0.5).clamp(0.0, 1.0);
                let mut mb = 0.1 + 0.62 * bell((v - 0.62) * 2.2) + 0.2 * (-d * d * 9.0).exp();
                let mut mc = (0.55 * (-d * d * 34.0).exp() + 0.14 * bell((v - 0.6) * 4.0)).max(disc * 0.92);
                for i in 0..5u32 {
                    let f = i as f32;
                    let top = peak(i, u, freq, seed);
                    let t = ((v - top) / pixel + 0.5).clamp(0.0, 1.0);
                    if t > 0.0 {
                        let near = f / 4.0;
                        let haze = ((v - top) * 3.4).clamp(0.0, 1.0) * (1.0 - near);
                        mb += (0.5 * (1.0 - near).powf(1.3) + 0.05 + 0.16 * haze - mb) * t;
                        mc += (0.13 * (1.0 - near).powi(2) * (0.4 + haze) - mc) * t;
                    }
                }
                (mb, mc)
            }
            ArtStyle::City => city(u, v, aspect, pixel, seed, 0.5 + 0.28 * p[0].sin()),
            ArtStyle::Aurora => aurora(u, v, aspect, pixel, seed, p),
            ArtStyle::Rain => rain(u, v, aspect, seed),
            ArtStyle::Contours => contours(u * aspect, v, pixel, freq, p),
            ArtStyle::Tide => tide(u, v, aspect, pixel, seed, p),
            ArtStyle::Forest => forest(u, v, aspect, pixel, seed, p),
            ArtStyle::Ribbons => ribbons(u, v, aspect, pixel, p),
            ArtStyle::Bubbles => bubbles(u, v, aspect, pixel, seed, p),
            ArtStyle::Petals => petals(u, v, aspect, pixel, seed, p),
            ArtStyle::Swell => swell(u, v, aspect, pixel, p),
            ArtStyle::Reef => reef(u, v, aspect, seed, p),
            ArtStyle::Pixels => pixels(u, v, aspect, seed, p),
            ArtStyle::Alps => (0.0, 0.0),
            ArtStyle::Orbit => {
                let (cx, cy, r) = planet(p);
                let (x, y) = ((u - cx) * aspect, v - cy);
                let d = (x * x + y * y).sqrt();
                let turn = -2.3 + 0.5 * p[2].sin();
                let side = 0.5 + 0.5 * (x * turn.cos() + y * turn.sin()) / d.max(1e-4);
                let inside = ((r - d) / pixel + 0.5).clamp(0.0, 1.0);
                let deep = ((r - d) / r).clamp(0.0, 1.0);
                let air = (-(d - r).max(0.0) * 7.0).exp() * side.powi(3);
                let sky = (0.05 + 0.5 * air, 0.5 * (-(d - r).max(0.0) * 34.0).exp() * side.powi(5));
                let lit = side.powi(3) * (-deep * 5.0).exp();
                let ball = (0.03 + 0.95 * lit, 0.95 * side.powi(5) * (-deep * 17.0).exp());
                (sky.0 + (ball.0 - sky.0) * inside, sky.1 + (ball.1 - sky.1) * inside)
            }
        }
    };

    let ready = w.art == ArtStyle::Alps;
    if ready {
        super::alps::fill(&mut img.data, width, height, seed);
    }
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).min(8);
    let rows = (height as usize).div_ceil(threads);
    std::thread::scope(|scope| {
        for (t, chunk) in img.data.chunks_mut(rows * width as usize * 4).enumerate() {
            let shade = &shade;
            let _ = std::thread::Builder::new().stack_size(128 * 1024).spawn_scoped(scope, move || {
                for (i, line) in chunk.chunks_mut(width as usize * 4).enumerate() {
                    let y = t * rows + i;
                    let mut noise = (y as u32).wrapping_mul(7919).wrapping_add(w.seed.wrapping_mul(104_729)) | 1;
                    let v = y as f32 / height as f32;
                    for (x, px) in line.chunks_exact_mut(4).enumerate() {
                        let (mb, mc) = if ready { super::alps::get(px) } else { shade(x as f32 / width as f32, v) };
                        let (mb, mc) = (mb.clamp(0.0, 1.0), mc.clamp(0.0, 1.0));
                        noise ^= noise << 13;
                        noise ^= noise >> 17;
                        noise ^= noise << 5;
                        let grain = ((noise & 0xFFFF) as f32 / 65535.0 - 0.5) * 3.2;
                        for k in 0..3 {
                            let m = a[k] + (b[k] - a[k]) * mb;
                            let m = m + (c[k] - m) * mc;
                            px[k] = (m.max(0.0).powf(1.0 / 2.2) * 255.0 + grain).clamp(0.0, 255.0) as u8;
                        }
                        px[3] = 255;
                    }
                }
            });
        }
    });
    img
}

pub fn at_hour(w: &Wallpaper, hour: u16) -> Wallpaper {
    let (warm, dark) = match hour {
        5 => (0.25, 0.4),
        6 => (0.4, 0.25),
        7 => (0.3, 0.1),
        8 | 16 => (0.15, 0.0),
        9..=15 => (0.0, 0.0),
        17 => (0.3, 0.0),
        18 => (0.42, 0.1),
        19 => (0.35, 0.22),
        20 => (0.18, 0.34),
        21 => (0.06, 0.44),
        _ => (0.0, 0.52),
    };
    let (sky, haze, sun) = if hour < 12 { (0x4A2F5E, 0xA8567E, 0xFFC08A) } else { (0x3A1638, 0x9E2F5C, 0xFF7F4F) };
    let lit = |hex: &str, tint: u32, share: f32, night: f32| Color::hex(hex).mix(Color::rgb(tint), (warm * share).min(1.0)).mix(Color::BLACK, dark * night).to_hex();
    Wallpaper { a: lit(&w.a, sky, 1.1, 1.0), b: lit(&w.b, haze, 1.6, 0.9), c: lit(&w.c, sun, 1.8, 0.75), ..w.clone() }
}

fn now(w: &Wallpaper) -> Wallpaper {
    if w.daylight { at_hour(w, crate::win::clock::now().wHour) } else { w.clone() }
}

pub fn preview(w: &Wallpaper, width: u32, height: u32) -> Option<Image> {
    match w.mode {
        PaperMode::Art => Some(render(&now(w), width, height)),
        _ => Image::load(&source(w)?, width).map(|i| if w.treated() { i.softened(w.dark, w.soft) } else { i }),
    }
}

pub fn source(w: &Wallpaper) -> Option<PathBuf> {
    match w.mode {
        PaperMode::Art => None,
        PaperMode::Image => Some(PathBuf::from(&w.image)).filter(|p| p.is_file()),
        PaperMode::Folder => turn(w),
        PaperMode::Keep => crate::win::wallpaper::current(),
    }
}

fn soft_file(w: &Wallpaper, size: (u32, u32)) -> Option<PathBuf> {
    let from = source(w)?;
    let dir = store::assets_dir();
    std::fs::create_dir_all(&dir).ok()?;
    let when = std::fs::metadata(&from).ok()?.modified().ok();
    let file = dir.join(format!("soft-{:016x}.jpg", crate::view::key_of(&(&from, when, w.dark.to_bits(), w.soft.to_bits(), size))));
    if !touched(&file) {
        prune(&dir, "soft-", 4);
        Image::load_to_cover(&from, size)?.softened(w.dark, w.soft).save_photo(&file).inspect_err(|e| store::log("wallpaper", e)).ok()?;
    }
    Some(file)
}

fn touched(file: &Path) -> bool {
    if let Ok(f) = std::fs::File::options().write(true).open(file) {
        let _ = f.set_modified(SystemTime::now());
    }
    file.exists()
}

fn clock(w: &Wallpaper) -> (u64, Duration) {
    let every = (w.minutes.max(1.0) as f64 * 60_000.0) as u64;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    (now / every, Duration::from_millis(every - now % every))
}

pub fn next_turn(w: &Wallpaper) -> Duration {
    if w.mode == PaperMode::Art {
        let t = crate::win::clock::now();
        return Duration::from_secs(3600 - t.wMinute as u64 * 60 - t.wSecond as u64);
    }
    clock(w).1
}

fn turn(w: &Wallpaper) -> Option<PathBuf> {
    let kinds = ["jpg", "jpeg", "png", "bmp"];
    let mut list: Vec<PathBuf> = std::fs::read_dir(&w.folder)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()).is_some_and(|e| kinds.contains(&e.to_lowercase().as_str())))
        .collect();
    let n = list.len() as u64;
    let at = clock(w).0 + w.seed as u64;
    if n == 0 {
        return None;
    }
    if w.shuffle {
        list.sort_by_cached_key(|p| crate::view::key_of(&(at / n, p)));
    } else {
        list.sort();
    }
    Some(list.swap_remove((at % n) as usize))
}

pub fn file_for(w: &Wallpaper, width: u32, height: u32) -> Option<PathBuf> {
    match w.mode {
        PaperMode::Keep => None,
        _ if w.treated() => soft_file(w, (width, height)),
        PaperMode::Image | PaperMode::Folder => source(w),
        PaperMode::Art => {
            let w = &now(w);
            let dir = store::assets_dir();
            std::fs::create_dir_all(&dir).ok()?;
            let name = format!("art-{:?}-{}-{}-{}-{}-{width}x{height}.png", w.art, &w.a[1..], &w.b[1..], &w.c[1..], w.seed);
            let file = dir.join(name);
            if !touched(&file) {
                prune(&dir, "art-", 18);
                render(w, width, height).save_png(&file).inspect_err(|e| store::log("art", e)).ok()?;
            }
            Some(file)
        }
    }
}

fn prune(dir: &Path, start: &str, most: usize) {
    let mut old: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(start))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    old.sort();
    let extra = old.len().saturating_sub(most);
    old.into_iter().take(extra).for_each(|(_, p)| drop(std::fs::remove_file(p)));
}

#[derive(Clone, Copy, PartialEq)]
pub struct Palette {
    pub surface: Color,
    pub surface_end: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub accent_end: Color,
}

pub fn harmonize(hue: f32, second: f32, light: bool) -> Palette {
    if light {
        Palette {
            surface: Color::from_hsv(hue, 0.02, 1.0),
            surface_end: Color::from_hsv(hue, 0.06, 0.96),
            text: Color::from_hsv(hue, 0.35, 0.15),
            muted: Color::from_hsv(hue, 0.2, 0.4),
            accent: Color::from_hsv(hue, 0.72, 0.68),
            accent_end: Color::from_hsv(second, 0.6, 0.88),
        }
    } else {
        Palette {
            surface: Color::from_hsv(hue, 0.32, 0.11),
            surface_end: Color::from_hsv(second, 0.36, 0.15),
            text: Color::from_hsv(hue, 0.04, 0.97),
            muted: Color::from_hsv(hue, 0.12, 0.76),
            accent: Color::from_hsv(hue, 0.5, 0.96),
            accent_end: Color::from_hsv(second, 0.46, 0.98),
        }
    }
}

fn count(img: &Image) -> ([f32; 24], f32) {
    let small = img.resized(64.min(img.w), 40.min(img.h));
    let mut bins = [0.0f32; 24];
    let mut luma = 0.0;
    for p in small.data.chunks_exact(4) {
        let c = Color { r: p[2] as f32 / 255.0, g: p[1] as f32 / 255.0, b: p[0] as f32 / 255.0, a: 1.0 };
        let (h, s, v) = c.to_hsv();
        luma += c.luma();
        bins[(h / 15.0) as usize % 24] += s * s * v;
    }
    let all = (small.w * small.h).max(1) as f32;
    (bins.map(|b| b / all), luma / all)
}

pub fn hues_of(img: &Image) -> Vec<f32> {
    let (bins, _) = count(img);
    let most = bins.iter().copied().fold(0.0, f32::max);
    let mut strong: Vec<usize> = (0..24).filter(|i| most > 0.0025 && bins[*i] > most * 0.2).collect();
    strong.sort_by(|a, b| bins[*b].total_cmp(&bins[*a]));
    strong.into_iter().map(|i| i as f32 * 15.0 + 7.5).collect()
}

fn hues(img: &Image) -> (f32, f32, f32, f32) {
    let (bins, luma) = count(img);
    let best = (0..24).max_by(|a, b| bins[*a].total_cmp(&bins[*b])).unwrap_or(0);
    let far = |i: usize| (i as i32 - best as i32).rem_euclid(24).min((best as i32 - i as i32).rem_euclid(24));
    let next = (0..24).filter(|i| (2..=6).contains(&far(*i))).max_by(|a, b| bins[*a].total_cmp(&bins[*b])).unwrap_or(best);
    let hue = best as f32 * 15.0 + 7.5;
    let second = if bins[next] > bins[best] * 0.08 { next as f32 * 15.0 + 7.5 } else { hue + 28.0 };
    (hue, second % 360.0, luma, bins[best])
}

pub fn palette_of(img: &Image) -> Palette {
    let (hue, second, luma, _) = hues(img);
    harmonize(hue, second, luma > 0.62)
}

pub fn matches_of(img: &Image) -> [Palette; 4] {
    let (hue, second, luma, _) = hues(img);
    let light = luma > 0.62;
    let own = harmonize(hue, second, light);
    let turned = harmonize(second, hue, light);
    let quiet = |light: bool| {
        let p = harmonize(hue, hue, light);
        let grey = |c: Color, k: f32| {
            let (h, s, v) = c.to_hsv();
            Color::from_hsv(h, s * k, v)
        };
        Palette { surface: grey(p.surface, 0.35), surface_end: grey(p.surface_end, 0.35), text: p.text, muted: grey(p.muted, 0.6), accent: grey(p.accent, 0.45), accent_end: grey(p.accent_end, 0.45) }
    };
    [own, Palette { accent: turned.accent, accent_end: turned.accent_end, ..own }, quiet(light), harmonize(hue, second, !light)]
}

pub fn accents_of(img: &Image, light: bool) -> Option<(Color, Color)> {
    let (hue, second, _, strength) = hues(img);
    let p = harmonize(hue, second, light);
    (strength > 0.012).then_some((p.accent, p.accent_end))
}

#[cfg(test)]
mod turns {
    use super::*;

    #[test]
    fn shuffled_folder_shows_every_picture_once() {
        let dir = std::env::temp_dir().join(format!("luxury-turns-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for n in ["a.jpg", "b.PNG", "c.bmp", "notes.txt"] {
            std::fs::write(dir.join(n), "").unwrap();
        }
        let mut w = Wallpaper { mode: PaperMode::Folder, folder: dir.to_string_lossy().into_owned(), minutes: 1440.0, ..Default::default() };
        w.seed = (3 - clock(&w).0 % 3) as u32;
        let mut seen: Vec<_> = (0..3)
            .map(|_| {
                let f = turn(&w).unwrap();
                w.seed += 1;
                f
            })
            .collect();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), 3);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn noon_keeps_the_colours_and_midnight_darkens_them() {
        let w = Wallpaper::default();
        assert_eq!(at_hour(&w, 12), w);
        let night = at_hour(&w, 0);
        assert!(Color::hex(&night.c).luma() < Color::hex(&w.c).luma());
        assert_eq!(night.seed, w.seed);
    }

    #[test]
    fn grey_covers_leave_the_accent_alone() {
        let flat = |px: [u8; 4]| Image { w: 32, h: 32, data: px.repeat(32 * 32) };
        assert!(accents_of(&flat([90, 90, 90, 255]), false).is_none());
        let (a, _) = accents_of(&flat([200, 40, 20, 255]), false).unwrap();
        assert!(a.b > a.r);
    }

    #[test]
    fn an_empty_choice_shows_nothing() {
        assert!(turn(&Wallpaper { mode: PaperMode::Folder, ..Default::default() }).is_none());
    }
}
