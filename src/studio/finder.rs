use super::kit::*;
use super::pages::matches_words;
use super::{Dialog, Page, Selection, Studio};
use crate::catalog;
use crate::lang::tr;
use crate::model::Rect;
use crate::view::key_of;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const SHOWN: usize = 8;
const ROW: f32 = 40.0;
pub(super) const SIZE: (f32, f32) = (520.0, 172.0 + SHOWN as f32 * ROW);

const COMMON: [&str; SHOWN] = ["Hide the Windows taskbar", "Accent", "Text size", "Opens with", "Pop-ups", "Start with Windows", "Luxury UI speaks", "Standby clock"];

const SETTINGS: [(Page, &[(&str, &str)]); 21] = [
    (Page::Setups, &[("Make your own", "new setup start create easy steps clean")]),
    (Page::Wallpaper, &[("Wallpaper", "background picture slideshow folder"), ("Changes with the time of day", "day night"), ("Colours follow the wallpaper", "color match"), ("Mix your own colours", "color base body light")]),
    (Page::Colours, &[("Main colour", "color accent theme palette light dark"), ("Ready colours", "color theme palette")]),
    (Page::Style, &[("Text size", "letters bigger smaller"), ("Style", "soft frosted glass flat sharp terminal")]),
    (
        Page::Every,
        &[
            ("Mac look", "apple macos menu bar"),
            ("No background behind bars", "transparent clear bar"),
            ("Colours", "color theme palette"),
            ("Background", "color surface"),
            ("Text", "color"),
            ("Accent", "color highlight"),
            ("Accent follows the music", "color cover song"),
            ("Glass", "blur frosted liquid transparent"),
            ("Opacity", "transparent see through"),
            ("Shadow", ""),
            ("Corners", "round radius"),
            ("Outline", "border"),
            ("Type", "font letters"),
            ("When you point at something", "hover"),
            ("Animation", "motion movement"),
        ],
    ),
    (Page::Plans, &[("All layouts", "arrange plan ready")]),
    (Page::Change, &[("Side of the screen", "position edge top bottom left right"), ("Thickness", "height bar size icons bigger")]),
    (
        Page::Place,
        &[
            ("Place and size", "width height move screen"),
            ("Length", "width full"),
            ("Gap to the edge", "floating distance"),
            ("Hide until pointed at", "auto hide autohide"),
            ("Hide when a window covers it", "dodge auto hide"),
            ("Keep windows clear of it", "reserve space overlap"),
        ],
    ),
    (Page::Own, &[("Its own style", "color colour background"), ("No background", "transparent clear")]),
    (
        Page::Windows,
        &[
            ("Hide the Windows taskbar", ""),
            ("Always show the bars", "topmost above fullscreen"),
            ("Hide desktop icons", ""),
            ("Windows colour mode", "dark light mode color"),
            ("Coloured borders", "color outline frame"),
            ("Dim the other windows", "focus darker"),
        ],
    ),
    (Page::Tiling, &[("Tile windows by themselves", "tiling arrange grid"), ("Gap between windows", "tiling")]),
    (Page::Screen, &[("Pop-ups", "volume song osd notification timer charger battery"), ("Screen", "hot corners round")]),
    (
        Page::Launcher,
        &[
            ("Launcher on", "search start menu"),
            ("Opens with", "launcher keys shortcut hotkey"),
            ("Before you type", "launcher grid list full screen"),
            ("Dim the screen behind it", "launcher"),
            ("Find files", "launcher documents recent"),
            ("Remember what you copy", "clipboard history paste"),
        ],
    ),
    (Page::Keys, &[("Your own words", "alias snippet text website launcher"), ("Your own shortcuts", "keys hotkey keyboard")]),
    (Page::Scenes, &[("Scenes", "switch by themselves evening night game battery second screen schedule")]),
    (
        Page::Computer,
        &[
            ("Start with Windows", "autostart boot startup"),
            ("Step aside for games and full screen", "game mode fps"),
            ("Move less in battery saver", "animations power"),
            ("Follow the Windows animation setting", "motion"),
            ("Show advanced settings", "more expert"),
            ("Size of everything", "scale bigger smaller zoom dpi accessibility"),
            ("Language", "german spanish french italian polish portuguese russian turkish"),
            ("Luxury UI speaks", "language translate"),
            ("Update by itself", "updates version automatic"),
            ("Memory", "ram usage"),
        ],
    ),
    (Page::Standby, &[("Standby clock", "screensaver idle"), ("Clock face", "standby digits flip analog")]),
    (Page::Share, &[("Share", "show off post"), ("Made by", "author name"), ("Copy code", "code file export import"), ("Make a picture card", "share show off image")]),
    (Page::Mix, &[("Mix in parts of another setup", "combine merge")]),
    (Page::Backup, &[("Backup", "export save new pc move")]),
    (Page::Help, &[("Safety", "restore windows fix start menu reset undo"), ("Help", "bug report problem log feedback guide shortcuts keys new")]),
];

pub fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    SETTINGS.iter().flat_map(|(page, list)| {
        let glyph = page.info().3;
        list.iter().map(move |s| (glyph, s.0))
    })
}

