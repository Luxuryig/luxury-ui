use crate::lang::{fill, tr};
use crate::agenda;
use crate::gfx::text::Weight;
use crate::gfx::{Canvas, Color};
use crate::model::*;
use crate::view::*;
use crate::win::clock;
use crate::win::media::Track;
use crate::win::weather::Weather;
use std::f32::consts::{PI, TAU};

pub const MEASURES: &[&str] = &["CPU", "GPU", "GPU heat", "Memory", "Disk", "Network", "Battery", "Volume", "Day", "Week", "Month", "Year", "Nothing"];

fn percent(v: f32) -> String {
    format!("{:.0}%", v * 100.0)
}

fn high(cx: &Cx) -> f32 {
    (cx.surface.height - 2.0 * cx.look.padding).max(40.0)
}

fn portion(cx: &Cx) -> f32 {
    let others = cx.surface.modules.iter().filter(|m| m.enabled).count().saturating_sub(1);
    high(cx) * 0.8f32.powi(others as i32)
}

fn spread(w: f32, h: f32, n: usize, draw: impl Fn(&mut Canvas, usize, Rect) + 'static) -> Node {
    fixed(w, h, move |g, r| {
        let wide = r.w / n.max(1) as f32;
        (0..n).for_each(|i| draw(g, i, Rect::new(r.x + wide * i as f32, r.y, wide, r.h)));
    })
}

struct Gauge {
    glyph: &'static str,
    level: f32,
    value: String,
    name: &'static str,
}

fn gauge(what: &str, cx: &Cx) -> Option<Gauge> {
    let f = cx.feeds;
    let past = |span: &str| crate::modules::passed(span).clamp(0.0, 1.0);
    let (glyph, level, name) = match what {
        "CPU" => ("\u{E950}", f.cpu.now, "Processor"),
        "GPU" => ("\u{E7FC}", f.gpu.now, "Graphics"),
        "GPU heat" => ("\u{E9CA}", f.heat.now / 100.0, "Graphics"),
        "Memory" => ("", f.memory.load, "Memory"),
        "Disk" => ("\u{EDA2}", f.disk.0, "Disk"),
        "Network" => ("\u{E8CB}", f.down.now / f.down.peak().max(262_144.0), "Network"),
        "Battery" => {
            let b = f.battery;
            (if b.is_some_and(|b| b.charging) { "\u{EA93}" } else { "\u{E83F}" }, b.map_or(1.0, |b| b.level), if b.is_some() || cx.preview { "Battery" } else { "Plugged in" })
        }
        "Volume" => (if f.volume.muted { "\u{E74F}" } else { "\u{E995}" }, f.volume.level, "Volume"),
        "Day" => ("\u{E706}", past("Day"), "Today"),
        "Week" => ("\u{E8BF}", past("Week"), "This week"),
        "Month" => ("\u{E787}", past("Month"), "This month"),
        "Year" => ("\u{E774}", past("Year"), "This year"),
        _ => return None,
    };
    let value = if what == "Network" { crate::modules::rate(f.down.now) } else if what == "GPU heat" { crate::modules::heat(f.heat.now) } else { percent(level) };
    Some(Gauge { glyph, level: level.clamp(0.0, 1.0), value, name })
}

fn stick(g: &mut Canvas, b: Rect, c: Color) {
    let (w, h) = (b.w, b.w * 0.5);
    let r = Rect::new(b.x, b.cy() - h / 2.0 - w * 0.06, w, h);
    let line = (w * 0.075).max(1.0);
    g.stroke(r, w * 0.09, line, c);
    for i in 0..3 {
        g.fill(Rect::new(r.x + w * (0.19 + 0.24 * i as f32), r.y + h * 0.28, w * 0.14, h * 0.44), 0.0, c);
    }
    for i in 0..5 {
        g.fill(Rect::new(r.x + w * (0.14 + 0.17 * i as f32), r.bottom(), line, w * 0.12), 0.0, c);
    }
}

fn dial(g: &mut Canvas, r: Rect, a: &Gauge, t: &Look) {
    let s = (r.w / 9.5).max(2.0);
    let radius = (r.w - s) / 2.0;
    g.arc(r.cx(), r.cy(), radius, 0.0, TAU, s, t.text.with_alpha(0.18));
    g.arc(r.cx(), r.cy(), radius, -PI / 2.0, TAU * a.level.max(0.012), s, t.gradient(45.0));
    let i = r.w * 0.31;
    let b = Rect::new(r.cx() - i / 2.0, r.cy() - i / 2.0, i, i);
    if a.glyph.is_empty() { stick(g, b, t.text) } else { g.text_center(a.glyph, &crate::gfx::Font::new(ICONS, i), b, t.text) }
}

pub fn circle(t: &Look, glyph: &'static str, level: f32, d: f32) -> Node {
    let (t, a) = (t.clone(), Gauge { glyph, level: level.clamp(0.0, 1.0), value: String::new(), name: "" });
    fixed(d, d, move |g, r| dial(g, r, &a, &t))
}

