use crate::lang::{fill, tr};
use crate::board;
use crate::custom;
use crate::feeds::{Timer, bit};
use crate::gfx::text::{Weight, fit, measure};
use crate::gfx::{Color, Canvas, Font, Image, Paint};
use crate::model::*;
use crate::script;
use crate::shell::order;
use crate::view::*;
use crate::win::{apps as shell, audio, clock, files};
use std::cell::RefCell;
use std::f32::consts::{PI, TAU};
use std::rc::Rc;
use std::time::Instant;

pub fn needs(m: &Module) -> u32 {
    let seconds = if m.on("seconds") { bit::SECONDS } else { bit::CLOCK };
    match m.kind.as_str() {
        "clock" => seconds,
        "calendar" | "moon" | "countdown" | "world" | "progress" | "greeting" => bit::CLOCK,
        "specs" => bit::CLOCK | bit::SPECS,
        "desktops" => bit::DESKTOPS,
        "language" => bit::KEYBOARD,
        "bin" => bit::BIN | bit::ICONS,
        "folder" => bit::ICONS,
        "custom" => bit::FILES,
        "script" if m.str("path").is_empty() => bit::WIDGET,
        "script" => bit::WIDGET | bit::FILES,
        "desk" => bit::ICONS,
        "user" => bit::PICTURE,
        "awake" => bit::AWAKE,
        "weather" => bit::WEATHER,
        "sun" => bit::WEATHER | bit::CLOCK,
        "clocks" => bit::CLOCK,
        "levels" => bit::VOLUME,
        "rings" => ["first", "second", "third", "fourth"].iter().fold(0, |n, k| {
            n | match m.str(k) {
                "CPU" => bit::CPU,
                "GPU" => bit::GPU,
                "GPU heat" => bit::HEAT,
                "Memory" => bit::MEMORY,
                "Disk" => bit::DISK,
                "Network" => bit::NET,
                "Battery" => bit::BATTERY,
                "Volume" => bit::VOLUME,
                "Nothing" => 0,
                _ => bit::CLOCK,
            }
        }),
        "apps" | "group" => bit::APPS | bit::WINDOWS,
        "title" if m.on("icon") || m.on("app") => bit::TITLE | bit::APPS | bit::WINDOWS,
        "title" => bit::TITLE,
        "media" if matches!(m.str("layout"), "Card" | "Player" | "Wide") => bit::MEDIA | bit::TRACK,
        "media" => bit::MEDIA,
        "visualizer" => bit::SPECTRUM,
        "volume" => bit::VOLUME,
        "battery" => bit::BATTERY,
        "network" => bit::NET,
        "devices" => bit::DEVICES,
        "watched" => bit::WATCHED,
        "games" => bit::PICTURE,
        "rates" => bit::CLOCK,
        "timer" => bit::TIMER,
        "habits" | "dates" | "agenda" | "news" => bit::CLOCK,
        "todo" if m.on("fresh") => bit::CLOCK,
        "busy" => bit::BUSY,
        "photo" => bit::PICTURE,
        "monitor" => match m.str("metric") {
            "GPU" => bit::GPU,
            "GPU heat" => bit::HEAT,
            "Memory" => bit::MEMORY,
            "Disk" => bit::DISK,
            "Download" | "Upload" | "Network" => bit::NET,
            _ => bit::CPU,
        },
        _ => 0,
    }
}

pub fn build(m: &Module, cx: &Cx) -> Option<Node> {
    let t = cx.look;
    let button = |glyph: &str, act: Act| Some(icon(glyph, t.size + 2.0, t.text).pad(6.0, 5.0).press(key_of(&m.id), act));
    match m.kind.as_str() {
        "clock" if m.str("face") == "Analog" => Some(analog(m, cx)),
        "clock" if m.str("face") == "Poster" && cx.widget => Some(poster(m, cx)),
        "clock" if m.str("face") == "Glass" && cx.widget => Some(glass_clock(m, cx)),
        "clock" if m.str("face") == "Flip" && cx.widget => Some(flip(m, cx)),
        "clock" if m.str("face") == "Ring" && cx.widget => Some(ring_clock(m, cx)),
        "clock" => Some(digital(m, cx)),
        "calendar" if m.str("layout") == "Compact" => Some(month(t, m.str("start") == "Sunday", m.num("cell"))),
        "calendar" if m.str("layout") == "Day" => Some(board::day(cx, m.str("start") == "Sunday")),
        "calendar" => Some(calendar(t, cx.feeds.months.get(&m.id).copied().unwrap_or(0), (m.str("start") == "Sunday", m.on("weeks")), m.num("cell"), &cx.feeds.marked(), false)),
        "weather" => Some(weather(m, cx)),
        "apps" => Some(apps(m, cx)),
        "launcher" => Some(launcher(m, cx)),
        "title" => title(m, cx),
        "media" => media(m, cx),
        "visualizer" => Some(visualizer(m, cx)),
        "volume" => {
            let v = cx.feeds.volume;
            let glyph = match v.level {
                _ if v.muted => "\u{E74F}",
                l if l < 0.005 => "\u{E74F}",
                l if l < 0.34 => "\u{E993}",
                l if l < 0.67 => "\u{E994}",
                _ => "\u{E995}",
            };
            let mut kids = vec![icon(glyph, t.size + 2.0, t.text)];
            if m.on("percent") {
                kids.push(text(format!("{:.0}%", v.level * 100.0), t.number(t.size, Weight::Regular), t.text));
            }
            Some(alt(stack(cx.vertical, 6.0, kids).pad(6.0, 5.0).press(key_of(&m.id), Act::Mute(m.num("step") / 100.0)), Act::Quick))
        }
        "monitor" if m.str("metric") == "Network" && cx.widget => Some(board::speeds(cx)),
        "monitor" if m.str("metric") == "Network" => Some(board::speeds(cx).press(key_of(&m.id), Act::Pc)),
        "rings" => board::rings(m, cx),
        "levels" => Some(board::levels(m, cx)),
        "search" => Some(board::search(m, cx)),
        "sun" => Some(board::sun(m, cx)),
        "clocks" => Some(board::clocks(m, cx)),
        "monitor" if cx.widget => Some(monitor(m, cx)),
        "monitor" => Some(monitor(m, cx).press(key_of(&m.id), Act::Pc)),
        "battery" if cx.widget => battery(m, cx),
        "battery" => battery(m, cx).map(|n| n.press(key_of(&m.id), Act::Settings("powersleep"))),
        "network" => {
            let n = &cx.feeds.network;
            let glyph = if !n.online && !cx.preview { "\u{F384}" } else if n.wifi || !n.online { "\u{E701}" } else { "\u{E839}" };
            let mut kids = vec![icon(glyph, t.size + 2.0, t.text.fade(if n.online || cx.preview { 1.0 } else { 0.5 }))];
            if m.on("name") && !cx.vertical {
                let name = if n.name.is_empty() { tr("Offline") } else { &n.name };
                kids.push(text(name, t.font(t.size, Weight::Regular), t.text).capped(cx.scale, 160.0));
            }
            Some(row(6.0, kids).pad(6.0, 5.0).press(key_of(&m.id), Act::Settings("network")))
        }
        "devices" => board::devices(m, cx),
        "watched" => board::watched(m, cx),
        "games" => Some(board::games(m, cx)),
        "rates" => Some(board::rates(m, cx)),
        "quick" => button(if m.str("icon") == "Sliders" { "\u{E9E9}" } else { "\u{E713}" }, Act::Quick),
        "tray" if m.str("icon") == "Circle" => Some(circled_arrow(t.size + 2.0, t.text).pad(6.0, 5.0).press(key_of(&m.id), Act::Tray)),
        "tray" => button("\u{E70E}", Act::Tray),
        "bluetooth" => button("\u{E702}", Act::Settings("bluetooth")),
        "user" => Some(user(m, cx)),
        "tile" => Some(alt(icon("\u{E8A9}", t.size + 1.0, t.text).pad(6.0, 5.0).press(key_of(&m.id), Act::Tile), Act::PutBack)),
        "notifications" => button("\u{EA8F}", Act::Notifications),
        "power" => button("\u{E7E8}", Act::PowerMenu),
        "photo" => Some(photo(m, cx)),
        "note" => {
            let words = m.str("text");
            let (words, ink) = if words.trim().is_empty() { (tr("Write something"), t.muted) } else if words == "Write something" { (tr(words), t.text) } else { (words, t.text) };
            Some(text(words, t.font(m.num("size"), Weight::Regular), ink).wrapped(cx.room).writes(&m.id))
        }
        "countdown" => Some(countdown(m, cx)),
        "timer" => Some(timer(m, cx)),
        "text" => {
            let paint = match m.str("color") {
                "Muted" => t.muted.into(),
                "Accent" => t.gradient(0.0),
                _ => t.text.into(),
            };
            let n = text(m.str("text"), t.font(m.num("size"), Weight::parse(m.str("weight"))).tracking(m.num("tracking")), paint);
            Some(if cx.widget { n.wrapped(cx.room) } else { n })
        }
        "desktops" => desktops(m, cx),
        "language" => {
            let l = &cx.feeds.language[(m.str("letters") == "Three") as usize];
            let l = if l.is_empty() { "--" } else { l };
            Some(text(l, t.font(m.num("size"), Weight::SemiBold), t.text).pad(7.0, 5.0).press(key_of(&m.id), Act::Language))
        }
        "desk" => Some(own_or_line(m, cx, shell::DESKTOP, "\u{E7F4}").pad(6.0, 5.0).press(key_of(&m.id), Act::ShowDesktop)),
        "bin" => {
            let (s, n) = (m.num("size"), cx.feeds.bin);
            let mut kids = vec![own_or_line(m, cx, if n > 0 { shell::BIN_FULL } else { shell::BIN_EMPTY }, "\u{E74D}")];
            if m.on("count") && n > 0 {
                kids.push(text(n.to_string(), t.number(s * 0.86, Weight::Regular), t.muted));
            }
            Some(alt(stack(cx.vertical, 5.0, kids).pad(6.0, 5.0).press(key_of(&m.id), Act::Bin), Act::EmptyBin))
        }
        "group" => Some(group(m, cx)),
        "folder" => {
            let place = own_picture(m).unwrap_or_default();
            Some(own_or_line(m, cx, &place, "\u{E8B7}").pad(6.0, 5.0).press(key_of(&m.id), Act::Files(place)))
        }
        "custom" => {
            let found = cx.feeds.texts.get(m.str("path")).map(|t| t.1.clone()).filter(|t| !t.trim().is_empty());
            let words: &str = found.as_deref().unwrap_or(if m.str("path").is_empty() { custom::EXAMPLE } else { "> The file is empty or gone" });
            if cx.widget {
                return Some(custom::draw(words, m.num("size"), t, cx.room, cx.zone));
            }
            Some(text(custom::first(words)?, t.font(m.num("size"), Weight::Regular), t.text).capped(cx.scale, if cx.vertical { cx.surface.thickness - 8.0 } else { 260.0 }).pad(6.0, 4.0))
        }
        "script" => Some(script::build(m, cx)),
        "awake" => {
            let paint = if cx.feeds.awake { t.gradient(45.0) } else { t.text.fade(0.6).into() };
            Some(icon("\u{E706}", m.num("size"), paint).pad(6.0, 5.0).press(key_of(&m.id), Act::Awake))
        }
        "specs" => Some(specs(m, cx)),
        "shortcut" => Some(shortcut(m, cx)),
        "todo" => Some(todo(m, cx)),
        "habits" => Some(board::habits(m, cx)),
        "agenda" => Some(board::agenda(m, cx)),
        "news" => Some(board::news(m, cx)),
        "dates" if cx.widget => Some(board::dates(m, cx).writes(&m.id)),
        "dates" => Some(board::dates(m, cx)),
        "busy" => board::busy(m, cx),
        "world" => Some(world(m, cx)),
        "progress" => Some(progress(m, cx)),
        "moon" => Some(moon(m, cx)),
        "greeting" => Some(greeting(m, cx)),
        "separator" => {
            let (len, sp, flat, c) = (m.num("length"), m.num("space"), cx.vertical || cx.widget, t.text.with_alpha(0.22));
            let (w, h) = if flat { (len.min(cx.room), 1.0 + 2.0 * sp) } else { (1.0 + 2.0 * sp, len) };
            Some(fixed(w, h, move |g, r| {
                let line = if flat { Rect::new(r.x, r.y + sp, r.w, 1.0) } else { Rect::new(r.x + sp, r.y, 1.0, r.h) };
                g.fill(line, 0.0, c);
            }))
        }
        "spacer" => {
            let s = m.num("size");
            Some(if cx.vertical || cx.widget { fixed(1.0, s, |_, _| {}) } else { fixed(s, 1.0, |_, _| {}) })
        }
        _ => None,
    }
}

fn alt(mut n: Node, to: Act) -> Node {
    if let Node::Press { alt, .. } = &mut n {
        *alt = to;
    }
    n
}

pub fn logo(size: f32, paint: Paint) -> Node {
    fixed(size, size, move |g, r| {
        let (w, side) = (size * 0.26, size * 0.13);
        let (x, y) = (r.x + side, r.y + size * 0.04);
        g.fill(Rect::new(x, y, w, size * 0.92), 0.0, paint);
        g.fill(Rect::new(x, y + size * 0.92 - w, size - 2.0 * side, w), 0.0, paint);
    })
}

