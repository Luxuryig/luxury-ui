use super::pages::{ALL, GROUPS, POPULAR, READY};
use super::sheets::picked;
use super::*;
use crate::gfx::{Font, art};
use crate::moods;
use std::rc::Rc;

pub(super) const HOME: [Page; 4] = [Page::Look, Page::Layout, Page::Widgets, Page::Settings];
const COLOURS: [u32; 5] = [0xB8A1F5, 0x8DB4EA, 0x7FD3B4, 0xF5C98A, 0xF0F0F4];
const FIRST: [&str; 8] = ["Night Rice", "Alpenglow", "Lagoon", "Mac Liquid Glass", "Velvet Hour", "Midtown", "Porcelain", "Polaris"];
const STRIP: [&str; 6] = ["Wallpaper", "Colour", "Style", "Bar", "Dock", "Size of everything"];
const MARGIN: f32 = 30.0;
const SIDE: f32 = 356.0;
const FOOT: f32 = 88.0;
const CHIP: f32 = 34.0;

impl Page {
    pub(super) fn info(self) -> (usize, &'static str, &'static str, &'static str, Page) {
        use Page::*;
        match self {
            Look => (0, "Look", "Pick a look", "\u{E790}", Look),
            Welcome => (0, "Welcome", "Welcome to Luxury UI", "\u{E790}", Look),
            Setups => (0, "Setups", "Setups", "\u{E8A1}", Look),
            Wallpaper => (0, "Wallpaper", "Wallpaper", "\u{E8B9}", Look),
            Colours => (0, "Colours", "Colours", "\u{E790}", Look),
            Style => (0, "Style", "Style", "\u{E771}", Look),
            Every => (0, "Every look setting", "Every look setting", "\u{E790}", Style),
            Layout => (1, "Layout", "Where should things go?", "\u{E8A9}", Layout),
            Plans => (1, "All layouts", "All layouts", "\u{E8A9}", Layout),
            Widgets => (2, "Widgets", "What do you want to see?", "\u{E710}", Widgets),
            Change => (0, "Change it", "Click what you want to change", "\u{E70F}", Look),
            Place => (0, "Place and size", "Place and size", "\u{E740}", Change),
            Own => (0, "Its own style", "Its own style", "\u{E790}", Change),
            Full => (0, "More settings", "More settings", "\u{E713}", Change),
            Settings => (3, "Settings", "Settings", "\u{E713}", Settings),
            Windows => (3, "Windows", "Windows", "\u{E7C4}", Settings),
            Tiling => (3, "Side by side", "Side by side", "\u{ECA5}", Settings),
            Screen => (3, "Screen and pop-ups", "Screen and pop-ups", "\u{E7F4}", Settings),
            Launcher => (3, "Launcher", "Launcher", "\u{E721}", Settings),
            Keys => (3, "Shortcuts and words", "Shortcuts and words", "\u{E765}", Settings),
            Scenes => (3, "Scenes", "Scenes", "\u{E708}", Settings),
            Computer => (3, "This PC", "This PC", "\u{E7F8}", Settings),
            Standby => (3, "Standby clock", "Standby clock", "\u{E823}", Settings),
            Share => (3, "Share", "Share your setup", "\u{E72D}", Settings),
            Mix => (3, "Mix setups", "Mix setups", "\u{E8B1}", Settings),
            Backup => (3, "Backup", "Backup", "\u{E74E}", Settings),
            Help => (3, "Help and safety", "Help and safety", "\u{E897}", Settings),
        }
    }

    pub(super) fn changes(self) -> bool {
        matches!(self, Page::Change | Page::Place | Page::Own | Page::Full)
    }
}

fn wide(ui: &Ui, s: &str, f: &Font) -> f32 {
    text::measure(own(s), f, ui.c.scale, None).0
}

fn chip(ui: &mut Ui, id: u64, r: Rect, label: &str, on: bool, faint: bool) -> bool {
    let hit = ui.press(id, r);
    let (a, h) = (ui.k.accent, ui.heat(id));
    ui.c.fill(r, 11.0, if on { a } else { INK.with_alpha(0.08 + 0.06 * h) });
    ui.middle(label, &if on { strong(13.0) } else { body(13.0) }, r, if on { a.readable() } else if faint { FAINT } else { INK });
    ui.ring(id, r, 11.0);
    hit
}

fn slice(all: Rect, n: usize, of: usize, gap: f32) -> Rect {
    let w = (all.w - gap * (of as f32 - 1.0)) / of as f32;
    Rect::new(all.x + n as f32 * (w + gap), all.y, w, all.h)
}

fn panel_card(ui: &mut Ui, r: Rect, title: &str, more: bool) -> (Rect, bool) {
    ui.c.fill(r, 16.0, INK.with_alpha(0.07));
    let a = ui.k.accent;
    let mut hit = false;
    let mut left = r.w - 32.0;
    if more {
        let f = strong(12.5);
        let w = wide(ui, "More", &f) + 22.0;
        let b = Rect::new(r.right() - 12.0 - w, r.y + 11.0, w, 26.0);
        let id = key_of(&("more", title));
        hit = ui.press(id, b);
        let ink = a.mix(INK, 0.5 * ui.heat(id));
        ui.name(own("More"), &f, Rect::new(b.x + 2.0, b.y, w - 18.0, b.h), ink);
        ui.glyph("\u{E76C}", 9.0, Rect::new(b.right() - 16.0, b.y, 12.0, b.h), ink);
        ui.ring(id, b, 8.0);
        left -= w;
    }
    ui.line(title, &strong(14.0), Rect::new(r.x + 16.0, r.y + 13.0, left, 22.0), INK);
    (Rect::new(r.x + 16.0, r.y + 48.0, r.w - 32.0, 42.0), hit)
}

impl Studio {
    pub(super) fn tab(&self) -> usize {
        if self.page.changes() || (self.page == Page::Widgets && self.inside) { self.home } else { self.page.info().0 }
    }

    pub(super) fn open_tab(&mut self, n: usize) {
        self.go_to(HOME[n]);
        self.sel = Selection { surface: None, module: None };
        self.inside = false;
        self.finds[1].clear();
        if self.group >= ALL {
            self.group = POPULAR;
        }
    }

    pub(super) fn back(&mut self) {
        let deep = self.sel.module.is_some() && self.chosen(&self.profile).is_some_and(|(i, _)| self.profile.surfaces[i].is_edge() || self.profile.surfaces[i].modules.len() > 1);
        match self.page {
            Page::Change if deep => self.sel.module = None,
            Page::Change => self.open_tab(self.home),
            Page::Widgets if self.inside => {
                self.inside = false;
                self.go_to(Page::Change);
            }
            p => self.go_to(p.info().4),
        }
    }

    fn back_name(&self) -> String {
        let main = HOME[self.home].info().1;
        let thing = || self.sel.surface.as_ref().and_then(|id| self.profile.surfaces.iter().find(|s| s.id == *id)).map(|s| own(&s.name).to_string());
        match self.page {
            Page::Change if self.sel.module.is_some() && self.sel.surface.is_some() => match self.chosen(&self.profile) {
                Some((i, _)) if self.profile.surfaces[i].is_edge() || self.profile.surfaces[i].modules.len() > 1 => thing().unwrap_or_default(),
                _ => own(main).into(),
            },
            Page::Change if self.home == 0 => self.profile.name.clone(),
            Page::Change => own(main).into(),
            Page::Place | Page::Own | Page::Full => thing().unwrap_or_default(),
            Page::Widgets => thing().unwrap_or_default(),
            p => own(p.info().4.info().1).into(),
        }
    }

    fn heading(&self) -> String {
        match (self.page, self.chosen(&self.profile)) {
            (Page::Change | Page::Full, Some((i, m))) => {
                let s = &self.profile.surfaces[i];
                let part = m.and_then(|m| s.modules.get(m)).and_then(|m| crate::catalog::find(&m.kind));
                part.map_or_else(|| own(&s.name).to_string(), |d| own(d.name).to_string())
            }
            (Page::Place | Page::Own | Page::Full, None) => own(Page::Change.info().2).into(),
            (Page::Widgets, _) if self.inside => own("Add a part").into(),
            (Page::Look, _) if self.made.is_some() => own("Pick a wallpaper").into(),
            (p, _) => own(p.info().2).into(),
        }
    }

