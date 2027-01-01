use super::tidy::{self, GAP, SIDE};
use crate::catalog::{self, Input};
use crate::feeds::Feeds;
use crate::gfx::depth;
use crate::layout;
use crate::model::*;
use crate::presets::{bare, m, widget};

const A: Align = Align::Start;
const B: Align = Align::Center;
const C: Align = Align::End;
const WIDE: f32 = 344.0;
const HIGH: f32 = 164.0;

pub const PLANS: [(&str, &str); 10] = [
    ("Bar and dock", "A bar on top, a dock below, a clock"),
    ("Taskbar", "One bar below, like Windows"),
    ("Big clock", "The clock in the middle, little else"),
    ("Islands", "Small bubbles and a column on the right"),
    ("Side dock", "Your apps on the left edge"),
    ("Dashboard", "Widgets on both sides"),
    ("Work day", "To-do list, calendar and a timer"),
    ("Music", "The song and a visualizer"),
    ("Control room", "How your PC is doing"),
    ("Only a dock", "Nothing else in the way"),
];

#[derive(Default)]
struct Plan {
    edges: Vec<Surface>,
    left: Vec<Surface>,
    right: Vec<Surface>,
    free: Vec<Surface>,
}

fn status(clock: bool) -> Vec<Module> {
    let mut all = vec![m("network", C, &[]), m("volume", C, &[]), m("battery", C, &[]), m("tray", C, &[]), m("quick", C, &[]), m("notifications", C, &[])];
    if clock {
        all.push(m("clock", C, &[]));
    }
    all
}

pub fn top(clock: bool, media: bool) -> Surface {
    let mut modules = vec![m("launcher", A, &[]), m("title", A, &[])];
    if clock {
        modules.push(m("clock", B, &[]));
    }
    if media {
        modules.push(m("media", C, &[]));
    }
    modules.extend(status(false));
    Surface { id: new_id(), name: "Top bar".into(), thickness: 38.0, modules, ..Default::default() }
}

pub fn dock(more: bool) -> Surface {
    let mut modules = vec![m("apps", B, &[("icon", "40"), ("magnify", "30")])];
    if more {
        modules.insert(0, m("launcher", B, &[("size", "24")]));
        modules.extend([m("separator", B, &[("length", "30")]), m("folder", B, &[("size", "36")]), m("bin", B, &[("size", "24"), ("count", "false")])]);
    }
    Surface { id: new_id(), name: "Dock".into(), kind: Kind::Dock, edge: Edge::Bottom, length: Length::Fit, thickness: 64.0, edge_gap: 12.0, modules, ..Default::default() }
}

fn taskbar(own_clock: bool) -> Surface {
    let mut modules = vec![m("launcher", B, &[("size", "22")]), m("apps", B, &[("icon", "28"), ("indicator", "Line")])];
    modules.extend(status(own_clock));
    let style = Style { radius: Some(0.0), ..Default::default() };
    Surface { id: new_id(), name: "Taskbar".into(), edge: Edge::Bottom, thickness: 48.0, edge_gap: 0.0, side_gap: 0.0, style, modules, ..Default::default() }
}

fn card(name: &str, part: Module) -> Surface {
    widget(name, (C, A, 0.0, 0.0), (WIDE, HIGH), Style { padding: Some(18.0), ..Default::default() }, vec![part])
}

fn loose(name: &str, at: (Align, Align, f32, f32), size: (f32, f32), parts: Vec<Module>) -> Surface {
    widget(name, at, size, bare(), parts)
}

fn weather() -> Surface {
    card("Weather", m("weather", B, &[("layout", "Hours"), ("tone", "Colour")]))
}

fn song() -> Surface {
    card("Now playing", m("media", B, &[("layout", "Wide"), ("hide", "false")]))
}

fn month() -> Surface {
    card("Calendar", m("calendar", B, &[("cell", "36")]))
}

fn clock(size: &str, zone: Align) -> Module {
    m("clock", zone, &[("size", size), ("stack", "Stacked"), ("date", "Long"), ("weight", if size.len() < 3 { "Light" } else { "Bold" })])
}