fn ring(size: f32, t: &Look) -> Node {
    let (line, fill) = (t.text, t.accent.mix(t.surface, 0.45));
    fixed(size, size, move |g, r| {
        let (cx, cy, radius) = (r.cx(), r.cy(), size * 0.42);
        let mut half: Vec<(f32, f32)> = Vec::new();
        for i in 0..=24 {
            let (s, c) = (PI * i as f32 / 24.0).sin_cos();
            half.push((cx + c * radius, cy + s * radius));
        }
        g.polygon(&half, fill);
        g.stroke(Rect::new(cx - size / 2.0 + 1.0, cy - size / 2.0 + 1.0, size - 2.0, size - 2.0), size / 2.0, (size * 0.06).max(1.4), line);
    })
}

fn tiles(size: f32, c: Color) -> Node {
    fixed(size, size, move |g, r| {
        let one = size * 0.42;
        for (x, y) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            g.fill(Rect::new(r.x + x * (size - one), r.y + y * (size - one), one, one), size * 0.12, c);
        }
    })
}

fn colours(size: f32) -> Node {
    const DOTS: [u32; 9] = [0xFF6B5E, 0xFFB340, 0x53C66A, 0x3FB6F2, 0x5B7BF7, 0xB66BE8, 0xF76FA8, 0x8E98A8, 0x36C5B4];
    fixed(size, size, move |g, r| {
        let b = r.inset(size * 0.01);
        g.fill(b, b.w * 0.25, Paint::Linear(Color::rgb(0xFDFDFE), Color::rgb(0xDFE3EA), 90.0));
        g.stroke(b, b.w * 0.25, 1.0, Color::WHITE.with_alpha(0.5));
        let (one, step) = (b.w * 0.18, b.w * 0.255);
        for (i, c) in DOTS.iter().enumerate() {
            let (x, y) = ((i % 3) as f32 - 1.0, (i / 3) as f32 - 1.0);
            g.fill(Rect::new(b.cx() + x * step - one / 2.0, b.cy() + y * step - one / 2.0, one, one), one * 0.3, Color::rgb(*c));
        }
    })
}

fn beside_apps(cx: &Cx, size: f32, n: Node) -> Node {
    let s = cx.surface;
    if s.kind != Kind::Dock || s.edge != Edge::Bottom || s.tile(cx.look.padding).is_some() {
        return n;
    }
    column(0.0, Align::Center, vec![n, fixed(size, 8.0, |_, _| {})])
}

pub fn call_mark(g: &mut Canvas, icon: Rect) {
    let d = (icon.w * 0.28).clamp(7.0, 14.0);
    let at = Rect::new(icon.right() - d * 0.85, icon.y - d * 0.15, d, d);
    g.fill(at.inset(-1.5), d, Color::BLACK.with_alpha(0.45));
    g.fill(at, d / 2.0, Color::rgb(0xFF453A));
}

fn group(m: &Module, cx: &Cx) -> Node {
    let (t, s, apps) = (cx.look, m.num("size"), m.list("apps"));
    let known: Vec<_> = apps.iter().filter(|id| cx.feeds.app(id).is_some()).take(4).map(|id| cx.feeds.app_icon(id, (s * 0.38 * cx.scale).ceil() as i32)).collect();
    let (back, blank) = (t.text.with_alpha(0.14), t.text.with_alpha(0.16));
    let calls = !cx.feeds.wanting.is_empty() && cx.feeds.windows.iter().any(|w| cx.feeds.wanting.contains(&w.hwnd) && cx.feeds.owner(w).is_some_and(|a| apps.contains(&a.id)));
    let face = fixed(s, s, move |g, r| {
        g.fill(r, s * 0.24, back);
        let (small, gap) = (s * 0.36, s * 0.07);
        for i in 0..4 {
            let step = |n: usize| (n as f32 - 0.5) * (small + gap) - small / 2.0;
            let b = Rect::new(r.cx() + step(i % 2), r.cy() + step(i / 2), small, small);
            match known.get(i) {
                Some(Some(img)) => g.image(img, b, 0.0, 1.0, false),
                Some(None) => g.fill(b, small * 0.24, blank),
                None if known.is_empty() => g.fill(b.inset(small * 0.1), small * 0.24, blank),
                None => {}
            }
        }
        if calls {
            call_mark(g, r);
        }
    });
    beside_apps(cx, s, face).pad(4.0, 0.0).press(key_of(&m.id), Act::Group(m.str("name").trim().into(), apps))
}

fn circled_arrow(size: f32, c: Color) -> Node {
    fixed(size, size, move |g, r| {
        g.stroke(r.inset(1.0), size / 2.0, 1.2, c);
        let (w, h) = (size * 0.2, size * 0.1);
        g.polyline(&[(r.cx() - w, r.cy() - h + 0.5), (r.cx(), r.cy() + h + 0.5), (r.cx() + w, r.cy() - h + 0.5)], false, 1.2, c);
    })
}

fn plug(size: f32, c: Color) -> Node {
    fixed(size, size, move |g, r| {
        let at = |x: f32, y: f32| (r.x + size * x, r.y + size * y);
        for x in [0.35, 0.65] {
            g.polyline(&[at(x, 0.06), at(x, 0.3)], false, 1.2, c);
        }
        g.polyline(&[at(0.18, 0.31), at(0.82, 0.31), at(0.82, 0.48), at(0.62, 0.68), at(0.38, 0.68), at(0.18, 0.48)], true, 1.2, c);
        g.polyline(&[at(0.5, 0.68), at(0.5, 0.95)], false, 1.2, c);
    })
}

pub fn own_picture(m: &Module) -> Option<String> {
    match m.kind.as_str() {
        "desk" => Some(shell::DESKTOP.into()),
        "folder" => files::place(m.str("place"), m.str("path")).map(|p| p.to_string_lossy().into_owned()),
        _ => None,
    }
}

fn own_or_line(m: &Module, cx: &Cx, id: &str, glyph: &'static str) -> Node {
    let (s, c) = (m.num("size"), cx.look.text);
    if m.str("icon") != "Windows" {
        return icon(glyph, s, c);
    }
    match cx.feeds.icon(id, (s * cx.scale).ceil() as i32) {
        Some(img) => beside_apps(cx, s, fixed(s, s, move |g, r| g.image(&img, r, 0.0, 1.0, false))),
        None => icon(glyph, s, c),
    }
}

fn user(m: &Module, cx: &Cx) -> Node {
    let (t, s, who) = (cx.look, m.num("size"), &cx.feeds.person);
    let mut kids = Vec::new();
    if m.on("picture") {
        let px = (s * cx.scale).ceil() as u32;
        let img = cx.feeds.picture(&who.picture, (px, px));
        let round = if m.str("shape") == "Circle" { s / 2.0 } else { s * 0.24 };
        let (back, ink) = (t.text, t.surface);
        kids.push(fixed(s, s, move |g, r| match &img {
            Some(i) => g.image(i, r, round, 1.0, true),
            None => {
                g.fill(r, round, back);
                g.text_center("\u{E77B}", &Font::new(ICONS, s * 0.68), r, ink);
            }
        }));
    }
    let name = if m.str("name").trim().is_empty() { &who.name } else { m.str("name").trim() };
    if !name.is_empty() && !cx.vertical {
        kids.push(text(name, t.font((s * 0.82).max(t.size), Weight::SemiBold), t.text).capped(cx.scale, 220.0));
    }
    row((s * 0.28).max(4.0), kids).pad(6.0, 4.0).press(key_of(&m.id), Act::PowerMenu)
}

fn launcher(m: &Module, cx: &Cx) -> Node {
    let (t, s) = (cx.look, m.num("size"));
    let glyph = match m.str("icon") {
        "Grid" => icon("\u{E71D}", s, t.text),
        "Search" => icon("\u{E721}", s, t.text),
        "Home" => icon("\u{E80F}", s, t.text),
        "Ring" => ring(s, t),
        "Tiles" => tiles(s, t.text),
        "Colours" => beside_apps(cx, s, colours(s)),
        _ => logo(s, t.accent.into()),
    };
    let mut kids = vec![glyph];
    if !m.str("label").is_empty() && !cx.vertical {
        kids.push(text(m.str("label"), t.font(t.size, Weight::SemiBold), t.text));
    }
    let side = if m.str("icon") == "Colours" { 3.0 } else { 7.0 };
    row(7.0, kids).pad(side, 5.0).press(key_of(&m.id), Act::Launcher)
}

fn hands(m: &Module, now: &windows::Win32::Foundation::SYSTEMTIME) -> String {
    let s = clock::time(now, m.on("hours24"), m.on("seconds"));
    if m.on("zero") && s.as_bytes().get(1) == Some(&b':') { format!("0{s}") } else { s }
}

fn cast(line: String, font: Font, paint: Color, scale: f32) -> Node {
    let (w, h) = measure(&line, &font, scale, None);
    fixed(w, h, move |g, r| {
        g.text(&line, &font, r.x, r.y + 1.0, Color::BLACK.with_alpha(0.3));
        g.text(&line, &font, r.x, r.y, paint);
    })
}

fn poster(m: &Module, cx: &Cx) -> Node {
    let (t, size, now) = (cx.look, m.num("size"), clock::now());
    let weight = Weight::parse(m.str("weight"));
    let whole = hands(m, &now);
    let (digits, half) = whole.split_once(' ').unwrap_or((&whole, ""));
    let (big, small, tiny) = (t.number(size, weight), t.number(size * 0.55, weight), t.number(size * 0.3, weight));
    let mut line: Vec<(String, Font, Color, f32, f32)> = Vec::new();
    let mut x = 0.0;
    let mut put = |s: &str, font: &Font, alpha: f32, least: f32, before: f32| {
        let w = measure(s, font, cx.scale, None).0;
        let room = w.max(least);
        let up = if font.size < size * 0.5 { size * 0.04 } else { 0.0 };
        line.push((s.into(), font.clone(), t.text.fade(alpha), x + before + (room - w) / 2.0, 0.215 * size - 0.38 * font.size - up));
        x += before + room;
    };
    for (i, part) in digits.split(':').enumerate() {
        match i {
            0 => put(part, &big, 1.0, 0.0, 0.0),
            1 => {
                put(":", &big, 0.42, size * 0.36, 0.0);
                put(part, &big, 1.0, 0.0, 0.0);
            }
            _ => {
                put(":", &small, 0.42, size * 0.17, 0.0);
                put(part, &small, 0.62, 0.0, 0.0);
            }
        }
    }
    if !half.is_empty() {
        put(half, &tiny, 0.74, 0.0, size * 0.07);
    }
    let time = fixed(x, size, move |g, r| {
        for (s, font, c, x, y) in &line {
            g.text(s, font, r.x + x, r.y + y + 1.5, Color::BLACK.with_alpha(0.25));
            g.text(s, font, r.x + x, r.y + y, *c);
        }
    });
    let word = (size * 0.25).max(11.0);
    let day = clock::date(&now, "dddd").to_uppercase();
    let first = cx.widget && m.on("depth");
    let mut kids = vec![cast(day, t.font(word, Weight::SemiBold).tracking(word * 0.12), t.accent, cx.scale), time];
    if m.str("date") != "Hidden" {
        let format = match (m.str("date"), m.on("hours24")) {
            ("Short", true) => "d MMM yyyy",
            ("Short", false) => "MMM d, yyyy",
            (_, true) => "d MMMM yyyy",
            _ => "MMMM d, yyyy",
        };
        let date = cast(clock::date(&now, format), t.font(word, Weight::SemiBold).tracking(word * 0.02), t.text.fade(0.74), cx.scale);
        kids.insert(if first { 1 } else { 2 }, date);
    }
    column(4.0, cx.zone, kids)
}

fn digital(m: &Module, cx: &Cx) -> Node {
    let (t, size, now) = (cx.look, m.num("size"), clock::now());
    let stacked = m.str("stack") == "Stacked" || cx.vertical;
    let weight = Weight::parse(m.str("weight"));
    let time = if m.str("face") == "Words" && !cx.vertical {
        let line = text(clock::words(now.wHour, now.wMinute), t.font(size, weight), t.text);
        if cx.widget && stacked { line.wrapped(cx.room) } else { line }
    } else {
        text(hands(m, &now), t.number(size, weight), t.text)
    };
    let format = match m.str("date") {
        "Long" => "dddd, d MMMM",
        "Short" => "ddd d MMM",
        _ => "",
    };
    if m.str("order") == "Date first" && !stacked && !format.is_empty() && m.str("face") != "Words" {
        let line = text(format!("{}, {}", clock::date(&now, format), hands(m, &now)), t.number(size, weight), t.text);
        return if cx.widget { line } else { line.pad(8.0, 4.0).press(key_of(&m.id), Act::Calendar) };
    }
    let mut kids = vec![time];
    if !format.is_empty() {
        let share = if m.str("face") == "Words" { 0.34 } else { 0.2 };
        let s = match stacked {
            true if size > 40.0 => size * share,
            true if cx.widget => (size * 0.78).min(13.0),
            true => size * 0.78,
            false => size * 0.92,
        };
        let date = text(clock::date(&now, format), t.font(s.max(10.0), Weight::Regular), t.muted);
        kids.insert(if cx.widget && stacked && m.on("depth") { 0 } else { 1 }, date);
    }
    let align = if cx.widget { cx.zone } else { Align::Center };
    let body = Node::Stack { vertical: stacked, gap: if stacked { 0.0 } else { 8.0 }, align: if stacked { align } else { Align::Center }, kids };
    if cx.widget { body } else { body.pad(8.0, 4.0).press(key_of(&m.id), Act::Calendar) }
}

