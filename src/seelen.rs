use crate::lang::{fill, tr};
use crate::gfx::Color;
use crate::model::*;
use crate::presets::{bare, m, widget};
use crate::win::apps::App;
use crate::win::{monitor, registry, windows as wins};
use crate::{share, store};
use serde_json::Value;
use std::io::Read;
use std::path::{Path, PathBuf};

const A: Align = Align::Start;
const B: Align = Align::Center;
const C: Align = Align::End;
const LARGEST: u64 = 4 << 20;
pub const NAME: &str = "From Seelen UI";
pub const TAGLINE: &str = "Brought over from Seelen UI";

#[derive(Clone, PartialEq)]
struct Spot {
    monitor: String,
    x: (Align, f32),
    y: (Align, f32),
    size: (f32, f32),
}

#[derive(Clone, PartialEq)]
pub struct Brought {
    pub profile: Profile,
    pub copied: Vec<String>,
    pub missed: Vec<String>,
}

#[derive(Default)]
struct Item {
    zone: Option<Align>,
    id: String,
    fields: Vec<(String, String)>,
    raw: String,
}

impl Item {
    fn get(&self, key: &str) -> &str {
        self.fields.iter().find(|f| f.0 == key).map_or("", |f| f.1.as_str())
    }
}

pub fn folder() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("APPDATA")?).join("com.seelen.seelen-ui");
    dir.join("settings.json").is_file().then_some(dir)
}

pub fn running() -> bool {
    wins::every().into_iter().any(|h| wins::exe_name(h).eq_ignore_ascii_case("seelen-ui"))
}

fn read(path: &Path) -> Option<String> {
    let mut text = String::new();
    std::fs::File::open(path).ok()?.take(LARGEST).read_to_string(&mut text).ok()?;
    Some(text)
}

fn plain(v: &str) -> String {
    let v = v.trim();
    if v.len() > 1 && v.starts_with('\'') && v.ends_with('\'') {
        return v[1..v.len() - 1].replace("''", "'");
    }
    if v.len() > 1 && v.starts_with('"') && v.ends_with('"') {
        return v[1..v.len() - 1].replace("\\\"", "\"").replace("\\\\", "\\");
    }
    if v == "null" || v == "~" { String::new() } else { v.into() }
}

fn items(text: &str) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::new();
    let mut zone = None;
    for line in text.lines() {
        if !line.starts_with([' ', '-']) {
            zone = match line.split(':').next().unwrap_or("") {
                "left" => Some(A),
                "center" => Some(B),
                "right" => Some(C),
                _ => None,
            };
            continue;
        }
        if zone.is_none() {
            continue;
        }
        let body = match line.strip_prefix("- ") {
            Some(rest) => {
                out.push(Item { zone, ..Default::default() });
                rest
            }
            None => line.trim_start(),
        };
        let Some(item) = out.last_mut() else { continue };
        item.raw.push_str(line);
        item.raw.push('\n');
        match body.split_once(": ") {
            Some((k, v)) if k.bytes().all(|b| b.is_ascii_alphanumeric()) => {
                if item.get(k).is_empty() {
                    item.fields.push((k.into(), plain(v)));
                }
            }
            _ if line.starts_with("- ") => item.id = plain(body),
            _ => {}
        }
    }
    for i in &mut out {
        if i.id.is_empty() {
            i.id = i.get("id").into();
        }
    }
    out
}

fn number(v: &Value, key: &str, or: f32) -> f32 {
    v.get(key).and_then(Value::as_f64).map_or(or, |n| n as f32)
}

fn word<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

fn on(v: &Value) -> bool {
    v.get("enabled").and_then(Value::as_bool).unwrap_or(true)
}

fn edge(v: &Value, or: Edge) -> Edge {
    match word(v, "position") {
        "Top" => Edge::Top,
        "Bottom" => Edge::Bottom,
        "Left" => Edge::Left,
        "Right" => Edge::Right,
        _ => or,
    }
}

fn hiding(s: &mut Surface, v: &Value) {
    match word(v, "hideMode") {
        "Always" => s.auto_hide = true,
        "OnOverlap" => s.dodge = true,
        _ => {}
    }
}

fn literal(template: &str) -> Option<String> {
    let t = template.trim().strip_prefix("return ")?.trim().trim_end_matches(';').trim();
    let q = t.chars().next().filter(|c| "\"'`".contains(*c))?;
    let inner = t.strip_prefix(q)?.strip_suffix(q)?;
    (!inner.contains(q) && !inner.contains("${")).then(|| inner.trim().to_string())
}

