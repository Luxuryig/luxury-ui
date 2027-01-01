use crate::gfx::text::{Weight, fit, has_rtl, measure, places, rtl};
use crate::gfx::{Canvas, Color, Font, Paint};
use crate::lang::{english, tr};
use crate::model::{Motion, Rect};
use crate::view::{Anim, ICONS, key_of};
use crate::win::{clipboard, hotkey};
use crate::window;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{IDC_ARROW, IDC_HAND, IDC_IBEAM, IDC_SIZEWE};
use windows::core::PCWSTR;

pub const INK: Color = Color::rgb(0xF6F0F1);
pub const MUTED: Color = Color::rgb(0xAEA1A6);
pub const FAINT: Color = Color::rgb(0x7F7378);
pub const SOLID: Color = Color::rgb(0x1F191C);
pub const BASE: Color = Color::rgb(0x141012);
pub const TEXT: &str = "Segoe UI Variable Text";
pub const TITLE: &str = "Segoe UI Variable Display";
pub const DIGITS: &str = "Bahnschrift";
const BESIDE: f32 = 0.44;

#[derive(Clone, Copy, Default, Debug)]
pub struct Input {
    pub x: f32,
    pub y: f32,
    pub down: bool,
    pub up: bool,
    pub held: bool,
    pub double: bool,
    pub wheel: f32,
    pub key: Option<u16>,
    pub ch: Option<char>,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

#[derive(Clone, Default)]
struct Edit {
    id: u64,
    text: Vec<char>,
    caret: usize,
    anchor: usize,
    left: f32,
    down: f32,
}

impl Edit {
    fn range(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }
    fn replace(&mut self, with: &str) {
        let (a, b) = self.range();
        let new: Vec<char> = with.chars().collect();
        self.caret = a + new.len();
        self.anchor = self.caret;
        self.text.splice(a..b, new);
    }
    fn go(&mut self, to: usize, keep: bool) {
        self.caret = to.min(self.text.len());
        if !keep {
            self.anchor = self.caret;
        }
    }
}

pub enum Overlay {
    List { id: u64, at: Rect, options: Vec<String>, current: usize, top: f32, filter: String, fonts: bool },
    Color { id: u64, at: Rect, hsv: (f32, f32, f32), alpha: f32, with_alpha: bool },
}

#[derive(Clone)]
pub enum Picked {
    Index(usize, String),
    Color(Color),
}

pub struct Kit {
    pub anim: Anim,
    pub accent: Color,
    pub ink: Color,
    pub focus: u64,
    pub ring: bool,
    pub active: u64,
    pub overlay: Option<Overlay>,
    pub overlay_rect: Rect,
    pub modal: bool,
    pub scroll: HashMap<u64, f32>,
    pub tall: HashMap<u64, f32>,
    pub again: bool,
    pub dropper: Option<(u64, f32)>,
    pub cursor: PCWSTR,
    pub tip: Option<(String, Rect)>,
    pub reveal: bool,
    pub shown_at: Option<Rect>,
    pub seek: Option<(&'static str, bool)>,
    grab: f32,
    hot: Option<u64>,
    order: Vec<u64>,
    zones: Vec<(u64, Rect)>,
    edit: Option<Edit>,
    picked: Option<(u64, Picked)>,
    capture_keys: u64,
}

impl Default for Kit {
    fn default() -> Self {
        Self {
            anim: Anim::new(Motion::Glide, 1.2),
            accent: Color::rgb(0xF08CA6),
            ink: INK,
            focus: 0,
            ring: false,
            active: 0,
            overlay: None,
            overlay_rect: Rect::default(),
            modal: false,
            scroll: HashMap::new(),
            tall: HashMap::new(),
            again: false,
            dropper: None,
            cursor: IDC_ARROW,
            tip: None,
            reveal: false,
            shown_at: None,
            seek: None,
            grab: 0.0,
            hot: None,
            order: Vec::new(),
            zones: Vec::new(),
            edit: None,
            picked: None,
            capture_keys: 0,
        }
    }
}

impl Kit {
    pub fn typing(&self) -> bool {
        self.edit.is_some() || self.capture_keys != 0
    }
    pub fn recording(&self) -> bool {
        self.capture_keys != 0
    }
    pub fn settled(&self, x: f32, y: f32) -> bool {
        self.overlay.is_none() && self.anim.hovered == self.zones.iter().rev().find(|z| z.1.contains(x, y)).map(|z| z.0)
    }
    pub fn write_in(&mut self, id: u64, text: &str) {
        let text: Vec<char> = text.chars().collect();
        let n = text.len();
        self.edit = Some(Edit { id, text, caret: n, anchor: n, ..Default::default() });
        self.focus = id;
    }
    pub fn show_color(&mut self, of: u64, c: Color) {
        if let Some(Overlay::Color { id, hsv, .. }) = &mut self.overlay
            && *id == of
        {
            *hsv = c.to_hsv();
        }
        self.picked = Some((of, Picked::Color(c)));
    }
    pub fn type_in(&mut self, id: u64) {
        self.stop_typing();
        (self.focus, self.ring, self.again) = (id, true, true);
    }
    pub fn ring_on_other(&self, id: u64) -> bool {
        self.ring && self.focus != id && self.focus != 0
    }
    pub fn stop_typing(&mut self) {
        self.edit = None;
        self.capture_keys = 0;
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Plain,
    Primary,
    Quiet,
    Danger,
}

pub struct Ui<'u, 'c> {
    pub c: &'u mut Canvas<'c>,
    pub k: &'u mut Kit,
    pub i: Input,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub layer: u8,
    pub within: bool,
}

pub fn plain(s: &str) -> String {
    format!("\u{200B}{s}")
}

pub fn own(s: &str) -> &str {
    tr(s.trim_end_matches('\u{200B}'))
}

pub fn body(size: f32) -> Font {
    Font::new(TEXT, size)
}
pub fn strong(size: f32) -> Font {
    Font::new(TEXT, size).weight(Weight::SemiBold)
}
pub fn title(size: f32) -> Font {
    Font::new(TITLE, size).weight(Weight::SemiBold)
}
pub fn digits(size: f32) -> Font {
    Font::new(DIGITS, size)
}

impl<'u, 'c> Ui<'u, 'c> {
    pub fn new(c: &'u mut Canvas<'c>, k: &'u mut Kit, i: Input) -> Self {
        k.order.clear();
        k.zones.clear();
        k.cursor = IDC_ARROW;
        k.tip = None;
        Self { c, k, i, x: 0.0, y: 0.0, w: 0.0, layer: 0, within: false }
    }

