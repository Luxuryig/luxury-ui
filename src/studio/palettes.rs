use crate::gfx::Color;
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

pub const MATCHES: [(&str, &str); 4] = [("Matched", "The colours of the wallpaper"), ("Second colour", "Its other colour leads"), ("Quiet", "Calm, almost grey"), ("The other way", "Light instead of dark, or back")];

pub fn from_main(main: Color, light: bool) -> Palette {
    let (hue, sat, _) = main.to_hsv();
    let base = harmonize(hue, (hue + 28.0) % 360.0, light);
    let k = (sat / 0.35).min(1.0);
    let calm = |c: Color| {
        let (h, s, v) = c.to_hsv();
        Color::from_hsv(h, s * k, v)
    };
    let main = main.with_alpha(1.0);
    let accent = main.clear_on(&[calm(base.surface), calm(base.surface_end)], if light { 2.6 } else { 3.0 });
    let (_, s, v) = accent.to_hsv();
    Palette { surface: calm(base.surface), surface_end: calm(base.surface_end), text: calm(base.text), muted: calm(base.muted), accent, accent_end: if k < 0.3 { accent } else { Color::from_hsv((hue + 28.0) % 360.0, s * 0.92, (v * 1.04).min(1.0)) } }
}

pub fn is_light(t: &Theme) -> bool {
    Color::hex(&t.surface).luma() > 0.5
}

pub const FEELS: [(&str, &str); 9] = [
    ("Soft", "Round corners, a gentle shadow"),
    ("Frosted", "Blurred glass"),
    ("Liquid glass", "Bends the wallpaper behind it"),
    ("Flat", "Solid, no lines, no shadow"),
    ("Sharp", "Square corners, narrow letters"),
    ("Outline", "A thin line in your colour"),
    ("Bubbly", "Very round and roomy"),
    ("Terminal", "Typewriter letters"),
    ("Classic", "Elegant letters with serifs"),
];

pub fn feel(p: &mut Profile, n: usize) {
    let old = p.theme.clone();
    let soft = Theme { radius: 18.0, ..Theme::default() };
    let new = match n {
        1 => Theme { radius: 20.0, opacity: 0.56, blur: Blur::Acrylic, shadow: 0.3, ..soft },
        2 => Theme { radius: 26.0, opacity: 0.2, blur: Blur::Liquid, frost: 0.45, shadow: 0.24, number_font: "Segoe UI Variable Display".into(), motion: Motion::Spring, ..soft },
        3 => Theme { radius: 12.0, opacity: 1.0, border_width: 0.0, shadow: 0.0, number_font: "Segoe UI Variable Display".into(), ..soft },
        4 => Theme { radius: 0.0, opacity: 0.96, shadow: 0.0, font: "Bahnschrift".into(), hover: Hover::Glow, speed: 1.6, ..soft },
        5 => Theme { radius: 14.0, opacity: 0.72, border_width: 1.5, accent_border: true, shadow: 0.0, hover: Hover::Glow, ..soft },
        6 => Theme { radius: 32.0, opacity: 0.92, border_width: 0.0, shadow: 0.35, padding: 11.0, gap: 8.0, number_font: "Segoe UI Variable Display".into(), hover: Hover::Lift, motion: Motion::Spring, ..soft },
        7 => Theme { radius: 4.0, opacity: 0.9, accent_border: true, shadow: 0.0, font: "Cascadia Mono".into(), number_font: "Cascadia Mono".into(), font_size: 12.5, hover: Hover::Fill, ..soft },
        8 => Theme { radius: 8.0, opacity: 0.94, shadow: 0.35, font: "Georgia".into(), number_font: "Georgia".into(), hover: Hover::Lift, ..soft },
        _ => soft,
    };
    p.theme = Theme {
        surface: old.surface,
        surface_end: old.surface_end,
        angle: old.angle,
        text: old.text,
        muted: old.muted,
        accent: old.accent,
        accent_end: old.accent_end,
        border: old.border,
        music: old.music,
        ..new
    };
    p.system.corners = match n {
        4 => Corners::Square,
        7 => Corners::Small,
        _ => Corners::Round,
    };
    for s in &mut p.surfaces {
        let y = &mut s.style;
        if y.opacity == Some(0.0) {
            continue;
        }
        let flush = s.kind != Kind::Widget && s.edge_gap == 0.0;
        (y.opacity, y.blur, y.shadow, y.border_width, y.font) = (None, None, None, None, None);
        y.radius = flush.then_some(0.0);
    }
}

pub fn feel_of(t: &Theme) -> Option<usize> {
    (0..FEELS.len()).find(|n| {
        let mut p = Profile { theme: t.clone(), ..Default::default() };
        feel(&mut p, *n);
        p.theme == *t
    })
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