fn day_line(m: &Module, now: &windows::Win32::Foundation::SYSTEMTIME) -> Option<String> {
    let format = match m.str("date") {
        "Long" => "dddd, d MMMM",
        "Short" => "ddd d MMM",
        _ => return None,
    };
    Some(clock::date(now, format))
}

fn flip(m: &Module, cx: &Cx) -> Node {
    let (t, size, now) = (cx.look, m.num("size"), clock::now());
    let (font, whole) = (t.number(size, Weight::parse(m.str("weight"))), hands(m, &now));
    let (digits, half) = whole.split_once(' ').unwrap_or((&whole, ""));
    let (face, ink, seam) = (t.surface.mix(t.text, 0.13), t.text, t.surface.with_alpha(0.85));
    let (w, h) = (measure("00", &font, cx.scale, None).0 + size * 0.42, size * 1.3);
    let cards = digits.split(':').map(|part| {
        let (part, font) = (part.to_string(), font.clone());
        fixed(w, h, move |g, r| {
            let round = (size * 0.16).min(18.0);
            g.fill(r, round, face);
            g.clipped(Rect::new(r.x, r.cy(), r.w, r.h / 2.0), |g| g.fill(r, round, Color::BLACK.with_alpha(0.14)));
            g.text_center(&part, &font, r, ink);
            g.fill(Rect::new(r.x, r.cy() - (size * 0.012).max(0.75), r.w, (size * 0.024).max(1.5)), 0.0, seam);
        })
    });
    let mut line: Vec<Node> = cards.collect();
    if !half.is_empty() {
        line.push(text(half, t.font((size * 0.26).max(10.0), Weight::SemiBold), t.muted));
    }
    let mut kids = vec![row(size * 0.13, line)];
    kids.extend(day_line(m, &now).map(|d| text(d, t.font((size * 0.24).max(11.0), Weight::Regular), t.muted)));
    column(size * 0.14, cx.zone, kids)
}

fn ring_clock(m: &Module, cx: &Cx) -> Node {
    let (t, size, now) = (cx.look.clone(), m.num("size"), clock::now());
    let (font, whole) = (t.number(size, Weight::parse(m.str("weight"))), hands(m, &now));
    let day = day_line(m, &now);
    let small = t.font((size * 0.3).max(10.0), Weight::Regular);
    let wide = measure(&whole, &font, cx.scale, None).0.max(day.as_ref().map_or(0.0, |d| measure(d, &small, cx.scale, None).0));
    let d = (wide + size * 1.5).max(size * 3.2);
    let part = if m.on("seconds") { now.wSecond as f32 / 60.0 } else { now.wMinute as f32 / 60.0 };
    fixed(d, d, move |g, r| {
        let s = (d * 0.035).max(2.5);
        let radius = (d - s) / 2.0;
        g.arc(r.cx(), r.cy(), radius, 0.0, TAU, s, t.text.with_alpha(0.14));
        g.arc(r.cx(), r.cy(), radius, -PI / 2.0, TAU * part.max(0.004), s, t.gradient(45.0));
        let up = if day.is_some() { size * 0.2 } else { 0.0 };
        g.text_center(&whole, &font, r.shift(0.0, -up), t.text);
        if let Some(day) = &day {
            g.text_center(day, &small, r.shift(0.0, size * 0.52), t.muted);
        }
    })
}

fn glass_clock(m: &Module, cx: &Cx) -> Node {
    let (t, size, now) = (cx.look, m.num("size"), clock::now());
    let (font, ink, whole) = (t.number(size, Weight::parse(m.str("weight"))), t.text, hands(m, &now));
    let (w, h) = measure(&whole, &font, cx.scale, None);
    let time = fixed(w, h, move |g, r| g.glass_text(&whole, &font, r.x, r.y, ink));
    if m.str("date") == "Hidden" {
        return time;
    }
    let format = if m.str("date") == "Long" { "dddd, d MMMM" } else { "ddd d MMM" };
    let day = cast(clock::date(&now, format), t.font((size * 0.17).max(11.0), Weight::SemiBold), t.text, cx.scale);
    column(-size * 0.17, cx.zone, vec![day, time])
}

fn analog(m: &Module, cx: &Cx) -> Node {
    let t = cx.look.clone();
    let mut d = (m.num("size") * 2.0).max(24.0);
    if !cx.widget {
        d = d.min(cx.surface.thickness - 10.0);
    }
    let (now, seconds) = (clock::now(), m.on("seconds"));
    fixed(d, d, move |g, b| {
        let (r, cx, cy) = (d / 2.0, b.cx(), b.cy());
        let ray = |a: f32, from: f32, to: f32| {
            let (s, c) = (a * TAU).sin_cos();
            [(cx + s * from, cy - c * from), (cx + s * to, cy - c * to)]
        };
        for i in 0..60 {
            let major = i % 5 == 0;
            if major || d >= 120.0 {
                let c = if major { t.text.with_alpha(0.9) } else { t.muted.with_alpha(0.6) };
                g.polyline(&ray(i as f32 / 60.0, r * if major { 0.88 } else { 0.94 }, r * 0.98), false, (r / 55.0).max(1.0), c);
            }
        }
        let (h, mi, s) = (now.wHour as f32, now.wMinute as f32, now.wSecond as f32);
        g.polyline(&ray((h % 12.0 + mi / 60.0) / 12.0, 0.0, r * 0.52), false, (r / 20.0).max(2.0), t.text);
        g.polyline(&ray((mi + s / 60.0) / 60.0, 0.0, r * 0.8), false, (r / 30.0).max(1.5), t.text);
        if seconds {
            g.polyline(&ray(s / 60.0, -r * 0.12, r * 0.86), false, (r / 70.0).max(1.0), t.accent);
        }
        let dot = r * 0.1;
        g.fill(Rect::new(cx - dot / 2.0, cy - dot / 2.0, dot, dot), dot / 2.0, t.gradient(45.0));
    })
}

pub fn calendar(t: &Look, offset: i32, (sunday, weeks): (bool, bool), cell: f32, marks: &[crate::dates::Date], opens: bool) -> Node {
    let today = clock::today();
    let (y, mo, _) = clock::civil(today);
    let index = y * 12 + mo - 1 + offset;
    let (y, mo) = (index.div_euclid(12), index.rem_euclid(12) + 1);
    let first = clock::days(y, mo, 1);
    let lead = (clock::weekday(first) - if sunday { 0 } else { 1 }).rem_euclid(7);
    let fs = (cell * 0.4).max(10.0);
    let side = if weeks { cell * 0.8 } else { 0.0 };
    let turn = |g: &str, key: &str, act: Act| icon(g, fs - 2.0, t.muted).pad(6.0, 6.0).press(key_of(key), act);
    let mut keys = vec![turn("\u{E76B}", "month-back", Act::Month(-1)), turn("\u{E76C}", "month-next", Act::Month(1))];
    if offset != 0 {
        keys.insert(0, turn("\u{E8D1}", "month-today", Act::Today));
    }
    let head = Node::Split {
        w: cell * 7.0 + side - 8.0,
        left: Box::new(text(clock::date(&clock::system(first), "MMMM yyyy"), t.font(fs + 3.0, Weight::SemiBold), t.text)),
        right: Box::new(row(2.0, keys)),
    };
    let look = Rc::new(t.clone());
    let l = look.clone();
    let mut rows = vec![fixed(cell * 7.0 + side, cell * 0.8, move |g, r| {
        for i in 0..7 {
            let name = clock::date(&clock::system(first - lead + i), "ddd");
            let short: String = name.chars().take(2).collect();
            g.text_center(&short, &l.font(fs - 1.0, Weight::Regular), Rect::new(r.x + side + i as f32 * cell, r.y - cell * 0.1, cell, cell), l.muted);
        }
    })];
    for w in 0..6 {
        let monday = first - lead + w * 7;
        let l = look.clone();
        let mut line = Vec::with_capacity(8);
        if weeks {
            line.push(fixed(side, cell, move |g, r| {
                g.text_center(&clock::week(monday + 3).to_string(), &l.number(fs - 2.5, Weight::Regular), Rect::new(r.x, r.y, side * 0.8, cell), l.muted.fade(0.6));
            }));
        }
        for day in monday..monday + 7 {
            let (l, marked) = (look.clone(), marks.iter().any(|x| x.falls_on(day)));
            let face = fixed(cell, cell, move |g, b| {
                let (_, m, d) = clock::civil(day);
                let is_today = day == today;
                if is_today {
                    g.fill(b.inset(2.0), l.radius.min(cell / 2.0), l.gradient(45.0));
                }
                let c = if is_today { l.accent.readable() } else if m == mo { l.text } else { l.muted.fade(0.45) };
                g.text_center(&d.to_string(), &l.number(fs, if is_today { Weight::Bold } else { Weight::Regular }), b, c);
                if marked {
                    let dot = Rect::new(b.cx() - 2.0, b.bottom() - cell * 0.2, 4.0, 4.0);
                    g.fill(dot, 2.0, if is_today { c } else if m == mo { l.accent } else { l.accent.fade(0.45) });
                }
            });
            line.push(if opens { face.press(key_of(&("day", day)), Act::Day(day)) } else { face });
        }
        rows.push(row(0.0, line));
    }
    let grid = column(0.0, Align::Start, rows);
    column(4.0, Align::Center, vec![head, grid])
}

fn month(t: &Look, sunday: bool, cell: f32) -> Node {
    let today = clock::today();
    let (y, mo, _) = clock::civil(today);
    let first = clock::days(y, mo, 1);
    let lead = (clock::weekday(first) - if sunday { 0 } else { 1 }).rem_euclid(7);
    let next = if mo == 12 { clock::days(y + 1, 1, 1) } else { clock::days(y, mo + 1, 1) };
    let count = next - first;
    let weeks = (lead + count + 6) / 7;
    let (fs, high) = (cell * 0.52, cell * 0.92);
    let look = t.clone();
    let name = clock::date(&clock::system(first), "MMMM").to_uppercase();
    fixed(cell * 7.0, fs * 1.7 + high * (weeks + 1) as f32, move |g, r| {
        g.text(&name, &look.font(fs, Weight::Bold), r.x + cell * 0.22, r.y, look.text);
        let top = r.y + fs * 1.7;
        let at = |i: i32, row: i32| Rect::new(r.x + i as f32 * cell, top + row as f32 * high, cell, high);
        let rest = |i: i32| if sunday { i % 6 == 0 } else { i > 4 };
        for i in 0..7 {
            let short: String = clock::date(&clock::system(first - lead + i), "ddd").chars().take(1).collect();
            g.text_center(&short, &look.font(fs - 1.0, Weight::SemiBold), at(i, 0), look.text.fade(if rest(i) { 0.55 } else { 0.8 }));
        }
        for d in 0..count {
            let (i, is_today) = ((lead + d) % 7, first + d == today);
            let b = at(i, 1 + (lead + d) / 7);
            if is_today {
                g.fill(Rect::new(b.cx() - high / 2.0, b.y, high, high), high / 2.0, look.text);
            }
            let ink = if is_today { look.text.readable() } else { look.text.fade(if rest(i) { 0.55 } else { 1.0 }) };
            g.text_center(&(d + 1).to_string(), &look.number(fs, Weight::SemiBold), b, ink);
        }
    })
}

pub fn sky(g: &mut Canvas, r: Rect, (code, day): (u32, bool), paint: impl Into<Paint>) {
    let (paint, s) = (paint.into(), r.w);
    let glyph = match code {
        0 if day => "\u{E706}",
        0 => "\u{E708}",
        _ => "\u{E753}",
    };
    let falls = matches!(code, 51..=67 | 71..=77 | 80..=86 | 95..);
    let at = if falls { Rect::new(r.x, r.y - s * 0.16, s, s) } else { r };
    g.text_center(glyph, &Font::new(ICONS, s), at, paint);
    if !falls {
        return;
    }
    let y = r.y + s * 0.76;
    if code >= 95 {
        g.text_center("\u{E945}", &Font::new(ICONS, s * 0.42), Rect::new(r.x + s * 0.28, y - s * 0.06, s * 0.44, s * 0.4), paint);
        return;
    }
    let snow = matches!(code, 71..=77 | 85 | 86);
    let (w, h) = if snow { (s * 0.13, s * 0.13) } else { ((s * 0.075).max(1.2), s * 0.22) };
    for (i, x) in [0.28, 0.5, 0.72].into_iter().enumerate() {
        g.fill(Rect::new(r.x + s * x - w / 2.0, y + if i == 1 { s * 0.08 } else { 0.0 }, w, h), w / 2.0, paint);
    }
}

