use super::tidy::{self, Trouble};
use super::*;
use crate::lang::tr;
use crate::moods;

pub const STEPS: [(&str, &str); 5] = [
    ("Wallpaper", "Pick one below. The colours of your setup follow it by themselves."),
    ("Colours", "They already match. Pick another match below, or your own main colour."),
    ("Layout", "Pick an arrangement below. You can drag things around on the screen."),
    ("Style", "Pick how everything is drawn."),
    ("Widgets", "Click a widget below and it finds its own place. Click one on the screen to move it."),
];

fn match_paper(p: &mut Profile) {
    let wall = crate::gfx::art::render(&p.wallpaper, 160, 90);
    palettes::apply(p, &crate::gfx::art::palette_of(&wall));
}

pub(super) fn first_try(from: &Profile, area: Rect, feeds: &Feeds) -> Profile {
    let mut p = from.clone();
    p.name = tr("My setup").into();
    p.tagline.clear();
    p.wallpaper = moods::paper(ArtStyle::Forest, 0, &Wallpaper::default());
    p.wallpaper.follow = true;
    p.theme.music = false;
    palettes::feel(&mut p, 0);
    match_paper(&mut p);
    let list = plans::build(0, &p.theme, &p.wallpaper, area, feeds);
    let n = list.len();
    plans::wear(&mut p, list);
    p.surfaces.truncate(n);
    p.surfaces.iter_mut().for_each(|s| s.monitor = "primary".into());
    p
}

fn sketch(ui: &mut Ui, list: &[Surface], t: &Theme, area: Rect, pic: Rect) {
    let k = pic.w / area.w;
    let (card, ink, accent) = (Color::hex(&t.surface), Color::hex(&t.text), Color::hex(&t.accent));
    let on = |r: Rect| Rect::new(pic.x + r.x * k, pic.y + r.y * k, r.w * k, r.h * k);
    for s in list {
        let apps = s.modules.iter().any(|m| m.kind == "apps");
        if s.is_edge() {
            let tall = matches!(s.edge, Edge::Left | Edge::Right);
            let r = on(crate::layout::place(s, area, if tall { (s.thickness, 470.0) } else { (470.0, s.thickness) }));
            let r = if tall { Rect::new(r.x + 2.0, r.y, r.w.max(11.0), r.h) } else { Rect::new(r.x, if s.edge == Edge::Bottom { r.bottom() - r.h.max(11.0) } else { r.y }, r.w, if apps { r.h.max(11.0) } else { r.h.max(7.0) }) };
            let r = if r.w > pic.w - 12.0 { Rect::new(pic.x + 6.0, if s.edge == Edge::Bottom { r.y - 5.0 } else { pic.y + 5.0 }, pic.w - 12.0, r.h) } else { r };
            let round = 3.5;
            ui.c.fill(r, round, card.with_alpha(0.94));
            ui.c.stroke(r, round, 1.0, ink.with_alpha(0.28));
            if apps {
                for n in 0..5 {
                    let at = (n as f32 - 2.0) * 9.0;
                    let b = if tall { Rect::new(r.cx() - 3.0, r.cy() + at - 3.0, 6.0, 6.0) } else { Rect::new(r.cx() + at - 3.0, r.cy() - 3.0, 6.0, 6.0) };
                    ui.c.fill(b, 2.0, if n == 0 { accent } else { ink.with_alpha(0.55) });
                }
            } else {
                for (x, w) in [(5.0, 16.0), (r.w / 2.0 - 7.0, 14.0), (r.w - 25.0, 20.0)] {
                    ui.c.fill(Rect::new(r.x + x, r.cy() - 1.0, w, 2.0), 1.0, ink.with_alpha(0.55));
                }
            }
            continue;
        }
        let r = on(crate::layout::place(s, area, (s.width, s.height)));
        let Some(first) = s.modules.first() else { continue };
        let bare = tidy::see_through(s, t);
        if bare && first.kind == "clock" {
            let size = (first.num("size") * k * 1.5).clamp(15.0, 27.0);
            let wide = size * 3.0;
            let x = if s.anchor_x == Align::Center { r.cx() - wide / 2.0 } else { r.x };
            let at = Rect::new(x, r.cy() - size * 0.8, wide, size * 1.3);
            if s.anchor_x == Align::Center { ui.middle("10:10", &strong(size), at, Color::WHITE) } else { ui.name("10:10", &strong(size), at, Color::WHITE) }
            continue;
        }
        if bare {
            let n = (r.w / 4.0) as usize;
            for i in 0..n {
                let h = r.h.max(16.0) * (0.3 + 0.35 * ((i as f32 * 0.9).sin() + 1.0));
                ui.c.fill(Rect::new(r.x + i as f32 * 4.0, r.cy() - h / 2.0, 2.0, h), 1.0, accent);
            }
            continue;
        }
        ui.c.fill(r, 4.0, card.with_alpha(0.94));
        ui.c.stroke(r, 4.0, 1.0, ink.with_alpha(0.28));
        if let Some(d) = crate::catalog::find(&first.kind) {
            ui.glyph(d.icon, (r.h * 0.62).clamp(8.0, 13.0), r, accent);
        }
    }
}