pub fn agenda(m: &Module, cx: &Cx) -> Node {
    let (t, s, now, hours24) = (cx.look, m.num("size"), agenda::now(), m.on("hours24"));
    let links = agenda::links(m);
    let mut found: Vec<_> = links.iter().filter_map(|l| cx.feeds.agendas.get(l)).collect();
    let example = links.iter().any(|l| l == agenda::EXAMPLE).then(|| agenda::Agenda { events: agenda::sample(), known: true, lost: 0 });
    found.extend(&example);
    if found.is_empty() {
        found.extend(cx.feeds.agendas.get(""));
    }
    if found.is_empty() {
        return crate::script::note("\u{E787}", tr("Add your calendar").into(), Act::Studio, m, cx);
    }
    let mut list: Vec<_> = found.iter().flat_map(|a| a.left(now)).collect();
    list.sort_by_key(|e| (e.day().max(clock::today()), !e.whole, e.start));
    let (font, bold) = (t.font(s, Weight::Regular), t.font(s, Weight::SemiBold));
    let clock_of = |at: i64| time_of(at.rem_euclid(agenda::DAY) as u32, hours24);
    let Some(first) = list.first() else {
        let words = if found.iter().any(|a| a.known) { "Nothing planned" } else if found.iter().any(|a| a.lost > 0) { "Your calendar did not answer" } else { "Looking at your calendar" };
        return text(tr(words), font, t.muted).capped(cx.scale, if cx.widget { cx.room } else { 260.0 }).press(key_of(&m.id), Act::Calendar);
    };
    if !cx.widget {
        let next = list.iter().find(|e| !e.whole).copied().filter(|e| e.start < now + agenda::DAY / 2).unwrap_or(first);
        let when = next.when(now, hours24);
        return if cx.vertical {
            icon("\u{E787}", s + 3.0, if next.start <= now && !next.whole { t.accent } else { t.text }).pad(5.0, 4.0).press(key_of(&m.id), Act::Calendar)
        } else {
            row(7.0, vec![text(next.title(), bold, t.text).capped(cx.scale, 200.0), text(when, font, t.muted)]).pad(6.0, 3.0).press(key_of(&m.id), Act::Calendar)
        };
    }
    let (small, head) = (t.font((s * 0.8).max(9.5), Weight::Regular), t.font((s * 0.86).max(9.5), Weight::SemiBold));
    let (line, title, step) = (s * 1.36, (s * 2.0).round(), (s * 2.95).round());
    let (mut left, mut day, mut kids) = (portion(cx), i32::MIN, Vec::new());
    let (ink, muted, accent, today, w) = (t.text, t.muted, t.accent, clock::today(), cx.room);
    for e in list {
        let on = e.day().max(today);
        let need = step + if on == day { 0.0 } else { title };
        if need > left && !kids.is_empty() {
            break;
        }
        left -= need;
        if on != day {
            day = on;
            let words = match on - today {
                0 => tr("Today").to_string(),
                1 => tr("Tomorrow").to_string(),
                _ => clock::date(&clock::system(on), "dddd, d MMMM"),
            };
            let (words, head) = (crate::gfx::text::fit(&words, &head, cx.scale, w), head.clone());
            kids.push(fixed(w, title, move |g, r| {
                g.text(&words, &head, r.x, r.y + title * 0.16, if on == today { accent } else { muted });
            }));
        }
        let live = !e.whole && e.start <= now;
        let when = match (e.whole, live) {
            (true, _) => tr("All day").to_string(),
            (_, true) => fill("Now, until {}", &[&clock_of(e.end)]),
            _ if e.end > e.start && e.end - e.start < agenda::DAY => format!("{} \u{2013} {}", clock_of(e.start), clock_of(e.end)),
            _ => clock_of(e.start),
        };
        let note = if m.on("place") && !e.place.is_empty() { format!("{when} \u{B7} {}", e.place) } else { when };
        let room = (w - 12.0).max(30.0);
        let (name, note) = (crate::gfx::text::fit(e.title(), &bold, cx.scale, room), crate::gfx::text::fit(&note, &small, cx.scale, room));
        let (bold, small) = (bold.clone(), small.clone());
        kids.push(fixed(w, step, move |g, r| {
            let top = r.cy() - line * 0.92;
            g.fill(Rect::new(r.x, top + 2.0, 3.0, line * 1.84 - 5.0), 1.5, if live { accent } else { accent.with_alpha(0.45) });
            g.text(&name, &bold, r.x + 12.0, top, ink);
            g.text(&note, &small, r.x + 12.0, top + line, if live { accent } else { muted });
        }));
    }
    column(0.0, Align::Start, kids).press(key_of(&m.id), Act::Calendar)
}

pub fn news(m: &Module, cx: &Cx) -> Node {
    let (t, s, now) = (cx.look, m.num("size"), clock::unix() as i64);
    let links = crate::headlines::links(m);
    let example = links.iter().any(|l| l == agenda::EXAMPLE).then(crate::headlines::sample);
    let mut found: Vec<_> = example.iter().chain(links.iter().filter_map(|l| cx.feeds.papers.get(l))).collect();
    if found.is_empty() {
        found.extend(cx.feeds.papers.get(""));
    }
    if found.is_empty() {
        return crate::script::note("\u{E8A1}", tr("Add a site you follow").into(), Act::Studio, m, cx);
    }
    let mut list: Vec<_> = found.iter().flat_map(|p| p.ranked(now)).collect();
    list.sort_by_key(|l| std::cmp::Reverse(l.0));
    let list: Vec<_> = list.into_iter().map(|(_, name, i)| (name, i)).collect();
    let (font, bold, small) = (t.font(s, Weight::Regular), t.font(s, Weight::SemiBold), t.font((s * 0.8).max(9.5), Weight::Regular));
    if list.is_empty() {
        let words = if found.iter().any(|p| p.known) { "Nothing new" } else if found.iter().any(|p| p.lost > 0) { "The site did not answer" } else { "Looking for headlines" };
        return text(tr(words), font, t.muted).capped(cx.scale, if cx.widget { cx.room } else { 260.0 });
    }
    if !cx.widget {
        let (_, i) = list[(now / 60) as usize % list.len().min(6)];
        let act = Act::Open(i.link.clone());
        return if cx.vertical { icon("\u{E8A1}", s + 3.0, t.text).pad(5.0, 4.0).press(key_of(&m.id), act) } else { text(&i.title, font, t.text).capped(cx.scale, m.num("width")).pad(6.0, 3.0).press(key_of(&m.id), act) };
    }
    let (w, line, mut left, mut kids) = (cx.room - 12.0, s * 1.36, portion(cx), Vec::new());
    for (n, (site, i)) in list.into_iter().take(m.num("count") as usize).enumerate() {
        let age = i.age(now);
        let note = if site.is_empty() || age.is_empty() { format!("{site}{age}") } else { format!("{site} \u{B7} {age}") };
        let tall = crate::gfx::text::measure(&i.title, &bold, cx.scale, Some(w)).1.max(line);
        let need = tall + if m.on("age") { line } else { 0.0 } + 12.0;
        if need > left && !kids.is_empty() {
            break;
        }
        left -= need;
        let mut rows = vec![text(&i.title, bold.clone(), t.text).wrapped(w)];
        if m.on("age") {
            rows.push(text(note, small.clone(), t.muted).capped(cx.scale, w));
        }
        kids.push(column(2.0, Align::Start, rows).pad(6.0, 5.0).press(key_of(&(&m.id, n)), Act::Open(i.link.clone())));
    }
    column(0.0, Align::Start, kids)
}