    pub(super) fn view(&mut self, ui: &mut Ui) {
        let room = self.dips();
        self.background(ui);
        let mut p = self.profile.clone();
        if self.first.as_ref().is_none_or(|f| f.id != p.id) {
            self.first = Some(p.clone());
        }
        if self.page != Page::Setups || self.tab != 3 {
            self.close_gallery();
        }
        if self.page.changes() && self.page != Page::Change && self.chosen(&p).is_none() {
            self.page = Page::Change;
        }
        if let Some(n) = self.live {
            self.refresh_stage(ui, &p);
            self.live_view(ui, room, &mut p, n);
        } else {
            self.header(ui, room, &mut p);
            let w = (room.w - MARGIN * 2.0).min(1240.0);
            let x = (room.w - w) / 2.0;
            let top = 76.0 + self.notice(ui, Rect::new(x, 72.0, w, 44.0));
            let main = Rect::new(x, top + 54.0, w, room.h - FOOT - top - 54.0);
            if self.page != Page::Welcome {
                self.stage_box = (w - SIDE - 24.0, main.h - 118.0);
            }
            self.refresh_stage(ui, &p);
            self.titles(ui, Rect::new(x, top, w, 38.0));
            match self.page {
                Page::Look | Page::Layout => self.hero(ui, main, &mut p),
                Page::Widgets => self.widgets(ui, main, &mut p),
                Page::Welcome => self.welcome(ui, main, &p),
                q if q.changes() => self.changing(ui, main, &mut p),
                _ => self.sheet_view(ui, main, &mut p),
            }
            self.foot(ui, Rect::new(x, room.h - 68.0, w, 46.0), &mut p);
            self.carried(ui, main, &mut p);
        }
        if let Some(t) = self.trusting.take() {
            self.dialog = Some(Dialog::Trust(Box::new(t)));
        }
        if self.dialog.is_some() {
            self.dialogs(ui, room, &mut p);
        }
        ui.draw_overlay(room);
        if room.h > 200.0 {
            self.toasts(ui, room);
        }
        ui.draw_tip(room);
        let key = if ui.k.active != 0 { ui.k.active } else { ui.k.focus };
        let key = if self.stage.drag.is_some() { key_of("stage-drag") } else { key };
        self.change(if ui.i.up { 0 } else { key }, p);
    }

    fn header(&mut self, ui: &mut Ui, room: Rect, p: &mut Profile) {
        let a = ui.k.accent;
        let still = view::Anim::default();
        let look = view::Look::new(&self.profile.theme);
        let mark = crate::modules::logo(20.0, a.into());
        let mut painter = view::Painter { look: &look, anim: &still, hits: Vec::new(), module: String::new() };
        mark.paint(ui.c, Rect::new(MARGIN, 31.0, 20.0, 20.0), &mut painter);
        ui.name("Luxury", &title(18.0), Rect::new(MARGIN + 28.0, 27.0, 90.0, 28.0), INK);

        let f = strong(13.5);
        let at = Rect::new(room.w - MARGIN - 44.0, 22.0, 44.0, 38.0);
        let id = key_of("power");
        let words = if self.running { "On" } else { "Turn on" };
        let w = wide(ui, words, &f);
        let whole = Rect::new(at.x - w - 10.0, at.y, w + 54.0, at.h);
        if ui.press(id, whole) {
            self.flip(ui);
        }
        ui.k.anim.aim(id ^ 1, self.running as u8 as f32);
        let t = ui.k.anim.get(id ^ 1);
        ui.name(own(words), &f, Rect::new(whole.x, whole.y, w + 1.0, whole.h), INK);
        let track = Rect::new(at.x, at.cy() - 13.0, 44.0, 26.0);
        ui.c.fill(track, 13.0, INK.with_alpha(0.16 + 0.06 * ui.heat(id)).mix(a, t));
        ui.c.fill(Rect::new(track.x + 3.0 + 18.0 * t, track.y + 3.0, 20.0, 20.0), 10.0, Color::WHITE);
        ui.ring(id, whole, 12.0);
        let note = match (self.running, self.memory) {
            (true, Some(m)) => fill("{} MB of memory", &[&format!("{m:.0}")]),
            (true, None) => "Running".into(),
            _ => "Preview only".into(),
        };
        ui.tip(id, whole, &note);

        let mut x = whole.x - 14.0;
        for (icon, tip, on, n) in [("\u{E7A6}", "Redo (Ctrl+Y)", !self.redo.is_empty(), 0), ("\u{E7A7}", "Undo (Ctrl+Z)", !self.undo.is_empty(), 1), ("\u{E721}", "Find a setting (Ctrl+K)", true, 2)] {
            x -= 38.0;
            let r = Rect::new(x, 22.0, 38.0, 38.0);
            x -= 8.0;
            if !on {
                ui.c.fill(r, 11.0, INK.with_alpha(0.04));
                ui.glyph(icon, 14.0, r, INK.with_alpha(0.25));
                continue;
            }
            let id = key_of(&("top", icon));
            if ui.button_at(id, r, icon, "", Tone::Plain) {
                match n {
                    2 => {
                        self.dialog = Some(Dialog::Find(String::new(), 0));
                        ui.k.type_in(key_of("find-setting"));
                    }
                    n => {
                        if n == 1 { self.step_back() } else { self.step_forward() }
                        *p = self.profile.clone();
                        ui.k.again = true;
                    }
                }
            }
            ui.tip(id, r, tip);
        }

        let now = self.tab();
        let f = strong(13.5);
        let each: Vec<f32> = HOME.iter().map(|q| wide(ui, q.info().1, &f) + 54.0).collect();
        let all = each.iter().sum::<f32>() + 6.0 * 3.0;
        let left = MARGIN + 128.0;
        let mut at = (room.w / 2.0 - all / 2.0).min(x - 10.0 - all).max(left);
        let tight = ((x - 10.0 - left) / all).min(1.0);
        for (n, (page, w)) in HOME.into_iter().zip(each).enumerate() {
            let (_, name, _, glyph, _) = page.info();
            let r = Rect::new(at, 22.0, w * tight, 38.0);
            at += (w + 6.0) * tight;
            let id = key_of(&("tab", name));
            if ui.press(id, r) {
                if self.page == Page::Welcome {
                    self.leave_welcome();
                }
                self.open_tab(n);
                ui.k.again = true;
            }
            let (on, h) = (n == now, ui.heat(id));
            ui.c.fill(r, 12.0, if on { a } else { INK.with_alpha(0.08 * h) });
            let ink = if on { a.readable() } else { INK.with_alpha(0.74 + 0.26 * h) };
            ui.glyph(glyph, 15.0, Rect::new(r.x + 12.0, r.y, 20.0, r.h), ink);
            ui.line(name, &f, Rect::new(r.x + 40.0, r.y, r.w - 48.0, r.h), ink);
            ui.ring(id, r, 12.0);
        }
    }

    pub(super) fn flip(&mut self, ui: &mut Ui) {
        self.wait_live = false;
        if self.page == Page::Welcome {
            self.leave_welcome();
        }
        if self.running {
            self.todo.push(Todo::TurnOff);
        } else {
            self.turn_on();
        }
        ui.k.again = true;
    }

    fn turn_on(&mut self) {
        if self.state.welcomed {
            self.todo.push(Todo::TurnOn);
        } else {
            self.dialog = Some(Dialog::Welcome);
        }
    }

    fn notice(&mut self, ui: &mut Ui, b: Rect) -> f32 {
        let (words, button, act) = match (self.pending, self.crashed, &self.feeds.update) {
            (true, ..) => ("Windows still has a few changes from last time.".to_string(), "Restore Windows", Todo::RestoreNow),
            (_, true, _) => ("Luxury UI crashed three times and stayed off. Your setup is safe.".into(), "Copy a report", Todo::Report),
            (_, _, Some(Status::Ready(v))) => (fill("Version {} is ready. It takes a few seconds and keeps your setups.", &[v]), "Update now", Todo::Update),
            _ => return 0.0,
        };
        ui.c.fill(b, 12.0, ui.k.accent.with_alpha(0.16));
        ui.line(&words, &body(13.0), Rect::new(b.x + 16.0, b.y, b.w - 190.0, b.h), INK);
        if ui.button_at(key_of("recover"), Rect::new(b.right() - 156.0, b.y + 6.0, 150.0, 32.0), "", button, Tone::Primary) {
            self.todo.push(act);
        }
        50.0
    }