impl Studio {
    pub(super) fn begin(&mut self) {
        let before = self.profile.id.clone();
        let area = self.area();
        let p = first_try(&self.profile, area, &self.feeds);
        self.adopt(p, "This one is yours. Your other setups stay as they are");
        if self.profile.id != before {
            self.made = Some(before);
            (self.step, self.plan) = (0, Some((self.profile.id.clone(), 0)));
            self.go_to(Page::Make);
        }
    }

    pub(super) fn throw_away(&mut self) {
        let Some(before) = self.made.clone() else { return };
        let id = self.profile.id.clone();
        let back = if self.all.iter().any(|p| p.id == before) { before } else { return };
        self.save_at = None;
        if self.switch(&back) {
            self.all.retain(|p| p.id != id);
            store::delete_profile(&id);
            self.go_to(Page::Setups);
            self.say("Thrown away. You are back in your old setup");
        }
    }

    pub(super) fn use_plan(&mut self, n: usize) {
        let area = self.area();
        let mut p = self.profile.clone();
        let list = plans::build(n, &p.theme, &p.wallpaper, area, &self.feeds);
        plans::wear(&mut p, list);
        self.settle(&mut p, true);
        self.sel = Selection { surface: None, module: None };
        self.plan = Some((p.id.clone(), n));
        self.remake(0, p);
        if self.page != Page::Make {
            self.say("Arranged. Undo brings your old layout back");
        }
    }

    pub(super) fn luck(&mut self) {
        let id = u64::from_str_radix(&new_id(), 16).unwrap_or(7);
        let pick = |shift: u32, n: usize| (id >> shift) as usize % n;
        let area = self.area();
        let mut p = self.profile.clone();
        p.wallpaper = moods::paper(ArtStyle::ALL[pick(0, ArtStyle::ALL.len())], pick(8, moods::EACH), &p.wallpaper);
        p.wallpaper.follow = true;
        match_paper(&mut p);
        palettes::feel(&mut p, pick(14, palettes::FEELS.len()));
        let n = pick(20, plans::PLANS.len());
        let list = plans::build(n, &p.theme, &p.wallpaper, area, &self.feeds);
        plans::wear(&mut p, list);
        self.sel = Selection { surface: None, module: None };
        self.plan = Some((p.id.clone(), n));
        self.remake(0, p);
    }

    fn laid(&self, p: &Profile, area: Rect) -> Vec<stage::Placed> {
        let screen = self.screen();
        let on = self.monitors.get(self.monitor).map(|m| (m, self.monitors.as_slice()));
        stage::compose(p, (screen.w / 4.0) as u32, (screen.h / 4.0) as u32, screen, &self.feeds, None, None, on, area).1
    }

    pub(super) fn settle(&mut self, p: &mut Profile, move_them: bool) -> usize {
        let area = self.area();
        for s in &mut p.surfaces {
            if tidy::too_small(s, &p.theme, &self.feeds) {
                tidy::fit(s, &p.theme, &self.feeds, false);
            }
        }
        let placed = self.laid(p, area);
        let moved = if move_them { tidy::line_up(p, &placed, area) } else { 0 };
        let placed = if moved > 0 { self.laid(p, area) } else { placed };
        self.suit_walls(p, &placed);
        moved
    }

    pub(super) fn suit_walls(&self, p: &mut Profile, placed: &[stage::Placed]) {
        let (Some(wall), screen) = (self.stage.wall(), self.screen()) else { return };
        let theme = p.theme.clone();
        for s in p.surfaces.iter_mut().filter(|s| !s.is_edge()) {
            if let Some(q) = placed.iter().find(|q| q.id == s.id) {
                tidy::suit(s, &theme, tidy::part_of(wall, screen, tidy::ink(q)));
            }
        }
    }

    pub(super) fn suit_new(&mut self, p: &mut Profile, id: &str) {
        let area = self.area();
        let new = Profile { surfaces: p.surfaces.iter().filter(|s| s.id == *id).cloned().collect(), ..p.clone() };
        let placed = self.laid(&new, area);
        self.suit_walls(p, &placed);
    }