pub fn dates(m: &Module, cx: &Cx) -> Node {
    let (t, s, today) = (cx.look, m.num("size"), clock::today());
    let list = crate::dates::list(m.str("items"), today);
    let (font, bold) = (t.font(s, Weight::Regular), t.font(s, Weight::SemiBold));
    let Some(first) = list.first() else { return text(tr("No dates yet"), font, t.muted) };
    if !cx.widget {
        let words = vec![text(&first.name, bold, t.text).capped(cx.scale, 200.0), text(first.wait(today), font, t.muted)];
        return if cx.vertical { text((first.day - today).to_string(), t.number(s, Weight::SemiBold), t.text) } else { row(7.0, words).pad(6.0, 3.0) };
    }
    let (small, day) = (t.font((s * 0.8).max(9.5), Weight::Regular), m.on("day"));
    let step = (s * if day { 2.9 } else { 1.9 }).round();
    let fits = ((high(cx) / step) as usize).max(1);
    let (ink, muted, accent) = (t.text, t.muted, t.accent);
    let rows = list.into_iter().take(fits).map(|d| {
        let (font, bold, small) = (font.clone(), bold.clone(), small.clone());
        let wait = d.wait(today);
        let near = d.day - today < 2;
        let wide = crate::gfx::text::measure(&wait, &font, cx.scale, None).0;
        let name = crate::gfx::text::fit(&d.name, &bold, cx.scale, (cx.room - wide - 16.0).max(40.0));
        let mut date = clock::date(&clock::system(d.day), "ddd d MMMM");
        if d.years > 0 {
            date.push_str(&format!(", {}", fill(if d.years == 1 { "{} year" } else { "{} years" }, &[&d.years.to_string()])));
        }
        fixed(cx.room, step, move |g, r| {
            let line = s * 1.36;
            let top = r.cy() - if day { line * 0.92 } else { line / 2.0 };
            g.text(&name, &bold, r.x, top, ink);
            g.text(&wait, if near { &bold } else { &font }, r.right() - crate::gfx::text::measure(&wait, if near { &bold } else { &font }, g.scale, None).0, top, if near { accent } else { muted });
            if day {
                g.text(&date, &small, r.x, top + line, muted);
            }
        })
    });
    column(0.0, Align::Start, rows.collect())
}

pub fn habits(m: &Module, cx: &Cx) -> Node {
    let (t, s, today) = (cx.look, m.num("size"), clock::today());
    let names: Vec<&str> = crate::habits::names(m.str("items")).take(20).collect();
    if names.is_empty() {
        return text(tr("No habits yet"), t.font(s, Weight::Regular), t.muted);
    }
    let (d, side) = ((s * 1.25).round(), if m.on("streak") { s * 2.0 } else { 0.0 });
    let cell = d + (s * 0.36).round();
    let fits = (((cx.room - side - s * 5.0) / cell) as i32).clamp(1, 7);
    let wide = (cx.room - side - cell * fits as f32 - 8.0).max(s * 3.0);
    let (fill, off, ink, ring) = (t.gradient(45.0), t.text.with_alpha(0.12), t.accent.readable(), t.text.with_alpha(0.45));
    let mut rows = Vec::with_capacity(names.len() + 1);
    if m.on("letters") {
        let mut kids = vec![fixed(wide, 1.0, |_, _| {})];
        for ago in (0..fits).rev() {
            let letter = clock::date(&clock::system(today - ago), "ddd").chars().take(1).collect::<String>().to_uppercase();
            let (font, c) = (t.font((s * 0.78).max(9.0), if ago == 0 { Weight::Bold } else { Weight::Regular }), if ago == 0 { t.text } else { t.muted });
            kids.push(fixed(cell, s * 1.3, move |g, r| g.text_center(&letter, &font, r, c)));
        }
        kids.push(fixed(side, 1.0, |_, _| {}));
        rows.push(row(0.0, kids));
    }
    for (i, name) in names.into_iter().enumerate() {
        let days = crate::habits::days(m.str("done"), name);
        let words = crate::gfx::text::fit(name, &t.font(s, Weight::Regular), cx.scale, wide - 8.0);
        let (font, c) = (t.font(s, Weight::Regular), t.text);
        let mut kids = vec![fixed(wide, cell, move |g, r| {
            let h = crate::gfx::text::measure(&words, &font, g.scale, None).1;
            g.text(&words, &font, r.x, r.cy() - h / 2.0, c);
        })];
        for ago in (0..fits).rev() {
            let done = days.contains(&(today - ago));
            let dot = fixed(cell, cell, move |g, r| {
                let b = Rect::new(r.cx() - d / 2.0, r.cy() - d / 2.0, d, d);
                if done {
                    g.fill(b, d / 2.0, fill);
                    g.text_center("\u{E73E}", &crate::gfx::Font::new(ICONS, d * 0.55), b, ink);
                } else {
                    g.fill(b, d / 2.0, off);
                    if ago == 0 {
                        g.stroke(b, d / 2.0, 1.4, ring);
                    }
                }
            });
            kids.push(dot.press(key_of(&("habit", &m.id, i, ago)), Act::Habit(i, ago)));
        }
        if side > 0.0 {
            let n = crate::habits::streak(&days, today);
            let (font, c) = (t.number(s, Weight::SemiBold), if n > 0 { t.text } else { t.muted.fade(0.6) });
            kids.push(fixed(side, cell, move |g, r| {
                let n = n.to_string();
                let (w, h) = crate::gfx::text::measure(&n, &font, g.scale, None);
                g.text(&n, &font, r.right() - w, r.cy() - h / 2.0, c);
            }));
        }
        rows.push(row(0.0, kids));
    }
    column(2.0, Align::Start, rows)
}

pub fn busy(m: &Module, cx: &Cx) -> Option<Node> {
    let (t, s, load) = (cx.look, m.num("size"), m.str("by") == "Processor");
    let list = &cx.feeds.busy[load as usize];
    let value = |v: f32| match v {
        _ if load => format!("{:.0}%", v * 100.0),
        v if v >= 1000.0 => format!("{:.1} GB", v / 1024.0),
        v => format!("{v:.0} MB"),
    };
    let (name, number) = (t.font(s, Weight::Regular), t.number(s, Weight::SemiBold));
    if !cx.widget {
        let (app, v) = list.first()?;
        let top = text(app.clone(), name, t.muted).capped(cx.scale, if cx.vertical { cx.room - 8.0 } else { 140.0 });
        return Some(stack(cx.vertical, if cx.vertical { 1.0 } else { 6.0 }, vec![top, text(value(*v), number, t.text)]).pad(6.0, 3.0).press(key_of(&m.id), Act::Pc));
    }
    if list.is_empty() {
        return Some(text(tr("Looking\u{2026}"), name, t.muted));
    }
    let most = list[0].1.max(0.001);
    let (w, accent, track) = (cx.room, t.gradient(0.0), t.text.with_alpha(0.14));
    let rows = list.iter().take(m.num("count") as usize).map(|(app, v)| {
        let app = text(app.clone(), name.clone(), t.text).capped(cx.scale, w - s * 5.0);
        let line = Node::Split { w, left: Box::new(app), right: Box::new(text(value(*v), number.clone(), t.muted)) };
        let part = (v / most).clamp(0.0, 1.0);
        let bar = fixed(w, 4.0, move |g, r| {
            g.fill(r, 2.0, track);
            g.fill(Rect::new(r.x, r.y, (r.w * part).max(4.0), r.h), 2.0, accent);
        });
        column(4.0, Align::Start, if m.on("bars") { vec![line, bar] } else { vec![line] })
    });
    Some(column(if m.on("bars") { 9.0 } else { 5.0 }, Align::Start, rows.collect()))
}

