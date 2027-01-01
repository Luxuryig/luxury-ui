use super::kit::*;
use super::tidy::{GAP, SIDE};
use crate::feeds::Feeds;
use crate::gfx::depth::Front;
use crate::gfx::{Canvas, Color, Image, art};
use crate::layout;
use crate::model::*;
use crate::shell::{self, Extra};
use crate::view::{Anim, Look, View};
use crate::win::monitor::Monitor;
use windows::Win32::UI::WindowsAndMessaging::{IDC_SIZEALL, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE};

#[derive(Clone)]
pub struct Placed {
    pub id: String,
    pub rect: Rect,
    pub modules: Vec<(String, Rect)>,
}

#[derive(Clone)]
pub struct Drag {
    pub id: String,
    pub grip: &'static str,
    pub from: (f32, f32),
    pub start: Rect,
    pub moved: bool,
}

#[derive(Default)]
pub struct Stage {
    pub image: Option<Image>,
    pub blur: Option<Image>,
    pub placed: Vec<Placed>,
    pub drag: Option<Drag>,
    pub guides: Vec<(bool, f32)>,
    wall: Option<Image>,
    plain: Option<(std::path::PathBuf, u32, Image)>,
    wall_of: Option<(Wallpaper, u32, u32, u16)>,
    seen: Option<(Profile, u32, u32, String, Rect, Option<Extra>)>,
    pub stale: bool,
    pub version: u32,
}

pub struct Selection {
    pub surface: Option<String>,
    pub module: Option<String>,
}

pub fn visible<'p>(p: &'p Profile, monitor: Option<(&Monitor, &[Monitor])>) -> Vec<&'p Surface> {
    let on = |s: &Surface| match monitor {
        None => true,
        Some((m, all)) => m.matches(&s.monitor) || (m.primary && !all.iter().any(|x| x.matches(&s.monitor))),
    };
    let mut list: Vec<&Surface> = p.surfaces.iter().filter(|s| s.enabled && on(s)).collect();
    list.sort_by_key(|s| s.is_edge());
    list
}

pub fn draw_setup(c: &mut Canvas, list: &[&Surface], theme: &Theme, screen: Rect, area: Rect, feeds: &Feeds, blur: Option<&Image>, paper: Option<(&Wallpaper, (u32, u32))>) -> Vec<Placed> {
    let mut out = Vec::new();
    let anim = Anim::default();
    let k = c.scale;
    for s in list {
        let mut look = Look::of(s, theme);
        if look.follows_wall(s) {
            let r = s.strip(area);
            let under = c.copy_part(((r.x * k) as i32, (r.y * k) as i32), ((r.w * k) as i32, (r.h * k) as i32));
            look.suit(under.luma_in(Rect::new(0.0, 0.0, under.w as f32, under.h as f32)));
        }
        let view = View::build(s, &look, feeds, &anim, k, true);
        let rect = layout::place(s, area, view.natural);
        let deep = paper.filter(|w| s.goes_behind(w.0)).map(|(w, size)| {
            let r = rect.inset(-look.margin());
            let (at, wide) = (((r.x * k) as i32, (r.y * k) as i32), ((r.w * k) as i32, (r.h * k) as i32));
            (w, size, at, wide, c.copy_part(at, wide))
        });
        if let Some(b) = blur.filter(|_| look.blur.by_windows() && look.opacity > 0.0) {
            let (kx, ky) = (b.w as f32 / screen.w, b.h as f32 / screen.h);
            let part = Rect::new((rect.x - screen.x) * kx, (rect.y - screen.y) * ky, rect.w * kx, rect.h * ky);
            c.image_part(b, rect, look.radius, 1.0, part);
        }
        let mut soft = look.clone();
        if look.blur.by_windows() {
            soft.opacity *= 0.72;
        }
        if !s.in_bubbles() {
            soft.paint_panel(c, rect);
        }
        let painted = view.paint(c, rect, &look, &anim);
        if let (Some((w, size, at, wide, under)), Some((_, b))) = (deep, painted.modules.first())
            && let Some(front) = Front::new(w, size, (screen.w * k, screen.h * k), at, wide, Rect::new(b.x * k, b.y * k, b.w * k, b.h * k))
        {
            c.go_behind(&front, at, Some(&under));
        }
        out.push(Placed { id: s.id.clone(), rect, modules: painted.modules });
    }
    out
}

