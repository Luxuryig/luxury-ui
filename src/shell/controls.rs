use crate::lang::tr;
use super::popup::floating;
use crate::feeds::Feeds;
use crate::gfx::Color;
use crate::gfx::text::Weight;
use crate::model::*;
use crate::modules;
use crate::view::*;
use crate::win::audio::Output;
use crate::win::registry;
use crate::win::sensors::Network;

#[derive(Clone, Default)]
pub struct Links {
    pub network: Network,
    pub bluetooth: bool,
    pub dark: Option<bool>,
    pub hears: Option<bool>,
    pub outputs: Vec<Output>,
    pub choosing: bool,
}

const UNIT: f32 = 62.0;
const GAP: f32 = 12.0;
const HALF: f32 = 2.0 * UNIT + GAP;
const WIDE: f32 = 2.0 * HALF + GAP;
const BLUE: u32 = 0x0A6CDB;

pub fn clear(look: &Look) -> Look {
    let mut l = floating(look);
    if l.blur == Blur::Liquid {
        (l.opacity, l.frost, l.shadow) = (0.24, 0.42, 0.3);
    }
    l
}

fn boxed(kid: Node, k: f32, w: f32, h: f32) -> Node {
    let (kw, kh) = kid.size(k);
    kid.pad((w - kw) / 2.0, (h - kh) / 2.0)
}

fn left(kid: Node, k: f32, w: f32, h: f32, room: f32) -> Node {
    let (kw, kh) = kid.size(k);
    row(0.0, vec![kid, fixed((w - 2.0 * room - kw).max(0.0), 0.0, |_, _| {})]).pad(room, (h - kh) / 2.0)
}

fn press(kid: Node, key: u64, act: Act) -> Node {
    Node::Press { act, alt: Act::None, key, plain: true, kid: Box::new(kid) }
}