    fn titles(&mut self, ui: &mut Ui, r: Rect) {
        let name = self.heading();
        if let Some(s) = ui.k.seek.as_mut().filter(|s| s.1 && s.0 == self.page.info().1) {
            s.1 = false;
        }
        let f = title(25.0);
        let main = HOME.contains(&self.page) && !self.inside;
        let edge = if main && self.page == Page::Settings { 0.0 } else { 210.0 };
        ui.middle(&name, &f, Rect::new(r.x + edge, r.y, r.w - edge * 2.0, r.h), INK);
        if !main && self.page != Page::Welcome {
            let label = self.back_name();
            let f = body(13.5);
            let w = (wide(ui, &label, &f) + 1.0).min(170.0);
            let b = Rect::new(r.x - 8.0, r.y + 4.0, w + 36.0, 32.0);
            let id = key_of("back");
            if ui.press(id, b) {
                self.back();
                ui.k.again = true;
            }
            let ink = MUTED.mix(INK, 0.4 + 0.6 * ui.heat(id));
            ui.glyph("\u{E76B}", 11.0, Rect::new(b.x + 6.0, b.y, 14.0, b.h), ink);
            ui.name(&label, &f, Rect::new(b.x + 27.0, b.y, w, b.h), ink);
            ui.ring(id, b, 9.0);
        }
        let more = match self.page {
            Page::Look if self.made.is_none() => Some((self.presets.len(), Page::Setups)),
            Page::Layout => Some((plans::PLANS.len(), Page::Plans)),
            Page::Widgets if !self.inside && self.group != ALL => Some((crate::catalog::ALL.len(), Page::Widgets)),
            _ => None,
        };
        if let Some((n, to)) = more {
            let label = fill("See all {}", &[&n.to_string()]);
            let f = body(13.5);
            let w = wide(ui, &label, &f) + 1.0;
            let b = Rect::new(r.right() - w - 28.0, r.y + 4.0, w + 34.0, 32.0);
            let id = key_of("see-all");
            if ui.press(id, b) {
                if to == Page::Widgets {
                    self.group = ALL;
                } else {
                    self.tab = 0;
                    self.finds[0].clear();
                    self.go_to(to);
                }
                ui.k.again = true;
            }
            let ink = MUTED.mix(INK, 0.4 + 0.6 * ui.heat(id));
            ui.name(&label, &f, Rect::new(b.x + 8.0, b.y, w, b.h), ink);
            ui.glyph("\u{E76C}", 11.0, Rect::new(b.right() - 22.0, b.y, 14.0, b.h), ink);
            ui.ring(id, b, 9.0);
        }
    }

    fn foot(&mut self, ui: &mut Ui, r: Rect, p: &mut Profile) {
        if self.page == Page::Welcome {
            if ui.button_at(key_of("next"), Rect::new(r.right() - 150.0, r.y, 150.0, r.h), "", "Next", Tone::Primary) {
                self.leave_welcome();
                ui.k.again = true;
            }
            return;
        }
        let f = strong(13.0);
        let mut x = r.x;
        let mut put = |ui: &mut Ui, id: &str, icon: &str, label: &str, tone: Tone| {
            let w = wide(ui, label, &f) + 56.0;
            let b = Rect::new(x, r.y, w, r.h);
            x += w + 8.0;
            ui.button_at(key_of(id), b, icon, label, tone)
        };
        if put(ui, "live", "\u{E890}", "Live view", Tone::Plain) {
            if self.running {
                self.todo.push(Todo::Live(true));
            } else {
                self.turn_on();
                self.wait_live = true;
            }
            ui.k.again = true;
        }
        if self.page.changes() {
            if put(ui, "tidy", "\u{E8A9}", "Tidy up", Tone::Quiet) {
                self.todo.push(Todo::Tidy);
            }
        } else if self.tab() < 3 && !self.inside && put(ui, "luck", "\u{E8B1}", "Surprise me", Tone::Quiet) {
            self.todo.push(Todo::Luck);
        }
        if self.made.is_some() && self.page == Page::Look && put(ui, "make-drop", "", "Throw it away", Tone::Quiet) {
            self.todo.push(Todo::ThrowAway);
        }
        if self.page == Page::Settings {
            return;
        }
        let steps = matches!(self.page, Page::Look | Page::Layout);
        let b = Rect::new(r.right() - 150.0, r.y, 150.0, r.h);
        if self.made.is_some() && HOME.contains(&self.page) && !self.inside {
            let words = fill("Step {} of {}", &[&(self.tab() + 1).to_string(), "3"]);
            let w = wide(ui, &words, &body(12.5));
            ui.name(&words, &body(12.5), Rect::new(b.x - w - 18.0, r.y, w + 1.0, r.h), MUTED);
        }
        if ui.button_at(key_of("next"), b, "", if steps { "Next" } else { "Done" }, Tone::Primary) {
            ui.i.key = None;
            match self.page {
                Page::Look | Page::Layout => {
                    if let Some(n) = self.browsed(p) {
                        self.use_choice(p, n);
                    }
                    self.open_tab(self.tab() + 1);
                }
                Page::Widgets if !self.inside => self.finish(),
                Page::Change => self.open_tab(self.home),
                _ => self.back(),
            }
            ui.k.again = true;
        }
    }

    fn finish(&mut self) {
        self.open_tab(0);
        self.wait_live = false;
        if self.made.is_some() {
            self.dialog = Some(Dialog::Finish(self.profile.name.clone()));
        } else if self.running {
            self.say("Your setup is ready and on the desktop");
        } else {
            self.turn_on();
        }
    }

    pub(super) fn finished(&mut self) {
        self.made = None;
        if self.running {
            self.say("Your setup is ready and on the desktop");
        } else {
            self.turn_on();
        }
    }

    fn choices(&self, p: &Profile) -> Vec<Option<usize>> {
        let rest: Vec<usize> = match (self.page, self.made.is_some()) {
            (Page::Layout, _) => (0..plans::PLANS.len()).filter(|n| self.plan != Some((p.id.clone(), *n))).collect(),
            (_, true) => {
                let now = if p.wallpaper.mode == PaperMode::Art { p.wallpaper.art.index() + 1 } else { 0 };
                (0..=ArtStyle::ALL.len()).filter(|n| *n != now).collect()
            }
            _ => (0..self.presets.len()).filter(|n| self.presets[*n].name != p.name).collect(),
        };
        std::iter::once(None).chain(rest.into_iter().map(Some)).collect()
    }

    fn browsed(&self, p: &Profile) -> Option<usize> {
        let list = self.choices(p);
        list[self.turns.rem_euclid(list.len() as i32) as usize]
    }

    fn use_choice(&mut self, p: &mut Profile, n: usize) {
        self.turns = 0;
        self.kit.anim.set(key_of("hero"), 0.0);
        match (self.page, self.made.is_some()) {
            (Page::Layout, _) => self.todo.push(Todo::Plan(n)),
            (_, true) => self.wear_paper(p, n),
            _ => self.todo.push(Todo::Adopt(Box::new(self.presets[n].clone()))),
        }
    }

    fn wear_paper(&mut self, p: &mut Profile, n: usize) {
        if n > 0 {
            return self.wear_art(p, ArtStyle::ALL[n - 1]);
        }
        let base = presets::clean();
        p.wallpaper = base.wallpaper;
        p.theme = Theme { surface: base.theme.surface, surface_end: base.theme.surface_end, text: base.theme.text, muted: base.theme.muted, accent: base.theme.accent, accent_end: base.theme.accent_end, border: base.theme.border, ..p.theme.clone() };
    }