pub fn rates(m: &Module, cx: &Cx) -> Node {
    use crate::shell::money;
    let (t, s) = (cx.look, m.num("size"));
    let (font, bold, number) = (t.font(s, Weight::Regular), t.font(s, Weight::SemiBold), t.number(s, Weight::SemiBold));
    let Some(r) = &cx.feeds.rates else { return text(tr("Waiting for the rates"), font, t.muted).capped(cx.scale, if cx.widget { cx.room } else { 200.0 }) };
    let mine = match m.str("mine").trim() {
        "" => crate::win::rates::home(),
        own => money::code(&own.to_lowercase()).unwrap_or("EUR").to_string(),
    };
    let mine = if r.of(&mine).is_some() { mine } else { "EUR".into() };
    let amount = money::amount(m.str("amount")).unwrap_or(1.0);
    let mut seen: Vec<&str> = Vec::new();
    for c in m.str("codes").split([',', ' ', '\n']).filter_map(|c| money::code(&c.to_lowercase())) {
        if c != mine && !seen.contains(&c) && r.of(c).is_some() {
            seen.push(c);
        }
    }
    let worth = |c: &str| Some(format!("{} {mine}", money::spell(amount / r.of(c)? * r.of(&mine)?)));
    if !cx.widget {
        let Some(c) = seen.get((clock::unix() / 60) as usize % seen.len().max(1)) else { return text(tr("No such currency"), font, t.muted) };
        let kids = vec![text(format!("{} {c}", money::spell(amount)), font, t.muted), text(worth(c).unwrap_or_default(), number, t.text)];
        return if cx.vertical { column(0.0, Align::Center, kids) } else { row(7.0, kids).pad(6.0, 3.0) };
    }
    if seen.is_empty() {
        return text(tr("No such currency"), font, t.muted).wrapped(cx.room);
    }
    let small = t.font((s * 0.8).max(9.5), Weight::Regular);
    let step = s * 1.36 + 8.0;
    let fits = (((portion(cx) - s * 1.4) / step) as usize).max(1);
    let mut kids: Vec<Node> = seen.into_iter().take(fits).filter_map(|c| {
        let left = row(6.0, vec![text(money::spell(amount), font.clone(), t.muted), text(c, bold.clone(), t.text)]);
        Some(Node::Split { w: cx.room, left: Box::new(left), right: Box::new(text(worth(c)?, number.clone(), t.text)) })
    }).collect();
    let day = clock::parse_date(&r.day).map_or(String::new(), |d| clock::date(&clock::system(d), "d MMMM"));
    kids.push(text(fill("Rates of {}", &[&day]), small, t.muted).capped(cx.scale, cx.room));
    column(8.0, Align::Start, kids)
}

pub fn games(m: &Module, cx: &Cx) -> Node {
    let (t, s, names, gap) = (cx.look, m.num("size"), m.on("names"), 12.0);
    let example = m.on("example").then(crate::win::games::sample);
    let list = example.as_ref().unwrap_or(&cx.feeds.games);
    if list.is_empty() {
        return crate::script::note("\u{E7FC}", tr("No Steam games found on this PC").into(), Act::None, m, cx);
    }
    let n = (m.num("count") as usize).clamp(1, list.len());
    let foot = if names { s * 1.36 + 7.0 } else { 0.0 };
    let w = ((cx.room - gap * (n - 1) as f32) / n as f32).min((portion(cx) - foot) / 1.5).max(24.0).floor();
    let h = (w * 1.5).floor();
    let round = m.num("round").min(w / 2.0);
    let (font, blank, muted) = (t.font(s, Weight::Regular), t.text.with_alpha(0.1), t.muted);
    let one = |g: &crate::win::games::Game| {
        let img = cx.feeds.picture(&g.cover, ((w * cx.scale).ceil() as u32, (h * cx.scale).ceil() as u32));
        let face = fixed(w, h, move |c, r| match &img {
            Some(i) => c.image(i, r, round, 1.0, true),
            None => {
                c.fill(r, round, blank);
                c.text_center("\u{E7FC}", &crate::gfx::Font::new(ICONS, w * 0.34), r, muted);
            }
        });
        let name = names.then(|| text(&g.name, font.clone(), t.text).capped(cx.scale, w));
        column(6.0, Align::Center, std::iter::once(face).chain(name).collect()).press(key_of(&(&m.id, g.id)), Act::Open(g.link()))
    };
    row(gap, list.iter().take(n).map(one).collect())
}

pub fn watched(m: &Module, cx: &Cx) -> Option<Node> {
    let (t, s, list) = (cx.look, m.num("size"), &cx.feeds.watched);
    let (font, names, page) = (t.font(s, Weight::Regular), m.on("names"), Act::Settings(if list.first().is_some_and(|u| u.camera) { "privacy-webcam" } else { "privacy-microphone" }));
    if list.is_empty() && m.on("hide") && !cx.widget {
        return None;
    }
    let mark = |glyph: &'static str| {
        let (accent, ink) = (t.gradient(45.0), t.accent.readable());
        fixed(s * 1.7, s * 1.7, move |g, r| {
            g.fill(r, r.h / 2.0, accent);
            g.text_center(glyph, &crate::gfx::Font::new(ICONS, s * 0.92), r, ink);
        })
    };
    let kinds: Vec<&'static str> = ["\u{E722}", "\u{E720}"].into_iter().filter(|k| list.iter().any(|u| u.glyph() == *k)).collect();
    if !cx.widget {
        let mut kids: Vec<Node> = if kinds.is_empty() { vec![icon("\u{E722}", s + 1.0, t.muted)] } else { kinds.into_iter().map(mark).collect() };
        if let Some(u) = list.first().filter(|_| names && !cx.vertical) {
            kids.push(text(u.app.clone(), font, t.text).capped(cx.scale, 140.0));
        }
        return Some(stack(cx.vertical, 6.0, kids).pad(6.0, 3.0).press(key_of(&m.id), page));
    }
    if list.is_empty() {
        return Some(crate::script::note("\u{E722}", tr("Nothing is watching or listening").into(), page, m, cx));
    }
    let rows = kinds.into_iter().map(|k| {
        let apps: Vec<&str> = list.iter().filter(|u| u.glyph() == k).map(|u| u.app.as_str()).collect();
        let words = if names { apps.join(", ") } else { tr(if k == "\u{E722}" { "Camera is on" } else { "Microphone is on" }).to_string() };
        row(10.0, vec![mark(k), text(words, font.clone(), t.text).capped(cx.scale, (cx.room - s * 1.7 - 14.0).max(30.0))])
    });
    Some(column(8.0, Align::Start, rows.collect()).press(key_of(&m.id), page))
}

