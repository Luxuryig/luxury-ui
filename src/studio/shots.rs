use super::*;
use crate::catalog;
use std::path::Path;

fn write(dir: &Path, name: &str, img: &Image) {
    if let Err(e) = img.save_png(&dir.join(format!("{name}.png"))) {
        log("shots", e);
    }
}

fn icon(size: u32) -> Image {
    let mut img = Image::blank(size, size);
    let k = size as f32 / 256.0;
    if let Some(mut c) = Canvas::new(&mut img.data, size, size, k) {
        let r = Rect::new(8.0, 8.0, 240.0, 240.0);
        c.fill(r, 56.0, Paint::Linear(Color::rgb(0x4A1F33), Color::rgb(0x170C11), 60.0));
        c.stroke(r, 56.0, 4.0, Color::WHITE.with_alpha(0.14));
        let theme = Theme::default();
        let (look, anim) = (view::Look::new(&theme), view::Anim::default());
        let mut p = view::Painter { look: &look, anim: &anim, hits: Vec::new(), module: String::new() };
        let mark = if size < 40 { 168.0 } else { 144.0 };
        let at = Rect::new(128.0 - mark / 2.0, 128.0 - mark / 2.0, mark, mark);
        crate::modules::logo(mark, Color::rgb(0xF6ECEE).into()).paint(&mut c, at, &mut p);
    }
    img
}

fn every(base: &Profile, parts: &[catalog::Def]) -> Profile {
    let mut p = Profile { surfaces: Vec::new(), ..base.clone() };
    let mut bar = Surface { id: new_id(), edge: Edge::Bottom, ..Default::default() };
    for (i, d) in parts.iter().enumerate() {
        if d.in_widgets {
            let mut m = Module::new(d.kind);
            super::own_examples(&mut m);
            roomy(&mut m);
            if d.kind == "habits" {
                m.set("done", some_habits());
            }
            let (x, y) = ((i % 5) as f32 * 314.0 + 20.0, (i / 5) as f32 * 268.0 + 20.0);
            p.surfaces.push(Surface {
                id: new_id(),
                kind: Kind::Widget,
                anchor_x: Align::Start,
                offset_x: x,
                offset_y: y,
                width: d.size.0.min(300.0),
                height: d.size.1.min(250.0),
                modules: vec![m],
                ..Default::default()
            });
        }
        if d.in_bars {
            bar.modules.push(Module::new(d.kind));
        }
    }
    p.surfaces.push(bar);
    p
}

fn some_habits() -> String {
    let today = crate::win::clock::today();
    let row = |name: &str, ago: &[i32]| format!("{name}\t{}", ago.iter().map(|a| (today - a).to_string()).collect::<Vec<_>>().join(" "));
    [row("Drink water", &[0, 1, 2, 3, 4, 5, 6, 7, 8]), row("Read a page", &[1, 2, 4, 5]), row("Go outside", &[0, 1, 3, 6])].join("\n")
}

fn samples() -> Vec<Profile> {
    let mut all = presets::all();
    let paper = Wallpaper { mode: PaperMode::Art, art: ArtStyle::City, a: "#2B1B3D".into(), b: "#C4617A".into(), c: "#FFD2A1".into(), seed: 9, ..Default::default() };
    all.iter_mut().filter(|p| p.wallpaper.mode == PaperMode::Keep).for_each(|p| p.wallpaper = paper.clone());
    all
}

fn borrowed_icons(dir: &Path, feeds: &mut Feeds) -> String {
    let list = std::fs::read_to_string(dir.join("apps.txt")).unwrap_or_default();
    let apps: Vec<(&str, &str)> = list.lines().filter_map(|l| l.trim().split_once('=')).collect();
    for (name, source) in &apps {
        if let Some(img) = apps::icon(source, 128) {
            let _ = img.save_icon(&dir.join(format!("app-{}.png", name.to_lowercase())));
            feeds.show_as(name, img);
        }
    }
    apps.iter().map(|a| a.0).collect::<Vec<_>>().join("|")
}

fn pin(p: &mut Profile, pinned: &str) {
    let mut rows: Vec<&mut Module> = p.surfaces.iter_mut().flat_map(|s| &mut s.modules).filter(|m| m.kind == "apps").collect();
    match (rows.as_mut_slice(), pinned.split_once('|')) {
        ([first, others @ ..], Some((one, rest))) if !others.is_empty() => {
            first.set("pinned", one);
            others.iter_mut().for_each(|m| m.set("pinned", rest));
        }
        (all, _) => all.iter_mut().for_each(|m| m.set("pinned", pinned)),
    }
}

fn codes(dir: &Path, feeds: &mut Feeds) -> i32 {
    let pinned = borrowed_icons(dir, feeds);
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "txt"));
    let mut bad = 0;
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let name = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let mut lines = text.lines();
        let found = lines.next().filter(|l| share::looks_like_code(l)).map(share::open);
        let base = lines.next().and_then(|l| share::decode(l).ok()).unwrap_or_else(presets::velvet);
        let (mut p, room) = match found {
            Some(Ok(share::Shared::Setup(p))) => (*p, (1600.0, 900.0)),
            Some(Ok(share::Shared::Piece(mut s))) => {
                let room = if s.is_edge() { if s.kind == Kind::Dock { (560.0, 315.0) } else { (860.0, 483.75) } } else { ((s.width + 120.0).max((s.height + 90.0) / 0.5625), (s.height + 90.0).max((s.width + 120.0) * 0.5625)) };
                if !s.is_edge() {
                    (s.anchor_x, s.anchor_y, s.offset_x, s.offset_y) = (Align::Center, Align::Center, 0.0, 0.0);
                }
                let mut p = Profile { surfaces: vec![*s], ..base };
                p.system.screen_corners = 0.0;
                (p, room)
            }
            Some(Err(e)) => {
                bad = 1;
                let _ = std::fs::write(dir.join(format!("{name}.error")), e);
                continue;
            }
            None => continue,
        };
        pin(&mut p, &pinned);
        let screen = Rect::new(0.0, 0.0, room.0, room.1);
        let wall = crate::gfx::art::preview(&p.wallpaper, 1920, 1080);
        let blur = wall.as_ref().map(Image::blurred);
        feeds.want(p.surfaces.iter().flat_map(|s| &s.modules).filter(|m| m.kind == "script"));
        stage::compose(&p, 1920, 1080, screen, feeds, None, None, None, screen);
        feeds.fetch_now();
        let (img, _) = stage::compose(&p, 1920, 1080, screen, feeds, wall.as_ref(), blur.as_ref(), None, screen);
        write(dir, &name, &img);
    }
    bad
}