    pub(super) fn settle_style(&mut self) {
        let mut p = self.profile.clone();
        self.settle(&mut p, false);
        if p != self.profile {
            self.remake(0, p);
            self.undo.pop();
        }
    }

    pub(super) fn mend(&mut self) {
        let mut p = self.profile.clone();
        let list = std::mem::take(&mut self.troubles);
        if list.contains(&Trouble::Clash)
            && let Some(w) = self.stage.wall()
        {
            palettes::apply(&mut p, &crate::gfx::art::palette_of(w));
        }
        if let Some((text, muted)) = pages::clearer(&p.theme) {
            (p.theme.text, p.theme.muted) = (text, muted);
        }
        let messy = list.iter().any(|t| matches!(t, Trouble::Overlap | Trouble::Crooked | Trouble::Cut(_)));
        self.settle(&mut p, messy);
        self.remake(0, p);
        self.checked = None;
        self.say("Better. Undo brings the old one back");
    }

    pub(super) fn tidy_up(&mut self) {
        let mut p = self.profile.clone();
        let moved = self.settle(&mut p, true);
        if p == self.profile {
            return self.say("Everything is in line already");
        }
        self.remake(0, p);
        self.checked = None;
        self.say(fill("In line again. Widgets moved: {}", &[&moved.to_string()]));
    }

    pub(super) fn check(&mut self, ui: &mut Ui, area: Rect, screen: Rect) {
        if ui.i.held || self.stage.drag.is_some() || self.checked.as_ref() == Some(&self.profile) {
            return;
        }
        let now = tidy::troubles(&self.profile, &self.stage.placed, area, screen, &self.feeds, self.stage.wall());
        self.checked = Some(self.profile.clone());
        ui.k.again |= now != self.troubles;
        self.troubles = now;
    }

    pub(super) fn health(&mut self, ui: &mut Ui) {
        if self.troubles.is_empty() || self.troubles == self.fine {
            return;
        }
        let name = |id: &String| self.profile.surfaces.iter().find(|s| s.id == *id).map_or(String::new(), |s| own(&s.name).to_string());
        let words: Vec<String> = self
            .troubles
            .iter()
            .map(|t| match t {
                Trouble::Overlap => tr("Some widgets lie on top of each other").into(),
                Trouble::Crooked => tr("Some widgets are not quite in line").into(),
                Trouble::Faint => tr("Some text is hard to read").into(),
                Trouble::Clash => tr("The colours don't match the wallpaper").into(),
                Trouble::Cut(id) => fill("{} is cut off", &[&name(id)]),
                Trouble::Lost(id) => fill("{} is hard to see on the wallpaper", &[&name(id)]),
            })
            .collect();
        let high = 84.0 + words.len().min(4) as f32 * 22.0;
        let r = ui.slot(high);
        let a = ui.k.accent;
        ui.c.fill(r, 12.0, a.with_alpha(0.12));
        ui.line("This could look better", &strong(13.0), Rect::new(r.x + 14.0, r.y + 10.0, r.w - 56.0, 20.0), INK);
        if ui.button_at(key_of("mend-not"), Rect::new(r.right() - 36.0, r.y + 6.0, 28.0, 28.0), "\u{E711}", "", Tone::Quiet) {
            self.fine = self.troubles.clone();
            ui.k.again = true;
        }
        for (n, w) in words.iter().take(4).enumerate() {
            let y = r.y + 34.0 + n as f32 * 22.0;
            ui.c.fill(Rect::new(r.x + 15.0, y + 8.0, 5.0, 5.0), 2.5, a);
            ui.name(w, &body(12.5), Rect::new(r.x + 28.0, y, r.w - 40.0, 20.0), INK);
        }
        if ui.button_at(key_of("mend"), Rect::new(r.x + 12.0, r.bottom() - 44.0, r.w - 24.0, 32.0), "\u{E8FB}", "Fix it for me", Tone::Primary) {
            self.todo.push(Todo::Mend);
        }
        ui.gap(4.0);
    }