    pub fn finish(&mut self) {
        let hot = self.k.hot.take();
        self.k.anim.hover(hot);
        if self.i.down && self.k.active == 0 && !self.k.order.is_empty() {
            self.k.focus = 0;
            self.k.ring = false;
        }
        if self.i.key == Some(VK_TAB.0) && !self.k.order.is_empty() {
            let n = self.k.order.len();
            let at = self.k.order.iter().position(|o| *o == self.k.focus);
            let next = match (at, self.i.shift) {
                (Some(i), false) => (i + 1) % n,
                (Some(i), true) => (i + n - 1) % n,
                (None, false) => 0,
                (None, true) => n - 1,
            };
            self.k.focus = self.k.order[next];
            self.k.ring = true;
            self.k.reveal = true;
            self.k.stop_typing();
            self.k.again = true;
        }
        if self.i.up {
            self.k.active = 0;
        }
        if self.i.down || self.i.key.is_some() {
            self.k.seek = None;
        }
    }

    fn blocked(&self) -> bool {
        let over = self.k.overlay.is_some() && self.layer < 2;
        over || (self.k.modal && self.layer < 1)
    }

    pub fn over(&self, r: Rect) -> bool {
        !self.blocked() && r.contains(self.i.x, self.i.y) && self.c.sees(self.i.x, self.i.y)
    }

    pub fn press(&mut self, id: u64, r: Rect) -> bool {
        let over = self.over(r);
        if !self.blocked() {
            self.k.order.push(id);
            self.k.zones.push((id, self.c.shown(r)));
            if self.k.reveal && self.k.focus == id {
                self.k.shown_at = Some(r);
            }
        }
        if over && (self.k.active == 0 || self.k.active == id) {
            self.k.hot = Some(id);
            self.k.cursor = IDC_HAND;
        }
        if over && self.i.down {
            self.k.active = id;
            self.k.focus = id;
            self.k.ring = false;
            if self.k.edit.as_ref().is_some_and(|e| e.id != id) {
                self.k.edit = None;
            }
        }
        let keyed = !self.blocked() && self.k.ring && self.k.focus == id && matches!(self.i.key.map(VIRTUAL_KEY), Some(VK_RETURN | VK_SPACE));
        (over && self.i.up && self.k.active == id) || keyed
    }

    pub fn heat(&self, id: u64) -> f32 {
        self.k.anim.get(id).clamp(0.0, 1.0)
    }

    pub fn ring(&mut self, id: u64, r: Rect, radius: f32) {
        if self.k.ring && self.k.focus == id {
            let a = self.k.accent;
            self.c.stroke(r.inset(-3.0), radius + 3.0, 1.5, a);
        }
    }

    pub fn write(&mut self, s: &str, f: &Font, x: f32, y: f32, p: impl Into<Paint>) -> f32 {
        self.c.text(s, f, x, y, p).0
    }

    fn sought(&mut self, s: &str, r: Rect) {
        if let Some((_, new)) = self.k.seek.as_mut().filter(|k| k.0 == s && self.within) {
            if std::mem::take(new) {
                self.k.shown_at = Some(Rect::new(r.x, r.y, r.w, r.h + 200.0));
            }
            let (row, a) = (Rect::new(self.x - 6.0, r.y - 3.0, self.w + 12.0, r.h + 6.0), self.k.accent);
            self.c.fill(row, 8.0, a.with_alpha(0.16));
            self.c.stroke(row, 8.0, 1.2, a.with_alpha(0.7));
        }
    }

    pub fn line(&mut self, s: &str, f: &Font, r: Rect, p: impl Into<Paint>) {
        self.sought(s, r);
        let (s, k) = (own(s), self.c.scale);
        let small = |by: f32| Font { size: f.size * by, ..f.clone() };
        let tight = [1.0, 0.94, 0.88].iter().map(|by| small(*by)).find(|f| measure(s, f, k, None).0 <= r.w);
        self.name(s, &tight.unwrap_or_else(|| small(0.88)), r, p);
    }

    pub fn name(&mut self, s: &str, f: &Font, r: Rect, p: impl Into<Paint>) {
        let t = fit(s, f, self.c.scale, r.w);
        let h = measure(&t, f, self.c.scale, None).1;
        self.c.text(&t, f, r.x, r.cy() - h / 2.0, p);
    }

    pub fn middle(&mut self, s: &str, f: &Font, r: Rect, p: impl Into<Paint>) {
        self.sought(s, r);
        let s = own(s);
        let wide = measure(s, f, self.c.scale, None).0;
        let f = Font { size: f.size * (r.w / wide.max(1.0)).clamp(0.8, 1.0), ..f.clone() };
        let t = fit(s, &f, self.c.scale, r.w);
        self.c.text_center(&t, &f, r, p);
    }

    pub fn wrapped(&mut self, s: &str, f: &Font, p: impl Into<Paint>) {
        let (x, y, w) = (self.x, self.y, self.w);
        let h = self.c.text_in(own(s), f, x, y, Some(w), p).1;
        self.y += h + 8.0;
    }

    pub fn glyph(&mut self, g: &str, size: f32, r: Rect, p: impl Into<Paint>) {
        self.c.text_center(g, &Font::new(ICONS, size), r, p);
    }

    pub fn heading(&mut self, s: &str) {
        self.y += 10.0;
        let (x, y, w) = (self.x, self.y, self.w);
        self.line(s, &strong(13.0), Rect::new(x, y, w, 20.0), INK);
        self.y += 28.0;
    }

    pub fn gap(&mut self, h: f32) {
        self.y += h;
    }

    pub fn slot(&mut self, h: f32) -> Rect {
        let r = Rect::new(self.x, self.y, self.w, h);
        self.y += h + 8.0;
        r
    }

    pub fn button_at(&mut self, id: u64, r: Rect, icon: &str, label: &str, tone: Tone) -> bool {
        let hit = self.press(id, r);
        let (h, a) = (self.heat(id), self.k.accent);
        let down = self.k.active == id && self.over(r);
        let r2 = if down { r.shift(0.0, 1.0) } else { r };
        let ink = match tone {
            Tone::Primary => {
                self.c.fill(r2, 11.0, a.mix(Color::WHITE, 0.14 * h));
                a.readable()
            }
            Tone::Plain => {
                self.c.fill(r2, 11.0, INK.with_alpha(0.08 + 0.06 * h));
                INK
            }
            Tone::Quiet => {
                self.c.fill(r2, 11.0, INK.with_alpha(0.08 * h));
                MUTED.mix(INK, h)
            }
            Tone::Danger => {
                self.c.fill(r2, 11.0, Color::rgb(0xE5484D).with_alpha(0.16 + 0.14 * h));
                Color::rgb(0xFF9EA0)
            }
        };
        let (label, room) = (own(label), r.w - if icon.is_empty() { 12.0 } else { 34.0 });
        let wide = measure(label, &strong(13.0), self.c.scale, None).0;
        let font = strong(if english() { 13.0 } else { 13.0 * (room / wide.max(1.0)).clamp(0.84, 1.0) });
        let label = fit(label, &font, self.c.scale, room);
        let tw = if label.is_empty() { 0.0 } else { measure(&label, &font, self.c.scale, None).0 };
        let iw = if icon.is_empty() { 0.0 } else { 16.0 };
        let gap = if tw > 0.0 && iw > 0.0 { 8.0 } else { 0.0 };
        let x = r2.cx() - (tw + iw + gap) / 2.0;
        if iw > 0.0 {
            self.glyph(icon, 14.0, Rect::new(x, r2.y, iw, r2.h), ink);
        }
        if tw > 0.0 {
            self.name(&label, &font, Rect::new(x + iw + gap, r2.y, tw + 1.0, r2.h), ink);
        }
        self.ring(id, r, 11.0);
        hit
    }