pub fn devices(m: &Module, cx: &Cx) -> Option<Node> {
    let (t, s, list) = (cx.look, m.num("size"), &cx.feeds.devices);
    let (font, number) = (t.font(s, Weight::Regular), t.number(s, Weight::SemiBold));
    let ink = |level: u32| if level <= 15 { t.accent } else { t.text };
    if !cx.widget {
        let kids: Vec<Node> = list.iter().take(4).map(|d| stack(cx.vertical, if cx.vertical { 1.0 } else { 5.0 }, vec![icon(d.glyph(), s + 1.0, t.text), text(format!("{}%", d.level), number.clone(), ink(d.level))])).collect();
        return (!kids.is_empty()).then(|| stack(cx.vertical, 10.0, kids).pad(6.0, 4.0).press(key_of(&m.id), Act::Settings("bluetooth")));
    }
    if list.is_empty() {
        return Some(crate::script::note("\u{E702}", tr("No Bluetooth battery to show").into(), Act::Settings("bluetooth"), m, cx));
    }
    let (w, bars, accent, track) = (cx.room, m.on("bars"), t.gradient(0.0), t.text.with_alpha(0.14));
    let fits = ((high(cx) / (s * if bars { 2.35 } else { 1.8 })) as usize).max(1);
    let rows = list.iter().take(fits).map(|d| {
        let name = row(9.0, vec![icon(d.glyph(), s + 1.0, t.muted), text(d.name.clone(), font.clone(), t.text).capped(cx.scale, (w - s * 5.5).max(30.0))]);
        let line = Node::Split { w, left: Box::new(name), right: Box::new(text(format!("{}%", d.level), number.clone(), ink(d.level))) };
        let part = d.level as f32 / 100.0;
        let bar = fixed(w, 4.0, move |g, r| {
            g.fill(r, 2.0, track);
            g.fill(Rect::new(r.x, r.y, (r.w * part).max(4.0), r.h), 2.0, accent);
        });
        column(4.0, Align::Start, if bars { vec![line, bar] } else { vec![line] })
    });
    Some(column(if bars { 9.0 } else { 5.0 }, Align::Start, rows.collect()).press(key_of(&m.id), Act::Settings("bluetooth")))
}

pub fn rings(m: &Module, cx: &Cx) -> Option<Node> {
    let all: Vec<Gauge> = ["first", "second", "third", "fourth"].iter().filter_map(|k| gauge(m.str(k), cx)).collect();
    if all.is_empty() {
        return None;
    }
    let t = cx.look.clone();
    if !cx.widget {
        let d = (cx.surface.thickness - 10.0).clamp(18.0, 60.0);
        let kids = all.into_iter().map(|a| {
            let t = t.clone();
            fixed(d, d, move |g, r| dial(g, r, &a, &t))
        });
        return Some(stack(cx.vertical, 7.0, kids.collect()).pad(5.0, 4.0).press(key_of(&m.id), Act::Pc));
    }
    let n = all.len();
    let words = m.on("words");
    let foot = if words { t.size * 2.9 + 6.0 } else { 0.0 };
    let d = m.num("size").min(cx.room / n as f32 - 10.0).max(24.0);
    let k = cx.scale;
    Some(spread(cx.room, d + foot, n, move |g, i, r| {
        let a = &all[i];
        dial(g, Rect::new(r.cx() - d / 2.0, r.y, d, d), a, &t);
        if words {
            let line = |y: f32, h: f32| Rect::new(r.x, r.y + d + y, r.w, h);
            let (big, small) = (t.number(t.size + 1.5, Weight::Bold), t.font((t.size - 1.5).max(10.0), Weight::Regular));
            let name = crate::gfx::text::fit(tr(a.name), &small, k, r.w - 4.0);
            g.text_center(&a.value, &big, line(7.0, t.size * 1.45), t.text);
            g.text_center(&name, &small, line(6.0 + t.size * 1.45, t.size * 1.4), t.muted);
        }
    }))
}

fn level(what: Slide, glyph: &'static str, v: f32, (w, h): (f32, f32), quiet: bool, cx: &Cx) -> Node {
    let t = cx.look.clone();
    let round = (h / 2.0).min(t.radius * 0.7);
    let ink = if t.accent == t.text { t.text.readable() } else { t.accent.readable() };
    let bar = fixed(w, h, move |g, r| {
        let done = if quiet { 0.0 } else { r.w * v.clamp(0.0, 1.0) };
        let words = |g: &mut Canvas, c: Color| {
            let i = h * 0.38;
            g.text_center(glyph, &crate::gfx::Font::new(ICONS, i), Rect::new(r.x + h * 0.14, r.y, h * 0.7, r.h), c);
            let f = t.number(t.size + 1.0, Weight::SemiBold);
            let s = percent(v);
            let (tw, th) = crate::gfx::text::measure(&s, &f, g.scale, None);
            g.text(&s, &f, r.right() - tw - h * 0.3, r.cy() - th / 2.0, c);
        };
        g.fill(r, round, t.text.with_alpha(0.2));
        g.clipped(Rect::new(r.x + done, r.y, r.w - done, r.h), |g| words(g, t.text));
        if done > 0.5 {
            g.clipped(Rect::new(r.x, r.y, done, r.h), |g| {
                g.fill(r, round, t.gradient(0.0));
                words(g, ink);
            });
        }
    });
    Node::Press { act: Act::Slide(what), alt: if what == Slide::Volume { Act::Mute(0.05) } else { Act::None }, key: key_of(&("level", what)), plain: true, kid: Box::new(bar) }
}

pub fn levels(m: &Module, cx: &Cx) -> Node {
    let (show, f, size) = (m.str("show"), cx.feeds, (cx.room, m.num("size")));
    let mut kids = Vec::new();
    if show != "Brightness" {
        kids.push(level(Slide::Volume, if f.volume.muted { "\u{E74F}" } else { "\u{E995}" }, f.volume.level, size, f.volume.muted, cx));
    }
    if show != "Volume" {
        match f.brightness.1.or(cx.preview.then_some(0.7)) {
            Some(b) => kids.push(level(Slide::Brightness, "\u{E706}", b, size, false, cx)),
            None if show == "Brightness" => kids.push(text(tr("This screen sets its own brightness"), cx.look.font(cx.look.size, Weight::Regular), cx.look.muted).wrapped(cx.room)),
            None => {}
        }
    }
    column(m.num("gap"), Align::Center, kids)
}