    pub(super) fn making(&mut self, ui: &mut Ui, p: &mut Profile) {
        let (x, y, w) = (ui.x, ui.y, ui.w);
        let each = (w - 4.0 * 6.0) / STEPS.len() as f32;
        for n in 0..STEPS.len() {
            let r = Rect::new(x + n as f32 * (each + 6.0), y, each, 16.0);
            let id = key_of(&("make-step", n));
            if ui.press(id, r) {
                self.turn_step(n);
                ui.k.again = true;
            }
            let ink = if n <= self.step { ui.k.accent } else { INK.with_alpha(0.14 + 0.2 * ui.heat(id)) };
            ui.c.fill(Rect::new(r.x, r.cy() - 2.0, r.w, 4.0), 2.0, ink);
            ui.ring(id, r, 6.0);
            ui.tip(id, r, STEPS[n].0);
        }
        ui.y += 24.0;
        let (name, about) = STEPS[self.step];
        ui.line(&fill("Step {} of {}", &[&(self.step + 1).to_string(), &STEPS.len().to_string()]), &body(12.0), Rect::new(x, ui.y, w, 18.0), FAINT);
        ui.y += 20.0;
        self.head(ui, name, about);
        match self.step {
            0 => {
                self.moods(ui, p);
                if p.wallpaper.mode == PaperMode::Art {
                    self.shapes(ui, p);
                } else {
                    if ui.button("\u{E8B9}", if p.wallpaper.image.is_empty() { "Choose a picture" } else { "Choose another picture" }, Tone::Plain) {
                        self.todo.push(Todo::PickWallpaper);
                    }
                    ui.slider("Darker", &mut p.wallpaper.dark, 0.0, 0.8, 0.05, "%");
                    ui.slider("Softer", &mut p.wallpaper.soft, 0.0, 1.0, 0.05, "%");
                }
                ui.rule();
                ui.wrapped("No idea yet? Roll the dice until you like one, then go on from there.", &body(12.0), FAINT);
                if ui.button("\u{E8B1}", "Surprise me", Tone::Plain) {
                    self.todo.push(Todo::Luck);
                }
            }
            1 => self.main_colour(ui, p),
            2 | 4 if self.sel.surface.is_some() => {
                self.layout(ui, p);
                return;
            }
            2 | 4 => {
                self.rows(ui, p);
                if ui.button("\u{E8A9}", "Tidy up", Tone::Plain) {
                    self.todo.push(Todo::Tidy);
                }
            }
            _ => self.shape(ui, p),
        }
        self.health(ui);
        if self.step + 1 == STEPS.len() {
            ui.rule();
            ui.field("Give it a name", &mut p.name, "My setup", 60);
        }
    }

    pub(super) fn making_foot(&mut self, ui: &mut Ui, r: Rect) {
        let half = (r.w - 8.0) / 2.0;
        let (left, right) = (Rect::new(r.x, r.y, half, 36.0), Rect::new(r.x + half + 8.0, r.y, half, 36.0));
        if self.step == 0 {
            if self.made.is_some() && ui.button_at(key_of("make-drop"), left, "", "Throw it away", Tone::Quiet) {
                self.todo.push(Todo::ThrowAway);
            }
        } else if ui.button_at(key_of("make-back"), left, "\u{E72B}", "Back", Tone::Plain) {
            self.turn_step(self.step - 1);
            ui.k.again = true;
        }
        let last = self.step + 1 == STEPS.len();
        if ui.button_at(key_of("make-next"), right, if last { "\u{E73E}" } else { "" }, if last { "Done" } else { "Next" }, Tone::Primary) {
            if last {
                self.made = None;
                self.go_to(Page::Setups);
                self.show_mine();
                self.say(if self.running { "Your setup is ready and on the desktop" } else { "Your setup is ready. Press Turn on to see it on the desktop" });
            } else {
                self.turn_step(self.step + 1);
            }
            ui.k.again = true;
        }
    }

    fn turn_step(&mut self, n: usize) {
        self.step = n;
        self.sel = Selection { surface: None, module: None };
        self.finds[1].clear();
        self.kit.stop_typing();
        self.dirty = true;
    }

    pub(super) fn paper_thumb(&mut self, ui: &mut Ui, key: &str, w: &Wallpaper, r: Rect) {
        let fake = Profile { wallpaper: w.clone(), ..Default::default() };
        if self.thumbs.get(key).is_none_or(|t| t.0 != fake) {
            let img = crate::gfx::art::render(w, (r.w * self.scale) as u32, (r.h * self.scale) as u32);
            self.thumbs.insert(key.into(), (fake, img));
        }
        if let Some((_, img)) = self.thumbs.get(key) {
            ui.c.image(img, r, 10.0, 1.0, false);
        }
    }

    pub(super) fn picked(&self, ui: &mut Ui, id: u64, r: Rect, on: bool) {
        let ink = if on { ui.k.accent } else { INK.with_alpha(0.14 + 0.3 * ui.heat(id)) };
        ui.c.stroke(if on { r.inset(-2.0) } else { r }, if on { 12.0 } else { 10.0 }, if on { 2.0 } else { 1.0 }, ink);
        ui.ring(id, r, 10.0);
    }

