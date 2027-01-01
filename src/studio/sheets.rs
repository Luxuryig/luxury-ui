use super::pages::*;
use super::*;
use crate::catalog::{self, Def};
use crate::gfx::art;
use crate::guard::PANIC_KEYS;
use crate::lang::{self, tr};
use crate::moods;
use crate::store::Parts;

const REMARK: Color = Color::rgb(0xF2B27A);

const TILES: [(Page, &str); 12] = [
    (Page::Windows, "Taskbar, light or dark, borders"),
    (Page::Tiling, "Arrange open windows by themselves"),
    (Page::Screen, "Hot corners, volume, a new song"),
    (Page::Launcher, "Search for apps, files and answers"),
    (Page::Keys, "Your own keys and short words"),
    (Page::Scenes, "Another setup at night or in a game"),
    (Page::Computer, "Start, size, language, updates"),
    (Page::Standby, "A big clock when you are away"),
    (Page::Share, "A picture, a code or a file"),
    (Page::Mix, "Take parts of another setup"),
    (Page::Backup, "Everything in one file"),
    (Page::Help, "Guide, keys, put Windows back"),
];

fn both(ui: &mut Ui, side: f32, mut f: impl FnMut(&mut Ui, bool)) {
    let (x, y, w) = (ui.x, ui.y, ui.w);
    let side = side.min(w * 0.42);
    ui.w = w - side - 22.0;
    f(ui, false);
    let low = ui.y;
    (ui.x, ui.y, ui.w) = (x + w - side, y, side);
    f(ui, true);
    (ui.x, ui.y, ui.w) = (x, low.max(ui.y), w);
}

pub(super) fn picked(ui: &mut Ui, id: u64, r: Rect, on: bool) {
    let ink = if on { ui.k.accent } else { INK.with_alpha(0.12 + 0.3 * ui.heat(id)) };
    ui.c.stroke(if on { r.inset(-3.0) } else { r }, if on { 13.0 } else { 10.0 }, if on { 2.5 } else { 1.0 }, ink);
    ui.ring(id, r, 10.0);
}

pub(super) fn tick(ui: &mut Ui, r: Rect) {
    let a = ui.k.accent;
    let b = Rect::new(r.right() - 26.0, r.y + 6.0, 20.0, 20.0);
    ui.c.fill(b, 10.0, a);
    ui.glyph("\u{E73E}", 10.0, b, a.readable());
}

fn note(ui: &mut Ui, words: &str) {
    ui.wrapped(words, &body(12.0), FAINT);
}

impl Studio {
    pub(super) fn sheet(&mut self, ui: &mut Ui, p: &mut Profile) {
        match self.page {
            Page::Setups => self.setups(ui, p),
            Page::Wallpaper => self.wallpaper(ui, p),
            Page::Colours => self.colours(ui, p),
            Page::Style => self.styles(ui, p),
            Page::Every => self.every(ui, p),
            Page::Plans => self.all_plans(ui, p),
            Page::Settings => self.tiles(ui),
            Page::Windows => self.windows(ui, p),
            Page::Tiling => self.tiling(ui, p),
            Page::Screen => self.screens(ui, p),
            Page::Launcher => both(ui, 460.0, |ui, side| if side { self.picture(ui) } else { ui.card("launcher", "", |ui| self.launcher(ui, p)) }),
            Page::Keys => ui.columns(2, 2, |ui, n| if n == 0 { ui.card("keys", "Your own shortcuts", |ui| self.shortcuts(ui)) } else { ui.card("words", "Your own words", |ui| self.words(ui)) }),
            Page::Scenes => self.scenes(ui),
            Page::Computer => self.computer(ui),
            Page::Standby => self.standby(ui),
            Page::Share => self.share(ui, p),
            Page::Mix => self.mixing(ui, p),
            Page::Backup => self.backup(ui),
            Page::Help => self.help(ui),
            _ => {}
        }
    }

    pub(super) fn picture(&self, ui: &mut Ui) {
        let Some(i) = &self.stage.image else { return };
        let r = Rect::new(ui.x, ui.y, ui.w, ui.w * i.h as f32 / i.w as f32);
        ui.c.image(i, r, 12.0, 1.0, false);
        ui.c.stroke(r, 12.0, 1.0, INK.with_alpha(0.14));
        ui.y += r.h + 12.0;
    }

    fn link(&mut self, ui: &mut Ui, label: &str, to: Page) {
        if ui.more(label) {
            self.go_to(to);
            ui.k.again = true;
        }
    }

    fn setups(&mut self, ui: &mut Ui, p: &mut Profile) {
        if self.tab == 2 {
            ui.columns(2, 1 + self.made.is_some() as usize, |ui, n| {
                if n == 0 {
                    ui.card("open-now", "Open now", |ui| {
                        ui.field("", &mut p.name, "Name this setup", 60);
                        match ui.buttons(&[("\u{E8C8}", "Duplicate", Tone::Plain), ("\u{E74D}", "Delete", Tone::Danger)]) {
                            Some(0) => self.todo.push(Todo::Duplicate),
                            Some(1) if self.all.len() > 1 => self.dialog = Some(Dialog::Delete(self.profile.id.clone())),
                            Some(1) => self.say("This is your only setup, so it stays"),
                            _ => {}
                        }
                    });
                } else {
                    ui.card("half-way", "Not finished yet", |ui| {
                        ui.wrapped("You stopped halfway. Nothing is lost.", &body(12.5), MUTED);
                        match ui.buttons(&[("\u{E72A}", "Go on where you were", Tone::Primary), ("", "Throw it away", Tone::Quiet)]) {
                            Some(0) => self.go_to(Page::Look),
                            Some(_) => self.todo.push(Todo::ThrowAway),
                            None => {}
                        }
                    });
                }
            });
        }
        if self.tab == 3 {
            return self.shared(ui, p);
        }
        let own = self.tab == 2;
        let mut list: Vec<Profile> = match self.tab {
            0 => self.presets.clone(),
            1 => self.presets.iter().filter(|q| q.id.starts_with("preset-mac")).cloned().collect(),
            _ => self.all.clone(),
        };
        list.retain(|q| matches_words(&format!("{} {}", q.name, q.tagline), &self.finds[0]));
        list.sort_by_key(|q| q.id != self.profile.id);
        let first = (self.tab != 1 && self.finds[0].is_empty()) as usize;
        if list.is_empty() {
            return ui.wrapped("Nothing matches. Try another word", &body(13.0), MUTED);
        }
        let cells = ui.cells(list.len() + first, 168.0, |w| w * 0.5625 + 26.0);
        if first == 1 {
            let b = Rect { h: cells[0].h - 26.0, ..cells[0] };
            let id = key_of("make-own");
            if ui.press(id, cells[0]) {
                self.todo.push(Todo::Begin);
            }
            let a = ui.k.accent;
            ui.c.fill(b, 10.0, a.with_alpha(0.12 + 0.1 * ui.heat(id)));
            ui.c.stroke(b, 10.0, 1.0, a.with_alpha(0.5 + 0.5 * ui.heat(id)));
            ui.glyph("\u{E710}", 22.0, b, a);
            ui.middle("Make your own", &strong(12.5), Rect::new(b.x, b.bottom() + 5.0, b.w, 20.0), INK);
            ui.ring(id, b, 10.0);
        }
        for (q, b) in list.into_iter().zip(cells.into_iter().skip(first)) {
            let on = if own { q.id == self.profile.id } else { q.name == self.profile.name };
            if self.shown_setup(ui, &q, b, on) && !(own && on) {
                self.todo.push(if own { Todo::Switch(q.id.clone()) } else { Todo::Adopt(Box::new(q)) });
            }
        }
    }

    pub(super) fn shown_setup(&mut self, ui: &mut Ui, q: &Profile, b: Rect, on: bool) -> bool {
        let id = key_of(&("setup", &q.id));
        let hit = ui.press(id, b);
        if !ui.sees(b) {
            return hit;
        }
        let pic = Rect { h: b.h - 26.0, ..b };
        self.thumb(ui, q, pic);
        picked(ui, id, pic, on);
        let f = if on { strong(12.5) } else { body(12.5) };
        let wide = text::measure(&q.name, &f, self.scale, None).0.min(b.w);
        ui.name(&q.name, &f, Rect::new(b.cx() - wide / 2.0, pic.bottom() + 5.0, wide + 1.0, 20.0), if on { INK } else { INK.with_alpha(0.82) });
        if !q.tagline.is_empty() {
            ui.tip(id, pic, &q.tagline);
        }
        hit
    }

