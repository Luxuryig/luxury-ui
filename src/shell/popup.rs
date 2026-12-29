use crate::lang::tr;
use crate::feeds::Feeds;
use super::controls::{self, Links};
use super::seen::Seen;
use crate::gfx::glass::Behind;
use crate::gfx::Image;
use crate::gfx::text::Weight;
use crate::model::*;
use crate::modules;
use crate::view::*;
use crate::win::audio::Output;
use crate::win::monitor::Monitor;
use crate::win::power::Power;
use crate::win::surface::Bitmap;
use crate::window;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, PartialEq, Debug)]
pub struct MenuItem {
    pub icon: &'static str,
    pub label: String,
    pub act: Act,
}

impl MenuItem {
    pub fn new(icon: &'static str, label: impl Into<String>, act: Act) -> Self {
        Self { icon, label: label.into(), act }
    }
    pub fn line() -> Self {
        Self::new("", "", Act::None)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum PopKind {
    Calendar,
    Weather(String, bool),
    Song,
    Pc,
    Quick,
    Power,
    Menu(Vec<MenuItem>),
    Files(String, Vec<(String, std::path::PathBuf)>),
    Group(String, Vec<String>),
}

pub struct Popup {
    pub hwnd: HWND,
    pub kind: PopKind,
    pub key: u64,
    pub anim: Anim,
    pub dirty: bool,
    pub dragging: Option<(Slide, Rect)>,
    pub look: Look,
    pub hits: Vec<Hit>,
    month: i32,
    pub hours24: bool,
    pub sunday: bool,
    pub weeks: bool,
    pub monitor: Monitor,
    source: RECT,
    edge: Edge,
    origin: (i32, i32),
    opened: Instant,
    settled: bool,
    bitmap: Option<Bitmap>,
    seen: Seen,
    pub links: Links,
    pub hibernates: bool,
}

const IN: Duration = Duration::from_millis(130);

pub fn floating(look: &Look) -> Look {
    let mut look = look.clone();
    look.thicken();
    look.lift = false;
    look.shadow = look.shadow.max(0.35);
    look.radius = look.radius.min(20.0);
    look.border_width = look.border_width.max(1.0);
    look.size = look.size.clamp(12.0, 16.0);
    if look.blur == Blur::None && look.surface.a * look.opacity < 0.9 {
        look.surface = look.surface.with_alpha(1.0);
    }
    look
}

fn menu_row(look: &Look, item: &MenuItem, w: f32, scale: f32, at: usize) -> Node {
    let mut kids = Vec::new();
    if !item.icon.is_empty() {
        kids.push(icon(item.icon, look.size + 1.0, look.muted));
    }
    let label = text(&item.label, look.font(look.size, Weight::Regular), look.text).capped(scale, w - 56.0);
    kids.push(label);
    let body = Node::Split { w: w - 20.0, left: Box::new(row(12.0, kids)), right: Box::new(fixed(0.0, 22.0, |_, _| {})) };
    body.pad(10.0, 5.0).press(key_of(&(&item.label, item.icon, at)), item.act.clone())
}

const CELL: f32 = 96.0;

fn tile(l: &Look, feeds: &Feeds, k: f32, name: &str, id: &str, open: bool, act: Act) -> Node {
    let side = 46.0;
    let px = (side * k).ceil() as i32;
    let img = if matches!(act, Act::App { .. }) { feeds.app_icon(id, px) } else { feeds.icon(id, px) };
    let (blank, mark) = (l.text.with_alpha(0.12), l.text.with_alpha(0.6));
    let calls = matches!(&act, Act::App { windows, .. } if windows.iter().any(|w| feeds.wanting.contains(w)));
    let face = fixed(side, side + 6.0, move |g, r| {
        let r = Rect::new(r.x, r.y, side, side);
        match &img {
            Some(i) => {
                let fit = r.w / i.w.max(i.h).max(1) as f32;
                let (w, h) = (i.w as f32 * fit, i.h as f32 * fit);
                let round = if i.w == i.h { 0.0 } else { r.w * 0.08 };
                g.image(i, Rect::new(r.cx() - w / 2.0, r.cy() - h / 2.0, w, h), round, 1.0, false);
            }
            None => g.fill(r.inset(4.0), 8.0, blank),
        }
        if calls {
            modules::call_mark(g, r);
        }
        if open {
            g.fill(Rect::new(r.cx() - 2.0, r.bottom() + 2.0, 4.0, 4.0), 2.0, mark);
        }
    });
    let body = column(0.0, Align::Center, vec![face, text(name, l.font((l.size - 1.0).max(11.0), Weight::Regular), l.text).capped(k, CELL - 14.0)]);
    let w = body.size(k).0;
    body.pad((CELL - w) / 2.0, 9.0).press(key_of(id), act)
}

impl Popup {
    pub fn open(kind: PopKind, key: u64, look: &Look, monitor: &Monitor, source: RECT, edge: Edge) -> Option<Self> {
        let hwnd = window::create_layered("Luxury UI", true, 0).inspect_err(|e| crate::store::log("popup", e)).ok()?;
        Some(Self::with(hwnd, kind, key, look, monitor, source, edge))
    }

    pub fn picture(kind: PopKind, key: u64, look: &Look, monitor: &Monitor, feeds: &Feeds, behind: Option<Rc<Behind>>) -> Option<Image> {
        let mut p = Self::with(HWND::default(), kind, key, look, monitor, RECT::default(), Edge::Top);
        p.seen.behind = behind;
        let outputs = [("Speakers (Realtek Audio)", false), ("Headphones (USB Audio)", true), ("Monitor (HDMI)", false)].map(|(name, on)| Output { id: name.into(), name: name.into(), on }).into();
        p.links = Links { network: feeds.network.clone(), bluetooth: true, dark: Some(self::floating(look).surface.luma() < 0.1), hears: Some(true), outputs, choosing: key == 1 };
        (p.weeks, p.month) = (key == 1, if key == 1 { 1 } else { 0 });
        p.draw(feeds);
        p.bitmap.as_mut().map(Bitmap::copy)
    }

    fn with(hwnd: HWND, kind: PopKind, key: u64, look: &Look, monitor: &Monitor, source: RECT, edge: Edge) -> Self {
        let look = if kind == PopKind::Quick { controls::clear(look) } else { floating(look) };
        let anim = Anim::new(look.motion, look.speed);
        Self {
            hwnd,
            kind,
            key,
            anim,
            dirty: true,
            dragging: None,
            look,
            hits: Vec::new(),
            month: 0,
            hours24: true,
            sunday: false,
            weeks: false,
            monitor: monitor.clone(),
            source,
            edge,
            origin: (0, 0),
            opened: Instant::now(),
            settled: false,
            bitmap: None,
            seen: Seen::default(),
            links: Links::default(),
            hibernates: false,
        }
    }


    pub fn turn(&mut self, by: i32) {
        self.month = (self.month + by).clamp(-1200, 1200);
        self.dirty = true;
    }

    pub fn today(&mut self) {
        self.month = 0;
        self.dirty = true;
    }

    pub fn screen(&self, r: Rect) -> RECT {
        let k = self.monitor.scale;
        let (x, y) = self.origin;
        RECT { left: x + (r.x * k) as i32, top: y + (r.y * k) as i32, right: x + (r.right() * k) as i32, bottom: y + (r.bottom() * k) as i32 }
    }

    pub fn chosen(&self) -> Option<&Hit> {
        self.hits.iter().find(|h| Some(h.key) == self.anim.hovered)
    }

    pub fn walk(&mut self, dx: f32, dy: f32) {
        let next = next_to(&self.hits, self.chosen().map(|h| h.rect), dx, dy);
        if next.is_some() {
            self.dirty |= self.anim.hover(next);
        }
    }

    pub fn unsettled(&self) -> bool {
        !self.settled
    }

    pub fn settle(&mut self, now: Instant) {
        if !self.settled {
            self.settled = !self.opening(now);
            self.present(now);
        }
    }

    fn opening(&self, now: Instant) -> bool {
        self.look.motion != Motion::None && now.duration_since(self.opened) < IN
    }

    fn content(&self, feeds: &Feeds) -> Node {
        let (l, k) = (&self.look, self.monitor.scale);
        match &self.kind {
            PopKind::Calendar => {
                let t = crate::win::clock::now();
                let head = column(
                    0.0,
                    Align::Center,
                    vec![
                        text(crate::win::clock::time(&t, self.hours24, false), l.number(38.0, Weight::Light), l.text),
                        text(crate::win::clock::date(&t, "dddd, d MMMM"), l.font(l.size, Weight::Regular), l.muted),
                    ],
                );
                let (marks, today) = (feeds.marked(), crate::win::clock::today());
                let mut rows = vec![head, modules::calendar(l, self.month, (self.sunday, self.weeks), 36.0, &marks, true)];
                let soon: Vec<Node> = marks.iter().filter(|d| d.day - today < 60).take(3).map(|d| {
                    let left = text(&d.name, l.font(l.size, Weight::Regular), l.text).capped(k, 150.0);
                    Node::Split { w: 244.0, left: Box::new(left), right: Box::new(text(d.minute.filter(|_| d.day == today).map_or_else(|| d.wait(today), |m| crate::board::time_of(m, self.hours24)), l.font(l.size, Weight::Regular), l.muted)) }
                }).collect();
                if !soon.is_empty() {
                    rows.push(column(5.0, Align::Center, soon));
                }
                column(14.0, Align::Center, rows).pad(16.0, 16.0)
            }
            PopKind::Weather(city, fahrenheit) => super::boards::weather(l, feeds.weather.get(city), *fahrenheit, self.hours24, k),
            PopKind::Song => super::boards::song(l, feeds, k),
            PopKind::Pc => {
                let last = menu_row(l, &MenuItem::new("\u{E9D9}", tr("Open Task Manager"), Act::TaskManager), super::boards::WIDE + 20.0, k, 0);
                column(6.0, Align::Center, vec![super::boards::pc(l, feeds, k), last]).pad(8.0, 8.0)
            }
            PopKind::Power => {
                let one = |g: &'static str, name: &str, p: Power| {
                    let face = column(8.0, Align::Center, vec![icon(g, 20.0, l.text), text(name, l.font(l.size - 1.0, Weight::Regular), l.muted)]);
                    let (w, h) = face.size(k);
                    face.pad((78.0 - w).max(0.0) / 2.0, (74.0 - h).max(0.0) / 2.0).press(key_of(name), Act::Power(p))
                };
                let mut list = vec![
                    one("\u{E72E}", tr("Lock"), Power::Lock),
                    one("\u{E708}", tr("Sleep"), Power::Sleep),
                    one("\u{F3B1}", tr("Sign out"), Power::SignOut),
                    one("\u{E777}", tr("Restart"), Power::Restart),
                    one("\u{E7E8}", tr("Shut down"), Power::ShutDown),
                ];
                if self.hibernates {
                    list.insert(2, one("\u{E823}", tr("Hibernate"), Power::Hibernate));
                }
                row(4.0, list).pad(8.0, 8.0)
            }
            PopKind::Quick => {
                let room = if l.blur == Blur::Liquid { 0.0 } else { 14.0 };
                controls::grid(l, feeds, &self.links, k, self.monitor.size().1 as f32 / k >= 860.0).pad(room, room)
            }
            PopKind::Group(name, ids) => {
                let apps: Vec<_> = ids.iter().filter_map(|id| feeds.app(id)).collect();
                let wide = match apps.len() {
                    0..=4 => apps.len().max(1),
                    5..=6 => 3,
                    n => if n < 17 { 4 } else { 6 },
                };
                let one = |a: &&crate::win::apps::App| {
                    let windows: Vec<isize> = feeds.windows.iter().filter(|w| feeds.owner(w).is_some_and(|o| o.id == a.id)).map(|w| w.hwnd).collect();
                    tile(l, feeds, k, &a.name, &a.id, !windows.is_empty(), Act::App { id: a.id.clone(), windows, name: a.name.clone() })
                };
                let mut rows = Vec::new();
                if !name.is_empty() {
                    rows.push(text(name, l.font(l.size + 1.0, Weight::SemiBold), l.text).capped(k, wide as f32 * CELL - 24.0).pad(12.0, 6.0));
                }
                if apps.is_empty() {
                    rows.push(text(tr("Nothing in here yet"), l.font(l.size, Weight::Regular), l.muted).pad(12.0, 10.0));
                }
                rows.extend(apps.chunks(wide).map(|line| row(0.0, line.iter().map(one).collect())));
                column(2.0, Align::Start, rows).pad(6.0, 6.0)
            }
            PopKind::Files(dir, files) => {
                let small = l.font((l.size - 1.0).max(11.0), Weight::Regular);
                let one = |(name, path): &(String, std::path::PathBuf)| {
                    let id = path.to_string_lossy().into_owned();
                    tile(l, feeds, k, name, &id, false, Act::Open(id.clone()))
                };
                let title = std::path::Path::new(dir).file_name().map_or(dir.clone(), |n| n.to_string_lossy().into_owned());
                let mut rows = vec![text(title, l.font(l.size + 1.0, Weight::SemiBold), l.text).pad(12.0, 6.0)];
                if files.is_empty() {
                    rows.push(text(tr("Nothing in here yet"), small.clone(), l.muted).pad(12.0, 10.0));
                }
                rows.extend(files.chunks(4).map(|line| row(0.0, line.iter().map(one).collect())));
                rows.push(menu_row(l, &MenuItem::new("\u{E838}", tr("Open in File Explorer"), Act::Open(dir.clone())), 4.0 * CELL + 12.0, k, 0));
                column(2.0, Align::Start, rows).pad(6.0, 6.0)
            }
            PopKind::Menu(items) => {
                let font = l.font(l.size, Weight::Regular);
                let widest = items.iter().map(|i| crate::gfx::text::measure(&i.label, &font, k, None).0).fold(0.0, f32::max);
                let w = (widest + 64.0).clamp(200.0, 360.0);
                let c = l.text.with_alpha(0.1);
                let rows = items
                    .iter()
                    .enumerate()
                    .map(|(n, i)| if i.label.is_empty() { fixed(w, 9.0, move |g, r| g.fill(Rect::new(r.x, r.y + 4.0, r.w, 1.0), 0.0, c)) } else { menu_row(l, i, w, k, n) })
                    .collect();
                column(0.0, Align::Start, rows).pad(6.0, 6.0)
            }
        }
    }

    fn draw(&mut self, feeds: &Feeds) {
        self.dirty = false;
        let k = self.monitor.scale;
        let node = self.content(feeds);
        let (w, h) = node.size(k);
        let pad = self.look.margin();
        let (bw, bh) = (((w + 2.0 * pad) * k).ceil() as i32, ((h + 2.0 * pad) * k).ceil() as i32);
        if self.bitmap.as_ref().is_none_or(|b| b.w != bw || b.h != bh) {
            self.bitmap = Bitmap::new(bw, bh);
        }
        self.place(bw, bh);
        if !self.hwnd.is_invalid() {
            self.seen.show(&mut self.look, self.origin, (bw, bh), &self.monitor);
        }
        let Some(bmp) = self.bitmap.as_mut() else { return };
        let r = Rect::new(pad, pad, w, h);
        let (look, anim) = (&self.look, &self.anim);
        let mut p = Painter { look, anim, hits: Vec::new(), module: String::new() };
        let behind = self.seen.behind.clone();
        let bubbles = self.kind == PopKind::Quick && look.blur == Blur::Liquid;
        bmp.draw(bw, bh, k, |c| {
            c.behind = behind;
            if !bubbles {
                look.paint_panel(c, r);
            }
            node.paint(c, r, &mut p);
        });
        self.hits = p.hits;
    }

    pub fn render(&mut self, feeds: &Feeds, now: Instant) {
        let first = self.bitmap.is_none();
        self.draw(feeds);
        if first {
            self.opened = Instant::now();
        }
        self.present(now);
    }

    fn place(&mut self, bw: i32, bh: i32) {
        let k = self.monitor.scale;
        let (s, b, pp) = (self.source, self.monitor.bounds, (self.look.margin() * k) as i32);
        let (cx, cy) = ((s.left + s.right) / 2, (s.top + s.bottom) / 2);
        let gap = (10.0 * k) as i32;
        let point = s.left == s.right;
        let (x, y) = match self.edge {
            _ if point => (s.left - pp, s.top - pp),
            Edge::Top => (cx - bw / 2, s.bottom + gap - pp),
            Edge::Bottom => (cx - bw / 2, s.top - gap - bh + pp),
            Edge::Left => (s.right + gap - pp, cy - bh / 2),
            Edge::Right => (s.left - gap - bw + pp, cy - bh / 2),
        };
        let margin = (8.0 * k) as i32;
        let x = x.min(b.right - margin - bw + pp).max(b.left + margin - pp);
        let y = y.min(b.bottom - margin - bh + pp).max(b.top + margin - pp);
        self.origin = (x, y);
    }

    pub fn present(&self, now: Instant) {
        let Some(bmp) = &self.bitmap else { return };
        let t = if self.look.motion == Motion::None { 1.0 } else { (now.duration_since(self.opened).as_secs_f32() / IN.as_secs_f32()).min(1.0) };
        let t = 1.0 - (1.0 - t).powi(3);
        let shift = ((1.0 - t) * 8.0 * self.monitor.scale) as i32;
        let (dx, dy) = match self.edge {
            Edge::Top => (0, -shift),
            Edge::Bottom => (0, shift),
            Edge::Left => (-shift, 0),
            Edge::Right => (shift, 0),
        };
        bmp.present(self.hwnd, self.origin.0 + dx, self.origin.1 + dy, bmp.w, bmp.h, (t * 255.0) as u8);
    }

    pub fn show(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOW);
        }
        crate::win::windows::take_focus(self.hwnd);
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<&Hit> {
        let k = self.monitor.scale;
        self.hits.iter().rev().find(|h| h.rect.contains(x as f32 / k, y as f32 / k))
    }