    pub fn button(&mut self, icon: &str, label: &str, tone: Tone) -> bool {
        let id = key_of(&("button", label));
        let r = self.slot(36.0);
        self.sought(label, r);
        self.button_at(id, r, icon, label, tone)
    }

    pub fn buttons(&mut self, list: &[(&str, &str, Tone)]) -> Option<usize> {
        let r = self.slot(36.0);
        let w = (r.w - 8.0 * (list.len() as f32 - 1.0)) / list.len() as f32;
        let mut hit = None;
        for (i, (icon, label, tone)) in list.iter().enumerate() {
            let b = Rect::new(r.x + i as f32 * (w + 8.0), r.y, w, r.h);
            self.sought(label, b);
            if self.button_at(key_of(&("buttons", label, i)), b, icon, label, *tone) {
                hit = Some(i);
            }
        }
        hit
    }

    pub fn more(&mut self, label: &str) -> bool {
        let id = key_of(&("more", label));
        let r = self.slot(40.0);
        let hit = self.press(id, r);
        self.c.fill(r, 12.0, INK.with_alpha(0.06 + 0.06 * self.heat(id)));
        self.line(label, &strong(13.0), Rect::new(r.x + 16.0, r.y, r.w - 52.0, r.h), INK);
        self.glyph("\u{E76C}", 10.0, Rect::new(r.right() - 32.0, r.y, 20.0, r.h), MUTED);
        self.ring(id, r, 12.0);
        hit
    }

    pub fn tip(&mut self, id: u64, r: Rect, text: &str) {
        if self.k.hot == Some(id) {
            self.k.tip = Some((own(text).into(), r));
        }
    }

    pub fn toggle(&mut self, label: &str, v: &mut bool) -> bool {
        let id = key_of(&("toggle", label));
        let r = self.slot(28.0);
        let hit = self.press(id, r);
        if hit {
            *v = !*v;
        }
        self.k.anim.aim(id ^ 1, *v as u8 as f32);
        let (t, a) = (self.k.anim.get(id ^ 1), self.k.accent);
        self.line(label, &body(13.0), Rect::new(r.x, r.y, r.w - 52.0, r.h), INK);
        let s = Rect::new(r.right() - 40.0, r.cy() - 11.0, 40.0, 22.0);
        self.c.fill(s, 11.0, INK.with_alpha(0.14 + 0.05 * self.heat(id)).mix(a, t));
        let knob = Rect::new(s.x + 3.0 + 18.0 * t, s.y + 3.0, 16.0, 16.0);
        self.c.fill(knob, 8.0, Color::WHITE.mix(a.readable(), t));
        self.ring(id, s, 11.0);
        hit
    }

    pub fn slider(&mut self, label: &str, v: &mut f32, min: f32, max: f32, step: f32, unit: &str) -> bool {
        let id = key_of(&("slider", label));
        let short = self.beside(label);
        let r = self.slot(if short { 28.0 } else { 44.0 });
        let before = *v;
        self.line(label, &body(13.0), Rect::new(r.x, r.y, if short { r.w * BESIDE } else { r.w - 76.0 }, if short { r.h } else { 20.0 }), INK);
        let field = Rect::new(r.right() - 62.0, if short { r.y + 3.0 } else { r.y - 1.0 }, 62.0, 22.0);
        let percent = unit == "%" && max <= 1.0;
        let shown = if percent { *v * 100.0 } else { *v };
        let text = if step < 1.0 && !percent { format!("{shown:.1}") } else { format!("{shown:.0}") };
        let full = if unit.is_empty() { text.clone() } else { format!("{text} {unit}") };
        let mut typed = text;
        let fid = id ^ 2;
        if self.k.edit.as_ref().is_some_and(|e| e.id == fid) {
            if self.edit_at(fid, field, &mut typed, "", 8, &digits(13.0), true)
                && let Ok(n) = typed.trim().replace(',', ".").parse::<f32>()
            {
                *v = (if percent { n / 100.0 } else { n }).clamp(min, max);
            }
        } else {
            let hit = self.press(fid, field);
            if self.k.hot == Some(fid) {
                self.k.cursor = IDC_IBEAM;
            }
            let ink = MUTED.mix(INK, self.heat(fid));
            let w = measure(&full, &digits(13.0), self.c.scale, None).0;
            self.line(&full, &digits(13.0), Rect::new(field.right() - w, field.y, w + 1.0, field.h), ink);
            self.ring(fid, field, 6.0);
            if hit {
                self.start_edit(fid, &typed);
            }
        }

        let track = if short { Rect::new(r.x + r.w * BESIDE + 6.0, r.y + 5.0, r.w * (1.0 - BESIDE) - 74.0, 18.0) } else { Rect::new(r.x, r.y + 24.0, r.w, 18.0) };
        self.press(id, track);
        if self.k.hot == Some(id) || self.k.active == id {
            self.k.cursor = IDC_SIZEWE;
        }
        let snap = |x: f32| ((x / step).round() * step).clamp(min, max);
        if self.k.active == id && self.i.held {
            let raw = min + ((self.i.x - track.x - 7.0) / (track.w - 14.0)).clamp(0.0, 1.0) * (max - min);
            *v = snap(raw);
        }
        if self.k.focus == id && self.k.ring && !self.k.typing() {
            let n = if self.i.shift { step * 10.0 } else { step };
            match self.i.key.map(VIRTUAL_KEY) {
                Some(VK_LEFT | VK_DOWN) => *v = snap(*v - n),
                Some(VK_RIGHT | VK_UP) => *v = snap(*v + n),
                _ => {}
            }
        }
        let t = ((*v - min) / (max - min)).clamp(0.0, 1.0);
        let (h, a) = (self.heat(id).max((self.k.active == id) as u8 as f32), self.k.accent);
        let bar = Rect::new(track.x, track.cy() - 2.0, track.w, 4.0);
        self.c.fill(bar, 2.0, INK.with_alpha(0.13));
        let x = track.x + 7.0 + t * (track.w - 14.0);
        self.c.fill(Rect::new(bar.x, bar.y, x - bar.x, 4.0), 2.0, a);
        let q = 6.5 + 1.5 * h;
        self.c.fill(Rect::new(x - q, track.cy() - q, q * 2.0, q * 2.0), q, Color::WHITE);
        self.ring(id, track, 6.0);
        *v != before
    }

    pub fn segmented(&mut self, label: &str, options: &[&str], v: &mut usize) -> bool {
        if !label.is_empty() {
            let r = Rect::new(self.x, self.y, self.w, 20.0);
            self.line(label, &body(13.0), r, INK);
            self.y += 24.0;
        }
        let r = self.slot(36.0);
        self.segments_at(key_of(&("seg", label, options.first())), r, options, v)
    }