pub fn painted_sky(g: &mut Canvas, r: Rect, (code, day): (u32, bool), bright: bool) {
    let s = r.w;
    let (sun, moon, cloud, rain) = (Color::rgb(0xFFC83D), Color::rgb(0xE8E4D0), Color::rgb(0xE3E6EC), Color::rgb(0x4D7CF0));
    let falls = matches!(code, 51..=67 | 71..=77 | 80..=86 | 95..);
    let dot = |x: f32, y: f32, d: f32| Rect::new(r.x + s * x - s * d / 2.0, r.y + s * y - s * d / 2.0, s * d, s * d);
    if code == 0 {
        g.fill(dot(0.5, 0.5, 0.56), s, if day { sun } else { moon });
        for i in (0..8).filter(|_| day) {
            let (y, x) = (TAU * i as f32 / 8.0).sin_cos();
            g.polyline(&[(r.cx() + x * s * 0.37, r.cy() + y * s * 0.37), (r.cx() + x * s * 0.48, r.cy() + y * s * 0.48)], false, (s * 0.08).max(1.0), sun);
        }
        return;
    }
    let up = if falls { 0.12 } else { 0.0 };
    if code < 3 {
        g.fill(dot(0.68, 0.34, 0.46), s, if day { sun } else { moon });
    }
    let shade = if code >= 3 { cloud.mix(Color::rgb(0x8E97A8), if code == 3 { 0.15 } else { 0.05 }) } else { cloud };
    let shade = if bright { shade.mix(Color::rgb(0x6F7C92), 0.5) } else { shade };
    g.fill(dot(0.3, 0.6 - up, 0.4), s, shade);
    g.fill(dot(0.52, 0.48 - up, 0.52), s, shade);
    g.fill(dot(0.76, 0.6 - up, 0.38), s, shade);
    g.fill(Rect::new(r.x + s * 0.2, r.y + s * (0.56 - up), s * 0.64, s * 0.24), s * 0.12, shade);
    if code >= 95 {
        g.text_center("\u{E945}", &Font::new(ICONS, s * 0.44), Rect::new(r.x + s * 0.28, r.y + s * 0.62, s * 0.44, s * 0.4), sun);
    } else if falls {
        let snow = matches!(code, 71..=77 | 85 | 86);
        for (x, y) in [(0.3, 0.8), (0.52, 0.86), (0.74, 0.8)] {
            if snow {
                g.fill(dot(x, y + 0.04, 0.13), s, if bright { shade } else { Color::WHITE });
            } else {
                g.polyline(&[(r.x + s * (x + 0.04), r.y + s * (y - 0.06)), (r.x + s * (x - 0.03), r.y + s * (y + 0.12))], false, (s * 0.08).max(1.1), rain);
            }
        }
    }
}

fn forecast(w: &crate::win::weather::Weather, fahrenheit: bool, cx: &Cx) -> Node {
    let (t, days) = (cx.look, w.ahead.clone());
    let (font, text, muted) = (t.font(13.0, Weight::Regular), t.text, t.muted);
    let show = move |c: f32| format!("{:.0}\u{B0}", if fahrenheit { c * 1.8 + 32.0 } else { c });
    fixed(cx.room.min(340.0), 88.0, move |g, r| {
        let wide = r.w / days.len() as f32;
        for (i, d) in days.iter().enumerate() {
            let line = |y: f32| Rect::new(r.x + wide * i as f32, r.y + y, wide, 18.0);
            g.text_center(&d.name(), &font, line(0.0), muted);
            sky(g, Rect::new(line(0.0).cx() - 9.0, r.y + 24.0, 18.0, 18.0), (d.code, true), text);
            g.text_center(&show(d.high), &font, line(50.0), text);
            g.text_center(&show(d.low), &font, line(70.0), muted);
        }
    })
}

fn weather(m: &Module, cx: &Cx) -> Node {
    let (t, s, city) = (cx.look, m.num("size"), m.str("city").trim());
    let w = cx.feeds.weather.get(city);
    let (glyph, temp, words) = match w {
        Some(w) => {
            let v = if m.str("units") == "Fahrenheit" { w.celsius * 1.8 + 32.0 } else { w.celsius };
            let words = match (m.on("place"), cx.widget) {
                (true, true) => format!("{}, {}", tr(w.text()), w.place),
                (true, false) => w.place.clone(),
                _ => tr(w.text()).into(),
            };
            ((w.code, w.day), format!("{v:.0}\u{B0}"), words)
        }
        None if city.is_empty() => ((3, true), String::new(), tr("Set a city").into()),
        None if cx.feeds.unknown.contains(city) => ((3, true), String::new(), tr("City not found").into()),
        None => ((3, true), "--".into(), city.into()),
    };
    if cx.widget && m.str("layout") == "Square" {
        return today(m, cx, w, glyph, if temp.is_empty() { words } else { temp });
    }
    if let Some(w) = w.filter(|_| cx.widget && m.str("layout") == "Hours") {
        return board::hours(m, cx, w);
    }
    let paint = t.gradient(45.0);
    let tinted = m.str("tone") == "Colour";
    let bright = t.text.luma() < 0.4;
    let mut top = vec![fixed(s + 2.0, s + 2.0, move |g, r| if tinted { painted_sky(g, r, glyph, bright) } else { sky(g, r, glyph, paint) })];
    if !temp.is_empty() {
        top.push(text(temp, t.number(s, Weight::SemiBold), t.text));
    }
    let even = tinted && !cx.widget;
    let words = text(words, t.font(s.clamp(11.0, 18.0), if even { Weight::SemiBold } else { Weight::Regular }), if even { t.text } else { t.muted });
    if cx.widget {
        let mut kids = vec![row(8.0, top), words.capped(cx.scale, cx.room)];
        if let Some(w) = w.filter(|w| m.on("forecast") && !w.ahead.is_empty()) {
            kids.push(forecast(w, m.str("units") == "Fahrenheit", cx).pad(0.0, 8.0));
        }
        return column(4.0, cx.zone, kids);
    }
    if !cx.vertical {
        top.push(words);
    }
    let node = stack(cx.vertical, 6.0, top).pad(6.0, 3.0);
    if w.is_some() { node.press(key_of(&m.id), Act::Weather(city.into(), m.str("units") == "Fahrenheit")) } else { node }
}

fn today(m: &Module, cx: &Cx, w: Option<&crate::win::weather::Weather>, glyph: (u32, bool), temp: String) -> Node {
    let (t, k, room) = (cx.look, cx.scale, cx.room);
    let line = |s: &str, size: f32, weight: Weight, c: Color| text(s, t.font(size, weight), c).capped(k, room);
    let Some(w) = w else { return line(&temp, 16.0, Weight::SemiBold, t.text) };
    let (tinted, ink, bright) = (m.str("tone") == "Colour", t.text, t.text.luma() < 0.4);
    let face = fixed(26.0, 26.0, move |g, r| if tinted { painted_sky(g, r, glyph, bright) } else { sky(g, r, glyph, ink) });
    let show = |c: f32| format!("{:.0}\u{B0}", if m.str("units") == "Fahrenheit" { c * 1.8 + 32.0 } else { c });
    let mut low = vec![face, line(tr(w.text()), 15.0, Weight::SemiBold, t.text)];
    if let Some(d) = w.ahead.first() {
        low.push(line(&format!("{}  {} / {}", d.name(), show(d.high), show(d.low)), 13.5, Weight::SemiBold, t.text.fade(0.75)));
    }
    let top = column(-6.0, Align::Start, vec![line(&w.place, 17.0, Weight::SemiBold, t.text), text(temp, t.number(50.0, Weight::Light), t.text)]);
    let low = column(1.0, Align::Start, low);
    let gap = (cx.surface.height - 2.0 * t.padding - top.size(k).1 - low.size(k).1).max(2.0);
    let body = column(gap, Align::Start, vec![top, low]);
    let h = body.size(k).1;
    Node::Split { w: room, left: Box::new(body), right: Box::new(fixed(0.0, h, |_, _| {})) }
}

fn title(m: &Module, cx: &Cx) -> Option<Node> {
    if cx.vertical {
        return None;
    }
    let (f, t) = (cx.feeds, cx.look);
    let line = |s: &str| text(s, t.font(t.size, Weight::SemiBold), t.text).capped(cx.scale, m.num("width"));
    let title = if f.title.is_empty() { Some(m.str("empty")).filter(|e| *e != "Desktop").unwrap_or(tr("Desktop")) } else { &f.title };
    let front = f.windows.iter().find(|w| w.hwnd == f.active);
    let app = front.and_then(|w| f.owner(w));
    let mut kids = Vec::new();
    if m.on("icon") {
        let id = app.map(|a| a.id.clone()).or(front.map(|w| w.exe.clone())).unwrap_or_else(|| shell::DESKTOP.into());
        if let Some(img) = f.icon(&id, ((t.size + 3.0) * cx.scale).ceil() as i32) {
            kids.push(fixed(t.size + 3.0, t.size + 3.0, move |g, r| g.image(&img, r, 0.0, 1.0, false)));
        }
    }
    match app.filter(|_| m.on("app")) {
        Some(a) => {
            let rest = title.strip_suffix(a.name.as_str()).map_or(title, |r| r.trim_end_matches([' ', '-', '\u{2013}', '\u{2014}']));
            kids.push(line(&if rest.is_empty() || m.on("only") { a.name.clone() } else { format!("{}  -  {rest}", a.name) }));
        }
        None => kids.push(line(title)),
    }
    Some(row(7.0, kids).pad(6.0, 0.0))
}

fn art(img: Option<Rc<Image>>, size: f32, t: &Look) -> Node {
    let (round, paint) = ((t.radius * 0.5).min(size / 3.0), t.gradient(45.0));
    fixed(size, size, move |g, r| match &img {
        Some(i) => g.image(i, r, round, 1.0, true),
        None => g.fill(r, round, paint),
    })
}

pub fn note(g: &mut Canvas, r: Rect, c: Color) {
    let at = |x: f32, y: f32| (r.x + r.w * x, r.y + r.h * y);
    let mut shape = vec![at(0.42, 0.1), at(0.82, 0.0), at(0.82, 0.22), at(0.54, 0.29), at(0.54, 0.82)];
    for i in 0..=16 {
        let (s, k) = (PI * 1.5 * i as f32 / 16.0).sin_cos();
        shape.push(at(0.37 + 0.17 * k, 0.83 + 0.16 * s));
    }
    shape.push(at(0.42, 0.64));
    g.polygon(&shape, c);
}

fn card(m: &Module, cx: &Cx, track: &crate::win::media::Track, idle: bool) -> Node {
    let t = cx.look;
    let side = (cx.surface.height - 2.0 * t.padding).clamp(32.0, 160.0);
    let wide = (cx.room - side - 14.0).max(80.0);
    let cover = cx.feeds.cover.clone().filter(|_| m.on("art"));
    let low = t.accent.r.min(t.accent.g).min(t.accent.b) * 0.44;
    let deep = Color { r: t.accent.r - low, g: t.accent.g - low, b: t.accent.b - low, a: 1.0 };
    let (tile, round, dim) = (deep.with_alpha(0.15), (t.radius * 0.66).min(side / 3.0), deep.with_alpha(0.55));
    let picture = fixed(side, side, move |g, r| match &cover {
        Some(i) => g.image(i, r, round, 1.0, true),
        None => {
            g.fill(r, round, tile);
            note(g, Rect::new(r.cx() - side * 0.1, r.cy() - side * 0.1, side * 0.2, side * 0.2), dim);
        }
    });
    let ink = if idle { t.muted.fade(0.75) } else { t.text };
    let b = |g: &str, act: Act, name: &str| icon(g, 11.0, ink).pad(11.0, 9.0).press(key_of(&(name, &m.id)), act);
    let controls = if m.on("controls") {
        row(1.0, vec![b("\u{F8AC}", Act::Previous, "prev"), b(if track.playing { "\u{F8AE}" } else { "\u{F5B0}" }, Act::PlayPause, "play"), b("\u{F8AD}", Act::Next, "next")])
    } else {
        row(0.0, Vec::new())
    };
    let room = wide - controls.size(cx.scale).0 - 12.0;
    let artist = if track.artist.is_empty() { " " } else { &track.artist };
    let words = column(1.0, Align::Start, vec![
        text(&track.title, t.font(t.size + 1.0, Weight::Bold), t.text).capped(cx.scale, room),
        text(artist, t.font(t.size - 1.0, Weight::SemiBold), t.muted).capped(cx.scale, room),
    ]);
    let head = Node::Split { w: wide, left: Box::new(words), right: Box::new(controls) };
    let gap = (side - head.size(cx.scale).1 - 7.0).max(4.0);
    let (done, back, fill) = (track.progress(), t.text.with_alpha(0.16), t.gradient(0.0));
    let bar = fixed(wide, 7.0, move |g, r| {
        g.fill(Rect::new(r.x, r.y, r.w, 4.0), 2.0, back);
        if done > 0.0 {
            g.fill(Rect::new(r.x, r.y, (r.w * done).max(4.0), 4.0), 2.0, fill);
        }
    });
    row(14.0, vec![picture, column(gap, Align::Start, vec![head, bar])])
}