    fn choice(&mut self, p: &Profile, n: usize) -> (String, Profile) {
        match (self.page, self.made.is_some()) {
            (Page::Layout, _) => (own(plans::PLANS[n].0).into(), self.plan_look(p, n).unwrap_or_default()),
            (_, true) => {
                let mut q = Profile { id: format!("wear-{n}"), ..p.clone() };
                if n > 0 {
                    q.wallpaper = moods::paper(ArtStyle::ALL[n - 1], 0, &p.wallpaper);
                    q.wallpaper.follow = false;
                    let small = art::render(&q.wallpaper, 160, 90);
                    palettes::apply(&mut q, &art::palette_of(&small));
                } else {
                    self.wear_paper(&mut q, 0);
                }
                (own(if n > 0 { ArtStyle::LABELS[n - 1] } else { "Your own wallpaper" }).into(), q)
            }
            _ => (self.presets[n].name.clone(), self.presets[n].clone()),
        }
    }

    fn hero(&mut self, ui: &mut Ui, main: Rect, p: &mut Profile) {
        let screen = self.screen();
        let shape = (screen.w / screen.h).clamp(1.2, 2.4);
        let high = (main.h - 34.0 - 18.0 - 112.0 - 6.0).min(main.w * 0.48 / shape).max(120.0);
        let big = (high * shape, high);
        let spare = main.h - high - 34.0 - 18.0 - 112.0 - 6.0;
        let top = main.y + (spare * 0.2).min(26.0);
        let small = (big.0 * 0.5, big.1 * 0.5);
        let list = self.choices(p);
        let slide = key_of("hero");
        ui.k.anim.aim(slide, self.turns as f32);
        let at = ui.k.anim.get(slide);
        let far = main.w / 2.0 - small.0 / 2.0;
        let mut order: Vec<i32> = (-2..=2).map(|d| self.turns + d).collect();
        order.sort_by(|a, b| (*b as f32 - at).abs().total_cmp(&(*a as f32 - at).abs()));
        let clip = ui.c.push_clip(Rect::new(main.x - 6.0, main.y - 8.0, main.w + 12.0, high + 80.0));
        self.stage_rect = Rect::default();
        for n in order {
            let d = n as f32 - at;
            if d.abs() > 1.7 || (list.len() < 3 && n != self.turns) {
                continue;
            }
            let t = d.abs().min(1.0);
            let (w, h) = (big.0 + (small.0 - big.0) * t, big.1 + (small.1 - big.1) * t);
            let r = Rect::new(main.cx() + d * far - w / 2.0, top + (high - h) / 2.0, w, h);
            let which = list[n.rem_euclid(list.len() as i32) as usize];
            self.hero_one(ui, p, r, n, which, t);
        }
        ui.c.pop_clip(clip);
        for (d, glyph, tip) in [(-1, "\u{E76B}", "Back"), (1, "\u{E76C}", "Next")] {
            let b = Rect::new(main.cx() + d as f32 * big.0 / 2.0 - 23.0, top + high / 2.0 - 23.0, 46.0, 46.0);
            let id = key_of(&("hero-turn", d));
            if ui.press(id, b) {
                self.turns += d;
                ui.k.again = true;
            }
            ui.c.fill(b, 23.0, BASE.with_alpha(0.9).mix(ui.k.accent, 0.25 * ui.heat(id)));
            ui.glyph(glyph, 14.0, b, INK);
            ui.ring(id, b, 23.0);
            ui.tip(id, b, tip);
        }
        let row = Rect::new(main.x, top + high + 34.0 + 18.0, main.w, 112.0);
        if self.page == Page::Look {
            self.look_cards(ui, row, p);
        } else {
            self.layout_cards(ui, row, p);
        }
    }

    fn hero_one(&mut self, ui: &mut Ui, p: &mut Profile, r: Rect, n: i32, which: Option<usize>, t: f32) {
        let centre = n == self.turns;
        let id = key_of(&("hero-one", which));
        let round = 16.0 - 4.0 * t;
        let look = which.map(|k| self.choice(p, k));
        match &look {
            None => {
                if self.shrunk.as_ref().is_none_or(|s| s.0 != self.stage.version) && t < 0.02
                    && let Some(i) = &self.stage.image
                {
                    self.shrunk = Some((self.stage.version, Rc::new(i.resized((r.w * self.scale) as u32, (r.h * self.scale) as u32))));
                }
                match (&self.shrunk, &self.stage.image) {
                    (Some((v, i)), _) if *v == self.stage.version => ui.c.image(i, r, round, 1.0, false),
                    (_, Some(i)) => ui.c.image(i, r, round, 1.0, false),
                    _ => {}
                }
            }
            Some((_, q)) => {
                self.thumb(ui, q, r);
                if centre && t < 0.02 {
                    let large = Profile { id: "big-hero".into(), ..q.clone() };
                    match self.thumbs.get("big-hero") {
                        Some((had, i)) if *had == large => ui.c.image(i, r, round, 1.0, false),
                        _ if !self.thumb_todo.iter().any(|t| t.id == "big-hero") => self.thumb_todo.insert(0, large),
                        _ => {}
                    }
                }
            }
        }
        if t > 0.0 {
            ui.c.fill(r, round, BASE.with_alpha(0.55 * t));
        }
        let name = look.map_or_else(|| self.now_name(p), |l| l.0);
        let f = if centre { strong(14.0) } else { body(13.0) };
        let below = Rect::new(r.x, r.bottom() + 6.0, r.w, 26.0);
        if !centre {
            if ui.press(id, r) {
                self.turns = n;
                ui.k.again = true;
            }
            ui.middle(&name, &f, below, INK.with_alpha(0.62));
            return ui.ring(id, r, round);
        }
        let a = ui.k.accent;
        ui.c.stroke(r.inset(-3.0), round + 2.0, 2.5, a.with_alpha(1.0 - t));
        if t > 0.1 {
            return ui.middle(&name, &f, below, INK);
        }
        let words = if which.is_none() { "Change it" } else { "Use this" };
        let w = (wide(ui, words, &strong(13.0)) + 64.0).max(150.0);
        let b = Rect::new(r.cx() - w / 2.0, r.bottom() - 60.0, w, 42.0);
        ui.c.shadow(b, 12.0, 18.0, 5.0, Color::BLACK.with_alpha(0.45));
        let hit = ui.button_at(key_of("hero-go"), b, if which.is_none() { "\u{E70F}" } else { "\u{E73E}" }, words, Tone::Primary);
        match which {
            Some(k) => {
                let turn = Rect::new(r.x + 24.0, r.y, r.w - 48.0, r.h);
                let over = ui.over(turn) && !ui.over(b);
                if hit || (over && ui.press(id, turn)) {
                    self.use_choice(p, k);
                    ui.k.again = true;
                }
                ui.middle(&name, &f, below, INK);
            }
            None => {
                if hit {
                    self.to_change(None, None);
                    ui.k.again = true;
                }
                self.stage_rect = r;
                let turning = [r.x, r.right()].iter().any(|x| (ui.i.x - x).abs() < 24.0 && (ui.i.y - r.cy()).abs() < 24.0);
                if self.dialog.is_none() && !ui.over(b) && !turning {
                    self.point(ui, r, self.screen(), p);
                }
                if self.page == Page::Look {
                    let w = (text::measure(&p.name, &f, self.scale, None).0 + 26.0).clamp(90.0, r.w);
                    ui.edit_at(key_of("setup-name"), Rect::new(r.cx() - w / 2.0, below.y, w, 28.0), &mut p.name, "Name this setup", 60, &f, true);
                } else {
                    ui.middle(&name, &f, below, INK);
                }
            }
        }
    }

    fn now_name(&self, p: &Profile) -> String {
        match &self.plan {
            Some((id, n)) if self.page == Page::Layout && *id == p.id => own(plans::PLANS[*n].0).into(),
            _ if self.page == Page::Layout => own("As it is now").into(),
            _ => p.name.clone(),
        }
    }

    pub(super) fn to_change(&mut self, surface: Option<String>, module: Option<String>) {
        if !self.page.changes() {
            self.home = self.tab().min(2);
        }
        self.go_to(Page::Change);
        self.sel = Selection { surface, module };
    }