fn site(dir: &Path, only: &str, s: &mut Studio, snap: &dyn Fn(&mut Studio, &str)) {
    let pinned = borrowed_icons(dir, &mut s.feeds);
    let screen = Rect::new(0.0, 0.0, 1600.0, 900.0);
    let mut list = samples();
    let mut day = presets::mac(true, true);
    presets::mac_tone(&mut day, false);
    day.name += " Light";
    list.push(day);
    for mut p in list.into_iter().filter(|p| !p.name.starts_with("Owner") && p.name.starts_with(only)) {
        let slug = p.name.to_lowercase().replace(' ', "-").replace('&', "and");
        pin(&mut p, &pinned);
        let _ = std::fs::write(dir.join(format!("site-{slug}.txt")), share::encode(&p));
        let wall = crate::gfx::art::preview(&p.wallpaper, 1920, 1080);
        let blur = wall.as_ref().map(Image::blurred);
        let draw = |s: &Studio| stage::compose(&p, 1920, 1080, screen, &s.feeds, wall.as_ref(), blur.as_ref(), None, screen).0;
        draw(s);
        s.feeds.fetch_now();
        write(dir, &format!("site-{slug}"), &draw(s));
        if let Some(wall) = &wall {
            write(dir, &format!("site-{slug}-wall"), wall);
        }
        if p.id.starts_with("preset-mac") {
            s.state.mac.insert(p.id.clone(), String::new());
        }
        s.profile = p;
        s.stage.stale = true;
        for (page, name) in [(Page::Look, "look"), (Page::Change, "layout"), (Page::Wallpaper, "wallpaper")] {
            s.go_to(page);
            s.sel = Selection { surface: s.profile.surfaces.first().filter(|_| page == Page::Change).map(|x| x.id.clone()), module: None };
            snap(s, &format!("site-{slug}-{name}"));
        }
        if !only.is_empty() {
            s.profile = make::first_try(&s.profile);
            pin(&mut s.profile, &pinned);
            s.profile.wallpaper = crate::moods::paper(ArtStyle::Forest, 0, &s.profile.wallpaper);
            (s.page, s.made, s.stage.stale) = (Page::Look, Some(String::new()), true);
            s.sel = Selection { surface: None, module: None };
            s.turns = 4;
            snap(s, &format!("site-{slug}-make"));
            (s.page, s.made, s.turns) = (Page::Look, None, 0);
        }
    }
}

fn group(dir: &Path, feeds: &mut Feeds) {
    let names: Vec<String> = borrowed_icons(dir, feeds).split('|').map(String::from).collect();
    feeds.apps = names.iter().map(|n| apps::App { id: n.clone(), name: n.clone(), target: String::new() }).collect();
    let (outside, inside) = names.split_at(names.len().min(2));
    let mut p = samples().swap_remove(0);
    pin(&mut p, &outside.join("|"));
    for s in &mut p.surfaces {
        let Some(n) = s.modules.iter().position(|m| m.kind == "apps") else { continue };
        let mut m = Module::new("group");
        m.zone = s.modules[n].zone;
        m.set("size", s.modules[n].num("icon"));
        m.set("apps", inside.join("|"));
        s.modules.insert(n + 1, m);
    }
    feeds.windows = names.iter().enumerate().map(|(i, n)| crate::win::windows::Win { hwnd: i as isize + 1, title: n.clone(), app_id: n.clone(), exe: String::new() }).collect();
    feeds.wanting = vec![2, 4];
    let screen = Rect::new(0.0, 0.0, 1920.0, 1080.0);
    let Some(wall) = crate::gfx::art::preview(&p.wallpaper, 1920, 1080) else { return };
    let blur = Some(wall.blurred());
    let mut img = stage::compose(&p, 1920, 1080, screen, feeds, Some(&wall), blur.as_ref(), None, screen).0;
    let m = crate::win::monitor::Monitor { handle: 0, device: String::new(), primary: true, bounds: RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, work: RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, scale: 1.0 };
    let wall = std::rc::Rc::new(wall);
    if let Some(panel) = crate::shell::group_panel(&p, "Every day", inside.to_vec(), feeds, &m, &wall, (800, 700))
        && let Some(mut c) = Canvas::new(&mut img.data, 1920, 1080, 1.0)
    {
        c.stamp(&panel, 990.0 - panel.w as f32 / 2.0, 1000.0 - panel.h as f32);
    }
    write(dir, "group", &img);
}

fn motion(dir: &Path, feeds: &mut Feeds) {
    use crate::shell::order::{self, Held, Row};
    let pinned = borrowed_icons(dir, feeds);
    let mut p = presets::mac(true, true);
    pin(&mut p, &pinned);
    let wall = crate::gfx::art::preview(&p.wallpaper, 1920, 1080);
    let screen = Rect::new(0.0, 0.0, 1600.0, 900.0);
    let Some(mut dock) = p.surfaces.iter().find(|s| s.kind == Kind::Dock).cloned() else { return };
    let look = view::Look::of(&dock, &p.theme);
    let mut anim = view::Anim::new(Motion::Spring, 1.0);
    let Some(part) = dock.modules.iter().find(|m| m.kind == "apps" && m.list("pinned").len() > 3).map(|m| m.id.clone()) else { return };
    let start = Instant::now();
    let mut held: Option<Held> = None;
    let mut seen: Option<(Vec<view::Hit>, Vec<(String, Rect)>)> = None;
    let (mut from, mut to) = (0.0, 0.0);
    let bounce = |a: &mut view::Anim, hits: &[view::Hit], id: &str| {
        if let Some(h) = hits.iter().find(|h| matches!(&h.act, view::Act::App { id: i, .. } if i == id)) {
            a.hop(h.key);
        }
    };
    for n in 0..150u32 {
        let now = start + Duration::from_millis(n as u64 * 25);
        let list = dock.modules.iter().find(|m| m.id == part).map(|m| m.list("pinned")).unwrap_or_default();
        if let Some((hits, boxes)) = &seen {
            let centre = |id: &str| hits.iter().find(|h| matches!(&h.act, view::Act::App { id: i, .. } if i == id)).map_or(0.0, |h| h.rect.cx());
            match n {
                10 => bounce(&mut anim, hits, &list[2]),
                62 => {
                    (from, to) = (centre(&list[1]), centre(&list[list.len() - 1]) + 20.0);
                    held = Some(Held { panel: 0, part: part.clone(), id: list[1].clone(), from: (0, 0), moving: true, changed: false });
                    anim.aim(order::lift_key(&part, &list[1]), 1.0);
                }
                115 => {
                    if let Some(h) = held.take() {
                        anim.aim(order::carry_key(&part, &h.id), 0.0);
                        anim.aim(order::lift_key(&part, &h.id), 0.0);
                    }
                }
                _ => {}
            }
            if let Some(h) = &held {
                let t = ((n - 62) as f32 / 44.0).min(1.0);
                let x = from + (to - from) * t * t * (3.0 - 2.0 * t);
                if let Some(l) = order::drag(Row { vertical: false, boxes, hits, anim: &mut anim }, h, &list, (x, 850.0)) {
                    dock.modules.iter_mut().filter(|m| m.id == part).for_each(|m| m.set("pinned", l.join("|")));
                }
            }
        }
        anim.step(now);
        let mut img = Image::blank(1200, 270);
        if let Some(mut c) = Canvas::new(&mut img.data, 1200, 270, 1.5) {
            let frame = Rect::new(-400.0, -720.0, 1600.0, 900.0);
            if let Some(i) = &wall {
                c.image(i, frame, 0.0, 1.0, true);
            }
            let view = view::View::build(&dock, &look, feeds, &anim, 1.5, true);
            let rect = crate::layout::place(&dock, screen, view.natural).shift(-400.0, -720.0);
            look.paint_panel(&mut c, rect);
            let done = view.paint(&mut c, rect, &look, &anim);
            seen = Some((done.hits, done.modules));
        }
        write(dir, &format!("motion-{n:03}"), &img);
        feeds.fetch_now();
    }
}