pub fn compose(p: &Profile, w: u32, h: u32, screen: Rect, feeds: &Feeds, wall: Option<&Image>, blur: Option<&Image>, on: Option<(&Monitor, &[Monitor])>, area: Rect) -> (Image, Vec<Placed>) {
    let mut img = Image::blank(w, h);
    let mut placed = Vec::new();
    if let Some(mut c) = Canvas::new(&mut img.data, w, h, w as f32 / screen.w) {
        c.fill(screen, 0.0, Color::rgb(0x2A2125));
        if let Some(i) = wall {
            c.image(i, screen, 0.0, 1.0, true);
        }
        let bar = Color::rgb(0x1C1C1E).with_alpha(0.82);
        c.fill(Rect::new(0.0, area.bottom(), screen.w, screen.h - area.bottom()), 0.0, bar);
        c.fill(Rect::new(0.0, 0.0, screen.w, area.y), 0.0, bar);
        placed = draw_setup(&mut c, &visible(p, on), &p.theme, screen, area, feeds, blur, wall.map(|i| (&p.wallpaper, (i.w, i.h))));
        c.round_off(screen, p.system.screen_corners);
    }
    (img, placed)
}

fn grips(s: &Surface, b: Rect) -> Vec<(&'static str, f32, f32)> {
    if s.is_edge() {
        return vec![match s.edge {
            Edge::Top => ("s", b.cx(), b.bottom()),
            Edge::Bottom => ("n", b.cx(), b.y),
            Edge::Left => ("e", b.right(), b.cy()),
            Edge::Right => ("w", b.x, b.cy()),
        }];
    }
    vec![
        ("nw", b.x, b.y),
        ("n", b.cx(), b.y),
        ("ne", b.right(), b.y),
        ("e", b.right(), b.cy()),
        ("se", b.right(), b.bottom()),
        ("s", b.cx(), b.bottom()),
        ("sw", b.x, b.bottom()),
        ("w", b.x, b.cy()),
    ]
}

fn free(list: &[&Surface], area: Rect) -> Rect {
    let (mut l, mut t, mut r, mut b) = (area.x, area.y, area.right(), area.bottom());
    for s in list.iter().filter(|s| s.keeps_clear()) {
        let took = s.strip(area);
        match s.edge {
            Edge::Top => t = t.max(took.bottom()),
            Edge::Bottom => b = b.min(took.y),
            Edge::Left => l = l.max(took.right()),
            Edge::Right => r = r.min(took.x),
        }
    }
    Rect::new(l, t, r - l, b - t)
}

impl Stage {
    pub fn refresh(&mut self, p: &Profile, m: &Monitor, all: &[Monitor], feeds: &Feeds, w: u32, h: u32, area: Rect, extra: Option<Extra>) -> bool {
        let hour = if p.wallpaper.daylight { crate::win::clock::now().wHour } else { 0 };
        let paper = (p.wallpaper.clone(), w, h, hour);
        let mut new_wall = false;
        if self.wall_of.as_ref() != Some(&paper) {
            self.wall = self.paint_wall(&p.wallpaper, w, h);
            self.blur = self.wall.as_ref().map(Image::blurred);
            self.wall_of = Some(paper);
            self.stale = true;
            new_wall = true;
        }
        let same = self.seen.as_ref().is_some_and(|s| s.0 == *p && s.1 == w && s.2 == h && s.3 == m.device && s.4 == area && s.5 == extra);
        if !same || self.stale {
            let (mut img, placed) = compose(p, w, h, m.dips(), feeds, self.wall.as_ref(), self.blur.as_ref(), Some((m, all)), area);
            if let Some(e) = extra {
                shell::draw_extra(&mut img, e, p, feeds, self.wall.as_ref(), w as f32 / m.dips().w, free(&visible(p, Some((m, all))), area));
            }
            self.image = Some(img);
            self.version = self.version.wrapping_add(1);
            self.placed = placed;
            self.seen = Some((p.clone(), w, h, m.device.clone(), area, extra));
            self.stale = false;
        }
        new_wall
    }