    fn shared(&mut self, ui: &mut Ui, p: &Profile) {
        if matches!(self.feeds.shared, Gallery::Unseen) {
            self.feeds.look_in_gallery();
        }
        let shared = std::mem::replace(&mut self.feeds.shared, Gallery::Asking);
        let why = match &shared {
            Gallery::Unseen | Gallery::Asking => "Asking luxury-ui.com what people have shared",
            Gallery::Away => "luxury-ui.com could not be reached. Open this tab again to try once more",
            Gallery::Here(list) if list.is_empty() => "Nothing is shared yet. Yours can be the first",
            Gallery::Here(_) => "Nothing matches. Try another word",
        };
        let mut none = true;
        if let Gallery::Here(list) = &shared {
            let words = self.finds[0].clone();
            let list: Vec<_> = list.iter().filter(|i| matches_words(&format!("{} {} {}", i.look.name, i.about, i.by), &words)).collect();
            none = list.is_empty();
            let cells = ui.cells(list.len(), 200.0, |w| w * 0.5625 + 44.0);
            for (i, b) in list.into_iter().zip(cells) {
                let pic = Rect { h: b.h - 44.0, ..b };
                let id = key_of(&("shared", &i.look.id));
                let hit = ui.press(id, b);
                if !ui.sees(b) {
                    continue;
                }
                if i.piece {
                    self.thumb(ui, &Profile { theme: p.theme.clone(), wallpaper: p.wallpaper.clone(), ..i.look.clone() }, pic);
                } else {
                    self.thumb(ui, &i.look, pic);
                }
                picked(ui, id, pic, false);
                let name = if i.by.is_empty() { i.look.name.clone() } else { fill("{} by {}", &[&i.look.name, &i.by]) };
                ui.name(&name, &strong(13.0), Rect::new(b.x + 2.0, pic.bottom() + 6.0, b.w - 4.0, 18.0), INK);
                ui.line(&i.about, &body(11.5), Rect::new(b.x + 2.0, pic.bottom() + 24.0, b.w - 4.0, 16.0), MUTED);
                if hit {
                    self.todo.push(match i.look.surfaces.first().filter(|_| i.piece) {
                        Some(s) => Todo::AddPiece(Box::new(s.clone())),
                        None => Todo::Adopt(Box::new(i.look.clone())),
                    });
                }
            }
        }
        if none {
            ui.wrapped(why, &body(13.0), MUTED);
        }
        self.feeds.shared = shared;
    }

    fn wallpaper(&mut self, ui: &mut Ui, p: &mut Profile) {
        both(ui, 320.0, |ui, side| if side { self.paper_side(ui, p) } else { self.papers(ui, p) });
    }

    fn papers(&mut self, ui: &mut Ui, p: &mut Profile) {
        let mut mode = p.wallpaper.mode.index();
        if ui.segmented("", PaperMode::LABELS, &mut mode) {
            p.wallpaper.mode = PaperMode::ALL[mode];
        }
        ui.gap(6.0);
        match p.wallpaper.mode {
            PaperMode::Keep => {
                self.picture(ui);
                ui.wrapped("Windows keeps the wallpaper you already have.", &body(12.5), MUTED);
            }
            PaperMode::Image => {
                self.picture(ui);
                let name = std::path::Path::new(&p.wallpaper.image).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                ui.wrapped(&name, &body(12.0), MUTED);
                if ui.button("\u{E8B9}", if p.wallpaper.image.is_empty() { "Choose a picture" } else { "Choose another picture" }, Tone::Primary) {
                    self.todo.push(Todo::PickWallpaper);
                }
            }
            PaperMode::Folder => {
                self.picture(ui);
                let name = std::path::Path::new(&p.wallpaper.folder).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                ui.wrapped(if name.is_empty() { "Pictures in the folder take turns on your desktop." } else { &name }, &body(12.0), MUTED);
                if ui.button("\u{E8B7}", if p.wallpaper.folder.is_empty() { "Choose a folder" } else { "Choose another folder" }, Tone::Primary) {
                    self.todo.push(Todo::PickFolder);
                }
            }
            PaperMode::Art => {
                let cells = ui.cells(ArtStyle::ALL.len(), 112.0, |w| w * 0.5625 + 20.0);
                for ((n, style), b) in ArtStyle::ALL.iter().enumerate().zip(cells) {
                    let id = key_of(&("paper", n));
                    let hit = ui.press(id, b);
                    if !ui.sees(b) {
                        continue;
                    }
                    let (on, pic) = (p.wallpaper.art == *style, Rect { h: b.h - 20.0, ..b });
                    let w = moods::paper(*style, 0, &Wallpaper::default());
                    self.paper_thumb(ui, &format!("paper-{n}"), &w, pic);
                    picked(ui, id, pic, on);
                    ui.middle(ArtStyle::LABELS[n], &if on { strong(12.0) } else { body(12.0) }, Rect::new(b.x, pic.bottom() + 3.0, b.w, 18.0), INK);
                    if hit && !on {
                        self.wear_art(p, *style);
                    }
                }
                ui.heading("Its moods");
                self.moods(ui, p);
                self.shapes(ui, p);
            }
        }
    }

    pub(super) fn wear_art(&mut self, p: &mut Profile, style: ArtStyle) {
        p.wallpaper = moods::paper(style, 0, &p.wallpaper);
        p.wallpaper.follow |= self.made.is_some();
    }

    fn paper_side(&mut self, ui: &mut Ui, p: &mut Profile) {
        self.health(ui);
        ui.card("paper", "", |ui| {
            let w = &mut p.wallpaper;
            if ui.toggle("Colours follow the wallpaper", &mut w.follow) && w.follow {
                self.todo.push(Todo::PickPreview);
            }
            if w.mode == PaperMode::Art {
                ui.toggle("Changes with the time of day", &mut w.daylight);
            }
            if w.mode == PaperMode::Folder {
                ui.slider("Change every", &mut w.minutes, 1.0, 240.0, 1.0, "min");
                ui.toggle("Random order", &mut w.shuffle);
                if !w.folder.is_empty() && ui.button("\u{E72A}", "Next picture", Tone::Plain) {
                    w.seed = w.seed.wrapping_add(1);
                }
            }
            if matches!(w.mode, PaperMode::Image | PaperMode::Folder) {
                ui.slider("Darker", &mut w.dark, 0.0, 0.8, 0.05, "%");
                ui.slider("Softer", &mut w.soft, 0.0, 1.0, 0.05, "%");
                note(ui, "Makes widgets easier to read on a busy photo. Your file stays as it is.");
            }
            if !w.follow && ui.button("\u{EF3C}", "Take its colours once", Tone::Plain) {
                self.todo.push(Todo::PickPreview);
            }
            note(ui, "Your current one is kept safe and comes back when you turn Luxury UI off.");
        });
        if p.wallpaper.mode == PaperMode::Art {
            ui.card("paper-own", "Mix your own colours", |ui| {
                let w = &mut p.wallpaper;
                ui.color("Base", &mut w.a, false);
                ui.color("Body", &mut w.b, false);
                ui.color("Light", &mut w.c, false);
                if ui.button("\u{E790}", "Use my look", Tone::Plain) {
                    let (s, a, e) = (Color::hex(&p.theme.surface), Color::hex(&p.theme.accent), &p.theme.accent_end);
                    let base = if s.luma() > 0.5 { a.mix(Color::BLACK, 0.8) } else { s };
                    w.a = base.to_hex();
                    w.b = a.mix(base, 0.45).to_hex();
                    w.c = e.clone();
                }
            });
        }
    }

    fn palette(&mut self, ui: &mut Ui, id: u64, b: Rect, name: &str, c: &art::Palette, on: bool) -> bool {
        let hit = ui.press(id, b);
        let q = Rect { h: b.h - 24.0, ..b };
        ui.c.fill(q, 10.0, Paint::Linear(c.surface, c.surface_end, 45.0));
        picked(ui, id, q, on);
        ui.c.text("Aa", &title(20.0), q.x + 12.0, q.y + 6.0, c.text);
        ui.c.fill(Rect::new(q.x + 12.0, q.bottom() - 28.0, 40.0, 4.0), 2.0, c.muted);
        ui.c.fill(Rect::new(q.x + 12.0, q.bottom() - 17.0, q.w - 24.0, 7.0), 3.5, Paint::Linear(c.accent, c.accent_end, 0.0));
        ui.middle(name, &if on { strong(12.5) } else { body(12.5) }, Rect::new(b.x, q.bottom() + 5.0, b.w, 19.0), INK);
        hit
    }

