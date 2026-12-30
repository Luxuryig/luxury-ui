use crate::feeds::{Feeds, bit};
use crate::gfx::text::{Weight, fit, measure};
use crate::gfx::glass::Pane;
use crate::gfx::{Canvas, Color, Font, Paint};
use crate::model::*;
use crate::shell::order::lift_key;
use crate::modules;
use crate::win::power::Power;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Instant;

pub const ICONS: &str = "Segoe Fluent Icons";

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    None,
    App { id: String, windows: Vec<isize>, name: String },
    Launcher,
    Calendar,
    Month(i32),
    Today,
    PutBack,
    Quick,
    PowerMenu,
    Power(Power),
    Notifications,
    Tray,
    Tile,
    PlayPause,
    Next,
    Previous,
    Mute(f32),
    Timer(f32),
    Settings(&'static str),
    Focus(isize),
    Launch(String),
    CloseAll(Vec<isize>),
    Above(Vec<isize>),
    Pin(String, String, bool),
    TaskManager,
    TurnOff,
    Slide(Slide),
    Theme,
    Studio,
    Desktop(usize),
    Check(usize),
    Forget(usize),
    Write(isize, String),
    Carry(isize),
    Day(i32),
    Hide(isize),
    Float(isize),
    Unhide,
    Snooze,
    CancelPlan,
    Ask(&'static str, String),
    Admin(String),
    Reveal(String),
    OpenIn(String, String),
    Habit(usize, i32),
    Weather(String, bool),
    Song,
    Pc,
    Language,
    ShowDesktop,
    Awake,
    Microphone,
    Outputs,
    Output(String),
    Screenshot,
    PickColor,
    NextPaper,
    Bin,
    EmptyBin,
    Open(String),
    Files(String),
    Group(String, Vec<String>),
    Standby,
}

#[derive(Clone, Copy, Debug, PartialEq, Hash)]
pub enum Slide {
    Volume,
    Brightness,
    App(usize),
    Song,
}

#[derive(Clone)]
pub struct Look {
    pub surface: Color,
    pub surface_end: Color,
    pub angle: f32,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub accent_end: Color,
    pub border: Color,
    pub border_width: f32,
    pub accent_border: bool,
    pub radius: f32,
    pub opacity: f32,
    pub blur: Blur,
    pub frost: f32,
    pub shadow: f32,
    pub font: Rc<str>,
    pub number_font: Rc<str>,
    pub size: f32,
    pub padding: f32,
    pub gap: f32,
    pub hover: Hover,
    pub motion: Motion,
    pub speed: f32,
    pub lift: bool,
    pub frame: Option<Rc<str>>,
}

static CALM: AtomicBool = AtomicBool::new(false);

pub fn calm() -> bool {
    CALM.load(Relaxed)
}

pub fn set_calm(on: bool) -> bool {
    CALM.swap(on, Relaxed) != on
}

impl Look {
    pub fn of(s: &Surface, t: &Theme) -> Self {
        Self { lift: s.is_clear(), frame: (s.framed && !s.is_edge()).then(|| s.name.trim().into()), ..Self::new(&s.dress(t)) }
    }
    pub fn new(t: &Theme) -> Self {
        Self {
            surface: Color::hex(&t.surface),
            surface_end: Color::hex(&t.surface_end),
            angle: t.angle,
            text: Color::hex(&t.text),
            muted: Color::hex(&t.muted),
            accent: Color::hex(&t.accent),
            accent_end: Color::hex(&t.accent_end),
            border: Color::hex(&t.border),
            border_width: t.border_width,
            accent_border: t.accent_border,
            radius: t.radius,
            opacity: t.opacity,
            blur: t.blur,
            frost: t.frost,
            shadow: t.shadow,
            font: t.font.as_str().into(),
            number_font: t.number_font.as_str().into(),
            size: t.font_size,
            padding: t.padding,
            gap: t.gap,
            hover: t.hover,
            motion: if calm() { Motion::None } else { t.motion },
            speed: t.speed,
            lift: false,
            frame: None,
        }
    }
    pub fn follows_wall(&self, s: &Surface) -> bool {
        let alike = (self.surface.luma() > 0.5) == (self.text.luma() > 0.5);
        s.is_edge() && (s.is_clear() || (self.blur == Blur::Liquid && self.opacity > 0.0 && alike))
    }

    pub fn suit(&mut self, behind: f32) {
        let light = self.text.luma() > 0.5;
        if (light && behind < 0.62) || (!light && behind > 0.4) {
            return;
        }
        let ink = if light { Color::rgb(0x1D1D1F) } else { Color::rgb(0xF5F5F7) };
        if self.accent == self.text {
            (self.accent, self.accent_end) = (ink, ink);
        }
        (self.text, self.muted) = (ink, ink.with_alpha(0.75));
    }
    pub fn font(&self, size: f32, w: Weight) -> Font {
        Font { family: self.font.clone(), size, weight: w, tracking: 0.0 }
    }
    pub fn number(&self, size: f32, w: Weight) -> Font {
        Font { family: self.number_font.clone(), size, weight: w, tracking: 0.0 }
    }
    pub fn gradient(&self, angle: f32) -> Paint {
        if self.accent == self.accent_end { self.accent.into() } else { Paint::Linear(self.accent, self.accent_end, angle) }
    }
    pub fn tile(&self) -> Color {
        self.text.with_alpha(0.07)
    }
    pub fn tile_round(&self, cell: f32) -> f32 {
        self.radius.min(cell * 0.3)
    }
    pub fn margin(&self) -> f32 {
        let hover = if self.hover == Hover::Lift { 4.0 } else { 0.0 };
        if self.blur.by_windows() { 0.0 } else { (self.shadow * 26.0 * self.weight()).max(hover).ceil() }
    }

    pub fn thicken(&mut self) {
        if self.blur == Blur::Liquid {
            self.opacity = self.opacity.max(0.5);
            self.frost = self.frost.max(0.75);
        } else {
            self.opacity = self.opacity.max(0.97);
            self.blur = Blur::None;
        }
    }

    fn weight(&self) -> f32 {
        if self.blur == Blur::Liquid && self.opacity > 0.0 { 1.0 } else { self.opacity }
    }

    fn paint_glass(&self, c: &mut Canvas, r: Rect, radius: f32) -> bool {
        let b = c.px(r);
        let (x, y) = (b.x.round(), b.y.round());
        let pane = Pane {
            x: x as i32,
            y: y as i32,
            w: (b.right().round() - x) as i32,
            h: (b.bottom().round() - y) as i32,
            radius: radius * c.scale,
            scale: c.scale,
            tint: [self.surface, self.surface_end],
            angle: self.angle,
            strength: self.opacity,
            rim: self.border_width,
            frost: self.frost,
            text: self.text,
        };
        let Some(img) = c.pane(pane) else { return false };
        self.paint_shadow(c, r, radius);
        c.stamp(&img, x, y);
        if self.frame.is_some() {
            self.paint_frame(c, r);
        } else if self.accent_border && self.border_width > 0.0 {
            c.stroke(r, radius, self.border_width, self.gradient(20.0));
        }
        true
    }

    fn paint_frame(&self, c: &mut Canvas, r: Rect) {
        let name = self.frame.as_deref().unwrap_or_default();
        let (line, radius) = (r.inset(8.0), (self.radius - 5.0).max(0.0));
        let font = self.font((self.size - 0.5).max(10.0), Weight::SemiBold);
        let (w, h) = if name.is_empty() { (0.0, 0.0) } else { measure(name, &font, c.scale, None) };
        let (from, to) = (line.x + 14.0, line.x + 14.0 + if w > 0.0 { w + 12.0 } else { 0.0 });
        let paint = if self.accent_border { self.gradient(20.0) } else { self.border.into() };
        let width = self.border_width.max(1.0);
        let sides = [Rect::new(r.x, r.y, from - r.x, r.h), Rect::new(to, r.y, r.right() - to, r.h), Rect::new(from, line.y + width + 1.0, to - from, r.bottom() - line.y)];
        for part in sides {
            c.clipped(part, |c| c.stroke(line, radius, width, paint));
        }
        if w > 0.0 {
            c.text(name, &font, from + 6.0, line.y + width / 2.0 - h / 2.0, if self.accent_border { self.gradient(0.0) } else { self.border.with_alpha(1.0).mix(self.text, 0.5).into() });
        }
    }

    fn dyed(&self, n: usize, bubble: bool) -> Look {
        let (hue, sat, _) = self.accent.to_hsv();
        let dark = self.text.luma() > 0.5;
        let c = Color::from_hsv((hue + 47.0 * n as f32) % 360.0, sat.clamp(0.3, if dark { 0.5 } else { 0.8 }), 1.0);
        let want = if dark { 0.76 } else { 0.4 };
        let l = c.luma();
        let c = if l > want { Color::BLACK.mix(c, want / l) } else { c.mix(Color::WHITE, (want - l) / (1.0 - l).max(0.01)) };
        let c = c.with_alpha(1.0);
        let mut own = self.clone();
        if bubble {
            let c = c.mix(self.text.mix(self.accent, 0.4), 0.3).mix(Color::BLACK, 0.06);
            let ink = c.readable();
            (own.surface, own.surface_end, own.text, own.muted) = (c, c, ink, ink.with_alpha(0.75));
            (own.accent, own.accent_end, own.opacity, own.border_width, own.blur) = (ink, ink, 1.0, 0.0, Blur::None);
        } else {
            (own.text, own.muted, own.accent, own.accent_end) = (c, c.mix(self.muted, 0.45), c, c);
        }
        own
    }

    fn paint_shadow(&self, c: &mut Canvas, r: Rect, radius: f32) {
        if self.shadow > 0.0 {
            c.shadow(r, radius, self.margin() * 0.8, self.margin() * 0.2, Color::BLACK.with_alpha(self.shadow * self.weight()));
        }
    }
    pub fn paint_panel(&self, c: &mut Canvas, r: Rect) {
        let radius = self.radius.min(r.w / 2.0).min(r.h / 2.0);
        let liquid = self.blur == Blur::Liquid && self.opacity > 0.0;
        if liquid && self.paint_glass(c, r, radius) {
            return;
        }
        if self.opacity > 0.0 && !self.blur.by_windows() {
            self.paint_shadow(c, r, radius);
        }
        if self.opacity > 0.0 {
            let k = if liquid { self.opacity.max(0.85) } else { self.opacity };
            let fill = if self.surface == self.surface_end { Paint::Solid(self.surface.fade(k)) } else { Paint::Linear(self.surface.fade(k), self.surface_end.fade(k), self.angle) };
            c.fill(r, radius, fill);
        }
        if self.frame.is_some() {
            self.paint_frame(c, r);
        } else if self.border_width > 0.0 {
            let p = if self.accent_border { self.gradient(20.0) } else { self.border.into() };
            c.stroke(r, radius, self.border_width, p);
        }
    }
}

pub struct Cx<'a> {
    pub look: &'a Look,
    pub feeds: &'a Feeds,
    pub anim: &'a Anim,
    pub surface: &'a Surface,
    pub scale: f32,
    pub vertical: bool,
    pub widget: bool,
    pub preview: bool,
    pub room: f32,
    pub zone: Align,
}

