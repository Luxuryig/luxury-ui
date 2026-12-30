use super::stage::Placed;
use crate::feeds::Feeds;
use crate::gfx::{Color, Image, art};
use crate::layout;
use crate::model::*;
use crate::view::{Anim, Look, View};

pub const SIDE: f32 = 40.0;
pub const GAP: f32 = 16.0;
const NEAR: f32 = 24.0;
const INKS: [&str; 2] = ["#1D1D1F", "#F5F5F7"];

#[derive(Clone, Debug, PartialEq)]
pub enum Trouble {
    Overlap,
    Crooked,
    Cut(String),
    Faint,
    Lost(String),
    Clash,
}

#[derive(Clone, Copy)]
struct Item {
    n: usize,
    ink: Rect,
    card: bool,
}

struct Desk {
    area: Rect,
    inner: Rect,
    gap: f32,
    items: Vec<Item>,
    walls: Vec<Rect>,
}

fn join(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect::new(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
}

fn meets(a: Rect, b: Rect, gap: f32) -> bool {
    let q = a.inset(-gap);
    q.x < b.right() && b.x < q.right() && q.y < b.bottom() && b.y < q.bottom()
}

fn common(list: &[f32], low: f32, high: f32) -> Option<f32> {
    let fits: Vec<f32> = list.iter().copied().filter(|v| (low..=high).contains(v)).collect();
    let many = |v: f32| fits.iter().filter(|o| (**o - v).abs() < 1.5).count();
    fits.iter().copied().filter(|v| many(*v) > 1).max_by_key(|v| many(*v))
}

pub fn see_through(s: &Surface, theme: &Theme) -> bool {
    let t = s.dress(theme);
    t.opacity < 0.3 && t.blur != Blur::Liquid
}

fn only(s: &Surface, kinds: &[&str]) -> bool {
    s.modules.iter().filter(|m| m.enabled).all(|m| kinds.contains(&m.kind.as_str()))
}

impl Desk {
    fn new(p: &Profile, placed: &[Placed], area: Rect) -> Self {
        let (mut l, mut t, mut r, mut b) = (area.x, area.y, area.right(), area.bottom());
        let (mut items, mut walls) = (Vec::new(), Vec::new());
        let mut bars = [false; 4];
        for q in placed {
            let Some((n, s)) = p.surfaces.iter().enumerate().find(|(_, s)| s.id == q.id) else { continue };
            if s.is_edge() {
                if s.auto_hide {
                    continue;
                }
                walls.push(q.rect);
                if s.length == Length::Fill || q.rect.w.max(q.rect.h) > area.w * 0.7 {
                    bars[s.edge.index()] = true;
                    match s.edge {
                        Edge::Top => t = t.max(q.rect.bottom()),
                        Edge::Bottom => b = b.min(q.rect.y),
                        Edge::Left => l = l.max(q.rect.right()),
                        Edge::Right => r = r.min(q.rect.x),
                    }
                }
                continue;
            }
            let card = !see_through(s, &p.theme);
            let ink = if card { None } else { q.modules.iter().map(|m| m.1).reduce(join) };
            items.push(Item { n, ink: ink.unwrap_or(q.rect), card });
        }
        let cards: Vec<Rect> = items.iter().filter(|i| i.card).map(|i| i.ink).collect();
        let sides: Vec<f32> = cards.iter().map(|c| (c.x - l).min(r - c.right())).collect();
        let side = common(&sides, 12.0, 120.0).unwrap_or(SIDE);
        let mut gaps = Vec::new();
        for (k, a) in cards.iter().enumerate() {
            for b in &cards[k + 1..] {
                let (dx, dy) = ((b.x - a.right()).max(a.x - b.right()), (b.y - a.bottom()).max(a.y - b.bottom()));
                if dx > 0.0 && dy < 0.0 { gaps.push(dx) } else if dy > 0.0 && dx < 0.0 { gaps.push(dy) }
            }
        }
        let gap = common(&gaps, 6.0, 40.0).unwrap_or(GAP);
        let high = |barred: bool| if barred { NEAR.min(side) } else { side };
        let (top, bottom) = (high(bars[Edge::Top.index()]), high(bars[Edge::Bottom.index()]));
        let inner = Rect::new(l + side, t + top, (r - l - 2.0 * side).max(80.0), (b - t - top - bottom).max(80.0));
        Self { area, inner, gap, items, walls }
    }

    fn lines(&self, size: f32, across: bool, done: &[Rect]) -> Vec<f32> {
        let (from, to, mid) = if across { (self.inner.x, self.inner.right(), self.area.cx()) } else { (self.inner.y, self.inner.bottom(), self.area.cy()) };
        let mut out = vec![from, to - size, mid - size / 2.0];
        for q in done {
            let (a, b) = if across { (q.x, q.right()) } else { (q.y, q.bottom()) };
            out.extend([a, b - size, (a + b - size) / 2.0, b + self.gap, a - self.gap - size]);
        }
        out
    }

    fn free(&self, r: Rect, done: &[Rect]) -> bool {
        let edge = self.area.inset(6.0);
        let inside = r.x >= edge.x && r.y >= edge.y && r.right() <= edge.right() && r.bottom() <= edge.bottom();
        inside && !done.iter().any(|q| meets(*q, r, self.gap - 0.6)) && !self.walls.iter().any(|q| meets(*q, r, 8.0))
    }

    fn nearest(&self, r: Rect, done: &[Rect]) -> Option<Rect> {
        let axis = |at: f32, size: f32, across: bool| {
            let mut all: Vec<(f32, f32)> = self.lines(size, across, done).into_iter().map(|v| (v, (v - at).abs())).collect();
            all.push((at, NEAR));
            all
        };
        let (xs, ys) = (axis(r.x, r.w, true), axis(r.y, r.h, false));
        let spots = xs.iter().flat_map(|x| ys.iter().map(move |y| (x.1 + y.1, Rect::new(x.0, y.0, r.w, r.h))));
        let odd = |s: Rect| done.iter().filter(|q| uneven(**q, s)).count() as f32 * 400.0;
        spots.filter(|s| self.free(s.1, done)).map(|s| (s.0 + odd(s.1), s.1)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|s| Rect::new(s.1.x.round(), s.1.y.round(), r.w, r.h))
    }

    fn settled(&self, n: usize) -> bool {
        let (me, others) = (self.items[n].ink, self.items.iter().enumerate().filter(|(k, _)| *k != n));
        let cards: Vec<Rect> = others.clone().filter(|(_, i)| i.card).map(|i| i.1.ink).collect();
        let all: Vec<Rect> = others.map(|i| i.1.ink).collect();
        let on = |at: f32, size: f32, across: bool| self.lines(size, across, &all).iter().any(|v| (v - at).abs() < 1.1);
        let level = !self.items[n].card || (on(me.x, me.w, true) && on(me.y, me.h, false) && !cards.iter().any(|q| uneven(*q, me)));
        level && self.free(me, &all)
    }
}

pub fn spot(p: &Profile, placed: &[Placed], area: Rect, size: (f32, f32)) -> Option<(f32, f32)> {
    let desk = Desk::new(p, placed, area);
    let cards: Vec<Rect> = desk.items.iter().filter(|i| i.card).map(|i| i.ink).collect();
    let all: Vec<Rect> = desk.items.iter().map(|i| i.ink).collect();
    let (xs, ys) = (desk.lines(size.0, true, &cards), desk.lines(size.1, false, &cards));
    let cost = |r: &Rect| {
        let side = (desk.inner.right() - r.right()).min((r.x - desk.inner.x) + 1.0).max(0.0);
        let near = cards.iter().map(|q| {
            let apart = (r.x - q.right()).max(q.x - r.right()).max(0.0) + (r.y - q.bottom()).max(q.y - r.bottom()).max(0.0);
            let level = (r.x - q.x).abs().min((r.right() - q.right()).abs()).min((r.y - q.y).abs());
            apart + level * 0.6
        });
        near.fold(f32::MAX, f32::min).min(600.0) + side * 1.4 + (r.y - desk.inner.y) * 0.2
    };
    let spots = xs.iter().flat_map(|x| ys.iter().map(move |y| Rect::new(*x, *y, size.0, size.1)));
    let within = |r: &Rect| r.x > desk.inner.x - 1.0 && r.right() < desk.inner.right() + 1.0 && r.y > desk.inner.y - 1.0 && r.bottom() < desk.inner.bottom() + 1.0;
    spots.filter(|r| within(r) && desk.free(*r, &all)).min_by(|a, b| cost(a).total_cmp(&cost(b))).map(|r| (r.x, r.y))
}

pub fn ink(q: &Placed) -> Rect {
    q.modules.iter().map(|m| m.1).reduce(join).unwrap_or(q.rect)
}

fn natural(s: &Surface, theme: &Theme, feeds: &Feeds) -> (f32, f32) {
    let v = View::build(s, &Look::of(s, theme), feeds, &Anim::default(), 1.0, true);
    (v.natural.0.ceil(), v.natural.1.ceil())
}

pub fn fit(s: &mut Surface, theme: &Theme, feeds: &Feeds, shrink: bool) -> bool {
    let was = (s.width, s.height);
    if s.is_edge() || !s.modules.iter().any(|m| m.enabled) {
        return false;
    }
    let (w, _) = natural(s, theme, feeds);
    let old = s.width;
    s.width = if shrink { w } else { old.max(w) }.clamp(40.0, 1600.0);
    let after = natural(s, theme, feeds).0;
    if w > old && after - s.width > (w - old) * 0.6 {
        s.width = old;
    } else {
        s.width = s.width.max(after).min(1600.0);
    }
    let (_, h) = natural(s, theme, feeds);
    let tall = if shrink { h } else { s.height.max(h) }.clamp(30.0, 1200.0);
    s.height = tall;
    was != (s.width, s.height)
}

pub fn too_small(s: &Surface, theme: &Theme, feeds: &Feeds) -> bool {
    let (w, h) = natural(s, theme, feeds);
    let slack = 6.0 + if see_through(s, theme) { 2.0 } else { 1.3 } * s.dress(theme).padding;
    !s.is_edge() && (w > s.width + slack || h > s.height + slack)
}

fn alike(p: &mut Profile, desk: &mut Desk) {
    let old: Vec<Rect> = desk.items.iter().map(|i| i.ink).collect();
    let near = |a: f32, b: f32| (a - b).abs() < 30.0;
    for (k, i) in desk.items.iter_mut().enumerate().filter(|(_, i)| i.card) {
        let me = old[k];
        for other in old.iter().enumerate().filter(|(o, _)| *o != k).map(|o| *o.1) {
            if (near(me.x, other.x) || near(me.right(), other.right())) && other.w > i.ink.w && other.w < me.w * 1.12 {
                i.ink.w = other.w;
            }
            if near(me.y, other.y) && other.h > i.ink.h && other.h < me.h * 1.12 {
                i.ink.h = other.h;
            }
        }
        let s = &mut p.surfaces[i.n];
        (s.width, s.height) = (i.ink.w, i.ink.h);
    }
}

pub fn line_up(p: &mut Profile, placed: &[Placed], area: Rect) -> usize {
    let mut desk = Desk::new(p, placed, area);
    let before: Vec<Rect> = desk.items.iter().map(|i| i.ink).collect();
    let even = |v: f32| (v / 2.0).ceil() * 2.0;
    desk.items.iter_mut().filter(|i| i.card).for_each(|i| (i.ink.w, i.ink.h) = (even(i.ink.w), even(i.ink.h)));
    for _ in 0..12 {
        let sizes: Vec<(f32, f32)> = desk.items.iter().map(|i| (i.ink.w, i.ink.h)).collect();
        alike(p, &mut desk);
        let grew = desk.items.iter().zip(sizes).any(|(i, s)| (i.ink.w, i.ink.h) != s);
        let calm: Vec<bool> = (0..desk.items.len()).map(|n| desk.settled(n)).collect();
        if !calm.contains(&false) {
            if grew {
                continue;
            }
            break;
        }
        let keys: Vec<_> = desk.items.iter().zip(&calm).map(|(i, calm)| (!calm, (i.ink.y / 40.0) as i32, i.ink.x as i32)).collect();
        let mut order: Vec<usize> = (0..keys.len()).collect();
        order.sort_by_key(|k| keys[*k]);
        let mut all = Vec::new();
        for k in order {
            let i = desk.items[k];
            let stays = calm[k] || (!i.card && desk.free(i.ink, &all));
            let to = if stays { None } else { desk.nearest(i.ink, &all) }.unwrap_or(i.ink);
            desk.items[k].ink = to;
            all.push(to);
        }
    }
    let mut moved = 0;
    for (i, from) in desk.items.iter().zip(before) {
        let s = &mut p.surfaces[i.n];
        let Some(at) = placed.iter().find(|q| q.id == s.id).map(|q| q.rect) else { continue };
        let (dx, dy) = (i.ink.x - from.x, i.ink.y - from.y);
        if dx.abs().max(dy.abs()) > 1.1 || (at.w, at.h) != (s.width, s.height) {
            layout::set_widget_position(s, area, at.x + dx, at.y + dy);
            moved += 1;
        }
    }
    moved
}

fn uneven(a: Rect, b: Rect) -> bool {
    let off = |list: [f32; 3]| {
        let least = list.iter().map(|v| v.abs()).fold(f32::MAX, f32::min);
        least > 1.5 && least <= 14.0
    };
    let shared = |a0: f32, a1: f32, b0: f32, b1: f32| (a1.min(b1) - a0.max(b0)) / (a1 - a0).min(b1 - b0);
    let above = shared(a.x, a.right(), b.x, b.right()) > 0.6 && off([a.x - b.x, a.right() - b.right(), a.cx() - b.cx()]);
    let beside = shared(a.y, a.bottom(), b.y, b.bottom()) > 0.6 && off([a.y - b.y, a.bottom() - b.bottom(), a.cy() - b.cy()]);
    let apart = |a: Rect, b: Rect| (b.x - a.right()).max(a.x - b.right()).max(b.y - a.bottom()).max(a.y - b.bottom());
    (above || beside) && apart(a, b) < 80.0
}

fn far_from(hue: f32, w: &Image) -> bool {
    let strong = art::hues_of(w);
    let apart = |h: f32| (hue - h).rem_euclid(360.0).min((h - hue).rem_euclid(360.0));
    strong.first().is_some_and(|h| apart(*h) < 152.0) && strong.iter().all(|h| apart(*h) > 62.0)
}

pub fn part_of(wall: &Image, screen: Rect, r: Rect) -> f32 {
    let k = (wall.w as f32 / screen.w).min(wall.h as f32 / screen.h);
    let (ox, oy) = ((wall.w as f32 - screen.w * k) / 2.0, (wall.h as f32 - screen.h * k) / 2.0);
    wall.luma_in(Rect::new(ox + (r.x - screen.x) * k, oy + (r.y - screen.y) * k, r.w * k, r.h * k))
}

fn lost_on(s: &Surface, theme: &Theme, behind: f32) -> bool {
    let t = s.dress(theme);
    let over = Color::rgb(0).mix(Color::WHITE, behind).mix(Color::hex(&t.surface), t.opacity);
    see_through(s, theme) && Color::hex(&t.text).contrast(over) < 2.0
}

fn reads(s: &Surface) -> bool {
    !only(s, &["photo", "visualizer", "spacer", "games", "script"]) && !s.modules.iter().any(|m| m.on("depth") || m.str("face") == "Glass")
}

pub fn troubles(p: &Profile, placed: &[Placed], area: Rect, screen: Rect, feeds: &Feeds, wall: Option<&Image>) -> Vec<Trouble> {
    let desk = Desk::new(p, placed, area);
    let mut out = Vec::new();
    let solid: Vec<&Item> = desk.items.iter().filter(|i| !only(&p.surfaces[i.n], &["photo", "separator", "spacer", "visualizer"])).collect();
    let over = |a: Rect, b: Rect| {
        let both = a.intersect(&b);
        both.w * both.h > 0.04 * (a.w * a.h).min(b.w * b.h)
    };
    let pairs = || solid.iter().enumerate().flat_map(|(k, a)| solid[k + 1..].iter().map(move |b| (**a, **b)));
    if pairs().any(|(a, b)| over(a.ink, b.ink)) || solid.iter().any(|i| desk.walls.iter().any(|w| over(i.ink, *w))) {
        out.push(Trouble::Overlap);
    } else if pairs().any(|(a, b)| a.card && b.card && uneven(a.ink, b.ink)) {
        out.push(Trouble::Crooked);
    }
    for i in &desk.items {
        let s = &p.surfaces[i.n];
        if too_small(s, &p.theme, feeds) {
            out.push(Trouble::Cut(s.id.clone()));
        }
        if let Some(w) = wall.filter(|_| reads(s))
            && lost_on(s, &p.theme, part_of(w, screen, i.ink))
        {
            out.push(Trouble::Lost(s.id.clone()));
        }
    }
    if super::pages::clearer(&p.theme).is_some() {
        out.push(Trouble::Faint);
    }
    let (hue, sat, _) = Color::hex(&p.theme.accent).to_hsv();
    let (end, more, _) = Color::hex(&p.theme.accent_end).to_hsv();
    if let Some(w) = wall
        && sat > 0.3
        && !p.wallpaper.follow
        && far_from(hue, w)
        && (more < 0.3 || far_from(end, w))
    {
        out.push(Trouble::Clash);
    }
    out
}

pub fn suit(s: &mut Surface, theme: &Theme, behind: f32) {
    if s.style.text.as_deref().is_some_and(|t| INKS.contains(&t)) {
        s.style.text = None;
    }
    if lost_on(s, theme, behind) {
        s.style.text = Some(INKS[(behind < 0.45) as usize].into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::{bare, m, widget};
    use crate::studio::palettes;
    use crate::studio::stage::compose;

    fn laid(p: &Profile, area: Rect, feeds: &Feeds, wall: Option<&Image>) -> Vec<Placed> {
        compose(p, (area.w / 8.0) as u32, (area.h / 8.0) as u32, area, feeds, wall, None, None, area).1
    }

    fn dice(mut n: u64) -> impl FnMut(usize) -> usize {
        move |most| {
            n ^= n << 13;
            n ^= n >> 7;
            n ^= n << 17;
            n as usize % most
        }
    }

    #[test]
    fn a_mess_is_put_in_line_and_stays_there() {
        let feeds = Feeds::sample();
        let kinds = ["clock", "weather", "media", "calendar", "todo", "rings", "timer", "note", "levels"];
        let mut next = dice(0x9E37_79B9_7F4A_7C15);
        let mut wrong = Vec::new();
        for turn in 0..160 {
            let (w, h) = [(1920.0, 1080.0), (2560.0, 1440.0), (1536.0, 864.0)][turn % 3];
            let area = Rect::new(0.0, 0.0, w, h);
            let mut p = crate::presets::velvet();
            p.surfaces.retain(Surface::is_edge);
            for _ in 0..2 + next(4) {
                let part = Module::new(kinds[next(kinds.len())]);
                let style = if next(5) == 0 { bare() } else { Style::default() };
                let mut s = widget("One", (Align::Start, Align::Start, 0.0, 0.0), (180.0 + next(180) as f32, 100.0 + next(120) as f32), style, vec![part]);
                fit(&mut s, &p.theme, &feeds, false);
                layout::set_widget_position(&mut s, area, next(w as usize - 200) as f32, next(h as usize - 200) as f32);
                p.surfaces.push(s);
            }
            let placed = laid(&p, area, &feeds, None);
            line_up(&mut p, &placed, area);
            let placed = laid(&p, area, &feeds, None);
            let found = troubles(&p, &placed, area, area, &feeds, None);
            if !found.is_empty() {
                wrong.push(format!("{turn}: {found:?} {:?}", placed.iter().map(|q| (q.rect.x, q.rect.y, q.rect.w, q.rect.h)).collect::<Vec<_>>()));
            }
            let before = p.clone();
            line_up(&mut p, &placed, area);
            if p != before {
                let two: Vec<_> = p.surfaces.iter().zip(&before.surfaces).filter(|(a, b)| a != b).map(|(a, b)| [b, a].map(|s| (s.offset_x, s.offset_y, s.width, s.height))).collect();
                wrong.push(format!("{turn}: moved again {two:?} {:?}", placed.iter().map(|q| (q.rect.x, q.rect.y, q.rect.w, q.rect.h)).collect::<Vec<_>>()));
            }
        }
        assert!(wrong.is_empty(), "{} wrong: {:#?}", wrong.len(), &wrong[..wrong.len().min(8)]);
    }

    #[test]
    fn a_new_widget_finds_a_free_place() {
        let feeds = Feeds::sample();
        let area = Rect::new(0.0, 0.0, 1920.0, 1080.0);
        let mut p = crate::presets::velvet();
        p.surfaces.retain(Surface::is_edge);
        for n in 0..9 {
            let placed = laid(&p, area, &feeds, None);
            let mut s = widget("One", (Align::Start, Align::Start, 0.0, 0.0), (340.0, 170.0), Style::default(), vec![m("weather", Align::Start, &[])]);
            fit(&mut s, &p.theme, &feeds, false);
            let (x, y) = spot(&p, &placed, area, (s.width, s.height)).unwrap_or_else(|| panic!("no room for {n}"));
            layout::set_widget_position(&mut s, area, x, y);
            p.surfaces.push(s);
            let placed = laid(&p, area, &feeds, None);
            assert_eq!(troubles(&p, &placed, area, area, &feeds, None), [], "after {n}");
        }
        assert!(spot(&p, &laid(&p, area, &feeds, None), area, (1800.0, 900.0)).is_none());
    }

    #[test]
    fn ready_made_setups_are_left_in_peace() {
        let feeds = Feeds::sample();
        let mut wrong = Vec::new();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0)] {
            let area = Rect::new(0.0, 0.0, w, h);
            for p in crate::presets::all() {
                let wall = art::preview(&p.wallpaper, 480, 270);
                let found = troubles(&p, &laid(&p, area, &feeds, wall.as_ref()), area, area, &feeds, wall.as_ref());
                if !found.is_empty() {
                    let names: Vec<_> = found.iter().map(|t| match t {
                        Trouble::Cut(id) | Trouble::Lost(id) => format!("{t:?} {}", p.surfaces.iter().find(|s| s.id == *id).map_or("", |s| s.name.as_str())),
                        _ => format!("{t:?}"),
                    }).collect();
                    wrong.push(format!("{} at {w}: {names:?}", p.name));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn every_mood_gives_colours_that_can_be_read() {
        let mut wrong = Vec::new();
        for style in ArtStyle::ALL {
            for n in 0..crate::moods::EACH {
                let paper = crate::moods::paper(*style, n, &Wallpaper::default());
                let wall = art::render(&paper, 160, 90);
                for (k, c) in art::matches_of(&wall).iter().enumerate() {
                    let mut p = Profile { wallpaper: paper.clone(), ..Default::default() };
                    palettes::apply(&mut p, c);
                    for f in 0..palettes::FEELS.len() {
                        palettes::feel(&mut p, f);
                        if super::super::pages::clearer(&p.theme).is_some() {
                            wrong.push(format!("{style:?} {n} match {k} feel {f}"));
                        }
                    }
                    let (hue, sat, _) = c.accent.to_hsv();
                    if k == 0 && sat > 0.3 && far_from(hue, &wall) {
                        wrong.push(format!("{style:?} {n} clashes with itself"));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{} wrong: {:#?}", wrong.len(), &wrong[..wrong.len().min(20)]);
    }

    #[test]
    fn any_main_colour_can_be_read() {
        for n in 0..360 {
            for (s, v) in [(1.0, 1.0), (0.6, 0.5), (0.1, 0.9), (0.0, 0.0), (1.0, 0.2)] {
                for light in [false, true] {
                    let c = palettes::from_main(Color::from_hsv(n as f32, s, v), light);
                    let mut p = Profile::default();
                    palettes::apply(&mut p, &c);
                    assert!(super::super::pages::clearer(&p.theme).is_none(), "{n} {s} {v} {light}");
                    assert_eq!(palettes::is_light(&p.theme), light, "{n} {s} {v}");
                }
            }
        }
    }

    #[test]
    fn text_without_a_card_turns_dark_on_a_bright_wall() {
        let theme = Theme::default();
        let mut s = widget("Clock", (Align::Start, Align::Start, 0.0, 0.0), (300.0, 200.0), bare(), vec![m("clock", Align::Start, &[])]);
        suit(&mut s, &theme, 0.9);
        assert_eq!(s.style.text.as_deref(), Some(INKS[0]));
        suit(&mut s, &theme, 0.1);
        assert_eq!(s.style.text, None);
    }
}