fn weather(raw: &str) -> Module {
    let city = raw.split("wttr.in/").nth(1).map(|r| r.split(['?', '"', '\'', '\n', ' ']).next().unwrap_or("")).unwrap_or("");
    let mut w = m("weather", B, &[("place", "false"), ("tone", "Colour"), ("size", "13")]);
    let anywhere = city.is_empty() && raw.contains("wttr.in");
    w.set("city", if anywhere { "auto".into() } else { city.replace(['+', '_'], " ") });
    if raw.contains("temp_F") {
        w.set("units", "Fahrenheit");
    }
    w
}

fn clock(format: &str) -> Module {
    let mut c = m("clock", B, &[]);
    c.set("hours24", if format.contains('h') || format.contains('A') || format.contains("LT") { "false" } else { "true" });
    c.set("seconds", if format.contains("ss") { "true" } else { "false" });
    c.set("zero", if format.contains("hh") { "true" } else { "false" });
    c.set("size", "13");
    let first = |set: &[char]| format.find(set).unwrap_or(usize::MAX);
    c.set("order", if first(&['D', 'd', 'M']) < first(&['h', 'H', 'L']) { "Date first" } else { "Time first" });
    c.set("date", if format.contains("dddd") || format.contains("MMMM") { "Long" } else if format.contains(['D', 'M']) || format.is_empty() { "Short" } else { "Hidden" });
    c
}

fn bar_part(i: &Item, format: &str) -> Result<Option<Module>, String> {
    let name = i.id.rsplit('/').next().unwrap_or("");
    let part = |kind: &str, set: &[(&str, &str)]| Ok(Some(m(kind, B, set)));
    if i.id.starts_with('@') {
        return match name {
            "tb-user-menu" => part("user", &[]),
            "tb-power-menu" => part("power", &[]),
            "focused-app" => part("title", &[("icon", "true"), ("app", "true")]),
            "focused-app-title" => part("title", &[]),
            "tb-calendar-popup" => Ok(Some(clock(format))),
            "tb-system-tray" => part("tray", &[("icon", "Circle")]),
            "tb-keyboard-selector" => part("language", &[("letters", "Three")]),
            "tb-network-popup" => part("network", &[]),
            "tb-media-popup" => part("volume", &[]),
            "tb-notifications" => part("notifications", &[]),
            "tb-quick-settings" => part("quick", &[("icon", "Sliders")]),
            "tb-bluetooth-popup" => part("bluetooth", &[]),
            "power" => part("battery", &[("percent", "false"), ("hide", "false")]),
            "cpu-usage" => part("monitor", &[("metric", "CPU")]),
            "memory-usage" => part("monitor", &[("metric", "Memory")]),
            "disk-usage" => part("monitor", &[("metric", "Disk")]),
            "network-usage" => part("monitor", &[("metric", "Download")]),
            "workspaces-dotted" => part("desktops", &[]),
            "workspaces-named" | "workspaces-numbered" => part("desktops", &[("style", "Numbers")]),
            "gpu-usage" => part("monitor", &[("metric", "GPU")]),
            other => Err(format!("\"{other}\" in the bar")),
        };
    }
    let t = i.get("template");
    if i.raw.contains("wttr.in") || i.raw.to_lowercase().contains("weather") {
        return Ok(Some(weather(&i.raw)));
    }
    match literal(t) {
        Some(s) if s.chars().all(|c| !c.is_alphanumeric()) => part("separator", &[]),
        Some(s) => part("text", &[("text", &s)]),
        None if t.contains("focusedApp") => Ok(None),
        None => Err("A custom item in the bar".into()),
    }
}

fn tidy(list: Vec<Module>) -> Vec<Module> {
    let mut out: Vec<Module> = Vec::new();
    for x in list {
        if x.kind == "title"
            && let Some(same) = out.iter_mut().find(|l| l.kind == "title")
        {
            if x.on("app") {
                *same = Module { zone: same.zone, ..x };
            }
            continue;
        }
        let last = out.last().filter(|l| l.zone == x.zone);
        if x.kind == "separator" && last.is_none_or(|l| l.kind == "separator") {
            continue;
        }
        if last.is_none() && out.last().is_some_and(|l| l.kind == "separator") {
            out.pop();
        }
        out.push(x);
    }
    if out.last().is_some_and(|l| l.kind == "separator") {
        out.pop();
    }
    out
}

