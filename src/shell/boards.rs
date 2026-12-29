use crate::lang::{fill, tr};
use crate::board::time_of;
use crate::feeds::Feeds;
use crate::gfx::text::Weight;
use crate::gfx::{Canvas, Font, Paint};
use crate::model::{Align, Rect};
use crate::modules::{heat, note, painted_sky, rate};
use crate::view::*;
use crate::win::{clock, weather::Weather};

pub const WIDE: f32 = 316.0;

fn line(l: &Look) -> Node {
    let c = l.text.with_alpha(0.12);
    fixed(WIDE, 1.0, move |g, r| g.fill(r, 0.0, c))
}

pub fn weather(l: &Look, w: Option<&Weather>, fahrenheit: bool, hours24: bool, k: f32) -> Node {
    let Some(w) = w else { return text(tr("Waiting for the weather"), l.font(l.size, Weight::Regular), l.muted).pad(16.0, 14.0) };
    let show = move |c: f32| format!("{:.0}\u{B0}", if fahrenheit { c * 1.8 + 32.0 } else { c });
    let bright = l.text.luma() < 0.4;
    let (small, muted, ink) = (l.font(l.size - 1.0, Weight::Regular), l.muted, l.text);
    let mut words = vec![text(&w.place, l.font(l.size + 2.0, Weight::SemiBold), ink).capped(k, WIDE - 150.0), text(tr(w.text()), l.font(l.size, Weight::Regular), muted)];
    if let Some((high, low)) = w.today {
        words.push(text(fill("High {}  Low {}", &[&show(high), &show(low)]), small.clone(), muted));
    }
    if let Some((what, hour)) = w.soon(clock::unix() as i64) {
        words.push(text(fill("{} from around {}", &[tr(what), &time_of(hour * 60, hours24)]), small.clone(), l.accent));
    }
    let now = (w.code, w.day);
    let face = fixed(46.0, 46.0, move |g, r| painted_sky(g, r, now, bright));
    let right = row(12.0, vec![face, text(show(w.celsius), l.number(40.0, Weight::Light), ink)]);
    let mut rows = vec![Node::Split { w: WIDE, left: Box::new(column(1.0, Align::Start, words)), right: Box::new(right) }];

    let hours: Vec<_> = w.coming(clock::unix() as i64).iter().take(6).cloned().collect();
    if !hours.is_empty() {
        let (one, two) = (l.number(l.size - 2.0, Weight::Regular), l.number(l.size, Weight::SemiBold));
        rows.push(line(l));
        rows.push(fixed(WIDE, 70.0, move |g, r| {
            let step = r.w / hours.len() as f32;
            for (i, h) in hours.iter().enumerate() {
                let at = |y: f32, tall: f32| Rect::new(r.x + step * i as f32, r.y + y, step, tall);
                let name = if hours24 { format!("{:02}:00", h.hour) } else { format!("{} {}", (h.hour + 11) % 12 + 1, if h.hour < 12 { "AM" } else { "PM" }) };
                g.text_center(&name, &one, at(0.0, 16.0), muted);
                painted_sky(g, Rect::new(at(0.0, 0.0).cx() - 11.0, r.y + 22.0, 22.0, 22.0), (h.code, h.day), bright);
                g.text_center(&show(h.celsius), &two, at(50.0, 20.0), ink);
            }
        }));
    }

    if !w.ahead.is_empty() {
        let least = w.ahead.iter().map(|d| d.low).fold(f32::MAX, f32::min);
        let most = w.ahead.iter().map(|d| d.high).fold(f32::MIN, f32::max).max(least + 1.0);
        let days = w.ahead.clone();
        let (name, number) = (l.font(l.size, Weight::Regular), l.number(l.size, Weight::SemiBold));
        let (track, warm) = (l.text.with_alpha(0.12), Paint::Linear(l.accent, l.accent_end, 0.0));
        rows.push(line(l));
        rows.push(fixed(WIDE, days.len() as f32 * 27.0, move |g, r| {
            for (i, d) in days.iter().enumerate() {
                let y = r.y + i as f32 * 27.0;
                let mid = |g: &mut Canvas, s: &str, f: &Font, x: f32, c, end: bool| {
                    let (tw, th) = crate::gfx::text::measure(s, f, g.scale, None);
                    g.text(s, f, if end { x - tw } else { x }, y + 13.5 - th / 2.0, c);
                };
                mid(g, &d.name(), &name, r.x, ink, false);
                painted_sky(g, Rect::new(r.x + 54.0, y + 3.5, 20.0, 20.0), (d.code, true), bright);
                mid(g, &show(d.low), &number, r.x + 124.0, muted, true);
                mid(g, &show(d.high), &number, r.right(), ink, true);
                let bar = Rect::new(r.x + 138.0, y + 11.5, r.w - 138.0 - 44.0, 4.0);
                g.fill(bar, 2.0, track);
                let at = |v: f32| bar.w * (v - least) / (most - least);
                g.fill(Rect::new(bar.x + at(d.low), bar.y, (at(d.high) - at(d.low)).max(4.0), 4.0), 2.0, warm);
            }
        }));
    }

    if let Some(a) = w.air {
        let wind = if fahrenheit { format!("{:.0} mph", a.wind * 0.6214) } else { format!("{:.0} km/h", a.wind) };
        let mut facts = vec![(tr("Feels like"), show(a.feels)), (tr("Wind"), wind), (tr("Humidity"), format!("{}%", a.damp))];
        facts.extend(a.rain.map(|r| (tr("Rain"), format!("{r}%"))));
        let (one, two) = (small.clone(), l.number(l.size, Weight::SemiBold));
        rows.push(line(l));
        rows.push(fixed(WIDE, 40.0, move |g, r| {
            let step = r.w / facts.len() as f32;
            for (i, (name, value)) in facts.iter().enumerate() {
                let x = r.x + step * i as f32;
                g.text_center(name, &one, Rect::new(x, r.y, step, 18.0), muted);
                g.text_center(value, &two, Rect::new(x, r.y + 20.0, step, 20.0), ink);
            }
        }));
    }

    if let Some((up, down)) = w.sun {
        let one = |name: &str, at: u32| row(7.0, vec![text(name, small.clone(), muted), text(time_of(at, hours24), l.number(l.size, Weight::SemiBold), ink)]);
        rows.push(line(l));
        rows.push(Node::Split { w: WIDE, left: Box::new(one(tr("Sunrise"), up)), right: Box::new(one(tr("Sunset"), down)) });
    }
    column(12.0, Align::Start, rows).pad(18.0, 16.0)
}