pub fn grid(l: &Look, feeds: &Feeds, links: &Links, k: f32, high: f32) -> Node {
    let (tall, low) = (high >= 860.0, high < 700.0);
    let faint = l.text.with_alpha(0.72);
    let blue = Color::rgb(BLUE);
    let (lit, mark) = if l.text.luma() > 0.5 { (Color::WHITE, blue) } else { (blue, Color::WHITE) };
    let badge = |g: &'static str, on: bool| {
        let (back, ink) = if on { (lit, mark) } else { (l.text.with_alpha(0.2), l.text) };
        fixed(38.0, 38.0, move |c, r| {
            c.fill(r, 19.0, back);
            c.text_center(g, &crate::gfx::Font::new(ICONS, 18.0), r, ink);
        })
    };
    let capsule = |g: &'static str, name: &str, state: &str, on: bool, act: Act| {
        let room = HALF - 38.0 - 30.0;
        let words = column(0.0, Align::Start, vec![
            text(name, l.font(13.0, Weight::SemiBold), l.text).snug(k, room, 0.8),
            text(state, l.font(11.5, Weight::Regular), faint).snug(k, room, 0.8),
        ]);
        let key = key_of(name);
        press(pane(left(row(8.0, vec![badge(g, on), words]), k, HALF, UNIT, 11.0), UNIT / 2.0, None, key), key, act)
    };
    let circle = |g: &'static str, name: &str, on: bool, act: Act| {
        let key = key_of(name);
        let face = icon(g, 22.0, if on { mark } else { l.text });
        press(pane(boxed(face, k, UNIT, UNIT), UNIT / 2.0, on.then_some(lit), key), key, act)
    };

    let net = &links.network;
    let (glyph, name) = if net.online && !net.wifi { ("\u{E839}", "Ethernet") } else { ("\u{E701}", "Wi-Fi") };
    let state = if !net.online { tr("Not connected") } else if net.name.is_empty() || net.name == name { tr("Connected") } else { &net.name };
    let light = links.dark.map_or_else(|| registry::color_mode().0 == 1, |d| !d);

    let near = column(GAP, Align::Start, vec![
        capsule(glyph, tr(name), state, net.online, Act::Settings(if name == "Wi-Fi" { "network-wifi" } else { "network" })),
        row(GAP, vec![
            circle("\u{E702}", tr("Bluetooth"), links.bluetooth, Act::Settings("bluetooth")),
            circle("\u{E7E8}", tr("Power"), false, Act::PowerMenu),
        ]),
    ]);
    let mut rows = vec![
        row(GAP, vec![near, song(l, feeds, k)]),
        row(GAP, vec![
            capsule("\u{E708}", tr("Dark mode"), if light { tr("Off") } else { tr("On") }, !light, Act::Theme),
            circle(if links.hears == Some(false) { "\u{F781}" } else { "\u{E720}" }, tr("Microphone"), links.hears == Some(true), if links.hears.is_some() { Act::Microphone } else { Act::Settings("privacy-microphone") }),
            circle("\u{EC32}", tr("Stay awake"), feeds.awake, Act::Awake),
        ]),
    ];

    let slider = |what: Slide, level: f32, wide: f32| {
        let (back, ink) = (l.text.with_alpha(0.3), l.text);
        let bar = fixed(wide, 24.0, move |g, r| {
            let b = Rect::new(r.x, r.cy() - 3.0, r.w, 6.0);
            g.fill(b, 3.0, back);
            g.fill(Rect::new(b.x, b.y, (b.w * level).max(6.0), 6.0), 3.0, ink);
            let knob = Rect::new(b.x + (b.w - 18.0) * level, r.cy() - 9.0, 18.0, 18.0);
            g.shadow(knob, 9.0, 5.0, 1.0, Color::BLACK.with_alpha(0.28));
            g.fill(knob, 9.0, Color::WHITE);
        });
        press(bar, key_of(&what), Act::Slide(what))
    };
    let titled = |head: Node, kid: Node| {
        let body = column(3.0, Align::Start, vec![head, kid]);
        let h = body.size(k).1 + 20.0;
        pane(left(body, k, WIDE, h, 16.0), 26.0, None, 0)
    };
    let board = |name: &str, kid: Node| titled(text(name, l.font(12.5, Weight::SemiBold), l.text), kid);
    if let Some(b) = feeds.brightness.1 {
        let line = row(9.0, vec![icon("\u{E706}", 12.0, l.text).min(18.0), slider(Slide::Brightness, b, WIDE - 32.0 - 54.0), icon("\u{E706}", 17.0, l.text).min(18.0)]);
        rows.push(board(tr("Display"), line));
    }
    let v = feeds.volume;
    let mute = icon(if v.muted { "\u{E74F}" } else { "\u{E993}" }, 16.0, l.text).min(18.0).press(key_of("mute"), Act::Mute(0.0));
    let sound = row(9.0, vec![mute, slider(Slide::Volume, v.level, WIDE - 32.0 - 54.0), icon("\u{E767}", 17.0, l.text).min(18.0)]);
    let inside = WIDE - 32.0;
    let name = text(tr("Sound"), l.font(12.5, Weight::SemiBold), l.text);
    match links.outputs.iter().find(|o| o.on) {
        Some(now) => {
            let tail = row(6.0, vec![text(short(&now.name), l.font(11.5, Weight::Regular), faint).capped(k, inside - 84.0), icon(if links.choosing { "\u{E70E}" } else { "\u{E70D}" }, 9.0, faint)]);
            let head = press(Node::Split { w: inside, left: Box::new(name), right: Box::new(tail) }, key_of("outputs"), Act::Outputs);
            let mut kids = vec![sound];
            if links.choosing {
                let line = |o: &Output| {
                    let ink = if o.on { l.text } else { faint };
                    let words = text(&o.name, l.font(12.5, if o.on { Weight::SemiBold } else { Weight::Regular }), ink).capped(k, inside - 54.0);
                    let body = row(10.0, vec![icon(face_of(&o.name), 15.0, ink).min(18.0), words]);
                    let mark = if o.on { icon("\u{E73E}", 11.0, l.text) } else { fixed(0.0, 18.0, |_, _| {}) };
                    Node::Split { w: inside - 12.0, left: Box::new(body), right: Box::new(mark) }.pad(6.0, 5.0).press(key_of(&("output", &o.id)), Act::Output(o.id.clone()))
                };
                kids.push(column(0.0, Align::Start, links.outputs.iter().take(if low { 4 } else { 6 }).map(line).collect()));
            }
            rows.push(titled(head, column(5.0, Align::Start, kids)));
        }
        None => rows.push(titled(name, sound)),
    }
    if !feeds.mixer.is_empty() && (tall || !links.choosing) {
        let one = |(i, s): (usize, &crate::win::audio::Source)| {
            let img = feeds.icon(&s.exe, (20.0 * k).ceil() as i32);
            let blank = l.text.with_alpha(0.2);
            let face = fixed(20.0, 20.0, move |g, r| match &img {
                Some(i) => g.image(i, r, 0.0, 1.0, false),
                None => g.fill(r, 5.0, blank),
            });
            row(11.0, vec![face, slider(Slide::App(i), s.level, WIDE - 32.0 - 31.0)])
        };
        rows.push(board(tr("Apps"), column(4.0, Align::Start, feeds.mixer.iter().enumerate().map(one).collect())));
    }
    rows.push(row(GAP, vec![
        circle("\u{E8A9}", tr("Arrange windows"), false, Act::Tile),
        circle("\u{E823}", tr("Standby clock"), false, Act::Standby),
        circle("\u{E9D9}", tr("Task Manager"), false, Act::TaskManager),
        circle("\u{E790}", tr("Customize"), false, Act::Studio),
    ]));
    if tall {
        rows.push(row(GAP, vec![
            circle("\u{E722}", tr("Screenshot"), false, Act::Screenshot),
            circle("\u{E7F4}", tr("Display settings"), false, Act::Settings("display")),
            circle("\u{F08C}", tr("Night light"), false, Act::Settings("nightlight")),
            circle("\u{E72E}", tr("Lock"), false, Act::Power(crate::win::power::Power::Lock)),
        ]));
    }
    column(GAP, Align::Start, rows)
}