    pub fn ratio(&self, r: Rect, x: i32) -> f32 {
        ((x as f32 / self.monitor.scale - r.x) / r.w).clamp(0.0, 1.0)
    }
}

fn next_to(hits: &[Hit], from: Option<Rect>, dx: f32, dy: f32) -> Option<u64> {
    let list = hits.iter().filter(|h| h.act != Act::None);
    let Some(from) = from else { return list.min_by(|a, b| (a.rect.y, a.rect.x).partial_cmp(&(b.rect.y, b.rect.x)).unwrap_or(std::cmp::Ordering::Equal)).map(|h| h.key) };
    let far = |r: Rect| {
        let (x, y) = (r.cx() - from.cx(), r.cy() - from.cy());
        let (along, across) = (x * dx + y * dy, (x * dy).abs() + (y * dx).abs());
        (along > 4.0).then_some(along + across * 2.0)
    };
    list.filter_map(|h| Some((far(h.rect)?, h.key))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|b| b.1)
}

impl Drop for Popup {
    fn drop(&mut self) {
        window::destroy(self.hwnd);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_go_to_the_nearest_button() {
        let hit = |key: u64, x: f32, y: f32| Hit { rect: Rect::new(x, y, 40.0, 40.0), key, act: Act::Tile, alt: Act::None, module: String::new() };
        let hits = [hit(1, 0.0, 0.0), hit(2, 50.0, 0.0), hit(3, 0.0, 50.0), hit(4, 50.0, 50.0)];
        assert_eq!(next_to(&hits, None, 1.0, 0.0), Some(1));
        assert_eq!(next_to(&hits, Some(hits[0].rect), 1.0, 0.0), Some(2));
        assert_eq!(next_to(&hits, Some(hits[0].rect), 0.0, 1.0), Some(3));
        assert_eq!(next_to(&hits, Some(hits[3].rect), 0.0, -1.0), Some(2));
        assert_eq!(next_to(&hits, Some(hits[1].rect), 1.0, 0.0), None);
    }
}