pub fn search(m: &Module, cx: &Cx) -> Node {
    let t = cx.look.clone();
    let (w, h) = if cx.widget { (cx.room, high(cx)) } else { (m.num("width"), (cx.surface.thickness - 10.0).max(20.0)) };
    if cx.vertical && !cx.widget {
        return icon("\u{E721}", t.size + 2.0, t.text).pad(6.0, 6.0).press(key_of(&m.id), Act::Launcher);
    }
    let words = m.str("text");
    let (words, inside) = (if words == "Search" { tr("Search") } else { words }.to_string(), cx.widget);
    let key = key_of(&m.id);
    let lit = cx.anim.get(key).clamp(0.0, 1.0);
    let bar = fixed(w, h, move |g, r| {
        let f = t.font(if inside { t.size + 1.5 } else { t.size }, Weight::Regular);
        let th = crate::gfx::text::measure("Ag", &f, g.scale, None).1;
        if inside {
            let d = r.h.min(40.0);
            let b = Rect::new(r.right() - d, r.cy() - d / 2.0, d, d);
            g.text(&words, &f, r.x + 6.0, r.cy() - th / 2.0, t.text.fade(0.78));
            g.fill(b, d / 2.0, t.text.with_alpha(0.16 + 0.16 * lit));
            g.text_center("\u{E721}", &crate::gfx::Font::new(ICONS, d * 0.42), b, t.text);
        } else {
            g.fill(r, r.h / 2.0, t.text.with_alpha(0.09 + 0.07 * lit));
            g.text_center("\u{E721}", &crate::gfx::Font::new(ICONS, t.size), Rect::new(r.x + 6.0, r.y, r.h, r.h), t.text);
            g.text(&words, &f, r.x + r.h + 8.0, r.cy() - th / 2.0, t.muted);
        }
    });
    Node::Press { act: Act::Launcher, alt: Act::None, key, plain: true, kid: Box::new(bar) }
}

pub fn time_of(minute: u32, hours24: bool) -> String {
    let (h, m) = (minute / 60 % 24, minute % 60);
    if hours24 { format!("{h:02}:{m:02}") } else { format!("{}:{m:02} {}", (h + 11) % 12 + 1, if h < 12 { "AM" } else { "PM" }) }
}

fn known<'a>(city: &str, cx: &Cx<'a>) -> Option<&'a Weather> {
    let all = &cx.feeds.weather;
    if city.is_empty() { all.get("").or_else(|| all.values().next()) } else { all.get(city) }
}

pub fn sun(m: &Module, cx: &Cx) -> Node {
    let t = cx.look.clone();
    let quiet = |s: &str| text(s, t.font(t.size, Weight::Regular), t.muted).wrapped(cx.room);
    let Some(w) = known(m.str("city").trim(), cx) else {
        return quiet(if m.str("city").trim().is_empty() && cx.feeds.weather.is_empty() { tr("Set a city") } else { tr("Waiting for the sky") });
    };
    let Some((rise, set)) = w.sun else { return quiet(tr("The sun stays where it is today")) };
    let now = if cx.preview { 16 * 60 + 10 } else { clock::minute_at(w.shift) };
    let day = (rise..set).contains(&now);
    let (first, second) = if day { (("Sunset", set), ("Sunrise", rise)) } else { (("Sunrise", rise), ("Sunset", set)) };
    let hours24 = m.on("hours24");
    let small = |s: String| text(s, t.font((t.size - 1.0).max(10.0), Weight::SemiBold), t.text.fade(0.85));
    let big = (cx.room * 0.24).clamp(18.0, 54.0) * if hours24 { 1.0 } else { 0.8 };
    let top = column(-2.0, Align::Start, vec![small(tr(first.0).into()), text(time_of(first.1, hours24), t.number(big, Weight::Bold), t.text)]);
    let foot = small(format!("{} {}", tr(second.0), time_of(second.1, hours24)));
    let k = cx.scale;
    let alone = cx.surface.modules.iter().filter(|m| m.enabled).count() < 2;
    let rest = (high(cx) - top.size(k).1 - foot.size(k).1 - 10.0).clamp(20.0, if alone { 160.0 } else { 64.0 });
    let curve = fixed(cx.room, rest, move |g, r| {
        let (noon, half) = ((rise + set) as f32 / 2.0, (set - rise) as f32 / 2.0);
        let up = |v: f32| ((v - noon) / 1440.0 * TAU).cos();
        let level = up(noon + half);
        let at = |v: f32| (r.x + 4.0 + (r.w - 8.0) * v / 1440.0, r.cy() - up(v) * (r.h / 2.0 - 5.0));
        let horizon = r.cy() - level * (r.h / 2.0 - 5.0);
        let pts: Vec<_> = (0..=64).map(|i| at(i as f32 * 22.5)).collect();
        g.fill(Rect::new(r.x, horizon - 0.5, r.w, 1.0), 0.0, t.text.with_alpha(0.22));
        g.clipped(Rect::new(r.x, horizon, r.w, r.bottom() - horizon + 2.0), |g| g.curve(&pts, 2.0, t.text.with_alpha(0.35)));
        g.clipped(Rect::new(r.x, r.y - 2.0, r.w, horizon - r.y + 2.0), |g| g.curve(&pts, 2.4, t.gradient(0.0)));
        let (x, y) = at(now as f32);
        g.fill(Rect::new(x - 8.0, y - 8.0, 16.0, 16.0), 8.0, t.text.with_alpha(0.22));
        g.fill(Rect::new(x - 4.5, y - 4.5, 9.0, 9.0), 4.5, t.text);
    });
    column(5.0, Align::Start, vec![top, curve, foot])
}