    fn look_cards(&mut self, ui: &mut Ui, row: Rect, p: &mut Profile) {
        for (n, (name, to)) in [("Wallpaper", Page::Wallpaper), ("Colour", Page::Colours), ("Style", Page::Style)].into_iter().enumerate() {
            let (r, more) = panel_card(ui, slice(row, n, 3, 14.0), name, true);
            match n {
                0 => self.paper_row(ui, r, p),
                1 => self.colour_row(ui, r, p),
                _ => self.style_row(ui, r, p),
            }
            if more {
                self.go_to(to);
                ui.k.again = true;
            }
        }
    }

    fn layout_cards(&mut self, ui: &mut Ui, row: Rect, p: &mut Profile) {
        for (n, name) in ["Bar", "Dock", "Size of everything"].into_iter().enumerate() {
            let (r, more) = panel_card(ui, slice(row, n, 3, 14.0), name, true);
            match n {
                2 => self.size_row(ui, r),
                n => self.edge_row(ui, r, p, n == 1),
            }
            if more {
                match n {
                    2 => self.go_to(Page::Computer),
                    n => {
                        let found = Self::edge_of(p, n == 1).map(|i| p.surfaces[i].id.clone());
                        self.to_change(found, None);
                    }
                }
                ui.k.again = true;
            }
        }
    }

    fn paper_row(&mut self, ui: &mut Ui, r: Rect, p: &mut Profile) {
        let first = self.first.as_ref().map(|f| f.wallpaper.clone()).unwrap_or_default();
        let others: Vec<ArtStyle> = [ArtStyle::Alps, ArtStyle::Reef, ArtStyle::Dunes].into_iter().filter(|s| first.mode != PaperMode::Art || *s != first.art).take(2).collect();
        let list: Vec<Wallpaper> = std::iter::once(first.clone()).chain(others.into_iter().map(|s| moods::paper(s, 0, &first))).collect();
        let mut x = r.x + 2.0;
        for (n, w) in list.into_iter().enumerate() {
            let b = Rect::new(x, r.y + 2.0, 60.0, 37.0);
            x += 71.0;
            let id = key_of(&("quick-paper", n));
            if ui.press(id, b) {
                let follow = p.wallpaper.follow || self.made.is_some();
                p.wallpaper = Wallpaper { follow, ..w.clone() };
                if n == 0 && w.mode == PaperMode::Keep {
                    p.wallpaper.follow = first.follow;
                }
            }
            let now = &p.wallpaper;
            let on = now.mode == w.mode && (now.mode == PaperMode::Keep || now.art == w.art) && now.image == w.image && (n > 0 || (now.a == w.a && now.b == w.b));
            let q = Profile { id: format!("quick-{n}"), wallpaper: Wallpaper { follow: false, ..w }, ..Default::default() };
            self.thumb(ui, &q, b);
            picked(ui, id, b, on);
        }
        let label = "Yours";
        let w = wide(ui, label, &strong(13.0)) + 48.0;
        let fits = w <= r.right() - x;
        let b = Rect::new(x, r.y + 2.0, if fits { w } else { 37.0 }, 37.0);
        ui.tip(key_of("quick-yours"), b, "Choose a picture");
        if ui.button_at(key_of("quick-yours"), b, "\u{E710}", if fits { label } else { "" }, Tone::Plain) {
            self.todo.push(Todo::PickWallpaper);
        }
    }

    fn colour_row(&mut self, ui: &mut Ui, r: Rect, p: &mut Profile) {
        let first = self.first.clone().unwrap_or_default();
        let step = ((r.w - 38.0) / COLOURS.len() as f32).min(47.0);
        for n in 0..=COLOURS.len() {
            let b = Rect::new(r.x + 2.0 + n as f32 * step, r.y + 3.0, 35.0, 35.0);
            let c = if n == 0 { Color::hex(&first.theme.accent) } else { Color::rgb(COLOURS[n - 1]) };
            let made = palettes::from_main(c, palettes::is_light(&p.theme));
            let id = key_of(&("quick-colour", n));
            if ui.press(id, b) {
                if n == 0 {
                    let t = &first.theme;
                    p.theme = Theme { surface: t.surface.clone(), surface_end: t.surface_end.clone(), text: t.text.clone(), muted: t.muted.clone(), accent: t.accent.clone(), accent_end: t.accent_end.clone(), border: t.border.clone(), ..p.theme.clone() };
                    (p.system.active_border, p.system.inactive_border) = (first.system.active_border.clone(), first.system.inactive_border.clone());
                    for s in &mut p.surfaces {
                        if let Some(old) = first.surfaces.iter().find(|o| o.id == s.id) {
                            let (y, z) = (&mut s.style, &old.style);
                            (y.surface, y.surface_end, y.text, y.accent, y.border) = (z.surface.clone(), z.surface_end.clone(), z.text.clone(), z.accent.clone(), z.border.clone());
                        }
                    }
                } else {
                    palettes::apply(p, &made);
                }
            }
            let on = p.theme.accent == if n == 0 { first.theme.accent.clone() } else { made.accent.to_hex() };
            let h = ui.heat(id);
            ui.c.fill(b.inset(1.5 - 1.5 * h), 18.0, c);
            if on {
                ui.c.stroke(b.inset(-3.5), 21.0, 2.5, INK);
            }
            ui.ring(id, b, 18.0);
        }
    }

    fn style_row(&mut self, ui: &mut Ui, r: Rect, p: &mut Profile) {
        let mut at = palettes::feel_of(&p.theme).unwrap_or(usize::MAX);
        let names = [palettes::FEELS[0].0, palettes::FEELS[1].0, palettes::FEELS[2].0];
        if ui.segments_at(key_of("quick-style"), r, &names, &mut at) {
            palettes::feel(p, at);
            self.todo.push(Todo::Settle);
        }
    }

    fn edge_of(p: &Profile, dock: bool) -> Option<usize> {
        let fits = |s: &Surface| s.is_edge() && (s.kind == Kind::Dock) == dock;
        p.surfaces.iter().position(|s| fits(s) && s.enabled).or_else(|| p.surfaces.iter().position(fits))
    }

    fn edge_row(&mut self, ui: &mut Ui, r: Rect, p: &mut Profile, dock: bool) {
        let found = Self::edge_of(p, dock);
        let mut at = match found.map(|i| &p.surfaces[i]) {
            Some(s) if s.enabled && dock => (s.length == Length::Fill) as usize,
            Some(s) if s.enabled => match s.edge {
                Edge::Top => 0,
                Edge::Bottom => 1,
                _ => usize::MAX,
            },
            _ => 2,
        };
        let names = if dock { ["Floating", "Full width", "Off"] } else { ["Top", "Bottom", "Off"] };
        if !ui.segments_at(key_of(&("quick-edge", dock)), r, &names, &mut at) {
            return;
        }
        if at == 2 {
            p.surfaces.iter_mut().filter(|s| s.is_edge() && (s.kind == Kind::Dock) == dock).for_each(|s| s.enabled = false);
            return;
        }
        let i = found.unwrap_or_else(|| {
            let s = if dock { plans::dock(true) } else { plans::top(true, false) };
            p.surfaces.push(Surface { monitor: self.target(), ..s });
            p.surfaces.len() - 1
        });
        let s = &mut p.surfaces[i];
        s.enabled = true;
        if dock {
            (s.length, s.edge_gap) = if at == 0 { (Length::Fit, s.edge_gap.max(12.0)) } else { (Length::Fill, 0.0) };
        } else {
            s.edge = if at == 0 { Edge::Top } else { Edge::Bottom };
        }
    }