pub fn song(l: &Look, feeds: &Feeds, k: f32) -> Node {
    let side = 236.0;
    let (cover, blank, dim) = (feeds.cover.clone(), l.text.with_alpha(0.1), l.text.with_alpha(0.45));
    let round = l.radius.min(16.0);
    let picture = fixed(side, side, move |g, r| match &cover {
        Some(i) => g.image(i, r, round, 1.0, true),
        None => {
            g.fill(r, round, blank);
            note(g, Rect::new(r.cx() - 26.0, r.cy() - 31.0, 52.0, 62.0), dim);
        }
    });
    let Some(t) = &feeds.media else {
        return column(14.0, Align::Center, vec![picture, text(tr("Nothing is playing"), l.font(l.size, Weight::Regular), l.muted)]).pad(16.0, 16.0);
    };
    let words = column(2.0, Align::Center, vec![
        text(&t.title, l.font(l.size + 2.5, Weight::SemiBold), l.text).capped(k, side),
        text(if t.artist.is_empty() { " " } else { &t.artist }, l.font(l.size, Weight::Regular), l.muted).capped(k, side),
    ]);
    let mut rows = vec![picture, words];
    if t.span.length > 0.0 {
        let stamp = |s: f32| format!("{}:{:02}", s as u32 / 60, s as u32 % 60);
        let small = l.number(l.size - 2.0, Weight::Regular);
        let (at, length) = (t.at(), t.span.length);
        rows.push(column(0.0, Align::Center, vec![
            seek_bar(l, t.progress(), side, key_of("seek")),
            Node::Split { w: side, left: Box::new(text(stamp(at), small.clone(), l.muted)), right: Box::new(text(format!("-{}", stamp(length - at)), small, l.muted)) },
        ]));
    }
    let b = |g: &str, size: f32, act: Act| icon(g, size, l.text).pad(14.0, 8.0).press(key_of(&(g, "song")), act);
    rows.push(row(6.0, vec![b("\u{F8AC}", 18.0, Act::Previous), b(if t.playing { "\u{F8AE}" } else { "\u{F5B0}" }, 26.0, Act::PlayPause), b("\u{F8AD}", 18.0, Act::Next)]));
    column(12.0, Align::Center, rows).pad(16.0, 16.0)
}

