use crate::feeds::Feeds;
use crate::gfx::depth::Front;
use crate::gfx::canvas::cover_rect;
use crate::gfx::glass::Behind;
use crate::gfx::{Color, Image};
use crate::layout;
use crate::model::*;
use crate::modules;
use crate::view::*;
use crate::win::monitor::Monitor;
use crate::win::surface::Bitmap;
use crate::win::{safety, taskbar, wide};
use crate::window;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PCWSTR, s};

const APPBAR_NOTE: u32 = WM_APP + 60;
const PEEK_STRIP: i32 = 3;

pub struct Panel {
    pub hwnd: HWND,
    pub surface: Surface,
    pub look: Look,
    pub monitor: Monitor,
    pub anim: Anim,
    pub hits: Vec<Hit>,
    pub dirty: bool,
    pub needs: u32,
    pub hide_at: Option<Instant>,
    pub inside: bool,
    pub boxes: Vec<(String, Rect)>,
    pub carried: Option<Rect>,
    pad: f32,
    origin: (i32, i32),
    pub area: Rect,
    frame: RECT,
    reserved: Option<(u32, RECT)>,
    registered: bool,
    covered: bool,
    blurred: Option<(Blur, i32, i32, i32, Color)>,
    shown: bool,
    pub raised: bool,
    follows: bool,
    crowded: bool,
    paper: Option<Rc<Image>>,
    glass: Option<Rc<Behind>>,
    clear: bool,
    art: Option<(Wallpaper, (u32, u32))>,
    deep: Option<Deep>,
}

struct Deep {
    place: (i32, i32, i32, i32),
    words: Rect,
    front: Option<Front>,
}

impl Deep {
    fn fits(&self, place: (i32, i32, i32, i32), words: Rect) -> bool {
        let (a, b) = (self.words, words);
        self.place == place && (a.y - b.y).abs() < 2.0 && (a.h - b.h).abs() < 2.0 && (a.x - b.x).abs().max((a.w - b.w).abs()) < a.w * 0.15
    }
}

fn slide_key() -> u64 {
    key_of("slide")
}

pub fn grow_scratch(scratch: &mut Option<Bitmap>, w: i32, h: i32) -> Option<&mut Bitmap> {
    let (ow, oh) = scratch.as_ref().map_or((0, 0), |b| (b.w, b.h));
    if ow < w || oh < h {
        let (bw, bh) = (ow.max(w), oh.max(h));
        let wasteful = bw as i64 * bh as i64 > 2 * (w as i64 * h as i64 + ow as i64 * oh as i64);
        *scratch = None;
        *scratch = if wasteful { Bitmap::new(w, h) } else { Bitmap::new(bw, bh) };
    }
    scratch.as_mut()
}

impl Panel {
    pub fn new(surface: &Surface, theme: &Theme, monitor: &Monitor, follows: bool) -> Option<Self> {
        let mut flags = window::PASSIVE;
        if !surface.on_top() {
            flags |= window::BOTTOM;
        }
        let hwnd = window::create_layered("Luxury UI", surface.on_top(), flags).inspect_err(|e| crate::store::log("panel", e)).ok()?;
        let look = Look::of(surface, theme);
        let mut p = Self {
            hwnd,
            needs: needs(surface),
            surface: surface.clone(),
            look,
            monitor: monitor.clone(),
            anim: Anim::default(),
            hits: Vec::new(),
            dirty: true,
            hide_at: None,
            inside: false,
            boxes: Vec::new(),
            carried: None,
            pad: 0.0,
            origin: (0, 0),
            area: Rect::default(),
            frame: RECT::default(),
            reserved: None,
            registered: false,
            covered: false,
            blurred: None,
            shown: false,
            raised: false,
            follows,
            crowded: false,
            paper: None,
            glass: None,
            clear: surface.sees_through(theme),
            art: None,
            deep: None,
        };
        p.settle();
        Some(p)
    }

    pub fn update(&mut self, surface: &Surface, theme: &Theme, monitor: &Monitor, follows: bool) {
        self.follows = follows;
        if self.surface != *surface {
            self.needs = needs(surface);
            self.surface = surface.clone();
        }
        self.look = Look::of(surface, theme);
        self.clear = surface.sees_through(theme);
        self.monitor = monitor.clone();
        self.settle();
    }

    fn settle(&mut self) {
        self.anim.motion = self.look.motion;
        self.anim.rate = self.look.speed;
        if self.hides() {
            if !self.inside {
                self.hide_at = Some(Instant::now() + Duration::from_millis(900));
            }
        } else {
            self.hide_at = None;
            self.anim.set(slide_key(), 0.0);
        }
        self.reserve();
        let takes = self.surface.modules.iter().any(|m| m.enabled && matches!(m.kind.as_str(), "apps" | "bin" | "folder"));
        unsafe { DragAcceptFiles(self.hwnd, takes) };
        self.dirty = true;
    }