fn player(m: &Module, cx: &Cx, track: &crate::win::media::Track, idle: bool) -> Node {
    let (t, wide, side) = (cx.look, cx.room, 74.0);
    let cover = cx.feeds.cover.clone().filter(|_| m.on("art"));
    let (blank, dim) = (t.text.with_alpha(0.14), t.text.with_alpha(0.55));
    let picture = fixed(side, side, move |g, r| match &cover {
        Some(i) => g.image(i, r, 18.0, 1.0, true),
        None => {
            g.fill(r, 18.0, blank);
            note(g, Rect::new(r.cx() - 11.0, r.cy() - 13.0, 22.0, 26.0), dim);
        }
    });
    let room = wide - side - 16.0;
    let artist = if track.artist.is_empty() { " " } else { &track.artist };
    let words = column(2.0, Align::Start, vec![
        text(&track.title, t.font(18.0, Weight::SemiBold), t.text).capped(cx.scale, room),
        text(artist, t.font(15.0, Weight::Regular), t.text.fade(0.75)).capped(cx.scale, room),
    ]);
    let stamp = |s: f32| format!("{}:{:02}", s as u32 / 60, s as u32 % 60);
    let (at, length) = (track.at(), track.span.length);
    let (from, left) = if length > 0.0 { (stamp(at), format!("-{}", stamp(length - at))) } else { (" ".into(), " ".into()) };
    let small = t.number(12.0, Weight::SemiBold);
    let times = Node::Split { w: wide, left: Box::new(text(from, small.clone(), t.text.fade(0.85))), right: Box::new(text(left, small, t.text.fade(0.85))) };
    let bar = seek_bar(t, track.progress(), wide, key_of(&("seek", &m.id)));
    let ink = if idle { t.text.fade(0.5) } else { t.text };
    let b = |g: &str, size: f32, act: Act, name: &str| icon(g, size, ink).pad(13.0, 5.0).press(key_of(&(name, &m.id)), act);
    let mut rows = vec![Node::Split { w: wide, left: Box::new(row(16.0, vec![picture, words])), right: Box::new(row(0.0, Vec::new())) }, column(1.0, Align::Center, vec![times, bar])];
    if m.on("controls") {
        rows.push(row(8.0, vec![b("\u{F8AC}", 20.0, Act::Previous, "prev"), b(if track.playing { "\u{F8AE}" } else { "\u{F5B0}" }, 26.0, Act::PlayPause, "play"), b("\u{F8AD}", 20.0, Act::Next, "next")]));
    }
    column(9.0, Align::Center, rows)
}

fn chip(m: &Module, cx: &Cx, track: &crate::win::media::Track, idle: bool) -> Node {
    let t = cx.look;
    let side = cx.surface.tile(t.padding).unwrap_or(cx.surface.thickness - 12.0).max(18.0);
    let room = 96.0;
    let font = t.font((side * 0.29).clamp(9.0, 14.0), Weight::SemiBold);
    let short = |s: &str| fit(s, &font, cx.scale, room - 14.0);
    let lines = if idle { [tr("Nothing is").to_string(), tr("playing").into()] } else { [short(&track.title), short(&track.artist)] };
    let cover = cx.feeds.cover.clone().filter(|_| m.on("art"));
    let (tile, round, ink) = (t.tile(), t.tile_round(side), t.text);
    let (a, b) = (t.accent.mix(t.surface, 0.35), t.accent.mix(t.surface, 0.62));
    let bars = t.surface;
    fixed(side + room, side, move |g, r| {
        g.fill(r, round, tile);
        let face = Rect::new(r.x, r.y, side, side);
        match &cover {
            Some(i) => g.image(i, face, round, 1.0, true),
            None => {
                g.fill(face, round, Paint::Linear(a, b, 45.0));
                for (i, h) in [0.14, 0.26, 0.42, 0.3, 0.48, 0.22, 0.12].into_iter().enumerate() {
                    let x = face.cx() + (i as f32 - 3.0) * side * 0.075;
                    g.fill(Rect::new(x - side * 0.018, face.cy() - side * h / 2.0, side * 0.036, side * h), side * 0.018, bars);
                }
            }
        }
        let words: Vec<&String> = lines.iter().filter(|l| !l.is_empty()).collect();
        let step = font.size * 1.36;
        for (i, l) in words.iter().enumerate() {
            let y = r.cy() + (i as f32 - (words.len() as f32 - 1.0) / 2.0) * step;
            g.text_center(l, &font, Rect::new(r.x + side, y - step / 2.0, room, step), if i == 0 { ink } else { ink.fade(0.85) });
        }
    })
    .press(key_of(&m.id), Act::PlayPause)
}

fn media(m: &Module, cx: &Cx) -> Option<Node> {
    let (t, big) = (cx.look, cx.widget);
    let sample = crate::win::media::Track { title: tr("Nothing is playing").into(), ..Default::default() };
    let track = match &cx.feeds.media {
        Some(x) => x,
        None if cx.preview || !m.on("hide") => &sample,
        None => return None,
    };
    let idle = cx.feeds.media.is_none();
    match m.str("layout") {
        "Card" if big => return Some(card(m, cx, track, idle)),
        "Player" if big => return Some(player(m, cx, track, idle)),
        "Wide" if big => return Some(board::song(m, cx, track, idle)),
        "Tile" if !cx.vertical => return Some(chip(m, cx, track, idle)),
        _ => {}
    }
    let width = m.num("width").min(if big { cx.room } else { 900.0 });
    let mut kids = Vec::new();
    if m.on("art") {
        let size = if big { 64.0 } else { 26f32.min(cx.surface.thickness - 12.0) };
        kids.push(art(cx.feeds.cover.clone(), size, t));
    }
    let mut words = vec![text(&track.title, t.font(t.size + if big { 2.0 } else { 0.0 }, Weight::SemiBold), t.text).capped(cx.scale, width * if big { 1.0 } else { 0.62 })];
    if !track.artist.is_empty() {
        words.push(text(&track.artist, t.font(t.size - if big { 0.0 } else { 1.0 }, Weight::Regular), t.muted).capped(cx.scale, width * if big { 1.0 } else { 0.5 }));
    }
    let b = |g: &str, size: f32, act: Act, name: &str| icon(g, size, t.text).pad(if big { 8.0 } else { 5.0 }, if big { 8.0 } else { 5.0 }).press(key_of(&(name, &m.id)), act);
    let controls = m.on("controls").then(|| {
        let s = if big { 14.0 } else { 11.0 };
        stack(
            cx.vertical,
            0.0,
            vec![
                b("\u{E892}", s, Act::Previous, "prev"),
                b(if track.playing { "\u{E769}" } else { "\u{E768}" }, s + 1.0, Act::PlayPause, "play"),
                b("\u{E893}", s, Act::Next, "next"),
            ],
        )
    });
    if big {
        words.extend(controls);
        kids.push(column(2.0, Align::Start, words));
        return Some(row(14.0, kids));
    }
    if !cx.vertical {
        kids.push(row(6.0, words));
    }
    if !idle && !kids.is_empty() {
        kids = vec![row(8.0, kids).pad(4.0, 2.0).press(key_of(&("song", &m.id)), Act::Song)];
    }
    kids.extend(controls);
    Some(stack(cx.vertical, 8.0, kids).pad(4.0, 0.0))
}

fn visualizer(m: &Module, cx: &Cx) -> Node {
    let t = cx.look;
    let th = cx.surface.thickness;
    let w = m.num("width").min(if cx.widget { cx.room } else if cx.vertical { th - 12.0 } else { 1200.0 });
    let h = if cx.widget { m.num("height") } else if cx.vertical { m.num("height").min(200.0) } else { m.num("height").min(th - 8.0) };
    let n = m.num("bars") as usize;
    let gain = m.num("gain") / 50.0;
    let levels = audio::levels();
    let values: Vec<f32> = (0..n)
        .map(|i| {
            if cx.preview {
                return 0.25 + 0.55 * ((i as f32 * 0.42).sin() * (i as f32 * 0.13 + 0.6).cos()).powi(2);
            }
            let a = i * audio::BANDS / n;
            let b = ((i + 1) * audio::BANDS / n).max(a + 1);
            (levels[a..b].iter().copied().fold(0.0, f32::max) * gain).min(1.0)
        })
        .collect();
    let style = m.str("style");
    let (line, mirror) = (style == "Line", style == "Mirror");
    let (wave, blocks, dots, circle) = (style == "Wave", style == "Blocks", style == "Dots", style == "Circle");
    let (one, two) = (t.accent, t.accent_end);
    let w = if circle { h } else { w };
    let paint = Paint::Linear(t.accent_end, t.accent, 90.0);
    fixed(w, h, move |g, r| {
        if line {
            let step = r.w / (n - 1) as f32;
            let pts: Vec<_> = values.iter().enumerate().map(|(i, v)| (r.x + i as f32 * step, r.bottom() - 1.0 - v * (r.h - 2.0))).collect();
            g.curve(&pts, 2.0, paint);
            return;
        }
        if wave {
            let step = r.w / (n - 1) as f32;
            let at = |i: f32| {
                let (a, k) = (i as usize, i.fract());
                let (v, u) = (values[a.min(n - 1)], values[(a + 1).min(n - 1)]);
                let k = k * k * (3.0 - 2.0 * k);
                (v + (u - v) * k).max(0.02) * r.h / 2.0
            };
            let many = (n - 1) * 4;
            let top = (0..=many).map(|i| (r.x + i as f32 / 4.0 * step, r.cy() - at(i as f32 / 4.0)));
            let low = (0..=many).rev().map(|i| (r.x + i as f32 / 4.0 * step, r.cy() + at(i as f32 / 4.0)));
            g.polygon(&top.chain(low).collect::<Vec<_>>(), Paint::Linear(one, two, 0.0));
            return;
        }
        if circle {
            let (inside, most) = (r.h * 0.26, r.h * 0.23);
            let thick = (std::f32::consts::TAU * inside / n as f32 * 0.55).max(1.2);
            for (i, v) in values.iter().enumerate() {
                let turn = i as f32 / n as f32;
                let (s, c) = (turn * TAU - PI / 2.0).sin_cos();
                let far = inside + (v * most).max(thick);
                let ink = one.mix(two, 1.0 - (turn * 2.0 - 1.0).abs());
                g.polyline(&[(r.cx() + c * inside, r.cy() + s * inside), (r.cx() + c * far, r.cy() + s * far)], false, thick, ink);
            }
            return;
        }
        let slot = r.w / n as f32;
        if blocks {
            let tall = (slot * 0.42).clamp(2.0, 8.0);
            let (step, wide) = (tall * 1.5, slot * 0.78);
            let rows = (r.h / step).max(1.0) as usize;
            for (i, v) in values.iter().enumerate() {
                let lit = ((v * rows as f32).ceil() as usize).clamp(1, rows);
                for k in 0..lit {
                    let y = r.bottom() - step * k as f32 - tall;
                    g.fill(Rect::new(r.x + i as f32 * slot + (slot - wide) / 2.0, y, wide, tall), 1.0, one.mix(two, k as f32 / rows as f32));
                }
            }
            return;
        }
        if dots {
            let d = (slot * 0.5).clamp(2.0, 9.0);
            for (i, v) in values.iter().enumerate() {
                let ink = one.mix(two, i as f32 / n as f32);
                g.fill(Rect::new(r.x + (i as f32 + 0.5) * slot - d / 2.0, r.bottom() - d - v * (r.h - d), d, d), d / 2.0, ink);
            }
            return;
        }
        let bar = (slot * 0.62).max(1.5);
        for (i, v) in values.iter().enumerate() {
            let bh = (v * r.h).max(bar);
            let y = if mirror { r.cy() - bh / 2.0 } else { r.bottom() - bh };
            g.fill(Rect::new(r.x + i as f32 * slot + (slot - bar) / 2.0, y, bar, bh), bar / 2.0, paint);
        }
    })
    .pad(6.0, 0.0)
}

pub fn heat(v: f32) -> String {
    if v > 0.0 { format!("{v:.0}\u{B0}") } else { "\u{2013}".into() }
}

pub fn rate(v: f32) -> String {
    if v >= 1_048_576.0 { format!("{:.1} MB/s", v / 1_048_576.0) } else { format!("{:.0} KB/s", v / 1024.0) }
}

