use crate::gfx::art::{Palette, harmonize};
use crate::model::*;

pub const CURATED: [(&str, f32, f32, bool); 10] = [
    ("Rose", 344.0, 24.0, false),
    ("Ember", 12.0, 38.0, false),
    ("Brass", 40.0, 62.0, false),
    ("Moss", 96.0, 58.0, false),
    ("Lagoon", 176.0, 142.0, false),
    ("Glacier", 206.0, 186.0, false),
    ("Dusk", 262.0, 318.0, false),
    ("Orchid", 306.0, 350.0, false),
    ("Porcelain", 356.0, 20.0, true),
    ("Linen", 34.0, 48.0, true),
];

pub fn curated(i: usize) -> Palette {
    let (_, a, b, light) = CURATED[i];
    harmonize(a, b, light)
}

pub fn apply(p: &mut Profile, c: &Palette) {
    let t = &mut p.theme;
    t.surface = c.surface.to_hex();
    t.surface_end = c.surface_end.to_hex();
    t.text = c.text.to_hex();
    t.muted = c.muted.to_hex();
    t.accent = c.accent.to_hex();
    t.accent_end = c.accent_end.to_hex();
    t.border = c.text.with_alpha(0.16).to_hex();
    p.system.active_border = t.accent.clone();
    p.system.inactive_border = c.surface_end.to_hex();
    p.surfaces.iter_mut().for_each(|s| {
        let font = s.style.font.take();
        s.style.clear_colors();
        s.style.font = font;
    });
}

pub fn colors(p: &Profile) -> Vec<Option<String>> {
    let t = &p.theme;
    let theme = [&t.surface, &t.surface_end, &t.text, &t.muted, &t.accent, &t.accent_end, &t.border].into_iter().cloned().map(Some);
    let own = p.surfaces.iter().flat_map(|s| [&s.style.surface, &s.style.surface_end, &s.style.text, &s.style.accent, &s.style.border]).filter(|c| c.is_some()).cloned();
    theme.chain(own).collect()
}

pub fn surprise(p: &mut Profile) {
    let id = u64::from_str_radix(&new_id(), 16).unwrap_or(7);
    let pick = |shift: u32, n: u64| (id >> shift) % n;
    let hue = pick(0, 360) as f32;
    let step = [24.0, 38.0, -30.0, 52.0, 150.0, 180.0][pick(9, 6) as usize];
    let light = pick(14, 6) == 0;
    let c = harmonize(hue, (hue + step as f32).rem_euclid(360.0), light);
    apply(p, &c);
    let t = &mut p.theme;
    t.radius = [0.0, 8.0, 14.0, 20.0, 26.0][pick(18, 5) as usize];
    t.opacity = [0.78, 0.86, 0.94, 1.0][pick(22, 4) as usize];
    t.accent_border = pick(25, 4) == 0;
    t.hover = [Hover::Fill, Hover::Lift, Hover::Glow][pick(28, 3) as usize];
    t.angle = pick(31, 8) as f32 * 45.0;
    let base = if light { harmonize(hue, hue, false).surface_end } else { c.surface };
    p.wallpaper = Wallpaper {
        mode: PaperMode::Art,
        art: ArtStyle::ALL[pick(35, ArtStyle::ALL.len() as u64) as usize],
        a: base.to_hex(),
        b: c.accent.mix(base, 0.45).to_hex(),
        c: c.accent_end.to_hex(),
        seed: pick(38, 900) as u32 + 1,
        image: String::new(),
        ..p.wallpaper.clone()
    };
}
