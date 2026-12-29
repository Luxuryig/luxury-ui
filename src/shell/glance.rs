use super::popup::floating;
use super::seen::Seen;
use crate::lang::{fill, tr};
use crate::feeds::Feeds;
use crate::gfx::glass::Behind;
use crate::gfx::text::Weight;
use crate::gfx::{Color, Image};
use crate::model::*;
use crate::modules::note;
use crate::view::*;
use crate::win::monitor::Monitor;
use crate::win::surface::Bitmap;
use crate::window;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::*;

const HIGH: f32 = 54.0;
const WIDEST: f32 = 380.0;
const SHOWN: u64 = 1;
const LEVEL: u64 = 2;
const WIDE: u64 = 3;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum News {
    Volume,
    Song,
    Power,
    Low,
    Timer,
    Plan,
    Soon,
    Hears,
    Awake,
    Above,
    Below,
    Hidden,
    Busy,
    Stuck,
    Color,
}

impl News {
    fn lasts(self) -> Duration {
        Duration::from_millis(match self {
            News::Volume => 1500,
            News::Low => 6000,
            News::Hidden => 8000,
            News::Timer | News::Plan | News::Soon => 12_000,
            _ => 3500,
        })
    }

    fn asks(self) -> bool {
        matches!(self, News::Timer | News::Plan | News::Hidden)
    }

    fn weight(self) -> u8 {
        match self {
            News::Plan => 3,
            News::Timer | News::Soon => 2,
            News::Hidden | News::Low | News::Volume | News::Busy | News::Stuck => 1,
            _ => 0,
        }
    }
}

pub struct Glance {
    pub dirty: bool,
    pub news: News,
    pub hwnd: HWND,
    hits: Vec<Hit>,
    until: Instant,
    anim: Anim,
    look: Look,
    monitor: Monitor,
    bottom: bool,
    origin: (i32, i32),
    bitmap: Bitmap,
    seen: Seen,
}