    fn beside(&self, label: &str) -> bool {
        self.w > 230.0 && measure(own(label), &body(13.0), self.c.scale, None).0 < self.w * BESIDE - 6.0
    }

    pub fn card(&mut self, name: &str, title: &str, f: impl FnOnce(&mut Self)) {
        let id = key_of(&("card", name, title));
        let (x, y, w) = (self.x, self.y, self.w);
        let tall = self.k.tall.get(&id).copied().unwrap_or(0.0);
        self.c.fill(Rect::new(x, y, w, tall), 14.0, INK.with_alpha(0.06));
        (self.x, self.y, self.w) = (x + 16.0, y + 14.0, w - 32.0);
        if !title.is_empty() {
            self.line(title, &strong(14.0), Rect::new(self.x, self.y - 2.0, self.w, 22.0), INK);
            self.y += 28.0;
        }
        f(self);
        let high = self.y - y + 6.0;
        if (high - tall).abs() > 0.5 {
            self.k.tall.insert(id, high);
            self.k.again = true;
        }
        (self.x, self.y, self.w) = (x, y + high + 14.0, w);
    }

    pub fn columns(&mut self, most: usize, count: usize, mut f: impl FnMut(&mut Self, usize)) {
        let (x, y, w) = (self.x, self.y, self.w);
        let n = most.min((w / 280.0) as usize).max(1);
        let one = (w - 16.0 * (n as f32 - 1.0)) / n as f32;
        let mut low = vec![y; n];
        for i in 0..count {
            let at = i % n;
            (self.x, self.y, self.w) = (x + at as f32 * (one + 16.0), low[at], one);
            f(self, i);
            low[at] = self.y;
        }
        (self.x, self.y, self.w) = (x, low.into_iter().fold(y, f32::max), w);
    }

    pub fn cells(&mut self, count: usize, want: f32, tall: impl Fn(f32) -> f32) -> Vec<Rect> {
        let n = (((self.w + 14.0) / (want + 14.0)) + 0.02).floor().max(1.0);
        let wide = (self.w - 14.0 * (n - 1.0)) / n;
        let high = tall(wide);
        let list = (0..count).map(|i| Rect::new(self.x + (i % n as usize) as f32 * (wide + 14.0), self.y + (i / n as usize) as f32 * (high + 14.0), wide, high)).collect();
        self.y += count.div_ceil(n as usize) as f32 * (high + 14.0);
        list
    }

    pub fn sees(&self, r: Rect) -> bool {
        let q = self.c.shown(r);
        q.w > 0.0 && q.h > 0.0
    }

    pub fn segments_at(&mut self, id: u64, r: Rect, options: &[&str], v: &mut usize) -> bool {
        self.c.fill(r, 11.0, INK.with_alpha(0.07));
        let (k, a) = (self.c.scale, self.k.accent);
        let options: Vec<&str> = options.iter().map(|o| own(o)).collect();
        let widths = |size: f32| -> Vec<f32> { options.iter().map(|o| measure(o, &body(size), k, None).0).collect() };
        let wide = widths(12.5).iter().sum::<f32>();
        let size = 12.5 * ((r.w - 6.0 - options.len() as f32 * 6.0) / wide.max(1.0)).clamp(0.72, 1.0);
        let (font, widths) = (body(size), widths(size));
        let spare = ((r.w - 6.0 - widths.iter().sum::<f32>()) / options.len() as f32).max(2.0);
        let mut changed = false;
        let mut x = r.x + 3.0;
        let slide = id ^ 7;
        for (i, o) in options.iter().enumerate() {
            let b = Rect::new(x, r.y + 3.0, widths[i] + spare, r.h - 6.0);
            x += b.w;
            let one = id ^ ((i as u64 + 1) << 8);
            if self.press(one, b) && *v != i {
                *v = i;
                changed = true;
            }
            let on = *v == i;
            if on {
                if self.k.anim.target(slide) == 0.0 {
                    self.k.anim.set(slide, b.x - r.x);
                }
                self.k.anim.aim(slide, b.x - r.x);
                let at = Rect::new(r.x + self.k.anim.get(slide), b.y, b.w, b.h);
                self.c.fill(at, 9.0, a);
            }
            let ink = if on { a.readable() } else { MUTED.mix(INK, 0.4 + 0.6 * self.heat(one)) };
            self.c.text_center(o, &font, b, ink);
            self.ring(one, b, 9.0);
        }
        changed
    }

    pub fn combo(&mut self, label: &str, options: &[String], v: &mut usize, fonts: bool) -> bool {
        self.combo_as(label, label, options, v, fonts)
    }

    pub fn combo_as(&mut self, name: &str, label: &str, options: &[String], v: &mut usize, fonts: bool) -> bool {
        let id = key_of(&("combo", name));
        let r = if label.is_empty() {
            self.slot(34.0)
        } else if self.beside(label) {
            let r = self.slot(34.0);
            self.line(label, &body(13.0), Rect::new(r.x, r.y, r.w * BESIDE, r.h), INK);
            Rect::new(r.x + r.w * BESIDE + 6.0, r.y, r.w * (1.0 - BESIDE) - 6.0, r.h)
        } else {
            let r = Rect::new(self.x, self.y, self.w, 20.0);
            self.line(label, &body(13.0), r, INK);
            self.y += 24.0;
            self.slot(34.0)
        };
        let hit = self.press(id, r);
        self.c.fill(r, 10.0, INK.with_alpha(0.08 + 0.05 * self.heat(id)));
        let name = options.get(*v).map_or("Choose", String::as_str);
        let room = Rect::new(r.x + 11.0, r.y, r.w - 40.0, r.h);
        if fonts { self.name(name, &Font::new(name, 13.0), room, INK) } else { self.line(name, &body(13.0), room, INK) }
        self.glyph("\u{E70D}", 9.0, Rect::new(r.right() - 28.0, r.y, 20.0, r.h), MUTED);
        self.ring(id, r, 9.0);
        if hit {
            self.k.overlay = Some(Overlay::List { id, at: r, options: options.to_vec(), current: *v, top: v.saturating_sub(3) as f32, filter: String::new(), fonts });
            self.k.again = true;
        }
        if let Some(Picked::Index(i, name)) = self.taken(id)
            && i != *v
            && options.get(i) == Some(&name)
        {
            *v = i;
            return true;
        }
        false
    }

    fn taken(&mut self, id: u64) -> Option<Picked> {
        if self.k.picked.as_ref().is_some_and(|p| p.0 == id) { self.k.picked.take().map(|p| p.1) } else { None }
    }