#[derive(Clone, Copy)]
enum Hit {
    Setting(Page, &'static str),
    Part(&'static catalog::Def),
}

fn hits(words: &str) -> Vec<Hit> {
    let all = || SETTINGS.iter().flat_map(|(page, list)| list.iter().map(|(name, more)| (*page, *name, *more)));
    if words.trim().is_empty() {
        return COMMON.iter().filter_map(|c| all().find(|s| s.1 == *c)).map(|s| Hit::Setting(s.0, s.1)).collect();
    }
    let named = |name: &str| matches_words(&format!("{name} {}", tr(name)), words);
    let mut found: Vec<(bool, Hit)> = Vec::new();
    for (page, name, more) in all() {
        let place = page.info().1;
        if matches_words(&format!("{name} {} {more} {place} {}", tr(name), tr(place)), words) {
            found.push((!named(name), Hit::Setting(page, name)));
        }
    }
    for d in catalog::ALL.iter().filter(|d| matches_words(&format!("{} {} {} {}", d.name, tr(d.name), d.about, tr(d.about)), words)) {
        found.push((!named(d.name), Hit::Part(d)));
    }
    found.sort_by_key(|f| f.0);
    found.into_iter().map(|f| f.1).take(SHOWN).collect()
}

impl Studio {
    pub(super) fn open_finder(&mut self) {
        self.dialog = Some(Dialog::Find(String::new(), 0));
        self.kit.type_in(key_of("find-setting"));
    }

    fn turn_to(&mut self, page: Page) {
        if page.changes() && !self.page.changes() {
            self.home = self.tab().min(2);
        }
        self.go_to(page);
        self.sel = Selection { surface: None, module: None };
        self.inside = false;
        if page.changes() {
            self.sel.surface = self.profile.surfaces.iter().filter(|s| s.is_edge()).max_by_key(|s| s.enabled).map(|s| s.id.clone());
        }
    }

    pub(super) fn open_setting(&mut self, name: &str) {
        let known = SETTINGS.iter().find_map(|(page, list)| list.iter().find(|s| s.0 == name).map(|s| (*page, s.0)));
        if let Some((page, name)) = known.filter(|_| self.dialog.is_none()) {
            self.kit.stop_typing();
            self.turn_to(page);
            self.kit.seek = Some((name, true));
        }
    }

    pub(super) fn finder(&mut self, ui: &mut Ui, words: &mut String, chosen: &mut usize) -> bool {
        self.head(ui, "Find a setting", "");
        let key = ui.i.key.map(VIRTUAL_KEY);
        let r = ui.slot(38.0);
        if ui.edit_at(key_of("find-setting"), r, words, "Type a word, like taskbar or font", 40, &body(14.0), false) {
            *chosen = 0;
        }
        ui.gap(4.0);
        let list = hits(words);
        *chosen = match key {
            Some(VK_DOWN) => *chosen + 1,
            Some(VK_UP) => chosen.saturating_sub(1),
            _ => *chosen,
        }
        .min(list.len().saturating_sub(1));
        if list.is_empty() {
            ui.line("Nothing matches. Try another word", &body(13.0), Rect::new(ui.x, ui.y, ui.w, 30.0), MUTED);
        }
        let mut go = None;
        for (n, hit) in list.into_iter().enumerate() {
            let q = Rect::new(ui.x - 10.0, ui.y, ui.w + 20.0, ROW - 2.0);
            ui.y += ROW;
            let id = key_of(&("found", n));
            if ui.press(id, q) || (key == Some(VK_RETURN) && n == *chosen && !ui.k.ring_on_other(key_of("find-setting"))) {
                go = Some(hit);
            }
            ui.c.fill(q, 10.0, INK.with_alpha(if n == *chosen { 0.09 } else { 0.05 * ui.heat(id) }));
            let (glyph, name, place) = match hit {
                Hit::Setting(page, name) => (page.info().3, name, page.info().1),
                Hit::Part(d) => (d.icon, d.name, "Add a part"),
            };
            let accent = ui.k.accent;
            ui.glyph(glyph, 15.0, Rect::new(q.x + 8.0, q.y, 26.0, q.h), accent);
            ui.line(name, &body(13.5), Rect::new(q.x + 46.0, q.y, q.w - 176.0, q.h), INK);
            let small = body(12.0);
            let w = crate::gfx::text::measure(tr(place), &small, ui.c.scale, None).0.min(118.0);
            ui.line(place, &small, Rect::new(q.right() - 12.0 - w, q.y, w + 1.0, q.h), MUTED);
            ui.ring(id, q, 10.0);
        }
        if key == Some(VK_ESCAPE) {
            return false;
        }
        let Some(hit) = go else { return true };
        ui.i.key = None;
        ui.k.stop_typing();
        ui.k.again = true;
        match hit {
            Hit::Setting(page, name) => {
                self.turn_to(page);
                ui.k.seek = Some((name, true));
            }
            Hit::Part(d) => {
                self.turn_to(Page::Widgets);
                self.group = super::pages::POPULAR;
                self.finds[1] = tr(d.name).to_string();
            }
        }
        false
    }
}

pub(super) fn stand_in(page: Page, name: &str) -> Option<&'static str> {
    match (page, name) {
        (_, "Launcher on" | "Hide until pointed at") => None,
        (_, "Keep windows clear of it") => Some("Hide when a window covers it"),
        (_, "Hide when a window covers it") => Some("Hide until pointed at"),
        (Page::Launcher, _) => Some("Launcher on"),
        _ => None,
    }
}

#[cfg(test)]
pub(super) fn said() -> Vec<&'static str> {
    vec!["Find a setting", "Type a word, like taskbar or font", "Add a part", "Find a setting (Ctrl+K)", "This setup hides that setting right now"]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feeds::Feeds;
    use crate::gfx::{Canvas, Image};