pub fn hours(m: &Module, cx: &Cx, w: &Weather) -> Node {
    let t = cx.look.clone();
    let (tinted, bright, f) = (m.str("tone") == "Colour", t.text.luma() < 0.4, m.str("units") == "Fahrenheit");
    let show = move |c: f32| format!("{:.0}\u{B0}", if f { c * 1.8 + 32.0 } else { c });
    let (now, place, words, today) = (show(w.celsius), if m.on("place") { w.place.clone() } else { tr("Weather").into() }, tr(w.text()), w.today);
    let (code, list) = ((w.code, w.day), w.coming(clock::unix() as i64).iter().filter(|h| h.hour % 3 == 0).take(6).cloned().collect::<Vec<_>>());
    let (wide, tall) = (cx.room, high(cx));
    let paint = move |g: &mut Canvas, r: Rect, sky: (u32, bool), c: Color| if tinted { crate::modules::painted_sky(g, r, sky, bright) } else { crate::modules::sky(g, r, sky, c) };
    fixed(wide, tall, move |g, r| {
        let k = (tall / 128.0).clamp(0.8, 1.7);
        g.text(&place, &t.font(13.0 * k, Weight::SemiBold), r.x, r.y - 3.0 * k, t.text);
        let big = t.number(42.0 * k, Weight::Bold);
        let (w, h) = g.text(&now, &big, r.x - k, r.y + 9.0 * k, t.text);
        let x = r.x + w + 14.0 * k;
        let low = r.y + 9.0 * k + h * 0.8;
        g.text(words, &t.font(12.5 * k, Weight::SemiBold), x, low - 35.0 * k, t.text);
        if let Some((up, down)) = today {
            g.text(&fill("High {}  Low {}", &[&show(up), &show(down)]), &t.font(11.0 * k, Weight::Regular), x, low - 18.0 * k, t.muted);
        }
        let i = 42.0 * k;
        paint(g, Rect::new(r.right() - i - 2.0, r.y + 6.0 * k, i, i), code, t.text);
        let y = r.y + 70.0 * k;
        g.fill(Rect::new(r.x, y, r.w, 1.0), 0.0, t.text.with_alpha(0.2));
        let step = r.w / list.len().max(1) as f32;
        for (n, a) in list.iter().enumerate() {
            let line = |dy: f32, h: f32| Rect::new(r.x + step * n as f32, y + dy * k, step, h * k);
            g.text_center(&format!("{:02}:00", a.hour), &t.number(10.0 * k, Weight::Regular), line(7.0, 13.0), t.muted);
            let s = 15.0 * k;
            paint(g, Rect::new(line(0.0, 0.0).cx() - s / 2.0, y + 22.0 * k, s, s), (a.code, a.day), t.text);
            g.text_center(&show(a.celsius), &t.number(11.5 * k, Weight::Bold), line(41.0, 15.0), t.text);
        }
    })
}

pub fn clocks(m: &Module, cx: &Cx) -> Node {
    let t = cx.look.clone();
    let here = clock::now();
    let list: Vec<_> = ["first", "second", "third"].iter().map(|k| m.str(k)).filter_map(|c| Some((c.to_string(), clock::there(c)?))).collect();
    let n = list.len();
    if n == 0 {
        return text(tr("Choose a city"), t.font(t.size, Weight::Regular), t.muted);
    }
    let foot = t.size * 2.8 + 6.0;
    let d = (cx.room / n as f32 - 14.0).min(high(cx) - foot).clamp(30.0, 220.0);
    let k = cx.scale;
    spread(cx.room, d + foot, n, move |g, i, r| {
        let (city, now) = &list[i];
        let (cx, cy, half) = (r.cx(), r.y + d / 2.0, d / 2.0);
        let day = (7..19).contains(&now.wHour);
        let (face, ink) = if day { (t.text, t.text.readable()) } else { (t.surface.mix(Color::BLACK, 0.35).with_alpha(0.62), t.text) };
        g.fill(Rect::new(cx - half, cy - half, d, d), half, face);
        let ray = |a: f32, to: f32| {
            let (s, c) = (a * TAU).sin_cos();
            (cx + s * to, cy - c * to)
        };
        let f = t.number((d * 0.115).max(7.0), Weight::SemiBold);
        for h in 1..=12 {
            let (x, y) = ray(h as f32 / 12.0, half * 0.8);
            if d >= 64.0 {
                g.text_center(&h.to_string(), &f, Rect::new(x - 10.0, y - 10.0, 20.0, 20.0), ink.fade(if h % 3 == 0 { 1.0 } else { 0.72 }));
            } else {
                g.fill(Rect::new(x - 0.9, y - 0.9, 1.8, 1.8), 0.9, ink);
            }
        }
        let (h, mi) = (now.wHour as f32, now.wMinute as f32);
        g.polyline(&[(cx, cy), ray((h % 12.0 + mi / 60.0) / 12.0, half * 0.42)], false, (d / 28.0).max(1.8), ink);
        g.polyline(&[(cx, cy), ray(mi / 60.0, half * 0.66)], false, (d / 40.0).max(1.4), ink);
        g.fill(Rect::new(cx - d * 0.035, cy - d * 0.035, d * 0.07, d * 0.07), d * 0.035, ink);
        let at = |s: &windows::Win32::Foundation::SYSTEMTIME| clock::days(s.wYear as i32, s.wMonth as i32, s.wDay as i32) * 1440 + s.wHour as i32 * 60 + s.wMinute as i32;
        let apart = ((at(now) - at(&here)) as f32 / 15.0).round() as i32 * 15;
        let (sign, h, m) = (if apart < 0 { "\u{2212}" } else { "+" }, apart.abs() / 60, apart.abs() % 60);
        let apart = match (h, m) {
            (0, 0) => tr("Same time").into(),
            (h, 0) => format!("{sign}{h} h"),
            (h, m) => format!("{sign}{h}:{m:02} h"),
        };
        let turned = clock::days(now.wYear as i32, now.wMonth as i32, now.wDay as i32) - clock::days(here.wYear as i32, here.wMonth as i32, here.wDay as i32);
        let line = match turned {
            1 => format!("{}, {apart}", tr("Tomorrow")),
            -1 => format!("{}, {apart}", tr("Yesterday")),
            _ => apart,
        };
        let row = |y: f32, h: f32| Rect::new(r.x, r.y + d + y, r.w, h);
        let small = t.font((t.size - 1.5).max(10.0), Weight::Regular);
        g.text_center(city, &t.font(t.size + 0.5, Weight::Bold), row(7.0, t.size * 1.4), t.text);
        g.text_center(&crate::gfx::text::fit(&line, &small, k, r.w), &small, row(6.0 + t.size * 1.4, t.size * 1.4), t.muted);
    })
}