    fn paint_wall(&mut self, paper: &Wallpaper, w: u32, h: u32) -> Option<Image> {
        if !paper.treated() {
            self.plain = None;
            return art::preview(paper, w, h);
        }
        let from = art::source(paper)?;
        if self.plain.as_ref().is_none_or(|p| (&p.0, p.1) != (&from, w)) {
            self.plain = Image::load(&from, w).map(|i| (from, w, i));
        }
        self.plain.as_ref().map(|p| p.2.clone().softened(paper.dark, paper.soft))
    }

    pub fn wall(&self) -> Option<&Image> {
        self.wall.as_ref()
    }

    pub fn rect_of(&self, id: &str) -> Option<Rect> {
        self.placed.iter().find(|p| p.id == id).map(|p| p.rect)
    }

    pub fn shift(&mut self, id: &str, dx: f32, dy: f32) {
        if let Some(p) = self.placed.iter_mut().find(|p| p.id == id) {
            p.rect = p.rect.shift(dx, dy);
        }
    }

    pub fn at(&self, x: f32, y: f32) -> Option<&Placed> {
        self.placed.iter().rev().find(|p| p.rect.contains(x, y))
    }

    pub fn edit(&mut self, ui: &mut Ui, r: Rect, screen: Rect, area: Rect, p: &mut Profile, sel: &mut Selection) {
        let k = r.w / screen.w;
        let (x, y) = ((ui.i.x - r.x) / k, (ui.i.y - r.y) / k);
        let over = ui.over(r);
        let near = 8.0 / k;
        let grip = sel.surface.as_ref().and_then(|id| {
            let s = p.surfaces.iter().find(|s| s.id == *id)?;
            let b = self.rect_of(id)?;
            grips(s, b).into_iter().find(|g| (g.1 - x).abs() < near && (g.2 - y).abs() < near).map(|g| g.0)
        });
        let cursor = |g: &str| match g {
            "n" | "s" => IDC_SIZENS,
            "e" | "w" => IDC_SIZEWE,
            "nw" | "se" => IDC_SIZENWSE,
            "ne" | "sw" => IDC_SIZENESW,
            _ => IDC_SIZEALL,
        };
        if over && ui.i.down {
            self.drag = None;
            ui.k.focus = 0;
            ui.k.stop_typing();
            let target = match grip {
                Some(_) => sel.surface.clone(),
                None => {
                    let hit = self.at(x, y).cloned();
                    sel.module = hit.as_ref().and_then(|h| h.modules.iter().find(|m| m.1.contains(x, y)).map(|m| m.0.clone()));
                    sel.surface = hit.map(|h| h.id);
                    ui.k.again = true;
                    sel.surface.clone()
                }
            };
            if let Some(id) = target
                && let Some(start) = self.rect_of(&id)
            {
                self.drag = Some(Drag { id, grip: grip.unwrap_or(""), from: (x, y), start, moved: false });
            }
        }
        if let Some(d) = &mut self.drag {
            ui.k.cursor = cursor(d.grip);
            let (dx, dy) = (x - d.from.0, y - d.from.1);
            d.moved |= dx.abs() + dy.abs() > 4.0 / k;
            let d = d.clone();
            if ui.i.held && d.moved {
                self.guides.clear();
                self.drag_to(&d, (x, y), (dx, dy), area, k, !ui.i.alt, p);
            }
        } else if over && let Some(g) = grip {
            ui.k.cursor = cursor(g);
        }
        if ui.i.up {
            self.drag = None;
            self.guides.clear();
        }

        let accent = ui.k.accent;
        let to = |b: Rect| Rect::new(r.x + b.x * k, r.y + b.y * k, b.w * k, b.h * k);
        ui.c.clipped(r, |c| {
            if let Some(id) = &sel.surface
                && let Some(pl) = self.placed.iter().find(|q| q.id == *id)
                && let Some(s) = p.surfaces.iter().find(|s| s.id == *id)
            {
                c.stroke(to(pl.rect).inset(-3.0), 6.0, 1.5, accent);
                if let Some(m) = sel.module.as_ref().and_then(|m| pl.modules.iter().find(|q| q.0 == *m)) {
                    c.fill(to(m.1).inset(-2.0), 4.0, accent.with_alpha(0.16));
                    c.stroke(to(m.1).inset(-2.0), 4.0, 1.0, accent.with_alpha(0.9));
                }
                for (_, gx, gy) in grips(s, to(pl.rect)) {
                    let b = Rect::new(gx - 4.5, gy - 4.5, 9.0, 9.0);
                    c.fill(b, 3.0, Color::WHITE);
                    c.stroke(b, 3.0, 1.2, accent);
                }
            }
            for (vertical, at) in &self.guides {
                let g = if *vertical { Rect::new(r.x + at * k - 0.5, r.y, 1.0, r.h) } else { Rect::new(r.x, r.y + at * k - 0.5, r.w, 1.0) };
                c.fill(g, 0.0, accent.with_alpha(0.8));
            }
        });
    }