fn short(name: &str) -> &str {
    name.split(" (").next().filter(|s| !s.trim().is_empty()).unwrap_or(name)
}

fn face_of(name: &str) -> &'static str {
    let name = name.to_lowercase();
    let has = |list: &[&str]| list.iter().any(|w| name.contains(w));
    match () {
        _ if has(&["headphone", "headset", "earphone", "buds", "airpods"]) => "\u{E7F6}",
        _ if has(&["display", "monitor", "hdmi", "tv", "nvidia", "displayport"]) => "\u{E7F4}",
        _ => "\u{E7F5}",
    }
}

fn song(l: &Look, feeds: &Feeds, k: f32) -> Node {
    let room = HALF - 28.0;
    let track = feeds.media.as_ref();
    let cover = feeds.cover.clone().filter(|_| track.is_some());
    let (blank, dim) = (l.text.with_alpha(0.16), l.text.with_alpha(0.6));
    let art = fixed(42.0, 42.0, move |g, r| match &cover {
        Some(i) => g.image(i, r, 11.0, 1.0, true),
        None => {
            g.fill(r, 11.0, blank);
            modules::note(g, Rect::new(r.cx() - 7.0, r.cy() - 8.0, 14.0, 16.0), dim);
        }
    });
    let (title, artist) = track.map_or((tr("Not playing"), " "), |t| (t.title.as_str(), if t.artist.is_empty() { " " } else { t.artist.as_str() }));
    let ink = if track.is_some() { l.text } else { l.text.with_alpha(0.5) };
    let b = |g: &str, size: f32, act: Act, name: &str| boxed(icon(g, size, ink), k, 34.0, 28.0).press(key_of(&("quick", name)), act);
    let play = if track.is_some_and(|t| t.playing) { "\u{F8AE}" } else { "\u{F5B0}" };
    let words = column(0.0, Align::Start, vec![
        text(title, l.font(13.0, Weight::SemiBold), l.text).capped(k, room),
        text(artist, l.font(11.5, Weight::Regular), l.text.with_alpha(0.72)).capped(k, room),
    ]);
    let keys = row(3.0, vec![b("\u{F8AC}", 14.0, Act::Previous, "prev"), b(play, 20.0, Act::PlayPause, "play"), b("\u{F8AD}", 14.0, Act::Next, "next")]);
    let body = column(5.0, Align::Start, vec![art, words, keys]);
    pane(left(body, k, HALF, HALF, 14.0), 28.0, None, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_settings_fit_low_screens() {
        let mut feeds = Feeds::sample();
        feeds.mixer.truncate(3);
        let look = super::super::popup::floating(&Look::new(&Theme::default()));
        let outputs: Vec<Output> = (0..6).map(|n| Output { id: n.to_string(), name: format!("Speakers {n}"), on: n == 0 }).collect();
        for high in [617.0, 720.0, 864.0, 1080.0] {
            for choosing in [false, true] {
                let links = Links { outputs: outputs.clone(), choosing, ..Default::default() };
                let tall = grid(&look, &feeds, &links, 1.0, high).pad(14.0, 14.0).size(1.0).1;
                assert!(tall <= high, "{tall} on {high}, choosing {choosing}");
            }
        }
    }
}
