use crate::agenda;
use crate::feeds::Feeds;
use crate::gfx::text::{self, Font, Weight};
use crate::gfx::{Canvas, Color, Image, Paint};
use crate::layout;
use crate::model::*;
use crate::store;
use crate::view::{Anim, Look, View};
use crate::win::monitor::Monitor;
use crate::win::power::idle;
use crate::win::surface::Bitmap;
use crate::win::windows as wins;
use crate::window;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{COLORREF, HWND};
use windows::Win32::UI::WindowsAndMessaging::*;

const FADE: Duration = Duration::from_millis(500);
const FAR: i32 = 12;

pub struct Standby {
    pub hwnd: HWND,
    pub dirty: bool,
    others: Vec<HWND>,
    monitor: Monitor,
    base: Image,
    bitmap: Bitmap,
    opened: Instant,
    leaving: Option<Instant>,
    settled: bool,
    shown: bool,
    focused: bool,
    asked: bool,
    early: bool,
    pointer: (i32, i32),
    front: HWND,
}

fn alpha_sheet(h: HWND, alpha: f32) {
    unsafe {
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), (alpha * 255.0) as u8, LWA_ALPHA);
    }
}

impl Standby {
    pub fn open(monitors: &[Monitor], wall: Option<&Image>, asked: bool) -> Option<Self> {
        let monitor = monitors.iter().find(|m| m.primary).or(monitors.first())?.clone();
        let (w, h) = monitor.size();
        let mut bitmap = Bitmap::new(w, h)?;
        let base = backdrop(&mut bitmap, wall, monitor.scale);
        let hwnd = window::create_layered("Luxury standby", true, 0).inspect_err(|e| store::log("standby", e)).ok()?;
        let others: Vec<HWND> = monitors.iter().filter(|m| m.handle != monitor.handle).filter_map(|m| window::create_sheet(WS_EX_TOPMOST, m.bounds).ok()).collect();
        for h in &others {
            alpha_sheet(*h, 0.0);
            unsafe {
                let _ = ShowWindow(*h, SW_SHOWNOACTIVATE);
            }
        }
        unsafe { ShowCursor(false) };
        Some(Self { hwnd, dirty: true, others, monitor, base, bitmap, opened: Instant::now(), leaving: None, settled: false, shown: false, focused: false, asked, early: false, pointer: window::cursor_pos(), front: unsafe { GetForegroundWindow() } })
    }

    pub fn render(&mut self, p: &Profile, how: crate::model::Standby, feeds: &Feeds, minute: u32, now: Instant) {
        let first = !std::mem::replace(&mut self.shown, true);
        self.dirty = false;
        let (base, k) = (&self.base, self.monitor.scale);
        self.bitmap.draw_over(base, k, |c| paint(c, base, p, how, feeds, minute));
        if first {
            self.opened = Instant::now();
        }
        self.present(now);
        if first {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_SHOW);
            }
            wins::take_focus(self.hwnd);
        }
    }

    fn strength(&self, now: Instant) -> f32 {
        let part = |from: Instant| (now.saturating_duration_since(from).as_secs_f32() / FADE.as_secs_f32()).min(1.0);
        match self.leaving {
            Some(t) => 1.0 - part(t),
            None => part(self.opened),
        }
    }

    fn present(&self, now: Instant) {
        let a = self.strength(now);
        let b = self.monitor.bounds;
        self.bitmap.present(self.hwnd, b.left, b.top, self.bitmap.w, self.bitmap.h, (a * 255.0) as u8);
        self.others.iter().for_each(|h| alpha_sheet(*h, a));
    }

    pub fn moving(&self) -> bool {
        !self.settled || self.leaving.is_some()
    }

    pub fn settle(&mut self, now: Instant) {
        if self.moving() {
            self.present(now);
            self.settled = self.strength(now) >= 1.0;
        }
    }

    pub fn leave(&mut self) {
        if self.leaving.is_none() {
            if self.opened.elapsed() > FADE {
                self.leaving = Some(Instant::now());
            } else {
                self.early |= !self.asked;
            }
        }
    }

    pub fn gone(&self, now: Instant) -> bool {
        self.leaving.is_some_and(|t| now.saturating_duration_since(t) >= FADE)
    }

    pub fn watch(&mut self) {
        let (x, y) = window::cursor_pos();
        let moved = (x - self.pointer.0).abs().max((y - self.pointer.1).abs()) > FAR;
        let here = unsafe { GetForegroundWindow() } == self.hwnd;
        self.focused |= here;
        let used = !self.focused && idle() + Duration::from_secs(1) < self.opened.elapsed();
        if moved || used || self.early || (self.focused && !here) {
            self.leave();
        }
    }
}