    pub(super) fn point(&mut self, ui: &mut Ui, r: Rect, screen: Rect, p: &Profile) {
        if !ui.over(r) || ui.i.held && !ui.i.down {
            return;
        }
        let k = r.w / screen.w;
        let hit = self.stage.at((ui.i.x - r.x) / k, (ui.i.y - r.y) / k).cloned();
        ui.k.cursor = windows::Win32::UI::WindowsAndMessaging::IDC_HAND;
        let (words, box_of) = match &hit {
            Some(q) => (p.surfaces.iter().find(|s| s.id == q.id).map_or("", |s| own(&s.name)).to_string(), q.rect),
            None => (tr("Wallpaper").to_string(), Rect::default()),
        };
        let a = ui.k.accent;
        if hit.is_some() {
            let b = Rect::new(r.x + box_of.x * k, r.y + box_of.y * k, box_of.w * k, box_of.h * k);
            ui.c.clipped(r, |c| c.stroke(b.inset(-3.0), 6.0, 1.5, a));
        }
        let f = strong(12.0);
        let w = text::measure(&words, &f, self.scale, None).0 + 22.0;
        let tag = Rect::new((ui.i.x + 14.0).min(r.right() - w - 6.0), (ui.i.y + 18.0).min(r.bottom() - 32.0), w, 26.0);
        if hit.is_some() || self.page != Page::Wallpaper {
            ui.c.fill(tag, 8.0, Color::rgb(0x1C1619).with_alpha(0.94));
            ui.c.stroke(tag, 8.0, 1.0, INK.with_alpha(0.14));
            ui.c.text_center(&words, &f, tag, INK);
        }
        if ui.i.down {
            match hit {
                Some(q) => {
                    let at = ((ui.i.x - r.x) / k, (ui.i.y - r.y) / k);
                    let module = q.modules.iter().find(|m| m.1.contains(at.0, at.1)).map(|m| m.0.clone());
                    self.go_to(Page::Layout);
                    self.sel = Selection { surface: Some(q.id), module };
                }
                None => self.go_to(Page::Wallpaper),
            }
            ui.k.again = true;
        }
    }

    pub(super) fn shapes(&mut self, ui: &mut Ui, p: &mut Profile) {
        match ui.buttons(&[("\u{E8B1}", "New shape", Tone::Plain), ("\u{E8B9}", "Your picture", Tone::Plain)]) {
            Some(0) => p.wallpaper.seed = pages::next_shape(p.wallpaper.seed),
            Some(_) => self.todo.push(Todo::PickWallpaper),
            None => {}
        }
    }

    pub(super) fn wear_picture(&mut self, file: String) {
        let mut p = self.profile.clone();
        (p.wallpaper.mode, p.wallpaper.image) = (PaperMode::Image, file);
        if self.page == Page::Make {
            p.wallpaper.follow = true;
        } else {
            self.page = Page::Wallpaper;
        }
        self.remake(0, p);
    }

    pub(super) fn moods(&mut self, ui: &mut Ui, p: &mut Profile) {
        if p.wallpaper.mode != PaperMode::Art {
            return;
        }
        let wide = (ui.w - 12.0) / 2.0;
        let tall = wide * 0.5625;
        let (_, list) = moods::of(p.wallpaper.art);
        for (n, mood) in list.iter().enumerate() {
            let r = Rect::new(ui.x + (n % 2) as f32 * (wide + 12.0), ui.y + (n / 2) as f32 * (tall + 28.0), wide, tall);
            let mut w = Wallpaper { daylight: false, follow: false, ..p.wallpaper.clone() };
            moods::paint(&mut w, mood);
            let id = key_of(&("mood", n));
            let hit = ui.press(id, Rect::new(r.x, r.y, r.w, r.h + 22.0));
            self.paper_thumb(ui, &format!("mood-{n}"), &w, r);
            self.picked(ui, id, r, moods::wears(&p.wallpaper, mood));
            ui.line(mood.0, &body(12.5), Rect::new(r.x + 2.0, r.bottom() + 4.0, r.w - 4.0, 18.0), INK);
            if hit {
                moods::paint(&mut p.wallpaper, mood);
            }
        }
        ui.y += 3.0 * (tall + 28.0) + 4.0;
    }

    pub(super) fn main_colour(&mut self, ui: &mut Ui, p: &mut Profile) {
        let light = palettes::is_light(&p.theme);
        let mut main = p.theme.accent.clone();
        if ui.color("Main colour", &mut main, false) {
            palettes::apply(p, &palettes::from_main(Color::hex(&main), light));
        }
        let mut tone = light as usize;
        if ui.segmented("", &["Dark", "Light"], &mut tone) {
            palettes::apply(p, &palettes::from_main(Color::hex(&p.theme.accent), tone == 1));
        }
        ui.wrapped("Everything else is worked out from this one colour, so it always fits together.", &body(12.0), FAINT);
    }

