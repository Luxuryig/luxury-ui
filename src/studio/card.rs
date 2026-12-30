use super::kit::{DIGITS, TEXT, TITLE};
use super::stage;
use crate::feeds::Feeds;
use crate::gfx::text::{Weight, fit, measure};
use crate::gfx::{Canvas, Color, Font, Image, Paint, art};
use crate::model::*;

pub struct Options {
    pub specs: bool,
    pub author: bool,
}

pub fn title(p: &Profile) -> &str {
    if p.name.starts_with(crate::seelen::NAME) { "Luxury UI" } else { &p.name }
}

pub fn render(p: &Profile, feeds: &Feeds, o: &Options) -> Image {
    let (w, h) = (1920u32, 1200u32);
    let screen = Rect::new(0.0, 0.0, 1600.0, 900.0);
    let (sw, sh) = (1520u32, 855u32);
    let wall = art::preview(&p.wallpaper, sw, sh);
    let blur = wall.as_ref().map(Image::blurred);
    let mut shown = p.clone();
    if !o.specs {
        shown.surfaces.iter_mut().for_each(|s| s.modules.retain(|m| m.kind != "specs"));
        shown.surfaces.retain(|s| !s.modules.is_empty());
    }
    for m in shown.surfaces.iter_mut().flat_map(|s| &mut s.modules).filter(|m| matches!(m.kind.as_str(), "agenda" | "news")) {
        m.set("link", crate::agenda::EXAMPLE);
        m.set("second", "");
        m.set("third", "");
    }
    for m in shown.surfaces.iter_mut().flat_map(|s| &mut s.modules) {
        match m.kind.as_str() {
            "watched" => m.set("names", false),
            "games" => m.set("example", true),
            "rates" => {
                m.set("mine", if m.str("codes").trim().eq_ignore_ascii_case("EUR") { "USD" } else { "EUR" });
                m.set("amount", "1");
            }
            _ => {}
        }
    }
    let (shot, _) = stage::compose(&shown, sw, sh, screen, feeds, wall.as_ref(), blur.as_ref(), None, screen);
    let mut img = Image::blank(w, h);
    let t = &p.theme;
    let (accent, end) = (Color::hex(&t.accent), Color::hex(&t.accent_end));
    let ink = Color::rgb(0xFAF6F5);
    let Some(mut c) = Canvas::new(&mut img.data, w, h, 1.0) else { return img };
    let full = Rect::new(0.0, 0.0, w as f32, h as f32);
    c.fill(full, 0.0, Color::rgb(0x120E10));
    if let Some(b) = &blur {
        c.image(b, full, 0.0, 0.55, true);
    }
    c.fill(full, 0.0, Paint::Linear(Color::rgb(0x120E10).with_alpha(0.1), Color::rgb(0x120E10).with_alpha(0.86), 90.0));

    let at = Rect::new(200.0, 70.0, sw as f32, sh as f32);
    c.shadow(at, 22.0, 70.0, 30.0, Color::BLACK.with_alpha(0.7));
    c.image(&shot, at, 22.0, 1.0, false);
    c.stroke(at, 22.0, 1.5, Color::WHITE.with_alpha(0.16));

    let name = Font::new(TITLE, 62.0).weight(Weight::SemiBold);
    let small = Font::new(TEXT, 23.0);
    let shown = fit(title(p), &name, 1.0, 860.0);
    let (nw, nh) = c.text(&shown, &name, at.x, 966.0, ink);
    if o.author && !p.author.is_empty() {
        c.text(&crate::lang::fill("by {}", &[&p.author]), &small, at.x + nw + 18.0, 966.0 + nh - 42.0, ink.with_alpha(0.6));
    }
    let about = if p.tagline == crate::seelen::TAGLINE { "" } else { &p.tagline };
    c.text(&fit(about, &small, 1.0, 860.0), &small, at.x + 2.0, 966.0 + nh + 2.0, ink.with_alpha(0.72));

    let swatches = [&t.surface, &t.text, &t.muted, &t.accent, &t.accent_end];
    let mut x = at.right();
    for s in swatches.iter().rev() {
        x -= 44.0;
        let r = Rect::new(x, 986.0, 58.0, 58.0);
        c.fill(r.inset(-3.0), 32.0, Color::rgb(0x120E10));
        c.fill(r, 29.0, Color::hex(s).with_alpha(1.0));
        c.stroke(r, 29.0, 1.5, Color::WHITE.with_alpha(0.2));
        x -= 4.0;
    }

    if o.specs {
        let list = crate::win::specs::read();
        let (label, value) = (Font::new(TEXT, 18.0), Font::new(DIGITS, 22.0));
        let column = at.w / list.len().max(1) as f32;
        for (i, (k, v)) in list.iter().enumerate() {
            let x = at.x + i as f32 * column;
            c.text(crate::lang::tr(k), &label, x, 1098.0, ink.with_alpha(0.5));
            c.text(&fit(v, &value, 1.0, column - 24.0), &value, x, 1122.0, ink);
        }
    }
    if title(p) == "Luxury UI" {
        return img;
    }
    let mark = Font::new(TEXT, 19.0).weight(Weight::SemiBold);
    let (mw, _) = measure("Luxury UI", &mark, 1.0, None);
    let y = if o.specs { 1062.0 } else { 1112.0 };
    c.text("Luxury UI", &mark, at.right() - mw + 14.0, y, Paint::Linear(accent, end, 0.0));
    img
}