impl Drop for Standby {
    fn drop(&mut self) {
        unsafe {
            ShowCursor(true);
            if GetForegroundWindow() == self.hwnd && IsWindow(Some(self.front)).as_bool() {
                wins::take_focus(self.front);
            }
        }
        window::destroy(self.hwnd);
        self.others.iter().for_each(|h| window::destroy(*h));
    }
}

pub fn backdrop(bitmap: &mut Bitmap, wall: Option<&Image>, k: f32) -> Image {
    let (w, h) = (bitmap.w, bitmap.h);
    bitmap.draw(w, h, k, |c| {
        let whole = Rect::new(0.0, 0.0, w as f32 / k, h as f32 / k);
        c.fill(whole, 0.0, Color::BLACK);
        if let Some(i) = wall {
            c.image(i, whole, 0.0, 1.0, true);
        }
        c.fill(whole, 0.0, Color::BLACK.with_alpha(0.2));
        let low = Rect::new(0.0, whole.h * 0.55, whole.w, whole.h * 0.45);
        c.fill(low, 0.0, Paint::Linear(Color::BLACK.with_alpha(0.0), Color::BLACK.with_alpha(0.5), 90.0));
    });
    bitmap.copy()
}

fn part(p: &Profile, kind: &str) -> Module {
    p.surfaces.iter().filter(|s| s.enabled).flat_map(|s| &s.modules).find(|m| m.enabled && m.kind == kind).cloned().unwrap_or_else(|| Module::new(kind))
}

fn card(x: Align, y: Align, (w, h): (f32, f32), offset: (f32, f32), mut m: Module) -> Surface {
    m.zone = if m.kind == "media" { Align::Start } else { x };
    Surface { kind: Kind::Widget, anchor_x: x, anchor_y: y, offset_x: offset.0, offset_y: offset.1, width: w, height: h, modules: vec![m], ..Default::default() }
}

fn next(p: &Profile, feeds: &Feeds) -> Option<(String, String)> {
    let now = agenda::now();
    let links: Vec<String> = p.surfaces.iter().filter(|s| s.enabled).flat_map(|s| &s.modules).filter(|m| m.enabled && m.kind == "agenda").flat_map(agenda::links).collect();
    let events = feeds.agendas.iter().filter(|(l, _)| links.contains(l)).flat_map(|(_, a)| a.left(now));
    let first = events.filter(|e| !e.whole && (now..now + agenda::DAY).contains(&e.start)).min_by_key(|e| e.start)?;
    Some((first.title().chars().take(60).collect(), first.when(now, part(p, "clock").on("hours24"))))
}