    pub fn swatch(&mut self, id: u64, r: Rect, hex: &mut String, with_alpha: bool) -> bool {
        let hit = self.press(id, r);
        let c = Color::hex(hex);
        let round = 8f32.min(r.h / 2.0);
        if c.a < 1.0 {
            let n = (r.w / 6.0).ceil() as i32;
            self.c.fill(r, round, Color::rgb(0x55494E));
            self.c.clipped(r.inset(1.0), |g| {
                for i in 0..n * 5 {
                    let (x, y) = (i % n, i / n);
                    if (x + y) % 2 == 0 {
                        g.fill(Rect::new(r.x + x as f32 * 6.0, r.y + y as f32 * 6.0, 6.0, 6.0), 0.0, Color::rgb(0x85787E));
                    }
                }
            });
        }
        self.c.fill(r, round, c);
        self.c.stroke(r, round, 1.0, Color::WHITE.with_alpha(0.18 + 0.3 * self.heat(id)));
        self.ring(id, r, round);
        if hit {
            self.k.overlay = Some(Overlay::Color { id, at: r, hsv: c.to_hsv(), alpha: c.a, with_alpha });
            self.k.again = true;
        }
        if let Some(Picked::Color(n)) = self.taken(id) {
            let new = n.to_hex();
            if new != *hex {
                *hex = new;
                return true;
            }
        }
        false
    }

    pub fn color(&mut self, label: &str, hex: &mut String, with_alpha: bool) -> bool {
        let r = self.slot(28.0);
        self.line(label, &body(13.0), Rect::new(r.x, r.y, r.w - 130.0, r.h), INK);
        let s = Rect::new(r.right() - 44.0, r.y + 2.0, 44.0, 24.0);
        let mut changed = self.swatch(key_of(&("color", label)), s, hex, with_alpha);
        let f = Rect::new(s.x - 86.0, r.y + 2.0, 78.0, 24.0);
        let mut t = hex.clone();
        if self.edit_at(key_of(&("hex", label)), f, &mut t, "", 9, &digits(12.5), false) {
            let t = if t.starts_with('#') { t } else { format!("#{t}") };
            if crate::store::is_color(&t) {
                changed |= t != *hex;
                *hex = t.to_uppercase();
            }
        }
        changed
    }

    pub fn start_edit(&mut self, id: u64, text: &str) {
        let text: Vec<char> = text.chars().collect();
        self.k.edit = Some(Edit { id, caret: text.len(), anchor: 0, text, left: 0.0, down: 0.0 });
        self.k.focus = id;
        self.k.again = true;
    }

    pub fn field(&mut self, label: &str, v: &mut String, hint: &str, max: usize) -> bool {
        if !label.is_empty() {
            let r = Rect::new(self.x, self.y, self.w, 20.0);
            self.line(label, &body(13.0), r, INK);
            self.y += 24.0;
        }
        let r = self.slot(32.0);
        self.edit_at(key_of(&("field", label, hint)), r, v, hint, max, &body(13.0), false)
    }

    pub fn area(&mut self, label: &str, v: &mut String, max: usize) -> bool {
        let r = Rect::new(self.x, self.y, self.w, 20.0);
        self.line(label, &body(13.0), r, INK);
        self.y += 24.0;
        let r = self.slot(112.0);
        self.edit_at(key_of(&("area", label)), r, v, "", max, &body(13.0), false)
    }