    fn size_row(&mut self, ui: &mut Ui, r: Rect) {
        let sizes = monitor::SIZES;
        let last = sizes.len() - 1;
        let now = sizes.iter().position(|s| *s == self.state.size).unwrap_or(2);
        ui.name("A", &body(11.0), Rect::new(r.x + 2.0, r.y, 14.0, 41.0), INK);
        ui.name("A", &body(19.0), Rect::new(r.right() - 16.0, r.y, 18.0, 41.0), INK);
        let track = Rect::new(r.x + 28.0, r.y + 11.0, r.w - 56.0, 20.0);
        let id = key_of("quick-size");
        ui.press(id, track);
        let mut at = now;
        if ui.k.active == id && ui.i.held {
            at = ((ui.i.x - track.x - 8.0) / (track.w - 16.0) * last as f32).round().clamp(0.0, last as f32) as usize;
        }
        if ui.k.ring && ui.k.focus == id {
            match ui.i.key.map(VIRTUAL_KEY) {
                Some(VK_RIGHT) => at = (at + 1).min(last),
                Some(VK_LEFT) => at = at.saturating_sub(1),
                _ => {}
            }
        }
        if at != now {
            self.state.size = sizes[at];
            self.todo.push(Todo::Resize);
        }
        let a = ui.k.accent;
        let x = track.x + 8.0 + (track.w - 16.0) * at as f32 / last as f32;
        let line = Rect::new(track.x, track.cy() - 2.5, track.w, 5.0);
        ui.c.fill(line, 2.5, INK.with_alpha(0.16));
        ui.c.fill(Rect::new(line.x, line.y, x - line.x, line.h), 2.5, a);
        ui.c.fill(Rect::new(x - 9.0, track.cy() - 9.0, 18.0, 18.0), 9.0, Color::WHITE);
        ui.ring(id, track, 8.0);
        ui.tip(id, track, &format!("{}%", sizes[at]));
    }

    fn chips(&mut self, ui: &mut Ui, r: Rect, names: &[String], at: &mut usize) -> f32 {
        let widths: Vec<f32> = names.iter().map(|n| wide(ui, n, &strong(13.0)) + 28.0).collect();
        let all = widths.iter().sum::<f32>() + 7.0 * (names.len() as f32 - 1.0);
        let k = (r.w / all).min(1.0);
        let mut x = r.x;
        for (n, (name, w)) in names.iter().zip(widths).enumerate() {
            let b = Rect::new(x, r.y, w * k, r.h);
            x += (w + 7.0) * k;
            if chip(ui, key_of(&("chip", self.page as u8, n)), b, name, *at == n, false) {
                *at = n;
                ui.k.again = true;
            }
        }
        x
    }

    fn search(&mut self, ui: &mut Ui, r: Rect, hint: &str, n: usize) {
        let words = &mut self.finds[n];
        ui.edit_at(key_of(&("find", self.page as u8)), r, words, hint, 40, &body(13.0), false);
        if words.is_empty() {
            ui.glyph("\u{E721}", 12.0, Rect::new(r.right() - 32.0, r.y, 28.0, r.h), FAINT);
        } else if ui.button_at(key_of("find-clear"), Rect::new(r.right() - 32.0, r.y + 2.0, 30.0, r.h - 4.0), "\u{E711}", "", Tone::Quiet) {
            words.clear();
            ui.k.stop_typing();
            ui.k.again = true;
        }
    }

    fn sheet_view(&mut self, ui: &mut Ui, main: Rect, p: &mut Profile) {
        let mut r = main;
        if self.page == Page::Setups {
            let yours = fill("Yours ({})", &[&self.all.len().to_string()]);
            let names: Vec<String> = [own("Ready made"), own("Mac"), &yours, own("Shared")].map(String::from).to_vec();
            let mut at = self.tab;
            self.chips(ui, Rect::new(r.x, r.y, r.w - 236.0, CHIP), &names, &mut at);
            self.tab = at;
            self.search(ui, Rect::new(r.right() - 220.0, r.y, 220.0, CHIP), "Find a setup", 0);
            r = Rect::new(r.x, r.y + CHIP + 10.0, r.w, r.h - CHIP - 10.0);
        }
        let name = format!("{:?}{}", self.page, if self.page == Page::Setups { self.tab } else { 0 });
        ui.scroll(&name, r, |ui| {
            ui.gap(6.0);
            (ui.x, ui.w) = (ui.x + 4.0, ui.w - 14.0);
            self.sheet(ui, p);
            ui.gap(8.0);
        });
    }

    fn widgets(&mut self, ui: &mut Ui, main: Rect, p: &mut Profile) {
        let mut at = self.group;
        let names: Vec<String> = std::iter::once("Popular").chain(GROUPS.iter().map(|g| g.0)).chain(["Ready made", "All"]).map(|n| own(n).to_string()).collect();
        self.chips(ui, Rect::new(main.x, main.y, main.w - 222.0, CHIP), &names, &mut at);
        if at != self.group {
            self.finds[1].clear();
        }
        self.group = at;
        let hint = if self.group == READY && !self.inside { "Find a widget" } else { "Find a part" };
        self.search(ui, Rect::new(main.right() - 206.0, main.y, 206.0, CHIP), hint, 1);
        let help = if self.inside { 0.0 } else { 66.0 };
        let r = Rect::new(main.x, main.y + CHIP + 10.0, main.w, main.h - CHIP - 10.0 - help);
        let name = format!("parts{}{}", self.group, self.inside);
        ui.scroll(&name, r, |ui| {
            ui.gap(6.0);
            (ui.x, ui.w) = (ui.x + 4.0, ui.w - 14.0);
            self.parts(ui, p);
        });
        if self.inside {
            return;
        }
        let b = Rect::new(main.x, main.bottom() - 54.0, main.w, 54.0);
        ui.c.fill(b, 14.0, INK.with_alpha(0.07));
        let label = "Change the ones I have";
        let w = wide(ui, label, &strong(13.0)) + 54.0;
        let go = Rect::new(b.right() - w - 9.0, b.y + 9.0, w, 36.0);
        if ui.button_at(key_of("change-mine"), go, "\u{E70F}", label, Tone::Plain) {
            self.to_change(None, None);
            ui.k.again = true;
        }
        let (one, two) = ("Click to add, click again to remove.", "It finds a free place by itself. Or drag it where you want it.");
        let f = strong(13.0);
        let left = (wide(ui, one, &f) + 1.0).min(b.w - w - 40.0);
        ui.line(one, &f, Rect::new(b.x + 16.0, b.y, left, b.h), INK);
        let rest = go.x - 14.0 - (b.x + 22.0 + left);
        if rest > 160.0 {
            ui.line(two, &body(13.0), Rect::new(b.x + 22.0 + left, b.y, rest, b.h), MUTED);
        }
    }

    pub(super) fn show_stage(&mut self, ui: &mut Ui, r: Rect) -> Rect {
        let screen = self.screen();
        let k = (r.w / screen.w).min(r.h / screen.h);
        let (w, h) = (((screen.w * k * self.scale) as u32).max(16) as f32 / self.scale, ((screen.h * k * self.scale) as u32).max(16) as f32 / self.scale);
        let at = Rect::new(((r.x + (r.w - w) / 2.0) * self.scale).round() / self.scale, (r.y * self.scale).round() / self.scale, w, h);
        ui.c.shadow(at, 14.0, 26.0, 8.0, Color::BLACK.with_alpha(0.4));
        if let Some(i) = &self.stage.image {
            ui.c.image(i, at, 14.0, 1.0, false);
        }
        ui.c.stroke(at, 14.0, 1.0, INK.with_alpha(0.14));
        at
    }

    fn changing(&mut self, ui: &mut Ui, main: Rect, p: &mut Profile) {
        let left = Rect::new(main.x, main.y, main.w - SIDE - 24.0, main.h);
        let at = self.show_stage(ui, Rect::new(left.x, left.y, left.w, left.h - 118.0));
        self.stage_rect = at;
        if self.dialog.is_none() {
            let (screen, area) = (self.screen(), self.area());
            let was = self.sel.surface.clone();
            self.stage.edit(ui, at, screen, area, p, &mut self.sel);
            if was != self.sel.surface {
                self.inside = false;
                if self.page == Page::Full {
                    self.page = Page::Change;
                }
            }
        }
        let y = at.bottom() + 14.0;
        self.things(ui, Rect::new(left.x, y, left.w, CHIP), p);
        ui.c.fill(Rect::new(left.x, y + CHIP + 12.0, left.w, 1.0), 0.0, INK.with_alpha(0.08));
        self.deeds(ui, Rect::new(left.x, y + CHIP + 24.0, left.w, 36.0), p);
        let side = Rect::new(main.right() - SIDE, main.y, SIDE - 12.0, main.h);
        let (s, m) = (self.sel.surface.is_some(), self.sel.module.clone().unwrap_or_default());
        ui.scroll(&format!("side{:?}{s}{m}", self.page), side, |ui| {
            self.side(ui, p);
            ui.gap(4.0);
        });
    }