    fn colours(&mut self, ui: &mut Ui, p: &mut Profile) {
        if self.matches.is_none() {
            self.matches = self.stage.wall().map(art::matches_of);
        }
        both(ui, 320.0, |ui, side| {
            let worn = |p: &Profile, c: &art::Palette| p.theme.accent == c.accent.to_hex() && p.theme.surface == c.surface.to_hex() && p.theme.accent_end == c.accent_end.to_hex();
            if side {
                self.health(ui);
                ui.card("own-colour", "Your own", |ui| {
                    self.main_colour(ui, p);
                    if ui.toggle("Colours follow the wallpaper", &mut p.wallpaper.follow) && p.wallpaper.follow {
                        self.todo.push(Todo::PickPreview);
                    }
                    ui.toggle("Accent follows the music", &mut p.theme.music);
                });
                if ui.button("\u{E8B1}", "A new look every time", Tone::Plain) {
                    palettes::surprise(p);
                }
                return self.link(ui, "Every look setting", Page::Every);
            }
            if let Some(list) = self.matches {
                ui.line("Goes with your wallpaper", &strong(14.0), Rect::new(ui.x, ui.y, ui.w, 20.0), INK);
                ui.y += 30.0;
                let cells = ui.cells(list.len(), 150.0, |w| w * 0.52 + 24.0);
                for ((n, c), b) in list.iter().enumerate().zip(cells) {
                    let id = key_of(&("match", n));
                    if self.palette(ui, id, b, palettes::MATCHES[n].0, c, worn(p, c)) {
                        if n == 0 {
                            p.wallpaper.follow |= self.made.is_some();
                            self.todo.push(Todo::PickPreview);
                        } else {
                            palettes::apply(p, c);
                        }
                    }
                    ui.tip(id, b, palettes::MATCHES[n].1);
                }
            }
            ui.heading("Ready colours");
            let cells = ui.cells(palettes::CURATED.len(), 118.0, |w| w * 0.62 + 24.0);
            for ((n, c), b) in palettes::CURATED.iter().enumerate().zip(cells) {
                let made = palettes::curated(n);
                if self.palette(ui, key_of(&("palette", n)), b, &plain(c.0), &made, worn(p, &made)) {
                    palettes::apply(p, &made);
                }
            }
        });
    }

    fn styles(&mut self, ui: &mut Ui, p: &mut Profile) {
        self.load_fonts();
        both(ui, 320.0, |ui, side| {
            if side {
                self.health(ui);
                ui.card("style", "", |ui| {
                    let t = &mut p.theme;
                    ui.slider("Corners", &mut t.radius, 0.0, 40.0, 1.0, "px");
                    ui.slider("Opacity", &mut t.opacity, 0.0, 1.0, 0.01, "%");
                    ui.slider("Text size", &mut t.font_size, 9.0, 24.0, 0.5, "px");
                    self.glass_kind(ui, p, "Glass");
                    self.moving(ui, p);
                    font_combo(ui, "Text font", &self.fonts, &mut p.theme.font);
                });
                return self.link(ui, "Every look setting", Page::Every);
            }
            let now = palettes::feel_of(&p.theme);
            let cells = ui.cells(palettes::FEELS.len(), 200.0, |w| w * 0.5625 + 42.0);
            for ((n, (name, about)), b) in palettes::FEELS.iter().enumerate().zip(cells) {
                let id = key_of(&("feel", n));
                let hit = ui.press(id, b);
                if !ui.sees(b) {
                    continue;
                }
                let pic = Rect { h: b.h - 42.0, ..b };
                let mut q = Profile { id: format!("feel-{n}"), theme: p.theme.clone(), wallpaper: p.wallpaper.clone(), ..Default::default() };
                palettes::feel(&mut q, n);
                let parts = vec![presets::m("clock", Align::Start, &[("size", "44"), ("stack", "Stacked"), ("date", "Long")]), presets::m("progress", Align::Start, &[("span", "Day"), ("width", "190")])];
                q.surfaces = vec![presets::widget("", (Align::Center, Align::Center, 0.0, 0.0), (250.0, 160.0), Style { padding: Some(20.0), gap: Some(14.0), ..Default::default() }, parts)];
                q.surfaces[0].id = q.id.clone();
                q.surfaces[0].modules.iter_mut().for_each(|m| m.id = m.kind.clone());
                self.thumb(ui, &q, pic);
                picked(ui, id, pic, now == Some(n));
                ui.middle(name, &strong(13.0), Rect::new(b.x, pic.bottom() + 5.0, b.w, 18.0), INK);
                ui.middle(about, &body(11.5), Rect::new(b.x, pic.bottom() + 22.0, b.w, 16.0), MUTED);
                if hit {
                    palettes::feel(p, n);
                    self.todo.push(Todo::Settle);
                }
            }
        });
    }

    fn glass_kind(&mut self, ui: &mut Ui, p: &mut Profile, label: &str) {
        let t = &mut p.theme;
        let was = t.blur;
        choose!(ui, label, Blur, t.blur);
        if t.blur != was {
            match (was == Blur::Liquid, t.blur == Blur::Liquid) {
                (false, true) if t.opacity > 0.4 => t.opacity = 0.18,
                (true, false) if t.opacity < 0.4 => t.opacity = 0.86,
                _ => {}
            }
        }
    }

    fn moving(&mut self, ui: &mut Ui, p: &mut Profile) {
        choose!(ui, "When you point at something", Hover, p.theme.hover);
        choose!(ui, "Animation", Motion, p.theme.motion);
    }

    fn every(&mut self, ui: &mut Ui, p: &mut Profile) {
        self.load_fonts();
        ui.columns(3, 6, |ui, n| match n {
            0 => ui.card("every-0", "Colours", |ui| {
                let t = &mut p.theme;
                let one = t.surface == t.surface_end;
                if ui.color("Background", &mut t.surface, false) && one {
                    t.surface_end = t.surface.clone();
                }
                ui.color("Fades into", &mut t.surface_end, false);
                if t.surface != t.surface_end {
                    ui.slider("Fade direction", &mut t.angle, 0.0, 360.0, 15.0, "\u{B0}");
                }
                ui.color("Text", &mut t.text, false);
                ui.color("Quiet text", &mut t.muted, false);
                ui.color("Accent", &mut t.accent, false);
                ui.color("Accent end", &mut t.accent_end, false);
                ui.toggle("Accent follows the music", &mut t.music);
                if t.music {
                    note(ui, "While something plays, the desktop borrows its accent from the album art. Your own accent comes back after.");
                }
            }),
            1 => ui.card("every-1", "Glass", |ui| {
                self.glass_kind(ui, p, "");
                let t = &mut p.theme;
                if t.blur == Blur::Liquid {
                    ui.slider("Frost", &mut t.frost, 0.0, 1.0, 0.01, "%");
                }
                ui.slider("Opacity", &mut t.opacity, 0.0, 1.0, 0.01, "%");
                if !t.blur.by_windows() {
                    ui.slider("Shadow", &mut t.shadow, 0.0, 1.0, 0.01, "%");
                }
                if p.surfaces.iter().any(|s| s.is_edge()) {
                    let mut clear = p.surfaces.iter().filter(|s| s.is_edge()).all(|s| s.clear);
                    if ui.toggle("No background behind bars", &mut clear) {
                        p.surfaces.iter_mut().filter(|s| s.is_edge()).for_each(|s| s.clear = clear);
                    }
                }
            }),
            2 => ui.card("every-2", "Shape", |ui| {
                let t = &mut p.theme;
                ui.slider("Corners", &mut t.radius, 0.0, 40.0, 1.0, "px");
                ui.slider("Outline", &mut t.border_width, 0.0, 6.0, 0.5, "px");
                if t.border_width > 0.0 {
                    ui.toggle("Outline uses the accent", &mut t.accent_border);
                    if !t.accent_border {
                        ui.color("Outline colour", &mut t.border, true);
                    }
                }
                ui.slider("Inner space", &mut t.padding, 0.0, 40.0, 1.0, "px");
                ui.slider("Space between items", &mut t.gap, 0.0, 40.0, 1.0, "px");
            }),
            3 => ui.card("every-3", "Type", |ui| {
                ui.slider("Text size", &mut p.theme.font_size, 9.0, 24.0, 0.5, "px");
                font_combo(ui, "Text font", &self.fonts, &mut p.theme.font);
                font_combo(ui, "Number font", &self.fonts, &mut p.theme.number_font);
            }),
            4 => ui.card("every-4", "Movement", |ui| {
                self.moving(ui, p);
                if p.theme.motion != Motion::None {
                    ui.slider("Animation speed", &mut p.theme.speed, 0.25, 3.0, 0.05, "\u{D7}");
                }
            }),
            _ => ui.card("every-5", "Mac look", |ui| self.mac_look(ui, p)),
        });
    }

    pub(super) fn plan_look(&mut self, p: &Profile, n: usize) -> Option<Profile> {
        let area = Rect::new(0.0, 0.0, 1600.0, 900.0);
        let paper = Wallpaper { follow: false, ..p.wallpaper.clone() };
        if self.plans.as_ref().is_none_or(|k| k.0 != p.theme || k.1 != paper) && !self.mouse.held {
            let list = (0..plans::PLANS.len()).map(|n| plans::build(n, &p.theme, &paper, area, &self.feeds)).collect();
            self.plans = Some((p.theme.clone(), paper, list));
        }
        let (theme, paper, lists) = self.plans.as_ref()?;
        Some(Profile { id: format!("plan-{n}"), theme: theme.clone(), wallpaper: paper.clone(), surfaces: lists[n].clone(), ..Default::default() })
    }