    pub fn edit_at(&mut self, id: u64, r: Rect, v: &mut String, hint: &str, max: usize, font: &Font, bare: bool) -> bool {
        let scale = self.c.scale;
        let ink = self.k.ink;
        let faint = if ink == INK { FAINT } else { ink.with_alpha(0.5) };
        let multi = r.h > 60.0;
        let inner = Rect::new(r.x + 9.0, r.y + if multi { 8.0 } else { 0.0 }, r.w - 18.0, r.h - if multi { 16.0 } else { 0.0 });
        let hit = self.press(id, r);
        if self.k.hot == Some(id) {
            self.k.cursor = IDC_IBEAM;
        }
        let mine = self.k.edit.as_ref().is_some_and(|e| e.id == id);
        let fresh = self.k.focus == id && !mine && (self.k.ring || hit);
        if fresh {
            self.start_edit(id, v);
        }
        let by_mouse = fresh && multi && !self.k.ring;
        let mut edit = self.k.edit.take().filter(|e| {
            let keep = e.id == id;
            if !keep {
                self.k.edit = Some(e.clone());
            }
            keep
        });
        let mut changed = false;
        let chars: Vec<char> = edit.as_ref().map_or_else(|| v.chars().collect(), |e| e.text.clone());
        let measure_to = |t: &[char]| measure(&t.iter().collect::<String>(), font, scale, None).0;
        let backwards = |a: usize, b: usize| rtl(&chars[a..b].iter().collect::<String>());
        let mixed = RefCell::new(Vec::new());
        let places_in = |a: usize, b: usize| -> Option<Rc<Vec<(f32, f32)>>> {
            if !has_rtl(&chars[a..b]) {
                return None;
            }
            let mut known = mixed.borrow_mut();
            if let Some((_, p)) = known.iter().find(|k: &&((usize, usize), Rc<Vec<(f32, f32)>>)| k.0 == (a, b)) {
                return Some(p.clone());
            }
            let p = Rc::new(places(&chars[a..b].iter().collect::<String>(), font, scale));
            known.push(((a, b), p.clone()));
            Some(p)
        };
        let x_of = |a: usize, b: usize, at: usize| match places_in(a, b) {
            Some(p) => p.get(at - a).map(|p| p.0).or(p.last().map(|p| p.1)).unwrap_or(0.0),
            None => measure_to(&chars[a..at]),
        };
        let lines = if multi { wrap(&chars, inner.w, &|c| measure(c.encode_utf8(&mut [0; 4]), font, scale, None).0) } else { vec![(0, chars.len())] };
        let lh = measure("Ag", font, scale, None).1;
        let shift = match &edit {
            Some(e) if !multi => {
                let at = x_of(0, chars.len(), e.caret.min(chars.len()));
                e.left.min(at).max(at - inner.w + 2.0).max(0.0)
            }
            _ => 0.0,
        };
        let row_of = |caret: usize| lines.iter().rposition(|l| l.0 <= caret).unwrap_or(0);
        let down = match &edit {
            Some(e) if multi && !by_mouse => {
                let row = row_of(e.caret) as f32;
                e.down.min(row * lh).max((row + 1.0) * lh - inner.h).max(0.0)
            }
            _ => 0.0,
        };
        let top = if multi { inner.y - down } else { r.cy() - lh / 2.0 };

        if let Some(e) = &mut edit {
            (e.left, e.down) = (shift, down);
            let keep = self.i.shift;
            if by_mouse || (self.i.down && self.over(r)) || (self.k.active == id && self.i.held && !hit) {
                let (mut mx, mut my) = (self.i.x, self.i.y);
                if self.over(r) {
                    mx = mx.max(inner.x).min(inner.x + inner.w);
                    my = my.max(inner.y).min(inner.y + inner.h - 1.0);
                }
                let row = (((my - top) / lh).max(0.0) as usize).min(lines.len() - 1);
                let (a, b) = lines[row];
                let want = mx - inner.x + shift;
                let at = (a..=b).min_by(|p, q| (x_of(a, b, *p) - want).abs().total_cmp(&(x_of(a, b, *q) - want).abs())).unwrap_or(b);
                e.go(at, !by_mouse && (!self.i.down || keep));
            }
            if self.i.double && self.over(r) {
                (e.anchor, e.caret) = if multi { word_at(&e.text, e.caret) } else { (0, e.text.len()) };
                self.k.active = 0;
            }
            let (a, b) = e.range();
            let row = row_of(e.caret);
            let col = e.caret - lines[row].0.min(e.caret);
            let old = e.text.clone();
            let command = self.i.ctrl && !self.i.alt;
            let turned = backwards(lines[row].0, lines[row].1);
            let key = self.i.key.map(VIRTUAL_KEY).map(|k| match k {
                VK_LEFT if turned => VK_RIGHT,
                VK_RIGHT if turned => VK_LEFT,
                k => k,
            });
            match key {
                Some(VK_LEFT) if a != b && !keep => e.go(a, false),
                Some(VK_RIGHT) if a != b && !keep => e.go(b, false),
                Some(VK_LEFT) => e.go(e.caret.saturating_sub(1), keep),
                Some(VK_RIGHT) => e.go(e.caret + 1, keep),
                Some(VK_UP) if multi && row > 0 => e.go((lines[row - 1].0 + col).min(lines[row - 1].1), keep),
                Some(VK_DOWN) if multi && row + 1 < lines.len() => e.go((lines[row + 1].0 + col).min(lines[row + 1].1), keep),
                Some(VK_HOME) => e.go(lines[row].0, keep),
                Some(VK_END) => e.go(lines[row].1, keep),
                Some(VK_BACK) => {
                    if a == b {
                        e.anchor = a.saturating_sub(1);
                    }
                    e.replace("");
                }
                Some(VK_DELETE) => {
                    if a == b {
                        e.caret = (a + 1).min(e.text.len());
                    }
                    e.replace("");
                }
                Some(VK_RETURN) if multi => e.replace("\n"),
                Some(VK_A) if command => {
                    e.anchor = 0;
                    e.caret = e.text.len();
                }
                Some(VK_C | VK_X) if command && a != b => {
                    clipboard::write(unsafe { GetActiveWindow() }, &e.text[a..b].iter().collect::<String>());
                    if self.i.key == Some(VK_X.0) {
                        e.replace("");
                    }
                }
                Some(VK_V) if command => {
                    let t = clipboard::read().unwrap_or_default().replace('\r', "");
                    let t: String = t.chars().filter(|c| !c.is_control() || (multi && *c == '\n')).take(max).collect();
                    e.replace(&t);
                }
                _ => {}
            }
            if let Some(c) = self.i.ch.filter(|_| !self.i.ctrl || self.i.alt) {
                e.replace(&c.to_string());
            }
            if e.text.len() > max {
                e.text.truncate(max);
                e.go(e.caret.min(max), false);
            }
            if e.text != old {
                *v = e.text.iter().collect();
                changed = true;
                self.k.again = true;
            }
        }

        let on = edit.is_some();
        if !bare || on {
            self.c.fill(r, 8.0, ink.with_alpha(if on { 0.12 } else { 0.07 + 0.04 * self.heat(id) }));
        }
        if on {
            let a = self.k.accent;
            self.c.stroke(r, 8.0, 1.2, a.with_alpha(0.8));
        }
        let accent = self.k.accent;
        let ghost = chars.is_empty() && !hint.is_empty();
        self.c.clipped(r.inset(2.0), |g| {
            if ghost {
                g.text(own(hint), font, inner.x, top, faint);
            }
            for (n, (a, b)) in lines.iter().enumerate() {
                let y = top + n as f32 * lh;
                if y + lh < r.y || y > r.bottom() {
                    continue;
                }
                if let Some(e) = &edit {
                    let (s, t) = e.range();
                    let (s, t) = (s.max(*a), t.min(*b));
                    if s < t {
                        let spans = match places_in(*a, *b) {
                            Some(p) => joined(p.get(s - a..t - a).unwrap_or_default()),
                            None => vec![(x_of(*a, *b, s), x_of(*a, *b, t))],
                        };
                        for (from, to) in spans {
                            g.fill(Rect::new(inner.x - shift + from, y, to - from, lh), 3.0, accent.with_alpha(0.35));
                        }
                    }
                }
                g.text(&chars[*a..*b].iter().collect::<String>(), font, inner.x - shift, y, ink);
                if let Some(e) = &edit
                    && e.caret >= *a
                    && (e.caret <= *b && (n + 1 == lines.len() || e.caret < lines[n + 1].0))
                {
                    let x = inner.x - shift + x_of(*a, *b, e.caret);
                    g.fill(Rect::new(x, y + 1.0, 1.5, lh - 2.0), 0.5, ink);
                }
            }
        });
        let done = matches!(self.i.key.map(VIRTUAL_KEY), Some(VK_ESCAPE)) || (!multi && self.i.key == Some(VK_RETURN.0));
        let left = self.i.down && !self.over(r);
        if let Some(e) = edit {
            if done || left || self.k.focus != id {
                self.k.again = true;
                if done {
                    self.k.focus = 0;
                    self.i.key = None;
                }
            } else {
                self.k.edit = Some(e);
            }
        }
        changed
    }

    pub fn hotkey(&mut self, label: &str, v: &mut String) -> bool {
        let id = key_of(&("hotkey", label));
        let r = self.slot(32.0);
        self.line(label, &body(13.0), Rect::new(r.x, r.y, r.w * 0.45, r.h), INK);
        let b = Rect::new(r.right() - 150.0, r.y, 150.0, r.h);
        if self.press(id, b) {
            self.k.capture_keys = if self.k.capture_keys == id { 0 } else { id };
            self.i.key = None;
        }
        let on = self.k.capture_keys == id;
        window::take_alt_space(self.k.capture_keys != 0);
        self.c.fill(b, 9.0, INK.with_alpha(0.08 + 0.05 * self.heat(id)));
        if on {
            let a = self.k.accent;
            self.c.stroke(b, 9.0, 1.2, a);
        }
        self.middle(if on { "Press the keys" } else if v.is_empty() { "Choose keys" } else { v }, &body(13.0), b.inset(6.0), if on { MUTED } else { INK });
        self.ring(id, b, 9.0);
        if !on {
            return false;
        }
        if self.i.down && !self.over(b) {
            self.k.capture_keys = 0;
        }
        let Some(vk) = self.i.key else { return false };
        if vk == VK_ESCAPE.0 {
            self.k.capture_keys = 0;
            return false;
        }
        let Some(name) = hotkey::key_name(vk) else { return false };
        let win = window::key_down(VK_LWIN) || window::key_down(VK_RWIN);
        let mods = [(self.i.ctrl, "Ctrl+"), (self.i.alt, "Alt+"), (self.i.shift, "Shift+"), (win, "Win+")];
        let held: String = mods.iter().filter(|m| m.0).map(|m| m.1).collect();
        if held.is_empty() || held == "Shift+" {
            return false;
        }
        let keys = held + &name;
        if hotkey::parse(&keys).is_none() {
            return false;
        }
        *v = keys;
        self.k.capture_keys = 0;
        true
    }