fn draft(n: usize, paper: &Wallpaper) -> Plan {
    let hour = |size: &str| loose("Clock", (A, C, 56.0, 120.0), (560.0, 210.0), vec![clock(size, A)]);
    match n {
        1 => Plan { edges: vec![taskbar(true)], right: vec![weather(), month()], ..Default::default() },
        2 => {
            let deep = depth::has_front(paper);
            let mut big = clock("180", B);
            big.set("depth", deep);
            let mut bar = top(false, true);
            bar.style = bare();
            Plan { edges: vec![bar, dock(false)], free: vec![loose("Clock", (B, A, 0.0, 76.0), (1000.0, 290.0), vec![big])], ..Default::default() }
        }
        3 => {
            let bar = Surface { bubbles: true, thickness: 34.0, side_gap: 16.0, edge_gap: 10.0, ..top(true, false) };
            Plan { edges: vec![bar, dock(true)], right: vec![weather(), song(), card("Rings", m("rings", B, &[]))], ..Default::default() }
        }
        4 => {
            let mut side = dock(true);
            (side.edge, side.thickness) = (Edge::Left, 62.0);
            let mut bar = top(true, false);
            bar.modules.retain(|m| m.kind != "launcher");
            Plan { edges: vec![side, bar], right: vec![weather(), song()], ..Default::default() }
        }
        5 => Plan {
            edges: vec![top(true, false), dock(true)],
            left: vec![month(), card("To-do list", m("todo", A, &[("size", "15"), ("more", "true")]))],
            right: vec![weather(), song(), card("Rings", m("rings", B, &[])), card("Levels", m("levels", B, &[]))],
            ..Default::default()
        },
        6 => Plan {
            edges: vec![taskbar(false)],
            left: vec![card("Today", clock("76", A)), card("To-do list", m("todo", A, &[("size", "16"), ("more", "true")]))],
            right: vec![month(), card("Focus timer", m("timer", B, &[("size", "46"), ("rest", "5")]))],
            ..Default::default()
        },
        7 => Plan {
            edges: vec![top(false, false), dock(false)],
            left: vec![card("Now playing", m("media", B, &[("layout", "Player"), ("hide", "false")]))],
            free: vec![
                loose("Clock", (B, A, 0.0, 90.0), (700.0, 220.0), vec![clock("110", B)]),
                loose("Visualizer", (B, C, 0.0, 104.0), (820.0, 150.0), vec![m("visualizer", B, &[("width", "780"), ("height", "120"), ("bars", "64"), ("style", "Mirror")])]),
            ],
            ..Default::default()
        },
        8 => Plan {
            edges: vec![taskbar(true)],
            left: vec![card("My PC", m("specs", A, &[("size", "14")])), card("Busiest apps", m("busy", A, &[("size", "14"), ("count", "4")]))],
            right: vec![
                card("Rings", m("rings", B, &[("second", "GPU"), ("third", "Memory")])),
                card("Processor", m("monitor", A, &[("metric", "CPU"), ("style", "Filled graph"), ("width", "300")])),
                card("Graphics", m("monitor", A, &[("metric", "GPU"), ("style", "Filled graph"), ("width", "300")])),
                card("Internet", m("monitor", A, &[("metric", "Download"), ("style", "Filled graph"), ("width", "300")])),
            ],
            ..Default::default()
        },
        9 => {
            let mut one = dock(true);
            one.modules.extend([m("separator", B, &[("length", "30")]), m("quick", B, &[]), m("clock", B, &[("size", "15"), ("date", "Hidden")])]);
            Plan { edges: vec![one], ..Default::default() }
        }
        _ => Plan { edges: vec![top(true, true), dock(false)], free: vec![hour("116")], ..Default::default() },
    }
}

fn column(list: Vec<Surface>, right: bool, theme: &Theme, feeds: &Feeds, area: Rect, (from, to): (f32, f32)) -> Vec<Surface> {
    let mut list: Vec<Surface> = list;
    for s in &mut list {
        s.height = 60.0;
        tidy::fit(s, theme, feeds, false);
        if s.modules.iter().any(|m| !matches!(m.kind.as_str(), "calendar" | "todo" | "monitor" | "busy" | "specs")) {
            s.height = s.height.max(HIGH);
        }
    }
    let wide = list.iter().map(|s| s.width).fold(0.0, f32::max);
    let mut y = from;
    let mut out = Vec::new();
    for mut s in list {
        if y + s.height > to + 0.5 {
            continue;
        }
        s.width = wide;
        let x = if right { area.right() - SIDE - wide } else { area.x + SIDE };
        layout::set_widget_position(&mut s, area, x, y);
        if y + s.height / 2.0 < area.cy() {
            (s.anchor_y, s.offset_y) = (Align::Start, y - area.y);
        }
        y += s.height + GAP;
        out.push(s);
    }
    out
}

pub fn build(n: usize, theme: &Theme, paper: &Wallpaper, area: Rect, feeds: &Feeds) -> Vec<Surface> {
    let plan = draft(n, paper);
    let took = |edge: Edge| plan.edges.iter().filter(|s| s.edge == edge && s.length == Length::Fill).map(|s| s.thickness + s.edge_gap).fold(0.0, f32::max);
    let (above, below) = (took(Edge::Top), took(Edge::Bottom));
    let room = |t: f32| if t > 0.0 { t + 24.0 } else { SIDE };
    let span = (area.y + room(above), area.bottom() - room(below));
    let mut out = plan.edges;
    out.extend(column(plan.left, false, theme, feeds, area, span));
    out.extend(column(plan.right, true, theme, feeds, area, span));
    for mut s in plan.free {
        if area.w < 1500.0
            && let Some(c) = s.modules.iter_mut().find(|m| m.kind == "clock")
        {
            c.set("size", (c.num("size") * area.w / 1500.0).round());
        }
        s.width = s.width.min(area.w - 2.0 * SIDE);
        tidy::fit(&mut s, theme, feeds, false);
        out.push(s);
    }
    out
}

