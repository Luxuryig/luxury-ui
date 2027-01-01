use super::*;
use crate::catalog;
use crate::guard::PANIC_KEYS;
use crate::lang::tr;
use crate::script;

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

pub(super) fn font_combo(ui: &mut Ui, label: &str, fonts: &[String], v: &mut String) -> bool {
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

pub(super) fn own_value<T: Clone + PartialEq>(slot: &mut Option<T>, theme: T, f: impl FnOnce(&mut T)) {
    let mut v = slot.clone().unwrap_or_else(|| theme.clone());
    let before = v.clone();
    f(&mut v);
    if v != before {
        *slot = Some(v);
    }
}

const NEWS: [(&str, &str, &str); 7] = [
    ("\u{E790}", "A whole new app", "Big pictures, four tabs, and one button that leads you on"),
    ("\u{E70F}", "Change it", "Click anything on the picture and its choices open next to it"),
    ("\u{E710}", "Your own setup starts clean", "Just your icons. Add only what you like"),
    ("\u{E890}", "Live view", "A small strip on your real desktop, so you see every change for real"),
    ("\u{F246}", "Click a widget to add it", "Click it again to remove it. It finds a free place by itself"),
    ("\u{E713}", "Nothing is gone", "Every old setting is in the Settings tab, or one click deeper"),
    ("\u{E721}", "Ctrl+K finds it all", "Type a word, like taskbar or font"),
];

pub(super) const GROUPS: [(&str, &[&str]); 5] = [
    ("Time", &["clock", "calendar", "weather", "world", "clocks", "sun", "moon", "agenda", "news", "countdown", "dates", "timer", "progress", "greeting", "habits"]),
    ("Apps", &["apps", "launcher", "search", "title", "shortcut", "group", "folder", "bin", "desktops", "tile", "desk", "games"]),
    ("PC", &["quick", "volume", "network", "bluetooth", "devices", "watched", "battery", "monitor", "rings", "levels", "busy", "specs", "tray", "notifications", "power", "language", "awake"]),
    ("Music", &["media", "visualizer", "volume"]),
    ("Yours", &["user", "text", "note", "todo", "habits", "photo", "rates", "custom", "script", "separator", "spacer"]),
];
pub const POPULAR: usize = 0;
pub const READY: usize = GROUPS.len() + 1;
pub const ALL: usize = GROUPS.len() + 2;
pub const LIKED: [&str; 10] = ["clock", "weather", "media", "calendar", "visualizer", "rings", "todo", "agenda", "habits", "moon"];

const KEYS: [(&str, &str); 15] = [
    ("Ctrl+1 to 4", "Go to a page"),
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
    pub(super) fn head(&self, ui: &mut Ui, t: &str, about: &str) {
        let (x, y, w) = (ui.x, ui.y, ui.w);
        ui.line(t, &title(20.0), Rect::new(x, y, w, 28.0), INK);
        ui.y += 32.0;
        if !about.is_empty() {
            ui.wrapped(about, &body(12.5), MUTED);
        }
        ui.gap(4.0);
    }

    pub(super) fn load_fonts(&mut self) {
        if self.fonts.is_empty() {
            self.fonts = text::families();
        }
    }

    pub(super) fn mac_look(&mut self, ui: &mut Ui, p: &mut Profile) {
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

    pub(super) fn row(&mut self, ui: &mut Ui, id: u64, glyph: &str, name: &str, faint: bool) -> (bool, Rect) {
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

    pub(super) fn ask_for_code(&mut self) {
        let text = clipboard::read().filter(|t| share::looks_like_code(t)).unwrap_or_default();
        self.dialog = Some(Dialog::Paste(text));
    }

    pub(super) fn setting(&mut self, ui: &mut Ui, m: &mut Module, s: &catalog::Setting, surface: &str) {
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

    pub(super) fn launcher(&mut self, ui: &mut Ui, p: &mut Profile) {
        ui.wrapped("Type to open apps, jump to open windows, do a quick sum, lock or restart. Type ? to see what else it can do.", &body(12.5), MUTED);
        let l = &mut p.launcher;
        ui.toggle("Launcher on", &mut l.enabled);
        if !l.enabled {
            return;
        }
        ui.hotkey("Opens with", &mut l.hotkey);
        if !self.running {
            ui.wrapped("Works while your setup is on. Turn it on at the top right first.", &body(12.0), Color::rgb(0xF2B27A));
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

    pub(super) fn words(&mut self, ui: &mut Ui) {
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

    pub(super) fn shortcuts(&mut self, ui: &mut Ui) {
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

    pub(super) fn scenes(&mut self, ui: &mut Ui) {
        ui.wrapped("Switch setups by themselves: a calm one at night, a lean one for a game, a plain one on battery, another when a second screen is there. The first match wins.", &body(12.5), MUTED);
        ui.gap(6.0);
        let before = self.state.scenes.clone();
        let ids: Vec<String> = self.all.iter().map(|p| p.id.clone()).collect();
        let names: Vec<String> = self.all.iter().map(|p| plain(&p.name)).collect();
        let mut gone = None;
        let mut scenes = std::mem::take(&mut self.state.scenes);
        let count = scenes.len();
        ui.columns(3, count, |ui, n| {
            let s = &mut scenes[n];
            let tag = fill("Scene {}", &[&(n + 1).to_string()]);
            ui.card(&format!("scene-{n}"), &tag, |ui| {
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
            });
        });
        self.state.scenes = scenes;
        if let Some(n) = gone {
            self.state.scenes.remove(n);
        }
        if self.state.scenes.is_empty() {
            let other = ids.iter().find(|i| **i != self.profile.id).unwrap_or(&self.profile.id).clone();
            let start = [("\u{E708}", "One for the evening", SceneKind::Time), ("\u{E7FC}", "One for a game or an app", SceneKind::App), ("\u{E83F}", "One for battery", SceneKind::Battery), ("\u{E7F4}", "One for a second screen", SceneKind::Screens)];
            ui.columns(2, start.len(), |ui, n| {
                let (icon, name, kind) = start[n];
                if ui.button(icon, name, Tone::Plain) {
                    self.state.scenes.push(Scene { kind, profile: other.clone(), ..Default::default() });
                }
            });
        } else if self.state.scenes.len() < 8 && ui.button("\u{E710}", "Add a scene", Tone::Plain) {
            self.state.scenes.push(Scene { profile: self.profile.id.clone(), ..Default::default() });
        }
        if self.state.scenes != before {
            self.save_at = Some(Instant::now() + Duration::from_millis(400));
        }
        ui.wrapped("Scenes take over once you close this window.", &body(12.0), FAINT);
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
            Dialog::Finish(name) => {
                self.head(ui, "Give it a name", "Your setup is ready. You can still change everything about it.");
                ui.field("", name, "My setup", 60);
                if ui.button_at(key_of("go"), right, "\u{E73E}", "Done", Tone::Primary) || ui.i.key == Some(VK_RETURN.0) {
                    if !name.trim().is_empty() {
                        p.name = name.trim().into();
                    }
                    self.finished();
                    return if self.dialog.is_some() { ui.layer = 0 } else {
                        ui.layer = 0;
                        ui.k.again = true;
                        ui.k.stop_typing();
                    };
                }
            }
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