    fn all_plans(&mut self, ui: &mut Ui, p: &mut Profile) {
        let cells = ui.cells(plans::PLANS.len(), 236.0, |w| w * 0.5625 + 42.0);
        for ((n, (name, about)), b) in plans::PLANS.iter().enumerate().zip(cells) {
            let id = key_of(&("plan", n));
            let hit = ui.press(id, b);
            if !ui.sees(b) {
                continue;
            }
            let pic = Rect { h: b.h - 42.0, ..b };
            if let Some(q) = self.plan_look(p, n) {
                self.thumb(ui, &q, pic);
            }
            picked(ui, id, pic, self.plan.as_ref().is_some_and(|k| k.0 == p.id && k.1 == n));
            ui.middle(name, &strong(13.0), Rect::new(b.x, pic.bottom() + 5.0, b.w, 18.0), INK);
            ui.middle(about, &body(11.5), Rect::new(b.x, pic.bottom() + 22.0, b.w, 16.0), MUTED);
            if hit {
                self.todo.push(Todo::Plan(n));
            }
        }
        note(ui, "A layout only moves things. Your colours and wallpaper stay, and everything can still be changed after.");
    }

    fn tiles(&mut self, ui: &mut Ui) {
        let r = ui.slot(40.0);
        let id = key_of("find-any");
        if ui.press(id, r) {
            self.open_finder();
        }
        ui.c.fill(r, 12.0, INK.with_alpha(0.07 + 0.04 * ui.heat(id)));
        ui.glyph("\u{E721}", 14.0, Rect::new(r.x + 10.0, r.y, 26.0, r.h), MUTED);
        ui.line("Type a word, like taskbar or font", &body(13.0), Rect::new(r.x + 44.0, r.y, r.w - 60.0, r.h), FAINT);
        ui.ring(id, r, 12.0);
        ui.gap(6.0);
        let cells = ui.cells(TILES.len(), 250.0, |_| 84.0);
        for ((page, about), b) in TILES.into_iter().zip(cells) {
            let (_, name, _, glyph, _) = page.info();
            let id = key_of(&("tile", name));
            if ui.press(id, b) {
                self.go_to(page);
                ui.k.again = true;
            }
            let a = ui.k.accent;
            ui.c.fill(b, 14.0, INK.with_alpha(0.06 + 0.06 * ui.heat(id)));
            ui.glyph(glyph, 19.0, Rect::new(b.x + 14.0, b.y, 32.0, b.h), a);
            ui.line(name, &strong(14.0), Rect::new(b.x + 60.0, b.y + 21.0, b.w - 72.0, 20.0), INK);
            ui.line(about, &body(12.0), Rect::new(b.x + 60.0, b.y + 43.0, b.w - 72.0, 18.0), MUTED);
            ui.ring(id, b, 14.0);
        }
    }

    fn windows(&mut self, ui: &mut Ui, p: &mut Profile) {
        ui.columns(2, 2, |ui, n| {
            if n == 1 {
                return ui.card("frames", "Window frames", |ui| {
                    let s = &mut p.system;
                    ui.toggle("Coloured borders", &mut s.borders);
                    if s.borders {
                        ui.color("Window in use", &mut s.active_border, false);
                        ui.color("Other windows", &mut s.inactive_border, false);
                    }
                    choose!(ui, "Corners", Corners, s.corners);
                    ui.slider("Dim the other windows", &mut s.dim, 0.0, 0.8, 0.05, "%");
                });
            }
            ui.card("taskbar", "", |ui| {
                let covered = p.replaces_taskbar();
                ui.toggle("Hide the Windows taskbar", &mut p.system.hide_taskbar);
                if p.system.hide_taskbar && !covered {
                    ui.wrapped("It stays for now: add Apps or a Launcher button to a bar first, so you can still open things.", &body(12.0), REMARK);
                }
                if p.surfaces.iter().any(|x| x.enabled && x.is_edge()) {
                    let before = !p.surfaces.iter().any(Surface::hides);
                    let mut always = before;
                    ui.toggle("Always show the bars", &mut always);
                    if always != before {
                        p.surfaces.iter_mut().for_each(|x| x.always_show(always));
                    }
                    if !always {
                        ui.wrapped("Bars hide while a window covers them. Point at the edge of the screen to see them.", &body(12.0), MUTED);
                    }
                }
                ui.toggle("Hide desktop icons", &mut p.system.hide_icons);
                choose!(ui, "Windows colour mode", ColorMode, p.system.color_mode);
                note(ui, "All of this is undone when you turn Luxury UI off.");
            });
        });
    }

    fn tiling(&mut self, ui: &mut Ui, p: &mut Profile) {
        let cells = ui.cells(TileLayout::ALL.len(), 230.0_f32.min((ui.w - 42.0) / 4.0), |w| w * 0.5 + 26.0);
        for ((n, layout), b) in TileLayout::ALL.iter().enumerate().zip(cells) {
            let (id, pic) = (key_of(&("tiling", n)), Rect { h: b.h - 26.0, ..b });
            let on = p.system.tiling.layout == *layout;
            if ui.press(id, b) {
                p.system.tiling.layout = *layout;
            }
            ui.c.fill(pic, 12.0, INK.with_alpha(0.05 + 0.05 * ui.heat(id)));
            let t = Tiling { layout: *layout, ..p.system.tiling.clone() };
            let (gap, a) = (2.0 + t.gap / 10.0, ui.k.accent);
            let inner = pic.inset(10.0);
            for (i, q) in win::tiler::split(&t, RECT { left: 0, top: 0, right: (inner.w * 10.0) as i32, bottom: (inner.h * 10.0) as i32 }, 4).into_iter().enumerate() {
                let f = Rect::new(inner.x + q.left as f32 / 10.0, inner.y + q.top as f32 / 10.0, (q.right - q.left) as f32 / 10.0, (q.bottom - q.top) as f32 / 10.0).inset(gap / 2.0);
                ui.c.fill(f, 4.0, if i == 0 { a.with_alpha(0.85) } else { INK.with_alpha(0.16) });
            }
            picked(ui, id, pic, on);
            ui.middle(TileLayout::LABELS[n], &if on { strong(12.5) } else { body(12.5) }, Rect::new(b.x, pic.bottom() + 6.0, b.w, 18.0), INK);
        }
        ui.columns(2, 2, |ui, n| {
            let s = &mut p.system;
            if n == 0 {
                return ui.card("tiling", "", |ui| {
                    ui.toggle("Tile windows by themselves", &mut s.tiling.auto);
                    ui.slider("Gap between windows", &mut s.tiling.gap, 0.0, 60.0, 1.0, "px");
                    if matches!(s.tiling.layout, TileLayout::Main | TileLayout::Spiral) {
                        ui.slider("Main window size", &mut s.tiling.ratio, 0.3, 0.8, 0.01, "%");
                    }
                    if s.tiling.auto {
                        ui.area("Never tile these, one app per line", &mut s.tiling.skip, 1000);
                    }
                });
            }
            ui.card("tiling-keys", "", |ui| {
                ui.toggle("Keyboard shortcuts", &mut s.tiling.shortcuts);
                if !s.tiling.shortcuts {
                    return;
                }
                for (k, v) in [("Ctrl+Alt+Arrows", "Half, again for a third"), ("Ctrl+Alt+C", "Centre"), ("Ctrl+Alt+T", "Tile all"), ("Ctrl+Alt+Z", "Put back")] {
                    let v = if win::hotkey::types_a_letter(k) { "Off, it types a letter here" } else { v };
                    let r = ui.slot(20.0);
                    ui.y -= 2.0;
                    ui.line(k, &body(12.5), Rect::new(r.x, r.y, 130.0, r.h), INK);
                    ui.line(v, &body(12.5), Rect::new(r.x + 140.0, r.y, r.w - 140.0, r.h), MUTED);
                }
                ui.wrapped("Two arrows in a row, like left then up, make a quarter.", &body(12.0), MUTED);
            });
        });
    }

    fn screens(&mut self, ui: &mut Ui, p: &mut Profile) {
        ui.columns(2, 2, |ui, n| {
            if n == 0 {
                self.picture(ui);
                return ui.card("corners", "Screen", |ui| {
                    ui.wrapped("Move the pointer into a corner to do something.", &body(12.0), MUTED);
                    let jobs: Vec<String> = HotCorner::LABELS.iter().map(|l| l.to_string()).collect();
                    for (place, job) in ["Top left", "Top right", "Bottom left", "Bottom right"].into_iter().zip(&mut p.system.hot_corners) {
                        let mut at = job.index();
                        if ui.combo(place, &jobs, &mut at, false) {
                            *job = HotCorner::ALL[at];
                        }
                    }
                    ui.slider("Round the screen itself", &mut p.system.screen_corners, 0.0, 48.0, 1.0, "px");
                });
            }
            ui.card("glance", "Pop-ups", |ui| {
                ui.wrapped("Small notes in the style of your setup, in place of the grey one Windows shows for the volume.", &body(12.0), MUTED);
                choose!(ui, "", GlancePlace, p.glance.place);
                if p.glance.place != GlancePlace::Off {
                    ui.toggle("Volume keys", &mut p.glance.volume);
                    ui.toggle("A new song", &mut p.glance.songs);
                    ui.toggle("A finished timer", &mut p.glance.timers);
                    if win::sensors::battery().is_some() {
                        ui.toggle("Plugging in the charger", &mut p.glance.charging);
                        ui.toggle("A low battery", &mut p.glance.battery);
                    }
                }
            });
        });
    }