    fn drag_to(&mut self, d: &Drag, at: (f32, f32), by: (f32, f32), screen: Rect, k: f32, snap: bool, p: &mut Profile) {
        let Some(i) = p.surfaces.iter().position(|s| s.id == d.id) else { return };
        if p.surfaces[i].is_edge() {
            let s = &mut p.surfaces[i];
            let base = if s.vertical() { d.start.w } else { d.start.h };
            match d.grip {
                "" => s.edge = layout::nearest_edge(screen, at.0, at.1),
                g => {
                    let grow = match g {
                        "s" => by.1,
                        "n" => -by.1,
                        "e" => by.0,
                        _ => -by.0,
                    };
                    s.thickness = (base + grow).clamp(24.0, 160.0).round();
                }
            }
            return;
        }
        let mut b = d.start;
        if d.grip.is_empty() {
            b = b.shift(by.0, by.1);
            if snap {
                let near = 7.0 / k;
                b.x = self.snap(b.x, b.w, screen.w, true, &d.id, near);
                b.y = self.snap(b.y, b.h, screen.h, false, &d.id, near);
            }
        } else {
            let (mut l, mut t, mut r, mut e) = (b.x, b.y, b.right(), b.bottom());
            if d.grip.contains('w') {
                l = (l + by.0).min(r - 40.0);
            }
            if d.grip.contains('e') {
                r = (r + by.0).max(l + 40.0);
            }
            if d.grip.contains('n') {
                t = (t + by.1).min(e - 30.0);
            }
            if d.grip.contains('s') {
                e = (e + by.1).max(t + 30.0);
            }
            b = Rect::new(l, t, r - l, e - t);
        }
        let s = &mut p.surfaces[i];
        (s.width, s.height) = (b.w.round(), b.h.round());
        layout::set_widget_position(s, screen, b.x, b.y);
    }