fn monitor(m: &Module, cx: &Cx) -> Node {
    let (t, f, metric, big) = (cx.look, cx.feeds, m.str("metric"), cx.widget);
    let percent = |v: f32| format!("{:.0}%", v * 100.0);
    let floor = 256.0 * 1024.0;
    let (series, peak, value) = match metric {
        "GPU" => (&f.gpu, 1.0, percent(f.gpu.now)),
        "GPU heat" => (&f.heat, 100.0, heat(f.heat.now)),
        "Memory" => (&f.mem, 1.0, if big { format!("{:.1} / {:.0} GB", f.memory.used, f.memory.total) } else { percent(f.memory.load) }),
        "Disk" => (&f.mem, 1.0, if big { fill("{} GB free", &[&format!("{:.0}", f.disk.1)]) } else { percent(f.disk.0) }),
        "Download" => (&f.down, f.down.peak().max(floor), rate(f.down.now)),
        "Upload" => (&f.up, f.up.peak().max(floor), rate(f.up.now)),
        _ => (&f.cpu, 1.0, percent(f.cpu.now)),
    };
    let now = if metric == "Disk" { f.disk.0 } else { (series.now / peak).clamp(0.0, 1.0) };
    let past: Vec<f32> = if metric == "Disk" { vec![now; crate::feeds::HISTORY] } else { series.past.iter().map(|v| (v / peak).clamp(0.0, 1.0)).collect() };
    let th = cx.surface.thickness;
    let w = m.num("width").min(if cx.vertical { th - 16.0 } else { cx.room.max(30.0).max(if big { 0.0 } else { 480.0 }) });
    let h = if big { 34.0 } else { (th * 0.42).clamp(12.0, 30.0) };
    let (accent, track) = (t.gradient(0.0), t.text.with_alpha(0.16));
    let style = m.str("style");
    let (soft, ink) = ((style == "Filled graph").then_some(()), t.accent);
    let graphic = match style {
        "Graph" | "Filled graph" => Some(fixed(w, h, move |g, r| {
            let step = r.w / (crate::feeds::HISTORY - 1) as f32;
            let start = r.right() - step * (past.len().max(1) - 1) as f32;
            let pts: Vec<_> = past.iter().enumerate().map(|(i, v)| (start + i as f32 * step, r.bottom() - 1.0 - v * (r.h - 2.0))).collect();
            if pts.len() < 2 {
                g.fill(Rect::new(r.x, r.bottom() - 2.0, r.w, 1.5), 0.7, track);
            }
            if let (true, Some(first), Some(last)) = (soft.is_some(), pts.first(), pts.last()) {
                let ends = [(last.0, r.bottom()), (first.0, r.bottom())];
                let area: Vec<_> = pts.iter().copied().chain(ends).collect();
                g.polygon(&area, Paint::Linear(ink.with_alpha(0.42), ink.with_alpha(0.04), 90.0));
            }
            g.polyline(&pts, false, 1.6, accent);
        })),
        "Bar" => Some(fixed(w, 5.0, move |g, r| {
            g.fill(r, 2.5, track);
            g.fill(Rect::new(r.x, r.y, (r.w * now).max(5.0), r.h), 2.5, accent);
        })),
        "Ring" => {
            let d = if big { w.min(120.0) } else { h + 4.0 };
            Some(fixed(d, d, move |g, r| {
                let s = (d / 10.0).max(2.5);
                g.arc(r.cx(), r.cy(), (d - s) / 2.0, 0.0, TAU, s, track);
                g.arc(r.cx(), r.cy(), (d - s) / 2.0, -PI / 2.0, TAU * now.max(0.01), s, accent);
            }))
        }
        _ => None,
    };
    let label = match metric {
        "Download" => tr("Down"),
        "Upload" => tr("Up"),
        "Memory" if !big => "RAM",
        "GPU heat" if !big => "GPU",
        x => tr(x),
    };
    let label = m.on("label").then(|| text(label, t.font((t.size - 1.0).max(10.0), Weight::Regular), t.muted));
    let wide = matches!(metric, "Download" | "Upload");
    let vsize = if cx.vertical && wide { 10.0 } else { t.size };
    let value = text(value, t.number(vsize, Weight::SemiBold), t.text);
    if big {
        let head = match label {
            Some(l) => Node::Split { w: if matches!(style, "Graph" | "Filled graph" | "Bar") { w } else { 0.0 }, left: Box::new(l), right: Box::new(value) },
            None => value,
        };
        return column(6.0, if style == "Ring" { Align::Center } else { cx.zone }, std::iter::once(head).chain(graphic).collect());
    }
    let value = if cx.vertical { value } else { value.min(t.size * if wide { 5.2 } else { 2.4 }) };
    stack(cx.vertical, if cx.vertical { 2.0 } else { 6.0 }, label.into_iter().chain(graphic).chain([value]).collect()).pad(6.0, 3.0)
}

fn battery(m: &Module, cx: &Cx) -> Option<Node> {
    let t = cx.look;
    let b = match cx.feeds.battery {
        Some(b) => b,
        None if !m.on("hide") => return Some(plug(t.size + 2.0, t.text).pad(6.0, 5.0)),
        None if cx.preview => crate::win::sensors::Battery { level: 1.0, charging: true, minutes: None },
        None => return None,
    };
    let step = (b.level * 10.0).round() as u32;
    let glyph = match (step, b.charging) {
        (10.., true) => '\u{EA93}',
        (10.., false) => '\u{E83F}',
        (9, true) => '\u{E83E}',
        (s, c) => char::from_u32(if c { 0xE85A } else { 0xE850 } + s).unwrap_or('\u{E83F}'),
    };
    let mut kids = vec![icon(&glyph.to_string(), t.size + 4.0, if b.level < 0.2 && !b.charging { t.accent } else { t.text })];
    if m.on("percent") {
        kids.push(text(format!("{:.0}%", b.level * 100.0), t.number(t.size, Weight::Regular), t.text));
    }
    Some(stack(cx.vertical, 5.0, kids).pad(6.0, 4.0))
}

fn photo(m: &Module, cx: &Cx) -> Node {
    let t = cx.look;
    let (w, h) = (m.num("width").min(cx.room), m.num("height"));
    let round = m.num("round").min(w.min(h) / 2.0);
    let img = cx.feeds.photo(m, ((w * cx.scale).ceil() as u32, (h * cx.scale).ceil() as u32));
    let (base, muted) = (t.text.with_alpha(0.08), t.muted);
    fixed(w, h, move |g, r| match &img {
        Some(i) => g.image(i, r, round, 1.0, true),
        None => {
            g.fill(r, round, base);
            g.text_center("\u{E8B9}", &Font::new(ICONS, 22.0), r, muted);
        }
    })
}

fn countdown(m: &Module, cx: &Cx) -> Node {
    let (t, s, what) = (cx.look, m.num("size"), m.str("title"));
    let today = clock::today();
    let when = crate::dates::moment(m.str("date"), today);
    let left = when.and_then(|(d, at)| Some((d - today) * 1440 + at? - clock::minute() as i32)).filter(|l| (1..1440).contains(l));
    let (n, words) = match when.map(|w| w.0 - today) {
        None => ("--".into(), tr("Set a date").into()),
        _ if left.is_some() => (left.map_or(String::new(), |l| format!("{}:{:02}", l / 60, l % 60)), fill("until {}", &[what])),
        Some(0) => (tr("Today").into(), what.to_string()),
        Some(1) => ("1".into(), fill("day until {}", &[what])),
        Some(d) if d > 0 => (d.to_string(), fill("days until {}", &[what])),
        Some(d) => ((-d).to_string(), fill(if d == -1 { "day since {}" } else { "days since {}" }, &[what])),
    };
    let n = text(n, t.number(s, Weight::SemiBold), t.text);
    let words = text(words, t.font((s * 0.4).clamp(11.0, 22.0), Weight::Regular), t.muted).capped(cx.scale, if cx.widget { cx.room } else { 260.0 });
    if cx.widget {
        return column(2.0, cx.zone, vec![n, words]);
    }
    stack(cx.vertical, 6.0, if cx.vertical { vec![n] } else { vec![n, words] }).pad(6.0, 3.0)
}

fn timer(m: &Module, cx: &Cx) -> Node {
    let (t, s, minutes) = (cx.look, m.num("size"), m.num("minutes"));
    let clock = |secs: f32| match secs as u32 {
        n if n >= 3600 => format!("{}:{:02}:{:02}", n / 3600, n / 60 % 60, n % 60),
        n => format!("{}:{:02}", n / 60, n % 60),
    };
    let state = cx.feeds.timers.get(&m.id);
    let counts = m.str("mode") == "Stopwatch";
    let resting = matches!(state, Some(Timer::Rest(_)));
    let minutes = if counts { 0.0 } else { minutes };
    let (words, running) = match state {
        Some(Timer::Up(from)) => (clock(from.elapsed().as_secs_f32()), true),
        Some(Timer::Held(spent)) => (clock(spent.as_secs_f32()), false),
        _ if counts => (clock(0.0), false),
        Some(Timer::Rest(end)) => (clock(end.saturating_duration_since(Instant::now()).as_secs_f32().ceil()), true),
        Some(Timer::Running(end)) => (clock(end.saturating_duration_since(Instant::now()).as_secs_f32().ceil()), true),
        Some(Timer::Paused(left)) => (clock(left.as_secs_f32().ceil()), false),
        Some(Timer::Done) => (tr("Done").into(), false),
        _ => (clock(minutes * 60.0), false),
    };
    let kids = vec![icon(if resting { "\u{EC32}" } else if running { "\u{E769}" } else { "\u{E768}" }, s * 0.8, t.gradient(45.0)), text(words, t.number(s, Weight::SemiBold), t.text)];
    alt(stack(cx.vertical, 8.0, kids).pad(7.0, 4.0).press(key_of(&m.id), Act::Timer(minutes)), Act::Timer(-1.0))
}

fn desktops(m: &Module, cx: &Cx) -> Option<Node> {
    let (t, s, (count, now)) = (cx.look, m.num("size"), cx.feeds.desktops);
    if count < 2 && m.on("hide") && !cx.preview {
        return None;
    }
    let numbers = m.str("style") == "Numbers";
    let vertical = cx.vertical;
    let kids = (0..count)
        .map(|i| {
            let on = i == now;
            let body = if numbers {
                let (d, round) = (s * 2.4, (t.radius * 0.5).min(s * 1.2));
                let (font, ink, fill) = (t.number(s * 1.5, Weight::SemiBold), if on { t.accent.readable() } else { t.muted }, t.gradient(45.0));
                fixed(d, d, move |g, r| {
                    if on {
                        g.fill(r, round, fill);
                    }
                    g.text_center(&(i + 1).to_string(), &font, r, ink);
                })
            } else {
                let (long, paint) = (if on { s * 2.6 } else { s }, if on { t.gradient(0.0) } else { t.text.with_alpha(0.32).into() });
                let (w, h) = if vertical { (s, long) } else { (long, s) };
                fixed(w, h, move |g, r| g.fill(r, s / 2.0, paint))
            };
            let pad = if numbers { (1.0, 1.0) } else if vertical { (8.0, 4.0) } else { (4.0, 8.0) };
            body.pad(pad.0, pad.1).press(key_of(&("desktop", &m.id, i)), Act::Desktop(i))
        })
        .collect();
    Some(stack(vertical, 0.0, kids))
}

fn shortcut(m: &Module, cx: &Cx) -> Node {
    let (t, s, label) = (cx.look, m.num("size"), m.str("label").trim());
    let glyph = match m.str("icon") {
        "Folder" => "\u{E8B7}",
        "Heart" => "\u{EB51}",
        "Star" => "\u{E734}",
        "Play" => "\u{E768}",
        "Game" => "\u{E7FC}",
        "Mail" => "\u{E715}",
        "Code" => "\u{E943}",
        "None" if !label.is_empty() => "",
        _ => "\u{E71B}",
    };
    let mut kids = Vec::new();
    if !glyph.is_empty() {
        kids.push(icon(glyph, s, t.text));
    }
    if !label.is_empty() && !(cx.vertical && !cx.widget) {
        kids.push(text(label, t.font((s * 0.88).max(t.size), Weight::Regular), t.text).capped(cx.scale, 260.0));
    }
    row(7.0, kids).pad(7.0, 5.0).press(key_of(&m.id), Act::Open(m.str("target").trim().into()))
}

pub const TICK: &str = "[x] ";

fn yesterdays(m: &Module) -> bool {
    m.on("fresh") && m.str("day") != clock::today().to_string()
}

pub fn read_list(m: &Module) -> String {
    let old = yesterdays(m);
    if old { m.str("items").lines().map(|l| l.strip_prefix(TICK).unwrap_or(l)).collect::<Vec<_>>().join("\n") } else { m.str("items").into() }
}

pub fn write_list(m: &mut Module, items: &str) {
    m.set("items", items);
    if m.on("fresh") {
        m.set("day", clock::today().to_string());
    }
}

pub fn tick(m: &mut Module, line: usize) -> bool {
    let mut lines: Vec<String> = read_list(m).lines().map(String::from).collect();
    let Some(l) = lines.get_mut(line) else { return false };
    *l = l.strip_prefix(TICK).map_or_else(|| format!("{TICK}{l}"), String::from);
    write_list(m, &lines.join("\n"));
    true
}