    pub(super) fn shape(&mut self, ui: &mut Ui, p: &mut Profile) {
        let t = &mut p.theme;
        ui.slider("Corners", &mut t.radius, 0.0, 40.0, 1.0, "px");
        ui.slider("Opacity", &mut t.opacity, 0.0, 1.0, 0.01, "%");
        ui.slider("Text size", &mut t.font_size, 9.0, 24.0, 0.5, "px");
    }

    pub(super) fn shelf_feels(&mut self, ui: &mut Ui, mut x: f32, r: Rect, p: &mut Profile) -> f32 {
        let now = palettes::feel_of(&p.theme);
        for (n, (name, about)) in palettes::FEELS.iter().enumerate() {
            let b = Rect::new(x, r.y + 12.0, 200.0, 150.0);
            let pic = Rect::new(b.x, b.y, 200.0, 112.5);
            x += 214.0;
            if b.right() < r.x - 220.0 || b.x > r.right() + 220.0 {
                continue;
            }
            let id = key_of(&("feel", n));
            let hit = ui.press(id, b);
            let mut q = Profile { id: format!("feel-{n}"), theme: p.theme.clone(), wallpaper: p.wallpaper.clone(), ..Default::default() };
            palettes::feel(&mut q, n);
            let parts = vec![presets::m("clock", Align::Start, &[("size", "44"), ("stack", "Stacked"), ("date", "Long")]), presets::m("progress", Align::Start, &[("span", "Day"), ("width", "190")])];
            q.surfaces = vec![presets::widget("", (Align::Center, Align::Center, 0.0, 0.0), (250.0, 160.0), Style { padding: Some(20.0), gap: Some(14.0), ..Default::default() }, parts)];
            q.surfaces[0].id = q.id.clone();
            q.surfaces[0].modules.iter_mut().for_each(|m| m.id = m.kind.clone());
            self.thumb(ui, &q, pic);
            self.picked(ui, id, pic, now == Some(n));
            ui.line(name, &strong(13.0), Rect::new(b.x + 2.0, pic.bottom() + 8.0, 196.0, 20.0), INK);
            ui.line(about, &body(11.5), Rect::new(b.x + 2.0, pic.bottom() + 25.0, 196.0, 16.0), MUTED);
            if hit {
                palettes::feel(p, n);
                self.todo.push(Todo::Settle);
            }
        }
        x
    }

    pub(super) fn shelf_plans(&mut self, ui: &mut Ui, mut x: f32, r: Rect, p: &Profile) -> f32 {
        let area = Rect::new(0.0, 0.0, 1600.0, 900.0);
        let paper = Wallpaper { follow: false, ..p.wallpaper.clone() };
        if self.plans.as_ref().is_none_or(|k| k.0 != p.theme || k.1 != paper) && !ui.i.held {
            let list = (0..plans::PLANS.len()).map(|n| plans::build(n, &p.theme, &paper, area, &self.feeds)).collect();
            self.plans = Some((p.theme.clone(), paper, list));
        }
        let Some((theme, paper, lists)) = self.plans.take() else { return x };
        for (n, (name, about)) in plans::PLANS.iter().enumerate() {
            let b = Rect::new(x, r.y + 12.0, 200.0, 150.0);
            let pic = Rect::new(b.x, b.y, 200.0, 112.5);
            x += 214.0;
            if b.right() < r.x - 220.0 || b.x > r.right() + 220.0 {
                continue;
            }
            let id = key_of(&("plan", n));
            let hit = ui.press(id, b);
            self.thumb(ui, &Profile { id: "plan-paper".into(), wallpaper: paper.clone(), ..Default::default() }, pic);
            sketch(ui, &lists[n], &theme, area, pic);
            self.picked(ui, id, pic, self.plan.as_ref().is_some_and(|k| k.0 == p.id && k.1 == n));
            ui.line(name, &strong(13.0), Rect::new(b.x + 2.0, pic.bottom() + 8.0, 196.0, 20.0), INK);
            ui.line(about, &body(11.5), Rect::new(b.x + 2.0, pic.bottom() + 25.0, 196.0, 16.0), MUTED);
            if hit {
                self.todo.push(Todo::Plan(n));
            }
        }
        self.plans = Some((theme, paper, lists));
        x
    }