type Draw = Box<dyn Fn(&mut Canvas, Rect)>;

pub enum Node {
    Text { text: String, font: Font, paint: Paint, wrap: Option<f32>, min: f32 },
    Fixed { w: f32, h: f32, draw: Draw },
    Stack { vertical: bool, gap: f32, align: Align, kids: Vec<Node> },
    Split { w: f32, left: Box<Node>, right: Box<Node> },
    Pad { x: f32, y: f32, kid: Box<Node> },
    Under { color: Color, round: f32, kid: Box<Node> },
    Glass { fill: Option<Color>, round: f32, key: u64, kid: Box<Node> },
    Press { act: Act, alt: Act, key: u64, plain: bool, kid: Box<Node> },
}

pub fn text(s: impl Into<String>, font: Font, paint: impl Into<Paint>) -> Node {
    Node::Text { text: s.into(), font, paint: paint.into(), wrap: None, min: 0.0 }
}

pub fn icon(glyph: &str, size: f32, paint: impl Into<Paint>) -> Node {
    text(glyph, Font::new(ICONS, size), paint)
}

pub fn fixed(w: f32, h: f32, draw: impl Fn(&mut Canvas, Rect) + 'static) -> Node {
    Node::Fixed { w, h, draw: Box::new(draw) }
}