impl Glance {
    pub fn open(news: News, theme: &Theme, monitor: &Monitor, place: GlancePlace) -> Option<Self> {
        let hwnd = window::create_sheet(WS_EX_TOPMOST | WS_EX_TRANSPARENT, monitor.bounds).inspect_err(|e| crate::store::log("glance", e)).ok()?;
        let mut g = Self::with(hwnd, news, theme, monitor, place)?;
        window::see_through(hwnd, !news.asks());
        let b = &g.bitmap;
        g.seen.show(&mut g.look, g.origin, (b.w, b.h), monitor);
        unsafe {
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        Some(g)
    }

    fn with(hwnd: HWND, news: News, theme: &Theme, monitor: &Monitor, place: GlancePlace) -> Option<Self> {
        let mut look = floating(&Look::new(theme));
        if look.radius >= 6.0 {
            look.radius = HIGH / 2.0;
        }
        let (k, pad, b) = (monitor.scale, look.margin(), monitor.work);
        let (w, h) = (((WIDEST + 2.0 * pad) * k).ceil() as i32, ((HIGH + 2.0 * pad) * k).ceil() as i32);
        let gap = ((16.0 - pad) * k) as i32;
        let bottom = place == GlancePlace::Bottom;
        let origin = ((b.left + b.right - w) / 2, if bottom { b.bottom - h - gap } else { b.top + gap });
        let anim = Anim::new(look.motion, look.speed);
        Some(Self { dirty: true, news, hwnd, hits: Vec::new(), until: Instant::now() + news.lasts(), anim, look, monitor: monitor.clone(), bottom, origin, bitmap: Bitmap::new(w, h)?, seen: Seen::default() })
    }

    pub fn picture(news: News, theme: &Theme, monitor: &Monitor, feeds: &Feeds, place: GlancePlace, behind: impl Fn((i32, i32), (i32, i32)) -> Option<Rc<Behind>>) -> Option<(Image, (i32, i32))> {
        let mut g = Self::with(HWND::default(), news, theme, monitor, place)?;
        g.seen.behind = behind((g.bitmap.w, g.bitmap.h), g.origin);
        g.paint(feeds, true);
        Some((g.bitmap.copy(), g.origin))
    }

    pub fn tell(&mut self, news: News) {
        self.news = news;
        self.until = Instant::now() + news.lasts();
        self.dirty = true;
        self.hits.clear();
        window::see_through(self.hwnd, !news.asks());
    }

    pub fn stays_over(&self, news: News) -> bool {
        let equal = news != self.news && matches!(self.news, News::Timer | News::Soon) && news.weight() == self.news.weight();
        (self.news.asks() || self.news == News::Soon) && self.until > Instant::now() && (equal || news.weight() < self.news.weight())
    }

    pub fn reminds(&self) -> bool {
        self.news == News::Soon && self.until > Instant::now()
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<&Hit> {
        if self.until <= Instant::now() {
            return None;
        }
        let k = self.monitor.scale;
        self.hits.iter().find(|h| h.rect.contains(x as f32 / k, y as f32 / k))
    }

    pub fn point(&mut self, at: Option<(i32, i32)>) {
        let key = at.and_then(|(x, y)| self.hit(x, y)).map(|h| h.key);
        self.dirty |= self.anim.hover(key);
    }

    pub fn leave(&mut self) {
        self.until = Instant::now();
    }

    pub fn fits(&self, monitor: &Monitor) -> bool {
        self.monitor == *monitor
    }

    pub fn moving(&self) -> bool {
        self.dirty || self.anim.busy()
    }

    pub fn wakes(&self) -> Instant {
        self.until
    }

    pub fn step(&mut self, feeds: &Feeds, now: Instant) -> bool {
        if self.news == News::Song && feeds.media.is_none() {
            self.until = self.until.min(now);
        }
        let leaving = now >= self.until;
        if leaving && self.anim.target(SHOWN) != 0.0 {
            self.anim.aim(SHOWN, 0.0);
        }
        if !self.moving() {
            return !leaving;
        }
        self.anim.step(now);
        self.paint(feeds, !leaving);
        let t = self.anim.get(SHOWN).clamp(0.0, 1.0);
        let shift = ((1.0 - t) * 18.0 * self.monitor.scale) as i32;
        let (x, y) = self.origin;
        self.bitmap.present(self.hwnd, x, if self.bottom { y + shift } else { y - shift }, self.bitmap.w, self.bitmap.h, (t * 255.0) as u8);
        !(leaving && t <= 0.0)
    }

    fn aim(&mut self, key: u64, v: f32) {
        if self.anim.get(key) == 0.0 {
            self.anim.set(key, v);
        } else if self.anim.target(key) != v {
            self.anim.aim(key, v);
        }
    }

    fn paint(&mut self, feeds: &Feeds, stay: bool) {
        self.dirty = false;
        let k = self.monitor.scale;
        let level = if feeds.volume.muted { 0.0 } else { feeds.volume.level };
        self.aim(LEVEL, level.max(0.001));
        let node = self.content(feeds);
        let want = node.size(k).0.min(WIDEST);
        if want > 0.0 {
            self.aim(WIDE, want / WIDEST);
        }
        if stay {
            self.anim.aim(SHOWN, 1.0);
        }
        let pad = self.look.margin();
        let wide = if self.hwnd.is_invalid() { want } else { (self.anim.get(WIDE) * WIDEST).clamp(HIGH, WIDEST) };
        let r = Rect::new(pad + (WIDEST - wide) / 2.0, pad, wide, HIGH);
        let (look, anim, behind) = (&self.look, &self.anim, self.seen.behind.clone());
        let mut p = Painter { look, anim, hits: Vec::new(), module: String::new() };
        let (w, h) = (self.bitmap.w, self.bitmap.h);
        self.bitmap.draw(w, h, k, |c| {
            c.behind = behind;
            look.paint_panel(c, r);
            let clip = c.push_clip(r);
            let tall = node.size(k).1;
            node.paint(c, Rect::new(r.cx() - want / 2.0, r.cy() - tall / 2.0, want, tall), &mut p);
            c.pop_clip(clip);
        });
        self.hits = p.hits;
    }

    fn content(&self, feeds: &Feeds) -> Node {
        let (l, k) = (&self.look, self.monitor.scale);
        let size = l.size.max(13.0);
        let answer = |name: &str, act: Act| {
            let words = text(name, l.font(size - 0.5, Weight::SemiBold), l.text).pad(13.0, 7.0);
            Node::Under { color: l.text.with_alpha(0.12), round: 16.0, kid: Box::new(words) }.press(key_of(name), act)
        };
        match self.news {
            News::Volume => {
                let v = feeds.volume;
                let glyph = match v.level {
                    _ if v.muted || v.level <= 0.0 => "\u{E74F}",
                    x if x < 0.34 => "\u{E993}",
                    x if x < 0.67 => "\u{E994}",
                    _ => "\u{E995}",
                };
                let (track, fill) = (l.text.with_alpha(0.16), if v.muted { l.muted.into() } else { l.gradient(0.0) });
                let at = self.anim.get(LEVEL).clamp(0.0, 1.0);
                let bar = fixed(178.0, 20.0, move |g, r| {
                    let b = Rect::new(r.x, r.cy() - 3.0, r.w, 6.0);
                    g.fill(b, 3.0, track);
                    if at > 0.002 {
                        g.fill(Rect::new(b.x, b.y, (b.w * at).max(6.0), 6.0), 3.0, fill);
                    }
                });
                let number = text(format!("{:.0}", v.level * 100.0), l.number(size + 1.0, Weight::SemiBold), if v.muted { l.muted } else { l.text }).min(30.0);
                row(14.0, vec![icon(glyph, 18.0, l.text), bar, number]).pad(20.0, 0.0)
            }
            News::Song => {
                let Some(track) = &feeds.media else { return row(0.0, Vec::new()) };
                let side = 38.0;
                let round = if l.radius < 6.0 { l.radius } else { 11.0 };
                let (cover, tile, ink) = (feeds.cover.clone(), l.gradient(45.0), l.accent.readable());
                let face = fixed(side, side, move |g, r| match &cover {
                    Some(i) => g.image(i, r, round, 1.0, true),
                    None => {
                        g.fill(r, round, tile);
                        note(g, r.inset(11.0), ink);
                    }
                });
                let mut words = vec![text(&track.title, l.font(size, Weight::SemiBold), l.text).capped(k, 270.0)];
                if !track.artist.is_empty() {
                    words.push(text(&track.artist, l.font(size - 1.5, Weight::Regular), l.muted).capped(k, 270.0));
                }
                row(12.0, vec![face, column(1.0, Align::Start, words), fixed(8.0, 1.0, |_, _| {})]).pad(8.0, 0.0)
            }
            News::Timer | News::Plan => {
                let plan = feeds.plan.filter(|_| self.news == News::Plan);
                let (disc, ink) = (l.gradient(45.0), l.accent.readable());
                let bell = fixed(34.0, 34.0, move |g, r| {
                    g.fill(r, 17.0, disc);
                    g.text_center(if plan.is_some() { "\u{E7E8}" } else { "\u{EA8F}" }, &crate::gfx::Font::new(ICONS, 16.0), r, ink);
                });
                let name = if let Some((p, _)) = plan { fill("{} in a minute", &[tr(super::tricks::deed(p))]) } else if feeds.rang.is_empty() { tr("Your timer").to_string() } else { feeds.rang.chars().take(1).flat_map(char::to_uppercase).chain(feeds.rang.chars().skip(1)).collect() };
                let words = vec![text(name, l.font(size, Weight::SemiBold), l.text).capped(k, if plan.is_some() || feeds.naps { 200.0 } else { 250.0 }), text(if plan.is_some() { tr("Save your work first") } else { tr("Time is up") }, l.font(size - 1.5, Weight::Regular), l.muted)];
                let mut parts = vec![bell, column(1.0, Align::Start, words)];
                match plan {
                    Some(_) => parts.push(answer(tr("Cancel"), Act::CancelPlan)),
                    None if feeds.naps => parts.push(answer(tr("5 more min"), Act::Snooze)),
                    None => parts.push(fixed(10.0, 1.0, |_, _| {})),
                }
                row(12.0, parts).pad(10.0, 0.0)
            }
            News::Soon => {
                let (disc, ink) = (l.gradient(45.0), l.accent.readable());
                let glyph = feeds.due.2;
                let badge = fixed(34.0, 34.0, move |g, r| {
                    g.fill(r, 17.0, disc);
                    g.text_center(glyph, &crate::gfx::Font::new(ICONS, 16.0), r, ink);
                });
                let words = vec![text(&feeds.due.0, l.font(size, Weight::SemiBold), l.text).capped(k, 280.0), text(&feeds.due.1, l.font(size - 1.5, Weight::Regular), l.muted).capped(k, 280.0)];
                row(12.0, vec![badge, column(1.0, Align::Start, words), fixed(10.0, 1.0, |_, _| {})]).pad(10.0, 0.0)
            }
            News::Color => {
                let c = Color::hex(&feeds.color);
                let edge = l.text.with_alpha(0.3);
                let badge = fixed(34.0, 34.0, move |g, r| {
                    g.fill(r, 17.0, c);
                    g.stroke(r, 17.0, 1.0, edge);
                });
                let words = vec![text(feeds.color.clone(), l.font(size, Weight::SemiBold), l.text), text(tr("Copied. Paste it anywhere"), l.font(size - 1.5, Weight::Regular), l.muted)];
                row(12.0, vec![badge, column(1.0, Align::Start, words), fixed(10.0, 1.0, |_, _| {})]).pad(10.0, 0.0)
            }
            News::Hears | News::Awake | News::Above | News::Below | News::Hidden | News::Busy | News::Stuck => {
                let mic = self.news == News::Hears;
                let pin = matches!(self.news, News::Above | News::Below);
                let on = if mic { feeds.hears == Some(true) } else if pin { self.news == News::Above } else { feeds.awake && self.news == News::Awake };
                let gone = self.news == News::Hidden;
                let glyph = if gone { "\u{ED1A}" } else if self.news == News::Busy { "\u{E70F}" } else if self.news == News::Stuck { "\u{E783}" } else if mic { "\u{E720}" } else if pin { if on { "\u{E74A}" } else { "\u{E74B}" } } else { "\u{EC32}" };
                let (disc, ink) = if on { (l.gradient(45.0), l.accent.readable()) } else { (l.text.with_alpha(0.16).into(), l.text) };
                let badge = fixed(34.0, 34.0, move |g, r| {
                    g.fill(r, 17.0, disc);
                    g.text_center(glyph, &crate::gfx::Font::new(ICONS, 16.0), r, ink);
                });
                let (name, note) = match (mic, on) {
                    _ if self.news == News::Busy => (tr("Close the Luxury UI window first"), tr("Then click here again")),
                    _ if self.news == News::Stuck => (tr("That did not work"), tr("Click a window first, then try again")),
                    _ if gone => (tr("Widget hidden"), tr("Customize brings it back")),
                    _ if mic && feeds.hears.is_none() => (tr("No microphone"), tr("Nothing to turn on or off")),
                    _ if pin && on => (tr("Stays on top"), tr("Do it again to let it go")),
                    _ if pin => (tr("No longer on top"), tr("Other windows can cover it")),
                    (true, true) => (tr("Microphone is on"), tr("Others can hear you")),
                    (true, false) => (tr("Microphone is off"), tr("Nobody can hear you")),
                    (false, true) => (tr("Staying awake"), tr("The screen stays on")),
                    (false, false) => (tr("Sleeps as usual"), tr("The screen may turn off")),
                };
                let words = vec![text(name, l.font(size, Weight::SemiBold), l.text), text(note, l.font(size - 1.5, Weight::Regular), l.muted)];
                let last = if gone { answer(tr("Undo"), Act::Unhide) } else { fixed(10.0, 1.0, |_, _| {}) };
                row(12.0, vec![badge, column(1.0, Align::Start, words), last]).pad(10.0, 0.0)
            }
            News::Power | News::Low => {
                let Some(b) = feeds.battery else { return row(0.0, Vec::new()) };
                let light = l.text.luma() > 0.5;
                let green = if light { Color::rgb(0x5BE08A) } else { Color::rgb(0x1E9E4A) };
                let red = if light { Color::rgb(0xFF7A6B) } else { Color::rgb(0xC9352B) };
                let low = !b.charging && b.level <= 0.2;
                let (level, edge, ink) = (b.level.clamp(0.0, 1.0), l.text.with_alpha(0.5), if b.charging { green } else if low { red } else { l.text });
                let cell = || fixed(30.0, 16.0, move |g, r| {
                    let body = Rect::new(r.x, r.y + 1.0, 26.0, 14.0);
                    g.stroke(body, 4.5, 1.2, edge);
                    g.fill(Rect::new(body.right() + 1.2, r.cy() - 2.5, 1.8, 5.0), 0.9, edge);
                    let inner = body.inset(2.6);
                    g.fill(Rect { w: (inner.w * level).max(2.0), ..inner }, 2.4, ink);
                });
                let name = match b.charging {
                    true => tr("Charging"),
                    false if self.news == News::Low => tr("Battery is low"),
                    false => tr("On battery"),
                };
                let left = b.minutes.filter(|m| self.news == News::Low && *m > 0).map_or(String::new(), |m| if m < 60 { format!(", {}", fill("{} min left", &[&m.to_string()])) } else { format!(", {}", fill("{} h {} min left", &[&(m / 60).to_string(), &(m % 60).to_string()])) });
                let line = |left: &str| {
                    let share = text(format!("{:.0}%{left}", b.level * 100.0), l.number(size, Weight::SemiBold), l.muted);
                    row(14.0, vec![cell(), text(name, l.font(size, Weight::SemiBold), l.text), share]).pad(20.0, 0.0)
                };
                let whole = line(&left);
                if whole.size(k).0 > WIDEST { line("") } else { whole }
            }
        }
    }
}

impl Drop for Glance {
    fn drop(&mut self) {
        window::destroy(self.hwnd);
    }
}