fn app_of(i: &Item, apps: &[App]) -> Option<String> {
    let (id, name, path, command) = (i.get("umid"), i.get("displayName"), i.get("path"), i.get("command"));
    let same = |a: &str, b: &str| !a.is_empty() && a.eq_ignore_ascii_case(b);
    let found = apps
        .iter()
        .find(|a| same(id, &a.id))
        .or_else(|| apps.iter().find(|a| same(&a.target, path) || same(&a.target, command)))
        .or_else(|| apps.iter().find(|a| same(name, &a.name)));
    found.map(|a| a.id.clone()).or_else(|| Some(id.to_string()).filter(|s| !s.is_empty() && apps.is_empty()))
}

fn dock_parts(list: &[Item], v: &Value, apps: &[App], missed: &mut Vec<String>) -> (Vec<Module>, usize) {
    let (mut out, mut pins, mut place) = (Vec::new(), Vec::new(), None);
    let mut after = None;
    let inside = format!("{}", (number(v, "size", 40.0) * 0.7).round().clamp(14.0, 48.0));
    for i in list {
        let zone = i.zone.unwrap_or(B);
        match i.get("type") {
            "Plugin" => match i.get("plugin").rsplit('/').next().unwrap_or("") {
                "weg-start-menu" => out.push(m("launcher", zone, &[("icon", "Ring"), ("size", &inside)])),
                "weg-show-desktop" => out.push(m("desk", zone, &[("icon", "Windows"), ("size", &inside)])),
                "weg-trash-bin" => out.push(m("bin", zone, &[("icon", "Windows"), ("size", &inside), ("count", "false")])),
                "weg-power" => out.push(m("battery", zone, &[])),
                other => missed.push(format!("\"{other}\" in the dock")),
            },
            "StartMenu" => out.push(m("launcher", zone, &[("icon", "Ring"), ("size", &inside)])),
            "Media" => {
                out.push(m("media", zone, &[("layout", "Tile"), ("hide", "false")]));
                after = place.map(|_| (out.len(), zone));
            }
            "Separator" => out.push(m("separator", zone, &[])),
            _ if i.get("path").is_empty() && i.get("umid").is_empty() => {}
            _ => {
                place.get_or_insert((out.len(), zone));
                if i.get("pinned") == "true" {
                    match app_of(i, apps) {
                        Some(id) if !pins.contains(&id) => pins.push(id),
                        Some(_) => {}
                        None => missed.push(fill("{} pinned to the dock", &[if i.get("displayName").is_empty() { tr("An app") } else { i.get("displayName") }])),
                    }
                }
            }
        }
    }
    let (at, zone) = place.unwrap_or((out.len(), B));
    let mut a = m("apps", zone, &[]);
    a.set("pinned", pins.join("|"));
    a.set("icon", &inside);
    a.set("spacing", format!("{}", number(v, "spaceBetweenItems", 8.0).clamp(0.0, 24.0)));
    let running = word(v, "temporalItemsVisibility") != "None";
    if let Some((then, zone)) = after.filter(|_| running && !pins.is_empty()) {
        let mut rest = Module { id: new_id(), zone, ..a.clone() };
        rest.set("pinned", "");
        rest.set("running", "true");
        out.insert(then, rest);
    }
    a.set("running", if running && after.is_none() { "true" } else { "false" });
    out.insert(at.min(out.len()), a);
    (tidy(out), pins.len())
}

fn css_colors(line: &str) -> Vec<Color> {
    let mut out = Vec::new();
    for part in line.split('#').skip(1) {
        let hex: String = part.chars().take_while(char::is_ascii_hexdigit).collect();
        match hex.len() {
            6 => out.push(Color::hex(&hex)),
            3 => out.push(Color::hex(&hex.chars().flat_map(|c| [c, c]).collect::<String>())),
            _ => {}
        }
    }
    for part in line.split("rgb").skip(1) {
        let Some(inner) = part.trim_start_matches('a').strip_prefix('(').and_then(|p| p.split(')').next()) else { continue };
        let n: Vec<f32> = inner.split([',', ' ', '/']).filter(|s| !s.is_empty()).filter_map(|s| s.trim().parse().ok()).collect();
        if let [r, g, b, rest @ ..] = n.as_slice() {
            out.push(Color { r: r / 255.0, g: g / 255.0, b: b / 255.0, a: rest.first().copied().unwrap_or(1.0) });
        }
    }
    out
}