    fn appbar(&self) -> APPBARDATA {
        APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: self.hwnd, uCallbackMessage: APPBAR_NOTE, ..Default::default() }
    }

    pub fn forget_appbar(&mut self) {
        self.registered = true;
        self.release();
    }

    fn release(&mut self) {
        if std::mem::take(&mut self.registered) {
            let id = self.hwnd.0 as isize;
            taskbar::forget_bar(id);
            safety::record(|j| j.bars.retain(|b| *b != id));
        }
        self.reserved = None;
    }

    fn reserve(&mut self) {
        let (s, m) = (&self.surface, &self.monitor);
        let to_dips = |r: RECT| m.to_dips(r);
        if self.follows {
            self.release();
            return;
        }
        if !s.keeps_clear() {
            self.area = to_dips(taskbar::usable(m));
            self.release();
            return;
        }
        let depth = ((s.thickness + s.edge_gap * 2.0) * m.scale).round() as i32;
        let edge = match s.edge {
            Edge::Left => ABE_LEFT,
            Edge::Top => ABE_TOP,
            Edge::Right => ABE_RIGHT,
            Edge::Bottom => ABE_BOTTOM,
        };
        let mut d = self.appbar();
        d.uEdge = edge;
        d.rc = m.bounds;
        let clamp = |r: &mut RECT| match edge {
            ABE_LEFT => r.right = r.left + depth,
            ABE_TOP => r.bottom = r.top + depth,
            ABE_RIGHT => r.left = r.right - depth,
            _ => r.top = r.bottom - depth,
        };
        clamp(&mut d.rc);
        unsafe {
            if !self.registered {
                let id = self.hwnd.0 as isize;
                self.registered = safety::record(|j| j.bars.push(id)) && SHAppBarMessage(ABM_NEW, &mut d) != 0;
            }
            if self.registered {
                SHAppBarMessage(ABM_QUERYPOS, &mut d);
                clamp(&mut d.rc);
                if self.reserved != Some((edge, d.rc)) {
                    SHAppBarMessage(ABM_SETPOS, &mut d);
                    self.reserved = Some((edge, d.rc));
                }
            }
        }
        let got = to_dips(d.rc);
        let all = m.dips();
        self.area = match s.edge {
            Edge::Top => Rect::new(got.x, got.y, got.w, all.h - got.y),
            Edge::Bottom => Rect::new(got.x, 0.0, got.w, got.bottom()),
            Edge::Left => Rect::new(got.x, got.y, all.w - got.x, got.h),
            Edge::Right => Rect::new(0.0, got.y, got.right(), got.h),
        };
    }

    pub fn back_with(&mut self, paper: Option<&Rc<Image>>) {
        let same = match (paper, &self.paper) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.paper = paper.cloned();
            self.glass = None;
            self.dirty |= self.clear || self.surface.is_clear();
        }
    }

    pub fn stand_in(&mut self, paper: &Wallpaper, size: (u32, u32), fills: bool) {
        let same_size = self.monitor.size() == (size.0 as i32, size.1 as i32);
        let art = (self.surface.goes_behind(paper) && (fills || same_size)).then(|| (paper.clone(), size));
        if art != self.art {
            self.art = art;
            self.deep = None;
            self.dirty = true;
        }
    }

    fn see_through(&mut self, x: i32, y: i32) {
        let b = self.monitor.bounds;
        let (size, at) = ((b.right - b.left, b.bottom - b.top), (x - b.left, y - b.top));
        let paper = self.paper.as_ref().filter(|_| self.clear);
        self.glass = match (paper, self.glass.take()) {
            (Some(p), Some(g)) if g.fits(p, size, at) => Some(g),
            (Some(p), _) => Some(Rc::new(Behind::new(p.clone(), size, at))),
            _ => None,
        };
    }

    pub fn leads(&self, device: &str, edge: Edge) -> Option<Rect> {
        (!self.follows && self.surface.keeps_clear() && self.surface.edge == edge && self.monitor.device == device).then_some(self.area)
    }

    pub fn follow(&mut self, areas: &[(String, Edge, Rect)]) {
        if self.follows
            && let Some((_, _, r)) = areas.iter().find(|a| a.0 == self.monitor.device && a.1 == self.surface.edge)
        {
            self.area = *r;
        }
    }

    pub fn is_covered(&self) -> bool {
        self.covered
    }

    pub fn set_covered(&mut self, on: bool) {
        if self.covered != on {
            self.covered = on;
            self.dirty = !on;
            if on {
                self.hide();
            }
        }
    }

    fn hides(&self) -> bool {
        self.surface.is_edge() && (self.surface.auto_hide || self.surface.dodge && self.crowded)
    }

    pub fn make_room(&mut self, front: Option<RECT>) {
        let f = self.frame;
        let crowded = front.is_some_and(|r| r.left < f.right && r.right > f.left && r.top < f.bottom && r.bottom > f.top);
        if std::mem::replace(&mut self.crowded, crowded) == crowded || !self.surface.dodge || self.surface.auto_hide {
            return;
        }
        if !crowded {
            self.hide_at = None;
            self.slide_to(false);
        } else if !self.inside {
            self.hide_at = Some(Instant::now() + Duration::from_millis(250));
        }
    }

    pub fn peek(&mut self) {
        if self.covered || self.inside || !self.hides() {
            return;
        }
        if self.concealed() {
            self.slide_to(false);
        }
        self.hide_at = Some(Instant::now() + Duration::from_secs(3));
    }

    pub fn stay_up(&mut self) {
        if !self.shown || self.covered || !self.surface.on_top() {
            return;
        }
        if unsafe { !IsWindowVisible(self.hwnd).as_bool() } || !crate::win::windows::floats(self.hwnd) {
            self.shown = false;
            self.dirty = true;
        }
    }

    pub fn covered(&self) -> bool {
        self.covered
    }

    fn hide(&mut self) {
        if std::mem::take(&mut self.shown) {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }

    fn reach(&self) -> f32 {
        let extra = self.surface.modules.iter().filter(|m| m.enabled && modules::magnifies(m)).map(|m| {
            let icon = m.num("icon").min(self.surface.thickness - 8.0);
            (icon * m.num("magnify") / 100.0 - (self.surface.thickness - icon) / 2.0 + 6.0).max(0.0)
        });
        let hop = self.surface.modules.iter().filter(|m| m.enabled && m.kind == "apps").map(|m| {
            let icon = m.num("icon").min(self.surface.thickness - 8.0);
            icon * modules::HOP - (self.surface.thickness - icon) / 2.0 + 4.0
        });
        if self.look.blur.by_windows() { 0.0 } else { extra.chain(hop).fold(self.look.margin(), f32::max).ceil() }
    }

    pub fn render(&mut self, feeds: &Feeds, scratch: &mut Option<Bitmap>) {
        self.dirty = false;
        if self.covered {
            return;
        }
        let k = self.monitor.scale;
        let mut look = self.look.clone();
        if let Some(wall) = self.paper.as_ref().filter(|_| look.follows_wall(&self.surface)) {
            let (w, h) = self.monitor.size();
            let part = cover_rect(wall, Rect::new(0.0, 0.0, w as f32, h as f32));
            let (s, z) = (self.surface.strip(self.area), k * part.w / w.max(1) as f32);
            look.suit(wall.luma_in(Rect::new(part.x + s.x * z, part.y + s.y * z, s.w * z, s.h * z)));
        }
        let look = &look;
        let view = View::build(&self.surface, look, feeds, &self.anim, k, false);
        let rect = self.carried.unwrap_or_else(|| layout::place(&self.surface, self.area, view.natural));
        self.pad = self.reach();
        let pad = self.pad;
        let slide = self.anim.get(slide_key());
        let (bw, bh) = (((rect.w + 2.0 * pad) * k).ceil() as i32, ((rect.h + 2.0 * pad) * k).ceil() as i32);
        let base = self.monitor.bounds;
        let (left, top) = (base.left + (rect.x * k) as i32, base.top + (rect.y * k) as i32);
        self.frame = RECT { left, top, right: left + (rect.w * k) as i32, bottom: top + (rect.h * k) as i32 };
        let mut x = base.left + ((rect.x - pad) * k).round() as i32;
        let mut y = base.top + ((rect.y - pad) * k).round() as i32;
        let rest = (x, y);
        if slide >= 0.999 {
            self.present_strip(rect, k, scratch);
            return;
        }
        let away = ((self.surface.thickness + self.surface.edge_gap + pad) * k * slide) as i32;
        match self.surface.edge {
            _ if !self.surface.is_edge() => {}
            Edge::Top => y -= away,
            Edge::Bottom => y += away,
            Edge::Left => x -= away,
            Edge::Right => x += away,
        }
        self.see_through(rest.0, rest.1);
        let Some(bmp) = grow_scratch(scratch, bw, bh) else { return };
        let panel = Rect::new(pad, pad, rect.w, rect.h);
        let (anim, bubbles) = (&self.anim, self.surface.in_bubbles());
        let clear = self.surface.is_clear();
        let mut painted = None;
        let glass = self.glass.clone();
        bmp.draw(bw, bh, k, |c| {
            c.behind = glass;
            if clear {
                c.fill(panel, 0.0, Color::BLACK.with_alpha(1.0 / 255.0));
            } else if look.blur.by_windows() {
                let mut soft = look.clone();
                soft.opacity = (look.opacity * 0.72).max(0.02);
                soft.paint_panel(c, panel);
            } else if !bubbles {
                look.paint_panel(c, panel);
            }
            painted = Some(view.paint(c, panel, look, anim));
        });
        if let (Some((art, size)), Some((_, b))) = (&self.art, painted.as_ref().and_then(|p| p.modules.first())) {
            let at = (rest.0 - base.left, rest.1 - base.top);
            let place = (at.0, at.1, bw, bh);
            let words = Rect::new(at.0 as f32 + b.x * k, at.1 as f32 + b.y * k, b.w * k, b.h * k);
            if self.deep.as_ref().is_none_or(|d| !d.fits(place, words)) {
                let (w, h) = self.monitor.size();
                self.deep = Some(Deep { place, words, front: Front::new(art, *size, (w as f32, h as f32), at, (bw, bh), words) });
            }
            if let Some(front) = self.deep.as_ref().and_then(|d| d.front.as_ref()) {
                bmp.touch_up(k, |c| c.go_behind(front, (0, 0), None));
            }
        }
        if let Some(p) = painted {
            self.hits = p.hits;
            self.boxes = p.modules;
        }
        self.origin = (x, y);
        self.backdrop(bw, bh);
        bmp.present(self.hwnd, x, y, bw, bh, 255);
        self.show();
    }

    fn show(&mut self) {
        if !std::mem::replace(&mut self.shown, true) {
            self.raised = self.surface.on_top();
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                let after = if self.surface.on_top() { HWND_TOPMOST } else { HWND_BOTTOM };
                let _ = SetWindowPos(self.hwnd, Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }

    fn present_strip(&mut self, rect: Rect, k: f32, scratch: &mut Option<Bitmap>) {
        let b = self.monitor.bounds;
        let (x, y) = (b.left + (rect.x * k) as i32, b.top + (rect.y * k) as i32);
        let (w, h) = ((rect.w * k) as i32, (rect.h * k) as i32);
        let (x, y, w, h) = match self.surface.edge {
            Edge::Top => (x, b.top, w, PEEK_STRIP),
            Edge::Bottom => (x, b.bottom - PEEK_STRIP, w, PEEK_STRIP),
            Edge::Left => (b.left, y, PEEK_STRIP, h),
            Edge::Right => (b.right - PEEK_STRIP, y, PEEK_STRIP, h),
        };
        let Some(bmp) = grow_scratch(scratch, w, h) else { return };
        bmp.draw(w, h, 1.0, |c| c.fill(Rect::new(0.0, 0.0, w as f32, h as f32), 0.0, Color::BLACK.with_alpha(1.0 / 255.0)));
        self.hits.clear();
        self.origin = (x, y);
        self.backdrop(0, 0);
        bmp.present(self.hwnd, x, y, w, h, 255);
        self.show();
    }

    fn backdrop(&mut self, w: i32, h: i32) {
        let round = (self.look.radius * self.monitor.scale * 2.0).min(w.min(h) as f32) as i32;
        let want = if !self.look.blur.by_windows() || w == 0 { None } else { Some((self.look.blur, w, h, round, self.look.surface)) };
        if want == self.blurred {
            return;
        }
        unsafe {
            match want {
                Some((_, w, h, r, _)) => {
                    SetWindowRgn(self.hwnd, Some(CreateRoundRectRgn(0, 0, w + 1, h + 1, r, r)), true);
                }
                None => {
                    SetWindowRgn(self.hwnd, None, true);
                }
            }
        }
        if want.map(|w| (w.0, w.4)) != self.blurred.map(|b| (b.0, b.4)) {
            accent(self.hwnd, want.map_or(Blur::None, |w| w.0), self.look.surface);
        }
        self.blurred = want;
    }

    fn near_edge(&self) -> bool {
        let (x, y) = window::cursor_pos();
        let (b, mut r) = (self.monitor.bounds, self.frame);
        match self.surface.edge {
            Edge::Top => r.top = b.top,
            Edge::Bottom => r.bottom = b.bottom,
            Edge::Left => r.left = b.left,
            Edge::Right => r.right = b.right,
        }
        !self.concealed() && x >= r.left && x < r.right && y >= r.top && y < r.bottom
    }

    pub fn slide_to(&mut self, hidden: bool) {
        self.anim.aim(slide_key(), if hidden { 1.0 } else { 0.0 });
        self.dirty = true;
    }

    pub fn concealed(&self) -> bool {
        self.anim.target(slide_key()) > 0.5
    }

    pub fn local(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 / self.monitor.scale, y as f32 / self.monitor.scale)
    }

    pub fn hit(&self, x: i32, y: i32) -> Option<&Hit> {
        let (x, y) = self.local(x, y);
        self.hits.iter().rev().find(|h| h.rect.contains(x, y))
    }

    pub fn rest(&self) -> Rect {
        layout::place(&self.surface, self.area, (0.0, 0.0))
    }

    pub fn carry(&mut self, r: Rect) {
        self.carried = Some(r);
        let (k, b) = (self.monitor.scale, self.monitor.bounds);
        self.origin = (b.left + ((r.x - self.pad) * k).round() as i32, b.top + ((r.y - self.pad) * k).round() as i32);
        unsafe {
            let _ = SetWindowPos(self.hwnd, None, self.origin.0, self.origin.1, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    pub fn screen(&self, r: Rect) -> RECT {
        let k = self.monitor.scale;
        let (x, y) = self.origin;
        RECT {
            left: x + (r.x * k) as i32,
            top: y + (r.y * k) as i32,
            right: x + (r.right() * k) as i32,
            bottom: y + (r.bottom() * k) as i32,
        }
    }

    pub fn pointer(&mut self, at: Option<(i32, i32)>) {
        self.inside = at.is_some();
        match at {
            Some(_) => {
                self.hide_at = None;
                if self.concealed() {
                    self.slide_to(false);
                }
            }
            None if self.hides() => self.hide_at = Some(Instant::now() + Duration::from_millis(450)),
            None => {}
        }
        let key = at.and_then(|(x, y)| self.hit(x, y)).map(|h| h.key);
        self.dirty |= self.anim.hover(key);
        let vertical = self.surface.vertical();
        let waves: Vec<String> = self.surface.modules.iter().filter(|m| m.enabled && modules::magnifies(m)).map(|m| m.id.clone()).collect();
        for id in waves {
            let wave = key_of(&("wave", &id));
            let over = at.and_then(|(x, y)| {
                let (x, y) = self.local(x, y);
                let b = self.boxes.iter().find(|b| b.0 == id)?.1;
                b.inset(-4.0).contains(x, y).then(|| if vertical { y - b.cy() } else { x - b.cx() })
            });
            if let Some(d) = over {
                self.anim.set(key_of(&("at", &id)), d);
            }
            self.anim.aim(wave, if over.is_some() { 1.0 } else { 0.0 });
            self.dirty = true;
        }
    }

    pub fn tick(&mut self, now: Instant) {
        if self.hide_at.is_some_and(|t| now >= t) {
            self.hide_at = None;
            if !self.inside && self.near_edge() {
                self.hide_at = Some(now + Duration::from_millis(450));
            } else if !self.inside {
                self.slide_to(true);
            }
        }
        if self.anim.busy() {
            self.anim.step(now);
            self.dirty = true;
        }
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        self.release();
        window::destroy(self.hwnd);
    }
}

#[repr(C)]
struct Policy {
    state: u32,
    flags: u32,
    color: u32,
    animation: u32,
}

#[repr(C)]
struct Attribute {
    kind: u32,
    data: *mut Policy,
    size: usize,
}

pub fn accent(h: HWND, blur: Blur, tint: Color) {
    type Set = unsafe extern "system" fn(HWND, *mut Attribute) -> BOOL;
    let q = |v: f32| (v * 255.0) as u32;
    let state = match blur {
        Blur::None | Blur::Liquid => 0,
        Blur::Blur => 3,
        Blur::Acrylic => 4,
    };
    let color = 0x30 << 24 | q(tint.b) << 16 | q(tint.g) << 8 | q(tint.r);
    let mut p = Policy { state, flags: 0, color, animation: 0 };
    let mut a = Attribute { kind: 19, data: &mut p, size: size_of::<Policy>() };
    unsafe {
        let name = wide("user32.dll");
        let Some(f) = GetModuleHandleW(PCWSTR(name.as_ptr())).ok().and_then(|m| GetProcAddress(m, s!("SetWindowCompositionAttribute"))) else { return };
        let f: Set = std::mem::transmute(f);
        let _ = f(h, &mut a);
    }
}