pub fn export(dir: &Path, only: &str) -> i32 {
    crate::win::hotkey::pretend_plain_keyboard();
    let (only, name) = only.split_once(':').unwrap_or((only, ""));
    if std::fs::create_dir_all(dir).is_err() {
        return 2;
    }
    for size in [16, 24, 32, 48, 64, 256] {
        let _ = std::fs::write(dir.join(format!("icon-{size}.bgra")), &icon(size).data);
    }
    let (only, small) = if only == "small" { ("studio", true) } else { (only, false) };
    let want = |group: &str| only.is_empty() || only == group;
    let (scale, broad, tall): (f32, f32, f32) = if small { (1.0, 1000.0, 610.0) } else if only == "site" { (12.0 / 7.0, 1120.0, 700.0) } else { (1.25, 1120.0, 740.0) };
    let (w, h) = ((broad * scale).round() as i32, (tall * scale).round() as i32);
    let mut feeds = Feeds::sample();
    if only == "codes" {
        return codes(dir, &mut feeds);
    }
    if only == "mac" {
        let pinned = borrowed_icons(dir, &mut feeds);
        let screen = Rect::new(0.0, 0.0, 1920.0, 1080.0);
        for (dark, glass) in [(true, true), (false, true), (true, false), (false, false)] {
            let mut p = presets::mac(dark, glass);
            pin(&mut p, &pinned);
            let wall = crate::gfx::art::preview(&p.wallpaper, 1920, 1080);
            let blur = wall.as_ref().map(Image::blurred);
            stage::compose(&p, 1920, 1080, screen, &feeds, None, None, None, screen);
            feeds.fetch_now();
            let (img, _) = stage::compose(&p, 1920, 1080, screen, &feeds, wall.as_ref(), blur.as_ref(), None, screen);
            let mut img = img;
            if let Some(w) = wall.map(std::rc::Rc::new) {
                let m = crate::win::monitor::Monitor { handle: 0, device: String::new(), primary: true, bounds: RECT { left: 0, top: 0, right: 1920, bottom: 1080 }, work: RECT { left: 0, top: 30, right: 1920, bottom: 1080 }, scale: 1.0 };
                let at = (1604, 30);
                if let Some(panel) = crate::shell::control_panel(&p, &feeds, &m, &w, at)
                    && let Some(mut c) = Canvas::new(&mut img.data, 1920, 1080, 1.0)
                {
                    c.stamp(&panel, at.0 as f32, at.1 as f32);
                }
            }
            write(dir, &format!("mac-{}-{}", if glass { "glass" } else { "plain" }, if dark { "dark" } else { "light" }), &img);
        }
        for (dark, name) in [(true, "bright"), (false, "night")] {
            let mut p = presets::mac(dark, true);
            p.wallpaper = presets::mac(!dark, true).wallpaper;
            let wall = Image { w: 16, h: 9, data: if dark { [235, 238, 240, 255] } else { [40, 24, 18, 255] }.repeat(16 * 9) };
            let (img, _) = stage::compose(&p, 1920, 1080, screen, &feeds, Some(&wall), None, None, screen);
            write(dir, &format!("mac-text-{name}"), &img);
        }
        return 0;
    }
    if only == "group" {
        group(dir, &mut feeds);
        return 0;
    }
    if only == "motion" {
        motion(dir, &mut feeds);
        return 0;
    }
    let screen = Rect::new(0.0, 0.0, 1600.0, 900.0);
    for mut p in samples().into_iter().filter(|p| (want("setups") || only == "liquid") && p.name.starts_with(name)) {
        if only == "liquid" {
            (p.theme.blur, p.theme.opacity) = (Blur::Liquid, 0.18);
        }
        for m in p.surfaces.iter_mut().flat_map(|s| s.modules.iter_mut()).filter(|m| m.kind == "apps" && !m.on("running")) {
            m.set("pinned", "Files");
        }
        let wall = crate::gfx::art::preview(&p.wallpaper, 1600, 900);
        let blur = wall.as_ref().map(Image::blurred);
        stage::compose(&p, 1600, 900, screen, &feeds, None, None, None, screen);
        feeds.fetch_now();
        let (img, _) = stage::compose(&p, 1600, 900, screen, &feeds, wall.as_ref(), blur.as_ref(), None, screen);
        write(dir, &format!("setup-{}", p.name.to_lowercase().replace(' ', "-").replace('&', "and").replace('#', "")), &img);
    }
    for (w, h, k) in [(1366.0, 768.0, 0.5), (2560.0, 1080.0, 0.375), (1080.0, 1920.0, 0.375)].into_iter().filter(|_| only == "sizes") {
        for p in samples().into_iter().filter(|p| p.name.starts_with(name)) {
            let (pw, ph) = ((w * k) as u32, (h * k) as u32);
            let wall = crate::gfx::art::preview(&p.wallpaper, pw, ph);
            let screen = Rect::new(0.0, 0.0, w, h);
            let (img, _) = stage::compose(&p, pw, ph, screen, &feeds, wall.as_ref(), None, None, screen);
            write(dir, &format!("size-{w}-{}", p.name.to_lowercase().replace(' ', "-").replace('&', "and")), &img);
        }
    }
    let sea = samples()[17].wallpaper.clone();
    let first = presets::velvet();
    let wall = crate::gfx::art::preview(&first.wallpaper, 1600, 900);
    for (n, parts) in catalog::ALL.chunks(15).enumerate().filter(|_| want("parts")) {
        let (img, _) = stage::compose(&every(&first, parts), 1600, 900, screen, &feeds, wall.as_ref(), None, None, screen);
        write(dir, &format!("parts-{}", n + 1), &img);
    }
    if want("fresh") {
        let mut p = Profile { surfaces: Vec::new(), ..first.clone() };
        let mut put = |kind: &str, (x, y, w, h): (f32, f32, f32, f32), set: &[(&str, &str)]| {
            let mut m = Module::new(kind);
            roomy(&mut m);
            set.iter().for_each(|(k, v)| m.set(k, v));
            if kind == "habits" {
                m.set("done", some_habits());
            }
            let id = m.id.clone();
            p.surfaces.push(Surface { id: new_id(), kind: Kind::Widget, anchor_x: Align::Start, offset_x: x, offset_y: y, width: w, height: h, modules: vec![m], ..Default::default() });
            id
        };
        put("dates", (1040.0, 60.0, 400.0, 250.0), &[("size", "16"), ("items", "Mum 2 January 1970\nDentist 14 January\n30 December Trip to the coast\nExam 2027-03-01\nChristmas")]);
        put("agenda", (1040.0, 340.0, 400.0, 300.0), &[("size", "16")]);
        put("devices", (1040.0, 660.0, 230.0, 170.0), &[]);
        put("watched", (1500.0, 510.0, 190.0, 130.0), &[]);
        put("rates", (1710.0, 510.0, 190.0, 130.0), &[("mine", "EUR"), ("codes", "USD, GBP, JPY")]);
        put("games", (1500.0, 660.0, 400.0, 170.0), &[]);
        put("news", (1500.0, 60.0, 400.0, 420.0), &[("size", "16")]);
        put("clock", (1290.0, 660.0, 190.0, 170.0), &[("face", "Ring"), ("size", "30")]);
        put("todo", (550.0, 660.0, 330.0, 190.0), &[("size", "17"), ("items", "[x] Water the plants\nCall the dentist and ask for a time next week\nBack up photos")]);
        put("apps", (60.0, 660.0, 460.0, 170.0), &[("icon", "64"), ("indicator", "One for each window"), ("pinned", "Files|Browser"), ("split", "true")]);
        put("habits", (60.0, 60.0, 460.0, 250.0), &[("size", "19")]);
        put("busy", (60.0, 340.0, 460.0, 300.0), &[("size", "16"), ("count", "6")]);
        put("progress", (550.0, 60.0, 460.0, 250.0), &[("style", "Dots"), ("width", "420")]);
        put("progress", (550.0, 340.0, 220.0, 140.0), &[("style", "Dots"), ("span", "Month"), ("width", "190")]);
        put("progress", (790.0, 340.0, 220.0, 140.0), &[("style", "Dots"), ("span", "Day"), ("width", "190")]);
        let watch = put("timer", (550.0, 510.0, 220.0, 130.0), &[("mode", "Stopwatch")]);
        let rest = put("timer", (790.0, 510.0, 220.0, 130.0), &[("rest", "5")]);
        let now = std::time::Instant::now();
        feeds.timers.insert(watch.clone(), crate::feeds::Timer::Held(std::time::Duration::from_secs(754)));
        feeds.timers.insert(rest.clone(), crate::feeds::Timer::Rest(now + std::time::Duration::from_secs(278)));
        let (img, _) = stage::compose(&p, 1940, 890, Rect::new(0.0, 0.0, 1940.0, 890.0), &feeds, wall.as_ref(), None, None, Rect::new(0.0, 0.0, 1940.0, 890.0));
        write(dir, "fresh-widgets", &img);
        feeds.timers.clear();
    }
    if want("fresh") {
        let mut p = Profile { surfaces: Vec::new(), ..first.clone() };
        let mut put = |kind: &str, (x, y, w, h): (f32, f32, f32, f32), set: &[(&str, &str)]| {
            let mut m = Module::new(kind);
            roomy(&mut m);
            set.iter().for_each(|(k, v)| m.set(k, v));
            p.surfaces.push(Surface { id: new_id(), kind: Kind::Widget, anchor_x: Align::Start, offset_x: x, offset_y: y, width: w, height: h, modules: vec![m], ..Default::default() });
        };
        for (i, style) in ["Wave", "Blocks", "Dots"].into_iter().enumerate() {
            put("visualizer", (60.0, 40.0 + i as f32 * 165.0, 560.0, 145.0), &[("style", style), ("width", "520"), ("bars", "40")]);
        }
        put("visualizer", (650.0, 40.0, 360.0, 310.0), &[("style", "Circle"), ("height", "280"), ("bars", "64")]);
        for (i, (metric, style)) in [("GPU", "Filled graph"), ("GPU heat", "Filled graph"), ("CPU", "Filled graph")].into_iter().enumerate() {
            put("monitor", (60.0 + i as f32 * 322.0, 540.0, 306.0, 110.0), &[("metric", metric), ("style", style), ("width", "270")]);
        }
        put("rings", (650.0, 370.0, 360.0, 145.0), &[("second", "GPU"), ("third", "GPU heat"), ("fourth", "Memory")]);
        put("clocks", (60.0, 680.0, 470.0, 200.0), &[("first", "Madrid"), ("second", "Jerusalem"), ("third", "Manila")]);
        put("clocks", (550.0, 680.0, 470.0, 200.0), &[("first", "Toronto"), ("second", "Cape Town"), ("third", "Honolulu")]);
        let (img, _) = stage::compose(&p, 1070, 910, Rect::new(0.0, 0.0, 1070.0, 910.0), &feeds, wall.as_ref(), None, None, Rect::new(0.0, 0.0, 1070.0, 910.0));
        write(dir, "fresh-sound", &img);
    }
    if only == "dropper" {
        let near = wall.as_ref().map(|w| {
            let mut n = Image::blank(11, 11);
            for y in 0..11 {
                for x in 0..11 {
                    let (from, to) = (((40 + y * 30) * w.w as usize + 1000 + x * 30) * 4, (y * 11 + x) * 4);
                    n.data[to..to + 4].copy_from_slice(&w.data[from..from + 4]);
                }
            }
            n
        });
        let (w, h) = crate::win::dropper::SIZE;
        let mut img = Image::blank((w * 2.0) as u32, (h * 2.0) as u32);
        if let (Some(near), Some(mut c)) = (near, Canvas::new(&mut img.data, (w * 2.0) as u32, (h * 2.0) as u32, 2.0)) {
            crate::win::dropper::draw(&mut c, &near);
        }
        write(dir, "dropper", &img);
    }
    if only == "ready" {
        let mut p = Profile { surfaces: Vec::new(), ..first.clone() };
        let mut ends = [40.0f32; 5];
        for (mut s, _) in crate::ready::all() {
            let n = (0..5).min_by(|a, b| ends[*a].total_cmp(&ends[*b])).unwrap_or(0);
            (s.anchor_x, s.anchor_y, s.offset_x, s.offset_y) = (Align::Start, Align::Start, 40.0 + n as f32 * 380.0, ends[n]);
            ends[n] += s.height + 30.0;
            p.surfaces.push(s);
        }
        let all = Rect::new(0.0, 0.0, 1940.0, 1120.0);
        let (img, _) = stage::compose(&p, 1940, 1120, all, &feeds, wall.as_ref(), None, None, all);
        write(dir, "ready-made", &img);
    }
    if only == "scripts" {
        let mut p = Profile { surfaces: Vec::new(), ..first.clone() };
        let track = feeds.media.clone();
        for (i, (song, note, list)) in [
            ("\u{5E9}\u{5D9}\u{5E8} \u{5DC}\u{5D9}\u{5DC}\u{5D4} \u{5D0}\u{5E8}\u{5D5}\u{5DA} \u{5DE}\u{5D0}\u{5D5}\u{5D3}, \u{5D7}\u{5DC}\u{5E7} 2 (Live)", "\u{5DC}\u{5E7}\u{5E0}\u{5D5}\u{5EA} \u{5D7}\u{5DC}\u{5D1}, \u{5DC}\u{5D7}\u{5DD} \u{5D5}-3 \u{5D1}\u{5D9}\u{5E6}\u{5D9}\u{5DD}. \u{5DC}\u{5D4}\u{5EA}\u{5E7}\u{5E9}\u{5E8} \u{5DC}\u{5D0}\u{5DE}\u{5D0} \u{5D1}\u{5E2}\u{5E8}\u{5D1}!", "[x] \u{5DC}\u{5D4}\u{5E9}\u{5E7}\u{5D5}\u{5EA} \u{5E6}\u{5DE}\u{5D7}\u{5D9}\u{5DD}\n\u{5DC}\u{5D4}\u{5EA}\u{5E7}\u{5E9}\u{5E8} \u{5D4}\u{5D1}\u{5D9}\u{5EA}\u{5D4}!"),
            ("\u{623}\u{63A}\u{646}\u{64A}\u{629} \u{627}\u{644}\u{644}\u{64A}\u{644} \u{627}\u{644}\u{637}\u{648}\u{64A}\u{644} \u{62C}\u{62F}\u{627}\u{64B} (2026)", "\u{634}\u{631}\u{627}\u{621} \u{627}\u{644}\u{62E}\u{628}\u{632} \u{648}\u{627}\u{644}\u{62D}\u{644}\u{64A}\u{628}. \u{627}\u{644}\u{627}\u{62A}\u{635}\u{627}\u{644} \u{628}\u{623}\u{645}\u{64A} \u{641}\u{64A} \u{627}\u{644}\u{645}\u{633}\u{627}\u{621}!", "[x] \u{633}\u{642}\u{64A} \u{627}\u{644}\u{646}\u{628}\u{627}\u{62A}\u{627}\u{62A}\n\u{627}\u{644}\u{627}\u{62A}\u{635}\u{627}\u{644} \u{628}\u{627}\u{644}\u{628}\u{64A}\u{62A}"),
            ("\u{9577}\u{3044}\u{591C}\u{306E}\u{6B4C}\u{FF08}\u{30E9}\u{30A4}\u{30D6}\u{7248}\u{FF09}\u{7B2C}\u{4E8C}\u{90E8}", "\u{725B}\u{4E73}\u{3068}\u{30D1}\u{30F3}\u{3092}\u{8CB7}\u{3046}\u{3002}\u{591C}\u{306B}\u{6BCD}\u{306B}\u{96FB}\u{8A71}\u{3059}\u{308B}\u{3002}", "[x] \u{690D}\u{7269}\u{306B}\u{6C34}\u{3084}\u{308A}\n\u{5BB6}\u{306B}\u{96FB}\u{8A71}"),
        ]
        .into_iter()
        .enumerate()
        {
            let mut put = |kind: &str, (x, w, h): (f32, f32, f32), set: &[(&str, &str)]| {
                let mut m = Module::new(kind);
                super::own_examples(&mut m);
                set.iter().for_each(|(k, v)| m.set(k, v));
                p.surfaces.push(Surface { id: new_id(), kind: Kind::Widget, anchor_x: Align::Start, offset_x: x, offset_y: 40.0 + i as f32 * 200.0, width: w, height: h, modules: vec![m], ..Default::default() });
            };
            put("text", (40.0, 260.0, 60.0), &[("text", song), ("size", "20")]);
            put("note", (340.0, 260.0, 170.0), &[("text", note), ("size", "18")]);
            put("todo", (640.0, 320.0, 170.0), &[("items", list), ("size", "17")]);
            if let Some(t) = &mut feeds.media {
                t.title = song.into();
            }
            let mut one = Profile { surfaces: Vec::new(), ..first.clone() };
            let mut m = Module::new("media");
            m.set("width", 180);
            one.surfaces.push(Surface { id: new_id(), kind: Kind::Widget, anchor_x: Align::Start, offset_x: 20.0, offset_y: 20.0, width: 400.0, height: 130.0, modules: vec![m], ..Default::default() });
            let area = Rect::new(0.0, 0.0, 440.0, 170.0);
            write(dir, &format!("scripts-song-{i}"), &stage::compose(&one, 440, 170, area, &feeds, wall.as_ref(), None, None, area).0);
        }
        feeds.media = track;
        let area = Rect::new(0.0, 0.0, 1000.0, 640.0);
        write(dir, "scripts", &stage::compose(&p, 1000, 640, area, &feeds, wall.as_ref(), None, None, area).0);
        return 0;
    }
    for art in ArtStyle::ALL.iter().filter(|a| only == "art" && format!("{a:?}").starts_with(name)) {
        let other = Wallpaper { seed: 3, ..presets::mac(true, true).wallpaper };
        for (n, base) in [&first.wallpaper, &sea, &presets::mac(true, true).wallpaper, &other].into_iter().enumerate() {
            write(dir, &format!("art-{art:?}-{n}").to_lowercase(), &crate::gfx::art::render(&Wallpaper { art: *art, ..base.clone() }, 960, 540));
        }
    }
    for art in ArtStyle::ALL.iter().filter(|_| only == "depth") {
        let low = match art {
            ArtStyle::Aurora => 380.0,
            ArtStyle::Peaks | ArtStyle::Horizon => 210.0,
            _ => 90.0,
        };
        for (n, face) in ["Digital", "Glass", "Poster", "Analog"].into_iter().enumerate() {
            let mut p = Profile { theme: first.theme.clone(), wallpaper: Wallpaper { art: *art, seed: 2 + n as u32 * 3, ..presets::mac(true, true).wallpaper }, ..Default::default() };
            if !crate::gfx::depth::has_front(&p.wallpaper) {
                continue;
            }
            let mut clock = Module::new("clock");
            [("face", face), ("date", "Long"), ("stack", "Stacked"), ("size", if face == "Analog" { "150" } else { "200" }), ("depth", "true")].iter().for_each(|(k, v)| clock.set(k, v));
            clock.zone = Align::Center;
            let style = Style { opacity: Some(0.0), border_width: Some(0.0), shadow: Some(0.0), ..Default::default() };
            p.surfaces = vec![Surface { kind: Kind::Widget, anchor_x: Align::Center, anchor_y: Align::Start, offset_y: low + n as f32 * 50.0, width: 900.0, height: 380.0, style, modules: vec![clock], ..Default::default() }];
            let wall = crate::gfx::art::preview(&p.wallpaper, 1600, 900);
            let (img, _) = stage::compose(&p, 1600, 900, Rect::new(0.0, 0.0, 1600.0, 900.0), &feeds, wall.as_ref(), None, None, Rect::new(0.0, 0.0, 1600.0, 900.0));
            write(dir, &format!("depth-{art:?}-{n}").to_lowercase(), &img);
        }
    }
    if only == "moods" {
        for style in ArtStyle::ALL {
            for n in 0..crate::moods::EACH {
                let paper = crate::moods::paper(*style, n, &Wallpaper::default());
                write(dir, &format!("mood-{style:?}-{n}").to_lowercase(), &crate::gfx::art::render(&paper, 480, 270));
            }
        }
        return 0;
    }
    if only == "own" {
        let turn: usize = name.parse().unwrap_or(0);
        for n in 0..plans::PLANS.len() {
            let mut p = make::first_try(&first);
            let k = n + turn * 7;
            p.wallpaper = crate::moods::paper(ArtStyle::ALL[k % ArtStyle::ALL.len()], k % crate::moods::EACH, &p.wallpaper);
            let wall = crate::gfx::art::render(&p.wallpaper, 1600, 900);
            palettes::apply(&mut p, &crate::gfx::art::palette_of(&wall));
            palettes::feel(&mut p, k % palettes::FEELS.len());
            let list = plans::build(n, &p.theme, &p.wallpaper, screen, &feeds);
            plans::wear(&mut p, list);
            p.surfaces.iter_mut().flat_map(|s| &mut s.modules).filter(|m| m.kind == "apps").for_each(|m| m.set("pinned", "Files"));
            let blur = wall.blurred();
            stage::compose(&p, 1600, 900, screen, &feeds, None, None, None, screen);
            feeds.fetch_now();
            write(dir, &format!("own-{turn}-{n}"), &stage::compose(&p, 1600, 900, screen, &feeds, Some(&wall), Some(&blur), None, screen).0);
        }
        return 0;
    }
    for hour in [7, 12, 18, 23].into_iter().filter(|_| only == "art") {
        write(dir, &format!("art-hour-{hour}"), &crate::gfx::art::render(&crate::gfx::art::at_hour(&sea, hour), 960, 540));
    }
    write(dir, "card", &card::render(&first, &feeds, &card::Options { specs: false, author: true }));

    let all = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
    let sample = Monitor { handle: 0, device: "sample".into(), primary: true, bounds: all, work: all, scale: 1.0 };
    let crisp = Monitor { scale: 1.5, ..sample.clone() };
    if want("shell") {
        feeds.plates = name.starts_with("Mac");
        for (name, img) in crate::shell::pictures(samples().iter().find(|p| !name.is_empty() && p.name == name).unwrap_or(&first), &feeds, &crisp, &samples(), Some(dir.join("page.png")).filter(|p| p.is_file()).and_then(|p| Image::load(&p, 1920))) {
            write(dir, name, &img);
        }
    }
    if (want("studio") && !name.contains('/')) || name == "0/3" || only == "setup" {
        for (name, img) in setup::Setup::pictures(scale) {
            write(dir, name, &img);
        }
    }
    if !want("studio") && !["seelen", "site", "make"].contains(&only) {
        return 0;
    }

    let mut mine = first;
    mine.id = new_id();
    let mut s = Studio::bare(feeds, scale, mine);
    s.size = (w, h);
    s.presets = samples();
    s.monitors = vec![sample];
    let share = name.split_once('/').and_then(|(a, b)| Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok().filter(|b| *b > 0)?)));
    let (turn, at) = (std::cell::Cell::new(0), std::cell::Cell::new(Instant::now()));
    let snap = |s: &mut Studio, name: &str| {
        if share.is_some_and(|(a, b)| turn.replace(turn.get() + 1) % b != a) {
            return;
        }
        let (w, h) = s.size;
        let mut img = Image::blank(w as u32, h as u32);
        for _ in 0..10 {
            while let Some(p) = s.thumb_todo.pop() {
                s.make_thumb(p);
            }
            for _ in 0..40 {
                at.set(at.get() + Duration::from_millis(50));
                s.kit.anim.step(at.get());
            }
            if let Some(mut c) = Canvas::new(&mut img.data, w as u32, h as u32, scale) {
                s.compose(&mut c, Input { x: -1.0, y: -1.0, ..Default::default() });
            }
        }
        write(dir, name, &img);
    };
    if only == "seelen" {
        let Some(monitor) = crate::win::monitor::all().into_iter().find(|m| m.primary) else { return 1 };
        let Some(b) = seelen::folder().and_then(|d| seelen::bring(&d, &apps::list().unwrap_or_default()).ok()) else { return 1 };
        let (w, h) = ((monitor.bounds.right - monitor.bounds.left) as u32, (monitor.bounds.bottom - monitor.bounds.top) as u32);
        let screen = Rect::new(0.0, 0.0, w as f32 / monitor.scale, h as f32 / monitor.scale);
        s.feeds.own_desk(b.profile.surfaces.iter().flat_map(|s| &s.modules));
        let wall = crate::gfx::art::preview(&b.profile.wallpaper, w, h);
        for _ in 0..2 {
            let (img, _) = stage::compose(&b.profile, w, h, screen, &s.feeds, wall.as_ref(), None, None, screen);
            s.feeds.fetch_now();
            write(dir, "seelen-setup", &img);
        }
        let (img, _) = stage::compose(&b.profile, w, h, screen, &s.feeds, wall.as_ref(), None, None, screen);
        write(dir, "seelen-setup", &img);
        let mut open = b.profile.clone();
        open.wallpaper = samples().into_iter().find(|p| p.name == "Summit").map(|p| p.wallpaper).unwrap_or_default();
        let mut feeds = Feeds::sample();
        feeds.weather.insert("auto".into(), crate::win::weather::Weather { place: "Oslo".into(), celsius: 4.0, code: 61, day: true, ahead: Vec::new(), ..Default::default() });
        for m in open.surfaces.iter_mut().flat_map(|s| &mut s.modules).filter(|m| m.kind == "apps") {
            m.set("pinned", if m.on("running") { "" } else { "Files" });
        }
        let wall = crate::gfx::art::preview(&open.wallpaper, w, h);
        for name in ["seelen-sample", "seelen-sample"] {
            let (img, _) = stage::compose(&open, w, h, screen, &feeds, wall.as_ref(), None, None, screen);
            feeds.fetch_now();
            write(dir, name, &img);
        }
        write(dir, "seelen-card", &card::render(&open, &feeds, &card::Options { specs: false, author: true }));
        s.dialog = Some(Dialog::Brought(Box::new(b)));
        snap(&mut s, "seelen-dialog");
        return 0;
    }
    if only == "make" || want("studio") {
        let fresh = make::first_try(&s.profile);
        let old = std::mem::replace(&mut s.profile, fresh);
        s.made = Some(old.id.clone());
        for (n, name) in ["look", "layout", "widgets"].into_iter().enumerate() {
            s.open_tab(n);
            snap(&mut s, &format!("make-{}-{name}", n + 1));
        }
        s.open_tab(0);
        s.turns = 1;
        snap(&mut s, "make-1-next");
        s.open_tab(0);
        s.dialog = Some(Dialog::Finish("My setup".into()));
        snap(&mut s, "make-4-name");
        (s.dialog, s.made) = (None, None);
        s.profile = old;
        s.stage.stale = true;
        if only == "make" {
            return 0;
        }
    }
    s.seelen = Some(Default::default());
    if only == "site" {
        site(dir, name, &mut s, &snap);
        return 0;
    }
    for page in shell::PAGES {
        s.go_to(page);
        s.sel = Selection { surface: None, module: None };
        if page.changes() && page != Page::Change {
            s.sel.surface = s.profile.surfaces.iter().find(|x| x.is_edge() == (page != Page::Full)).map(|x| x.id.clone());
        }
        snap(&mut s, &format!("studio-{}", format!("{page:?}").to_lowercase()));
    }
    let own: Vec<(bool, Selection)> = s.profile.surfaces.iter().map(|x| (x.is_edge(), Selection { surface: Some(x.id.clone()), module: x.modules.first().map(|m| m.id.clone()) })).collect();
    s.go_to(Page::Change);
    for (edge, sel) in own.into_iter().take(4) {
        let n = turn.get();
        s.sel = Selection { surface: sel.surface.clone(), module: None };
        snap(&mut s, &format!("studio-change-{n}-{}", if edge { "bar" } else { "widget" }));
        s.sel = sel;
        snap(&mut s, &format!("studio-change-{n}-part"));
    }
    s.sel = Selection { surface: None, module: None };
    for (page, name) in [(Page::Look, "look"), (Page::Layout, "layout")] {
        s.go_to(page);
        s.turns = 2;
        snap(&mut s, &format!("studio-{name}-next"));
    }
    s.open_tab(2);
    for (n, name) in [(pages::READY, "ready"), (pages::ALL, "all"), (3, "pc")] {
        s.group = n;
        snap(&mut s, &format!("studio-widgets-{name}"));
    }
    s.group = 0;
    for n in 1..3 {
        s.go_to(Page::Setups);
        s.tab = n;
        snap(&mut s, &format!("studio-setups-{n}"));
    }
    s.tab = 0;
    let full = s.size;
    s.go_to(Page::Look);
    for n in 0..6 {
        s.live = Some(n);
        let (w, h) = s.live_size();
        s.size = ((w * scale) as i32, (h * scale) as i32);
        s.backdrop = None;
        snap(&mut s, &format!("live-{n}"));
    }
    s.go_to(Page::Change);
    s.sel.surface = s.profile.surfaces.iter().find(|x| !x.is_edge()).map(|x| x.id.clone());
    let (w, h) = s.live_size();
    s.size = ((w * scale) as i32, (h * scale) as i32);
    s.backdrop = None;
    snap(&mut s, "live-widget");
    (s.live, s.size, s.backdrop) = (None, full, None);
    s.sel.surface = None;
    s.go_to(Page::Layout);
    s.dialog = Some(Dialog::Find(String::new(), 0));
    s.kit.type_in(key_of("find-setting"));
    snap(&mut s, "studio-finder");
    s.dialog = Some(Dialog::Find("dark".into(), 0));
    s.kit.type_in(key_of("find-setting"));
    snap(&mut s, "studio-finder-word");
    s.dialog = None;
    s.kit.stop_typing();
    s.page = Page::Standby;
    s.kit.seek = Some(("Clock face", true));
    snap(&mut s, "studio-sought");
    s.page = Page::Help;
    s.kit.seek = Some(("Help", true));
    snap(&mut s, "studio-report");
    s.crashed = true;
    snap(&mut s, "studio-crashed");
    s.crashed = false;
    s.kit.seek = None;
    s.page = Page::Widgets;
    s.group = 0;
    s.finds[1] = "clock".into();
    snap(&mut s, "studio-find");
    s.finds[1].clear();
    s.page = Page::Setups;
    s.tab = 3;
    s.feeds.shared = Gallery::Asking;
    snap(&mut s, "studio-shared-asking");
    let list: Vec<_> = crate::ready::all().into_iter().take(5).map(|(w, about)| serde_json::json!({ "name": w.name, "about": about, "by": "Luxury UI", "code": share::encode_piece(&w) })).collect();
    s.feeds.shared = crate::gallery::read(serde_json::Value::from(list).to_string().as_bytes()).map_or(Gallery::Away, Gallery::Here);
    snap(&mut s, "studio-shared");
    s.tab = 0;
    s.page = Page::Computer;
    s.dialog = Some(Dialog::Keys);
    snap(&mut s, "studio-keys");
    s.page = Page::Setups;
    for step in 0..5 {
        let pick = (step == 1).then(|| "preset-owner-1".to_string());
        s.dialog = Some(Dialog::Guide(guide::Guide { step, pick, ..Default::default() }));
        snap(&mut s, &format!("studio-guide-{}", step + 1));
    }
    s.dialog = None;
    s.page = Page::Change;
    s.sel.surface = s.profile.surfaces.get(1).map(|x| x.id.clone());
    let pinned = s.feeds.apps.iter().take(3).map(|a| a.id.clone()).collect::<Vec<_>>().join("|");
    if let Some(m) = s.profile.surfaces.get_mut(1).and_then(|x| x.modules.first_mut()) {
        m.set("pinned", pinned);
        m.set("tone", "Accent");
        s.sel.module = Some(m.id.clone());
    }
    s.stage.stale = true;
    snap(&mut s, "studio-apps");
    let mut own = Module::new("script");
    own.set("code", crate::script::STARTS[1].1);
    let card = Surface { id: "own-code".into(), kind: Kind::Widget, name: "My widget".into(), width: 300.0, height: 160.0, modules: vec![own.clone()], ..Default::default() };
    s.sel = Selection { surface: Some(card.id.clone()), module: Some(own.id.clone()) };
    s.profile.surfaces.push(card);
    s.feeds.want([own].iter());
    s.stage.stale = true;
    snap(&mut s, "studio-code");
    s.profile.surfaces.pop();
    let mut own = Module::new("agenda");
    own.set("link", "https://calendar.example.com/private/basic.ics");
    let card = Surface { id: "own-days".into(), kind: Kind::Widget, name: "Agenda".into(), width: 320.0, height: 270.0, modules: vec![own.clone()], ..Default::default() };
    s.sel = Selection { surface: Some(card.id.clone()), module: Some(own.id.clone()) };
    s.profile.surfaces.push(card);
    s.feeds.agendas.insert(own.str("link").into(), crate::agenda::Agenda { events: crate::agenda::sample(), known: true, lost: 0 });
    s.stage.stale = true;
    snap(&mut s, "studio-agenda");
    s.profile.surfaces.pop();
    s.sel = Selection { surface: None, module: None };
    let mut own = Module::new("news");
    own.set("link", "https://news.example.com");
    let card = Surface { id: "own-news".into(), kind: Kind::Widget, name: "Headlines".into(), width: 380.0, height: 330.0, modules: vec![own.clone()], ..Default::default() };
    s.sel = Selection { surface: Some(card.id.clone()), module: Some(own.id.clone()) };
    s.profile.surfaces.push(card);
    s.feeds.papers.insert(own.str("link").into(), crate::headlines::sample());
    s.stage.stale = true;
    snap(&mut s, "studio-headlines");
    s.profile.surfaces.pop();
    s.sel = Selection { surface: None, module: None };
    s.page = Page::Wallpaper;
    s.profile.wallpaper.mode = PaperMode::Folder;
    snap(&mut s, "studio-folder");
    s.profile.wallpaper.mode = PaperMode::Art;
    s.page = Page::Launcher;
    for (layout, name) in [(LauncherLayout::Grid, "studio-launcher-grid"), (LauncherLayout::Full, "studio-launcher-full")] {
        s.profile.launcher.layout = layout;
        snap(&mut s, name);
    }
    s.page = Page::Screen;
    s.profile.glance.place = GlancePlace::Bottom;
    snap(&mut s, "studio-popups");
    s.page = Page::Scenes;
    let photo = std::env::temp_dir().join("luxury-shot-photo.png");
    let kept = s.profile.wallpaper.clone();
    if crate::gfx::art::render(&Wallpaper { art: ArtStyle::City, ..kept.clone() }, 1920, 1080).save_png(&photo).is_ok() {
        s.page = Page::Wallpaper;
        for (name, dark, soft) in [("studio-photo", 0.0, 0.0), ("studio-photo-soft", 0.3, 0.35)] {
            s.profile.wallpaper = Wallpaper { mode: PaperMode::Image, image: photo.to_string_lossy().into_owned(), dark, soft, ..kept.clone() };
            snap(&mut s, name);
        }
        let _ = std::fs::remove_file(&photo);
        s.profile.wallpaper = kept;
    }
    (s.page, s.state.size) = (Page::Layout, 150);
    s.monitors[0].scale *= 1.5;
    s.stage.stale = true;
    snap(&mut s, "studio-bigger");
    s.monitors[0].scale /= 1.5;
    s.state.size = 100;
    s.stage.stale = true;
    s.page = Page::Keys;
    s.state.words = [("mail", "https://mail.example.com"), ("address", "12 Garden Street, Haarlem")].map(|(w, t)| Word { word: w.into(), text: t.into() }).to_vec();
    snap(&mut s, "studio-words");
    s.page = Page::Scenes;
    s.state.scenes = vec![Scene { profile: s.profile.id.clone(), days: Days::Weekend, ..Default::default() }, Scene { profile: s.profile.id.clone(), kind: SceneKind::Screens, ..Default::default() }];
    snap(&mut s, "studio-scene-days");
    s.state.scenes.clear();
    (s.page, s.state.standby.face) = (Page::Standby, Face::Flip);
    snap(&mut s, "studio-standby");
    (s.page, s.state.size) = (Page::Layout, 150);
    s.monitors[0].scale *= 1.5;
    s.stage.stale = true;
    snap(&mut s, "studio-bigger");
    s.monitors[0].scale /= 1.5;
    s.state.size = 100;
    s.stage.stale = true;
    s.page = Page::Keys;
    let app = s.feeds.apps.get(1).map(|a| a.id.clone()).unwrap_or_default();
    s.state.shortcuts = [("Ctrl+Alt+M", ShortcutJob::App, app), ("Ctrl+Alt+N", ShortcutJob::Next, String::new())].map(|(keys, job, target)| Shortcut { keys: keys.into(), job, target }).to_vec();
    snap(&mut s, "studio-shortcuts");
    s.page = Page::Look;
    let good = std::mem::replace(&mut s.profile.theme.text, "#5C474E".into());
    snap(&mut s, "studio-readable");
    s.profile.theme.text = good;
    s.kit.overlay = Some(Overlay::Color { id: 1, at: Rect::new(1290.0, 330.0, 44.0, 24.0), hsv: Color::hex("#F08CA6").to_hsv(), alpha: 1.0, with_alpha: false });
    snap(&mut s, "studio-colour");
    s.kit.overlay = None;
    s.dialog = Some(Dialog::Welcome);
    snap(&mut s, "studio-welcome");
    s.dialog = Some(Dialog::News);
    snap(&mut s, "studio-news");
    s.page = Page::Setups;
    s.dialog = Some(Dialog::Trust(Box::new(Trust { what: "Rainy evening".into(), uses: "music, weather".into(), sites: vec!["api.example.com".into()], code: String::new(), odd: false, passes: Vec::new(), next: Some(Todo::CopyCode) })));
    snap(&mut s, "studio-trust");
    s.dialog = Some(Dialog::Trust(Box::new(Trust { what: "Rainy evening".into(), uses: "music, weather".into(), sites: (0..24).map(|n| format!("site-number-{n}.example.com")).collect(), code: String::new(), odd: false, passes: Vec::new(), next: Some(Todo::CopyCode) })));
    snap(&mut s, "studio-trust-many");
    s.dialog = Some(Dialog::Card);
    snap(&mut s, "studio-show-off");
    s.dialog = Some(Dialog::Clash);
    snap(&mut s, "studio-clash");
    let say = |list: &[&str]| list.iter().map(|t| t.to_string()).collect();
    let b = seelen::Brought {
        profile: presets::velvet(),
        copied: say(&["The colours of Windows", "The bar and its parts: 12", "The dock and its pinned apps: 5", "Your wallpaper"]),
        missed: say(&["A custom item in the bar"]),
    };
    s.dialog = Some(Dialog::Brought(Box::new(b)));
    snap(&mut s, "studio-seelen");
    0
}
