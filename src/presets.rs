use crate::model::*;

pub fn m(kind: &str, zone: Align, set: &[(&str, &str)]) -> Module {
    let mut m = Module::new(kind);
    m.zone = zone;
    set.iter().for_each(|(k, v)| m.set(k, v));
    m
}

pub fn widget(name: &str, at: (Align, Align, f32, f32), size: (f32, f32), style: Style, modules: Vec<Module>) -> Surface {
    Surface {
        id: new_id(),
        name: name.into(),
        kind: Kind::Widget,
        anchor_x: at.0,
        anchor_y: at.1,
        offset_x: at.2,
        offset_y: at.3,
        width: size.0,
        height: size.1,
        reserve: false,
        style,
        modules,
        ..Default::default()
    }
}

pub fn bare() -> Style {
    Style { opacity: Some(0.0), border_width: Some(0.0), shadow: Some(0.0), blur: Some(Blur::None), ..Default::default() }
}

fn paper(art: ArtStyle, a: &str, b: &str, c: &str, seed: u32) -> Wallpaper {
    Wallpaper { mode: PaperMode::Art, art, a: a.into(), b: b.into(), c: c.into(), seed, ..Default::default() }
}

const A: Align = Align::Start;
const B: Align = Align::Center;
const C: Align = Align::End;

pub fn all() -> Vec<Profile> {
    vec![mac(false, true), mac(true, false), mac(false, false), alpenglow(), lagoon(), night_rice(), moss_rice(), owner(), owner_two(), clean(), velvet(), redline(), porcelain(), brass(), monolith(), afterglow(), nightdesk(), linen(), harbour(), carbon(), eclipse(), midtown(), polaris(), downpour(), atlas(), low_tide(), summit()]
}

fn owner() -> Profile {
    Profile {
        id: "preset-owner-1".into(),
        name: "Owner Setup #1".into(),
        author: "Luxury UI".into(),
        tagline: "Forest green bubbles, a tiled dock and a big clock".into(),
        theme: Theme {
            surface: "#101612".into(),
            surface_end: "#101612".into(),
            text: "#E8EDE6".into(),
            muted: "#B9C3BB".into(),
            accent: "#A6D189".into(),
            accent_end: "#A6D189".into(),
            border: "#29F7F4ED".into(),
            radius: 18.0,
            opacity: 0.8,
            shadow: 0.0,
            font: "Segoe UI".into(),
            number_font: "Segoe UI".into(),
            ..Default::default()
        },
        wallpaper: paper(ArtStyle::Peaks, "#070C09", "#263D2E", "#8FBF77", 21),
        system: System { hide_taskbar: true, active_border: "#A6D189".into(), ..Default::default() },
        surfaces: vec![
            Surface {
                id: new_id(),
                name: "Bar".into(),
                monitor: "all".into(),
                thickness: 24.0,
                edge_gap: 4.0,
                side_gap: 10.0,
                dodge: true,
                bubbles: true,
                style: Style { border_width: Some(0.0), radius: Some(16.0), gap: Some(3.0), ..Default::default() },
                modules: vec![
                    m("user", A, &[]),
                    m("separator", A, &[]),
                    m("title", A, &[("icon", "true"), ("app", "true")]),
                    m("clock", B, &[("hours24", "false"), ("order", "Date first"), ("zero", "true"), ("size", "13")]),
                    m("weather", B, &[("place", "false"), ("tone", "Colour"), ("size", "13")]),
                    m("tray", C, &[("icon", "Circle")]),
                    m("language", C, &[("letters", "Three")]),
                    m("bluetooth", C, &[]),
                    m("network", C, &[]),
                    m("volume", C, &[]),
                    m("battery", C, &[("hide", "false"), ("percent", "false")]),
                    m("notifications", C, &[]),
                    m("quick", C, &[("icon", "Sliders")]),
                ],
                ..Default::default()
            },
            Surface {
                id: new_id(),
                name: "Dock".into(),
                kind: Kind::Dock,
                monitor: "all".into(),
                edge: Edge::Bottom,
                length: Length::Fit,
                thickness: 56.0,
                dodge: true,
                tiles: true,
                style: Style { border_width: Some(0.0), padding: Some(8.0), gap: Some(8.0), ..Default::default() },
                modules: vec![
                    m("launcher", A, &[("icon", "Ring"), ("size", "28")]),
                    m("desk", A, &[("icon", "Windows"), ("size", "28")]),
                    m("apps", A, &[("pinned", "Microsoft.Windows.Explorer"), ("running", "false"), ("icon", "28"), ("spacing", "8")]),
                    m("media", B, &[("layout", "Tile"), ("hide", "false")]),
                    m("apps", B, &[("icon", "28"), ("spacing", "8")]),
                    m("bin", C, &[("icon", "Windows"), ("size", "28"), ("count", "false")]),
                ],
                ..Default::default()
            },
            widget("Clock", (C, A, 236.0, 172.0), (260.0, 160.0), Style { padding: Some(4.0), ..bare() }, vec![m("clock", B, &[("face", "Poster"), ("hours24", "false"), ("seconds", "true"), ("date", "Long"), ("size", "64")])]),
            widget("Now playing", (A, C, 2.0, 186.0), (350.0, 90.0), Style { padding: Some(11.0), ..Default::default() }, vec![m("media", A, &[("layout", "Card"), ("art", "false"), ("hide", "false")])]),
        ],
        ..Default::default()
    }
}

fn owner_two() -> Profile {
    Profile {
        id: "preset-owner-2".into(),
        name: "Owner Setup #2".into(),
        tagline: "The same layout under old trees and soft light".into(),
        wallpaper: paper(ArtStyle::Forest, "#050908", "#4A6F60", "#C3CF6E", 4),
        ..owner()
    }
}