pub fn pane(kid: Node, round: f32, fill: Option<Color>, key: u64) -> Node {
    Node::Glass { fill, round, key, kid: Box::new(kid) }
}

pub fn row(gap: f32, kids: Vec<Node>) -> Node {
    Node::Stack { vertical: false, gap, align: Align::Center, kids }
}

pub fn stack(vertical: bool, gap: f32, kids: Vec<Node>) -> Node {
    Node::Stack { vertical, gap, align: Align::Center, kids }
}

pub fn column(gap: f32, align: Align, kids: Vec<Node>) -> Node {
    Node::Stack { vertical: true, gap, align, kids }
}

pub fn seek_bar(l: &Look, done: f32, w: f32, key: u64) -> Node {
    let (back, ink) = (l.text.with_alpha(0.24), l.text);
    let bar = fixed(w, 16.0, move |g, r| {
        g.fill(Rect::new(r.x, r.cy() - 2.5, r.w, 5.0), 2.5, back);
        if done > 0.0 {
            g.fill(Rect::new(r.x, r.cy() - 2.5, (r.w * done).max(5.0), 5.0), 2.5, ink);
            g.fill(Rect::new(r.x + (r.w - 11.0) * done, r.cy() - 5.5, 11.0, 11.0), 5.5, ink);
        }
    });
    Node::Press { act: Act::Slide(Slide::Song), alt: Act::None, key, plain: true, kid: Box::new(bar) }
}