    fn computer(&mut self, ui: &mut Ui) {
        ui.columns(2, 4 + win::update::possible() as usize, |ui, n| match n {
            0 => ui.card("pc", "", |ui| {
                let before = self.state.clone();
                ui.toggle("Start with Windows", &mut self.state.autostart);
                ui.toggle("Step aside for games and full screen", &mut self.state.game_mode);
                ui.toggle("Move less in battery saver", &mut self.state.save_battery);
                ui.toggle("Follow the Windows animation setting", &mut self.state.like_windows);
                ui.toggle("Show advanced settings", &mut self.state.advanced);
                if self.state != before {
                    if self.state.autostart != before.autostart {
                        win::registry::switch_autostart(self.state.autostart);
                    }
                    self.save_at = Some(Instant::now());
                }
            }),
            1 => ui.card("size", "", |ui| {
                let sizes = crate::win::monitor::SIZES;
                let mut at = sizes.iter().position(|s| *s == self.state.size).unwrap_or(2);
                let names = sizes.map(|s| format!("{s}%"));
                if ui.segmented("Size of everything", &names.each_ref().map(String::as_str), &mut at) {
                    self.state.size = sizes[at];
                    self.todo.push(Todo::Resize);
                }
                note(ui, "Bars, docks, widgets, pop-ups and the launcher, in every setup.");
            }),
            2 => ui.card("memory", "Memory", |ui| {
                let r = ui.slot(38.0);
                let big = self.memory.map_or(tr("Off").to_string(), |m| format!("{m:.1} MB"));
                ui.write(&big, &digits(28.0), r.x, r.y, INK);
                note(ui, if self.running { "Private memory of the desktop and its guard, measured now. This window uses its own while it is open." } else { "Turn your setup on to see what it uses." });
            }),
            3 => ui.card("language", "Language", |ui| {
                let names: Vec<String> = std::iter::once("Same as Windows").chain(lang::ALL.iter().map(|l| l.2)).map(String::from).collect();
                let mut at = lang::ALL.iter().position(|l| l.0 == self.state.language).map_or(0, |i| i + 1);
                if ui.combo("Luxury UI speaks", &names, &mut at, false) {
                    self.state.language = if at == 0 { String::new() } else { lang::ALL[at - 1].0.into() };
                    if lang::choose(&self.state.language) {
                        self.feeds.reread_specs();
                        self.language_changed();
                    }
                    self.todo.push(Todo::Standby(false));
                }
                note(ui, "The words you type for a sum, a timer or a reminder stay in English.");
            }),
            _ => ui.card("updates", "Updates", |ui| self.updates(ui)),
        });
    }

    fn updates(&mut self, ui: &mut Ui) {
        let before = self.state.updates;
        ui.toggle("Update by itself", &mut self.state.updates);
        if self.state.updates != before {
            self.save_at = Some(Instant::now());
        }
        note(ui, "Looks for a new version once a day. It goes in when Luxury UI starts, or while nobody uses the PC.");
        let words = match &self.feeds.update {
            _ if self.looking => "Looking for a new version".to_string(),
            Some(Status::Ready(v)) if win::update::failed() => fill("Version {} could not be put in place. Try again, or download it from luxury-ui.com.", &[v]),
            Some(Status::Ready(v)) => fill("Version {} is ready.", &[v]),
            Some(Status::Newest) => "You have the newest version.".into(),
            Some(Status::Offline) => "luxury-ui.com could not be reached. Try again later.".into(),
            Some(Status::Refused) => "The download was not right, so it was not used. Nothing changed.".into(),
            None => fill("You have version {}.", &[env!("CARGO_PKG_VERSION")]),
        };
        ui.wrapped(&words, &body(12.5), INK);
        let ready = matches!(self.feeds.update, Some(Status::Ready(_)));
        if ready && ui.button("\u{E777}", "Update now", Tone::Primary) {
            self.todo.push(Todo::Update);
        } else if !ready && !self.looking && ui.button("\u{E72C}", "Look now", Tone::Plain) {
            self.todo.push(Todo::Look);
        }
    }

    fn standby(&mut self, ui: &mut Ui) {
        both(ui, 460.0, |ui, side| {
            if side {
                return self.picture(ui);
            }
            ui.card("standby", "", |ui| {
                ui.wrapped("Fills the screen with one big clock, your music and the weather when nobody uses the PC. Move the mouse or press a key to come back.", &body(12.5), MUTED);
                let before = self.state.standby;
                let times = [0, 2, 5, 10, 20, 30];
                let mut at = times.iter().position(|t| *t == self.state.standby.after).unwrap_or(0);
                let names: Vec<String> = times.iter().map(|t| if *t == 0 { "Only when I ask".into() } else { fill("After {} minutes", &[&t.to_string()]) }).collect();
                if ui.combo("Shows up", &names, &mut at, false) {
                    self.state.standby.after = times[at];
                }
                choose!(ui, "Clock face", Face, self.state.standby.face);
                if self.profile.surfaces.iter().flat_map(|s| &s.modules).any(|m| m.kind == "agenda") {
                    let mut next = !self.state.standby.discreet;
                    ui.toggle("Show the next appointment", &mut next);
                    self.state.standby.discreet = !next;
                }
                if self.state.standby != before {
                    self.todo.push(Todo::Standby(false));
                }
                if self.running && ui.button("\u{E823}", "Show it now", Tone::Plain) {
                    self.todo.push(Todo::Standby(true));
                }
                if self.state.standby.after > 0 {
                    note(ui, "It waits while a video plays or an app fills the screen.");
                }
            });
        });
    }

    fn share(&mut self, ui: &mut Ui, p: &mut Profile) {
        both(ui, 420.0, |ui, side| {
            if !side {
                self.picture(ui);
                if ui.button("\u{E72D}", "Make a picture card", Tone::Primary) {
                    self.dialog = Some(Dialog::Card);
                }
                return;
            }
            ui.card("by", "", |ui| {
                ui.field("Made by", &mut p.author, "Your name", 60);
                ui.field("In a few words", &mut p.tagline, "What makes it yours", 140);
            });
            ui.card("codes", "", |ui| {
                match ui.buttons(&[("\u{E8C8}", "Copy code", Tone::Plain), ("\u{E77F}", "Paste code", Tone::Plain)]) {
                    Some(0) => self.todo.push(Todo::CopyCode),
                    Some(1) => self.ask_for_code(),
                    _ => {}
                }
                match ui.buttons(&[("\u{E74E}", "Save file", Tone::Plain), ("\u{E8E5}", "Open file", Tone::Plain)]) {
                    Some(0) => self.todo.push(Todo::Export),
                    Some(1) => self.todo.push(Todo::Import),
                    _ => {}
                }
                note(ui, "Codes and files never include your apps, city, notes, lists or photo widgets. A file does carry your wallpaper picture, without its place and date. Text you typed into a part and the code of your own widgets do go along.");
            });
        });
    }

    fn mixing(&mut self, ui: &mut Ui, p: &mut Profile) {
        let others: Vec<Profile> = self.all.iter().filter(|q| q.id != p.id).chain(&self.presets).cloned().collect();
        self.mix.0 = self.mix.0.min(others.len().saturating_sub(1));
        both(ui, 420.0, |ui, side| {
            if !side {
                if let Some(q) = others.get(self.mix.0) {
                    let r = Rect::new(ui.x, ui.y, ui.w, ui.w * 0.5625);
                    self.thumb(ui, &Profile { id: "big-mix".into(), ..q.clone() }, r);
                    ui.c.stroke(r, 10.0, 1.0, INK.with_alpha(0.14));
                    ui.y += r.h + 12.0;
                }
                return;
            }
            ui.card("mix", "Mix in parts of another setup", |ui| {
                let names: Vec<String> = others.iter().map(|q| plain(&q.name)).collect();
                ui.combo_as("mix", "", &names, &mut self.mix.0, false);
                for (i, l) in ["Colours and style", "Bars, docks and widgets", "Wallpaper", "Window settings"].iter().enumerate() {
                    ui.toggle(l, &mut self.mix.1[i]);
                }
                if ui.button("\u{E8B1}", "Mix in", Tone::Primary)
                    && let Some(from) = others.get(self.mix.0)
                {
                    let [look, layout, wallpaper, windows] = self.mix.1;
                    store::take(p, from, Parts { look, layout, wallpaper, windows });
                    self.say(fill("Mixed in {}. Undo brings the old one back", &[&from.name]));
                }
            });
            if self.seelen.is_some() {
                ui.card("seelen", "Coming from Seelen UI?", |ui| {
                    note(ui, "Copies your bar, dock, pinned apps, colours and wallpaper into a new setup. Seelen UI itself is not changed.");
                    if ui.button("\u{E896}", "Copy my Seelen setup", Tone::Plain) {
                        self.todo.push(Todo::Seelen);
                    }
                });
            }
        });
    }