    #[test]
    fn a_word_finds_the_setting() {
        let first = |q: &str| match hits(q).first() {
            Some(Hit::Setting(_, name)) => *name,
            Some(Hit::Part(d)) => d.kind,
            None => "",
        };
        assert_eq!((first("taskbar"), first("font"), first("dark mode"), first("steam")), ("Hide the Windows taskbar", "Type", "Windows colour mode", "games"));
        assert_eq!((first("autostart"), first("zzz")), ("Start with Windows", ""));
        assert_eq!(hits("").len(), SHOWN);
    }

    #[test]
    fn typing_and_enter_open_the_page() {
        let mut s = Studio::bare(Feeds::sample(), 1.0, crate::presets::all().into_iter().next().unwrap());
        s.size = (1120, 740);
        s.open_finder();
        let mut img = Image::blank(1120, 740);
        let mut send = |s: &mut Studio, i: Input| {
            let mut c = Canvas::new(&mut img.data, 1120, 740, 1.0).unwrap();
            s.compose(&mut c, Input { x: -1.0, y: -1.0, ..i });
        };
        let key = |k: VIRTUAL_KEY| Input { key: Some(k.0), ..Default::default() };
        send(&mut s, Input::default());
        "tiling".chars().for_each(|c| send(&mut s, Input { ch: Some(c), ..Default::default() }));
        send(&mut s, key(VK_DOWN));
        send(&mut s, key(VK_RETURN));
        assert!(s.dialog.is_none() && s.page == Page::Tiling && s.kit.seek == Some(("Gap between windows", true)));
        send(&mut s, Input::default());
        assert_eq!(s.kit.seek, Some(("Gap between windows", false)));
        send(&mut s, key(VK_DOWN));
        assert!(s.kit.seek.is_none());
        s.open_finder();
        send(&mut s, Input::default());
        send(&mut s, key(VK_ESCAPE));
        assert!(s.dialog.is_none());
        s.open_setting("Launcher on");
        assert!(s.page == Page::Launcher && s.kit.seek == Some(("Launcher on", true)));
        s.open_setting("No such thing");
        assert!(s.page == Page::Launcher);
    }

    #[test]
    fn a_hidden_setting_leads_to_the_one_that_hides_it() {
        let mut s = Studio::bare(Feeds::sample(), 1.0, crate::presets::all().into_iter().next().unwrap());
        s.size = (1120, 740);
        s.profile.launcher.enabled = false;
        let mut img = Image::blank(1120, 740);
        let mut look = |s: &mut Studio, page: Page, name: &'static str| {
            (s.page, s.kit.seek) = (page, Some((name, true)));
            for _ in 0..3 {
                let mut c = Canvas::new(&mut img.data, 1120, 740, 1.0).unwrap();
                s.compose(&mut c, Input { x: -1.0, y: -1.0, ..Default::default() });
            }
            s.kit.seek
        };
        let hidden = SETTINGS.iter().find(|p| p.0 == Page::Launcher).unwrap().1.iter().find(|n| n.0 != "Launcher on").unwrap().0;
        assert_eq!(look(&mut s, Page::Launcher, hidden), Some(("Launcher on", false)));
        assert!(s.toast.is_none());
        s.profile.surfaces.clear();
        s.sel.surface = None;
        s.home = 0;
        assert_eq!(look(&mut s, Page::Place, "Keep windows clear of it"), None);
        assert!(s.toast.is_some());
    }

    #[test]
    fn every_setting_is_where_the_search_says() {
        let profile = crate::presets::all().into_iter().next().unwrap();
        let mut s = Studio::bare(Feeds::sample(), 1.0, profile);
        s.size = (1120, 740);
        let mut img = Image::blank(1120, 740);
        let mut lost = Vec::new();
        for (page, list) in SETTINGS {
            s.page = page;
            s.sel.surface = s.profile.surfaces.iter().find(|x| page.changes() && x.is_edge()).map(|x| x.id.clone());
            for (name, _) in list {
                s.kit.seek = Some((name, true));
                let mut c = Canvas::new(&mut img.data, 1120, 740, 1.0).unwrap();
                s.compose(&mut c, Input { x: -1.0, y: -1.0, ..Default::default() });
                if s.kit.seek != Some((*name, false)) {
                    lost.push(*name);
                }
            }
        }
        assert!(lost.is_empty(), "{lost:?}");
    }
}