pub fn key_of(v: &(impl Hash + ?Sized)) -> u64 {
    let mut h = DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

impl Node {
    fn is_lifted(&self, p: &Painter) -> bool {
        matches!(self, Node::Press { act: Act::App { id, .. }, .. } if p.anim.get(lift_key(&p.module, id)) > 0.0)
    }
    pub fn pad(self, x: f32, y: f32) -> Node {
        Node::Pad { x, y, kid: Box::new(self) }
    }
    pub fn press(self, key: u64, act: Act) -> Node {
        Node::Press { act, alt: Act::None, key, plain: false, kid: Box::new(self) }
    }
    pub fn writes(self, id: &str) -> Node {
        Node::Press { act: Act::Write(0, String::new()), alt: Act::None, key: key_of(&("write", id)), plain: true, kid: Box::new(self) }
    }
    pub fn tiled(self, scale: f32, cell: f32, look: &Look) -> Node {
        match self {
            Node::Press { act, alt, key, plain, kid } => Node::Press { act, alt, key, plain, kid: Box::new(kid.tiled(scale, cell, look)) },
            Node::Pad { kid, .. } => kid.tiled(scale, cell, look),
            other => {
                let (w, h) = other.size(scale);
                let kid = Box::new(other.pad(((cell - w) / 2.0).max(6.0), ((cell - h) / 2.0).max(0.0)));
                Node::Under { color: look.tile(), round: look.tile_round(cell), kid }
            }
        }
    }
    pub fn min(mut self, v: f32) -> Node {
        if let Node::Text { min, .. } = &mut self {
            *min = v;
        }
        self
    }
    pub fn wrapped(mut self, v: f32) -> Node {
        if let Node::Text { wrap, .. } = &mut self {
            *wrap = Some(v.max(8.0));
        }
        self
    }
    pub fn capped(mut self, scale: f32, max: f32) -> Node {
        if let Node::Text { text, font, .. } = &mut self {
            *text = fit(text, font, scale, max);
        }
        self
    }

    pub fn snug(mut self, scale: f32, max: f32, least: f32) -> Node {
        if let Node::Text { text, font, .. } = &mut self {
            let w = measure(text, font, scale, None).0;
            font.size *= (max / w.max(1.0)).clamp(least, 1.0);
        }
        self.capped(scale, max)
    }

    pub fn size(&self, scale: f32) -> (f32, f32) {
        match self {
            Node::Text { text, font, wrap, min, .. } => {
                let (w, h) = measure(text, font, scale, *wrap);
                (w.max(*min), h)
            }
            Node::Fixed { w, h, .. } => (*w, *h),
            Node::Pad { x, y, kid } => {
                let (w, h) = kid.size(scale);
                (w + 2.0 * x, h + 2.0 * y)
            }
            Node::Press { kid, .. } | Node::Under { kid, .. } | Node::Glass { kid, .. } => kid.size(scale),
            Node::Split { w, left, right } => {
                let (a, b) = (left.size(scale), right.size(scale));
                (w.max(a.0 + b.0 + 12.0), a.1.max(b.1))
            }
            Node::Stack { vertical, gap, kids, .. } => {
                let (mut main, mut cross) = (gap * kids.len().saturating_sub(1) as f32, 0f32);
                for k in kids {
                    let (w, h) = k.size(scale);
                    main += if *vertical { h } else { w };
                    cross = cross.max(if *vertical { w } else { h });
                }
                if *vertical { (cross, main) } else { (main, cross) }
            }
        }
    }

    pub fn paint(&self, c: &mut Canvas, r: Rect, p: &mut Painter) {
        match self {
            Node::Text { text, font, paint, wrap, min } => {
                let x = if *min > 0.0 { r.right() - measure(text, font, c.scale, *wrap).0 } else { r.x };
                if p.look.lift {
                    let (Paint::Solid(ink) | Paint::Linear(ink, ..)) = *paint;
                    c.text_in(text, font, x, r.y + 1.0, *wrap, ink.readable().with_alpha(0.38 * ink.a));
                }
                c.text_in(text, font, x, r.y, *wrap, *paint);
            }
            Node::Fixed { draw, .. } => draw(c, r),
            Node::Under { color, round, kid } => {
                c.fill(r, *round, *color);
                kid.paint(c, r, p);
            }
            Node::Glass { fill, round, key, kid } => {
                let liquid = p.look.blur == Blur::Liquid;
                match fill {
                    Some(f) => {
                        if liquid {
                            p.look.paint_shadow(c, r, *round);
                        }
                        c.fill(r, *round, *f);
                    }
                    None if liquid && p.look.paint_glass(c, r, *round) => {}
                    None => c.fill(r, *round, p.look.text.with_alpha(0.08)),
                }
                let near = if *key == 0 { 0.0 } else { p.anim.get(*key).clamp(0.0, 1.0) };
                if near > 0.003 {
                    c.fill(r, *round, if fill.is_some() { Color::BLACK.with_alpha(0.07 * near) } else { p.look.text.with_alpha(0.14 * near) });
                }
                kid.paint(c, r, p);
            }
            Node::Pad { x, y, kid } => kid.paint(c, Rect::new(r.x + x, r.y + y, r.w - 2.0 * x, r.h - 2.0 * y), p),
            Node::Split { left, right, .. } => {
                let (a, b) = (left.size(c.scale), right.size(c.scale));
                left.paint(c, Rect::new(r.x, r.cy() - a.1 / 2.0, a.0, a.1), p);
                right.paint(c, Rect::new(r.right() - b.0, r.cy() - b.1 / 2.0, b.0, b.1), p);
            }
            Node::Stack { vertical, gap, align, kids } => {
                let mut at = if *vertical { r.y } else { r.x };
                let mut last = None;
                for k in kids {
                    let (w, h) = k.size(c.scale);
                    let cross = |room: f32, size: f32| match align {
                        Align::Start => 0.0,
                        Align::Center => (room - size) / 2.0,
                        Align::End => room - size,
                    };
                    let kr = if *vertical { Rect::new(r.x + cross(r.w, w), at, w, h) } else { Rect::new(at, r.y + cross(r.h, h), w, h) };
                    if last.is_none() && k.is_lifted(p) {
                        last = Some((k, kr));
                    } else {
                        k.paint(c, kr, p);
                    }
                    at += gap + if *vertical { h } else { w };
                }
                if let Some((k, kr)) = last {
                    k.paint(c, kr, p);
                }
            }
            Node::Press { act, alt, key, plain, kid } => {
                let k = p.anim.get(*key);
                p.hits.push(Hit { rect: r, act: act.clone(), alt: alt.clone(), key: *key, module: p.module.clone() });
                let mut at = r;
                if k > 0.003 && !plain {
                    let round = (p.look.radius * 0.6).min(r.h / 2.0).min(10.0);
                    match p.look.hover {
                        Hover::None => {}
                        Hover::Fill => c.fill(r, round, p.look.text.with_alpha(0.11 * k.clamp(0.0, 1.0))),
                        Hover::Lift => at = r.shift(0.0, -2.5 * k),
                        Hover::Glow => {
                            c.shadow(r.inset(3.0), round, 9.0, 0.0, p.look.accent.with_alpha(0.55 * k.clamp(0.0, 1.0)));
                            c.fill(r, round, p.look.accent.with_alpha(0.10 * k.clamp(0.0, 1.0)));
                        }
                    }
                }
                kid.paint(c, at, p);
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Hit {
    pub rect: Rect,
    pub act: Act,
    pub alt: Act,
    pub key: u64,
    pub module: String,
}

pub struct Painter<'a> {
    pub look: &'a Look,
    pub anim: &'a Anim,
    pub hits: Vec<Hit>,
    pub module: String,
}

struct Item {
    node: Node,
    zone: Align,
    module: String,
    size: (f32, f32),
    swell: f32,
    rank: u8,
    inset: f32,
    look: Option<Look>,
}

fn bubble(kind: &str) -> f32 {
    match kind {
        "separator" | "spacer" | "quick" | "tray" | "tile" | "notifications" | "power" | "volume" | "battery" | "network" | "bluetooth" | "language" | "desk" | "bin" | "awake" | "script" => 0.0,
        "clock" | "title" | "weather" | "user" | "launcher" => 3.0,
        _ => 8.0,
    }
}

const DIVIDER: u8 = 0;
const STAYS: u8 = 9;

fn rank(kind: &str) -> u8 {
    match kind {
        "separator" | "spacer" => DIVIDER,
        "visualizer" => 1,
        "progress" | "custom" | "script" | "text" | "note" | "greeting" | "specs" | "todo" | "habits" | "photo" => 2,
        "monitor" | "busy" | "rings" | "search" => 3,
        "title" | "world" | "countdown" | "dates" | "agenda" | "news" | "rates" | "moon" | "user" => 4,
        "media" | "shortcut" | "folder" => 5,
        "weather" | "timer" | "bin" | "awake" | "desk" => 6,
        "desktops" | "language" | "notifications" | "bluetooth" | "devices" => 7,
        "watched" => 9,
        "battery" | "network" | "volume" => 8,
        _ => STAYS,
    }
}

pub struct View {
    items: Vec<Item>,
    vertical: bool,
    widget: bool,
    gap: f32,
    padding: f32,
    bubbles: bool,
    pub natural: (f32, f32),
}

pub struct Painted {
    pub hits: Vec<Hit>,
    pub modules: Vec<(String, Rect)>,
}

impl View {
    pub fn build(s: &Surface, look: &Look, feeds: &Feeds, anim: &Anim, scale: f32, preview: bool) -> View {
        let (vertical, widget) = (s.vertical(), !s.is_edge());
        let room = if widget { s.width - 2.0 * look.padding } else { s.thickness };
        let still = Anim::default();
        let mut nth = 0;
        let items: Vec<Item> = s
            .modules
            .iter()
            .filter(|m| m.enabled)
            .filter_map(|m| {
                let mut own = None;
                if s.paints != Paints::Off && s.is_edge() && rank(&m.kind) != DIVIDER {
                    own = (m.kind != "apps").then(|| look.dyed(nth, s.paints == Paints::Bubbles && s.in_bubbles()));
                    nth += (m.kind != "apps") as usize;
                }
                let look = own.as_ref().unwrap_or(look);
                let cx = Cx { look, feeds, anim, surface: s, scale, vertical: vertical && !widget, widget, preview, room, zone: m.zone };
                let rank = rank(&m.kind);
                let cell = s.tile(look.padding).filter(|_| rank != DIVIDER && !modules::has_tiles(m));
                let dressed = |n: Node| match cell {
                    Some(c) => n.tiled(scale, c, look),
                    None => n,
                };
                let node = dressed(modules::build(m, &cx)?);
                let inset = if s.in_bubbles() { bubble(&m.kind) } else { 0.0 };
                let grown = |n: (f32, f32)| if vertical { (n.0, n.1 + 2.0 * inset) } else { (n.0 + 2.0 * inset, n.1) };
                let size = grown(node.size(scale));
                let swollen = modules::magnifies(m) && anim.get(key_of(&("wave", &m.id))) > 0.0;
                let rest = swollen.then(|| modules::build(m, &Cx { anim: &still, ..cx })).flatten().map_or(size, |n| grown(n.size(scale)));
                let swell = if vertical { size.1 - rest.1 } else { size.0 - rest.0 };
                Some(Item { node, zone: m.zone, module: m.id.clone(), size, swell, rank, inset, look: own })
            })
            .collect();
        let mut v = View { items, vertical, widget, gap: look.gap, padding: if s.in_bubbles() { 0.0 } else { look.padding }, bubbles: s.in_bubbles(), natural: (0.0, 0.0) };
        let main = v.span(|_| true) + 2.0 * v.padding;
        let cross = v.items.iter().map(|i| if vertical { i.size.0 } else { i.size.1 }).fold(0.0, f32::max) + 2.0 * v.padding;
        v.natural = if vertical { (cross, main) } else { (main, cross) };
        v
    }

    fn fitting(&self, room: f32) -> Vec<bool> {
        let long = |i: &Item| self.gap - i.swell + if self.vertical { i.size.1 } else { i.size.0 };
        let mut shown = vec![true; self.items.len()];
        let mut left = room + self.gap - 2.0 * self.padding + 1.0 - self.items.iter().map(long).sum::<f32>();
        if self.widget || left >= 0.0 {
            return shown;
        }
        for r in DIVIDER + 1..STAYS {
            for (n, i) in self.items.iter().enumerate().rev().filter(|(_, i)| i.rank == r) {
                if left < 0.0 {
                    shown[n] = false;
                    left += long(i);
                }
            }
        }
        for z in Align::ALL {
            let mut before = false;
            let mut open = None;
            for (n, i) in self.items.iter().enumerate().filter(|(_, i)| i.zone == *z) {
                if i.rank == DIVIDER {
                    shown[n] = before && open.is_none();
                    open = open.or(shown[n].then_some(n));
                } else if shown[n] {
                    (before, open) = (true, None);
                }
            }
            if let Some(n) = open {
                shown[n] = false;
            }
        }
        shown
    }

    fn span(&self, f: impl Fn(&Item) -> bool) -> f32 {
        let (mut n, mut sum) = (0, 0.0);
        for i in self.items.iter().filter(|i| f(i)) {
            sum += if self.vertical { i.size.1 } else { i.size.0 };
            n += 1;
        }
        sum + self.gap * (n as f32 - 1.0).max(0.0)
    }

    pub fn paint(&self, c: &mut Canvas, r: Rect, look: &Look, anim: &Anim) -> Painted {
        let mut p = Painter { look, anim, hits: Vec::new(), module: String::new() };
        let mut boxes = Vec::new();
        let v = self.vertical;
        let (start, total) = if v { (r.y, r.h) } else { (r.x, r.w) };
        let shown = self.fitting(total);
        let items: Vec<&Item> = self.items.iter().zip(&shown).filter(|s| *s.1).map(|s| s.0).collect();
        let one_zone = !self.widget && items.iter().all(|i| i.zone == Align::Center);
        let spans = [Align::Start, Align::Center, Align::End].map(|z| self.span(|i| i.zone == z && items.iter().any(|k| std::ptr::eq(*k, i))));
        let left_end = start + self.padding + if spans[0] > 0.0 { spans[0] + self.gap } else { 0.0 };
        let right_start = start + total - self.padding - if spans[2] > 0.0 { spans[2] + self.gap } else { 0.0 };
        let mut at = [
            start + self.padding,
            if one_zone { start + (total - spans[1]) / 2.0 } else { (start + (total - spans[1]) / 2.0).min(right_start - spans[1]).max(left_end) },
            start + total - self.padding - spans[2],
        ];
        if self.widget {
            at = [start + ((total - self.span(|_| true)) / 2.0).max(self.padding.min(total / 2.0)); 3];
        }
        c.clipped(if self.widget { r } else { r.inset(-60.0) }, |c| {
            for i in &items {
                let z = if self.widget { 0 } else { i.zone.index() };
                let (w, h) = i.size;
                let b = if self.widget {
                    let x = match i.zone {
                        Align::Start => r.x + self.padding,
                        Align::Center => r.cx() - w / 2.0,
                        Align::End => r.right() - self.padding - w,
                    };
                    Rect::new(x, at[z], w, h)
                } else if v {
                    Rect::new(r.cx() - w / 2.0, at[z], w, h)
                } else {
                    Rect::new(at[z], r.cy() - h / 2.0, w, h)
                };
                at[z] += self.gap + if v { h } else { w };
                p.module = i.module.clone();
                let mut inner = b;
                if self.bubbles && i.rank != DIVIDER {
                    i.look.as_ref().unwrap_or(look).paint_panel(c, if v { Rect::new(r.x, b.y, r.w, b.h) } else { Rect::new(b.x, r.y, b.w, r.h) });
                    inner = if v { Rect::new(b.x, b.y + i.inset, b.w, b.h - 2.0 * i.inset) } else { Rect::new(b.x + i.inset, b.y, b.w - 2.0 * i.inset, b.h) };
                }
                p.look = i.look.as_ref().unwrap_or(look);
                i.node.paint(c, inner, &mut p);
                boxes.push((i.module.clone(), b));
            }
        });
        Painted { hits: p.hits, modules: boxes }
    }
}

const HOP: f32 = 0.34;
const HOPS: f32 = 3.0;

#[derive(Clone, Copy, Default)]
struct Spring {
    value: f32,
    speed: f32,
    target: f32,
}

pub struct Anim {
    springs: HashMap<u64, Spring>,
    hops: Vec<(u64, Instant)>,
    last: Instant,
    pub hovered: Option<u64>,
    pub motion: Motion,
    pub rate: f32,
}

impl Default for Anim {
    fn default() -> Self {
        Self { springs: HashMap::new(), hops: Vec::new(), last: Instant::now(), hovered: None, motion: Motion::Glide, rate: 1.0 }
    }
}

impl Anim {
    pub fn new(motion: Motion, rate: f32) -> Self {
        Self { motion, rate, ..Default::default() }
    }
    pub fn get(&self, key: u64) -> f32 {
        self.springs.get(&key).map_or(0.0, |s| s.value)
    }
    pub fn target(&self, key: u64) -> f32 {
        self.springs.get(&key).map_or(0.0, |s| s.target)
    }
    pub fn set(&mut self, key: u64, v: f32) {
        self.springs.insert(key, Spring { value: v, speed: 0.0, target: v });
    }
    pub fn aim(&mut self, key: u64, v: f32) {
        if v == 0.0 && !self.springs.contains_key(&key) {
            return;
        }
        if !self.busy() {
            self.last = Instant::now();
        }
        self.springs.entry(key).or_default().target = v;
    }
    pub fn fling(&mut self, key: u64, from: f32) {
        if self.motion != Motion::None {
            if !self.busy() {
                self.last = Instant::now();
            }
            self.springs.insert(key, Spring { value: from, speed: 0.0, target: 0.0 });
        }
    }
    pub fn hop(&mut self, key: u64) {
        if self.motion != Motion::None {
            self.hops.retain(|h| h.0 != key);
            self.hops.push((key, Instant::now()));
        }
    }
    pub fn height(&self, key: u64) -> f32 {
        let Some((_, from)) = self.hops.iter().find(|h| h.0 == key) else { return 0.0 };
        let t = self.last.saturating_duration_since(*from).as_secs_f32() / HOP;
        if t >= HOPS { 0.0 } else { (t * std::f32::consts::PI).sin().abs() * (1.0 - t / HOPS).powf(0.6) }
    }
    pub fn busy(&self) -> bool {
        !self.hops.is_empty() || self.springs.values().any(|s| s.value != s.target)
    }
    pub fn step(&mut self, now: Instant) -> bool {
        let dt = (now - self.last).as_secs_f32().min(0.05) * self.rate;
        self.last = now;
        self.hops.retain(|h| now.saturating_duration_since(h.1).as_secs_f32() < HOP * HOPS);
        for s in self.springs.values_mut().filter(|s| s.value != s.target) {
            match self.motion {
                Motion::None => s.value = s.target,
                Motion::Glide => s.value += (s.target - s.value) * (1.0 - (-dt * 16.0).exp()),
                Motion::Spring => {
                    for _ in 0..4 {
                        let force = (s.target - s.value) * 420.0 - s.speed * 25.0;
                        s.speed += force * dt / 4.0;
                        s.value += s.speed * dt / 4.0;
                    }
                }
            }
            if (s.value - s.target).abs() < 0.002 && s.speed.abs() < 0.04 {
                s.value = s.target;
                s.speed = 0.0;
            }
        }
        self.springs.retain(|_, s| s.value != 0.0 || s.target != 0.0);
        self.busy()
    }
    pub fn hover(&mut self, key: Option<u64>) -> bool {
        let old = std::mem::replace(&mut self.hovered, key);
        if old == key {
            return false;
        }
        if let Some(k) = old {
            self.aim(k, 0.0);
        }
        if let Some(k) = key {
            self.aim(k, 1.0);
        }
        true
    }
}

pub fn needs(s: &Surface) -> u32 {
    s.modules.iter().filter(|m| m.enabled).fold(0, |n, m| n | modules::needs(m)) | bit::PICTURE & if s.is_edge() { 0 } else { bit::ALL }
}