    fn backup(&mut self, ui: &mut Ui) {
        ui.columns(2, 2, |ui, n| {
            if n == 0 {
                return ui.card("backup", "Everything in one file", |ui| {
                    ui.wrapped("One file with all your setups, apps, notes, scenes, shortcuts and own words. Good before a new PC. Your own pictures and text files are not in it.", &body(12.5), MUTED);
                    match ui.buttons(&[("\u{E74E}", "Save a backup", Tone::Primary), ("\u{E7A7}", "Bring back", Tone::Plain)]) {
                        Some(0) => self.todo.push(Todo::Backup),
                        Some(1) => self.todo.push(Todo::BringBack),
                        _ => {}
                    }
                });
            }
            ui.card("folder", "On this PC", |ui| match ui.buttons(&[("\u{E8B7}", "Open its folder", Tone::Plain), ("\u{E72C}", "Refresh apps", Tone::Plain)]) {
                Some(0) => self.todo.push(Todo::OpenLogs),
                Some(1) => self.todo.push(Todo::ReloadApps),
                _ => {}
            });
        });
    }

    fn help(&mut self, ui: &mut Ui) {
        ui.columns(2, 2, |ui, n| {
            if n == 0 {
                return ui.card("help", "Help", |ui| {
                    match ui.buttons(&[("\u{E897}", "Show the guide", Tone::Plain), ("\u{E789}", "What is new", Tone::Plain)]) {
                        Some(0) => self.dialog = Some(Dialog::Guide(Default::default())),
                        Some(1) => self.dialog = Some(Dialog::News),
                        _ => {}
                    }
                    match ui.buttons(&[("\u{E765}", "Keyboard shortcuts", Tone::Plain), ("\u{EBE8}", "Copy a report", Tone::Plain)]) {
                        Some(0) => self.dialog = Some(Dialog::Keys),
                        Some(1) => self.todo.push(Todo::Report),
                        _ => {}
                    }
                    note(ui, "For telling us about a bug. It holds your version, Windows, screens, the kinds of parts you use and the last lines of the log, without names, files or addresses. Nothing is sent.");
                    note(ui, concat!("Luxury UI ", env!("CARGO_PKG_VERSION")));
                });
            }
            ui.card("safety", "Safety", |ui| {
                ui.wrapped(&fill("{} stops Luxury UI and puts Windows back if anything ever looks wrong. System files are never touched.", &[PANIC_KEYS]), &body(12.5), MUTED);
                if ui.button("\u{E7A7}", "Restore Windows now", Tone::Danger) {
                    self.dialog = Some(Dialog::Restore);
                }
                if ui.button("\u{E90F}", "Fix the Start menu", Tone::Plain) {
                    self.todo.push(Todo::FixStart);
                }
                note(ui, "Use this when the Windows key or the Start button does nothing. Your apps stay open.");
            });
        });
    }

    pub(super) fn chosen(&self, p: &Profile) -> Option<(usize, Option<usize>)> {
        let id = self.sel.surface.as_ref()?;
        let i = p.surfaces.iter().position(|s| s.id == *id)?;
        let s = &p.surfaces[i];
        let named = self.sel.module.as_ref().and_then(|m| s.modules.iter().position(|x| x.id == *m));
        Some((i, named.or((!s.is_edge() && s.modules.len() == 1 && !self.inside).then_some(0))))
    }

    pub(super) fn side(&mut self, ui: &mut Ui, p: &mut Profile) {
        match (self.page, self.chosen(p)) {
            (_, None) => self.nothing(ui, p),
            (Page::Place, Some((i, _))) => self.place(ui, p, i),
            (Page::Own, Some((i, _))) => self.own_style(ui, p, i),
            (_, Some((i, Some(n)))) => self.module(ui, p, i, n),
            (_, Some((i, None))) => self.surface(ui, p, i),
        }
    }

    fn nothing(&mut self, ui: &mut Ui, p: &mut Profile) {
        self.health(ui);
        let list = [
            ("\u{E8B0}", "Click it", "Its choices open right here"),
            ("\u{E7C2}", "Drag it", "It snaps into line by itself"),
            ("\u{E740}", "Pull a corner", "Makes it bigger or smaller"),
        ];
        ui.card("how", "", |ui| {
            let a = ui.k.accent;
            for (glyph, name, about) in list {
                let r = ui.slot(38.0);
                ui.glyph(glyph, 16.0, Rect::new(r.x, r.y, 26.0, r.h), a);
                ui.line(name, &strong(13.0), Rect::new(r.x + 40.0, r.y, r.w - 40.0, 19.0), INK);
                ui.line(about, &body(12.0), Rect::new(r.x + 40.0, r.y + 18.0, r.w - 40.0, 18.0), MUTED);
            }
        });
        ui.card("add", "Add", |ui| {
            match ui.buttons(&[("", "Bar", Tone::Plain), ("", "Dock", Tone::Plain), ("", "Widget", Tone::Plain)]) {
                Some(0) => self.add_bar(p),
                Some(1) => self.add_dock(p),
                Some(_) => self.open_tab(2),
                None => {}
            }
            if ui.button("\u{E77F}", "Paste code", Tone::Plain) {
                self.ask_for_code();
            }
        });
        if self.monitors.len() > 1 {
            ui.card("screen", "", |ui| {
                let names: Vec<String> = self.monitors.iter().map(|m| if m.primary { fill("{} (main)", &[&m.name()]) } else { m.name() }).collect();
                let mut v = self.monitor;
                if ui.combo("Screen", &names, &mut v, false) {
                    self.monitor = v;
                    self.stage.stale = true;
                    ui.k.again = true;
                }
            });
        }
    }

    pub(super) fn add_bar(&mut self, p: &mut Profile) {
        let mut clock = Module::new("clock");
        clock.zone = Align::Center;
        let s = Surface { id: new_id(), monitor: self.target(), modules: vec![clock], ..Default::default() };
        self.sel = Selection { surface: Some(s.id.clone()), module: None };
        p.surfaces.push(s);
    }

    pub(super) fn add_dock(&mut self, p: &mut Profile) {
        let mut apps = Module::new("apps");
        apps.zone = Align::Center;
        apps.set("icon", 38);
        let s = Surface { id: new_id(), monitor: self.target(), name: "Dock".into(), kind: Kind::Dock, edge: Edge::Bottom, length: Length::Fit, thickness: 62.0, edge_gap: 12.0, modules: vec![apps], ..Default::default() };
        self.sel = Selection { surface: Some(s.id.clone()), module: None };
        p.surfaces.push(s);
    }

    fn surface(&mut self, ui: &mut Ui, p: &mut Profile, i: usize) {
        self.health(ui);
        let edge = p.surfaces[i].is_edge();
        if edge {
            ui.card("side-of", "", |ui| {
                let s = &mut p.surfaces[i];
                choose!(ui, "Side of the screen", Edge, s.edge);
                ui.slider("Thickness", &mut s.thickness, 24.0, 160.0, 1.0, "px");
            });
        }
        ui.heading("Inside");
        let count = p.surfaces[i].modules.len();
        if count == 0 {
            ui.wrapped("Empty. Add a part to it.", &body(12.5), MUTED);
        }
        let mut swap = None;
        for n in 0..count {
            let m = &p.surfaces[i].modules[n];
            let Some(d) = catalog::find(&m.kind) else { continue };
            let (id, on) = (m.id.clone(), m.enabled);
            let (hit, r) = self.row(ui, key_of(&("module", &id)), d.icon, d.name, !on);
            if hit {
                self.sel.module = Some(id.clone());
                ui.k.again = true;
            }
            let spot = |k: f32| Rect::new(r.right() - 4.0 - 30.0 * k, r.y + 3.0, 28.0, 30.0);
            let small = |ui: &mut Ui, what: &str, k: f32, icon: &str, tip: &str| {
                let one = key_of(&(what, &id));
                let hit = ui.button_at(one, spot(k), icon, "", Tone::Quiet);
                ui.tip(one, spot(k), tip);
                hit
            };
            if n > 0 && small(ui, "up", 3.0, "\u{E70E}", "Move up") {
                swap = Some((n, n - 1));
            }
            if n + 1 < count && small(ui, "down", 2.0, "\u{E70D}", "Move down") {
                swap = Some((n, n + 1));
            }
            if small(ui, "see", 1.0, if on { "\u{E7B3}" } else { "\u{ED1A}" }, if on { "Hide" } else { "Show" }) {
                p.surfaces[i].modules[n].enabled = !on;
            }
        }
        if let Some((a, b)) = swap {
            let list = &mut p.surfaces[i].modules;
            let zone = list[b].zone;
            if list[a].zone != zone {
                list[a].zone = zone;
            } else {
                list.swap(a, b);
            }
        }
        ui.gap(6.0);
        let look = p.theme.clone();
        let small = tidy::too_small(&p.surfaces[i], &look, &self.feeds);
        let some = [("\u{E710}", "Add a part", Tone::Primary), ("\u{E9A6}", "Fit to content", if small { Tone::Primary } else { Tone::Plain })];
        match ui.buttons(&some[..if edge { 1 } else { 2 }]) {
            Some(0) => {
                self.sel.module = None;
                self.open_tab(2);
                (self.inside, self.group) = (true, ALL);
                self.sel.surface = Some(p.surfaces[i].id.clone());
                ui.k.again = true;
            }
            Some(_) => {
                tidy::fit(&mut p.surfaces[i], &look, &self.feeds, true);
            }
            None => {}
        }
    }

