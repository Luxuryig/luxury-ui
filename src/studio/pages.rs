use super::*;
use crate::agenda;
use crate::catalog::{self, Def};
use crate::gfx::art;
use crate::guard::PANIC_KEYS;
use crate::lang::{self, tr};
use crate::script;
use crate::store::Parts;

fn labels(l: &[&str]) -> Vec<String> {
    l.iter().map(|s| s.to_string()).collect()
}

macro_rules! choose {
    ($ui:expr, $label:expr, $t:ty, $v:expr) => {{
        let mut i = $v.index();
        if $ui.segmented($label, <$t>::LABELS, &mut i) {
            $v = <$t>::ALL[i];
        }
    }};
}

fn font_combo(ui: &mut Ui, label: &str, fonts: &[String], v: &mut String) -> bool {
    let mut i = fonts.iter().position(|f| f == v).unwrap_or(usize::MAX);
    let missing = i == usize::MAX;
    let list = if missing { std::iter::once(v.clone()).chain(fonts.iter().cloned()).collect() } else { fonts.to_vec() };
    if missing {
        i = 0;
    }
    if ui.combo(label, &list, &mut i, true) {
        *v = list[i].clone();
        return true;
    }
    false
}

fn own<T: Clone + PartialEq>(slot: &mut Option<T>, theme: T, f: impl FnOnce(&mut T)) {
    let mut v = slot.clone().unwrap_or_else(|| theme.clone());
    let before = v.clone();
    f(&mut v);
    if v != before {
        *slot = Some(v);
    }
}

const NEWS: [(&str, &str, &str); 10] = [
    ("\u{E710}", "Make your own", "Five easy steps to a desktop that looks good"),
    ("\u{E8B9}", "Every wallpaper in six moods", "Autumn, moonlight, mist and more, each with matching colours"),
    ("\u{E8A9}", "Tidy up", "One click puts all widgets in line. New ones find a free place"),
    ("\u{E790}", "Fewer settings in the way", "One main colour, ready styles and layouts. Click the preview to change a thing"),
    ("\u{E753}", "Click the weather, a song or a graph", "The next days, a big cover you can seek in, or how your PC is doing"),
    ("\u{E70F}", "Right on the desktop", "Write on a note, move a widget with Alt, keep it above windows"),
    ("\u{E721}", "The launcher does more", "Files, money, reminders, your own words. Type ? for ideas"),
    ("\u{E7C4}", "The dock does more", "App groups, last files on a right-click, a mark when an app calls"),
    ("\u{E787}", "Your calendar, habits and news", "The agenda reminds you. Headlines come from sites you follow"),
    ("\u{E7FC}", "Games, clocks and graphs", "Your last Steam games with covers, new clocks, busiest apps"),
];

pub(super) const GROUPS: [(&str, &[&str]); 5] = [
    ("Time", &["clock", "calendar", "weather", "world", "clocks", "sun", "moon", "agenda", "news", "countdown", "dates", "timer", "progress", "greeting", "habits"]),
    ("Apps", &["apps", "launcher", "search", "title", "shortcut", "group", "folder", "bin", "desktops", "tile", "desk", "games"]),
    ("PC", &["quick", "volume", "network", "bluetooth", "devices", "watched", "battery", "monitor", "rings", "levels", "busy", "specs", "tray", "notifications", "power", "language", "awake"]),
    ("Music", &["media", "visualizer", "volume"]),
    ("Yours", &["user", "text", "note", "todo", "habits", "photo", "rates", "custom", "script", "separator", "spacer"]),
];
pub const READY: usize = GROUPS.len() + 1;
pub const ARRANGE: usize = GROUPS.len() + 2;

pub fn window_of(s: &Surface) -> (f32, Rect) {
    let k = (112.5 / s.height).clamp(0.52, 1.0);
    let wide = (s.width * k).clamp(140.0, 240.0);
    let k = k.min(wide / s.width);
    (wide, Rect::new(0.0, 0.0, wide / k, 112.5 / k))
}

const KEYS: [(&str, &str); 15] = [
    ("Ctrl+1 to 8", "Go to a page"),
    ("Ctrl+K", "Find a setting"),
    ("Ctrl+F", "Find a part or a setup"),
    ("Ctrl+Z, Ctrl+Y", "Undo, redo"),
    ("Ctrl+C, Ctrl+V", "Copy and paste a widget, bar or part"),
    ("Ctrl+D", "Duplicate what is picked"),
    ("Del", "Remove what is picked"),
    ("Arrows", "Move a widget by 1 px, with Shift by 10"),
    ("Alt while dragging", "Move freely, without snapping"),
    ("Alt and drag, on the desktop", "Move a widget without this window"),
    ("Tab, Enter", "Use everything without a mouse"),
    ("Esc", "One step back"),
    ("Ctrl+Enter, in the launcher", "As administrator, or show the folder"),
    ("Ctrl+1 to 9, in the launcher", "Open that result"),
    (PANIC_KEYS, "Turn everything off, anywhere"),
];

pub(super) fn clearer(t: &Theme) -> Option<(String, String)> {
    let back = [Color::hex(&t.surface), Color::hex(&t.surface_end)];
    let new = |c: &str, goal: f32| Some(Color::hex(c).clear_on(&back, goal)).filter(|n| t.opacity > 0.5 && n.to_hex() != Color::hex(c).to_hex());
    let (text, muted) = (new(&t.text, 4.5), new(&t.muted, 2.6));
    (text.is_some() || muted.is_some()).then(|| (text.map_or(t.text.clone(), Color::to_hex), muted.map_or(t.muted.clone(), Color::to_hex)))
}

pub(super) fn next_shape(seed: u32) -> u32 {
    seed.wrapping_mul(1_103_515_245).wrapping_add(12345) % 9973 + 1
}

pub(super) fn matches_words(text: &str, words: &str) -> bool {
    let text = text.to_lowercase();
    words.to_lowercase().split_whitespace().all(|w| text.contains(w))
}

impl Studio {
    pub(super) fn inspector(&mut self, ui: &mut Ui, p: &mut Profile) {
        match self.page {
            Page::Setups => self.setups(ui, p),
            Page::Look => self.look(ui, p),
            Page::Layout => self.layout(ui, p),
            Page::Wallpaper => self.wallpaper(ui, p),
            Page::Windows => self.windows(ui, p),
            Page::Launcher => {
                self.launcher(ui, p);
                self.words(ui);
                self.shortcuts(ui);
            }
            Page::Scenes => self.scenes(ui),
            Page::Computer => self.computer(ui),
            Page::Make => self.making(ui, p),
        }
    }

    pub(super) fn head(&self, ui: &mut Ui, t: &str, about: &str) {
        let (x, y, w) = (ui.x, ui.y, ui.w);
        ui.line(t, &title(20.0), Rect::new(x, y, w, 28.0), INK);
        ui.y += 32.0;
        if !about.is_empty() {
            ui.wrapped(about, &body(12.5), MUTED);
        }
        ui.gap(4.0);
    }

    fn setups(&mut self, ui: &mut Ui, p: &mut Profile) {
        self.head(ui, "This setup", "");
        self.health(ui);
        if self.made.is_some() {
            if ui.button("\u{E72A}", "Go on where you were", Tone::Primary) {
                self.go_to(Page::Make);
                ui.k.again = true;
            }
        } else if ui.button("\u{E710}", "Make your own", Tone::Plain) {
            self.todo.push(Todo::Begin);
        }
        ui.rule();
        ui.field("Made by", &mut p.author, "Your name", 60);
        ui.field("In a few words", &mut p.tagline, "What makes it yours", 140);
        ui.gap(4.0);
        match ui.buttons(&[("\u{E8C8}", "Duplicate", Tone::Plain), ("\u{E74D}", "Delete", Tone::Danger)]) {
            Some(0) => self.todo.push(Todo::Duplicate),
            Some(1) if self.all.len() > 1 => self.dialog = Some(Dialog::Delete(self.profile.id.clone())),
            Some(1) => self.toast = Some(("This is your only setup, so it stays".into(), Instant::now() + Duration::from_secs(3))),
            _ => {}
        }
        ui.rule();
        ui.heading("Share");
        if ui.button("\u{E72D}", "Make a picture card", Tone::Primary) {
            self.dialog = Some(Dialog::Card);
        }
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
        ui.wrapped("Codes and files never include your apps, city, notes, lists or photo widgets. A file does carry your wallpaper picture, without its place and date. Text you typed into a part and the code of your own widgets do go along.", &body(12.0), FAINT);
        if self.seelen.is_some() {
            ui.rule();
            ui.heading("Coming from Seelen UI?");
            ui.wrapped("Copies your bar, dock, pinned apps, colours and wallpaper into a new setup. Seelen UI itself is not changed.", &body(12.0), FAINT);
            if ui.button("\u{E896}", "Copy my Seelen setup", Tone::Plain) {
                self.todo.push(Todo::Seelen);
            }
        }
        ui.rule();
        ui.heading("Mix in parts of another setup");
        let others: Vec<Profile> = self.all.iter().filter(|q| q.id != p.id).chain(&self.presets).cloned().collect();
        let names: Vec<String> = others.iter().map(|q| plain(&q.name)).collect();
        self.mix.0 = self.mix.0.min(names.len().saturating_sub(1));
        ui.combo_as("mix", "", &names, &mut self.mix.0, false);
        for (i, l) in ["Colours and style", "Bars, docks and widgets", "Wallpaper", "Window settings"].iter().enumerate() {
            ui.toggle(l, &mut self.mix.1[i]);
        }
        if ui.button("\u{E8B1}", "Mix in", Tone::Plain)
            && let Some(from) = others.get(self.mix.0)
        {
            let [look, layout, wallpaper, windows] = self.mix.1;
            store::take(p, from, Parts { look, layout, wallpaper, windows });
            self.toast = Some((fill("Mixed in {}. Undo brings the old one back", &[&from.name]), Instant::now() + Duration::from_secs(4)));
        }
    }

    fn load_fonts(&mut self) {
        if self.fonts.is_empty() {
            self.fonts = text::families();
        }
    }