fn own_word(s: &catalog::Setting) -> bool {
    matches!(s.input, Input::Text | Input::Lines | Input::Apps | Input::Folder | Input::File | Input::Picture | Input::Hidden | Input::Code) || matches!(s.key, "units" | "hours24" | "start" | "remind" | "place" | "minutes" | "rest")
}

fn precious(m: &Module) -> bool {
    let kept = ["note", "photo", "custom", "script", "todo", "habits", "agenda", "news", "dates", "countdown", "text", "shortcut", "group"];
    kept.contains(&m.kind.as_str()) && ["text", "path", "code", "items", "link", "date", "target", "apps"].iter().any(|k| m.settings.get(*k).is_some_and(|v| !v.trim().is_empty()))
}

fn keep_words(into: &mut [Surface], from: &[Surface]) -> Vec<String> {
    let mut used = Vec::new();
    for m in into.iter_mut().flat_map(|s| &mut s.modules) {
        let many = matches!(m.kind.as_str(), "launcher" | "weather" | "clock");
        let alike = |o: &&Module| o.kind == m.kind && (many || !used.contains(&o.id)) && (m.kind != "monitor" || o.str("metric") == m.str("metric"));
        let Some(was) = from.iter().flat_map(|s| &s.modules).find(alike) else { continue };
        let Some(d) = catalog::find(&m.kind) else { continue };
        for s in d.settings.iter().filter(|s| own_word(s)) {
            if let Some(v) = was.settings.get(s.key) {
                m.set(s.key, v);
            }
        }
        used.push(was.id.clone());
    }
    used
}

pub fn wear(p: &mut Profile, mut list: Vec<Surface>) {
    list.iter_mut().for_each(|s| {
        s.id = new_id();
        s.modules.iter_mut().for_each(|m| m.id = new_id());
    });
    let used = keep_words(&mut list, &p.surfaces);
    if let Some(m) = p.surfaces.iter().find(|s| s.is_edge()).map(|s| s.monitor.clone()) {
        list.iter_mut().for_each(|s| s.monitor = m.clone());
    }
    let left = p.surfaces.iter().filter(|s| !s.is_edge() && s.modules.iter().any(|m| precious(m) && !used.contains(&m.id)));
    list.extend(left.cloned());
    p.surfaces = list;
    p.system.hide_taskbar = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::palettes;
    use crate::studio::stage::compose;

    #[test]
    fn every_plan_in_every_style_is_tidy() {
        let feeds = Feeds::sample();
        let mut wrong = Vec::new();
        let sizes = [(1920.0, 1080.0), (1536.0, 864.0), (1366.0, 768.0), (2560.0, 1080.0), (3440.0, 1440.0), (1280.0, 1024.0)];
        for (w, h) in sizes {
            let area = Rect::new(0.0, 0.0, w, h);
            for style in 0..palettes::FEELS.len() {
                for (n, name) in PLANS.iter().enumerate() {
                    let mut p = Profile::default();
                    palettes::feel(&mut p, style);
                    let list = build(n, &p.theme, &p.wallpaper, area, &feeds);
                    wear(&mut p, list);
                    crate::store::normalize(&mut p).unwrap();
                    let (_, placed) = compose(&p, (w / 8.0) as u32, (h / 8.0) as u32, area, &feeds, None, None, None, area);
                    let found = tidy::troubles(&p, &placed, area, area, &feeds, None);
                    if !found.is_empty() {
                        wrong.push(format!("{} {} on {w}x{h}: {found:?}", name.0, palettes::FEELS[style].0));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{} wrong: {:#?}", wrong.len(), &wrong[..wrong.len().min(30)]);
    }

    #[test]
    fn your_words_move_into_the_new_plan() {
        let mut p = crate::presets::velvet();
        let mut note = widget("Mine", (A, A, 0.0, 0.0), (300.0, 200.0), Style::default(), vec![m("todo", A, &[("items", "Feed the cat")])]);
        note.modules.push(m("weather", A, &[("city", "Lisbon")]));
        p.surfaces.push(note);
        p.surfaces.iter_mut().flat_map(|s| &mut s.modules).filter(|m| m.kind == "apps").for_each(|m| m.set("pinned", "One|Two"));
        let list = build(5, &p.theme, &p.wallpaper, Rect::new(0.0, 0.0, 1920.0, 1080.0), &Feeds::sample());
        wear(&mut p, list);
        let find = |kind: &str, key: &str| p.surfaces.iter().flat_map(|s| &s.modules).find(|m| m.kind == kind).map(|m| m.str(key).to_string()).unwrap_or_default();
        assert_eq!((find("todo", "items"), find("weather", "city"), find("apps", "pinned")), ("Feed the cat".into(), "Lisbon".into(), "One|Two".into()));
        assert!(!p.surfaces.iter().any(|s| s.name == "Mine"));
        let list = build(9, &p.theme, &p.wallpaper, Rect::new(0.0, 0.0, 1920.0, 1080.0), &Feeds::sample());
        wear(&mut p, list);
        assert!(p.surfaces.len() == 2 && p.surfaces[1].modules[0].str("items") == "Feed the cat");
    }
}