    fn place(&mut self, ui: &mut Ui, p: &mut Profile, i: usize) {
        let edge = p.surfaces[i].is_edge();
        ui.card("name", "", |ui| {
            let s = &mut p.surfaces[i];
            ui.field("", &mut s.name, "Name", 60);
            ui.toggle("Show", &mut s.enabled);
            if self.monitors.len() > 1 {
                let all: Vec<(String, String)> = [("primary".to_string(), "Main screen".to_string()), ("all".into(), "Every screen".into())]
                    .into_iter()
                    .chain(self.monitors.iter().map(|m| (m.device.clone(), plain(&m.name()))))
                    .collect();
                let names: Vec<String> = all.iter().map(|a| a.1.clone()).collect();
                let mut at = all.iter().position(|a| a.0 == s.monitor).unwrap_or(0);
                if ui.combo("Screen", &names, &mut at, false) {
                    s.monitor = all[at].0.clone();
                }
            }
        });
        ui.card("place", "", |ui| {
            let s = &mut p.surfaces[i];
            if edge {
                let words: &[&str] = if s.vertical() { &["Full height", "Fit content"] } else { Length::LABELS };
                let mut n = s.length.index();
                if ui.segmented("Length", words, &mut n) {
                    s.length = Length::ALL[n];
                }
                if s.length == Length::Fit {
                    choose!(ui, "Sits at", Align, s.align);
                }
                ui.slider("Gap to the edge", &mut s.edge_gap, 0.0, 80.0, 1.0, "px");
                if s.length == Length::Fill || s.align != Align::Center {
                    ui.slider("Gap at the ends", &mut s.side_gap, 0.0, 800.0, 1.0, "px");
                }
                ui.toggle("Hide until pointed at", &mut s.auto_hide);
                if !s.auto_hide {
                    ui.toggle("Hide when a window covers it", &mut s.dodge);
                }
                if !s.auto_hide && !s.dodge {
                    ui.toggle("Keep windows clear of it", &mut s.reserve);
                }
                return;
            }
            ui.slider("Width", &mut s.width, 40.0, 1600.0, 1.0, "px");
            ui.slider("Height", &mut s.height, 30.0, 1200.0, 1.0, "px");
            match ui.buttons(&[("\u{E8E3}", "Centre across", Tone::Plain), ("\u{E8E3}", "Centre down", Tone::Plain)]) {
                Some(0) => (s.anchor_x, s.offset_x) = (Align::Center, 0.0),
                Some(1) => (s.anchor_y, s.offset_y) = (Align::Center, 0.0),
                _ => {}
            }
            ui.toggle("Stay above windows", &mut s.above);
            if self.state.advanced {
                choose!(ui, "Sticks to, across", Align, s.anchor_x);
                choose!(ui, "Sticks to, down", Align, s.anchor_y);
                ui.slider("Distance across", &mut s.offset_x, -2000.0, 2000.0, 1.0, "px");
                ui.slider("Distance down", &mut s.offset_y, -2000.0, 2000.0, 1.0, "px");
            }
        });
    }

    fn own_style(&mut self, ui: &mut Ui, p: &mut Profile, i: usize) {
        let (edge, theme) = (p.surfaces[i].is_edge(), p.theme.clone());
        ui.card("own-1", "", |ui| {
            let whole = &mut p.surfaces[i];
            if !edge {
                ui.toggle("Its name in the border", &mut whole.framed);
                return;
            }
            ui.toggle("No background", &mut whole.clear);
            if !whole.clear {
                ui.toggle("A bubble behind each part", &mut whole.bubbles);
            }
            if !whole.clear || whole.paints != Paints::Off {
                choose!(ui, "A colour for each part", Paints, whole.paints);
            }
            if !whole.clear && !whole.bubbles {
                ui.toggle("A tile behind each icon", &mut whole.tiles);
            }
        });
        let s = &mut p.surfaces[i].style;
        let r = s.resolve(&theme);
        ui.card("own-2", "", |ui| {
            own_value(&mut s.surface, r.surface, |v| {
                ui.color("Background", v, false);
            });
            own_value(&mut s.accent, r.accent, |v| {
                ui.color("Accent", v, false);
            });
            own_value(&mut s.text, r.text, |v| {
                ui.color("Text", v, false);
            });
            own_value(&mut s.opacity, r.opacity, |v| {
                ui.slider("Opacity", v, 0.0, 1.0, 0.01, "%");
            });
            own_value(&mut s.radius, r.radius, |v| {
                ui.slider("Corners", v, 0.0, 80.0, 1.0, "px");
            });
            own_value(&mut s.border_width, r.border_width, |v| {
                ui.slider("Outline", v, 0.0, 6.0, 0.5, "px");
            });
        });
        self.fold(ui, "More settings", |_, ui| {
            own_value(&mut s.blur, r.blur, |v| choose!(ui, "Glass", Blur, *v));
            own_value(&mut s.shadow, r.shadow, |v| {
                ui.slider("Shadow", v, 0.0, 1.0, 0.01, "%");
            });
            own_value(&mut s.font_size, r.font_size, |v| {
                ui.slider("Text size", v, 9.0, 28.0, 0.5, "px");
            });
            own_value(&mut s.padding, r.padding, |v| {
                ui.slider("Inner space", v, 0.0, 60.0, 1.0, "px");
            });
            own_value(&mut s.gap, r.gap, |v| {
                ui.slider("Space between items", v, 0.0, 60.0, 1.0, "px");
            });
        });
        if *s != Style::default() && ui.button("\u{E7A7}", "Follow the main look again", Tone::Plain) {
            *s = Style::default();
        }
    }

    fn module(&mut self, ui: &mut Ui, p: &mut Profile, i: usize, n: usize) {
        let surface = p.surfaces[i].id.clone();
        let Some(d) = catalog::find(&p.surfaces[i].modules[n].kind) else { return };
        let full = self.page == Page::Full;
        if !full {
            self.health(ui);
            self.designs(ui, p, i, n);
        }
        let vertical = p.surfaces[i].vertical();
        let widget = !p.surfaces[i].is_edge();
        let deep = p.surfaces[i].may_go_behind() && crate::gfx::depth::has_front(&p.wallpaper);
        let before = p.surfaces[i].modules[n].clone();
        let list = d.settings.iter().filter(|s| (s.key != "depth" || deep) && !matches!(s.input, catalog::Input::Hidden));
        let (first, rest): (Vec<_>, Vec<_>) = list.partition(|s| !s.advanced && designs::first(s.key));
        let (first, rest) = if full || first.is_empty() || rest.len() < 3 { ([first, rest].concat(), Vec::new()) } else { (first, rest) };
        ui.card(d.kind, "", |ui| {
            for s in &first {
                self.setting(ui, &mut p.surfaces[i].modules[n], s, &surface);
            }
            let m = &mut p.surfaces[i].modules[n];
            let words: &[&str] = if !widget && vertical { &["Top", "Centre", "Bottom"] } else { &["Left", "Centre", "Right"] };
            let mut z = m.zone.index();
            if ui.segmented("Position", words, &mut z) {
                m.zone = Align::ALL[z];
            }
        });
        if !rest.is_empty() {
            self.link(ui, "More settings", Page::Full);
        }
        if widget && before != p.surfaces[i].modules[n] && !ui.k.typing() {
            let look = p.theme.clone();
            tidy::fit(&mut p.surfaces[i], &look, &self.feeds, false);
        }
        self.notes(ui, &p.surfaces[i].modules[n]);
        if (!widget || p.surfaces[i].modules.len() > 1) && ui.button("\u{E74D}", "Take it out", Tone::Danger) {
            p.surfaces[i].modules.remove(n);
            self.sel.module = None;
            self.say(REMOVED);
        }
    }