fn vivid(c: &Color) -> f32 {
    let (hi, lo) = (c.r.max(c.g).max(c.b), c.r.min(c.g).min(c.b));
    if hi > 0.0 { (hi - lo) / hi } else { 0.0 }
}

fn dress(t: &mut Theme, css: &str) -> bool {
    let mut texts: Vec<Color> = Vec::new();
    let (mut accent, mut ground, mut radius) = (None::<Color>, None::<Color>, None);
    for line in css.lines().filter(|l| !l.contains("url(")) {
        let Some((key, value)) = line.split_once(':') else { continue };
        let key = key.trim();
        for c in css_colors(value) {
            if c.a > 0.85 && vivid(&c) > 0.22 && (0.25..0.92).contains(&c.luma()) && accent.is_none_or(|a| vivid(&c) > vivid(&a)) {
                accent = Some(c);
            }
            if key.starts_with("background") && c.a > 0.45 && vivid(&c) < 0.45 && !(0.35..0.8).contains(&c.luma()) {
                ground.get_or_insert(c);
            }
            if key == "color" && c.a > 0.6 && vivid(&c) < 0.22 {
                texts.push(c);
            }
        }
        if key == "border-radius" {
            radius = radius.or(value.trim().split("px").next().and_then(|n| n.trim().parse::<f32>().ok()).filter(|n| (1.0..60.0).contains(n)));
        }
    }
    if let Some(c) = ground {
        (t.surface, t.surface_end) = (c.with_alpha(1.0).to_hex(), c.with_alpha(1.0).to_hex());
        t.opacity = c.a;
        let light = c.luma() > 0.5;
        texts.retain(|x| (x.luma() > 0.5) != light);
        texts.sort_by(|a, b| (b.luma() - c.luma()).abs().total_cmp(&(a.luma() - c.luma()).abs()));
        if let Some(x) = texts.first() {
            t.text = x.with_alpha(1.0).to_hex();
            t.muted = texts.last().filter(|y| *y != x).map_or(x.mix(c, 0.35), |y| *y).with_alpha(1.0).to_hex();
        }
    }
    if let Some(c) = accent {
        (t.accent, t.accent_end) = (c.to_hex(), c.to_hex());
    }
    t.radius = radius.unwrap_or(t.radius);
    ground.is_some() || accent.is_some()
}

fn windows_theme() -> Theme {
    let light = registry::color_mode().0 == 1;
    let (surface, text, muted, border) = if light { ("#F6F6F6", "#1B1B1B", "#5F5F5F", "#1A000000") } else { ("#1C1C1E", "#F4F4F4", "#A2A2A6", "#1AFFFFFF") };
    let accent = registry::get_u32(registry::USER, r"Software\Microsoft\Windows\DWM", "AccentColor")
        .map_or("#4C9AFF".into(), |v| Color::rgb((v & 255) << 16 | v & 0xFF00 | v >> 16 & 255).to_hex());
    Theme {
        surface: surface.into(),
        surface_end: surface.into(),
        text: text.into(),
        muted: muted.into(),
        accent: accent.clone(),
        accent_end: accent,
        border: border.into(),
        radius: 12.0,
        opacity: 0.92,
        font: "Segoe UI".into(),
        number_font: "Segoe UI".into(),
        shadow: 0.0,
        ..Default::default()
    }
}

fn line_of(text: &str, key: &str) -> String {
    text.lines().find_map(|l| l.trim_start().strip_prefix(key)?.strip_prefix(':')).map(plain).unwrap_or_default()
}

fn dirs(path: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(path).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()
}

fn theme(dir: &Path, active: &[&str]) -> (Theme, Option<String>, bool) {
    let mut t = windows_theme();
    let (mut name, mut no_covers) = (None, false);
    for d in dirs(&dir.join("themes")) {
        let Some(text) = read(&d.join("metadata.yml")).or_else(|| read(&d.join("theme.yml"))) else { continue };
        if !active.contains(&line_of(&text, "id").as_str()) {
            continue;
        }
        let mut css = text.clone();
        for f in std::fs::read_dir(d.join("styles")).into_iter().flatten().flatten() {
            css.push_str(&read(&f.path()).unwrap_or_default());
        }
        no_covers |= css.split('}').filter_map(|rule| rule.split_once('{')).any(|(who, what)| who.contains(".portrait") && who.trim_end().ends_with("img") && what.contains("display: none"));
        if dress(&mut t, &css) {
            let shown = line_of(&text, "displayName");
            name = Some(if shown.is_empty() { "your theme".into() } else { shown });
        }
    }
    (t, name, no_covers)
}