    pub fn scroll(&mut self, name: &str, r: Rect, f: impl FnOnce(&mut Self)) {
        let id = key_of(&("scroll", name));
        let tall = self.k.tall.get(&id).copied().unwrap_or(0.0);
        let max = (tall - r.h).max(0.0);
        let mut at = self.k.scroll.get(&id).copied().unwrap_or(0.0);
        if self.over(r) && self.i.wheel != 0.0 {
            at -= self.i.wheel * 64.0;
            self.i.wheel = 0.0;
        }
        at = at.clamp(0.0, max);
        let old = (self.x, self.y, self.w);
        let start = r.y - at;
        (self.x, self.y, self.w) = (r.x, start, r.w);
        let clip = Rect::new(r.x - 6.0, r.y, r.w + 12.0, r.h);
        let prior = self.c.push_clip(clip);
        self.k.shown_at = None;
        self.within = true;
        f(self);
        self.within = false;
        self.c.pop_clip(prior);
        if let Some(b) = self.k.shown_at.take() {
            self.k.reveal = false;
            let to = if b.y < r.y + 24.0 { at - (r.y + 24.0 - b.y) } else { at + (b.bottom() - r.bottom() + 24.0).max(0.0) };
            self.k.again |= to != at;
            at = to.max(0.0);
        }
        let used = self.y - start;
        (self.x, self.y, self.w) = old;
        if (used - tall).abs() > 0.5 {
            self.k.tall.insert(id, used);
            self.k.again = true;
        }
        self.k.scroll.insert(id, at);
        if max > 0.0 {
            let size = (r.h * r.h / tall).max(30.0);
            let bar = Rect::new(r.right() + 5.0, r.y + (r.h - size) * at / max, 3.0, size);
            let grip = Rect::new(r.right() + 1.0, bar.y, 11.0, size);
            if self.over(grip) && self.i.down {
                self.k.active = id;
                self.k.grab = self.i.y - bar.y;
            }
            if self.k.active == id && self.i.held {
                let y = (self.i.y - self.k.grab - r.y) / (r.h - size);
                self.k.scroll.insert(id, (y * max).clamp(0.0, max));
            }
            self.c.fill(bar, 1.5, INK.with_alpha(if self.k.active == id { 0.4 } else { 0.18 }));
        }
    }

    pub fn panel(&mut self, r: Rect, radius: f32) {
        self.c.shadow(r, radius, 26.0, 8.0, Color::BLACK.with_alpha(0.5));
        self.c.fill(r, radius, SOLID);
        self.c.stroke(r, radius, 1.0, INK.with_alpha(0.1));
    }

    pub fn draw_overlay(&mut self, room: Rect) {
        let Some(mut o) = self.k.overlay.take() else { return };
        let layer = std::mem::replace(&mut self.layer, 2);
        let old = (self.x, self.y, self.w);
        let mut close = self.i.key == Some(VK_ESCAPE.0);
        let opened_now = self.k.again && self.i.up;
        let outside = self.i.down && !self.k.overlay_rect.contains(self.i.x, self.i.y);
        let rect = match &mut o {
            Overlay::List { id, at, options, current, top, filter, fonts } => {
                let long = options.len() > 12;
                if long {
                    if let Some(c) = self.i.ch.filter(|c| *c != ' ' || !filter.is_empty()) {
                        filter.push(c);
                        *top = 0.0;
                    }
                    if self.i.key == Some(VK_BACK.0) {
                        filter.pop();
                        *top = 0.0;
                    }
                }
                let q = filter.to_lowercase();
                let shown: Vec<usize> = (0..options.len()).filter(|i| q.is_empty() || options[*i].to_lowercase().contains(&q) || !*fonts && own(&options[*i]).to_lowercase().contains(&q)).collect();
                let rows = shown.len().clamp(1, 9);
                let head = if long { 36.0 } else { 0.0 };
                let w = at.w.max(180.0);
                let h = rows as f32 * 32.0 + 10.0 + head;
                let below = at.bottom() + 6.0 + h < room.bottom();
                let r = Rect::new(at.x.min(room.right() - w - 8.0), if below { at.bottom() + 6.0 } else { (at.y - 6.0 - h).max(8.0) }, w, h);
                self.panel(r, 12.0);
                if long {
                    self.glyph("\u{E721}", 12.0, Rect::new(r.x + 8.0, r.y + 6.0, 24.0, 28.0), MUTED);
                    let (t, ink) = if filter.is_empty() { (own("Type to filter"), FAINT) } else { (filter.as_str(), INK) };
                    self.name(t, &body(13.0), Rect::new(r.x + 36.0, r.y + 6.0, r.w - 48.0, 28.0), ink);
                }
                if r.contains(self.i.x, self.i.y) && self.i.wheel != 0.0 {
                    *top -= self.i.wheel * 3.0;
                    self.i.wheel = 0.0;
                }
                *top = top.clamp(0.0, shown.len().saturating_sub(rows) as f32);
                for (n, i) in shown.iter().skip(top.round() as usize).take(rows).enumerate() {
                    let b = Rect::new(r.x + 5.0, r.y + 5.0 + head + n as f32 * 32.0, r.w - 10.0, 32.0);
                    let one = key_of(&(*id, *i));
                    if self.press(one, b) {
                        self.k.picked = Some((*id, Picked::Index(*i, options[*i].clone())));
                        close = true;
                    }
                    let hot = self.k.hot == Some(one);
                    if hot || i == current {
                        self.c.fill(b, 8.0, INK.with_alpha(if hot { 0.1 } else { 0.05 }));
                    }
                    let room = Rect::new(b.x + 10.0, b.y, b.w - 34.0, b.h);
                    if *fonts { self.name(&options[*i], &Font::new(&options[*i], 13.0), room, INK) } else { self.line(&options[*i], &body(13.0), room, INK) }
                    if i == current {
                        let a = self.k.accent;
                        self.glyph("\u{E73E}", 11.0, Rect::new(b.right() - 26.0, b.y, 20.0, b.h), a);
                    }
                }
                if shown.is_empty() {
                    self.line("Nothing matches", &body(13.0), Rect::new(r.x + 14.0, r.y + 5.0 + head, r.w - 20.0, 32.0), MUTED);
                }
                r
            }
            Overlay::Color { id, at, hsv, alpha, with_alpha } => {
                let h = if *with_alpha { 244.0 } else { 218.0 };
                let r = Rect::new((at.right() - 232.0).max(8.0), if at.bottom() + 6.0 + h < room.bottom() { at.bottom() + 6.0 } else { (at.y - h - 6.0).max(8.0) }, 232.0, h);
                self.panel(r, 14.0);
                let before = (*hsv, *alpha);
                let sq = Rect::new(r.x + 12.0, r.y + 12.0, 208.0, 140.0);
                let hue = Rect::new(sq.x, sq.bottom() + 12.0, sq.w, 14.0);
                let al = Rect::new(sq.x, hue.bottom() + 12.0, sq.w, 14.0);
                let full = Color::from_hsv(hsv.0, 1.0, 1.0);
                self.c.fill(sq, 8.0, Paint::Linear(Color::WHITE, full, 0.0));
                self.c.fill(sq, 8.0, Paint::Linear(Color::BLACK.with_alpha(0.0), Color::BLACK, 90.0));
                self.c.clipped(hue, |g| {
                    for i in 0..6 {
                        let s = Rect::new(hue.x + i as f32 * hue.w / 6.0, hue.y, hue.w / 6.0 + 0.5, hue.h);
                        g.fill(s, 0.0, Paint::Linear(Color::from_hsv(i as f32 * 60.0, 1.0, 1.0), Color::from_hsv((i + 1) as f32 * 60.0 % 360.0, 1.0, 1.0), 0.0));
                    }
                });
                for (n, zone) in [sq, hue, al].into_iter().enumerate() {
                    let one = key_of(&(*id, "zone", n));
                    if n == 2 && !*with_alpha {
                        continue;
                    }
                    self.press(one, zone);
                    if self.k.active == one && self.i.held {
                        let (u, v) = (((self.i.x - zone.x) / zone.w).clamp(0.0, 1.0), ((self.i.y - zone.y) / zone.h).clamp(0.0, 1.0));
                        match n {
                            0 => (hsv.1, hsv.2) = (u, 1.0 - v),
                            1 => hsv.0 = (u * 360.0).min(359.9),
                            _ => *alpha = u,
                        }
                    }
                }
                let now = Color::from_hsv(hsv.0, hsv.1, hsv.2);
                let knob = |g: &mut Canvas, x: f32, y: f32, c: Color| {
                    let b = Rect::new(x - 8.0, y - 8.0, 16.0, 16.0);
                    g.shadow(b, 8.0, 5.0, 1.0, Color::BLACK.with_alpha(0.6));
                    g.fill(b, 8.0, Color::WHITE);
                    g.fill(b.inset(2.5), 5.5, c);
                };
                knob(self.c, sq.x + hsv.1 * sq.w, sq.y + (1.0 - hsv.2) * sq.h, now);
                knob(self.c, hue.x + hsv.0 / 360.0 * hue.w, hue.cy(), Color::from_hsv(hsv.0, 1.0, 1.0));
                if *with_alpha {
                    self.c.fill(al, 7.0, Paint::Linear(INK.with_alpha(0.08), now, 0.0));
                    knob(self.c, al.x + *alpha * al.w, al.cy(), now.mix(SOLID, 1.0 - *alpha));
                }
                let row = Rect::new(sq.x, r.bottom() - 32.0, sq.w, 22.0);
                self.c.fill(Rect::new(row.x, row.y, 36.0, 22.0), 6.0, now.with_alpha(*alpha));
                self.line(&now.with_alpha(*alpha).to_hex(), &digits(13.0), Rect::new(row.x + 46.0, row.y, 110.0, 22.0), MUTED);
                if self.button_at(key_of(&(*id, "dropper")), Rect::new(row.right() - 30.0, row.y - 4.0, 30.0, 30.0), "\u{EF3C}", "", Tone::Quiet) {
                    self.k.dropper = Some((*id, *alpha));
                }
                if before != (*hsv, *alpha) {
                    self.k.picked = Some((*id, Picked::Color(now.with_alpha(*alpha))));
                    self.k.again = true;
                }
                r
            }
        };
        self.k.overlay_rect = rect;
        self.layer = layer;
        (self.x, self.y, self.w) = old;
        if close || (outside && !opened_now) {
            self.k.overlay_rect = Rect::default();
            self.k.again = true;
            self.i.key = None;
        } else {
            self.k.overlay = Some(o);
        }
    }