    fn things(&mut self, ui: &mut Ui, r: Rect, p: &Profile) {
        let gap = 6.0;
        let f = strong(13.0);
        let label = |s: &Surface| own(if s.name.is_empty() { "Widget" } else { &s.name }).to_string();
        let mut list: Vec<(Option<&Surface>, String)> = vec![(None, own("Wallpaper").into())];
        let mut sorted: Vec<&Surface> = p.surfaces.iter().collect();
        sorted.sort_by_key(|s| !s.is_edge());
        list.extend(sorted.into_iter().map(|s| (Some(s), label(s))));
        let widths: Vec<f32> = list.iter().map(|l| (wide(ui, &l.1, &f) + 22.0).min(170.0)).collect();
        let add = wide(ui, "Add", &f) + 44.0;
        let room = r.w - add - gap;
        let all = widths.iter().sum::<f32>() + gap * (widths.len() as f32 - 1.0);
        let most = (all - room).max(0.0);
        let id = key_of("things");
        let mut at = ui.k.scroll.get(&id).copied().unwrap_or(0.0);
        let inner = Rect::new(r.x - 4.0, r.y - 4.0, room + 4.0 + if most > 0.0 { 0.0 } else { add }, r.h + 8.0);
        if ui.over(inner) && ui.i.wheel != 0.0 {
            at -= ui.i.wheel * 80.0;
            ui.i.wheel = 0.0;
        }
        if self.shown_thing != self.sel.surface {
            self.shown_thing = self.sel.surface.clone();
            let mut x = 0.0;
            for (l, w) in list.iter().zip(&widths) {
                if l.0.is_some_and(|s| Some(&s.id) == self.sel.surface.as_ref()) {
                    at = at.min(x).max(x + w - room);
                }
                x += w + gap;
            }
        }
        at = at.clamp(0.0, most);
        ui.k.scroll.insert(id, at);
        let clip = ui.c.push_clip(inner);
        let mut x = r.x - at;
        let mut go = None;
        for ((s, name), w) in list.iter().zip(&widths) {
            let b = Rect::new(x, r.y, *w, r.h);
            x += w + gap;
            let on = s.is_some_and(|s| Some(&s.id) == self.sel.surface.as_ref());
            let off = s.is_some_and(|s| !s.enabled);
            if chip(ui, key_of(&("thing", s.map(|s| &s.id))), b, name, on, off) {
                go = Some(s.map(|s| s.id.clone()));
            }
        }
        ui.c.pop_clip(clip);
        let b = Rect::new((x + at).min(r.x + room + gap), r.y, add, r.h);
        let id = key_of("thing-add");
        if ui.press(id, b) {
            self.open_tab(2);
            ui.k.again = true;
        }
        let ink = INK.with_alpha(0.3 + 0.4 * ui.heat(id));
        ui.c.stroke(b, 11.0, 1.0, ink);
        ui.glyph("\u{E710}", 11.0, Rect::new(b.x + 8.0, b.y, 18.0, b.h), INK);
        ui.line("Add", &f, Rect::new(b.x + 31.0, b.y, b.w - 36.0, b.h), INK);
        ui.ring(id, b, 11.0);
        match go {
            Some(Some(s)) => {
                self.sel = Selection { surface: Some(s), module: None };
                self.page = Page::Change;
                ui.k.again = true;
            }
            Some(None) => {
                self.sel = Selection { surface: None, module: None };
                self.go_to(Page::Wallpaper);
                ui.k.again = true;
            }
            None => {}
        }
    }

    fn deeds(&mut self, ui: &mut Ui, r: Rect, p: &mut Profile) {
        let Some((i, _)) = self.chosen(p) else {
            ui.line("Everything on your desktop is in the row above", &body(12.5), Rect::new(r.x, r.y, r.w, r.h), FAINT);
            return;
        };
        let list = [("\u{E740}", "Place and size"), ("\u{E790}", "Its own style"), ("\u{E8C8}", "Duplicate"), ("\u{E943}", "Copy code"), ("\u{E74D}", "Remove")];
        let f = strong(13.0);
        let full: Vec<f32> = list.iter().map(|l| wide(ui, l.1, &f) + 48.0).collect();
        let mut short = 0;
        let total = |short: usize| (0..5).map(|n| if n >= 5 - short { 38.0 } else { full[n] }).sum::<f32>() + 8.0 * 4.0;
        while short < 3 && total(short) > r.w {
            short += 1;
        }
        let mut x = r.x;
        for (n, (icon, name)) in list.into_iter().enumerate() {
            let little = n >= 5 - short;
            let w = if little { 38.0 } else { full[n] };
            let b = Rect::new(x, r.y, w, r.h);
            x += w + 8.0;
            let on = (n == 0 && self.page == Page::Place) || (n == 1 && self.page == Page::Own);
            let id = key_of(&("deed", n));
            let tone = if n == 4 { Tone::Danger } else if on { Tone::Primary } else { Tone::Plain };
            let hit = ui.button_at(id, b, icon, if little { "" } else { name }, tone);
            if little {
                ui.tip(id, b, name);
            }
            if !hit {
                continue;
            }
            match n {
                0 | 1 => self.page = if on { Page::Change } else { [Page::Place, Page::Own][n] },
                2 => {
                    let copy = p.surfaces[i].clone();
                    self.add_copy(copy, p);
                }
                3 => self.todo.push(Todo::CopyPiece(Box::new(p.surfaces[i].clone()))),
                _ => {
                    p.surfaces.remove(i);
                    self.sel = Selection { surface: None, module: None };
                    self.page = Page::Change;
                    self.say(REMOVED);
                }
            }
            ui.k.again = true;
        }
    }

    pub(super) fn leave_welcome(&mut self) {
        let pick = self.pick.take().filter(|n| *n != self.profile.name);
        if let Some(q) = pick.and_then(|n| self.presets.iter().find(|q| q.name == n)) {
            self.todo.push(Todo::Adopt(Box::new(q.clone())));
        }
        self.open_tab(0);
    }

    fn welcome(&mut self, ui: &mut Ui, main: Rect, p: &Profile) {
        ui.middle("Pick a setup to start from. You can change everything after.", &body(14.0), Rect::new(main.x, main.y - 14.0, main.w, 22.0), MUTED);
        let list: Vec<Profile> = FIRST.iter().filter_map(|n| self.presets.iter().find(|q| q.name == *n)).cloned().collect();
        let foot = 76.0;
        let grid = Rect::new(main.x, main.y + 18.0, main.w, main.h - 18.0 - foot);
        let tall = ((grid.h - 14.0) / 2.0).min((grid.w - 48.0) / 4.0 * 0.5625 + 26.0);
        let wide_one = (tall - 26.0) / 0.5625;
        let step = (grid.w - wide_one) / 3.0;
        let now = self.pick.clone().unwrap_or_else(|| p.name.clone());
        for (n, q) in list.iter().enumerate() {
            let b = Rect::new(grid.x + (n % 4) as f32 * step, grid.y + (n / 4) as f32 * (tall + 12.0), wide_one, tall);
            if self.shown_setup(ui, q, b, q.name == now) {
                self.pick = Some(q.name.clone());
                ui.k.again = true;
            }
        }
        let row = Rect::new(main.x, main.bottom() - foot + 14.0, main.w, 62.0);
        let mut rows = vec![("\u{E710}", "Make your own", "Look, layout, widgets. Three easy steps", 0), ("\u{E8B1}", "Surprise me", "A whole new setup with every click", 1)];
        rows.push(if self.seelen.is_some() { ("\u{E896}", "Copy my Seelen setup", "If you come from Seelen UI", 2) } else { ("\u{E897}", "Show the guide", "How it all works, in one minute", 3) });
        for (n, (icon, name, about, act)) in rows.into_iter().enumerate() {
            let r = slice(row, n, 3, 14.0);
            let id = key_of(&("welcome", n));
            let hit = ui.press(id, r);
            let a = ui.k.accent;
            ui.c.fill(r, 14.0, INK.with_alpha(0.07 + 0.05 * ui.heat(id)));
            ui.glyph(icon, 17.0, Rect::new(r.x + 12.0, r.y, 30.0, r.h), a);
            ui.line(name, &strong(14.0), Rect::new(r.x + 52.0, r.y + 11.0, r.w - 64.0, 20.0), INK);
            ui.line(about, &body(12.0), Rect::new(r.x + 52.0, r.y + 32.0, r.w - 64.0, 18.0), MUTED);
            ui.ring(id, r, 14.0);
            if !hit {
                continue;
            }
            match act {
                0 => self.todo.push(Todo::Begin),
                1 => self.todo.extend([Todo::Begin, Todo::Luck]),
                2 => self.todo.push(Todo::Seelen),
                _ => self.dialog = Some(Dialog::Guide(Default::default())),
            }
            ui.k.again = true;
        }
    }