    fn notes(&mut self, ui: &mut Ui, m: &Module) {
        match m.kind.as_str() {
            "weather" | "sun" => note(ui, "Weather comes from Open-Meteo. Only the city you type is sent."),
            "news" => {
                for link in crate::headlines::links(m) {
                    let words = match self.feeds.papers.get(&link) {
                        Some(p) if p.known => fill("Connected to {}.", &[if p.name.is_empty() { &link } else { &p.name }]),
                        Some(p) if p.lost > 0 => fill("No news feed was found at {}. Try the address of its RSS feed.", &[&link]),
                        _ => "Looking for the news feed\u{2026}".to_string(),
                    };
                    ui.wrapped(&words, &body(12.5), MUTED);
                }
                note(ui, "Most news sites and blogs have a feed. It is read every half hour, straight from the site. Click a headline to open it.");
            }
            "agenda" => {
                for link in crate::agenda::links(m) {
                    let words = match self.feeds.agendas.get(&link) {
                        Some(a) if a.known => fill("Connected. Events in the next six weeks: {}.", &[&a.events.len().to_string()]),
                        Some(a) if a.lost > 0 => "No calendar was found there. Check the link.".into(),
                        _ => "Looking for the calendar\u{2026}".to_string(),
                    };
                    ui.wrapped(&words, &body(12.5), MUTED);
                }
                note(ui, "Google: Settings, your calendar, Secret address in iCal format. Outlook: Settings, Shared calendars, Publish, ICS. Apple: share the calendar as a public one.");
                note(ui, "It is only read, and goes straight from your PC to your calendar. Keep the link to yourself. It is left out when you share a setup.");
            }
            "custom" => note(ui, "The part updates by itself when the file changes, so any script can feed it. # big, > quiet, * accent, --- line, bar 60 Name, chart 1 4 2 8."),
            "visualizer" => note(ui, "Listens to what your speakers play. Nothing is recorded."),
            _ => {}
        }
    }

    pub(super) fn has_part(p: &Profile, d: &Def) -> bool {
        p.surfaces.iter().filter(|s| !d.in_widgets || !s.is_edge()).flat_map(|s| &s.modules).any(|m| m.kind == d.kind)
    }

    fn take_part(&mut self, p: &mut Profile, d: &Def) {
        let found = p.surfaces.iter().rposition(|s| (!d.in_widgets || !s.is_edge()) && s.modules.iter().any(|m| m.kind == d.kind));
        let Some(i) = found else { return };
        let s = &mut p.surfaces[i];
        if let Some(n) = s.modules.iter().rposition(|m| m.kind == d.kind) {
            s.modules.remove(n);
        }
        if s.modules.is_empty() && !s.is_edge() {
            p.surfaces.remove(i);
        }
        self.say(REMOVED);
    }

    pub(super) fn click_part(&mut self, p: &mut Profile, kind: &str) {
        if let Some((s, _)) = crate::ready::all().into_iter().find(|r| r.0.id == kind) {
            if let Some(i) = p.surfaces.iter().rposition(|x| x.name == s.name && !x.is_edge()) {
                p.surfaces.remove(i);
                return self.say(REMOVED);
            }
            return self.add_module(p, kind, None);
        }
        let Some(d) = catalog::find(kind) else { return };
        if self.inside {
            self.add_module(p, kind, None);
            self.inside = false;
            return self.page = Page::Change;
        }
        if Self::has_part(p, d) {
            return self.take_part(p, d);
        }
        let before = p.surfaces.iter().map(|s| s.modules.len()).sum::<usize>();
        self.sel = Selection { surface: None, module: None };
        self.add_module(p, kind, None);
        self.sel = Selection { surface: None, module: None };
        if p.surfaces.iter().map(|s| s.modules.len()).sum::<usize>() > before {
            self.say(fill("{} added. Undo takes it away again", &[own(d.name)]));
        }
    }

    fn grab(&mut self, ui: &mut Ui, p: &mut Profile, id: u64, b: Rect, kind: &str) {
        ui.press(id, b);
        if ui.i.down && ui.k.active == id {
            self.carry = Some((kind.into(), (ui.i.x, ui.i.y)));
        }
        if ui.k.ring && ui.k.focus == id && ui.i.key == Some(VK_RETURN.0) {
            self.click_part(p, kind);
        }
    }

    pub(super) fn parts(&mut self, ui: &mut Ui, p: &mut Profile) {
        if self.group == READY && !self.inside {
            return self.ready_made(ui, p);
        }
        let edge = self.sel.surface.as_ref().filter(|_| self.inside).and_then(|id| p.surfaces.iter().find(|s| s.id == *id)).map(|s| s.is_edge());
        let words = self.finds[1].clone();
        let group = if words.is_empty() { self.group } else { ALL };
        let fits = |d: &Def| edge.is_none_or(|e| if e { d.in_bars } else { d.in_widgets });
        let mine = |d: &Def| match group {
            POPULAR => LIKED.contains(&d.kind),
            g => GROUPS.get(g.wrapping_sub(1)).is_none_or(|g| g.1.contains(&d.kind)),
        };
        let mut list: Vec<&'static Def> = catalog::ALL.iter().filter(|d| fits(d) && mine(d) && matches_words(&format!("{} {} {} {} {}", d.name, d.about, d.kind, tr(d.name), tr(d.about)), &words)).collect();
        if group == POPULAR {
            list.sort_by_key(|d| LIKED.iter().position(|k| *k == d.kind));
        }
        if list.is_empty() {
            return ui.wrapped("Nothing matches. Try another word", &body(13.0), MUTED);
        }
        if group == ALL {
            let cells = ui.cells(list.len(), 196.0, |_| 50.0);
            for (d, b) in list.into_iter().zip(cells) {
                let id = key_of(&("part", d.kind));
                self.grab(ui, p, id, b, d.kind);
                let (on, a) = (!self.inside && Self::has_part(p, d), ui.k.accent);
                ui.c.fill(b, 12.0, INK.with_alpha(0.06 + 0.06 * ui.heat(id)));
                if on {
                    ui.c.stroke(b, 12.0, 2.0, a);
                }
                ui.ring(id, b, 12.0);
                ui.glyph(d.icon, 16.0, Rect::new(b.x + 10.0, b.y, 28.0, b.h), a);
                ui.line(d.name, &body(13.0), Rect::new(b.x + 46.0, b.y, b.w - 54.0, b.h), INK);
                ui.tip(id, b, d.about);
            }
            return;
        }
        let cells = ui.cells(list.len(), 188.0, |w| w * 0.66 + 26.0);
        for (d, b) in list.into_iter().zip(cells) {
            let id = key_of(&("part", d.kind));
            self.grab(ui, p, id, b, d.kind);
            if !ui.sees(b) {
                continue;
            }
            let pic = Rect { h: b.h - 26.0, ..b };
            let on = Self::has_part(p, d);
            if d.in_widgets {
                let name = format!("part-{}", d.kind);
                if self.thumbs.get(&name).is_none_or(|t| t.0.theme != p.theme || t.0.wallpaper != p.wallpaper) {
                    let mut m = Module { id: "part".into(), ..Module::new(d.kind) };
                    own_examples(&mut m);
                    roomy(&mut m);
                    let mut s = Surface { id: name.clone(), kind: Kind::Widget, width: d.size.0, height: d.size.1, anchor_x: Align::Center, anchor_y: Align::Center, offset_x: 0.0, offset_y: 0.0, modules: vec![m], ..Default::default() };
                    tidy::fit(&mut s, &p.theme, &self.feeds, false);
                    let q = Profile { id: name.clone(), theme: p.theme.clone(), wallpaper: p.wallpaper.clone(), surfaces: vec![s], ..Default::default() };
                    self.thumb(ui, &q, pic);
                } else if let Some((_, i)) = self.thumbs.get(&name) {
                    ui.c.image(i, pic, 10.0, 1.0, true);
                }
            } else {
                let a = ui.k.accent;
                ui.c.fill(pic, 10.0, INK.with_alpha(0.07));
                ui.glyph(d.icon, 30.0, pic, a);
            }
            picked(ui, id, pic, on);
            if on {
                tick(ui, pic);
            }
            ui.middle(d.name, &if on { strong(12.5) } else { body(12.5) }, Rect::new(b.x, pic.bottom() + 6.0, b.w, 18.0), INK);
            ui.tip(id, pic, d.about);
        }
    }

    fn ready_made(&mut self, ui: &mut Ui, p: &mut Profile) {
        let words = self.finds[1].clone();
        let list: Vec<_> = crate::ready::all().into_iter().filter(|(s, about)| matches_words(&format!("{} {about}", s.name), &words)).collect();
        let cells = ui.cells(list.len(), 188.0, |w| w * 0.8 + 44.0);
        for ((s, about), b) in list.into_iter().zip(cells) {
            let (id, kind, name) = (key_of(&s.id), s.id.clone(), s.name.clone());
            self.grab(ui, p, id, b, &kind);
            if !ui.sees(b) {
                continue;
            }
            let pic = Rect { h: b.h - 44.0, ..b };
            let on = p.surfaces.iter().any(|x| x.name == name && !x.is_edge());
            let q = Profile { id: kind, theme: p.theme.clone(), wallpaper: p.wallpaper.clone(), surfaces: vec![s], ..Default::default() };
            self.thumb(ui, &q, pic);
            picked(ui, id, pic, on);
            if on {
                tick(ui, pic);
            }
            ui.middle(&name, &strong(13.0), Rect::new(b.x, pic.bottom() + 5.0, b.w, 18.0), INK);
            ui.middle(about, &body(11.5), Rect::new(b.x, pic.bottom() + 23.0, b.w, 16.0), MUTED);
        }
    }
}

#[cfg(test)]
pub(super) fn said() -> Vec<&'static str> {
    TILES.iter().map(|t| t.1).collect()
}