    pub(super) fn designs(&mut self, ui: &mut Ui, p: &mut Profile, i: usize, n: usize) {
        let list = designs::of(&p.surfaces[i].modules[n].kind);
        if list.is_empty() || p.surfaces[i].is_edge() {
            return;
        }
        let wide = (ui.w - 12.0) / 2.0;
        let tall = wide * 0.5625;
        let mut chosen = None;
        for (k, d) in list.iter().enumerate() {
            let r = Rect::new(ui.x + (k % 2) as f32 * (wide + 12.0), ui.y + (k / 2) as f32 * (tall + 28.0), wide, tall);
            let id = key_of(&("design", k));
            if ui.press(id, Rect::new(r.x, r.y, r.w, r.h + 22.0)) {
                chosen = Some(d);
            }
            let mut m = Module { id: "design".into(), zone: Align::Center, ..p.surfaces[i].modules[n].clone() };
            m.set("depth", false);
            designs::wear(&mut m, d);
            let on = designs::worn(&p.surfaces[i].modules[n], d);
            let mut s = Surface { id: format!("design-{}-{k}", m.kind), modules: vec![m], ..presets::widget("", (Align::Center, Align::Center, 0.0, 0.0), (200.0, 100.0), p.surfaces[i].style.clone(), Vec::new()) };
            if self.thumbs.get(&s.id).is_none_or(|t| t.0.surfaces[0].modules != s.modules || t.0.theme != p.theme) {
                tidy::fit(&mut s, &p.theme, &self.feeds, true);
            } else if let Some(t) = self.thumbs.get(&s.id) {
                (s.width, s.height) = (t.0.surfaces[0].width, t.0.surfaces[0].height);
            }
            let q = Profile { id: s.id.clone(), theme: p.theme.clone(), wallpaper: Wallpaper { follow: false, ..p.wallpaper.clone() }, surfaces: vec![s], ..Default::default() };
            self.thumb(ui, &q, r);
            self.picked(ui, id, r, on);
            ui.line(d.0, &body(12.5), Rect::new(r.x + 2.0, r.bottom() + 4.0, r.w - 4.0, 18.0), INK);
        }
        ui.y += list.len().div_ceil(2) as f32 * (tall + 28.0) + 4.0;
        if let Some(d) = chosen {
            designs::wear(&mut p.surfaces[i].modules[n], d);
            let alone = p.surfaces[i].modules.len() == 1;
            tidy::fit(&mut p.surfaces[i], &p.theme, &self.feeds, alone);
        }
        ui.rule();
    }

    pub(super) fn fold(&mut self, ui: &mut Ui, name: &'static str, f: impl FnOnce(&mut Self, &mut Ui)) {
        let id = key_of(&("fold", name));
        let r = ui.slot(34.0);
        ui.y -= 4.0;
        if ui.press(id, r) && !self.open.remove(name) {
            self.open.insert(name);
        }
        ui.c.fill(r, 9.0, INK.with_alpha(0.04 + 0.05 * ui.heat(id)));
        let seeking = ui.k.seek.is_some_and(|s| s.1);
        let on = self.open.contains(name);
        ui.line(name, &strong(13.0), Rect::new(r.x + 12.0, r.y, r.w - 44.0, r.h), INK);
        ui.glyph(if on { "\u{E70E}" } else { "\u{E70D}" }, 10.0, Rect::new(r.right() - 32.0, r.y, 20.0, r.h), MUTED);
        ui.ring(id, r, 9.0);
        if on || seeking {
            ui.gap(6.0);
            f(self, ui);
            ui.gap(8.0);
        }
        if seeking && !ui.k.seek.is_some_and(|s| s.1) {
            self.open.insert(name);
        }
    }
}