    fn carried(&mut self, ui: &mut Ui, main: Rect, p: &mut Profile) {
        let Some((kind, from)) = self.carry.clone() else { return };
        let far = (ui.i.x - from.0).abs() + (ui.i.y - from.1).abs() > 8.0;
        if ui.i.held && far {
            let room = self.dips();
            ui.c.fill(Rect::new(0.0, main.y - 56.0, room.w, room.h), 0.0, BASE.with_alpha(0.86));
            ui.middle("Let go where you want it", &title(22.0), Rect::new(main.x, main.y - 54.0, main.w, 38.0), INK);
            self.stage_rect = self.show_stage(ui, main);
            let ready = crate::ready::all().into_iter().find(|r| r.0.id == kind).map(|r| ("\u{E71D}", r.0.name));
            let Some((icon, name)) = ready.or_else(|| crate::catalog::find(&kind).map(|d| (d.icon, d.name.to_string()))) else { return };
            let r = Rect::new(ui.i.x - 60.0, ui.i.y - 18.0, 130.0, 36.0);
            ui.panel(r, 10.0);
            ui.glyph(icon, 14.0, Rect::new(r.x + 8.0, r.y, 24.0, r.h), INK);
            ui.line(&name, &strong(12.5), Rect::new(r.x + 38.0, r.y, r.w - 44.0, r.h), INK);
        }
        if ui.i.up {
            self.carry = None;
            ui.k.again = true;
            if !far {
                return self.click_part(p, &kind);
            }
            let (r, screen) = (self.stage_rect, self.screen());
            let k = r.w / screen.w;
            if r.contains(ui.i.x, ui.i.y) {
                self.add_module(p, &kind, Some(((ui.i.x - r.x) / k, (ui.i.y - r.y) / k)));
            }
        }
    }

    pub(super) fn live_size(&self) -> (f32, f32) {
        if self.page.changes() && self.sel.surface.is_some() { (396.0, 600.0) } else { (780.0, 84.0) }
    }

    fn live_view(&mut self, ui: &mut Ui, room: Rect, p: &mut Profile, n: usize) {
        if room.h > 200.0 {
            let (x, w) = (20.0, room.w - 40.0);
            let name = self.heading();
            ui.line(&name, &title(18.0), Rect::new(x, 16.0, w - 60.0, 34.0), INK);
            if ui.button_at(key_of("live-close"), Rect::new(x + w - 36.0, 16.0, 36.0, 34.0), "\u{E711}", "", Tone::Plain) {
                self.todo.push(Todo::Live(false));
            }
            ui.scroll("live-side", Rect::new(x, 62.0, w - 8.0, room.h - 62.0 - 64.0), |ui| {
                self.side(ui, p);
                ui.gap(4.0);
            });
            if ui.button_at(key_of("live-done"), Rect::new(x, room.h - 54.0, w, 38.0), "", "Done", Tone::Primary) {
                self.todo.push(Todo::Live(false));
            }
        } else {
            let mid = room.h / 2.0;
            let at = |x: f32, w: f32| Rect::new(x, mid - 21.0, w, 42.0);
            let turn = |d: usize| (n + STRIP.len() + d - 1) % STRIP.len();
            for (x, glyph, d) in [(16.0, "\u{E76B}", 0), (190.0, "\u{E76C}", 2)] {
                if ui.button_at(key_of(&("live-turn", d)), at(x, 42.0), glyph, "", Tone::Plain) {
                    self.live = Some(turn(d));
                    ui.k.again = true;
                }
            }
            ui.middle(STRIP[n], &strong(14.0), at(62.0, 124.0), INK);
            let done = at(room.w - 16.0 - 104.0, 104.0);
            let r = at(250.0, done.x - 250.0 - 18.0);
            match n {
                0 => self.paper_row(ui, r, p),
                1 => self.colour_row(ui, r, p),
                2 => self.style_row(ui, r, p),
                5 => self.size_row(ui, r),
                n => self.edge_row(ui, r, p, n == 4),
            }
            if ui.button_at(key_of("live-done"), done, "", "Done", Tone::Primary) {
                self.todo.push(Todo::Live(false));
            }
        }
        if ui.i.down && ui.k.active == 0 && ui.k.overlay.is_none() {
            self.grabbed = Some(window::cursor_pos());
        }
    }

    pub(super) fn go_live(&mut self, on: bool) {
        if on == self.live.is_some() || (on && self.hwnd.is_invalid()) {
            return;
        }
        self.kit.stop_typing();
        self.live = on.then_some(match self.page {
            Page::Colours => 1,
            Page::Style | Page::Every => 2,
            Page::Layout | Page::Plans => 3,
            _ => 0,
        });
        unsafe {
            if on {
                let mut place = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                if GetWindowPlacement(self.hwnd, &mut place).is_err() {
                    self.live = None;
                    return;
                }
                self.placed = Some(place);
                let Some(m) = self.monitors.get(self.monitor) else {
                    self.live = None;
                    return;
                };
                window::set_min_size(0, 0);
                let k = m.scale;
                let (w, h) = self.live_size();
                let (w, h) = ((w * k) as i32, ((h * k) as i32).min(m.work.bottom - m.work.top - 40));
                let strip = h < (200.0 * k) as i32;
                let x = if strip { (m.work.left + m.work.right - w) / 2 } else { m.work.right - w - (24.0 * k) as i32 };
                let y = if strip { m.work.bottom - h - (110.0 * k) as i32 } else { (m.work.top + m.work.bottom - h) / 2 };
                if IsZoomed(self.hwnd).as_bool() {
                    let _ = ShowWindow(self.hwnd, SW_RESTORE);
                }
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, (WS_POPUP | WS_VISIBLE).0 as isize);
                let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_FRAMECHANGED);
            } else {
                window::set_min_size(SMALLEST.0, SMALLEST.1);
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, (WS_OVERLAPPEDWINDOW | WS_VISIBLE).0 as isize);
                let _ = SetWindowPos(self.hwnd, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED);
                if let Some(place) = self.placed.take() {
                    let _ = SetWindowPlacement(self.hwnd, &place);
                }
            }
        }
        self.grabbed = None;
        self.resize();
        self.dirty = true;
    }

    pub(super) fn drag_window(&mut self, held: bool) -> bool {
        let Some(from) = self.grabbed.filter(|_| held && self.live.is_some()) else {
            self.grabbed = None;
            return false;
        };
        let now = window::cursor_pos();
        let mut r = RECT::default();
        unsafe {
            if now != from && GetWindowRect(self.hwnd, &mut r).is_ok() {
                let _ = SetWindowPos(self.hwnd, None, r.left + now.0 - from.0, r.top + now.1 - from.1, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
        self.grabbed = Some(now);
        true
    }
}

pub(super) const PAGES: [Page; 27] = {
    use Page::*;
    [Look, Welcome, Setups, Wallpaper, Colours, Style, Every, Layout, Plans, Widgets, Change, Place, Own, Full, Settings, Windows, Tiling, Screen, Launcher, Keys, Scenes, Computer, Standby, Share, Mix, Backup, Help]
};

#[cfg(test)]
pub(super) fn said() -> Vec<&'static str> {
    PAGES.iter().flat_map(|p| [p.info().1, p.info().2]).chain(STRIP).collect()
}
