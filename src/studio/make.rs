use super::tidy::{self, Trouble};
use super::*;
use crate::lang::tr;
use crate::moods;

fn match_paper(p: &mut Profile) {
    let wall = crate::gfx::art::render(&p.wallpaper, 160, 90);
    palettes::apply(p, &crate::gfx::art::palette_of(&wall));
}

pub(super) fn first_try(from: &Profile) -> Profile {
    let mut p = presets::clean();
    p.name = tr("My setup").into();
    p.author.clone_from(&from.author);
    p.tagline.clear();
    p
}

impl Studio {
    pub(super) fn begin(&mut self) {
        let before = self.profile.id.clone();
        let mut p = first_try(&self.profile);
        if let Some(w) = self.stand_in(&p) {
            p.wallpaper = w;
        }
        self.adopt(p, "This one is yours. Your other setups stay as they are");
        if self.profile.id != before {
            self.made = Some(before);
            self.plan = None;
            self.open_tab(0);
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
            self.open_tab(0);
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
        self.say("Arranged. Undo brings your old layout back");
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
        if self.page != Page::Welcome {
            self.say("Undo brings the old one back");
        }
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
        ui.c.fill(tag, 8.0, Color::rgb(0x1C1619).with_alpha(0.94));
        ui.c.stroke(tag, 8.0, 1.0, INK.with_alpha(0.14));
        ui.c.text_center(&words, &f, tag, INK);
        if ui.i.down {
            match hit {
                Some(q) => {
                    let at = ((ui.i.x - r.x) / k, (ui.i.y - r.y) / k);
                    let module = q.modules.iter().find(|m| m.1.contains(at.0, at.1)).map(|m| m.0.clone());
                    self.to_change(Some(q.id), module);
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
        p.wallpaper.follow |= self.made.is_some();
        if self.page != Page::Look && self.live.is_none() {
            self.go_to(Page::Wallpaper);
        }
        self.remake(0, p);
    }

    pub(super) fn moods(&mut self, ui: &mut Ui, p: &mut Profile) {
        if p.wallpaper.mode != PaperMode::Art {
            return;
        }
        let (_, list) = moods::of(p.wallpaper.art);
        let cells = ui.cells(list.len(), 170.0, |w| w * 0.5 + 22.0);
        for (n, mood) in list.iter().enumerate() {
            let r = Rect { h: cells[n].h - 22.0, ..cells[n] };
            let mut w = Wallpaper { daylight: false, follow: false, ..p.wallpaper.clone() };
            moods::paint(&mut w, mood);
            let id = key_of(&("mood", n));
            let hit = ui.press(id, Rect::new(r.x, r.y, r.w, r.h + 22.0));
            self.paper_thumb(ui, &format!("mood-{n}"), &w, r);
            super::sheets::picked(ui, id, r, moods::wears(&p.wallpaper, mood));
            ui.middle(mood.0, &body(12.5), Rect::new(r.x + 2.0, r.bottom() + 5.0, r.w - 4.0, 18.0), INK);
            if hit {
                moods::paint(&mut p.wallpaper, mood);
            }
        }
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

    pub(super) fn designs(&mut self, ui: &mut Ui, p: &mut Profile, i: usize, n: usize) {
        let list = designs::of(&p.surfaces[i].modules[n].kind);
        if list.is_empty() || p.surfaces[i].is_edge() {
            return;
        }
        ui.line("Pick a design", &strong(14.0), Rect::new(ui.x, ui.y, ui.w, 22.0), INK);
        ui.y += 30.0;
        let across = if list.len() > 4 { 4 } else { list.len() };
        let wide = ((ui.w - 6.0 - 10.0 * (across as f32 - 1.0)) / across as f32).min(108.0);
        let tall = wide * 0.62;
        let mut chosen = None;
        for (k, d) in list.iter().enumerate() {
            let r = Rect::new(ui.x + 3.0 + (k % across) as f32 * (wide + 10.0), ui.y + (k / across) as f32 * (tall + 30.0), wide, tall);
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
            super::sheets::picked(ui, id, r, on);
            ui.middle(d.0, &if on { strong(12.0) } else { body(12.0) }, Rect::new(r.x - 4.0, r.bottom() + 5.0, r.w + 8.0, 18.0), INK);
        }
        ui.y += list.len().div_ceil(across) as f32 * (tall + 30.0) + 4.0;
        if let Some(d) = chosen {
            designs::wear(&mut p.surfaces[i].modules[n], d);
            let alone = p.surfaces[i].modules.len() == 1;
            tidy::fit(&mut p.surfaces[i], &p.theme, &self.feeds, alone);
        }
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
    let pairs = plans::PLANS.iter().chain(&palettes::FEELS).chain(&palettes::MATCHES).flat_map(|p| [p.0, p.1]);
    pairs.chain(crate::catalog::ALL.iter().flat_map(|d| designs::of(d.kind)).map(|d| d.0)).chain(["My setup"]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win::monitor::Monitor;

    fn studio() -> Studio {
        let mut s = Studio::bare(Feeds::sample(), 1.0, presets::velvet());
        s.size = (1120, 740);
        let all = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        s.monitors = vec![Monitor { handle: 0, device: "sample".into(), primary: true, bounds: all, work: all, scale: 1.0 }];
        s
    }

    fn send(s: &mut Studio, i: Input) {
        let mut img = Image::blank(1120, 740);
        let mut c = Canvas::new(&mut img.data, 1120, 740, 1.0).unwrap();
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
        s.page = Page::Layout;
        send(&mut s, Input { x: -1.0, y: -1.0, ..Default::default() });
        let (r, before) = (s.stage_rect, s.profile.clone());
        let q = s.stage.placed.last().cloned().unwrap();
        let k = r.w / 1920.0;
        click(&mut s, r.x + q.rect.cx() * k, r.y + q.rect.cy() * k);
        assert!(s.page == Page::Change && s.home == 1 && s.sel.surface == Some(q.id), "{:?}", s.page);
        assert!(s.profile == before);
    }

    fn press(s: &mut Studio, name: &str) {
        (s.kit.ring, s.kit.focus) = (true, key_of(name));
        send(s, Input { x: -1.0, y: -1.0, key: Some(VK_RETURN.0), ..Default::default() });
        s.kit.ring = false;
    }

    fn kinds(p: &Profile) -> Vec<String> {
        p.surfaces.iter().flat_map(|s| std::iter::once(s.name.clone()).chain(s.modules.iter().map(|m| m.kind.clone()))).collect()
    }

    #[test]
    fn your_own_setup_starts_clean() {
        let s = studio();
        let (p, base) = (first_try(&s.profile), presets::clean());
        assert!(kinds(&p) == kinds(&base) && p.theme == base.theme && p.wallpaper == base.wallpaper);
        assert!(p.name == tr("My setup") && p.tagline.is_empty() && p.author == s.profile.author);
    }

    #[test]
    fn three_steps_make_a_setup() {
        let mut s = studio();
        s.profile = first_try(&s.profile);
        s.made = Some("before".into());
        s.open_tab(0);
        send(&mut s, Input { x: -1.0, y: -1.0, ..Default::default() });
        press(&mut s, "hero-go");
        assert!(s.page == Page::Change);
        s.open_tab(0);
        s.turns = 1;
        press(&mut s, "next");
        assert!(s.page == Page::Layout && s.profile.wallpaper.mode == PaperMode::Art && s.undo.len() == 1, "{:?}", s.page);
        s.turns = 3;
        s.kit.anim.set(key_of("hero"), 3.0);
        let before = s.profile.surfaces.clone();
        press(&mut s, "hero-go");
        assert!(s.page == Page::Layout && s.turns == 0 && s.profile.surfaces != before);
        press(&mut s, "next");
        assert!(s.page == Page::Widgets);
        press(&mut s, "next");
        assert!(matches!(s.dialog, Some(Dialog::Finish(_))));
        while !s.undo.is_empty() {
            s.step_back();
        }
        assert!(kinds(&s.profile) == kinds(&presets::clean()));
    }

    #[test]
    fn a_widget_comes_and_goes_with_a_click() {
        let mut s = studio();
        s.profile = first_try(&s.profile);
        s.open_tab(2);
        let mut p = s.profile.clone();
        s.click_part(&mut p, "weather");
        assert!(p.surfaces.len() == s.profile.surfaces.len() + 1 || s.todo.pop().is_some());
        let with = p.clone();
        s.click_part(&mut p, "weather");
        assert!(p != with && s.page == Page::Widgets);
    }

    #[test]
    fn every_page_fits_every_window() {
        for (w, h) in [(1000, 610), (1120, 740), (1900, 1000)] {
            let mut s = studio();
            s.size = (w, h);
            let mut img = Image::blank(w as u32, h as u32);
            for page in super::super::shell::PAGES {
                s.go_to(page);
                s.sel.surface = s.profile.surfaces.first().filter(|_| page.changes()).map(|x| x.id.clone());
                let mut c = Canvas::new(&mut img.data, w as u32, h as u32, 1.0).unwrap();
                s.compose(&mut c, Input { x: -1.0, y: -1.0, ..Default::default() });
                assert!(s.page == page && s.dialog.is_none());
            }
        }
    }

    #[test]
    fn your_own_picture_keeps_you_in_the_steps() {
        let mut s = studio();
        (s.page, s.made) = (Page::Look, Some(String::new()));
        s.wear_picture("C:/a.png".into());
        assert!(s.page == Page::Look && s.profile.wallpaper.follow && s.profile.wallpaper.mode == PaperMode::Image);
        s.page = Page::Layout;
        s.wear_picture("C:/b.png".into());
        assert!(s.page == Page::Wallpaper && s.profile.wallpaper.image == "C:/b.png" && !s.undo.is_empty());
    }

    #[test]
    fn one_press_mends_a_mess() {
        let mut s = studio();
        s.profile = first_try(&s.profile);
        s.profile.wallpaper = moods::paper(ArtStyle::Forest, 0, &s.profile.wallpaper);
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