fn picture(dir: &Path, s: &Value) -> Option<(PathBuf, usize)> {
    let id = word(&s["byWidget"]["@seelen/wallpaper-manager"], "defaultCollection");
    let all = s["wallpaperCollections"].as_array()?;
    let list = all.iter().find(|c| word(c, "id") == id).or(all.first())?["wallpapers"].as_array()?;
    let found = list.iter().filter_map(Value::as_str).find_map(|want| {
        dirs(&dir.join("wallpapers")).into_iter().find_map(|d| {
            let text = read(&d.join("metadata.yml"))?;
            let top = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(':')).map(plain).unwrap_or_default();
            let file = Path::new(&top("filename")).file_name().map(|f| d.join(f))?;
            (top("id") == want && top("type") == "Image" && file.is_file()).then_some(file)
        })
    })?;
    Some((found, list.len()))
}

fn kind_of(file: &Path) -> Option<String> {
    let mut start = Vec::new();
    std::fs::File::open(file).ok()?.take(6008).read_to_end(&mut start).ok()?;
    let body: String = start.get(8..)?.iter().map(|b| *b as char).take_while(|c| c.is_ascii_alphanumeric() || "+/".contains(*c)).collect();
    let whole = &body[..body.len() / 4 * 4];
    let text = share::from_base64(&whole.replace('+', "-").replace('/', "_"))?;
    Some(line_of(&String::from_utf8_lossy(&text), "slug")).filter(|s| !s.is_empty())
}

fn spot(slug: &str) -> Option<Spot> {
    let found = wins::every().into_iter().find(|h| {
        let name = wins::title(*h).to_lowercase().replace(' ', "-");
        name.len() > 4 && slug.starts_with(&name) && wins::exe_name(*h).eq_ignore_ascii_case("seelen-ui")
    })?;
    let r = wins::seen_frame(found)?;
    let at = monitor::at((r.left + r.right) / 2, (r.top + r.bottom) / 2)?;
    let (b, k) = (at.bounds, at.scale);
    let side = |lo: i32, hi: i32, from: i32, to: i32| if lo + hi > from + to { (C, (to - hi) as f32 / k) } else { (A, (lo - from) as f32 / k) };
    let size = ((r.right - r.left) as f32 / k, (r.bottom - r.top) as f32 / k);
    let whole = size.0 > 40.0 && size.1 > 30.0;
    let monitor = if at.primary { "primary".into() } else { at.device.clone() };
    whole.then(|| Spot { monitor, x: side(r.left, r.right, b.left, b.right), y: side(r.top, r.bottom, b.top, b.bottom), size })
}

fn color_of(v: &Value, key: &str, or: &str) -> String {
    let c = word(v, key).trim();
    if matches!(c.len(), 7 | 9) && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit()) { c[..7].into() } else { or.into() }
}

fn desktop_widget(slug: &str, v: &Value, at: Option<&Spot>, n: usize) -> Option<Surface> {
    let has = |list: &[&str]| list.iter().any(|w| slug.contains(w));
    let shown = |key: &str| v.get(key).and_then(Value::as_bool).unwrap_or(true);
    let y = 72.0 + n as f32 * 210.0;
    let place = |name: &str, size: (f32, f32), style: Style, part: Module| {
        let mut s = widget(name, (C, A, 56.0, y), size, style, vec![part]);
        if let Some(at) = at {
            s.monitor = at.monitor.clone();
            ((s.anchor_x, s.offset_x), (s.anchor_y, s.offset_y)) = (at.x, at.y);
        }
        s
    };
    if has(&["clock", "time"]) {
        let big = number(v, "font-size-time", 64.0).clamp(16.0, 160.0);
        let mut c = m("clock", B, &[("face", "Poster"), ("date", "Long"), ("weight", "SemiBold")]);
        c.set("size", format!("{big}"));
        c.set("seconds", if shown("show-seconds") { "true" } else { "false" });
        c.set("hours24", if word(v, "time-format").starts_with("24") { "true" } else { "false" });
        c.set("zero", if v.get("leading-zeros") == Some(&Value::Bool(true)) { "true" } else { "false" });
        if !shown("show-date") {
            c.set("date", "Hidden");
        }
        let style = Style { text: Some(color_of(v, "text-color", "#FFFFFF")), accent: Some(color_of(v, "accent-color", "#7C85F5")), padding: Some(4.0), ..bare() };
        let size = at.map_or((big * 4.1, big * 2.5), |at| at.size);
        return Some(place("Clock", (size.0.max(big * 3.6), size.1.max(big * 1.9)), style, c));
    }
    let card = Style { padding: Some(18.0), ..Default::default() };
    Some(if has(&["media", "music", "player", "spotify"]) {
        let size = at.map_or((350.0, 90.0), |at| (at.size.0.max(240.0), at.size.1.max(70.0)));
        place("Now playing", size, Style { padding: Some(11.0), ..Default::default() }, m("media", A, &[("layout", "Card"), ("hide", "false")]))
    } else if has(&["weather"]) {
        place("Weather", (320.0, 190.0), card, m("weather", A, &[("size", "34"), ("forecast", "true"), ("city", "auto")]))
    } else if has(&["calendar"]) {
        place("Calendar", (290.0, 300.0), card, m("calendar", B, &[]))
    } else if has(&["cpu", "system", "monitor", "performance"]) {
        place("System", (290.0, 120.0), card, m("monitor", A, &[("width", "220")]))
    } else if has(&["note"]) {
        place("Note", (280.0, 180.0), card, m("note", A, &[]))
    } else {
        return None;
    })
}