    fn look(&mut self, ui: &mut Ui, p: &mut Profile) {
        self.load_fonts();
        self.head(ui, "Look", "Applies to every bar, dock and widget that has no style of its own.");
        self.health(ui);
        self.main_colour(ui, p);
        if ui.toggle("Colours follow the wallpaper", &mut p.wallpaper.follow) && p.wallpaper.follow {
            self.todo.push(Todo::PickPreview);
        }
        ui.rule();
        self.shape(ui, p);
        ui.rule();
        ui.wrapped("Every single setting is in here, for when you want to go further.", &body(12.0), FAINT);
        self.fold(ui, "Colours", |_, ui| {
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
                ui.wrapped("While something plays, the desktop borrows its accent from the album art. Your own accent comes back after.", &body(12.0), FAINT);
            }
        });
        self.fold(ui, "Glass", |_, ui| {
            let t = &mut p.theme;
            let was = t.blur;
            choose!(ui, "", Blur, t.blur);
            if t.blur != was {
                match (was == Blur::Liquid, t.blur == Blur::Liquid) {
                    (false, true) if t.opacity > 0.4 => t.opacity = 0.18,
                    (true, false) if t.opacity < 0.4 => t.opacity = 0.86,
                    _ => {}
                }
            }
            if t.blur == Blur::Liquid {
                ui.slider("Frost", &mut t.frost, 0.0, 1.0, 0.01, "%");
            }
            if !t.blur.by_windows() {
                ui.slider("Shadow", &mut t.shadow, 0.0, 1.0, 0.01, "%");
            }
            if p.surfaces.iter().any(|s| s.is_edge()) {
                let mut clear = p.surfaces.iter().filter(|s| s.is_edge()).all(|s| s.clear);
                if ui.toggle("No background behind bars", &mut clear) {
                    p.surfaces.iter_mut().filter(|s| s.is_edge()).for_each(|s| s.clear = clear);
                }
            }
        });
        self.fold(ui, "Shape", |_, ui| {
            let t = &mut p.theme;
            ui.slider("Outline", &mut t.border_width, 0.0, 6.0, 0.5, "px");
            if t.border_width > 0.0 {
                ui.toggle("Outline uses the accent", &mut t.accent_border);
                if !t.accent_border {
                    ui.color("Outline colour", &mut t.border, true);
                }
            }
            ui.slider("Inner space", &mut t.padding, 0.0, 40.0, 1.0, "px");
            ui.slider("Space between items", &mut t.gap, 0.0, 40.0, 1.0, "px");
        });
        self.fold(ui, "Type", |s, ui| {
            font_combo(ui, "Text font", &s.fonts, &mut p.theme.font);
            font_combo(ui, "Number font", &s.fonts, &mut p.theme.number_font);
        });
        self.fold(ui, "Movement", |_, ui| {
            let t = &mut p.theme;
            choose!(ui, "When you point at something", Hover, t.hover);
            choose!(ui, "Animation", Motion, t.motion);
            if t.motion != Motion::None {
                ui.slider("Animation speed", &mut t.speed, 0.25, 3.0, 0.05, "\u{D7}");
            }
        });
        self.fold(ui, "Mac look", |s, ui| s.mac_look(ui, p));
    }

    fn mac_look(&mut self, ui: &mut Ui, p: &mut Profile) {
        let on = self.state.mac.contains_key(&p.id);
        let mut mac = on;
        if ui.toggle("Switch it on", &mut mac) {
            self.todo.push(Todo::Mac(mac, false));
        }
        if on {
            let was = presets::is_liquid(p) as usize;
            let mut kind = was;
            if ui.segmented("", &["Classic", "Liquid Glass"], &mut kind) && kind != was {
                self.todo.push(Todo::Mac(true, kind == 1));
            }
            let mut tone = presets::is_dark(p) as usize;
            if ui.segmented("", &["Light", "Dark"], &mut tone) {
                presets::mac_tone(p, tone == 1);
            }
        }
        ui.wrapped(if on { "Turn this off to go back to your own setup." } else { "A menu bar, a glass dock and round widgets. Your own setup is kept for when you turn it off." }, &body(12.0), FAINT);
    }

    pub(super) fn layout(&mut self, ui: &mut Ui, p: &mut Profile) {
        let id = self.sel.surface.clone();
        let Some(i) = id.and_then(|id| p.surfaces.iter().position(|s| s.id == id)) else {
            self.surfaces(ui, p);
            return;
        };
        let m = self.sel.module.clone().and_then(|m| p.surfaces[i].modules.iter().position(|x| x.id == m));
        match m {
            Some(m) => self.module(ui, p, i, m),
            None => self.surface(ui, p, i),
        }
    }

    fn row(&mut self, ui: &mut Ui, id: u64, glyph: &str, name: &str, faint: bool) -> (bool, Rect) {
        let r = ui.slot(36.0);
        ui.y -= 4.0;
        let hit = ui.press(id, Rect::new(r.x, r.y, r.w - 96.0, r.h));
        ui.c.fill(r, 10.0, INK.with_alpha(0.05 + 0.05 * ui.heat(id)));
        let ink = if faint { FAINT } else { INK };
        ui.glyph(glyph, 14.0, Rect::new(r.x + 8.0, r.y, 24.0, r.h), if faint { FAINT } else { MUTED });
        ui.line(name, &body(13.0), Rect::new(r.x + 40.0, r.y, r.w - 138.0, r.h), ink);
        ui.ring(id, r, 10.0);
        (hit, r)
    }

    fn surfaces(&mut self, ui: &mut Ui, p: &mut Profile) {
        self.head(ui, "Layout", "Click anything on the screen to change it. Drag to move, pull the white handles to resize.");
        self.health(ui);
        self.rows(ui, p);
        match ui.buttons(&[("\u{E8A9}", "Tidy up", Tone::Plain), ("\u{E77F}", "Paste code", Tone::Plain)]) {
            Some(0) => self.todo.push(Todo::Tidy),
            Some(_) => self.ask_for_code(),
            None => {}
        }
        ui.wrapped("Pick something from the shelf below. A click finds a free place for it, or drag it where you want it.", &body(12.0), FAINT);
    }

    pub(super) fn rows(&mut self, ui: &mut Ui, p: &mut Profile) {
        for i in 0..p.surfaces.len() {
            let s = &p.surfaces[i];
            let glyph = match s.kind {
                Kind::Bar if s.edge == Edge::Left => "\u{E90C}",
                Kind::Bar if s.edge == Edge::Right => "\u{E90D}",
                Kind::Bar => "\u{E90E}",
                Kind::Dock => "\u{ECAA}",
                Kind::Widget => "\u{E737}",
            };
            let (name, id, on) = (s.name.clone(), s.id.clone(), s.enabled);
            let (hit, r) = self.row(ui, key_of(&("surface", &id)), glyph, &name, !on);
            if hit {
                self.sel = Selection { surface: Some(id.clone()), module: None };
                ui.k.again = true;
            }
            let eye = Rect::new(r.right() - 36.0, r.y + 2.0, 32.0, 32.0);
            let eid = key_of(&("eye", &id));
            if ui.button_at(eid, eye, if on { "\u{E7B3}" } else { "\u{ED1A}" }, "", Tone::Quiet) {
                p.surfaces[i].enabled = !on;
            }
            ui.tip(eid, eye, if on { "Hide" } else { "Show" });
        }
        ui.gap(8.0);
        let add = |p: &mut Profile, s: Surface| {
            let id = s.id.clone();
            p.surfaces.push(s);
            Selection { surface: Some(id), module: None }
        };
        match ui.buttons(&[("\u{E710}", "Bar", Tone::Plain), ("\u{E710}", "Dock", Tone::Plain), ("\u{E710}", "Widget", Tone::Plain)]) {
            Some(0) => {
                let mut clock = Module::new("clock");
                clock.zone = Align::Center;
                self.sel = add(p, Surface { id: new_id(), monitor: self.target(), modules: vec![clock], ..Default::default() });
            }
            Some(1) => {
                let mut apps = Module::new("apps");
                apps.zone = Align::Center;
                apps.set("icon", 38);
                let s = Surface { id: new_id(), monitor: self.target(), name: "Dock".into(), kind: Kind::Dock, edge: Edge::Bottom, length: Length::Fit, thickness: 62.0, edge_gap: 12.0, modules: vec![apps], ..Default::default() };
                self.sel = add(p, s);
            }
            Some(2) => self.add_module(p, "clock", None),
            _ => {}
        }
    }

    fn ask_for_code(&mut self) {
        let text = clipboard::read().filter(|t| share::looks_like_code(t)).unwrap_or_default();
        self.dialog = Some(Dialog::Paste(text));
    }

    fn back(&mut self, ui: &mut Ui, label: &str) -> bool {
        let r = Rect::new(ui.x - 8.0, ui.y, 0.0, 28.0);
        let w = text::measure(tr(label), &body(12.5), self.scale, None).0 + 40.0;
        let r = Rect::new(r.x, r.y, w, r.h);
        let id = key_of(&("back", label));
        let hit = ui.press(id, r);
        let ink = MUTED.mix(INK, ui.heat(id));
        ui.glyph("\u{E76B}", 10.0, Rect::new(r.x + 4.0, r.y, 18.0, r.h), ink);
        ui.line(label, &body(12.5), Rect::new(r.x + 26.0, r.y, w - 26.0, r.h), ink);
        ui.ring(id, r, 8.0);
        ui.y += 34.0;
        hit
    }

    fn surface(&mut self, ui: &mut Ui, p: &mut Profile, i: usize) {
        if self.back(ui, "Everything") {
            self.sel.surface = None;
            ui.k.again = true;
        }
        let theme = p.theme.clone();
        let edge = p.surfaces[i].is_edge();
        let all: Vec<(String, String)> = [("primary".to_string(), "Main screen".to_string()), ("all".into(), "Every screen".into())]
            .into_iter()
            .chain(self.monitors.iter().map(|m| (m.device.clone(), plain(&m.name()))))
            .collect();
        {
            let s = &mut p.surfaces[i];
            ui.field("", &mut s.name, "Name", 60);
            if edge {
                choose!(ui, "Side of the screen", Edge, s.edge);
                ui.slider("Thickness", &mut s.thickness, 24.0, 160.0, 1.0, "px");
            }
        }
        ui.rule();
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
        if self.inside || edge {
            ui.wrapped("Now click a part on the shelf below and it goes in here.", &body(12.0), if self.inside { INK } else { FAINT });
        }
        let look = p.theme.clone();
        let small = tidy::too_small(&p.surfaces[i], &look, &self.feeds);
        let some = [("\u{E710}", "Add a part", Tone::Plain), ("\u{E9A6}", "Fit to content", if small { Tone::Primary } else { Tone::Plain })];
        match ui.buttons(&some[..if edge { 1 } else { 2 }]) {
            Some(0) => {
                self.inside = true;
                if self.group >= READY {
                    self.group = 0;
                }
                ui.k.again = true;
            }
            Some(_) => {
                tidy::fit(&mut p.surfaces[i], &look, &self.feeds, true);
            }
            None => {}
        }
        ui.rule();
        self.fold(ui, "Place and size", |studio, ui| {
            let pro = studio.state.advanced;
            let s = &mut p.surfaces[i];
            if studio.monitors.len() > 1 {
                let names: Vec<String> = all.iter().map(|a| a.1.clone()).collect();
                let mut at = all.iter().position(|a| a.0 == s.monitor).unwrap_or(0);
                if ui.combo("Screen", &names, &mut at, false) {
                    s.monitor = all[at].0.clone();
                }
            }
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
            } else {
                ui.slider("Width", &mut s.width, 40.0, 1600.0, 1.0, "px");
                ui.slider("Height", &mut s.height, 30.0, 1200.0, 1.0, "px");
                match ui.buttons(&[("\u{E8E3}", "Centre across", Tone::Plain), ("\u{E8E3}", "Centre down", Tone::Plain)]) {
                    Some(0) => (s.anchor_x, s.offset_x) = (Align::Center, 0.0),
                    Some(1) => (s.anchor_y, s.offset_y) = (Align::Center, 0.0),
                    _ => {}
                }
                ui.toggle("Stay above windows", &mut s.above);
                if pro {
                    choose!(ui, "Sticks to, across", Align, s.anchor_x);
                    choose!(ui, "Sticks to, down", Align, s.anchor_y);
                    ui.slider("Distance across", &mut s.offset_x, -2000.0, 2000.0, 1.0, "px");
                    ui.slider("Distance down", &mut s.offset_y, -2000.0, 2000.0, 1.0, "px");
                }
            }
        });
        self.fold(ui, "Its own style", |studio, ui| {
            let pro = studio.state.advanced;
            let whole = &mut p.surfaces[i];
            if edge {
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
            } else {
                ui.toggle("Its name in the border", &mut whole.framed);
            }
            let s = &mut whole.style;
            let r = s.resolve(&theme);
            own(&mut s.surface, r.surface, |v| {
                ui.color("Background", v, false);
            });
            own(&mut s.accent, r.accent, |v| {
                ui.color("Accent", v, false);
            });
            own(&mut s.text, r.text, |v| {
                ui.color("Text", v, false);
            });
            own(&mut s.opacity, r.opacity, |v| {
                ui.slider("Opacity", v, 0.0, 1.0, 0.01, "%");
            });
            own(&mut s.radius, r.radius, |v| {
                ui.slider("Corners", v, 0.0, 80.0, 1.0, "px");
            });
            own(&mut s.border_width, r.border_width, |v| {
                ui.slider("Outline", v, 0.0, 6.0, 0.5, "px");
            });
            if pro {
                own(&mut s.blur, r.blur, |v| choose!(ui, "Glass", Blur, *v));
                own(&mut s.shadow, r.shadow, |v| {
                ui.slider("Shadow", v, 0.0, 1.0, 0.01, "%");
            });
                own(&mut s.font_size, r.font_size, |v| {
                ui.slider("Text size", v, 9.0, 28.0, 0.5, "px");
            });
                own(&mut s.padding, r.padding, |v| {
                ui.slider("Inner space", v, 0.0, 60.0, 1.0, "px");
            });
                own(&mut s.gap, r.gap, |v| {
                ui.slider("Space between items", v, 0.0, 60.0, 1.0, "px");
            });
            }
            if *s != Style::default() && ui.button("\u{E7A7}", "Follow the main look again", Tone::Plain) {
                *s = Style::default();
            }
        });
        ui.rule();
        if ui.button("\u{E8C8}", "Copy code", Tone::Plain) {
            self.todo.push(Todo::CopyPiece(Box::new(p.surfaces[i].clone())));
        }
        match ui.buttons(&[("\u{E8C8}", "Duplicate", Tone::Plain), ("\u{E74D}", "Remove", Tone::Danger)]) {
            Some(0) => {
                let mut c = p.surfaces[i].clone();
                c.id = new_id();
                c.name = format!("{} copy", c.name);
                c.offset_x += 24.0;
                c.offset_y += 24.0;
                c.modules.iter_mut().for_each(|m| m.id = new_id());
                self.sel.surface = Some(c.id.clone());
                p.surfaces.push(c);
            }
            Some(1) => {
                p.surfaces.remove(i);
                self.sel = Selection { surface: None, module: None };
                self.say(REMOVED);
            }
            _ => {}
        }
    }

    fn module(&mut self, ui: &mut Ui, p: &mut Profile, i: usize, n: usize) {
        let name = p.surfaces[i].name.clone();
        if self.back(ui, &name) {
            self.sel.module = None;
            ui.k.again = true;
        }
        let surface = p.surfaces[i].id.clone();
        let Some(d) = catalog::find(&p.surfaces[i].modules[n].kind) else { return };
        self.head(ui, d.name, d.about);
        self.designs(ui, p, i, n);
        let vertical = p.surfaces[i].vertical();
        let widget = !p.surfaces[i].is_edge();
        let deep = p.surfaces[i].may_go_behind() && crate::gfx::depth::has_front(&p.wallpaper);
        let m = &mut p.surfaces[i].modules[n];
        let words: &[&str] = match (widget, vertical) {
            (true, _) => &["Left", "Centre", "Right"],
            (false, true) => &["Top", "Centre", "Bottom"],
            _ => &["Left", "Centre", "Right"],
        };
        let mut z = m.zone.index();
        if ui.segmented("Position", words, &mut z) {
            m.zone = Align::ALL[z];
        }
        let before = p.surfaces[i].modules[n].clone();
        let (first, rest): (Vec<_>, Vec<_>) = d.settings.iter().filter(|s| s.key != "depth" || deep).filter(|s| !matches!(s.input, catalog::Input::Hidden)).partition(|s| !s.advanced && designs::first(s.key));
        let (first, rest) = if first.is_empty() || rest.len() < 3 { ([first, rest].concat(), Vec::new()) } else { (first, rest) };
        for s in &first {
            self.setting(ui, &mut p.surfaces[i].modules[n], s, &surface);
        }
        if !rest.is_empty() {
            self.fold(ui, "More settings", |studio, ui| rest.iter().for_each(|s| studio.setting(ui, &mut p.surfaces[i].modules[n], s, &surface)));
        }
        if widget && before != p.surfaces[i].modules[n] && !ui.k.typing() {
            let look = p.theme.clone();
            tidy::fit(&mut p.surfaces[i], &look, &self.feeds, false);
        }
        let m = &mut p.surfaces[i].modules[n];
        if matches!(d.kind, "weather" | "sun") {
            ui.wrapped("Weather comes from Open-Meteo. Only the city you type is sent.", &body(12.0), FAINT);
        }
        if d.kind == "news" {
            for link in crate::headlines::links(m) {
                let words = match self.feeds.papers.get(&link) {
                    Some(p) if p.known => fill("Connected to {}.", &[if p.name.is_empty() { &link } else { &p.name }]),
                    Some(p) if p.lost > 0 => fill("No news feed was found at {}. Try the address of its RSS feed.", &[&link]),
                    _ => "Looking for the news feed\u{2026}".to_string(),
                };
                ui.wrapped(&words, &body(12.5), MUTED);
            }
            ui.wrapped("Most news sites and blogs have a feed. It is read every half hour, straight from the site. Click a headline to open it.", &body(12.0), FAINT);
        }
        if d.kind == "agenda" {
            for link in agenda::links(m) {
                let words = match self.feeds.agendas.get(&link) {
                    Some(a) if a.known => fill("Connected. Events in the next six weeks: {}.", &[&a.events.len().to_string()]),
                    Some(a) if a.lost > 0 => "No calendar was found there. Check the link.".into(),
                    _ => "Looking for the calendar\u{2026}".to_string(),
                };
                ui.wrapped(&words, &body(12.5), MUTED);
            }
            ui.wrapped("Google: Settings, your calendar, Secret address in iCal format. Outlook: Settings, Shared calendars, Publish, ICS. Apple: share the calendar as a public one.", &body(12.0), FAINT);
            ui.wrapped("It is only read, and goes straight from your PC to your calendar. Keep the link to yourself. It is left out when you share a setup.", &body(12.0), FAINT);
        }
        if d.kind == "custom" {
            ui.wrapped("The part updates by itself when the file changes, so any script can feed it. # big, > quiet, * accent, --- line, bar 60 Name, chart 1 4 2 8.", &body(12.0), FAINT);
        }
        if d.kind == "visualizer" {
            ui.wrapped("Listens to what your speakers play. Nothing is recorded.", &body(12.0), FAINT);
        }
        ui.rule();
        if ui.button("\u{E74D}", "Remove", Tone::Danger) {
            p.surfaces[i].modules.remove(n);
            self.sel.module = None;
            self.say(REMOVED);
        }
    }

    fn setting(&mut self, ui: &mut Ui, m: &mut Module, s: &catalog::Setting, surface: &str) {
        match s.input {
            catalog::Input::Toggle => {
                let mut v = m.on(s.key);
                if ui.toggle(s.label, &mut v) {
                    m.set(s.key, v);
                    if v && s.key == "fresh" {
                        let items = m.str("items").to_string();
                        crate::modules::write_list(m, &items);
                    }
                }
                if v && s.key == "depth" {
                    ui.wrapped("Move the clock down until the wallpaper crosses it. It stays in front where it would be hard to read.", &body(12.0), MUTED);
                }
            }
            catalog::Input::Slider { min, max, step, unit } => {
                let mut v = m.num(s.key);
                if ui.slider(s.label, &mut v, min, max, step, unit) {
                    m.set(s.key, v);
                }
            }
            catalog::Input::Choice(options) => {
                let mut v = options.iter().position(|o| *o == m.str(s.key)).unwrap_or(0);
                let changed = if options.len() > 4 { ui.combo(s.label, &labels(options), &mut v, false) } else {
                    let plain: Vec<String> = options.iter().map(|o| if s.key == "weight" || *o == "Windows" { plain(o) } else { o.to_string() }).collect();
                    ui.segmented(s.label, &plain.iter().map(String::as_str).collect::<Vec<_>>(), &mut v)
                };
                if changed {
                    m.set(s.key, options[v]);
                }
            }
            catalog::Input::Text => {
                let mut v = m.str(s.key).to_string();
                let link = m.kind == "agenda" && matches!(s.key, "link" | "second");
                let feed = m.kind == "news" && s.input == catalog::Input::Text;
                let hint = if feed { "For example nasa.gov" } else if s.key == "city" { "For example Lisbon" } else if link { "https://\u{2026}/basic.ics" } else { "" };
                if ui.field(s.label, &mut v, hint, if link || feed || s.key == "target" { 2000 } else { 200 }) {
                    m.set(s.key, v);
                }
            }
            catalog::Input::Lines => {
                let list = m.kind == "todo";
                let mut v = if list { crate::modules::read_list(m) } else { m.str(s.key).to_string() };
                if ui.area(s.label, &mut v, 4000) {
                    if list { crate::modules::write_list(m, &v) } else { m.set(s.key, v) }
                }
            }
            catalog::Input::Picture => {
                if ui.button("\u{E8B9}", "Choose a picture", Tone::Plain) {
                    self.todo.push(Todo::PickPhoto(surface.to_string(), m.id.clone()));
                }
            }
            catalog::Input::Folder if m.str("place") != "Another folder" => {}
            catalog::Input::Folder | catalog::Input::File => {
                let folder = s.input == catalog::Input::Folder;
                let now = std::path::Path::new(m.str("path")).file_name().map(|n| n.to_string_lossy().into_owned());
                if let Some(name) = now {
                    ui.wrapped(&name, &body(12.0), FAINT);
                }
                if ui.button("\u{E8B7}", if folder { "Choose a folder" } else { "Choose a text file" }, Tone::Plain) {
                    self.todo.push(Todo::PickPart(surface.to_string(), m.id.clone(), folder));
                }
                if !folder && ui.button("\u{E943}", "Make an example to edit", Tone::Plain) {
                    self.todo.push(Todo::Example(surface.to_string(), m.id.clone()));
                }
            }
            catalog::Input::Code => self.code(ui, surface, m),
            catalog::Input::Hidden => {}
            catalog::Input::Apps => self.pinned(ui, m, s.key),
        }
    }

    fn code(&mut self, ui: &mut Ui, surface: &str, m: &Module) {
        let place = || (surface.to_string(), m.id.clone());
        let (path, shared) = (m.str("path"), !m.str("code").is_empty() && m.str("path").is_empty());
        if let Some(name) = std::path::Path::new(path).file_name() {
            ui.wrapped(&name.to_string_lossy(), &body(12.0), FAINT);
        } else if shared {
            ui.wrapped("This code came with the widget.", &body(12.0), FAINT);
        }
        if let Some(r) = self.feeds.widgets.get(&m.id) {
            match &r.state {
                script::Life::Broken(e) => ui.wrapped(e, &body(12.5), Color::rgb(0xF2B27A)),
                script::Life::Asks(i) => {
                    let words = if i.sites.is_empty() { "Somebody else wrote this code, so it waits until you allow it.".to_string() } else { fill("It wants to go online to {}.", &[&i.sites.join(", ")]) };
                    ui.wrapped(&words, &body(12.5), Color::rgb(0xF2B27A));
                    if ui.button("\u{E73E}", if i.sites.is_empty() { "Look at it first" } else { "Allow it" }, Tone::Primary) {
                        if shared {
                            self.trusting = self.trust_for(tr("This widget"), std::iter::once(m));
                        } else {
                            let t = Trust { what: String::new(), uses: String::new(), sites: Vec::new(), code: String::new(), odd: false, passes: script::passes(m, i), next: None };
                            self.todo.push(Todo::Allow(Box::new(t)));
                        }
                    }
                }
                _ => {}
            }
            for line in &r.said {
                ui.wrapped(line, &body(12.0), MUTED);
            }
        }
        if !path.is_empty() && ui.button("\u{E70F}", "Edit the code", Tone::Plain) {
            crate::win::show_code(path);
        }
        if shared && ui.button("\u{E70F}", "Make my own copy to edit", Tone::Plain) {
            let (s, m) = place();
            self.todo.push(Todo::KeepCode(s, m));
        }
        if ui.button("\u{E8B7}", "Choose a code file", Tone::Plain) {
            let (s, m) = place();
            self.todo.push(Todo::PickCode(s, m));
        }
        let names: Vec<String> = script::STARTS.iter().map(|s| s.0.to_string()).collect();
        ui.combo("Start from", &names, &mut self.start, false);
        if ui.button("\u{E710}", "Start a new file", Tone::Plain) {
            let (s, m) = place();
            self.todo.push(Todo::NewCode(s, m, self.start));
        }
        if ui.button("\u{E897}", "How to write one", Tone::Quiet) {
            self.todo.push(Todo::Page("https://luxury-ui.com/docs/code/"));
        }
        ui.wrapped("Save the file and the widget changes by itself. The code can't open your files or start programs.", &body(12.0), FAINT);
    }

    fn pinned(&mut self, ui: &mut Ui, m: &mut Module, key: &str) {
        ui.heading(if m.kind == "group" { "Apps in it" } else { "Pinned apps" });
        let mut list = m.list(key);
        let before = list.clone();
        let mut act = None;
        for (n, id) in list.iter().enumerate() {
            let name = self.feeds.app(id).map_or("Not installed here".to_string(), |a| a.name.clone());
            let r = ui.slot(34.0);
            ui.y -= 4.0;
            ui.c.fill(r, 9.0, INK.with_alpha(0.05));
            if let Some(img) = self.feeds.icon(id, (32.0 * self.scale) as i32) {
                ui.c.image(&img, Rect::new(r.x + 8.0, r.y + 7.0, 20.0, 20.0), 0.0, 1.0, false);
            }
            ui.name(&name, &body(13.0), Rect::new(r.x + 38.0, r.y, r.w - 166.0, r.h), INK);
            let spot = |k: f32| Rect::new(r.right() - 4.0 - 30.0 * k, r.y + 2.0, 28.0, 30.0);
            if let Some(app) = self.feeds.app(id) {
                let own = win::apps::own_icon(&app.name).is_some();
                if ui.button_at(key_of(&("pin-icon", id)), spot(4.0), if own { "\u{E7A7}" } else { "\u{E8B9}" }, "", Tone::Quiet) {
                    self.todo.push(if own { Todo::DropIcon(app.name.clone()) } else { Todo::PickIcon(app.name.clone()) });
                }
            }
            if n > 0 && ui.button_at(key_of(&("pin-up", id)), spot(3.0), "\u{E70E}", "", Tone::Quiet) {
                act = Some((n, 0));
            }
            if n + 1 < before.len() && ui.button_at(key_of(&("pin-down", id)), spot(2.0), "\u{E70D}", "", Tone::Quiet) {
                act = Some((n, 1));
            }
            if ui.button_at(key_of(&("unpin", id)), spot(1.0), "\u{E711}", "", Tone::Quiet) {
                act = Some((n, 2));
            }
        }
        match act {
            Some((n, 0)) => list.swap(n, n - 1),
            Some((n, 1)) => list.swap(n, n + 1),
            Some((n, _)) => drop(list.remove(n)),
            None => {}
        }
        let free: Vec<_> = self.feeds.apps.iter().filter(|a| !list.contains(&a.id)).collect();
        let names: Vec<String> = std::iter::once("Add an app\u{2026}".to_string()).chain(free.iter().map(|a| plain(&a.name))).collect();
        let mut pick = 0;
        if ui.combo_as(key, "", &names, &mut pick, false) && pick > 0 {
            list.push(free[pick - 1].id.clone());
        }
        if list != before {
            m.set(key, list.join("|"));
        }
        ui.gap(4.0);
        let choices = [("\u{E8B7}", "Icon pack", Tone::Plain), ("\u{E7A7}", "Remove pack", Tone::Plain)];
        match ui.buttons(&choices[..if win::apps::pack_dir().is_dir() { 2 } else { 1 }]) {
            Some(0) => self.todo.push(Todo::IconPack),
            Some(_) => self.todo.push(Todo::DropIcons),
            None => {}
        }
        ui.wrapped("An icon pack is a folder of pictures named after your apps, such as Spotify.png. Icons you picked yourself stay.", &body(12.0), FAINT);
    }

    fn wallpaper(&mut self, ui: &mut Ui, p: &mut Profile) {
        self.head(ui, "Wallpaper", "Your current one is kept safe and comes back when you turn Luxury UI off.");
        self.health(ui);
        choose!(ui, "", PaperMode, p.wallpaper.mode);
        ui.gap(4.0);
        self.moods(ui, p);
        let w = &mut p.wallpaper;
        match w.mode {
            PaperMode::Keep => ui.wrapped("Windows keeps the wallpaper you already have.", &body(12.5), MUTED),
            PaperMode::Image => {
                if ui.button("\u{E8B9}", if w.image.is_empty() { "Choose a picture" } else { "Choose another picture" }, Tone::Plain) {
                    self.todo.push(Todo::PickWallpaper);
                }
                let name = std::path::Path::new(&w.image).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                ui.wrapped(&name, &body(12.0), MUTED);
            }
            PaperMode::Folder => {
                if ui.button("\u{E8B7}", if w.folder.is_empty() { "Choose a folder" } else { "Choose another folder" }, Tone::Plain) {
                    self.todo.push(Todo::PickFolder);
                }
                let name = std::path::Path::new(&w.folder).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                ui.wrapped(if name.is_empty() { "Pictures in the folder take turns on your desktop." } else { &name }, &body(12.0), MUTED);
                ui.slider("Change every", &mut w.minutes, 1.0, 240.0, 1.0, "min");
                ui.toggle("Random order", &mut w.shuffle);
                if !w.folder.is_empty() && ui.button("\u{E72A}", "Next picture", Tone::Plain) {
                    w.seed = w.seed.wrapping_add(1);
                }
            }
            PaperMode::Art => {
                if ui.button("\u{E8B1}", "New shape", Tone::Plain) {
                    w.seed = next_shape(w.seed);
                }
                ui.toggle("Changes with the time of day", &mut w.daylight);
            }
        }
        if matches!(w.mode, PaperMode::Image | PaperMode::Folder) {
            ui.gap(4.0);
            ui.slider("Darker", &mut w.dark, 0.0, 0.8, 0.05, "%");
            ui.slider("Softer", &mut w.soft, 0.0, 1.0, 0.05, "%");
            ui.wrapped("Makes widgets easier to read on a busy photo. Your file stays as it is.", &body(12.0), FAINT);
        }
        ui.rule();
        if ui.toggle("Colours follow the wallpaper", &mut w.follow) && w.follow {
            self.todo.push(Todo::PickPreview);
        }
        if !w.follow && ui.button("\u{EF3C}", "Take its colours once", Tone::Plain) {
            self.todo.push(Todo::PickPreview);
        }
        if w.mode != PaperMode::Art {
            return;
        }
        self.fold(ui, "Mix your own colours", |_, ui| {
            let w = &mut p.wallpaper;
            ui.color("Base", &mut w.a, false);
            ui.color("Body", &mut w.b, false);
            ui.color("Light", &mut w.c, false);
            ui.wrapped("It looks best when the base is the darkest and the light is the brightest.", &body(12.0), FAINT);
            if ui.button("\u{E790}", "Use my look", Tone::Plain) {
                let (s, a, e) = (Color::hex(&p.theme.surface), Color::hex(&p.theme.accent), &p.theme.accent_end);
                let base = if s.luma() > 0.5 { a.mix(Color::BLACK, 0.8) } else { s };
                w.a = base.to_hex();
                w.b = a.mix(base, 0.45).to_hex();
                w.c = e.clone();
            }
        });
    }

    fn windows(&mut self, ui: &mut Ui, p: &mut Profile) {
        self.head(ui, "Windows", "All of this is undone when you turn Luxury UI off.");
        let covered = p.replaces_taskbar();
        let s = &mut p.system;
        ui.toggle("Hide the Windows taskbar", &mut s.hide_taskbar);
        if s.hide_taskbar && !covered {
            ui.wrapped("It stays for now: add Apps or a Launcher button to a bar first, so you can still open things.", &body(12.0), Color::rgb(0xF2B27A));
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
        ui.toggle("Hide desktop icons", &mut s.hide_icons);
        choose!(ui, "Windows colour mode", ColorMode, s.color_mode);
        ui.rule();
        ui.heading("Window frames");
        ui.toggle("Coloured borders", &mut s.borders);
        if s.borders {
            ui.color("Window in use", &mut s.active_border, false);
            ui.color("Other windows", &mut s.inactive_border, false);
        }
        choose!(ui, "Corners", Corners, s.corners);
        ui.slider("Dim the other windows", &mut s.dim, 0.0, 0.8, 0.05, "%");
        ui.rule();
        ui.heading("Pop-ups");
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
        let s = &mut p.system;
        ui.rule();
        ui.heading("Tiling");
        ui.toggle("Tile windows by themselves", &mut s.tiling.auto);
        ui.slider("Gap between windows", &mut s.tiling.gap, 0.0, 60.0, 1.0, "px");
        if matches!(s.tiling.layout, TileLayout::Main | TileLayout::Spiral) {
            ui.slider("Main window size", &mut s.tiling.ratio, 0.3, 0.8, 0.01, "%");
        }
        if s.tiling.auto {
            ui.area("Never tile these, one app per line", &mut s.tiling.skip, 1000);
        }
        ui.toggle("Keyboard shortcuts", &mut s.tiling.shortcuts);
        if s.tiling.shortcuts {
            for (k, v) in [("Ctrl+Alt+Arrows", "Half, again for a third"), ("Ctrl+Alt+C", "Centre"), ("Ctrl+Alt+T", "Tile all"), ("Ctrl+Alt+Z", "Put back")] {
                let v = if win::hotkey::types_a_letter(k) { "Off, it types a letter here" } else { v };
                let r = ui.slot(20.0);
                ui.y -= 2.0;
                ui.line(k, &body(12.0), Rect::new(r.x, r.y, 130.0, r.h), INK);
                ui.line(v, &body(12.0), Rect::new(r.x + 134.0, r.y, r.w - 134.0, r.h), MUTED);
            }
        }
        if s.tiling.shortcuts {
            ui.wrapped("Two arrows in a row, like left then up, make a quarter.", &body(12.0), MUTED);
        }
        ui.rule();
        ui.heading("Screen");
        ui.slider("Round the screen itself", &mut s.screen_corners, 0.0, 48.0, 1.0, "px");
        ui.gap(4.0);
        ui.wrapped("Move the pointer into a corner to do something.", &body(12.0), MUTED);
        let jobs: Vec<String> = HotCorner::LABELS.iter().map(|l| l.to_string()).collect();
        for (place, job) in ["Top left", "Top right", "Bottom left", "Bottom right"].into_iter().zip(&mut s.hot_corners) {
            let mut at = job.index();
            if ui.combo(place, &jobs, &mut at, false) {
                *job = HotCorner::ALL[at];
            }
        }
    }

    fn launcher(&mut self, ui: &mut Ui, p: &mut Profile) {
        self.head(ui, "Launcher", "Type to open apps, jump to open windows, do a quick sum, lock or restart. Type ? to see what else it can do.");
        let l = &mut p.launcher;
        ui.toggle("Launcher on", &mut l.enabled);
        if !l.enabled {
            return;
        }
        ui.hotkey("Opens with", &mut l.hotkey);
        if !self.running {
            ui.wrapped("Works while your setup is on. Press Turn on at the bottom left first.", &body(12.0), Color::rgb(0xF2B27A));
        }
        ui.wrapped("Ctrl+Alt+Space opens it instead if another app already uses these keys.", &body(12.0), MUTED);
        if win::hotkey::types_a_letter(&l.hotkey) {
            ui.wrapped("These keys type a letter on your keyboard, so they are left alone. Pick others.", &body(12.0), Color::rgb(0xF2B27A));
        }
        choose!(ui, "Before you type", LauncherLayout, l.layout);
        if l.layout == LauncherLayout::Grid {
            let mut c = l.columns as f32;
            if ui.slider("Columns", &mut c, 3.0, 10.0, 1.0, "") {
                l.columns = c as u32;
            }
        }
        if l.layout == LauncherLayout::Full {
            ui.wrapped("Every app on one big page, over a soft picture of your screen. Typing narrows it down.", &body(12.0), FAINT);
        } else {
            ui.slider("Width", &mut l.width, 420.0, 1200.0, 10.0, "px");
            ui.toggle("Dim the screen behind it", &mut l.dim);
        }
        ui.toggle("Find files", &mut l.recent);
        ui.toggle("Remember what you copy", &mut l.clips);
        if l.clips {
            ui.wrapped("Type \u{201C}clip\u{201D} in the launcher to see the last 30 texts. They are only kept in memory, never saved, and gone when you turn Luxury UI off. Anything a password manager marks as private is skipped.", &body(12.0), FAINT);
        }
    }

    fn words(&mut self, ui: &mut Ui) {
        ui.rule();
        ui.heading("Your own words");
        ui.wrapped("Type the word in the launcher and press Enter. A website, file or folder opens, any other text is copied.", &body(12.0), MUTED);
        let before = self.state.words.clone();
        let mut gone = None;
        for (n, w) in self.state.words.iter_mut().enumerate() {
            let sp = |t: &str| format!("{t}{}", "\u{200B}".repeat(n));
            if n > 0 {
                ui.gap(10.0);
            }
            ui.field(&sp("Word"), &mut w.word, "For example mail", 24);
            ui.field(&sp("Opens or copies"), &mut w.text, "A website, a path or some text", 2000);
            if ui.button("\u{E74D}", &sp("Remove the word"), Tone::Danger) {
                gone = Some(n);
            }
        }
        if let Some(n) = gone {
            self.state.words.remove(n);
        }
        if self.state.words.len() < crate::store::MOST_WORDS && ui.button("\u{E710}", "Add a word", Tone::Plain) {
            self.state.words.push(Word::default());
        }
        if self.state.words != before {
            self.save_at = Some(Instant::now() + Duration::from_millis(400));
        }
        if !self.state.words.is_empty() {
            ui.wrapped("They are kept as plain text on this PC, so don't put a password here.", &body(12.0), FAINT);
        }
    }

    fn shortcuts(&mut self, ui: &mut Ui) {
        ui.rule();
        ui.heading("Your own shortcuts");
        let before = self.state.shortcuts.clone();
        let mut taken: Vec<String> = crate::shell::TILE_KEYS.iter().map(|k| k.1.to_string()).collect();
        taken.extend([PANIC_KEYS.to_string(), self.profile.launcher.hotkey.clone()]);
        taken.extend(self.all.iter().filter(|p| p.launcher.enabled).map(|p| p.launcher.hotkey.clone()));
        let jobs: Vec<String> = ShortcutJob::LABELS.iter().map(|l| l.to_string()).collect();
        let mut gone = None;
        for (n, s) in self.state.shortcuts.iter_mut().enumerate() {
            let sp = |t: &str| format!("{t}{}", "\u{200B}".repeat(n));
            if n > 0 {
                ui.gap(10.0);
            }
            ui.hotkey(&sp("Keys"), &mut s.keys);
            let mut k = s.job.index();
            if ui.combo(&sp("Does"), &jobs, &mut k, false) {
                (s.job, s.target) = (ShortcutJob::ALL[k], String::new());
            }
            match s.job {
                ShortcutJob::App => {
                    let names: Vec<String> = self.feeds.apps.iter().map(|a| plain(&a.name)).collect();
                    let mut at = self.feeds.apps.iter().position(|a| a.id == s.target).unwrap_or(usize::MAX);
                    if ui.combo(&sp("App"), &names, &mut at, false) {
                        s.target = self.feeds.apps[at].id.clone();
                    }
                }
                ShortcutJob::Setup => {
                    let names: Vec<String> = self.all.iter().map(|p| plain(&p.name)).collect();
                    let mut at = self.all.iter().position(|p| p.id == s.target).unwrap_or(usize::MAX);
                    if ui.combo(&sp("Setup"), &names, &mut at, false) {
                        s.target = self.all[at].id.clone();
                    }
                }
                ShortcutJob::Open => {
                    ui.field(&sp("What to open"), &mut s.target, "A path or https://...", 2000);
                }
                _ => {}
            }
            if !s.keys.is_empty() && taken.contains(&s.keys) {
                ui.wrapped("Luxury UI already uses these keys. Pick others.", &body(12.0), Color::rgb(0xF2B27A));
            } else if win::hotkey::types_a_letter(&s.keys) {
                ui.wrapped("These keys type a letter on your keyboard, so they are left alone. Pick others.", &body(12.0), Color::rgb(0xF2B27A));
            }
            taken.push(s.keys.clone());
            if ui.button("\u{E74D}", &sp("Remove"), Tone::Danger) {
                gone = Some(n);
            }
        }
        if let Some(n) = gone {
            self.state.shortcuts.remove(n);
        }
        if self.state.shortcuts.len() < crate::store::MOST_SHORTCUTS && ui.button("\u{E710}", "Add a shortcut", Tone::Plain) {
            self.state.shortcuts.push(Shortcut::default());
        }
        if self.state.shortcuts != before {
            self.save_at = Some(Instant::now() + Duration::from_millis(400));
        }
        ui.wrapped("They work in every setup, once you close this window.", &body(12.0), FAINT);
    }

    fn scenes(&mut self, ui: &mut Ui) {
        self.head(ui, "Scenes", "Switch setups by themselves: a calm one at night, a lean one for a game, a plain one on battery, another when a second screen is there. The first match wins.");
        let before = self.state.scenes.clone();
        let ids: Vec<String> = self.all.iter().map(|p| p.id.clone()).collect();
        let names: Vec<String> = self.all.iter().map(|p| plain(&p.name)).collect();
        let mut gone = None;
        for (n, s) in self.state.scenes.iter_mut().enumerate() {
            let tag = fill("Scene {}", &[&(n + 1).to_string()]);
            ui.heading(&tag);
            let sp = |t: &str| format!("{t}{}", "\u{200B}".repeat(n));
            ui.toggle(&sp("On"), &mut s.enabled);
            let mut at = ids.iter().position(|i| *i == s.profile).unwrap_or(usize::MAX);
            if ui.combo(&sp("Use this setup"), &names, &mut at, false) {
                s.profile = ids[at].clone();
            }
            let mut k = s.kind.index();
            if ui.segmented(&sp("When"), SceneKind::LABELS, &mut k) {
                s.kind = SceneKind::ALL[k];
            }
            match s.kind {
                SceneKind::Time => {
                    choose!(ui, &sp("Days"), Days, s.days);
                    ui.field(&sp("From"), &mut s.from, "20:00", 5);
                    ui.field(&sp("Until"), &mut s.to, "07:00", 5);
                    if parse_clock(&s.from).is_none() || parse_clock(&s.to).is_none() {
                        ui.wrapped("Write times like 20:00", &body(12.0), Color::rgb(0xF2B27A));
                    } else if parse_clock(&s.from) == parse_clock(&s.to) {
                        ui.wrapped("The same time twice means all day.", &body(12.0), FAINT);
                    }
                }
                SceneKind::App => {
                    if self.open_apps.is_empty() {
                        let name = |w: &wins::Win| std::path::Path::new(&w.exe).file_stem().map(|n| plain(&n.to_string_lossy()));
                        self.open_apps = std::iter::once("Pick an open app\u{2026}".to_string()).chain(wins::snapshot().iter().filter_map(name)).collect();
                        self.open_apps[1..].sort_by_key(|n| n.to_lowercase());
                        self.open_apps.dedup();
                    }
                    let mut pick = 0;
                    if ui.combo_as(&sp("open-app"), "", &self.open_apps, &mut pick, false) && pick > 0 {
                        s.app = self.open_apps[pick].trim_start_matches('\u{200B}').into();
                    }
                    ui.field(&sp("App file name"), &mut s.app, "For example cs2", 60);
                }
                SceneKind::Battery => ui.wrapped("While this PC runs on battery.", &body(12.0), MUTED),
                SceneKind::Screens => {
                    let mut many = s.many as usize;
                    if ui.segmented(&sp("With"), &["One screen", "Two or more"], &mut many) {
                        s.many = many == 1;
                    }
                }
            }
            if ui.button("\u{E74D}", &sp("Remove"), Tone::Danger) {
                gone = Some(n);
            }
            ui.rule();
        }
        if let Some(n) = gone {
            self.state.scenes.remove(n);
        }
        if self.state.scenes.is_empty() {
            let other = ids.iter().find(|i| **i != self.profile.id).unwrap_or(&self.profile.id).clone();
            for (icon, name, kind) in [("\u{E708}", "One for the evening", SceneKind::Time), ("\u{E7FC}", "One for a game or an app", SceneKind::App), ("\u{E83F}", "One for battery", SceneKind::Battery), ("\u{E7F4}", "One for a second screen", SceneKind::Screens)] {
                if ui.button(icon, name, Tone::Plain) {
                    self.state.scenes.push(Scene { kind, profile: other.clone(), ..Default::default() });
                }
            }
        } else if self.state.scenes.len() < 8 && ui.button("\u{E710}", "Add a scene", Tone::Plain) {
            self.state.scenes.push(Scene { profile: self.profile.id.clone(), ..Default::default() });
        }
        if self.state.scenes != before {
            self.save_at = Some(Instant::now() + Duration::from_millis(400));
        }
        ui.wrapped("Scenes take over once you close this window.", &body(12.0), FAINT);
    }

    fn computer(&mut self, ui: &mut Ui) {
        self.head(ui, "This PC", "");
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
        ui.rule();
        ui.heading("Size");
        let sizes = crate::win::monitor::SIZES;
        let mut at = sizes.iter().position(|s| *s == self.state.size).unwrap_or(2);
        if ui.combo("Size of everything", &sizes.map(|s| format!("{s}%")), &mut at, false) {
            self.state.size = sizes[at];
            self.todo.push(Todo::Resize);
        }
        ui.wrapped("Bars, docks, widgets, pop-ups and the launcher, in every setup.", &body(12.0), MUTED);
        ui.rule();
        ui.heading("Language");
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
        ui.wrapped("The words you type for a sum, a timer or a reminder stay in English.", &body(12.0), MUTED);
        if win::update::possible() {
            ui.rule();
            ui.heading("Updates");
            let before = self.state.updates;
            ui.toggle("Update by itself", &mut self.state.updates);
            if self.state.updates != before {
                self.save_at = Some(Instant::now());
            }
            ui.wrapped("Looks for a new version once a day. It goes in when Luxury UI starts, or while nobody uses the PC.", &body(12.0), MUTED);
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
        ui.rule();
        ui.heading("Standby clock");
        ui.wrapped("Fills the screen with one big clock, your music and the weather when nobody uses the PC. Move the mouse or press a key to come back.", &body(12.0), MUTED);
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
            self.facing = true;
            self.todo.push(Todo::Standby(false));
        }
        if self.running && ui.button("\u{E823}", "Show it now", Tone::Plain) {
            self.todo.push(Todo::Standby(true));
        }
        if self.state.standby.after > 0 {
            ui.wrapped("It waits while a video plays or an app fills the screen.", &body(12.0), FAINT);
        }
        ui.rule();
        ui.heading("Backup");
        ui.wrapped("One file with all your setups, apps, notes, scenes, shortcuts and own words. Good before a new PC. Your own pictures and text files are not in it.", &body(12.0), MUTED);
        match ui.buttons(&[("\u{E74E}", "Save a backup", Tone::Plain), ("\u{E7A7}", "Bring back", Tone::Plain)]) {
            Some(0) => self.todo.push(Todo::Backup),
            Some(1) => self.todo.push(Todo::BringBack),
            _ => {}
        }
        ui.rule();
        ui.heading("Memory");
        let r = ui.slot(44.0);
        let big = self.memory.map_or(tr("Off").to_string(), |m| format!("{m:.1} MB"));
        ui.write(&big, &digits(30.0), r.x, r.y, INK);
        ui.wrapped(if self.running { "Private memory of the desktop and its guard, measured now. This window uses its own while it is open." } else { "Turn your setup on to see what it uses." }, &body(12.0), MUTED);
        ui.rule();
        ui.heading("Safety");
        ui.wrapped(&fill("{} stops Luxury UI and puts Windows back if anything ever looks wrong. System files are never touched.", &[PANIC_KEYS]), &body(12.5), MUTED);
        if ui.button("\u{E7A7}", "Restore Windows now", Tone::Danger) {
            self.dialog = Some(Dialog::Restore);
        }
        if ui.button("\u{E90F}", "Fix the Start menu", Tone::Plain) {
            self.todo.push(Todo::FixStart);
        }
        ui.wrapped("Use this when the Windows key or the Start button does nothing. Your apps stay open.", &body(12.0), MUTED);
        match ui.buttons(&[("\u{E8B7}", "Open its folder", Tone::Plain), ("\u{E72C}", "Refresh apps", Tone::Plain)]) {
            Some(0) => self.todo.push(Todo::OpenLogs),
            Some(1) => self.todo.push(Todo::ReloadApps),
            _ => {}
        }
        ui.rule();
        ui.heading("Help");
        if ui.button("\u{EBE8}", "Copy a report", Tone::Plain) {
            self.todo.push(Todo::Report);
        }
        ui.wrapped("For telling us about a bug. It holds your version, Windows, screens, the kinds of parts you use and the last lines of the log, without names, files or addresses. Nothing is sent.", &body(12.0), MUTED);
        match ui.buttons(&[("\u{E897}", "Show the guide", Tone::Plain), ("\u{E789}", "What is new", Tone::Plain)]) {
            Some(0) => self.dialog = Some(Dialog::Guide(Default::default())),
            Some(1) => self.dialog = Some(Dialog::News),
            _ => {}
        }
        if ui.button("\u{E765}", "Keyboard shortcuts", Tone::Plain) {
            self.dialog = Some(Dialog::Keys);
        }
        ui.gap(6.0);
        ui.wrapped(concat!("Luxury UI ", env!("CARGO_PKG_VERSION")), &body(12.0), FAINT);
    }

    pub(super) fn shelf(&mut self, ui: &mut Ui, r: Rect, p: &mut Profile) {
        ui.c.fill(r, 16.0, Color::rgb(0x1C1619).with_alpha(0.7));
        ui.c.stroke(r, 16.0, 1.0, INK.with_alpha(0.06));
        let id = key_of(&("shelf", self.page as u8, match self.page {
            Page::Setups => self.tab,
            Page::Layout => self.group,
            Page::Look => self.looks,
            Page::Make => self.step,
            _ => 0,
        }));
        let wide = ui.k.tall.get(&id).copied().unwrap_or(0.0);
        let max = (wide - r.w + 28.0).max(0.0);
        let mut at = ui.k.scroll.get(&id).copied().unwrap_or(0.0);
        if ui.over(r) && ui.i.wheel != 0.0 {
            at -= ui.i.wheel * 120.0;
            ui.i.wheel = 0.0;
        }
        at = at.clamp(0.0, max);
        ui.k.scroll.insert(id, at);
        ui.k.shown_at = None;
        let clip = ui.c.push_clip(r.inset(1.0));
        let start = r.x + 14.0 - at;
        let end = match self.page {
            Page::Setups if self.tab == 3 => self.shelf_shared(ui, start, r, p),
            Page::Setups => self.shelf_setups(ui, start, r),
            Page::Look if self.looks == 0 => self.shelf_looks(ui, start, r, p),
            Page::Look => self.shelf_feels(ui, start, r, p),
            Page::Make if self.step == 0 => self.shelf_papers(ui, start, r, p),
            Page::Make if self.step == 1 => self.shelf_looks(ui, start, r, p),
            Page::Make if self.step == 3 => self.shelf_feels(ui, start, r, p),
            Page::Layout if self.group == ARRANGE => self.shelf_plans(ui, start, r, p),
            Page::Make if self.step == 2 => self.shelf_plans(ui, start, r, p),
            Page::Layout | Page::Make if self.ready() => self.shelf_ready(ui, start, r, p),
            Page::Layout => self.shelf_parts(ui, start, r, p),
            Page::Wallpaper => self.shelf_papers(ui, start, r, p),
            _ => self.shelf_tiles(ui, start, r, p),
        };
        ui.c.pop_clip(clip);
        if ui.k.tall.insert(id, end - start).is_none_or(|w| (w - end + start).abs() > 1.0) {
            ui.k.again = true;
        }
        if end - start < 1.0 {
            let why = match &self.feeds.shared {
                _ if self.page != Page::Setups || self.tab != 3 => "Nothing matches. Try another word",
                Gallery::Unseen | Gallery::Asking => "Asking luxury-ui.com what people have shared",
                Gallery::Away => "luxury-ui.com could not be reached. Open this tab again to try once more",
                Gallery::Here(list) if list.is_empty() => "Nothing is shared yet. Yours can be the first",
                Gallery::Here(_) => "Nothing matches. Try another word",
            };
            ui.line(why, &body(13.0), Rect::new(r.x + 20.0, r.y, r.w - 40.0, r.h), MUTED);
        }
        if let Some(b) = ui.k.shown_at.take() {
            ui.k.reveal = false;
            let to = if b.x < r.x + 20.0 { at - (r.x + 20.0 - b.x) } else { at + (b.right() - r.right() + 20.0).max(0.0) };
            ui.k.again |= to != at;
            ui.k.scroll.insert(id, to.max(0.0));
        }
        if max > 0.0 {
            let w = (r.w * r.w / (r.w + max)).max(40.0);
            ui.c.fill(Rect::new(r.x + 14.0 + (r.w - 28.0 - w) * at / max, r.bottom() - 6.0, w, 3.0), 1.5, INK.with_alpha(0.16));
        }
    }

    pub(super) fn thumb(&mut self, ui: &mut Ui, q: &Profile, pic: Rect) {
        let made = self.thumbs.get(&q.id);
        match made {
            Some((_, img)) => ui.c.image(img, pic, 10.0, 1.0, false),
            None => ui.c.fill(pic, 10.0, Color::hex(&q.theme.surface)),
        }
        if made.is_none_or(|t| t.0 != *q) && !ui.i.held && !self.thumb_todo.iter().any(|t| t.id == q.id) {
            self.thumb_todo.push(q.clone());
        }
    }

    fn shelf_setups(&mut self, ui: &mut Ui, mut x: f32, r: Rect) -> f32 {
        let own = self.tab == 2;
        let mut list: Vec<Profile> = match self.tab {
            0 => self.presets.clone(),
            1 => self.presets.iter().filter(|q| q.id.starts_with("preset-mac")).cloned().collect(),
            _ => self.all.clone(),
        };
        list.retain(|q| matches_words(&format!("{} {}", q.name, q.tagline), &self.finds[0]));
        list.sort_by_key(|q| q.id != self.profile.id);
        if self.tab != 1 && self.finds[0].is_empty() {
            let b = Rect::new(x, r.y + 12.0, 170.0, 150.0);
            x += 184.0;
            let id = key_of("make-own");
            if self.card(ui, id, b, false) {
                self.todo.push(Todo::Begin);
            }
            let a = ui.k.accent;
            ui.c.fill(b, 12.0, a.with_alpha(0.1));
            ui.c.stroke(b, 12.0, 1.0, a.with_alpha(0.4 + 0.5 * ui.heat(id)));
            ui.glyph("\u{E710}", 24.0, Rect::new(b.x, b.y + 22.0, b.w, 44.0), a);
            ui.middle("Make your own", &strong(13.5), Rect::new(b.x, b.y + 78.0, b.w, 20.0), INK);
            ui.middle("Five easy steps", &body(11.5), Rect::new(b.x, b.y + 99.0, b.w, 18.0), MUTED);
        }
        for q in list {
            let b = Rect::new(x, r.y + 12.0, 200.0, 150.0);
            let pic = Rect::new(b.x, b.y, 200.0, 112.5);
            x += 214.0;
            if b.right() < r.x - 220.0 || b.x > r.right() + 220.0 {
                continue;
            }
            let id = key_of(&("setup", &q.id));
            let hit = ui.press(id, b);
            let on = q.id == self.profile.id;
            self.thumb(ui, &q, pic);
            let a = ui.k.accent;
            let edge = if on { a } else { INK.with_alpha(0.12 + 0.3 * ui.heat(id)) };
            ui.c.stroke(if on { pic.inset(-2.0) } else { pic }, if on { 12.0 } else { 10.0 }, if on { 2.0 } else { 1.0 }, edge);
            ui.name(&q.name, &strong(13.0), Rect::new(b.x + 2.0, pic.bottom() + 8.0, 196.0, 20.0), INK);
            let note = if on { "Open now" } else { q.tagline.as_str() };
            ui.line(note, &body(11.5), Rect::new(b.x + 2.0, pic.bottom() + 25.0, 196.0, 16.0), MUTED);
            ui.ring(id, pic, 10.0);
            if hit && !on {
                self.todo.push(if own { Todo::Switch(q.id.clone()) } else { Todo::Adopt(Box::new(q)) });
            }
        }
        x
    }

    fn shelf_shared(&mut self, ui: &mut Ui, mut x: f32, r: Rect, p: &Profile) -> f32 {
        if matches!(self.feeds.shared, Gallery::Unseen) {
            self.feeds.look_in_gallery();
        }
        let shared = std::mem::replace(&mut self.feeds.shared, Gallery::Asking);
        if let Gallery::Here(list) = &shared {
            let words = self.finds[0].clone();
            for i in list.iter().filter(|i| matches_words(&format!("{} {} {}", i.look.name, i.about, i.by), &words)) {
                let b = Rect::new(x, r.y + 12.0, 200.0, 150.0);
                let pic = Rect::new(b.x, b.y, 200.0, 112.5);
                x += 214.0;
                if b.right() < r.x - 220.0 || b.x > r.right() + 220.0 {
                    continue;
                }
                let id = key_of(&("shared", &i.look.id));
                let hit = ui.press(id, b);
                if i.piece {
                    self.thumb(ui, &Profile { theme: p.theme.clone(), wallpaper: p.wallpaper.clone(), ..i.look.clone() }, pic);
                } else {
                    self.thumb(ui, &i.look, pic);
                }
                ui.c.stroke(pic, 10.0, 1.0, INK.with_alpha(0.12 + 0.3 * ui.heat(id)));
                let name = if i.by.is_empty() { i.look.name.clone() } else { fill("{} by {}", &[&i.look.name, &i.by]) };
                ui.name(&name, &strong(13.0), Rect::new(b.x + 2.0, pic.bottom() + 8.0, 196.0, 20.0), INK);
                ui.line(&i.about, &body(11.5), Rect::new(b.x + 2.0, pic.bottom() + 25.0, 196.0, 16.0), MUTED);
                ui.ring(id, pic, 10.0);
                if hit {
                    self.todo.push(match i.look.surfaces.first().filter(|_| i.piece) {
                        Some(s) => Todo::AddPiece(Box::new(s.clone())),
                        None => Todo::Adopt(Box::new(i.look.clone())),
                    });
                }
            }
        }
        self.feeds.shared = shared;
        x
    }

    fn card(&mut self, ui: &mut Ui, id: u64, b: Rect, on: bool) -> bool {
        let hit = ui.press(id, b);
        let a = ui.k.accent;
        ui.c.fill(b, 12.0, INK.with_alpha(0.05 + 0.05 * ui.heat(id)));
        if on {
            ui.c.stroke(b, 12.0, 2.0, a);
        }
        ui.ring(id, b, 12.0);
        hit
    }

    fn shelf_looks(&mut self, ui: &mut Ui, mut x: f32, r: Rect, p: &mut Profile) -> f32 {
        if self.matches.is_none() {
            self.matches = self.stage.wall().map(art::matches_of);
        }
        let from_wall = self.matches.iter().flatten().enumerate().map(|(n, c)| (palettes::MATCHES[n].0, Some(palettes::MATCHES[n].1), *c));
        let own = palettes::CURATED.iter().enumerate().map(|(n, c)| (c.0, None, palettes::curated(n)));
        let list: Vec<_> = from_wall.chain(own).collect();
        for (n, (name, about, c)) in list.into_iter().enumerate() {
            let wide = if about.is_some() { 142.0 } else { 118.0 };
            let b = Rect::new(x, r.y + 14.0, wide, r.h - 32.0);
            x += wide + 10.0;
            let on = p.theme.accent == c.accent.to_hex() && p.theme.surface == c.surface.to_hex() && p.theme.accent_end == c.accent_end.to_hex();
            let id = key_of(&("palette", n, name));
            if self.card(ui, id, b, on) {
                if about.is_some() && n == 0 {
                    p.wallpaper.follow |= self.page == Page::Make;
                    self.todo.push(Todo::PickPreview);
                } else {
                    palettes::apply(p, &c);
                }
            }
            if let Some(about) = about {
                ui.tip(id, b, about);
            }
            let q = Rect::new(b.x + 10.0, b.y + 10.0, b.w - 20.0, 82.0);
            ui.c.fill(q, 9.0, Paint::Linear(c.surface, c.surface_end, 45.0));
            ui.c.stroke(q, 9.0, 1.0, INK.with_alpha(0.1));
            ui.c.text("Aa", &title(24.0), q.x + 10.0, q.y + 6.0, c.text);
            ui.c.fill(Rect::new(q.x + 10.0, q.bottom() - 30.0, 40.0, 4.0), 2.0, c.muted);
            ui.c.fill(Rect::new(q.x + 10.0, q.bottom() - 18.0, q.w - 20.0, 8.0), 4.0, Paint::Linear(c.accent, c.accent_end, 0.0));
            let name = if about.is_some() { name.to_string() } else { plain(name) };
            ui.middle(&name, &body(12.5), Rect::new(b.x, q.bottom() + 8.0, b.w, 26.0), INK);
        }
        if self.page == Page::Look {
            let b = Rect::new(x, r.y + 14.0, 136.0, r.h - 32.0);
            x += 146.0;
            if self.card(ui, key_of("surprise"), b, false) {
                palettes::surprise(p);
            }
            let a = ui.k.accent;
            ui.glyph("\u{E8B1}", 24.0, Rect::new(b.x, b.y + 22.0, b.w, 40.0), a);
            ui.middle("Surprise me", &strong(13.0), Rect::new(b.x, b.y + 74.0, b.w, 20.0), INK);
            ui.middle("A new look every time", &body(11.0), Rect::new(b.x, b.y + 94.0, b.w, 18.0), MUTED);
        }
        x
    }

    fn shelf_parts(&mut self, ui: &mut Ui, mut x: f32, r: Rect, p: &mut Profile) -> f32 {
        let kind = self.sel.surface.as_ref().and_then(|id| p.surfaces.iter().find(|s| s.id == *id)).map(|s| s.is_edge());
        let fits = |d: &Def| match kind {
            Some(true) => d.in_bars,
            Some(false) if self.inside => d.in_widgets,
            _ => true,
        };
        let inside = |d: &Def| match self.group.checked_sub(1).and_then(|g| GROUPS.get(g)) {
            Some(g) => g.1.contains(&d.kind),
            None => true,
        };
        let words = self.finds[1].clone();
        let list: Vec<&Def> = catalog::ALL.iter().filter(|d| fits(d) && inside(d) && matches_words(&format!("{} {} {} {} {}", d.name, d.about, d.kind, tr(d.name), tr(d.about)), &words)).collect();
        for d in list {
            let b = Rect::new(x, r.y + 14.0, 126.0, r.h - 32.0);
            x += 134.0;
            if b.right() < r.x - 140.0 || b.x > r.right() + 140.0 {
                continue;
            }
            let id = key_of(&("part", d.kind));
            self.card(ui, id, b, false);
            if ui.i.down && ui.k.active == id {
                self.carry = Some((d.kind.into(), (ui.i.x, ui.i.y)));
            }
            if ui.k.ring && ui.k.focus == id && ui.i.key == Some(VK_RETURN.0) {
                self.add_module(p, d.kind, None);
            }
            let a = ui.k.accent;
            ui.glyph(d.icon, 21.0, Rect::new(b.x + 10.0, b.y + 10.0, 30.0, 34.0), a);
            let (k, name) = (ui.c.scale, strong(12.5));
            let line = text::measure(tr("Time"), &name, k, None).1;
            let more = if text::measure(tr(d.name), &name, k, None).0 > b.w - 20.0 { text::measure(tr(d.name), &name, k, Some(b.w - 20.0)).1 - line } else { 0.0 };
            if more > 0.0 {
                ui.c.text_in(tr(d.name), &name, b.x + 12.0, b.y + 47.0, Some(b.w - 20.0), INK);
            } else {
                ui.line(d.name, &name, Rect::new(b.x + 12.0, b.y + 50.0, b.w - 20.0, 20.0), INK);
            }
            ui.c.text_in(tr(d.about), &body(11.0), b.x + 12.0, b.y + 72.0 + (more - 3.0).max(0.0), Some(b.w - 22.0), MUTED);
        }
        x
    }

    fn shelf_ready(&mut self, ui: &mut Ui, mut x: f32, r: Rect, p: &mut Profile) -> f32 {
        let words = self.finds[1].clone();
        for (s, about) in crate::ready::all() {
            if !matches_words(&format!("{} {about}", s.name), &words) {
                continue;
            }
            let wide = window_of(&s).0;
            let b = Rect::new(x, r.y + 12.0, wide, 150.0);
            let pic = Rect::new(b.x, b.y, wide, 112.5);
            x += wide + 14.0;
            if b.right() < r.x - 220.0 || b.x > r.right() + 220.0 {
                continue;
            }
            let (id, kind, name) = (key_of(&s.id), s.id.clone(), s.name.clone());
            ui.press(id, b);
            if ui.i.down && ui.k.active == id {
                self.carry = Some((kind.clone(), (ui.i.x, ui.i.y)));
            }
            if ui.k.ring && ui.k.focus == id && ui.i.key == Some(VK_RETURN.0) {
                self.add_module(p, &kind, None);
            }
            self.thumb(ui, &Profile { id: kind, theme: p.theme.clone(), wallpaper: p.wallpaper.clone(), surfaces: vec![s], ..Default::default() }, pic);
            ui.c.stroke(pic, 10.0, 1.0, INK.with_alpha(0.12 + 0.3 * ui.heat(id)));
            ui.line(&name, &strong(13.0), Rect::new(b.x + 2.0, pic.bottom() + 8.0, wide - 4.0, 20.0), INK);
            ui.line(about, &body(11.5), Rect::new(b.x + 2.0, pic.bottom() + 25.0, wide - 4.0, 16.0), MUTED);
            ui.ring(id, pic, 10.0);
        }
        x
    }

    fn shelf_papers(&mut self, ui: &mut Ui, mut x: f32, r: Rect, p: &mut Profile) -> f32 {
        for (n, style) in ArtStyle::ALL.iter().enumerate() {
            let b = Rect::new(x, r.y + 14.0, 200.0, 112.5);
            x += 214.0;
            let id = key_of(&("paper", n));
            let hit = ui.press(id, b);
            let on = p.wallpaper.mode == PaperMode::Art && p.wallpaper.art == *style;
            let w = if on { Wallpaper { daylight: false, ..p.wallpaper.clone() } } else { crate::moods::paper(*style, 0, &Wallpaper::default()) };
            self.paper_thumb(ui, &format!("paper-{n}"), &w, b);
            let a = ui.k.accent;
            ui.c.stroke(if on { b.inset(-2.0) } else { b }, if on { 12.0 } else { 10.0 }, if on { 2.0 } else { 1.0 }, if on { a } else { INK.with_alpha(0.14 + 0.3 * ui.heat(id)) });
            ui.name(ArtStyle::LABELS[n], &strong(12.5), Rect::new(b.x + 2.0, b.bottom() + 7.0, 190.0, 20.0), INK);
            ui.ring(id, b, 10.0);
            if hit && !on {
                p.wallpaper = crate::moods::paper(*style, 0, &p.wallpaper);
                p.wallpaper.follow |= self.page == Page::Make;
            }
        }
        let b = Rect::new(x, r.y + 14.0, 150.0, 112.5);
        if self.card(ui, key_of("paper-own"), b, p.wallpaper.mode == PaperMode::Image) {
            self.todo.push(Todo::PickWallpaper);
        }
        ui.glyph("\u{E8B9}", 22.0, Rect::new(b.x, b.y + 22.0, b.w, 40.0), INK);
        ui.middle("Your picture", &strong(12.5), Rect::new(b.x, b.y + 66.0, b.w, 22.0), INK);
        x + 160.0
    }

    fn shelf_tiles(&mut self, ui: &mut Ui, mut x: f32, r: Rect, p: &mut Profile) -> f32 {
        for (n, layout) in TileLayout::ALL.iter().enumerate() {
            let b = Rect::new(x, r.y + 14.0, 184.0, r.h - 32.0);
            x += 194.0;
            let on = p.system.tiling.layout == *layout;
            if self.card(ui, key_of(&("tile", n)), b, on) {
                p.system.tiling.layout = *layout;
            }
            let area = RECT { left: 0, top: 0, right: 1480, bottom: 840 };
            let t = Tiling { layout: *layout, ..p.system.tiling.clone() };
            let gap = 2.0 + t.gap / 10.0;
            let a = ui.k.accent;
            for (i, q) in win::tiler::split(&t, area, 4).into_iter().enumerate() {
                let f = Rect::new(b.x + 18.0 + q.left as f32 / 10.0, b.y + 14.0 + q.top as f32 / 10.0, (q.right - q.left) as f32 / 10.0, (q.bottom - q.top) as f32 / 10.0).inset(gap / 2.0);
                ui.c.fill(f, 4.0, if i == 0 { a.with_alpha(0.85) } else { INK.with_alpha(0.16) });
            }
            ui.middle(TileLayout::LABELS[n], &strong(12.5), Rect::new(b.x, b.bottom() - 32.0, b.w, 22.0), INK);
        }
        x
    }

    pub(super) fn dialogs(&mut self, ui: &mut Ui, room: Rect, p: &mut Profile) {
        let Some(mut d) = self.dialog.take() else { return };
        ui.c.fill(room, 0.0, Color::BLACK.with_alpha(0.55));
        ui.layer = 1;
        if let Dialog::Guide(g) = &mut d {
            let open = self.guide(ui, room, g);
            ui.layer = 0;
            ui.k.again |= !open;
            self.dialog = open.then_some(d);
            return;
        }
        let (w, h) = match &d {
            Dialog::Welcome => (520.0, if p.system.tiling.auto { 440.0 } else { 408.0 }),
            Dialog::News => (540.0, 178.0 + NEWS.len() as f32 * 56.0),
            Dialog::Card => (640.0, 580.0),
            Dialog::Keys => (500.0, 150.0 + KEYS.len() as f32 * 30.0),
            Dialog::Brought(b) => (520.0, 236.0 + b.copied.len() as f32 * 24.0 + if b.missed.is_empty() { 0.0 } else { 34.0 + b.missed.len().min(5) as f32 * 22.0 }),
            Dialog::Clash => (440.0, 236.0),
            Dialog::Find(..) => super::finder::SIZE,
            Dialog::Trust(t) => (500.0, if t.sites.is_empty() { 266.0 } else { 306.0 + t.sites_shown().len().saturating_sub(40) as f32 / 48.0 * 18.0 }),
            Dialog::Paste(_) => (480.0, 290.0),
            _ => (440.0, 210.0),
        };
        let h = h.min(room.h - 20.0);
        let r = Rect::new((room.w - w) / 2.0, ((room.h - h) / 2.0).max(10.0), w, h);
        ui.panel(r, 20.0);
        (ui.x, ui.y, ui.w) = (r.x + 28.0, r.y + 24.0, r.w - 56.0);
        let foot = Rect::new(r.x + 28.0, r.bottom() - 58.0, r.w - 56.0, 36.0);
        let right = Rect::new(foot.right() - 170.0, foot.y, 170.0, foot.h);
        let left = Rect::new(right.x - 118.0, foot.y, 110.0, foot.h);
        let cancel = ui.button_at(key_of("cancel"), if matches!(d, Dialog::Keys | Dialog::Find(..)) { right } else { left }, "", if matches!(d, Dialog::News | Dialog::Keys | Dialog::Find(..)) { "Close" } else { "Not now" }, Tone::Quiet);
        let mut keep = !cancel;
        let enter = ui.i.key == Some(VK_RETURN.0) && !ui.k.ring && !ui.k.typing();
        match &mut d {
            Dialog::Guide(_) => {}
            Dialog::Find(words, chosen) => keep &= self.finder(ui, words, chosen),
            Dialog::Keys => {
                self.head(ui, "Keyboard shortcuts", "");
                let high = ((r.h - 150.0) / KEYS.len() as f32 - 8.0).clamp(14.0, 22.0);
                for (keys, what) in KEYS {
                    let q = ui.slot(high);
                    ui.line(keys, &strong(12.5), Rect::new(q.x, q.y, 186.0, q.h), INK);
                    ui.line(what, &body(12.5), Rect::new(q.x + 194.0, q.y, q.w - 194.0, q.h), MUTED);
                }
            }
            Dialog::News => {
                self.head(ui, "What is new", &fill("You now have version {}. Your setups are just as you left them.", &[env!("CARGO_PKG_VERSION")]));
                let a = ui.k.accent;
                let left = r.h - 178.0;
                let shown = NEWS.len().min((left / 43.0) as usize);
                let high = (left / shown.max(1) as f32).clamp(43.0, 56.0) - 8.0;
                for (icon, name, text) in NEWS.into_iter().take(shown) {
                    let q = ui.slot(high);
                    ui.glyph(icon, 18.0, Rect::new(q.x, q.y, 30.0, 40.0), a);
                    ui.line(name, &strong(13.5), Rect::new(q.x + 44.0, q.y, q.w - 44.0, 20.0), INK);
                    ui.line(text, &body(12.5), Rect::new(q.x + 44.0, q.y + 20.0, q.w - 44.0, 18.0), MUTED);
                }
                if ui.button_at(key_of("go"), right, "\u{E710}", "Make your own", Tone::Primary) || enter {
                    self.todo.push(Todo::Begin);
                    keep = false;
                }
            }
            Dialog::Welcome => {
                self.head(ui, "Ready to turn it on?", "Your setup will appear on the real desktop. Here is what changes:");
                let s = &p.system;
                let covered = s.hide_taskbar && p.replaces_taskbar();
                let lines = [
                    (true, "\u{E90E}", "Bars, docks and widgets are shown on your desktop"),
                    (covered, "\u{ED1A}", "The Windows taskbar is hidden"),
                    (p.surfaces.iter().any(Surface::hides), "\u{E890}", "Bars hide under windows, point at the edge to see them"),
                    (p.wallpaper.mode != PaperMode::Keep, "\u{E8B9}", "Your wallpaper is swapped, the old one is kept"),
                    (s.color_mode != ColorMode::Keep, "\u{E793}", "Windows switches between light and dark mode"),
                    (s.borders || s.corners != Corners::Default, "\u{E7C4}", "Window borders or corners change"),
                    (s.hide_icons, "\u{E7B3}", "Desktop icons are hidden, not moved"),
                    (s.tiling.auto, "\u{E8A9}", "Open windows are arranged side by side"),
                ];
                for (_, icon, t) in lines.iter().filter(|l| l.0) {
                    let q = ui.slot(24.0);
                    ui.y -= 2.0;
                    let a = ui.k.accent;
                    ui.glyph(icon, 14.0, Rect::new(q.x, q.y, 22.0, q.h), a);
                    ui.line(t, &body(13.0), Rect::new(q.x + 34.0, q.y, q.w - 34.0, q.h), INK);
                }
                ui.gap(8.0);
                ui.wrapped(&fill("Nothing is permanent. Turn it off here, or press {} anywhere, and Windows goes back to how it was. If Luxury UI crashes, that happens by itself.", &[PANIC_KEYS]), &body(12.5), MUTED);
                if ui.button_at(key_of("go"), right, "\u{E7E8}", "Turn it on", Tone::Primary) || enter {
                    self.todo.push(Todo::TurnOn);
                    keep = false;
                }
            }
            Dialog::Brought(b) => {
                self.head(ui, "Your Seelen setup", "This becomes a new setup next to your others. Nothing on the desktop changes yet.");
                let row = |ui: &mut Ui, icon: &str, text: &str, high: f32, ink: Color, mark: Color| {
                    let q = ui.slot(high);
                    ui.y -= 2.0;
                    ui.glyph(icon, 12.0, Rect::new(q.x, q.y, 22.0, q.h), mark);
                    ui.line(text, &body(13.0), Rect::new(q.x + 30.0, q.y, q.w - 30.0, q.h), ink);
                };
                let a = ui.k.accent;
                b.copied.iter().for_each(|t| row(ui, "\u{E73E}", t, 22.0, INK, a));
                if !b.missed.is_empty() {
                    ui.gap(6.0);
                    ui.line("Not copied", &strong(12.5), Rect::new(ui.x, ui.y, ui.w, 20.0), MUTED);
                    ui.y += 24.0;
                    b.missed.iter().take(5).for_each(|t| row(ui, "\u{E738}", t, 20.0, MUTED, FAINT));
                }
                if ui.button_at(key_of("go"), right, "\u{E710}", "Add setup", Tone::Primary) || enter {
                    self.todo.push(Todo::Brought(Box::new(b.profile.clone())));
                    keep = false;
                }
            }
            Dialog::Clash => {
                self.head(ui, "Seelen UI is still running", "Both apps replace the taskbar and take over shortcuts, so they get in each other's way. Quit Seelen UI first, wait until the Windows taskbar is back, then press Turn on again. Your Seelen settings are kept.");
                if ui.button_at(key_of("go"), right, "", "Turn on anyway", Tone::Danger) {
                    self.todo.push(Todo::TurnOnAnyway);
                    keep = false;
                }
            }
            Dialog::Restore => {
                self.head(ui, "Restore Windows?", "Your setup is turned off and the taskbar, wallpaper, colours, borders and icons go back to how they were. Your setups are kept.");
                if ui.button_at(key_of("go"), right, "", "Restore Windows", Tone::Danger) {
                    self.todo.push(Todo::RestoreNow);
                    keep = false;
                }
            }
            Dialog::Delete(id) => {
                let name = self.all.iter().find(|q| q.id == *id).map(|q| q.name.clone()).unwrap_or_default();
                self.head(ui, &fill("Delete {}?", &[&name]), "This setup is removed for good. Copy its code first if you might want it back.");
                if ui.button_at(key_of("go"), right, "\u{E74D}", "Delete", Tone::Danger) {
                    self.all.retain(|q| q.id != *id);
                    store::delete_profile(id);
                    self.save_at = None;
                    if let Some(next) = self.all.first().map(|q| store::load_profile(&q.id).unwrap_or_else(|| q.clone())) {
                        self.profile = next.clone();
                        *p = next.clone();
                        self.state.active = next.id.clone();
                        self.undo.clear();
                        self.redo.clear();
                        self.sel = Selection { surface: None, module: None };
                        self.touched(true);
                    }
                    keep = false;
                }
            }
            Dialog::Trust(t) => {
                self.head(ui, "This one has its own code", &fill("{} runs code that somebody else wrote. It can draw and react to your mouse. It can't open your files or start programs.", &[&t.what]));
                ui.wrapped(&if t.odd { "It could not be checked, so look at the code first. It asks again before it goes online.".to_string() } else if t.uses.is_empty() { "It doesn't read anything from your PC.".to_string() } else { fill("It reads: {}.", &[&t.uses.split(", ").map(tr).collect::<Vec<_>>().join(", ")]) }, &body(13.0), INK);
                if !t.sites.is_empty() {
                    ui.gap(4.0);
                    let list = t.sites_shown();
                    ui.wrapped(&fill("It goes online to: {}. What it reads could be sent there.", &[&list]), &body(13.0), Color::rgb(0xF2B27A));
                }
                let see = Rect::new(foot.x, foot.y, 128.0, foot.h);
                if ui.button_at(key_of("see"), see, "\u{E943}", "See code", Tone::Quiet) {
                    self.todo.push(Todo::Show(t.code.clone()));
                }
                if ui.button_at(key_of("go"), right, "\u{E73E}", if t.next.is_some() { "Allow and add" } else { "Allow it" }, Tone::Primary) {
                    self.todo.push(Todo::Allow(t.clone()));
                    keep = false;
                }
            }
            Dialog::Paste(code) => {
                self.head(ui, "Paste a code", "A setup is added next to your own. A widget, bar or dock is added to the setup you have open.");
                ui.y -= 14.0;
                ui.area("", code, 60_000);
                if ui.button_at(key_of("go"), right, "\u{E710}", "Add", Tone::Primary) {
                    match share::open(code) {
                        Ok(found) => {
                            self.todo.push(match found {
                                share::Shared::Setup(q) => Todo::Adopt(q),
                                share::Shared::Piece(s) => Todo::AddPiece(s),
                            });
                            keep = false;
                        }
                        Err(e) => self.toast = Some((e, Instant::now() + Duration::from_secs(4))),
                    }
                }
            }
            Dialog::Card => {
                self.head(ui, "Show it off", "A picture of your setup, ready to post. If a note, a name or your city is on your desktop, it is in the picture too.");
                let wide = (r.w - 120.0 - (580.0 - r.h) * 1.6).max(160.0);
                let pic = Rect::new(r.cx() - wide / 2.0, ui.y, wide, wide * 0.625);
                let key = format!("card{}{}", self.card.specs, self.card.author);
                let now = Profile { id: key, ..p.clone() };
                if self.thumbs.get("card").is_none_or(|t| t.0 != now) {
                    let k = pic.w * self.scale;
                    let img = card::render(p, &self.feeds, &self.card).resized(k as u32, (k * 0.625) as u32);
                    self.thumbs.insert("card".into(), (now, img));
                }
                if let Some((_, img)) = self.thumbs.get("card") {
                    ui.c.image(img, pic, 10.0, 1.0, false);
                    ui.c.stroke(pic, 10.0, 1.0, INK.with_alpha(0.12));
                }
                ui.y = pic.bottom() + 12.0;
                let half = (r.w - 56.0 - 24.0) / 2.0;
                let y = ui.y;
                ui.w = half;
                ui.toggle("Show my PC specs", &mut self.card.specs);
                (ui.x, ui.y) = (r.x + 28.0 + half + 24.0, y);
                ui.toggle("Show who made it", &mut self.card.author);
                if ui.button_at(key_of("go"), right, "\u{E74E}", "Save picture", Tone::Primary) || enter {
                    self.todo.push(Todo::Card);
                    keep = false;
                }
            }
        }
        ui.layer = 0;
        if keep {
            self.dialog = Some(d);
        } else {
            ui.k.again = true;
            ui.k.stop_typing();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hard_to_read_colours_are_noticed_and_fixed() {
        for p in presets::all() {
            assert!(clearer(&p.theme).is_none(), "{} {} {} {}", p.name, p.theme.surface, p.theme.text, p.theme.muted);
            for i in 0..palettes::CURATED.len() {
                let mut p = p.clone();
                palettes::apply(&mut p, &palettes::curated(i));
                assert!(clearer(&p.theme).is_none(), "{} {}", p.name, palettes::CURATED[i].0);
            }
        }
        let mut t = Theme { text: "#4A3A40".into(), ..Theme::default() };
        (t.text, t.muted) = clearer(&t).unwrap();
        assert!(clearer(&t).is_none() && Color::hex(&t.text).contrast(Color::hex(&t.surface)) >= 4.4);
    }

    #[test]
    fn every_part_is_in_a_group() {
        let missing: Vec<&str> = catalog::ALL.iter().map(|d| d.kind).filter(|k| !GROUPS.iter().any(|g| g.1.contains(k))).collect();
        assert!(missing.is_empty(), "{missing:?}");
        assert!(GROUPS.iter().flat_map(|g| g.1).all(|k| catalog::find(k).is_some()));
    }

    #[test]
    fn all_words_have_to_match() {
        assert!(matches_words("Sunrise and sunset", "SUN set") && matches_words("Clock", ""));
        assert!(!matches_words("Clock", "clock red"));
    }
}

#[cfg(test)]
pub(super) fn said() -> Vec<&'static str> {
    let keys = KEYS.iter().filter(|k| k.0.contains(", in ") || k.0.contains(", on ")).map(|k| k.0);
    NEWS.iter().flat_map(|n| [n.1, n.2]).chain(KEYS.iter().map(|k| k.1)).chain(keys).chain(GROUPS.iter().map(|g| g.0)).collect()
}