fn cards(p: &Profile, how: crate::model::Standby, feeds: &Feeds, (w, h): (f32, f32), minute: u32) -> Vec<Surface> {
    let face = how.face;
    let drift = (((minute % 7) as f32 - 3.0) * 6.0, ((minute % 5) as f32 - 2.0) * 5.0);
    let tall = h.min(w * 0.6);
    let mut clock = Module::new("clock");
    clock.set("hours24", part(p, "clock").on("hours24"));
    clock.set("date", "Long");
    clock.set("stack", "Stacked");
    clock.set("order", "Date first");
    clock.set("weight", if matches!(face, Face::Glass | Face::Flip) { "SemiBold" } else { "Light" });
    clock.set("face", if face == Face::Digits { "Digital" } else { Face::LABELS[face.index()] });
    clock.set("size", tall * match face {
        Face::Words => 0.13,
        Face::Flip => 0.24,
        Face::Ring => 0.13,
        _ => 0.3,
    });
    let mut all = vec![card(Align::Center, Align::Center, (w * 0.9, tall * 0.72), (drift.0, drift.1 - h * 0.05), clock)];
    if feeds.media.is_some() {
        let mut m = Module::new("media");
        m.set("layout", "Card");
        m.set("controls", false);
        m.set("width", 220);
        all.push(card(Align::Start, Align::End, (350.0, 104.0), (56.0 + drift.0, 48.0 + drift.1), m));
    }
    if let Some((name, when)) = next(p, feeds).filter(|_| !how.discreet) {
        let (mut m, wide) = (Module::new("text"), (w - 860.0).clamp(240.0, 640.0));
        let (font, when) = (Font { family: p.theme.font.as_str().into(), size: 17.0, weight: Weight::parse(m.str("weight")), tracking: 0.0 }, format!("  \u{B7}  {when}"));
        let room = wide - 32.0 - text::measure(&when, &font, 1.0, None).0;
        m.set("text", text::fit(&name, &font, 1.0, room) + &when);
        m.set("size", 17);
        all.push(card(Align::Center, Align::End, (wide, 40.0), (drift.0, if w < 1080.0 { 164.0 } else { 56.0 } + drift.1), m));
    }
    let weather = part(p, "weather");
    if feeds.weather.contains_key(weather.str("city").trim()) {
        let mut s = card(Align::End, Align::End, (300.0, 210.0), (56.0 - drift.0, 48.0 + drift.1), weather);
        if p.theme.blur == Blur::Liquid {
            s.modules[0].zone = Align::Center;
        }
        all.push(s);
    }
    all
}

pub fn paint(c: &mut Canvas, base: &Image, p: &Profile, how: crate::model::Standby, feeds: &Feeds, minute: u32) {
    let k = c.scale;
    let screen = Rect::new(0.0, 0.0, base.w as f32 / k, base.h as f32 / k);
    let mut theme = p.theme.clone();
    (theme.text, theme.muted) = ("#FFFFFF".into(), "#D9DAE0".into());
    let anim = Anim::default();
    for (i, s) in cards(p, how, feeds, (screen.w, screen.h), minute).iter().enumerate() {
        let mut look = Look::of(s, &theme);
        let bare = i == 0 || look.blur != Blur::Liquid;
        if bare {
            (look.opacity, look.border_width, look.shadow) = (0.0, 0.0, 0.0);
        }
        look.lift = true;
        let view = View::build(s, &look, feeds, &anim, k, false);
        let r = layout::place(s, screen, view.natural);
        if !bare {
            look.paint_panel(c, r);
        }
        view.paint(c, r, &look, &anim);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_calendar_on_the_desktop_is_shown() {
        let mut own = Module::new("agenda");
        own.set("link", "mine");
        let mut p = Profile { surfaces: vec![Surface { modules: vec![own], ..Default::default() }], ..Default::default() };
        let mut f = Feeds::sample();
        let now = agenda::now();
        let one = |start: i64, whole: bool, name: &str| agenda::Event { start, end: start + 30, whole, name: name.into(), place: String::new() };
        assert!(next(&p, &f).is_none());
        let events = vec![one(now - 5, false, "Running"), one(now + 1, true, "Holiday"), one(now + 90, false, "Later"), one(now + 20, false, "Soon"), one(now + 3000, false, "Far")];
        f.agendas.insert("mine".into(), agenda::Agenda { events, known: true, lost: 0 });
        assert_eq!(next(&p, &f).unwrap().0, "Soon");
        p.surfaces[0].enabled = false;
        assert!(next(&p, &f).is_none());
    }
}