fn plural(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

pub fn bring(dir: &Path, apps: &[App]) -> Result<Brought, String> {
    let text = read(&dir.join("settings.json")).ok_or("The Seelen UI settings could not be opened.")?;
    let s: Value = serde_json::from_str(&text).map_err(|_| "The Seelen UI settings are in a form Luxury UI does not know.")?;
    let widgets = s["byWidget"].as_object().ok_or("This version of Seelen UI keeps its settings in a different way.")?;
    let active: Vec<&str> = s["activeThemes"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let (mut copied, mut missed) = (Vec::new(), Vec::new());
    let (theme, named, theme_hides_covers) = theme(dir, &active);
    copied.push(named.map_or("The colours of Windows".into(), |n| fill("The colours of {}", &[&n])));
    let mut p = Profile { id: new_id(), name: NAME.into(), tagline: TAGLINE.into(), theme, ..Default::default() };
    p.system = System { hide_taskbar: true, ..Default::default() };
    p.surfaces.clear();

    let v = &s["byWidget"]["@seelen/fancy-toolbar"];
    if on(v) {
        let mut parts = Vec::new();
        for i in items(&read(&dir.join("data/seelen-fancy-toolbar/state.yml")).unwrap_or_default()) {
            match bar_part(&i, word(&s, "dateFormat")) {
                Ok(Some(mut part)) => {
                    part.zone = i.zone.unwrap_or(B);
                    parts.push(part);
                }
                Ok(None) => {}
                Err(e) => missed.push(e),
            }
        }
        let parts = tidy(parts);
        let bubbles = active.iter().any(|t| t.ends_with("/bubbles"));
        let margin = number(v, "margin", 0.0);
        let tall = (number(v, "itemSize", 16.0) + 2.0 * number(v, "padding", 8.0)).max(28.0);
        let mut bar = Surface {
            id: new_id(),
            name: "Bar".into(),
            monitor: "all".into(),
            edge: edge(v, Edge::Top),
            thickness: if bubbles { (tall - 8.0).max(22.0) } else { tall },
            edge_gap: if bubbles { margin + 4.0 } else { margin },
            side_gap: if bubbles { margin + 10.0 } else { margin },
            bubbles,
            modules: parts,
            ..Default::default()
        };
        if bubbles {
            bar.style = Style { radius: Some(tall / 2.0), border_width: Some(0.0), gap: Some(3.0), ..Default::default() };
        } else if margin == 0.0 {
            bar.style = Style { radius: Some(0.0), border_width: Some(0.0), ..Default::default() };
        }
        hiding(&mut bar, v);
        if !bar.modules.is_empty() {
            copied.push(fill("The bar and its parts: {}", &[&bar.modules.len().to_string()]));
            p.surfaces.push(bar);
        }
    }

    let v = &s["byWidget"]["@seelen/weg"];
    if on(v) {
        let list = items(&read(&dir.join("data/seelen-weg/state.yml")).unwrap_or_default());
        let (modules, pins) = dock_parts(&list, v, apps, &mut missed);
        let mut dock = Surface {
            id: new_id(),
            name: "Dock".into(),
            kind: Kind::Dock,
            monitor: "all".into(),
            edge: edge(v, Edge::Bottom),
            length: if word(v, "mode") == "FullWidth" { Length::Fill } else { Length::Fit },
            thickness: number(v, "size", 40.0) + 2.0 * number(v, "padding", 8.0),
            edge_gap: number(v, "margin", 8.0),
            tiles: true,
            style: Style { border_width: Some(0.0), padding: Some(number(v, "padding", 8.0)), gap: Some(number(v, "spaceBetweenItems", 8.0)), ..Default::default() },
            modules,
            ..Default::default()
        };
        hiding(&mut dock, v);
        copied.push(fill("The dock and its pinned apps: {}", &[&pins.to_string()]));
        p.surfaces.push(dock);
    }

    let (mut n, mut lost) = (0, 0);
    for (id, v) in widgets.iter().filter(|(id, v)| !id.starts_with('@') && on(v)) {
        let safe = id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
        let slug = if safe { kind_of(&dir.join("widgets").join(format!("{id}.slu"))) } else { None };
        let at = slug.as_deref().and_then(spot);
        match slug.as_deref().and_then(|s| desktop_widget(s, v, at.as_ref(), n)) {
            Some(mut w) => {
                if theme_hides_covers && w.name == "Now playing" {
                    w.modules.iter_mut().for_each(|m| m.set("art", "false"));
                }
                copied.push(fill("Widget: {}", &[tr(&w.name)]));
                p.surfaces.push(w);
                n += 1;
                lost += at.is_none() as usize;
            }
            None => missed.push(slug.map_or("A widget from the Seelen store".into(), |s| fill("Widget: {}", &[&s.replace('-', " ")]))),
        }
    }

    if lost > 0 {
        missed.push("Where your widgets sit, because Seelen UI is not running. Drag them into place in the preview".into());
    }

    match picture(dir, &s) {
        Some((file, many)) => {
            p.wallpaper = Wallpaper { mode: PaperMode::Image, image: file.to_string_lossy().into_owned(), ..Default::default() };
            copied.push("Your wallpaper".into());
            if many > 1 {
                missed.push(format!("{} in the wallpaper rotation", plural(many - 1, "other picture")));
            }
        }
        None => p.wallpaper.mode = PaperMode::Keep,
    }

    let v = &s["byWidget"]["@seelen/window-manager"];
    if v["enabled"] == Value::Bool(true) {
        p.system.tiling.auto = true;
        p.system.tiling.gap = number(v, "workspaceGap", 10.0);
        p.system.borders = v["border"]["enabled"] == Value::Bool(true);
        p.system.active_border = p.theme.accent.clone();
        copied.push("Window tiling".into());
    }
    if p.surfaces.iter().flat_map(|s| &s.modules).any(|m| m.kind == "weather" && m.str("city").is_empty()) {
        missed.push("Your city for the weather. Pick it on the Layout page".into());
    }
    store::normalize(&mut p)?;
    missed.dedup();
    Ok(Brought { profile: p, copied, missed })
}

pub fn keep_picture(p: &mut Profile) {
    if p.wallpaper.mode != PaperMode::Image {
        return;
    }
    let from = PathBuf::from(&p.wallpaper.image);
    let Some(ext) = from.extension().map(|e| e.to_string_lossy().to_lowercase()) else { return };
    let to = store::assets_dir().join(format!("{}.{ext}", new_id()));
    match std::fs::create_dir_all(store::assets_dir()).and_then(|_| std::fs::copy(&from, &to)) {
        Ok(_) => p.wallpaper.image = to.to_string_lossy().into_owned(),
        Err(e) => store::log("seelen", e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BAR: &str = "isReorderDisabled: false\nleft:\n- '@seelen/tb-user-menu'\n- id: 1\n  scopes: []\n  template: return \"|\"\n  style: {}\n- '@default/focused-app-title'\ncenter:\n- '@seelen/tb-calendar-popup'\n- id: 2\n  template: 'const c = JSON.parse(weather)'\n  remoteData:\n    weather:\n      url: https://wttr.in/New+York?format=j1\nright: []\n";

    #[test]
    fn bar_items_are_read_with_their_place() {
        let list = items(BAR);
        assert_eq!(list.len(), 5);
        assert_eq!(list[0].id, "@seelen/tb-user-menu");
        assert!(list[2].zone == Some(A) && list[3].zone == Some(B));
        let kinds: Vec<String> = list.iter().filter_map(|i| bar_part(i, "HH:mm").unwrap()).map(|m| m.kind).collect();
        assert_eq!(kinds, ["user", "separator", "title", "clock", "weather"]);
        assert_eq!(bar_part(&list[4], "").unwrap().unwrap().str("city"), "New York");
    }

    #[test]
    fn a_dock_keeps_its_pins() {
        let text = "left:\n- type: Plugin\n  id: a\n  plugin: '@default/weg-start-menu'\n- type: AppOrFile\n  id: b\n  displayName: Files\n  umid: null\n  path: C:\\files.exe\n  pinned: true\n  relaunch:\n    command: C:\\files.exe\ncenter:\n- type: AppOrFile\n  id: c\n  displayName: Gone\n  umid: null\n  path: C:\\gone.exe\n  pinned: true\n";
        let apps = [App { id: "Some.Files".into(), name: "Files".into(), target: String::new() }];
        let mut missed = Vec::new();
        let (parts, pins) = dock_parts(&items(text), &Value::Null, &apps, &mut missed);
        assert_eq!(pins, 1);
        assert_eq!(parts[1].list("pinned"), ["Some.Files"]);
        assert_eq!(missed, ["Gone pinned to the dock"]);
    }

    #[test]
    fn a_theme_gives_its_colours() {
        let mut t = Theme::default();
        let css = "background: rgba(16, 22, 18, 0.80) !important;\nborder-radius: 18px;\ncolor: #B9C3BB;\nbackground: #A6D189;\ncolor: #E8EDE6;\n";
        assert!(dress(&mut t, css));
        assert_eq!((t.surface.as_str(), t.accent.as_str(), t.text.as_str(), t.muted.as_str()), ("#101612", "#A6D189", "#E8EDE6", "#B9C3BB"));
        assert_eq!(t.radius, 18.0);
    }

    #[test]
    fn damaged_files_do_no_harm() {
        const DOCK: &str = "left:\n- type: Plugin\n  id: a\n  plugin: '@default/weg-start-menu'\n- type: AppOrFile\n  id: b\n  displayName: \u{E9}\u{1F600}\n  umid: null\n  path: C:\\files.exe\n  pinned: true\ncenter:\n- type: Separator\n  id: c\n";
        const CSS: &str = "background: rgba(16, 22, 18, 0.80) !important;\nborder-radius: 18px;\ncolor: #B9C3BB;\nfont-family: \"\u{E9}\", x;\nbackground: linear-gradient(1deg, #A6D189 0%, rgb(1 2 3 / 40%));\ncolor: hsl(1, 2%, 3%);\n";
        let mut n = 0xD1B5_4A32_D192_ED03u64;
        let mut next = |most: usize| {
            n ^= n << 13;
            n ^= n >> 7;
            n ^= n << 17;
            n as usize % most
        };
        for _ in 0..4000 {
            let mut hurt = |text: &str| {
                let mut c: Vec<char> = text.chars().collect();
                for _ in 0..1 + next(4) {
                    let (a, b) = (next(c.len()), next(c.len()));
                    match next(4) {
                        0 => c.truncate(a.max(1)),
                        1 => c.swap(a, b),
                        2 => c[a] = ['\u{E9}', '\'', '"', ':', '\n', '(', ')', '-', '#', '9'][next(10)],
                        _ => drop(c.drain(a.min(b)..a.max(b).min(a.min(b) + 12).min(c.len().saturating_sub(1)).max(a.min(b)))),
                    }
                }
                c.into_iter().collect::<String>()
            };
            let (bar, dock, css) = (hurt(BAR), hurt(DOCK), hurt(CSS));
            items(&bar).iter().for_each(|i| drop(bar_part(i, &css)));
            dock_parts(&items(&dock), &Value::Null, &[], &mut Vec::new());
            dress(&mut Theme::default(), &css);
            let _ = (literal(&css), weather(&bar), clock(&dock));
        }
    }

    #[test]
    fn literals_and_dates() {
        assert_eq!(literal("return \"|\"").as_deref(), Some("|"));
        assert_eq!(literal("return a ? \"-\" : \"\""), None);
        assert_eq!(clock("ddd D MMM, hh:mm A").str("hours24"), "false");
        assert_eq!(clock("HH:mm:ss").str("seconds"), "true");
        assert_eq!(clock("HH:mm").str("date"), "Hidden");
        let c = clock("ddd D MMM, hh:mm A");
        assert_eq!((c.str("order"), c.str("zero")), ("Date first", "true"));
        assert_eq!(weather("url: https://wttr.in/?format=j1\n").str("city"), "auto");
    }
}