pub fn clean() -> Profile {
    Profile {
        id: "preset-clean".into(),
        name: "Clean".into(),
        author: "Luxury UI".into(),
        tagline: "Just your icons on your own wallpaper".into(),
        theme: Theme {
            surface: "#1F1F22".into(),
            surface_end: "#1F1F22".into(),
            text: "#FFFFFF".into(),
            muted: "#C9C9CE".into(),
            accent: "#FFFFFF".into(),
            accent_end: "#FFFFFF".into(),
            border: "#1FFFFFFF".into(),
            radius: 10.0,
            opacity: 0.94,
            shadow: 0.35,
            number_font: "Segoe UI Variable Text".into(),
            ..Default::default()
        },
        system: System { hide_taskbar: true, ..Default::default() },
        surfaces: vec![Surface {
            id: new_id(),
            name: "Bar".into(),
            monitor: "all".into(),
            edge: Edge::Bottom,
            thickness: 48.0,
            edge_gap: 0.0,
            side_gap: 8.0,
            clear: true,
            modules: vec![
                m("launcher", B, &[("icon", "Tiles"), ("size", "22")]),
                m("apps", B, &[("icon", "26"), ("spacing", "10")]),
                m("tray", C, &[]),
                m("network", C, &[]),
                m("volume", C, &[]),
                m("battery", C, &[]),
                m("clock", C, &[("stack", "Stacked"), ("size", "13"), ("weight", "Regular")]),
                m("notifications", C, &[]),
            ],
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn mac_theme(dark: bool, glass: bool) -> Theme {
    let pick = |light: &str, night: &str| if dark { night } else { light }.to_string();
    let base = if glass {
        Theme { surface: pick("#2A3A5C", "#0E1016"), surface_end: pick("#2A3A5C", "#0E1016"), blur: Blur::Liquid, opacity: if dark { 0.2 } else { 0.08 }, frost: 0.34, radius: 32.0, shadow: 0.3, ..Default::default() }
    } else {
        Theme { surface: pick("#F6F6F8", "#1E1E22"), surface_end: pick("#F6F6F8", "#1E1E22"), opacity: 0.88, radius: 28.0, shadow: 0.35, ..Default::default() }
    };
    Theme {
        text: if glass { "#FFFFFF".into() } else { pick("#1D1D1F", "#F5F5F7") },
        muted: if glass { pick("#E3E8F4", "#CDCEDB") } else { pick("#5C5C63", "#A9A9B2") },
        accent: pick("#0A6CDB", "#4C9DFF"),
        accent_end: pick("#0A6CDB", "#4C9DFF"),
        border: pick("#59FFFFFF", "#2EFFFFFF"),
        number_font: "Segoe UI Variable Text".into(),
        ..base
    }
}

fn mac_paper(dark: bool, glass: bool) -> Wallpaper {
    if glass {
        let (a, b, c) = if dark { ("#020617", "#0B3FA8", "#8FB8E8") } else { ("#0634BC", "#38A0F0", "#EDF4F4") };
        return paper(ArtStyle::Swell, a, b, c, 9);
    }
    if dark { paper(ArtStyle::Petals, "#0C1038", "#6B3FD6", "#FF9A76", 5) } else { paper(ArtStyle::Petals, "#2B62D9", "#F2789F", "#FFE0B0", 5) }
}

fn mac_mode(dark: bool) -> ColorMode {
    if dark { ColorMode::Dark } else { ColorMode::Light }
}

pub fn is_dark(p: &Profile) -> bool {
    match p.system.color_mode {
        ColorMode::Light if is_liquid(p) => false,
        _ => crate::gfx::Color::hex(&p.theme.surface).readable() == crate::gfx::Color::WHITE,
    }
}

pub fn is_liquid(p: &Profile) -> bool {
    p.theme.blur == Blur::Liquid
}

pub fn mac(dark: bool, glass: bool) -> Profile {
    let theme = mac_theme(dark, glass);
    let plain = Style { accent: Some(theme.text.clone()), ..Default::default() };
    let card = |name: &str, x: f32, y: f32, size: (f32, f32), room: f32, part: Module| widget(name, (A, A, x, y), size, Style { padding: Some(room), ..Default::default() }, vec![part]);
    let (id, name, tagline) = match (glass, dark) {
        (true, _) => ("preset-mac-liquid", "Mac Liquid Glass", "Clear glass that bends your wallpaper"),
        (_, true) => ("preset-mac-dark", "Mac Dark", "A slim menu bar, a wide dock and round widgets"),
        _ => ("preset-mac-light", "Mac Light", "A slim menu bar, a wide dock and round widgets"),
    };
    let bar = Style { radius: Some(0.0), padding: Some(10.0), gap: Some(6.0), ..plain.clone() };
    let bar = if glass { bar } else { Style { border_width: Some(0.0), shadow: Some(0.0), opacity: Some(0.46), ..bar } };
    let dock = Style { radius: Some(22.0), padding: Some(8.0), gap: Some(3.0), ..plain };
    let dock = if glass { Style { surface: Some("#FFFFFF".into()), surface_end: Some("#FFFFFF".into()), opacity: Some(0.16), ..dock } } else { Style { opacity: Some(0.48), ..dock } };
    Profile {
        id: id.into(),
        name: name.into(),
        author: "Luxury UI".into(),
        tagline: tagline.into(),
        wallpaper: mac_paper(dark, glass),
        system: System { hide_taskbar: true, color_mode: mac_mode(dark), corners: Corners::Round, ..Default::default() },
        glance: Glance { place: GlancePlace::Top, ..Default::default() },
        launcher: Launcher { dim: false, ..Default::default() },
        surfaces: vec![
            Surface {
                id: new_id(),
                name: "Menu bar".into(),
                monitor: "all".into(),
                thickness: 30.0,
                edge_gap: 0.0,
                side_gap: 0.0,
                clear: glass,
                style: bar,
                modules: vec![
                    m("launcher", A, &[("size", "15")]),
                    m("title", A, &[("app", "true"), ("only", "true")]),
                    m("tray", C, &[]),
                    m("battery", C, &[]),
                    m("bluetooth", C, &[]),
                    m("network", C, &[]),
                    m("volume", C, &[]),
                    m("launcher", C, &[("icon", "Search"), ("size", "14")]),
                    m("quick", C, &[("icon", "Sliders")]),
                    m("clock", C, &[("order", "Date first"), ("size", "13.5"), ("weight", "SemiBold")]),
                ],
                ..Default::default()
            },
            Surface {
                id: new_id(),
                name: "Dock".into(),
                kind: Kind::Dock,
                edge: Edge::Bottom,
                length: Length::Fit,
                thickness: 64.0,
                edge_gap: 6.0,
                style: dock,
                modules: vec![
                    m("launcher", B, &[("icon", "Colours"), ("size", "46"), ("opens", "All apps, full screen")]),
                    m("apps", B, &[("icon", "46"), ("spacing", "3"), ("magnify", "50"), ("shape", "Rounded"), ("indicator", "Small dot")]),
                    m("separator", B, &[("length", "42"), ("space", "6")]),
                    m("folder", B, &[("size", "46")]),
                    m("bin", B, &[("icon", "Windows"), ("size", "46"), ("count", "false")]),
                ],
                ..Default::default()
            },
            card("Calendar", 24.0, 52.0, (200.0, 200.0), 15.0, m("calendar", B, &[("layout", "Compact"), ("cell", "24")])),
            card("Weather", 240.0, 52.0, (200.0, 200.0), 18.0, m("weather", B, &[("layout", "Square"), ("tone", "Colour")])),
            card("Now playing", 24.0, 268.0, (416.0, 192.0), 20.0, m("media", B, &[("layout", "Player"), ("hide", "false")])),
        ],
        theme,
        ..Default::default()
    }
}

pub fn mac_from(old: &Profile, glass: bool) -> Profile {
    let mut p = mac(is_dark(old), glass);
    let own = |kind: &str, key: &str| old.surfaces.iter().flat_map(|s| &s.modules).filter(|m| m.kind == kind).find_map(|m| m.settings.get(key)).cloned();
    for m in p.surfaces.iter_mut().flat_map(|s| &mut s.modules) {
        let keys: &[&str] = match m.kind.as_str() {
            "weather" => &["city", "units"],
            "clock" => &["hours24"],
            "calendar" => &["start"],
            _ => &[],
        };
        for key in keys {
            if let Some(v) = own(&m.kind, key) {
                m.set(key, v);
            }
        }
    }
    p.system.tiling = old.system.tiling.clone();
    p.system.hide_icons = old.system.hide_icons;
    p.launcher.clips = old.launcher.clips;
    p
}

pub fn mac_tone(p: &mut Profile, dark: bool) {
    let glass = is_liquid(p);
    let (new, was, old) = (mac_theme(dark, glass), mac_theme(!dark, glass), p.theme.clone());
    let opacity = if old.opacity == was.opacity { new.opacity } else { old.opacity };
    if p.wallpaper == mac_paper(!dark, glass) {
        p.wallpaper = mac_paper(dark, glass);
    }
    p.system.color_mode = mac_mode(dark);
    for s in p.surfaces.iter_mut().filter(|s| s.style.accent.as_ref() == Some(&old.text)) {
        s.style.accent = Some(new.text.clone());
    }
    p.theme = Theme { surface: new.surface, surface_end: new.surface_end, text: new.text, muted: new.muted, accent: new.accent, accent_end: new.accent_end, border: new.border, opacity, ..old };
}

pub fn velvet() -> Profile {
    Profile {
        id: "preset-velvet".into(),
        name: "Velvet Hour".into(),
        author: "Luxury UI".into(),
        tagline: "Floating bar, magnifying dock, rose light".into(),
        wallpaper: paper(ArtStyle::Silk, "#170C11", "#8C2F4C", "#FFBE94", 7),
        system: System { hide_taskbar: true, color_mode: ColorMode::Dark, borders: true, ..Default::default() },
        surfaces: vec![
            Surface {
                id: new_id(),
                name: "Top bar".into(),
                thickness: 38.0,
                modules: vec![
                    m("launcher", A, &[]),
                    m("title", A, &[]),
                    m("clock", B, &[]),
                    m("media", C, &[]),
                    m("monitor", C, &[]),
                    m("network", C, &[]),
                    m("volume", C, &[]),
                    m("battery", C, &[]),
                    m("tray", C, &[]),
                    m("quick", C, &[]),
                    m("notifications", C, &[]),
                ],
                ..Default::default()
            },
            Surface {
                id: new_id(),
                name: "Dock".into(),
                kind: Kind::Dock,
                edge: Edge::Bottom,
                length: Length::Fit,
                thickness: 64.0,
                edge_gap: 12.0,
                style: Style { radius: Some(22.0), ..Default::default() },
                modules: vec![m("apps", B, &[("icon", "38"), ("magnify", "35")])],
                ..Default::default()
            },
            widget("Hour", (A, C, 72.0, 150.0), (560.0, 200.0), bare(), vec![m("clock", A, &[("size", "116"), ("stack", "Stacked"), ("date", "Long"), ("weight", "Light")])]),
        ],
        ..Default::default()
    }
}

fn redline() -> Profile {
    Profile {
        id: "preset-redline".into(),
        name: "Redline".into(),
        author: "Luxury UI".into(),
        tagline: "Edge to edge, hard corners, live telemetry".into(),
        theme: Theme {
            surface: "#0B0A0A".into(),
            surface_end: "#0B0A0A".into(),
            text: "#F4F1EE".into(),
            muted: "#8A8380".into(),
            accent: "#FF3B2F".into(),
            accent_end: "#FF8A3D".into(),
            border: "#40FF3B2F".into(),
            radius: 0.0,
            opacity: 0.96,
            shadow: 0.0,
            font: "Bahnschrift".into(),
            hover: Hover::Glow,
            speed: 1.8,
            gap: 4.0,
            ..Default::default()
        },
        wallpaper: paper(ArtStyle::Horizon, "#070606", "#A3140C", "#FF7A2F", 3),
        system: System {
            hide_taskbar: true,
            color_mode: ColorMode::Dark,
            borders: true,
            active_border: "#FF3B2F".into(),
            inactive_border: "#2A2422".into(),
            corners: Corners::Square,
            ..Default::default()
        },
        launcher: Launcher { width: 720.0, ..Default::default() },
        surfaces: vec![
            Surface {
                id: new_id(),
                name: "Command strip".into(),
                edge: Edge::Bottom,
                thickness: 44.0,
                edge_gap: 0.0,
                side_gap: 0.0,
                modules: vec![
                    m("launcher", A, &[("icon", "Grid")]),
                    m("separator", A, &[]),
                    m("apps", A, &[("icon", "24"), ("indicator", "Line")]),
                    m("visualizer", B, &[("width", "220"), ("bars", "36")]),
                    m("media", B, &[]),
                    m("monitor", C, &[]),
                    m("monitor", C, &[("metric", "Memory")]),
                    m("separator", C, &[]),
                    m("volume", C, &[("percent", "true")]),
                    m("network", C, &[]),
                    m("battery", C, &[]),
                    m("clock", C, &[("seconds", "true"), ("date", "Hidden")]),
                    m("tray", C, &[]),
                    m("quick", C, &[]),
                    m("power", C, &[]),
                ],
                ..Default::default()
            },
            widget("Telemetry", (C, A, 48.0, 48.0), (300.0, 280.0), Style { padding: Some(20.0), gap: Some(18.0), ..Default::default() }, vec![
                m("monitor", A, &[("width", "258")]),
                m("monitor", A, &[("metric", "Memory"), ("width", "258")]),
                m("monitor", A, &[("metric", "Download"), ("width", "258")]),
            ]),
        ],
        ..Default::default()
    }
}

fn porcelain() -> Profile {
    Profile {
        id: "preset-porcelain".into(),
        name: "Porcelain".into(),
        author: "Luxury UI".into(),
        tagline: "Bright, quiet and glazed, with a side rail".into(),
        theme: Theme {
            surface: "#FFFFFF".into(),
            surface_end: "#F4EDEF".into(),
            text: "#2B1F26".into(),
            muted: "#80707A".into(),
            accent: "#B4325A".into(),
            accent_end: "#E58A5E".into(),
            border: "#1F2B1F26".into(),
            radius: 20.0,
            opacity: 0.9,
            shadow: 0.22,
            hover: Hover::Lift,
            motion: Motion::Spring,
            ..Default::default()
        },
        wallpaper: paper(ArtStyle::Glow, "#F3E4E4", "#E9A7AE", "#FFD9A8", 12),
        system: System {
            hide_taskbar: true,
            color_mode: ColorMode::Light,
            borders: true,
            active_border: "#B4325A".into(),
            inactive_border: "#DCCFD3".into(),
            corners: Corners::Round,
            ..Default::default()
        },
        launcher: Launcher { layout: LauncherLayout::Grid, width: 760.0, ..Default::default() },
        surfaces: vec![
            Surface {
                id: new_id(),
                name: "Side rail".into(),
                edge: Edge::Left,
                thickness: 62.0,
                edge_gap: 12.0,
                side_gap: 12.0,
                modules: vec![
                    m("launcher", A, &[("icon", "Home"), ("size", "20")]),
                    m("apps", B, &[("icon", "32")]),
                    m("volume", C, &[]),
                    m("network", C, &[]),
                    m("battery", C, &[]),
                    m("clock", C, &[("stack", "Stacked"), ("date", "Hidden"), ("size", "15")]),
                    m("tray", C, &[]),
                    m("quick", C, &[]),
                    m("power", C, &[]),
                ],
                ..Default::default()
            },
            widget("Month", (C, A, 48.0, 48.0), (264.0, 300.0), Style { padding: Some(18.0), ..Default::default() }, vec![m("calendar", B, &[])]),
            widget("Now playing", (C, C, 48.0, 48.0), (340.0, 110.0), Style { padding: Some(18.0), ..Default::default() }, vec![m("media", A, &[("hide", "false"), ("width", "210")])]),
        ],
        ..Default::default()
    }
}

fn brass() -> Profile {
    Profile {
        id: "preset-brass".into(),
        name: "Brass & Pine".into(),
        author: "Luxury UI".into(),
        tagline: "Members' club green with an analog clock".into(),
        theme: Theme {
            surface: "#12201A".into(),
            surface_end: "#0C1511".into(),
            text: "#F1E9D6".into(),
            muted: "#9DA893".into(),
            accent: "#D9A94E".into(),
            accent_end: "#F2D58B".into(),
            border: "#59D9A94E".into(),
            radius: 10.0,
            opacity: 0.93,
            shadow: 0.5,
            font: "Candara".into(),
            font_size: 14.0,
            hover: Hover::Glow,
            ..Default::default()
        },
        wallpaper: paper(ArtStyle::Dunes, "#08110D", "#1F5A40", "#D9A94E", 21),
        system: System {
            hide_taskbar: true,
            color_mode: ColorMode::Dark,
            borders: true,
            active_border: "#D9A94E".into(),
            inactive_border: "#23362C".into(),
            ..Default::default()
        },
        surfaces: vec![
            Surface {
                id: new_id(),
                name: "Mantel".into(),
                thickness: 42.0,
                edge_gap: 0.0,
                side_gap: 0.0,
                style: Style { radius: Some(0.0), ..Default::default() },
                modules: vec![
                    m("launcher", A, &[]),
                    m("apps", A, &[("icon", "24")]),
                    m("clock", B, &[("date", "Long")]),
                    m("weather", C, &[]),
                    m("volume", C, &[]),
                    m("network", C, &[]),
                    m("battery", C, &[]),
                    m("tray", C, &[]),
                    m("quick", C, &[]),
                    m("power", C, &[]),
                ],
                ..Default::default()
            },
            widget("Clock", (C, A, 56.0, 96.0), (260.0, 260.0), Style { radius: Some(130.0), ..Default::default() }, vec![m("clock", B, &[("face", "Analog"), ("size", "110"), ("seconds", "true")])]),
            widget("Month", (C, A, 54.0, 384.0), (264.0, 300.0), Style { padding: Some(18.0), ..Default::default() }, vec![m("calendar", B, &[])]),
        ],
        ..Default::default()
    }
}

fn monolith() -> Profile {
    Profile {
        id: "preset-monolith".into(),
        name: "Monolith".into(),
        author: "Luxury UI".into(),
        tagline: "One pill. Nothing else on screen".into(),
        theme: Theme {
            surface: "#161514".into(),
            surface_end: "#242220".into(),
            text: "#FFFFFF".into(),
            muted: "#9B9691".into(),
            accent: "#FFFFFF".into(),
            accent_end: "#CFC8C0".into(),
            border: "#26FFFFFF".into(),
            radius: 28.0,
            opacity: 1.0,
            shadow: 0.6,
            motion: Motion::Spring,
            hover: Hover::Lift,
            ..Default::default()
        },
        wallpaper: paper(ArtStyle::Glow, "#0E0D0C", "#3B3632", "#B9AA9A", 5),
        system: System { hide_taskbar: true, hide_icons: true, color_mode: ColorMode::Dark, corners: Corners::Round, ..Default::default() },
        surfaces: vec![Surface {
            id: new_id(),
            name: "Pill".into(),
            kind: Kind::Dock,
            edge: Edge::Bottom,
            length: Length::Fit,
            thickness: 56.0,
            edge_gap: 16.0,
            reserve: false,
            auto_hide: true,
            style: Style { padding: Some(16.0), ..Default::default() },
            modules: vec![
                m("launcher", A, &[]),
                m("separator", A, &[]),
                m("apps", B, &[("icon", "30"), ("magnify", "25")]),
                m("separator", C, &[]),
                m("media", C, &[]),
                m("volume", C, &[]),
                m("battery", C, &[]),
                m("clock", C, &[("stack", "Stacked"), ("size", "13")]),
                m("quick", C, &[]),
            ],
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn afterglow() -> Profile {
    Profile {
        id: "preset-afterglow".into(),
        name: "Afterglow".into(),
        author: "Luxury UI".into(),
        tagline: "Music first: a full-width visualizer at sunset".into(),
        theme: Theme {
            surface: "#241019".into(),
            surface_end: "#3A1620".into(),
            angle: 20.0,
            text: "#FFF1E8".into(),
            muted: "#C9A3A0".into(),
            accent: "#FF7E5F".into(),
            accent_end: "#FEB47B".into(),
            accent_border: true,
            radius: 18.0,
            opacity: 0.84,
            shadow: 0.4,
            hover: Hover::Glow,
            ..Default::default()
        },
        wallpaper: paper(ArtStyle::Horizon, "#1A0A18", "#B23A48", "#FFB37B", 9),
        system: System {
            hide_taskbar: true,
            hide_icons: true,
            color_mode: ColorMode::Dark,
            borders: true,
            active_border: "#FF7E5F".into(),
            inactive_border: "#40222B".into(),
            corners: Corners::Round,
            ..Default::default()
        },
        surfaces: vec![
            Surface {
                id: new_id(),
                name: "Dock".into(),
                kind: Kind::Dock,
                edge: Edge::Bottom,
                length: Length::Fit,
                thickness: 60.0,
                edge_gap: 14.0,
                modules: vec![
                    m("launcher", A, &[("size", "20")]),
                    m("apps", B, &[("icon", "36"), ("magnify", "30")]),
                    m("separator", C, &[]),
                    m("volume", C, &[]),
                    m("network", C, &[]),
                    m("battery", C, &[]),
                    m("clock", C, &[("date", "Hidden")]),
                    m("tray", C, &[]),
                    m("quick", C, &[]),
                ],
                ..Default::default()
            },
            widget("Sound", (B, C, 0.0, 120.0), (1000.0, 170.0), bare(), vec![m("visualizer", B, &[("width", "960"), ("height", "150"), ("bars", "72"), ("style", "Mirror")])]),
            widget("Now playing", (A, A, 64.0, 64.0), (360.0, 116.0), Style { padding: Some(20.0), ..Default::default() }, vec![m("media", A, &[("hide", "false"), ("width", "220")])]),
        ],
        ..Default::default()
    }
}

fn nightdesk() -> Profile {
    Profile {
        id: "preset-nightdesk".into(),
        name: "Night Desk".into(),
        author: "Luxury UI".into(),
        tagline: "A lamp, a list and a timer for late work".into(),
        theme: Theme {
            surface: "#1B1712".into(),
            surface_end: "#241D15".into(),
            text: "#F7EBD8".into(),
            muted: "#AC9B82".into(),
            accent: "#F0B35A".into(),
            accent_end: "#E58B4A".into(),
            border: "#33F0B35A".into(),
            radius: 16.0,
            opacity: 0.92,
            shadow: 0.45,
            ..Default::default()
        },
        wallpaper: paper(ArtStyle::Peaks, "#0F0C09", "#5A3517", "#F0B35A", 31),
        system: System { hide_taskbar: true, color_mode: ColorMode::Dark, borders: true, active_border: "#F0B35A".into(), inactive_border: "#33291D".into(), corners: Corners::Round, ..Default::default() },
        surfaces: vec![
            Surface {
                id: new_id(),
                name: "Shelf".into(),
                kind: Kind::Dock,
                edge: Edge::Bottom,
                length: Length::Fit,
                thickness: 58.0,
                edge_gap: 12.0,
                modules: vec![
                    m("launcher", A, &[("size", "18")]),
                    m("apps", B, &[("icon", "34")]),
                    m("separator", C, &[]),
                    m("timer", C, &[]),
                    m("volume", C, &[]),
                    m("network", C, &[]),
                    m("battery", C, &[]),
                    m("clock", C, &[("date", "Hidden")]),
                    m("tray", C, &[]),
                    m("quick", C, &[]),
                ],
                ..Default::default()
            },
            widget("Time in words", (A, A, 72.0, 64.0), (620.0, 90.0), bare(), vec![m("clock", A, &[("face", "Words"), ("size", "44"), ("date", "Hidden"), ("stack", "Stacked")])]),
            widget("Tonight", (A, A, 72.0, 176.0), (320.0, 190.0), Style { padding: Some(18.0), ..Default::default() }, vec![m("todo", A, &[("size", "15"), ("items", "Finish the slides\n[x] Answer Sam\nTidy the desktop\nRead one chapter")])]),
            widget("Month", (C, A, 64.0, 64.0), (264.0, 300.0), Style { padding: Some(18.0), ..Default::default() }, vec![m("calendar", B, &[])]),
        ],
        ..Default::default()
    }
}

fn eclipse() -> Profile {
    Profile {
        id: "preset-eclipse".into(),
        name: "Eclipse".into(),
        author: "Luxury UI".into(),
        tagline: "A dark planet, a big clock and your PC's specs".into(),
        theme: Theme {
            surface: "#0B1110".into(),
            surface_end: "#0F1A18".into(),
            text: "#EAF6F1".into(),
            muted: "#83A198".into(),
            accent: "#7FE3BF".into(),
            accent_end: "#D9F7C4".into(),
            border: "#267FE3BF".into(),
            radius: 14.0,
            opacity: 0.78,
            shadow: 0.4,
            ..Default::default()
        },
        wallpaper: paper(ArtStyle::Orbit, "#060909", "#1B6656", "#DDFFE8", 3),
        system: System { hide_taskbar: true, color_mode: ColorMode::Dark, borders: true, active_border: "#7FE3BF".into(), inactive_border: "#1C2B28".into(), corners: Corners::Round, screen_corners: 14.0, ..Default::default() },
        surfaces: vec![
            Surface {
                id: new_id(),
                name: "Orbit bar".into(),
                kind: Kind::Dock,
                edge: Edge::Bottom,
                length: Length::Fit,
                thickness: 54.0,
                edge_gap: 14.0,
                modules: vec![
                    m("launcher", A, &[("size", "17")]),
                    m("desktops", A, &[]),
                    m("separator", A, &[]),
                    m("apps", B, &[("icon", "30")]),
                    m("separator", C, &[]),
                    m("media", C, &[]),
                    m("volume", C, &[]),
                    m("network", C, &[]),
                    m("battery", C, &[]),
                    m("tray", C, &[]),
                    m("quick", C, &[]),
                ],
                ..Default::default()
            },
            widget("Clock", (A, A, 72.0, 64.0), (460.0, 190.0), bare(), vec![m("clock", A, &[("size", "104"), ("stack", "Stacked"), ("date", "Long")])]),
            widget("My PC", (A, C, 72.0, 104.0), (350.0, 210.0), Style { padding: Some(20.0), ..Default::default() }, vec![m("specs", A, &[])]),
            widget("Sound", (C, C, 72.0, 104.0), (360.0, 90.0), bare(), vec![m("visualizer", C, &[("width", "340"), ("height", "70"), ("bars", "40")])]),
        ],
        ..Default::default()
    }
}

fn midtown() -> Profile {
    let island = |name: &str, align: Align, modules: Vec<Module>| Surface {
        id: new_id(),
        name: name.into(),
        length: Length::Fit,
        align,
        thickness: 38.0,
        edge_gap: 12.0,
        side_gap: 14.0,
        modules,
        ..Default::default()
    };
    Profile {
        id: "preset-midtown".into(),
        name: "Midtown".into(),
        author: "Luxury UI".into(),
        tagline: "Three islands over a city that changes with the hour".into(),
        theme: Theme {
            surface: "#141226".into(),
            surface_end: "#1B1733".into(),
            text: "#F1EEFF".into(),
            muted: "#9A93C4".into(),
            accent: "#A99BFF".into(),
            accent_end: "#FF9FC0".into(),
            border: "#2EA99BFF".into(),
            radius: 19.0,
            opacity: 0.84,
            shadow: 0.35,
            music: true,
            ..Default::default()
        },
        wallpaper: Wallpaper { daylight: true, ..paper(ArtStyle::City, "#0B0A1C", "#4A3E9E", "#FFB489", 5) },
        system: System { hide_taskbar: true, color_mode: ColorMode::Dark, borders: true, active_border: "#A99BFF".into(), inactive_border: "#262140".into(), corners: Corners::Round, dim: 0.25, ..Default::default() },
        surfaces: vec![
            island("Left island", A, vec![m("launcher", A, &[("size", "16")]), m("desktops", A, &[]), m("title", A, &[])]),
            island("Middle island", B, vec![m("clock", B, &[]), m("separator", B, &[]), m("media", B, &[])]),
            island("Right island", C, vec![m("weather", C, &[]), m("volume", C, &[]), m("network", C, &[]), m("battery", C, &[]), m("tray", C, &[]), m("quick", C, &[])]),
            Surface {
                id: new_id(),
                name: "Dock".into(),
                kind: Kind::Dock,
                edge: Edge::Bottom,
                length: Length::Fit,
                thickness: 60.0,
                edge_gap: 14.0,
                modules: vec![m("apps", B, &[("icon", "36"), ("magnify", "30")])],
                ..Default::default()
            },
            widget("Clock", (A, A, 64.0, 120.0), (520.0, 230.0), bare(), vec![m("clock", A, &[("size", "132"), ("stack", "Stacked"), ("date", "Long"), ("weight", "Bold")])]),
            widget("Forecast", (C, A, 48.0, 96.0), (320.0, 220.0), Style { padding: Some(18.0), ..Default::default() }, vec![m("weather", A, &[("forecast", "true"), ("size", "34")])]),
        ],
        ..Default::default()
    }
}

fn polaris() -> Profile {
    Profile {
        id: "preset-polaris".into(),
        name: "Polaris".into(),
        author: "Luxury UI".into(),
        tagline: "Northern lights, a centred clock and a quiet dock".into(),
        theme: Theme {
            surface: "#0B1A20".into(),
            surface_end: "#10242A".into(),
            text: "#EAFBF6".into(),
            muted: "#A3C7C1".into(),
            accent: "#5CF2B8".into(),
            accent_end: "#B79CFF".into(),
            border: "#265CF2B8".into(),
            radius: 18.0,
            opacity: 0.72,
            shadow: 0.35,
            ..Default::default()
        },
        wallpaper: paper(ArtStyle::Aurora, "#050B18", "#149A78", "#C9A2FF", 11),
        system: System { hide_taskbar: true, color_mode: ColorMode::Dark, borders: true, active_border: "#5CF2B8".into(), inactive_border: "#1A2F33".into(), corners: Corners::Round, screen_corners: 16.0, ..Default::default() },
        launcher: Launcher { layout: LauncherLayout::Grid, width: 760.0, ..Default::default() },
        surfaces: vec![
            Surface {
                id: new_id(),
                name: "Dock".into(),
                kind: Kind::Dock,
                edge: Edge::Bottom,
                length: Length::Fit,
                thickness: 62.0,
                edge_gap: 14.0,
                modules: vec![
                    m("launcher", A, &[("size", "18")]),
                    m("separator", A, &[]),
                    m("apps", B, &[("icon", "36"), ("magnify", "30")]),
                    m("separator", C, &[]),
                    m("volume", C, &[]),
                    m("network", C, &[]),
                    m("battery", C, &[]),
                    m("tray", C, &[]),
                    m("quick", C, &[]),
                ],
                ..Default::default()
            },
            widget("Clock", (B, A, 0.0, 92.0), (760.0, 210.0), bare(), vec![m("clock", B, &[("size", "128"), ("stack", "Stacked"), ("date", "Long"), ("weight", "Light")])]),
            widget("Day", (B, A, 0.0, 306.0), (420.0, 40.0), bare(), vec![m("progress", B, &[("span", "Day"), ("width", "260")])]),
            widget("Forecast", (A, C, 48.0, 104.0), (300.0, 210.0), Style { padding: Some(18.0), ..Default::default() }, vec![m("weather", A, &[("forecast", "true"), ("size", "32")])]),
            widget("Now playing", (C, C, 48.0, 104.0), (300.0, 110.0), Style { padding: Some(18.0), ..Default::default() }, vec![m("media", A, &[("width", "170")])]),
        ],
        ..Default::default()
    }
}

fn downpour() -> Profile {
    Profile {
        id: "preset-downpour".into(),
        name: "Downpour".into(),
        author: "Luxury UI".into(),
        tagline: "City lights through a wet window, with your music on it".into(),
        theme: Theme {
            surface: "#151019".into(),
            surface_end: "#1F1522".into(),
            text: "#FBF1EC".into(),
            muted: "#A9929F".into(),
            accent: "#FFB25E".into(),
            accent_end: "#FF5F86".into(),
            border: "#2EFFB25E".into(),
            radius: 14.0,
            opacity: 0.68,
            blur: Blur::Acrylic,
            shadow: 0.4,
            music: true,
            ..Default::default()
        },
        wallpaper: paper(ArtStyle::Rain, "#080711", "#8E1F55", "#FF8F45", 23),
        system: System { hide_taskbar: true, color_mode: ColorMode::Dark, borders: true, active_border: "#FFB25E".into(), inactive_border: "#2A1F2B".into(), corners: Corners::Round, ..Default::default() },
        surfaces: vec![
            Surface {
                id: new_id(),
                name: "Right rail".into(),
                edge: Edge::Right,
                thickness: 60.0,
                edge_gap: 12.0,
                side_gap: 12.0,
                modules: vec![
                    m("launcher", A, &[("size", "18")]),
                    m("desktops", A, &[]),
                    m("apps", B, &[("icon", "32")]),
                    m("volume", C, &[]),
                    m("network", C, &[]),
                    m("battery", C, &[]),
                    m("clock", C, &[("stack", "Stacked"), ("date", "Hidden"), ("size", "15")]),
                    m("tray", C, &[]),
                    m("quick", C, &[]),
                ],
                ..Default::default()
            },
            widget("Words", (A, A, 72.0, 72.0), (760.0, 140.0), bare(), vec![m("clock", A, &[("face", "Words"), ("size", "56"), ("stack", "Stacked"), ("date", "Long")])]),
            widget("Sound", (A, C, 72.0, 210.0), (560.0, 120.0), bare(), vec![m("visualizer", A, &[("style", "Mirror"), ("width", "520"), ("height", "100"), ("bars", "56")])]),
            widget("Now playing", (A, C, 72.0, 72.0), (400.0, 116.0), Style { padding: Some(18.0), ..Default::default() }, vec![m("media", A, &[("hide", "false"), ("width", "260")])]),
        ],
        ..Default::default()
    }
}

fn atlas() -> Profile {
    Profile {
        id: "preset-atlas".into(),
        name: "Atlas".into(),
        author: "Luxury UI".into(),
        tagline: "A walking map on the wall, with the week and the weather".into(),
        theme: Theme {
            surface: "#F6F0E2".into(),
            surface_end: "#F6F0E2".into(),
            text: "#2B2A22".into(),
            muted: "#6E6A58".into(),
            accent: "#B4512E".into(),
            accent_end: "#B4512E".into(),
            border: "#33594E36".into(),
            radius: 8.0,
            opacity: 0.96,
            shadow: 0.18,
            hover: Hover::Lift,
            ..Default::default()
        },
        wallpaper: paper(ArtStyle::Contours, "#F1EAD8", "#C9CFAE", "#A86A44", 5),
        system: System { hide_taskbar: true, color_mode: ColorMode::Light, borders: true, active_border: "#B4512E".into(), inactive_border: "#D8D0BA".into(), corners: Corners::Small, ..Default::default() },
        surfaces: vec![
            Surface {
                id: new_id(),
                name: "Legend".into(),
                edge: Edge::Bottom,
                thickness: 46.0,
                edge_gap: 0.0,
                side_gap: 0.0,
                style: Style { radius: Some(0.0), ..Default::default() },
                modules: vec![
                    m("launcher", A, &[("size", "18")]),
                    m("apps", A, &[("icon", "28"), ("indicator", "Line")]),
                    m("title", B, &[]),
                    m("volume", C, &[]),
                    m("network", C, &[]),
                    m("battery", C, &[]),
                    m("clock", C, &[]),
                    m("tray", C, &[]),
                    m("quick", C, &[]),
                ],
                ..Default::default()
            },
            widget("Month", (C, A, 40.0, 40.0), (280.0, 290.0), Style { padding: Some(18.0), ..Default::default() }, vec![m("calendar", A, &[])]),
            widget("Weather", (C, A, 40.0, 346.0), (280.0, 200.0), Style { padding: Some(18.0), ..Default::default() }, vec![m("weather", A, &[("forecast", "true"), ("size", "32")])]),
        ],
        ..Default::default()
    }
}

fn alpenglow() -> Profile {
    let card = |name: &str, side: Align, part: Module| widget(name, (side, C, 36.0, 28.0), (344.0, 164.0), Style { padding: Some(18.0), ..Default::default() }, vec![part]);
    Profile {
        id: "preset-alpenglow".into(),
        name: "Alpenglow".into(),
        author: "Luxury UI".into(),
        tagline: "A clock behind snowy mountains, in the last warm light".into(),
        theme: Theme {
            surface: "#1A1230".into(),
            surface_end: "#33203F".into(),
            angle: 60.0,
            text: "#FFF4EC".into(),
            muted: "#D3BACB".into(),
            accent: "#FFB98C".into(),
            accent_end: "#FF7D9C".into(),
            border: "#33FFD9C2".into(),
            border_width: 1.0,
            radius: 22.0,
            opacity: 0.52,
            blur: Blur::Acrylic,
            shadow: 0.35,
            ..Default::default()
        },
        wallpaper: paper(ArtStyle::Alps, "#0B0D27", "#A04A7E", "#FFC08E", 7),
        system: System { hide_taskbar: true, hide_icons: true, color_mode: ColorMode::Dark, borders: true, active_border: "#FFB98C".into(), inactive_border: "#3A2748".into(), corners: Corners::Round, ..Default::default() },
        surfaces: vec![
            Surface {
                id: new_id(),
                name: "Top bar".into(),
                thickness: 34.0,
                edge_gap: 4.0,
                side_gap: 14.0,
                style: bare(),
                modules: vec![
                    m("launcher", A, &[]),
                    m("title", A, &[]),
                    m("volume", C, &[]),
                    m("network", C, &[]),
                    m("battery", C, &[]),
                    m("tray", C, &[]),
                    m("quick", C, &[]),
                    m("notifications", C, &[]),
                ],
                ..Default::default()
            },
            widget("Clock", (B, A, 0.0, 36.0), (1000.0, 300.0), bare(), vec![m("clock", B, &[("size", "200"), ("stack", "Stacked"), ("date", "Long"), ("weight", "Bold"), ("depth", "true")])]),
            card("Weather", A, m("weather", B, &[("layout", "Hours"), ("tone", "Colour")])),
            card("Now playing", C, m("media", B, &[("layout", "Wide"), ("hide", "false")])),
            Surface {
                id: new_id(),
                name: "Dock".into(),
                kind: Kind::Dock,
                edge: Edge::Bottom,
                length: Length::Fit,
                thickness: 68.0,
                edge_gap: 28.0,
                style: Style { radius: Some(24.0), padding: Some(12.0), ..Default::default() },
                modules: vec![m("apps", B, &[("icon", "44"), ("magnify", "30")])],
                ..Default::default()
            },
        ],
        ..Default::default()
    }
}

fn lagoon() -> Profile {
    let card = |name: &str, x: f32, y: f32, w: f32, part: Module| widget(name, (B, B, x, y), (w, 164.0), Style::default(), vec![part]);
    Profile {
        id: "preset-lagoon".into(),
        name: "Lagoon".into(),
        author: "Luxury UI".into(),
        tagline: "Everything on one glass board, over clear green water".into(),
        theme: Theme {
            surface: "#0E5A52".into(),
            surface_end: "#0A3B45".into(),
            angle: 70.0,
            text: "#FFFFFF".into(),
            muted: "#C4FFFFFF".into(),
            accent: "#FFFFFF".into(),
            accent_end: "#FFFFFF".into(),
            border: "#42FFFFFF".into(),
            border_width: 1.0,
            radius: 28.0,
            opacity: 0.5,
            blur: Blur::Liquid,
            frost: 0.62,
            shadow: 0.24,
            number_font: "Segoe UI Variable Display".into(),
            font_size: 13.0,
            padding: 18.0,
            gap: 8.0,
            motion: Motion::Spring,
            ..Default::default()
        },
        wallpaper: paper(ArtStyle::Reef, "#032436", "#14A287", "#EAFFF4", 11),
        system: System { hide_taskbar: true, hide_icons: true, color_mode: ColorMode::Dark, borders: true, active_border: "#7FE8CF".into(), inactive_border: "#14474A".into(), corners: Corners::Round, ..Default::default() },
        surfaces: vec![
            Surface {
                id: new_id(),
                name: "Top pills".into(),
                thickness: 30.0,
                edge_gap: 6.0,
                side_gap: 12.0,
                bubbles: true,
                style: Style { surface: Some("#073B3A".into()), surface_end: Some("#073B3A".into()), opacity: Some(0.62), border_width: Some(0.0), shadow: Some(0.0), blur: Some(Blur::None), radius: Some(15.0), ..Default::default() },
                modules: vec![
                    m("launcher", A, &[("size", "14")]),
                    m("title", A, &[]),
                    m("weather", A, &[("place", "false"), ("size", "13")]),
                    m("monitor", A, &[("metric", "Network")]),
                    m("clock", B, &[("size", "13")]),
                    m("media", C, &[("art", "false"), ("controls", "false")]),
                    m("volume", C, &[]),
                    m("network", C, &[]),
                    m("battery", C, &[]),
                    m("quick", C, &[("icon", "Sliders")]),
                    m("notifications", C, &[]),
                ],
                ..Default::default()
            },
            widget("Search", (B, B, 0.0, -302.0), (344.0, 52.0), Style { padding: Some(7.0), radius: Some(26.0), ..Default::default() }, vec![m("search", B, &[("text", "Search this PC")])]),
            card("Today", -356.0, -182.0, 344.0, m("calendar", B, &[("layout", "Day")])),
            card("Clock", 0.0, -182.0, 344.0, m("clock", B, &[("size", "78"), ("stack", "Stacked"), ("date", "Long"), ("weight", "Bold"), ("depth", "true")])),
            card("Now playing", 356.0, -182.0, 344.0, m("media", B, &[("layout", "Wide"), ("hide", "false")])),
            card("Sound and light", -356.0, -6.0, 344.0, m("levels", B, &[])),
            card("Moon", -90.0, -6.0, 164.0, m("moon", B, &[("size", "82")])),
            card("Sun", 90.0, -6.0, 164.0, m("sun", B, &[])),
            card("Weather", 356.0, -6.0, 344.0, m("weather", B, &[("layout", "Hours")])),
            card("My PC", -356.0, 170.0, 344.0, m("rings", B, &[])),
            card("Time gone by", 0.0, 170.0, 344.0, m("rings", B, &[("first", "Day"), ("second", "Month"), ("third", "Year")])),
            card("Elsewhere", 356.0, 170.0, 344.0, m("clocks", B, &[])),
            Surface {
                id: new_id(),
                name: "Dock".into(),
                kind: Kind::Dock,
                edge: Edge::Bottom,
                length: Length::Fit,
                thickness: 62.0,
                edge_gap: 10.0,
                style: Style { radius: Some(24.0), padding: Some(12.0), ..Default::default() },
                modules: vec![
                    m("apps", B, &[("icon", "42"), ("magnify", "30")]),
                    m("separator", B, &[("length", "30")]),
                    m("tray", B, &[]),
                    m("bin", B, &[("size", "18")]),
                ],
                ..Default::default()
            },
        ],
        ..Default::default()
    }
}

fn night_rice() -> Profile {
    let pane = |name: &str, x: f32, y: f32, w: f32, h: f32, parts: Vec<Module>| Surface { framed: true, ..widget(name, (B, B, x, y), (w, h), Style::default(), parts) };
    let lit = |s: Surface| Surface { style: Style { border: Some("#C3A6FF".into()), ..s.style.clone() }, ..s };
    Profile {
        id: "preset-night-rice".into(),
        name: "Night Rice".into(),
        author: "Luxury UI".into(),
        tagline: "Tiled windows, pastel panes and pixel hills, like a Linux desktop somebody spent weeks on".into(),
        theme: Theme {
            surface: "#15141F".into(),
            surface_end: "#15141F".into(),
            text: "#E4E1F5".into(),
            muted: "#8E8AAB".into(),
            accent: "#C3A6FF".into(),
            accent_end: "#FFA6C9".into(),
            border: "#4A4666".into(),
            border_width: 1.5,
            radius: 14.0,
            opacity: 0.86,
            shadow: 0.35,
            font: "Cascadia Mono".into(),
            number_font: "Cascadia Mono".into(),
            font_size: 12.5,
            padding: 24.0,
            motion: Motion::Spring,
            ..Default::default()
        },
        wallpaper: paper(ArtStyle::Pixels, "#0E0C1B", "#6A54B5", "#FFC4CF", 16),
        system: System {
            hide_taskbar: true,
            hide_icons: true,
            color_mode: ColorMode::Dark,
            borders: true,
            active_border: "#C3A6FF".into(),
            inactive_border: "#2C2940".into(),
            corners: Corners::Round,
            tiling: Tiling { auto: true, shortcuts: true, gap: 12.0, ..Default::default() },
            ..Default::default()
        },
        launcher: Launcher { width: 620.0, ..Default::default() },
        surfaces: vec![
            Surface {
                id: new_id(),
                name: "Status bar".into(),
                thickness: 38.0,
                edge_gap: 10.0,
                side_gap: 12.0,
                paints: Paints::Words,
                style: Style { padding: Some(10.0), border_width: Some(0.0), opacity: Some(0.92), ..Default::default() },
                modules: vec![
                    m("launcher", A, &[("size", "15")]),
                    m("desktops", A, &[("size", "9")]),
                    m("title", A, &[]),
                    m("apps", B, &[("icon", "22"), ("indicator", "Line")]),
                    m("monitor", C, &[("metric", "Network")]),
                    m("monitor", C, &[("style", "Text")]),
                    m("monitor", C, &[("metric", "Memory"), ("style", "Text")]),
                    m("volume", C, &[("percent", "true")]),
                    m("battery", C, &[]),
                    m("clock", C, &[("size", "13")]),
                    m("tray", C, &[]),
                    m("quick", C, &[]),
                ],
                ..Default::default()
            },
            lit(pane("fetch", -262.0, -150.0, 512.0, 212.0, vec![m("specs", A, &[("mark", "true"), ("size", "13")])])),
            pane("clock", 262.0, -186.0, 512.0, 140.0, vec![m("clock", B, &[("size", "64"), ("stack", "Stacked"), ("date", "Hidden"), ("seconds", "true"), ("weight", "Bold")])]),
            pane("sound", 262.0, -2.0, 512.0, 204.0, vec![m("visualizer", B, &[("width", "460"), ("height", "140"), ("bars", "38")])]),
            pane("music", -262.0, 44.0, 512.0, 152.0, vec![m("media", B, &[("layout", "Wide"), ("hide", "false")])]),
            pane("load", 262.0, 194.0, 512.0, 164.0, vec![m("rings", B, &[("fourth", "Day"), ("size", "68")])]),
            pane("time", -262.0, 204.0, 512.0, 144.0, vec![m("progress", A, &[("span", "Day"), ("width", "460")]), m("spacer", A, &[("size", "4")]), m("progress", A, &[("width", "460")])]),
        ],
        ..Default::default()
    }
}

fn moss_rice() -> Profile {
    let pane = |name: &str, at: (Align, Align, f32, f32), size: (f32, f32), parts: Vec<Module>| Surface { framed: true, ..widget(name, at, size, Style::default(), parts) };
    Profile {
        id: "preset-moss-rice".into(),
        name: "Moss Rice".into(),
        author: "Luxury UI".into(),
        tagline: "Linux again, in moss: tiled windows, colour blocks down the side and a clock in words".into(),
        theme: Theme {
            surface: "#1D201A".into(),
            surface_end: "#1D201A".into(),
            text: "#EDE3C8".into(),
            muted: "#BDB594".into(),
            accent: "#B4C46C".into(),
            accent_end: "#E8B55A".into(),
            border: "#565A45".into(),
            border_width: 1.5,
            radius: 5.0,
            opacity: 0.93,
            shadow: 0.25,
            font: "Cascadia Mono".into(),
            number_font: "Cascadia Mono".into(),
            font_size: 12.5,
            padding: 24.0,
            gap: 8.0,
            ..Default::default()
        },
        wallpaper: paper(ArtStyle::Pixels, "#12140F", "#6F7F4A", "#F2D595", 4),
        system: System {
            hide_taskbar: true,
            hide_icons: true,
            color_mode: ColorMode::Dark,
            borders: true,
            active_border: "#B4C46C".into(),
            inactive_border: "#33372B".into(),
            corners: Corners::Square,
            tiling: Tiling { auto: true, shortcuts: true, gap: 10.0, ..Default::default() },
            ..Default::default()
        },
        launcher: Launcher { width: 620.0, ..Default::default() },
        surfaces: vec![
            Surface {
                id: new_id(),
                name: "Column".into(),
                edge: Edge::Left,
                thickness: 46.0,
                edge_gap: 12.0,
                side_gap: 12.0,
                bubbles: true,
                paints: Paints::Bubbles,
                style: Style { border_width: Some(0.0), shadow: Some(0.0), ..Default::default() },
                modules: vec![
                    m("launcher", A, &[("size", "18")]),
                    m("desktops", A, &[("style", "Numbers"), ("size", "8")]),
                    m("apps", B, &[("icon", "28"), ("indicator", "Line")]),
                    m("volume", C, &[]),
                    m("network", C, &[]),
                    m("battery", C, &[]),
                    m("clock", C, &[("date", "Hidden"), ("size", "13")]),
                    m("tray", C, &[]),
                    m("quick", C, &[]),
                ],
                ..Default::default()
            },
            widget("Clock", (A, A, 104.0, 64.0), (760.0, 260.0), bare(), vec![m("clock", A, &[("face", "Words"), ("size", "68"), ("stack", "Stacked"), ("date", "Long"), ("weight", "Bold")])]),
            pane("weather", (C, A, 40.0, 40.0), (400.0, 184.0), vec![m("weather", B, &[("layout", "Hours")])]),
            pane("fetch", (C, C, 40.0, 40.0), (400.0, 196.0), vec![m("specs", A, &[("size", "12.5")])]),
            pane("music", (C, C, 40.0, 248.0), (400.0, 156.0), vec![m("media", B, &[("layout", "Wide"), ("hide", "false")])]),
        ],
        ..Default::default()
    }
}

fn summit() -> Profile {
    Profile {
        id: "preset-summit".into(),
        name: "Summit".into(),
        author: "Luxury UI".into(),
        tagline: "Copper contour lines at night, a side dock and your PC at a glance".into(),
        theme: Theme {
            surface: "#14181C".into(),
            surface_end: "#1A1F24".into(),
            text: "#F2ECE4".into(),
            muted: "#9A9C9C".into(),
            accent: "#E39A5F".into(),
            accent_end: "#F2C48D".into(),
            border: "#2EE39A5F".into(),
            radius: 14.0,
            opacity: 0.86,
            shadow: 0.35,
            ..Default::default()
        },
        wallpaper: paper(ArtStyle::Contours, "#0C0F12", "#232C33", "#C07A48", 12),
        system: System { hide_taskbar: true, color_mode: ColorMode::Dark, borders: true, active_border: "#E39A5F".into(), inactive_border: "#262C31".into(), corners: Corners::Round, ..Default::default() },
        surfaces: vec![
            Surface {
                id: new_id(),
                name: "Side dock".into(),
                edge: Edge::Left,
                thickness: 60.0,
                edge_gap: 12.0,
                side_gap: 12.0,
                modules: vec![
                    m("launcher", A, &[("size", "18")]),
                    m("apps", B, &[("icon", "34")]),
                    m("volume", C, &[]),
                    m("network", C, &[]),
                    m("battery", C, &[]),
                    m("tray", C, &[]),
                    m("quick", C, &[]),
                ],
                ..Default::default()
            },
            widget("Clock", (C, A, 64.0, 56.0), (520.0, 170.0), bare(), vec![m("clock", C, &[("size", "96"), ("stack", "Stacked"), ("date", "Long"), ("weight", "Light")])]),
            widget("My PC", (C, C, 56.0, 56.0), (340.0, 220.0), Style { padding: Some(20.0), ..Default::default() }, vec![m("specs", A, &[])]),
        ],
        ..Default::default()
    }
}

fn low_tide() -> Profile {
    Profile {
        id: "preset-low-tide".into(),
        name: "Low Tide".into(),
        author: "Luxury UI".into(),
        tagline: "Moonlight on the water and almost nothing else".into(),
        theme: Theme {
            surface: "#0C111C".into(),
            surface_end: "#0C111C".into(),
            text: "#EEF2F8".into(),
            muted: "#94A2B8".into(),
            accent: "#C9D8F0".into(),
            accent_end: "#8FA9D6".into(),
            border: "#1FEEF2F8".into(),
            radius: 22.0,
            opacity: 0.6,
            shadow: 0.3,
            ..Default::default()
        },
        wallpaper: paper(ArtStyle::Tide, "#05080F", "#2F4C78", "#F3EBD8", 6),
        system: System { hide_taskbar: true, hide_icons: true, color_mode: ColorMode::Dark, borders: true, active_border: "#8FA9D6".into(), inactive_border: "#1A2333".into(), corners: Corners::Round, screen_corners: 20.0, ..Default::default() },
        surfaces: vec![
            Surface {
                id: new_id(),
                name: "Pill".into(),
                edge: Edge::Top,
                length: Length::Fit,
                thickness: 44.0,
                edge_gap: 12.0,
                modules: vec![
                    m("launcher", A, &[]),
                    m("clock", B, &[]),
                    m("moon", C, &[("name", "false"), ("next", "false")]),
                    m("volume", C, &[]),
                    m("network", C, &[]),
                    m("battery", C, &[]),
                    m("tray", C, &[]),
                    m("quick", C, &[]),
                ],
                ..Default::default()
            },
            Surface {
                id: new_id(),
                name: "Dock".into(),
                kind: Kind::Dock,
                edge: Edge::Bottom,
                length: Length::Fit,
                thickness: 62.0,
                edge_gap: 14.0,
                auto_hide: true,
                modules: vec![m("apps", B, &[("icon", "38"), ("magnify", "40")])],
                ..Default::default()
            },
        ],
        ..Default::default()
    }
}

fn linen() -> Profile {
    Profile {
        id: "preset-linen".into(),
        name: "Linen".into(),
        author: "Luxury UI".into(),
        tagline: "Slim top bar and a dock, in oat and sage".into(),
        theme: Theme {
            surface: "#FBF8F1".into(),
            surface_end: "#F3EEE2".into(),
            text: "#2C2F26".into(),
            muted: "#74786A".into(),
            accent: "#5F7A4B".into(),
            accent_end: "#93A86C".into(),
            border: "#1F2C2F26".into(),
            radius: 18.0,
            opacity: 0.92,
            shadow: 0.2,
            hover: Hover::Lift,
            motion: Motion::Spring,
            ..Default::default()
        },
        wallpaper: paper(ArtStyle::Dunes, "#EDE6D6", "#A9B78C", "#F6E3BE", 14),
        system: System { hide_taskbar: true, color_mode: ColorMode::Light, borders: true, active_border: "#5F7A4B".into(), inactive_border: "#DAD5C6".into(), corners: Corners::Round, screen_corners: 16.0, ..Default::default() },
        launcher: Launcher { layout: LauncherLayout::Grid, width: 760.0, ..Default::default() },
        surfaces: vec![
            Surface {
                id: new_id(),
                name: "Top bar".into(),
                thickness: 34.0,
                edge_gap: 0.0,
                side_gap: 0.0,
                style: Style { radius: Some(0.0), ..Default::default() },
                modules: vec![
                    m("launcher", A, &[]),
                    m("title", A, &[]),
                    m("desktops", B, &[]),
                    m("weather", C, &[]),
                    m("volume", C, &[]),
                    m("network", C, &[]),
                    m("battery", C, &[]),
                    m("clock", C, &[]),
                    m("tray", C, &[]),
                    m("quick", C, &[]),
                ],
                ..Default::default()
            },
            Surface {
                id: new_id(),
                name: "Dock".into(),
                kind: Kind::Dock,
                edge: Edge::Bottom,
                length: Length::Fit,
                thickness: 66.0,
                edge_gap: 12.0,
                style: Style { radius: Some(22.0), ..Default::default() },
                modules: vec![m("apps", B, &[("icon", "42"), ("magnify", "40")])],
                ..Default::default()
            },
            widget("Year", (C, A, 48.0, 82.0), (280.0, 86.0), Style { padding: Some(18.0), ..Default::default() }, vec![m("progress", A, &[("width", "244")])]),
        ],
        ..Default::default()
    }
}

fn harbour() -> Profile {
    let city = |name: &str, x: f32, zone: &str| widget(name, (A, C, x, 120.0), (190.0, 104.0), Style { padding: Some(16.0), ..Default::default() }, vec![m("world", A, &[("city", zone), ("size", "38")])]);
    Profile {
        id: "preset-harbour".into(),
        name: "Harbour".into(),
        author: "Luxury UI".into(),
        tagline: "Three cities on the wall and the sea below".into(),
        theme: Theme {
            surface: "#0E2230".into(),
            surface_end: "#0B1A26".into(),
            text: "#EAF3F5".into(),
            muted: "#8FA9B4".into(),
            accent: "#FFB454".into(),
            accent_end: "#FF8F5C".into(),
            border: "#26EAF3F5".into(),
            radius: 12.0,
            opacity: 0.9,
            shadow: 0.35,
            ..Default::default()
        },
        wallpaper: paper(ArtStyle::Dunes, "#07141D", "#1E5570", "#FFB454", 8),
        system: System { hide_taskbar: true, color_mode: ColorMode::Dark, borders: true, active_border: "#FFB454".into(), inactive_border: "#1C3646".into(), ..Default::default() },
        surfaces: vec![
            Surface {
                id: new_id(),
                name: "Quay".into(),
                edge: Edge::Bottom,
                thickness: 48.0,
                edge_gap: 10.0,
                modules: vec![
                    m("launcher", A, &[("size", "18")]),
                    m("desktops", A, &[("style", "Numbers")]),
                    m("apps", B, &[("icon", "28")]),
                    m("media", C, &[]),
                    m("volume", C, &[]),
                    m("network", C, &[]),
                    m("battery", C, &[]),
                    m("clock", C, &[]),
                    m("tray", C, &[]),
                    m("quick", C, &[]),
                ],
                ..Default::default()
            },
            city("London", 56.0, "London"),
            city("New York", 262.0, "New York"),
            city("Tokyo", 468.0, "Tokyo"),
        ],
        ..Default::default()
    }
}

fn carbon() -> Profile {
    Profile {
        id: "preset-carbon".into(),
        name: "Carbon".into(),
        author: "Luxury UI".into(),
        tagline: "Tiled windows, numbered desktops, no decoration".into(),
        theme: Theme {
            surface: "#101112".into(),
            surface_end: "#101112".into(),
            text: "#E9E9E6".into(),
            muted: "#8C8E8C".into(),
            accent: "#C7F464".into(),
            accent_end: "#C7F464".into(),
            border: "#22E9E9E6".into(),
            border_width: 0.0,
            radius: 4.0,
            opacity: 1.0,
            shadow: 0.0,
            font: "Cascadia Mono".into(),
            number_font: "Cascadia Mono".into(),
            font_size: 12.0,
            motion: Motion::None,
            ..Default::default()
        },
        wallpaper: paper(ArtStyle::Silk, "#0B0C0C", "#1D2321", "#4C5A3A", 17),
        system: System {
            hide_taskbar: true,
            hide_icons: true,
            color_mode: ColorMode::Dark,
            borders: true,
            active_border: "#C7F464".into(),
            inactive_border: "#26292A".into(),
            corners: Corners::Square,
            tiling: Tiling { auto: true, shortcuts: true, ..Default::default() },
            ..Default::default()
        },
        surfaces: vec![Surface {
            id: new_id(),
            name: "Status line".into(),
            thickness: 28.0,
            edge_gap: 0.0,
            side_gap: 0.0,
            modules: vec![
                m("desktops", A, &[("style", "Numbers"), ("size", "8")]),
                m("title", A, &[]),
                m("apps", B, &[("icon", "18"), ("tone", "Accent"), ("indicator", "Line")]),
                m("monitor", C, &[("style", "Text")]),
                m("monitor", C, &[("metric", "Memory"), ("style", "Text")]),
                m("monitor", C, &[("metric", "Download"), ("style", "Text")]),
                m("volume", C, &[("percent", "true")]),
                m("battery", C, &[]),
                m("clock", C, &[]),
                m("tray", C, &[]),
                m("quick", C, &[]),
            ],
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mac_look_keeps_what_is_yours() {
        let mut mine = owner();
        for (m, pins) in mine.surfaces.iter_mut().flat_map(|s| &mut s.modules).filter(|m| m.kind == "apps").zip(["Files", "Browser|Music"]) {
            m.set("pinned", pins);
        }
        mine.surfaces.iter_mut().flat_map(|s| &mut s.modules).filter(|m| m.kind == "weather").for_each(|m| m.set("city", "Oslo"));
        let mut p = mac_from(&mine, false);
        crate::store::keep_pins(&mut p, &mine);
        let found = |kind: &str, key: &str| p.surfaces.iter().flat_map(|s| &s.modules).filter(|m| m.kind == kind).map(|m| m.str(key).to_string()).collect::<Vec<_>>();
        assert_eq!(found("apps", "pinned"), ["Files|Browser|Music"]);
        assert_eq!(found("weather", "city"), ["Oslo"]);
        assert_eq!(found("clock", "hours24"), ["false"]);
        assert!(is_dark(&p));
    }

    #[test]
    fn light_and_dark_go_back_and_forth() {
        for glass in [false, true] {
            let mut p = mac(false, glass);
            mac_tone(&mut p, true);
            let night = mac(true, glass);
            assert_eq!((&p.theme, &p.wallpaper, &p.system), (&night.theme, &night.wallpaper, &night.system));
            assert_eq!(p.surfaces[1].style, night.surfaces[1].style);
            mac_tone(&mut p, false);
            assert_eq!(p.theme, mac(false, glass).theme);
        }
    }
}