    fn snap(&mut self, pos: f32, size: f32, total: f32, across: bool, id: &str, near: f32) -> f32 {
        let mut lines = vec![SIDE, total / 2.0, total - SIDE];
        let mut beside = Vec::new();
        for o in self.placed.iter().filter(|o| o.id != id) {
            let r = o.rect;
            let (from, mid, to) = if across { (r.x, r.cx(), r.right()) } else { (r.y, r.cy(), r.bottom()) };
            lines.extend([from, mid, to]);
            beside.extend([(to + GAP, to + GAP), (from - GAP, from - GAP - size)]);
        }
        let beside = beside.into_iter().filter(|b| (b.1 - pos).abs() < near).min_by(|a, b| (a.1 - pos).abs().total_cmp(&(b.1 - pos).abs()));
        let level = layout::nearest(pos, size, &lines, near);
        match level.filter(|l| beside.is_none_or(|b| (l.1 - pos).abs() <= (b.1 - pos).abs())).or(beside) {
            Some((line, to)) => {
                self.guides.push((across, line));
                to
            }
            None => pos,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{ALL, Input};
    use crate::model::{Edge, Kind, Module, Surface};

    #[test]
    fn wild_settings_are_drawn_without_a_crash() {
        let long = "x\u{5D0}\u{1F600} ".repeat(700);
        let wild = ["", "-1", "0", "1e30", "-1e30", "NaN", "inf", "99999999999", "0.0001", "true", "false", "\u{1F468}\u{200D}\u{1F469}\u{202E}\u{0}", "a\nb|c\n\n[x]\n[x] ", "2027-13-45", "31 February\n0 January x\n9999-12-31 y", &long];
        let feeds = Feeds::sample();
        let area = Rect::new(0.0, 0.0, 640.0, 360.0);
        let mut n = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = |most: usize| {
            n ^= n << 13;
            n ^= n >> 7;
            n ^= n << 17;
            n as usize % most
        };
        for turn in 0..600 {
            let def = &ALL[turn % ALL.len()];
            let mut m = Module::new(def.kind);
            for s in def.settings.iter().filter(|_| def.kind != "script") {
                match s.input {
                    Input::Choice(all) if next(5) > 0 => m.set(s.key, all[next(all.len())]),
                    _ => m.set(s.key, wild[next(wild.len())]),
                }
            }
            let kind = [Kind::Bar, Kind::Dock, Kind::Widget][next(3)];
            let edge = [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right][next(4)];
            let odd = [0.0, -5.0, 40.0, 1e9, f32::NAN, f32::INFINITY];
            let s = Surface { kind, edge, width: odd[next(6)], height: odd[next(6)], thickness: odd[next(6)], offset_x: odd[next(6)], offset_y: odd[next(6)], modules: vec![m], ..Default::default() };
            let mut p = Profile { surfaces: vec![s], ..Default::default() };
            (p.theme.radius, p.theme.font_size, p.theme.padding, p.theme.gap) = (odd[next(6)], odd[next(6)], odd[next(6)], odd[next(6)]);
            crate::store::normalize(&mut p).unwrap();
            compose(&p, 640, 360, area, &feeds, None, None, None, area);
        }
    }
}

#[cfg(test)]
mod odd {
    use super::*;
    use crate::catalog::{self, Input};
    use crate::model::{Kind, Module, Surface};
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use windows::Win32::System::Threading::{GR_GDIOBJECTS, GR_USEROBJECTS, GetCurrentProcess, GetGuiResources, GetProcessHandleCount};

    fn variants(d: &catalog::Def) -> Vec<Vec<(&'static str, String)>> {
        let odd = ["", " ", "0", "-5", "NaN", "inf", "1e400", "\u{1F600}\u{200D}\u{1F525}", "\u{5E9}\u{5DC}\u{5D5}\u{5DD}\n\u{645}", "2027-02-31", "29 February 23:59", "a,b;c|d\n[x] e\n\n[ ]", "://", "C:\\gone\\nothing.png"];
        let long = ["w".repeat(3000), "word \u{E9}\u{1F600} ".repeat(400), "1 May x\n".repeat(300)];
        let ends = |low: bool| d.settings.iter().filter_map(|s| match s.input {
            Input::Slider { min, max, .. } => Some((s.key, if low { min } else { max }.to_string())),
            Input::Toggle => Some((s.key, (!low).to_string())),
            _ => None,
        }).collect::<Vec<_>>();
        let mut all = vec![Vec::new(), ends(true), ends(false)];
        for s in d.settings {
            match s.input {
                Input::Choice(list) => all.extend(list.iter().map(|c| vec![(s.key, c.to_string())])),
                Input::Slider { .. } => all.extend(["NaN", "-1e9", "1e9", "x"].map(|v| vec![(s.key, v.to_string())])),
                Input::Toggle => {}
                _ => all.extend(odd.iter().map(|t| t.to_string()).chain(long.clone()).map(|t| vec![(s.key, t)])),
            }
        }
        all
    }

    #[test]
    fn no_style_breaks_the_popups() {
        let styles = [(9.0, 0.0, 0.0, 0.0, Blur::None), (28.0, 60.0, 40.0, 6.0, Blur::Acrylic), (28.0, 60.0, 40.0, 6.0, Blur::Liquid)];
        let screens = [(640, 480, 2.0), (450, 800, 1.0)];
        std::thread::scope(|t| {
            for (n, (size, radius, pad, border, blur)) in styles.into_iter().enumerate() {
                for (w, h, scale) in screens {
                    t.spawn(move || {
                        let mut p = Profile::default();
                        let s = &mut p.theme;
                        (s.font_size, s.radius, s.padding, s.gap, s.border_width, s.blur, s.opacity) = (size, radius, pad, pad, border, blur, if n == 0 { 0.0 } else { 1.0 });
                        crate::store::normalize(&mut p).unwrap();
                        let all = windows::Win32::Foundation::RECT { left: 0, top: 0, right: w, bottom: h };
                        let screen = crate::win::monitor::Monitor { handle: 0, device: "test".into(), primary: true, bounds: all, work: all, scale };
                        for feeds in [Feeds::sample(), Feeds::new(0)] {
                            assert!(!crate::shell::pictures(&p, &feeds, &screen, &[], None).is_empty());
                        }
                    });
                }
            }
        });
    }

    #[test]
    #[ignore]
    fn drawing_for_hours_keeps_memory_flat() {
        let now = || crate::win::sensors::process_memory(std::process::id()).unwrap_or(0) >> 10;
        let setups: Vec<Profile> = crate::presets::all().into_iter().step_by(3).collect();
        let mut feeds = Feeds::sample();
        let screen = Rect::new(0.0, 0.0, 960.0, 540.0);
        let all = windows::Win32::Foundation::RECT { left: 0, top: 0, right: 960, bottom: 1080 };
        let m = crate::win::monitor::Monitor { handle: 0, device: "test".into(), primary: true, bounds: all, work: all, scale: 1.0 };
        let held = || unsafe {
            let me = GetCurrentProcess();
            let mut n = 0;
            let _ = GetProcessHandleCount(me, &mut n);
            n + GetGuiResources(me, GR_GDIOBJECTS) + GetGuiResources(me, GR_USEROBJECTS)
        };
        let (mut seen, mut handles) = (Vec::new(), Vec::new());
        let turns = std::env::var("TURNS").ok().and_then(|t| t.parse().ok()).unwrap_or(240);
        for turn in 0..turns {
            feeds.minute_for_tests(turn);
            for p in &setups {
                compose(p, 480, 270, screen, &feeds, None, None, None, screen);
            }
            if turn % 8 == 0 {
                crate::shell::pictures(&setups[turn as usize / 8 % setups.len()], &feeds, &m, &[], None);
            }
            if turn % (turns / 10) == turns / 10 - 1 {
                seen.push(now());
                handles.push(held());
            }
        }
        println!("{seen:?} KB, {handles:?} handles");
        assert!(handles[handles.len() - 1] < handles[2] + 20, "{handles:?}");
        assert!(seen[seen.len() - 1] < seen[2] + (6 << 10), "{seen:?}");
    }

    fn spots(v: &mut serde_json::Value, n: &mut usize, change: &mut dyn FnMut(&mut serde_json::Value)) {
        if *n == 0 {
            change(v);
        }
        *n = n.wrapping_sub(1);
        match v {
            serde_json::Value::Array(a) => a.iter_mut().for_each(|v| spots(v, n, change)),
            serde_json::Value::Object(o) => o.values_mut().for_each(|v| spots(v, n, change)),
            _ => {}
        }
    }

    #[test]
    fn a_damaged_setup_is_refused_or_drawn() {
        use serde_json::{Value, json};
        let setups: Vec<Value> = crate::presets::all().iter().map(|p| serde_json::to_value(p).unwrap()).collect();
        let feeds = Feeds::sample();
        let screen = Rect::new(0.0, 0.0, 480.0, 270.0);
        let mut seed = 0x51_7CC1_B727_220A95u64;
        let mut next = |most: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed as usize % most
        };
        let (mut drawn, mut refused) = (0, 0);
        for turn in 0..1500 {
            let mut v = setups[turn % setups.len()].clone();
            for _ in 0..1 + next(6) {
                let mut count = usize::MAX;
                spots(&mut v, &mut count, &mut |_| {});
                let mut at = next(usize::MAX - count);
                let pick = next(12);
                spots(&mut v, &mut at, &mut |v| {
                    *v = match (pick, &*v) {
                        (0, Value::Array(a)) => Value::Array(a.iter().chain(a).chain(a).cloned().collect()),
                        (1, Value::Array(_)) => json!([]),
                        (0..=3, Value::Number(_)) => json!([-1e30, 1e30, 0.0, 0.0001][pick]),
                        (4..=6, Value::Number(_)) => json!([-1i64, 4294967295, 7][pick - 4]),
                        (0..=3, Value::String(_)) => json!(["", "\u{1F600}\u{0}\u{202E}", "#GGG", "Edge"][pick]),
                        (4..=6, Value::String(s)) => json!(s.repeat(40)),
                        (7, Value::Bool(b)) => json!(!b),
                        (8, _) => Value::Null,
                        (9, _) => json!({}),
                        (_, v) => v.clone(),
                    }
                });
            }
            let Ok(mut p) = serde_json::from_value::<Profile>(v) else {
                refused += 1;
                continue;
            };
            if crate::store::normalize(&mut p).is_err() {
                refused += 1;
                continue;
            }
            compose(&p, 480, 270, screen, &feeds, None, None, None, screen);
            crate::share::decode(&crate::share::encode(&p)).unwrap();
            drawn += 1;
        }
        println!("{drawn} drawn, {refused} refused");
        assert!(drawn > 300 && refused > 100, "{drawn} drawn, {refused} refused");
    }

    #[test]
    fn no_setting_breaks_a_part() {
        std::panic::set_hook(Box::new(|_| {}));
        let next = std::sync::atomic::AtomicUsize::new(0);
        let wrong = std::sync::Mutex::new(Vec::new());
        std::thread::scope(|t| {
            for _ in 0..6 {
                t.spawn(|| {
                    let known = [Feeds::sample(), Feeds::new(0)];
                    let screen = Rect::new(0.0, 0.0, 420.0, 260.0);
                    while let Some(d) = catalog::ALL.get(next.fetch_add(1, std::sync::atomic::Ordering::SeqCst)) {
                        for set in variants(d) {
                            let mut m = Module::new(d.kind);
                            m.id = "part".into();
                            set.iter().for_each(|(k, v)| m.set(k, v));
                            let base = Surface { id: "s".into(), modules: vec![m], ..Default::default() };
                            let mut places = Vec::new();
                            if d.in_widgets {
                                for (w, h) in [(40.0, 40.0), (300.0, 180.0)] {
                                    places.push(Surface { kind: Kind::Widget, width: w, height: h, ..base.clone() });
                                }
                            }
                            if d.in_bars {
                                places.push(Surface { edge: Edge::Bottom, ..base.clone() });
                                places.push(Surface { edge: Edge::Left, ..base.clone() });
                            }
                            for (n, s) in places.into_iter().enumerate() {
                                let mut p = Profile { surfaces: vec![s], ..Default::default() };
                                crate::store::normalize(&mut p).unwrap();
                                for (k, feeds) in known.iter().enumerate() {
                                    if catch_unwind(AssertUnwindSafe(|| compose(&p, 420, 260, screen, feeds, None, None, None, screen))).is_err() {
                                        let short: Vec<_> = set.iter().map(|(k, v)| format!("{k}={}", v.chars().take(30).collect::<String>())).collect();
                                        wrong.lock().unwrap().push(format!("{} {short:?} place {n} feeds {k}", d.kind));
                                    }
                                }
                            }
                        }
                    }
                });
            }
        });
        let _ = std::panic::take_hook();
        let wrong = wrong.into_inner().unwrap();
        assert!(wrong.is_empty(), "{} broke: {:#?}", wrong.len(), &wrong[..wrong.len().min(40)]);
    }
}