fn todo(m: &Module, cx: &Cx) -> Node {
    let (t, s, old) = (cx.look, m.num("size"), yesterdays(m));
    let mut lines: Vec<(usize, bool, &str)> = m
        .str("items")
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| l.strip_prefix(TICK).map_or((i, false, l), |rest| (i, !old, rest)))
        .collect();
    if m.on("sink") {
        lines.sort_by_key(|l| l.1);
    }
    let d = (s * 1.2).round();
    let more = m.on("more").then(|| {
        let plus = icon("\u{E710}", s * 0.8, t.muted);
        let (w, h) = plus.size(cx.scale);
        let words = text(tr("Add something"), t.font(s, Weight::Regular), t.muted);
        row(10.0, vec![plus.pad((d - w) / 2.0, ((d - h) / 2.0).max(0.0)), words]).pad(6.0, 4.0).press(key_of(&("more", &m.id)), Act::Ask("todo ", m.id.clone()))
    });
    if lines.is_empty() {
        let none = text(tr("Nothing to do"), t.font(s, Weight::Regular), t.muted);
        return match more {
            Some(more) => column(2.0, Align::Start, vec![none.pad(6.0, 4.0), more]),
            None => none,
        };
    }
    let kids = lines
        .into_iter()
        .map(|(i, done, line)| {
            let (fill, edge, ink) = (t.gradient(45.0), t.text.with_alpha(0.4), t.accent.readable());
            let tick = fixed(d, d, move |g, r| {
                if done {
                    g.fill(r, d * 0.3, fill);
                    g.text_center("\u{E73E}", &Font::new(ICONS, d * 0.62), r, ink);
                } else {
                    g.stroke(r, d * 0.3, 1.4, edge);
                }
            });
            let (font, ink, w) = (t.font(s, Weight::Regular), if done { t.muted.fade(0.7) } else { t.text }, (cx.room - d - 22.0).max(s * 3.0));
            let one = measure(line, &font, cx.scale, None);
            let words = if one.0 > w { text(line, font, ink).wrapped(w) } else { text(line, font, ink) };
            let tick = tick.pad(0.0, ((one.1 - d) / 2.0).max(0.0));
            alt(Node::Stack { vertical: false, gap: 10.0, align: Align::Start, kids: vec![tick, words] }.pad(6.0, 4.0).press(key_of(&("todo", &m.id, i)), Act::Check(i)), Act::Forget(i))
        })
        .chain(more)
        .collect();
    column(0.0, Align::Start, kids)
}

fn world(m: &Module, cx: &Cx) -> Node {
    let (t, s, city) = (cx.look, m.num("size"), m.str("city"));
    let there = clock::there(city);
    let time = there.map_or("--:--".into(), |now| clock::time(&now, m.on("hours24"), false));
    let shift = there.map_or(0, |n| clock::days(n.wYear as i32, n.wMonth as i32, n.wDay as i32) - clock::today());
    let day = match shift {
        1 => tr(", tomorrow"),
        -1 => tr(", yesterday"),
        _ => "",
    };
    let time = text(time, t.number(s, Weight::SemiBold), t.text);
    let name = |size: f32, day: &str| text(format!("{city}{day}"), t.font(size, Weight::Regular), t.muted);
    if cx.widget {
        return column(0.0, cx.zone, vec![time, name((s * 0.34).clamp(12.0, 20.0), day)]);
    }
    let kids = if cx.vertical { vec![time, name((s * 0.7).max(9.0), "").capped(cx.scale, cx.room - 8.0)] } else { vec![name(t.size, ""), time] };
    stack(cx.vertical, if cx.vertical { 0.0 } else { 6.0 }, kids).pad(6.0, 3.0)
}

pub fn passed(span: &str) -> f32 {
    let now = clock::now();
    let day = (now.wHour as f32 * 60.0 + now.wMinute as f32) / 1440.0;
    let (y, mo, d) = (now.wYear as i32, now.wMonth as i32, now.wDay as i32);
    let today = clock::days(y, mo, d);
    let part = |from: i32, to: i32| ((today - from) as f32 + day) / (to - from) as f32;
    match span {
        "Day" => day,
        "Week" => (((clock::weekday(today) + 6) % 7) as f32 + day) / 7.0,
        "Month" => part(clock::days(y, mo, 1), if mo == 12 { clock::days(y + 1, 1, 1) } else { clock::days(y, mo + 1, 1) }),
        _ => part(clock::days(y, 1, 1), clock::days(y + 1, 1, 1)),
    }
}

fn dots(span: &str, v: f32, w: f32, big: bool, cx: &Cx) -> Node {
    let now = clock::now();
    let (y, mo) = (now.wYear as i32, now.wMonth as i32);
    let next = if mo == 12 { clock::days(y + 1, 1, 1) } else { clock::days(y, mo + 1, 1) };
    let (n, across) = match span {
        "Day" => (24, 12),
        "Week" => (7, 7),
        "Month" => ((next - clock::days(y, mo, 1)) as usize, 11),
        _ if big => ((clock::days(y + 1, 1, 1) - clock::days(y, 1, 1)) as usize, (w / 9.5).round().clamp(12.0, 53.0) as usize),
        _ => (12, 12),
    };
    let tall = if cx.vertical { 6 } else { n };
    let across = if big { across } else { tall.min(n) };
    let w = if big { w } else { w.min(across as f32 * 9.0).max(across as f32 * 4.0) };
    let step = w / across as f32;
    let (full, soft, off) = (cx.look.accent, cx.look.accent.with_alpha(0.5), cx.look.text.with_alpha(0.16));
    let gone = (v * n as f32) as usize;
    fixed(w, step * n.div_ceil(across) as f32, move |g, r| {
        let d = (step * 0.62).min(13.0);
        for i in 0..n {
            let (x, y) = (r.x + step * ((i % across) as f32 + 0.5), r.y + step * ((i / across) as f32 + 0.5));
            g.fill(Rect::new(x - d / 2.0, y - d / 2.0, d, d), d / 2.0, if i < gone { full } else if i == gone { soft } else { off });
        }
    })
}

fn progress(m: &Module, cx: &Cx) -> Node {
    let (t, span, big) = (cx.look, m.str("span"), cx.widget);
    let v = passed(span).clamp(0.0, 1.0);
    let (accent, track) = (t.gradient(0.0), t.text.with_alpha(0.16));
    let ring = m.str("style") == "Ring";
    let w = m.num("width").min(if cx.vertical { cx.surface.thickness - 16.0 } else if big { cx.room } else { 480.0 });
    let graphic = if m.str("style") == "Dots" {
        dots(span, v, w, big, cx)
    } else if ring {
        let d = if big { w.min(140.0) } else { (cx.surface.thickness * 0.5).clamp(14.0, 34.0) };
        fixed(d, d, move |g, r| {
            let s = (d / 10.0).max(2.5);
            g.arc(r.cx(), r.cy(), (d - s) / 2.0, 0.0, TAU, s, track);
            g.arc(r.cx(), r.cy(), (d - s) / 2.0, -PI / 2.0, TAU * v.max(0.01), s, accent);
        })
    } else {
        fixed(w, 6.0, move |g, r| {
            g.fill(r, 3.0, track);
            g.fill(Rect::new(r.x, r.y, (r.w * v).max(6.0), r.h), 3.0, accent);
        })
    };
    let value = text(format!("{:.0}%", (v * 100.0).floor()), t.number(if big { t.size + 2.0 } else { t.size }, Weight::SemiBold), t.text);
    let name = match span {
        _ if !big => tr(span),
        "Day" => tr("Today"),
        "Week" => tr("This week"),
        "Month" => tr("This month"),
        _ => tr("This year"),
    };
    let name = text(name, t.font(t.size, Weight::Regular), t.muted);
    if big {
        let head = Node::Split { w: if ring { 0.0 } else { w }, left: Box::new(name), right: Box::new(value) };
        return column(8.0, if ring { Align::Center } else { cx.zone }, vec![head, graphic]);
    }
    let kids = if cx.vertical { vec![graphic, value] } else { vec![name, graphic, value] };
    stack(cx.vertical, if cx.vertical { 3.0 } else { 7.0 }, kids).pad(6.0, 3.0)
}

type Face = ((u32, u32, bool, String), Rc<Image>);

thread_local!(static FACES: RefCell<Vec<Face>> = const { RefCell::new(Vec::new()) });

fn moon_face(px: u32, phase: f32, south: bool, light: Color) -> Rc<Image> {
    let step = (phase * 500.0).round();
    let key = (px, step as u32, south, light.to_hex());
    FACES.with_borrow_mut(|faces| {
        if let Some(f) = faces.iter().find(|f| f.0 == key) {
            return f.1.clone();
        }
        let face = Rc::new(draw_moon(px, step / 500.0, south, light));
        faces.retain(|f| (f.0.0, f.0.2, &f.0.3) != (key.0, key.2, &key.3));
        if faces.len() > 3 {
            faces.remove(0);
        }
        faces.push((key, face.clone()));
        face
    })
}

fn draw_moon(px: u32, phase: f32, south: bool, light: Color) -> Image {
    let mut img = Image::blank(px, px);
    let (half, (toward, across)) = (px as f32 / 2.0, (phase * TAU).sin_cos());
    let seas = [(-0.3, 0.4, 0.33, 0.55), (-0.62, 0.05, 0.36, 0.5), (0.16, 0.42, 0.2, 0.5), (0.36, 0.14, 0.24, 0.6), (0.72, 0.26, 0.13, 0.6), (0.62, -0.08, 0.2, 0.42), (-0.22, -0.34, 0.24, 0.42), (-0.5, -0.36, 0.17, 0.35), (-0.24, 0.02, 0.24, 0.3)];
    for (i, p) in img.data.chunks_exact_mut(4).enumerate() {
        let (x, y) = (((i as u32 % px) as f32 + 0.5) / half - 1.0, 1.0 - ((i as u32 / px) as f32 + 0.5) / half);
        let r = (x * x + y * y).sqrt();
        let cover = ((1.0 - r) * half + 0.5).clamp(0.0, 1.0);
        if cover <= 0.0 {
            continue;
        }
        let z = (1.0 - r * r).max(0.0).sqrt();
        let (fx, fy) = if south { (-x, -y) } else { (x, y) };
        let sea = seas.iter().fold(1.0f32, |a, (sx, sy, size, deep)| a * (1.0 - deep * (-(((fx - sx).powi(2) + (fy - sy).powi(2)) / (size * size)).powf(1.5)).exp()));
        let sea = 1.0 - sea;
        let sun = fx * toward - z * across;
        let lit = ((sun + 0.03) / 0.2).clamp(0.0, 1.0);
        let lit = lit * lit * (3.0 - 2.0 * lit) * (0.82 + 0.18 * z);
        let shine = lit * (1.0 - 0.42 * sea);
        let night = 0.13 * (1.0 - 0.5 * sea);
        let a = cover * (0.5 + 0.5 * lit);
        for (to, c) in p.iter_mut().zip([light.b, light.g, light.r]) {
            *to = (c * (night + (1.0 - night) * shine) * a * 255.0) as u8;
        }
        p[3] = (a * 255.0) as u8;
    }
    img
}

fn moon(m: &Module, cx: &Cx) -> Node {
    let (t, now) = (cx.look, clock::moon());
    let d = if cx.widget { m.num("size").min(cx.room) } else { m.num("size").min(cx.surface.thickness - 8.0) };
    let light = if m.str("tone") == "Accent" { t.accent } else { Color::rgb(0xF6EFDD) };
    let face = moon_face((d * cx.scale).ceil().max(1.0) as u32, now.phase, m.on("south"), light);
    let disc = fixed(d, d, move |g, r| g.image(&face, r, 0.0, 1.0, false));
    let next = match now.full_in {
        0 => String::new(),
        1 => tr("Full tomorrow").into(),
        n => fill("Full in {} days", &[&n.to_string()]),
    };
    let size = if cx.widget { (d * 0.12).clamp(12.0, 22.0) } else { t.size };
    let mut words = Vec::new();
    if m.on("name") {
        words.push(text(tr(now.name), t.font(size, Weight::SemiBold), t.text));
    }
    if m.on("next") && !next.is_empty() {
        words.push(text(next, t.font(if cx.widget { size * 0.86 } else { size }, Weight::Regular), t.muted));
    }
    if cx.widget {
        let mut kids = vec![disc];
        if !words.is_empty() {
            kids.push(column(2.0, cx.zone, words));
        }
        return column(d * 0.1 + 4.0, cx.zone, kids);
    }
    if cx.vertical {
        let mut kids = vec![disc];
        if m.on("next") && now.full_in > 0 {
            kids.push(text(format!("{} {}", now.full_in, tr("d")), t.font((t.size * 0.85).max(9.0), Weight::Regular), t.muted));
        }
        return stack(true, 2.0, kids).pad(4.0, 4.0);
    }
    row(8.0, std::iter::once(disc).chain(words).collect()).pad(6.0, 3.0)
}

fn specs(m: &Module, cx: &Cx) -> Node {
    let (t, size) = (cx.look, m.num("size"));
    let mut lines: Vec<(&str, String)> = cx.feeds.specs.iter().filter(|(k, _)| m.on(&k.to_lowercase())).cloned().collect();
    if m.on("uptime") {
        lines.push((tr("Up for"), crate::win::specs::spell(cx.feeds.uptime)));
    }
    if !cx.widget {
        let kids = lines.into_iter().map(|(_, v)| text(v, t.font(t.size, Weight::Regular), t.text)).collect();
        return stack(cx.vertical, 14.0, kids).pad(6.0, 3.0);
    }
    let names = lines.iter().map(|(k, _)| text(tr(k), t.font(size, Weight::Regular), t.muted)).collect();
    let values = lines.iter().map(|(_, v)| text(v.as_str(), t.font(size, Weight::SemiBold), t.text)).collect();
    let table = Node::Stack { vertical: false, gap: size * 1.4, align: Align::Start, kids: vec![column(size * 0.55, Align::Start, names), column(size * 0.55, Align::Start, values)] };
    let mut kids = vec![table];
    if m.on("colors") {
        let (d, dots) = (size * 1.05, [t.accent, t.accent.mix(t.accent_end, 0.5), t.accent_end, t.text, t.muted]);
        kids.push(fixed(d * 1.5 * dots.len() as f32, d, move |g, r| {
            for (i, c) in dots.iter().enumerate() {
                g.fill(Rect::new(r.x + d * 1.5 * i as f32, r.y, d, d), d / 2.0, *c);
            }
        }));
    }
    if m.on("mark") {
        let list = column(size, Align::Start, kids);
        let tall = list.size(cx.scale).1;
        return row(size * 2.0, vec![board::blocks(tall, t), list]);
    }
    column(size, cx.zone, kids)
}