    pub fn draw_tip(&mut self, room: Rect) {
        let Some((text, at)) = self.k.tip.take() else { return };
        let f = body(12.0);
        let (w, h) = measure(&text, &f, self.c.scale, None);
        let (w, h) = (w + 18.0, h + 10.0);
        let x = (at.cx() - w / 2.0).clamp(6.0, room.right() - w - 6.0);
        let y = if at.y - h - 6.0 > 0.0 { at.y - h - 6.0 } else { at.bottom() + 6.0 };
        let r = Rect::new(x, y, w, h);
        self.c.shadow(r, 7.0, 10.0, 3.0, Color::BLACK.with_alpha(0.4));
        self.c.fill(r, 7.0, Color::rgb(0x352B30));
        self.c.text_center(&text, &f, r, INK);
    }
}

fn joined(marks: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut all: Vec<(f32, f32)> = marks.iter().map(|m| (m.0.min(m.1), m.0.max(m.1))).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f32, f32)> = Vec::new();
    for m in all {
        match out.last_mut().filter(|l| m.0 - l.1 < 1.0) {
            Some(l) => l.1 = l.1.max(m.1),
            None => out.push(m),
        }
    }
    out
}

fn wrap(t: &[char], w: f32, width: &dyn Fn(char) -> f32) -> Vec<(usize, usize)> {
    let mut known = HashMap::new();
    let mut out = Vec::new();
    let (mut start, mut space, mut used, mut since) = (0, None, 0.0, 0.0);
    for (i, c) in t.iter().copied().enumerate() {
        if c == '\n' {
            out.push((start, i));
            (start, space, used, since) = (i + 1, None, 0.0, 0.0);
            continue;
        }
        let one = *known.entry(c).or_insert_with(|| width(c));
        if c != ' ' && i > start && used + one > w {
            let cut = space.filter(|s| *s > start).unwrap_or(i);
            out.push((start, cut));
            used = if cut == i { 0.0 } else { since };
            (start, space) = (cut, None);
        }
        used += one;
        since += one;
        if c == ' ' {
            (space, since) = (Some(i + 1), 0.0);
        }
    }
    out.push((start, t.len()));
    out
}

fn word_at(text: &[char], caret: usize) -> (usize, usize) {
    let caret = caret.min(text.len());
    let start = text[..caret].iter().rposition(|c| c.is_whitespace()).map_or(0, |i| i + 1);
    let end = text[caret..].iter().position(|c| c.is_whitespace()).map_or(text.len(), |i| caret + i);
    (start, end)
}

#[cfg(test)]
mod tests {
    use super::{word_at, wrap};

    #[test]
    fn wraps_words_and_keeps_newlines() {
        let t: Vec<char> = "one two three\nfour".chars().collect();
        let lines = wrap(&t, 8.0, &|_| 1.0);
        let text: Vec<String> = lines.iter().map(|(a, b)| t[*a..*b].iter().collect()).collect();
        assert_eq!(text, ["one two ", "three", "four"]);
    }

    #[test]
    fn breaks_words_longer_than_the_line() {
        let t: Vec<char> = "abcdefgh".chars().collect();
        assert_eq!(wrap(&t, 3.0, &|_| 1.0), [(0, 3), (3, 6), (6, 8)]);
    }

    #[test]
    fn picks_one_word() {
        let text: Vec<char> = "buy oat milk".chars().collect();
        assert_eq!(word_at(&text, 5), (4, 7));
        assert_eq!(word_at(&text, 0), (0, 3));
        assert_eq!(word_at(&text, 12), (8, 12));
    }
}