pub fn pc(l: &Look, f: &Feeds, k: f32) -> Node {
    let (font, number) = (l.font(l.size, Weight::Regular), l.number(l.size, Weight::SemiBold));
    let small = l.font((l.size - 2.0).max(9.5), Weight::Regular);
    let threads = std::thread::available_parallelism().map_or(String::new(), |n| fill("{} threads", &[&n.to_string()]));
    let warm = if f.heat.now > 0.0 { heat(f.heat.now) } else { " ".into() };
    let all = [
        ("\u{E950}", tr("Processor"), f.cpu.now, threads),
        ("\u{E7FC}", tr("Graphics"), f.gpu.now, warm),
        ("", tr("Memory"), f.memory.load, format!("{:.1} GB", f.memory.used)),
        ("\u{EDA2}", tr("Disk"), f.disk.0, fill("{} GB free", &[&format!("{:.0}", f.disk.1)])),
    ];
    let dials = all.map(|(glyph, name, level, more)| {
        let words = [text(name, small.clone(), l.muted), text(format!("{:.0}%", level * 100.0), number.clone(), l.text), text(more, small.clone(), l.muted)];
        let kids = column(1.0, Align::Center, std::iter::once(crate::board::circle(l, glyph, level, 54.0).pad(0.0, 5.0)).chain(words).collect());
        let w = kids.size(k).0;
        kids.pad((WIDE / 4.0 - w).max(0.0) / 2.0, 0.0)
    });
    let speed = |glyph: &str, v: f32| row(7.0, vec![icon(glyph, l.size - 1.0, l.muted), text(rate(v), number.clone(), l.text)]);
    let net = Node::Split { w: WIDE, left: Box::new(text(tr("Network"), font.clone(), l.muted)), right: Box::new(row(16.0, vec![speed("\u{E74B}", f.down.now), speed("\u{E74A}", f.up.now)])) };
    let mut rows = vec![row(0.0, dials.into()), line(l), net, line(l)];
    let size = |mb: f32| if mb >= 1000.0 { format!("{:.1} GB", mb / 1024.0) } else { format!("{mb:.0} MB") };
    let apps = (0..5).map(|i| {
        let (name, mb) = f.busy[0].get(i).map_or((if i == 0 { tr("Looking\u{2026}") } else { " " }, " ".into()), |(n, v)| (n.as_str(), size(*v)));
        Node::Split { w: WIDE, left: Box::new(text(name, font.clone(), l.text).capped(k, WIDE - 90.0)), right: Box::new(text(mb, number.clone(), l.muted)) }
    });
    rows.push(column(7.0, Align::Start, std::iter::once(text(tr("Most memory"), small.clone(), l.muted)).chain(apps).collect()));
    column(12.0, Align::Start, rows).pad(10.0, 8.0)
}