#[cfg(test)]
pub(super) fn said() -> Vec<&'static str> {
    let pairs = STEPS.iter().chain(&plans::PLANS).chain(&palettes::FEELS).chain(&palettes::MATCHES).flat_map(|p| [p.0, p.1]);
    pairs.chain(crate::catalog::ALL.iter().flat_map(|d| designs::of(d.kind)).map(|d| d.0)).chain(["My setup"]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win::monitor::Monitor;

    fn studio() -> Studio {
        let mut s = Studio::bare(Feeds::sample(), 1.0, presets::velvet());
        s.size = (1360, 860);
        let all = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        s.monitors = vec![Monitor { handle: 0, device: "sample".into(), primary: true, bounds: all, work: all, scale: 1.0 }];
        s
    }

    fn send(s: &mut Studio, i: Input) {
        let mut img = Image::blank(1360, 860);
        let mut c = Canvas::new(&mut img.data, 1360, 860, 1.0).unwrap();
        s.compose(&mut c, i);
        s.mouse.held = i.held;
        while let Some(t) = s.todo.pop() {
            s.run_todo(t);
        }
    }

    fn click(s: &mut Studio, x: f32, y: f32) {
        send(s, Input { x, y, ..Default::default() });
        send(s, Input { x, y, down: true, held: true, ..Default::default() });
        send(s, Input { x, y, up: true, ..Default::default() });
        send(s, Input { x: -1.0, y: -1.0, ..Default::default() });
    }

    #[test]
    fn a_click_on_the_preview_opens_what_was_clicked() {
        let mut s = studio();
        s.page = Page::Look;
        send(&mut s, Input { x: -1.0, y: -1.0, ..Default::default() });
        let (r, before) = (s.stage_rect, s.profile.clone());
        let q = s.stage.placed.last().cloned().unwrap();
        let k = r.w / 1920.0;
        click(&mut s, r.x + q.rect.cx() * k, r.y + q.rect.cy() * k);
        assert!(s.page == Page::Layout && s.sel.surface == Some(q.id), "{:?}", s.page);
        assert!(s.profile == before);
    }

    #[test]
    fn every_step_and_choice_works_and_can_be_undone() {
        let mut s = studio();
        s.profile = first_try(&s.profile, Rect::new(0.0, 0.0, 1920.0, 1080.0), &s.feeds);
        s.page = Page::Make;
        for step in 0..STEPS.len() {
            s.step = step;
            for n in 0..3 {
                let before = s.undo.len();
                send(&mut s, Input { x: -1.0, y: -1.0, ..Default::default() });
                let y = s.stage_rect.bottom().max(700.0) + 60.0;
                click(&mut s, NAV + 60.0 + 200.0 * n as f32, y.min(790.0));
                assert!(s.undo.len() <= before + 3, "step {step} choice {n}");
                assert!(s.page == Page::Make && s.step == step);
            }
        }
        assert!(s.profile.wallpaper.art == ArtStyle::Horizon && s.profile.surfaces.len() > 3, "{:?} {}", s.profile.wallpaper.art, s.profile.surfaces.len());
        let last = s.profile.clone();
        while !s.undo.is_empty() {
            s.step_back();
        }
        assert!(s.profile.wallpaper.art == ArtStyle::Forest && s.profile != last);
    }

    #[test]
    fn your_own_picture_keeps_you_in_the_steps() {
        let mut s = studio();
        (s.page, s.step) = (Page::Make, 0);
        s.wear_picture("C:/a.png".into());
        assert!(s.page == Page::Make && s.profile.wallpaper.follow && s.profile.wallpaper.mode == PaperMode::Image);
        s.page = Page::Layout;
        s.wear_picture("C:/b.png".into());
        assert!(s.page == Page::Wallpaper && s.profile.wallpaper.image == "C:/b.png" && !s.undo.is_empty());
    }

    #[test]
    fn one_press_mends_a_mess() {
        let mut s = studio();
        s.profile = first_try(&s.profile, Rect::new(0.0, 0.0, 1920.0, 1080.0), &s.feeds);
        s.page = Page::Layout;
        let mut p = s.profile.clone();
        for _ in 0..3 {
            let card = presets::widget("Card", (Align::Center, Align::Center, 0.0, 0.0), (90.0, 60.0), Style::default(), vec![presets::m("rings", Align::Center, &[])]);
            p.surfaces.push(card);
        }
        (p.theme.accent, p.theme.accent_end) = ("#3050F0".into(), "#3050F0".into());
        p.wallpaper.follow = false;
        s.profile = p.clone();
        send(&mut s, Input { x: -1.0, y: -1.0, ..Default::default() });
        assert!(s.troubles.contains(&Trouble::Overlap) && s.troubles.contains(&Trouble::Clash) && s.troubles.iter().any(|t| matches!(t, Trouble::Cut(_))), "{:?} {:?}", s.troubles, s.stage.wall().map(crate::gfx::art::hues_of));
        s.mend();
        send(&mut s, Input { x: -1.0, y: -1.0, ..Default::default() });
        assert!(s.troubles.is_empty(), "{:?} {:?}", s.troubles, s.stage.placed.iter().map(|q| (q.rect, tidy::ink(q))).collect::<Vec<_>>());
        s.step_back();
        assert!(s.profile == p);
    }

    #[test]
    fn a_style_is_one_step_back() {
        let mut s = studio();
        let old = s.profile.clone();
        let mut p = old.clone();
        palettes::feel(&mut p, 6);
        s.change(0, p);
        s.settle_style();
        s.step_back();
        assert!(s.profile == old);
    }

    #[test]
    fn a_style_is_recognised() {
        for n in 0..palettes::FEELS.len() {
            let mut p = presets::velvet();
            palettes::feel(&mut p, n);
            assert_eq!(palettes::feel_of(&p.theme), Some(n));
        }
    }
}