fn greeting(m: &Module, cx: &Cx) -> Node {
    let words = match clock::now().wHour {
        5..=11 => tr("Good morning"),
        12..=16 => tr("Good afternoon"),
        17..=22 => tr("Good evening"),
        _ => tr("Up late"),
    };
    let name = m.str("name").trim();
    let line = if name.is_empty() { words.to_string() } else { format!("{words}, {name}") };
    let n = text(line, cx.look.font(m.num("size"), Weight::parse(m.str("weight"))), cx.look.text);
    if cx.widget { n.wrapped(cx.room) } else { n.pad(6.0, 0.0) }
}

pub struct Entry {
    pub key: String,
    pub name: String,
    pub icon: String,
    pub id: String,
    pub windows: Vec<isize>,
}

pub fn entries(m: &Module, cx: &Cx) -> Vec<Entry> {
    let f = cx.feeds;
    let mut left: Vec<_> = f.windows.iter().map(|w| (w, f.apps.iter().any(|a| a.named(w)))).collect();
    let mut out = Vec::new();
    for id in m.list("pinned") {
        let Some(a) = f.app(&id) else { continue };
        let (own, rest): (Vec<_>, Vec<_>) = left.into_iter().partition(|(w, known)| if *known { a.named(w) } else { a.runs(w) });
        left = rest;
        out.push(Entry { key: id.clone(), name: a.name.clone(), icon: id.clone(), id, windows: own.iter().map(|w| w.0.hwnd).collect() });
    }
    if m.on("running") {
        let others: Vec<_> = cx.surface.modules.iter().filter(|o| o.enabled && o.kind == "apps" && o.id != m.id).flat_map(|o| o.list("pinned")).filter_map(|id| f.app(&id)).collect();
        for (w, known) in left {
            if others.iter().any(|a| if known { a.named(w) } else { a.runs(w) }) {
                continue;
            }
            let key = [&w.app_id, &w.exe, &w.title].into_iter().find(|s| !s.is_empty()).cloned().unwrap_or_default();
            if let Some(e) = out.iter_mut().find(|e| e.key == key) {
                e.windows.push(w.hwnd);
                continue;
            }
            let app = f.owner(w);
            let id = app.map(|a| a.id.clone()).unwrap_or_default();
            out.push(Entry {
                name: app.map_or(w.title.clone(), |a| a.name.clone()),
                icon: if id.is_empty() { w.exe.clone() } else { id.clone() },
                key,
                id,
                windows: vec![w.hwnd],
            });
        }
    }
    if cx.preview && out.is_empty() && cx.surface.modules.iter().filter(|o| o.kind == "apps").count() < 2 {
        out.extend(f.apps.iter().take(6).map(|a| Entry { key: a.id.clone(), name: a.name.clone(), icon: a.id.clone(), id: a.id.clone(), windows: Vec::new() }));
    }
    out
}

fn apps(m: &Module, cx: &Cx) -> Node {
    let (t, s) = (cx.look, cx.surface);
    let cell = s.tile(t.padding);
    let size = m.num("icon").min(cell.map_or(if cx.widget { 200.0 } else { s.thickness - 8.0 }, |c| c * 0.86));
    let mut grow = m.num("magnify") / 100.0;
    if t.blur.by_windows() && !cx.widget {
        grow = grow.min(((s.thickness - 4.0) / size - 1.0).max(0.0));
    }
    let list = entries(m, cx);
    let spacing = m.num("spacing");
    let indicator = m.str("indicator");
    let foot = if indicator == "None" { 2.0 } else { 8.0 };
    let count = list.len();
    if count == 0 {
        let c = t.text.with_alpha(0.14);
        let alone = s.modules.iter().filter(|o| o.enabled && o.kind == "apps").count() < 2;
        let n = if cx.preview && alone { 5 } else { 1 };
        if let Some(cell) = cell {
            let (under, round) = (t.tile(), t.tile_round(cell));
            return stack(cx.vertical, spacing, (0..n).map(|_| fixed(cell, cell, move |g, r| g.fill(r, round, under))).collect());
        }
        return stack(cx.vertical, spacing, (0..n).map(|_| fixed(size + 6.0, size + foot, move |g, r| g.fill(Rect::new(r.x + 3.0, r.y, size, size), size * 0.26, c))).collect());
    }
    let step = cell.unwrap_or(size + 6.0) + spacing;
    let (under, round) = (t.tile(), t.tile_round(cell.unwrap_or(0.0)));
    let wave = cx.anim.get(key_of(&("wave", &m.id)));
    let pointer = cx.anim.get(key_of(&("at", &m.id)));
    let edge = s.edge;
    let tone = match m.str("tone") {
        "Grey" => Some([Color::BLACK, Color::BLACK.mix(Color::WHITE, 0.5), Color::WHITE]),
        "Accent" => Some([t.accent.mix(Color::BLACK, 0.85), t.accent, t.accent.mix(Color::WHITE, 0.85)]),
        _ => None,
    };
    let plates = m.str("shape") == "Rounded";
    let pinned = m.list("pinned");
    let first = list.iter().take_while(|e| pinned.contains(&e.key)).count();
    let split = Some(first).filter(|n| m.on("split") && *n > 0 && *n < count);
    let mut kids: Vec<Node> = list
        .into_iter()
        .enumerate()
        .map(|(i, e)| {
            let off = split.map_or(0.0, |n| (LINE + spacing) / 2.0 * if i < n { -1.0 } else { 1.0 });
            let d = ((i as f32 + 0.5 - count as f32 / 2.0) * step + off - pointer).abs() / (size * 2.4);
            let k = if grow > 0.0 && d < 1.0 { 1.0 + grow * wave * (d * PI / 2.0).cos().powi(2) } else { 1.0 };
            let px = (size * (1.0 + grow) * cx.scale).ceil() as i32;
            let img = match tone {
                Some(tones) => cx.feeds.toned(&e.icon, px, tones),
                None if plates => cx.feeds.plated(&e.icon, px),
                None => cx.feeds.icon(&e.icon, px),
            };
            let active = e.windows.contains(&cx.feeds.active) && cx.feeds.active != 0;
            let open = !e.windows.is_empty() && indicator != "None";
            let each = if indicator == "One for each window" { e.windows.len().min(4) } else { 0 };
            let (dot, small) = (indicator.ends_with("ot"), indicator == "Small dot");
            let (active, blank) = (active && !small, t.text.with_alpha(0.14));
            let mark: Paint = if active { t.gradient(0.0) } else { t.text.with_alpha(if small { 0.85 } else { 0.55 }).into() };
            let big = size * k;
            let key = key_of(&(&m.id, &e.key));
            let (carry, lift) = (cx.anim.get(order::carry_key(&m.id, &e.id)), cx.anim.get(order::lift_key(&m.id, &e.id)));
            let calls = m.on("calls") && e.windows.iter().any(|w| cx.feeds.wanting.contains(w));
            let hop = cx.anim.height(key) * size * HOP + lift * size * 0.14;
            let hop = if t.blur.by_windows() || cx.widget { hop.min((s.thickness - size) / 2.0).max(0.0) } else { hop };
            let vertical = cx.vertical;
            let (w, h) = match cell {
                Some(c) if vertical => (c + 2.0 * TILE_FOOT, c + big - size),
                Some(c) => (c + big - size, c + 2.0 * TILE_FOOT),
                None if vertical => (size + 6.0, big + foot),
                None => (big + 6.0, size + foot),
            };
            let node = fixed(w, h, move |g: &mut Canvas, r: Rect| {
                let tile = cell.map(|_| if vertical { Rect::new(r.x + TILE_FOOT, r.y, r.w - 2.0 * TILE_FOOT, r.h) } else { Rect::new(r.x, r.y + TILE_FOOT, r.w, r.h - 2.0 * TILE_FOOT) });
                if let Some(c) = tile {
                    g.fill(c, round, under);
                }
                let b = match edge {
                    _ if tile.is_some() => Rect::new(r.cx() - big / 2.0, r.cy() - big / 2.0, big, big),
                    Edge::Top => Rect::new(r.cx() - big / 2.0, r.y, big, big),
                    Edge::Left if vertical => Rect::new(r.x + 3.0, r.y, big, big),
                    Edge::Right if vertical => Rect::new(r.right() - 3.0 - big, r.y, big, big),
                    _ => Rect::new(r.cx() - big / 2.0, r.y + size - big, big, big),
                };
                let b = match edge {
                    Edge::Top if !vertical => b.shift(0.0, hop),
                    Edge::Left if vertical => b.shift(hop, 0.0),
                    Edge::Right if vertical => b.shift(-hop, 0.0),
                    _ => b.shift(0.0, -hop),
                };
                let b = if vertical { b.shift(0.0, carry) } else { b.shift(carry, 0.0) };
                match &img {
                    Some(i) => g.image(i, b, 0.0, 1.0, false),
                    None => g.fill(b.inset(big * 0.08), big * 0.24, blank),
                }
                if calls {
                    call_mark(g, b);
                }
                if open {
                    let (w, h) = if each > 0 { (each as f32 * 7.0 - 3.0, 4.0) } else if dot { (if active { 12.0 } else { 4.0 }, 4.0) } else { (if active { size * 0.8 } else { size * 0.35 }, 2.5) };
                    let y = if edge == Edge::Top && k > 1.0 { r.y + big + 2.0 } else { r.bottom() - h };
                    let at = match edge {
                        Edge::Left if tile.is_some() => Rect::new(r.x + 1.0, r.cy() - w / 2.0, h, w),
                        Edge::Right if tile.is_some() => Rect::new(r.right() - 1.0 - h, r.cy() - w / 2.0, h, w),
                        Edge::Top if tile.is_some() => Rect::new(r.cx() - w / 2.0, r.y + 1.0, w, h),
                        _ => Rect::new(r.cx() - w / 2.0, if tile.is_some() { y - 1.0 } else { y }, w, h),
                    };
                    if each > 0 {
                        for i in 0..each {
                            let step = i as f32 * 7.0;
                            let one = if at.h > at.w { Rect::new(at.x, at.y + step, 4.0, 4.0) } else { Rect::new(at.x + step, at.y, 4.0, 4.0) };
                            g.fill(one, 2.0, mark);
                        }
                        return;
                    }
                    g.fill(at, h / 2.0, mark);
                }
            });
            let act = Act::App { id: e.id, windows: e.windows, name: e.name };
            Node::Press { act: act.clone(), alt: act, key, plain: grow > 0.0, kid: Box::new(node) }
        })
        .collect();
    if let Some(n) = split {
        let (long, c) = (cell.unwrap_or(size), t.text.with_alpha(0.22));
        let tall = long + if cell.is_some() { 2.0 * TILE_FOOT } else { foot };
        let mark = if cx.vertical {
            fixed(if cell.is_some() { tall } else { size + 6.0 }, LINE, move |g, r| g.fill(Rect::new(r.cx() - long * 0.32, r.cy() - 0.5, long * 0.64, 1.0), 0.0, c))
        } else {
            fixed(LINE, tall, move |g, r| g.fill(Rect::new(r.cx() - 0.5, r.y + (if cell.is_some() { r.h } else { size } - long * 0.64) / 2.0, 1.0, long * 0.64), 0.0, c))
        };
        kids.insert(n, mark);
    }
    stack(cx.vertical, spacing, kids)
}

const LINE: f32 = 9.0;
const TILE_FOOT: f32 = 7.0;
pub const HOP: f32 = 0.34;

pub fn has_tiles(m: &Module) -> bool {
    m.kind == "apps" || m.kind == "media" && m.str("layout") == "Tile"
}

pub fn magnifies(m: &Module) -> bool {
    m.kind == "apps" && m.num("magnify") > 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_list_forgets_the_ticks_of_yesterday() {
        let mut m = Module::new("todo");
        m.set("items", "[x] Vitamins\n[x] Walk\nRead");
        assert!(tick(&mut m, 1));
        assert_eq!(m.str("items"), "[x] Vitamins\nWalk\nRead");
        m.set("fresh", true);
        assert!(yesterdays(&m) && tick(&mut m, 1));
        assert_eq!(m.str("items"), "Vitamins\n[x] Walk\nRead");
        assert!(!yesterdays(&m) && tick(&mut m, 2) && !tick(&mut m, 9));
        assert_eq!(read_list(&m), m.str("items"));
        m.set("day", "1");
        assert_eq!(read_list(&m), "Vitamins\nWalk\nRead");
        write_list(&mut m, "Vitamins\n[x] Walk\n[x] Read");
        assert!(!yesterdays(&m));
        assert_eq!(m.str("items"), "Vitamins\n[x] Walk\n[x] Read");
    }
}