pub fn day(cx: &Cx, sunday: bool) -> Node {
    let t = cx.look.clone();
    let (w, h, today) = (cx.room, high(cx), clock::today());
    fixed(w, h, move |g, r| {
        let k = (h / 128.0).clamp(0.8, 2.0);
        let now = clock::system(today);
        let left = (r.w * 0.4).min(130.0 * k);
        let big = t.number(58.0 * k, Weight::Bold);
        g.text(&clock::date(&now, "dddd"), &t.font(13.5 * k, Weight::SemiBold), r.x, r.y + 2.0 * k, t.text);
        g.text(&now.wDay.to_string(), &big, r.x - 2.0 * k, r.y + 18.0 * k, t.gradient(45.0));
        g.text(&clock::date(&now, "MMMM"), &t.font(13.0 * k, Weight::SemiBold), r.x, r.y + 95.0 * k, t.text.fade(0.85));
        let (y, mo, _) = clock::civil(today);
        let first = clock::days(y, mo, 1);
        let next = if mo == 12 { clock::days(y + 1, 1, 1) } else { clock::days(y, mo + 1, 1) };
        let lead = (clock::weekday(first) - if sunday { 0 } else { 1 }).rem_euclid(7);
        let weeks = (lead + next - first + 6) / 7;
        let (wide, tall) = ((r.w - left) / 7.0, r.h / (weeks + 1) as f32);
        let fs = (wide.min(tall) * 0.56).clamp(9.0, 22.0);
        let rest = |i: i32| if sunday { i % 6 == 0 } else { i > 4 };
        let at = |i: i32, row: i32| Rect::new(r.x + left + wide * i as f32, r.y + tall * row as f32, wide, tall);
        for i in 0..7 {
            let name: String = clock::date(&clock::system(first - lead + i), "ddd").chars().take(1).collect();
            g.text_center(&name, &t.font(fs - 1.0, Weight::SemiBold), at(i, 0), t.muted);
        }
        for d in 0..next - first {
            let (i, b) = ((lead + d) % 7, at((lead + d) % 7, 1 + (lead + d) / 7));
            let on = first + d == today;
            if on {
                let s = tall.min(wide) + 1.0;
                g.fill(Rect::new(b.cx() - s / 2.0, b.cy() - s / 2.0, s, s), (t.radius * 0.5).min(s / 2.0), t.gradient(45.0));
            }
            let ink = if on { t.accent.readable() } else { t.text.fade(if rest(i) { 0.6 } else { 1.0 }) };
            g.text_center(&(d + 1).to_string(), &t.number(fs, Weight::SemiBold), b, ink);
        }
    })
}

pub fn song(m: &Module, cx: &Cx, track: &Track, idle: bool) -> Node {
    let t = cx.look;
    let side = high(cx).min(cx.room * 0.45);
    let wide = cx.room - side - 16.0;
    let round = (t.radius * 0.62).min(side / 2.0);
    let cover = cx.feeds.cover.clone().filter(|_| m.on("art"));
    let (blank, dim) = (t.text.with_alpha(0.12), t.text.with_alpha(0.5));
    let picture = fixed(side, side, move |g, r| match &cover {
        Some(i) => g.image(i, r, round, 1.0, true),
        None => {
            g.fill(r, round, blank);
            g.text_center("\u{E8D6}", &crate::gfx::Font::new(ICONS, side * 0.28), r, dim);
        }
    });
    let artist = if track.artist.is_empty() { " " } else { &track.artist };
    let words = column(0.0, Align::Start, vec![
        text(&track.title, t.font(t.size + 2.0, Weight::Bold), t.text).capped(cx.scale, wide),
        text(artist, t.font(t.size - 0.5, Weight::Regular), t.muted).capped(cx.scale, wide),
    ]);
    let stamp = |s: f32| format!("{}:{:02}", s as u32 / 60, s as u32 % 60);
    let length = track.span.length;
    let (from, to) = if length > 0.0 { (stamp(track.at()), stamp(length)) } else { (" ".into(), " ".into()) };
    let small = t.number((t.size - 2.5).max(9.0), Weight::SemiBold);
    let (done, back, fill) = (track.progress(), t.text.with_alpha(0.24), t.gradient(0.0));
    let bar = fixed(wide, 4.0, move |g, r| {
        g.fill(r, 2.0, back);
        if done > 0.0 {
            g.fill(Rect::new(r.x, r.y, (r.w * done).max(4.0), r.h), 2.0, fill);
        }
    });
    let times = Node::Split { w: wide, left: Box::new(text(from, small.clone(), t.muted)), right: Box::new(text(to, small, t.muted)) };
    let mut rows = vec![words, column(4.0, Align::Start, vec![bar, times])];
    if m.on("controls") {
        let ink = if idle { t.text.fade(0.5) } else { t.text };
        let glyph = if track.playing { "\u{F8AE}" } else { "\u{F5B0}" };
        let (disc, mark, d) = (if idle { t.accent.fade(0.5) } else { t.accent }, t.accent.readable(), 34.0);
        let play = fixed(d, d, move |g, r| {
            g.fill(r, d / 2.0, disc);
            g.text_center(glyph, &crate::gfx::Font::new(ICONS, 14.0), r, mark);
        });
        let skip = |g: &str, act: Act, name: &str| icon(g, 14.0, ink).pad(9.0, 8.0).press(key_of(&(name, &m.id)), act);
        let list = row(10.0, vec![skip("\u{F8AC}", Act::Previous, "prev"), play.press(key_of(&("play", &m.id)), Act::PlayPause), skip("\u{F8AD}", Act::Next, "next")]);
        let lead = ((wide - list.size(cx.scale).0) / 2.0).max(0.0);
        rows.push(list.pad(lead, 0.0));
    }
    let used: f32 = rows.iter().map(|n| n.size(cx.scale).1).sum();
    let gap = ((side - used) / (rows.len() - 1) as f32).clamp(2.0, 26.0);
    row(16.0, vec![picture, column(gap, Align::Start, rows)])
}

pub fn speeds(cx: &Cx) -> Node {
    let (t, f) = (cx.look, cx.feeds);
    let s = if cx.vertical && !cx.widget { 9.5 } else { t.size };
    let one = |glyph: &str, v: f32| {
        let value = text(crate::modules::rate(v), t.number(s, Weight::SemiBold), t.text);
        let value = if cx.vertical && !cx.widget { value } else { Node::Split { w: s * 4.7, left: Box::new(value), right: Box::new(fixed(0.0, 1.0, |_, _| {})) } };
        stack(cx.vertical && !cx.widget, 3.0, vec![icon(glyph, s * 0.82, t.muted), value])
    };
    stack(cx.vertical && !cx.widget, 8.0, vec![one("\u{E74B}", f.down.now), one("\u{E74A}", f.up.now)]).pad(6.0, 3.0)
}

pub fn blocks(h: f32, t: &Look) -> Node {
    const ROWS: [&str; 8] = ["###.....", "###.....", "###.....", "###.....", "###.....", "########", "########", "########"];
    let (cell, a, b) = (h / 8.0, t.accent, t.accent_end);
    fixed(h, h, move |g, r| {
        for (y, line) in ROWS.iter().enumerate() {
            for (x, _) in line.char_indices().filter(|c| c.1 == '#') {
                let box_ = Rect::new(r.x + cell * x as f32, r.y + cell * y as f32, cell, cell).inset(cell * 0.09);
                g.fill(box_, 0.0, a.mix(b, (x + y) as f32 / 14.0));
            }
        }
    })
}
