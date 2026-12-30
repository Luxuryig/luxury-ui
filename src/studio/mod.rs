mod card;
mod designs;
mod finder;
mod guide;
pub mod kit;
mod make;
mod pages;
pub mod palettes;
mod plans;
mod report;
pub mod setup;
mod shots;
mod stage;
mod tidy;

pub use finder::names as settings;
pub use shots::export as export_shots;

use crate::events::{self, Button, Event};
use crate::feeds::Feeds;
use crate::gallery::Gallery;
use crate::gfx::text;
use crate::gfx::{Canvas, Color, Image, Paint};
use crate::lang::fill;
use crate::model::*;
use crate::store::{self, log};
use crate::view::{self, key_of};
use crate::win::dialog;
use crate::win::ipc::{self, Verb};
use crate::win::monitor::{self, Monitor};
use crate::win::surface::Bitmap;
use crate::win::{apps, self, clipboard, safety, sensors, update::{self, Status}, windows as wins};
use crate::shell::Extra;
use crate::{presets, script, seelen, share, window};
use kit::*;
use stage::{Selection, Stage};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmFlush, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{GetDC, ReleaseDC};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::DragAcceptFiles;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Setups,
    Look,
    Layout,
    Wallpaper,
    Windows,
    Launcher,
    Scenes,
    Computer,
    Make,
}

const PAGES: [(Page, &str, &str); 8] = [
    (Page::Setups, "Setups", "\u{E8A1}"),
    (Page::Look, "Look", "\u{E790}"),
    (Page::Layout, "Layout", "\u{F246}"),
    (Page::Wallpaper, "Wallpaper", "\u{E8B9}"),
    (Page::Windows, "Windows", "\u{E7C4}"),
    (Page::Launcher, "Launcher", "\u{E721}"),
    (Page::Scenes, "Scenes", "\u{E708}"),
    (Page::Computer, "This PC", "\u{E7F8}"),
];

#[derive(Clone, PartialEq)]
pub enum Dialog {
    Guide(guide::Guide),
    Welcome,
    News,
    Delete(String),
    Paste(String),
    Card,
    Restore,
    Clash,
    Brought(Box<seelen::Brought>),
    Trust(Box<Trust>),
    Keys,
    Find(String, usize),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Copied {
    Surface(Box<Surface>, String),
    Part(Box<Module>, u32),
}

#[derive(Clone, PartialEq)]
pub struct Trust {
    pub what: String,
    pub uses: String,
    pub sites: Vec<String>,
    pub code: String,
    pub odd: bool,
    pub passes: Vec<String>,
    pub next: Option<Todo>,
}

impl Trust {
    pub fn sites_shown(&self) -> String {
        let mut out = String::new();
        for (n, s) in self.sites.iter().enumerate() {
            if out.len() + s.len() > 420 {
                return fill("{} and {} more, see the code", &[&out, &(self.sites.len() - n).to_string()]);
            }
            out += if n > 0 { ", " } else { "" };
            out += s;
        }
        out
    }

    fn add(&mut self, other: Self) {
        let mut uses: Vec<&str> = self.uses.split(", ").chain(other.uses.split(", ")).filter(|u| !u.is_empty()).collect();
        uses.sort();
        uses.dedup();
        self.uses = uses.join(", ");
        self.what = "More than one setup".into();
        self.sites.extend(other.sites);
        self.sites.sort();
        self.sites.dedup();
        self.code.push_str(&other.code);
        self.odd |= other.odd;
        self.passes.extend(other.passes);
    }
}

#[derive(Clone, PartialEq)]
pub enum Todo {
    Switch(String),
    Adopt(Box<Profile>),
    Mac(bool, bool),
    Duplicate,
    Import,
    Export,
    Backup,
    BringBack,
    Paste,
    Card,
    PickWallpaper,
    PickPhoto(String, String),
    PickPart(String, String, bool),
    Example(String, String),
    PickCode(String, String),
    NewCode(String, String, usize),
    KeepCode(String, String),
    Page(&'static str),
    Show(String),
    Allow(Box<Trust>),
    PickPreview,
    PickFolder,
    PickIcon(String),
    DropIcon(String),
    IconPack,
    DropIcons,
    TurnOn,
    TurnOnAnyway,
    Seelen,
    Brought(Box<Profile>),
    TurnOff,
    RestoreNow,
    CopyCode,
    CopyPiece(Box<Surface>),
    AddPiece(Box<Surface>),
    OpenLogs,
    Report,
    Standby(bool),
    Look,
    Update,
    FixStart,
    ReloadApps,
    Resize,
    Begin,
    ThrowAway,
    Luck,
    Mend,
    Tidy,
    Settle,
    Plan(usize),
}

pub struct Studio {
    hwnd: HWND,
    scale: f32,
    size: (i32, i32),
    bitmap: Option<Bitmap>,
    kit: Kit,
    mouse: Input,
    profile: Profile,
    state: State,
    trusting: Option<Trust>,
    saved: State,
    usable: Option<(Instant, String, Rect)>,
    base: Profile,
    seen: store::Stamps,
    all: Vec<Profile>,
    presets: Vec<Profile>,
    page: Page,
    tab: usize,
    looking: bool,
    sel: Selection,
    undo: Vec<Profile>,
    redo: Vec<Profile>,
    last: (u64, Instant),
    feeds: Feeds,
    stage: Stage,
    backdrop: Option<Image>,
    thumbs: HashMap<String, (Profile, Image)>,
    thumb_todo: Vec<Profile>,
    dialog: Option<Dialog>,
    toast: Option<(String, Instant)>,
    todo: Vec<Todo>,
    monitors: Vec<Monitor>,
    monitor: usize,
    push_at: Option<Instant>,
    save_at: Option<Instant>,
    stuck: bool,
    leaving: bool,
    redo_at: Option<Instant>,
    check_at: Instant,
    running: bool,
    pending: bool,
    crashed: bool,
    seelen: Option<std::path::PathBuf>,
    memory: Option<f32>,
    fonts: Vec<String>,
    carry: Option<(String, (f32, f32))>,
    mix: (usize, [bool; 4]),
    finds: [String; 2],
    group: usize,
    copied: Option<Copied>,
    open_apps: Vec<String>,
    card: card::Options,
    dirty: bool,
    closing: bool,
    stepped: bool,
    recoloring: bool,
    stage_rect: Rect,
    facing: bool,
    start: usize,
    made: Option<String>,
    step: usize,
    looks: usize,
    inside: bool,
    plan: Option<(String, usize)>,
    plans: Option<(Theme, Wallpaper, Vec<Vec<Surface>>)>,
    matches: Option<[crate::gfx::art::Palette; 4]>,
    open: HashSet<&'static str>,
    troubles: Vec<tidy::Trouble>,
    fine: Vec<tidy::Trouble>,
    checked: Option<Profile>,
}

const REMOVED: &str = "Removed. Ctrl+Z brings it back";
const NAV: f32 = 184.0;
const SIDE: f32 = 324.0;
const TOP: f32 = 60.0;
const SHELF: f32 = 176.0;
const TABS: f32 = 42.0;

pub fn run(setting: Option<String>) -> i32 {
    if ipc::host().is_none() && ipc::guard().is_none() && window::find("LuxuryStudio").is_none() && store::load_state().updates && update::start(false, false, true) {
        return 0;
    }
    unsafe {
        if let Ok(h) = FindWindowW(window::STUDIO_CLASS, PCWSTR::null()) {
            wins::activate(h);
            if let Some(name) = setting {
                ipc::post(h, Verb::Seek, &name);
            }
            return 0;
        }
    }
    window::register(window::STUDIO_CLASS);
    let (x, y) = window::cursor_pos();
    let Some(m) = monitor::at(x, y) else { return 3 };
    let k = m.scale;
    let (ww, wh) = (m.work.right - m.work.left, m.work.bottom - m.work.top);
    let (w, h) = (((1360.0 * k) as i32).min(ww - 40), ((860.0 * k) as i32).min(wh - 40));
    let (l, t) = (m.work.left + (ww - w) / 2, m.work.top + (wh - h) / 2);
    window::set_min_size(1080, 700);
    let r = RECT { left: l, top: t, right: l + w, bottom: t + h };
    let hwnd = match window::create(window::STUDIO_CLASS, "Luxury UI", WINDOW_EX_STYLE(0), WS_OVERLAPPEDWINDOW, r, window::APP) {
        Ok(h) => h,
        Err(e) => {
            log("studio", e);
            return 3;
        }
    };
    dress(hwnd);
    unsafe {
        DragAcceptFiles(hwnd, true);
    }
    let mut s = Studio::new(hwnd, k);
    s.resize();
    if let Some(name) = setting {
        s.open_setting(&name);
    }
    s.frame(Input::default());
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }
    s.paint();
    while !s.closing {
        if !window::pump() {
            break;
        }
        while let Some(e) = events::pop() {
            s.handle(e);
        }
        s.tick(Instant::now());
        if !s.closing {
            window::wait(s.next(Instant::now()));
        }
    }
    s.keep();
    window::destroy(hwnd);
    ipc::send(Verb::Reload, "");
    0
}

fn dress(hwnd: HWND) {
    for (what, v) in [(DWMWA_USE_IMMERSIVE_DARK_MODE, 1u32), (DWMWA_CAPTION_COLOR, 0x0012_1014), (DWMWA_BORDER_COLOR, 0x0036_2A30)] {
        unsafe {
            let _ = DwmSetWindowAttribute(hwnd, what, &v as *const u32 as _, 4);
        }
    }
}

fn untouched(mine: &Profile, preset: &Profile) -> bool {
    let plain = |p: &Profile| {
        let mut p = Profile { id: String::new(), name: String::new(), ..p.clone() };
        p.launcher.hotkey.clear();
        for s in &mut p.surfaces {
            s.id.clear();
            for m in &mut s.modules {
                m.id.clear();
                m.settings.remove("pinned");
                m.settings.remove("apps");
            }
        }
        p
    };
    let same_name = mine.name.strip_prefix(preset.name.as_str()).is_some_and(|rest| rest.trim().chars().all(|c| c.is_ascii_digit()));
    same_name && plain(mine) == plain(preset)
}

impl Studio {
    fn new(hwnd: HWND, scale: f32) -> Self {
        let mut feeds = Feeds::new(hwnd.0 as isize);
        feeds.load_apps();
        let mut s = Self::bare(feeds, scale, store::load_active());
        s.hwnd = hwnd;
        s.state = store::load_state();
        crate::lang::whole();
        crate::lang::choose(&s.state.language);
        s.saved = s.state.clone();
        s.base = s.profile.clone();
        s.seen = store::stamps(&s.profile.id);
        s.all = store::load_profiles();
        s.page = if s.state.welcomed { Page::Look } else { Page::Setups };
        let before = std::mem::replace(&mut s.state.version, env!("CARGO_PKG_VERSION").into());
        if before != env!("CARGO_PKG_VERSION") && s.state.guided {
            s.save_at = Some(Instant::now());
            s.dialog = Some(Dialog::News);
            s.state.guided = !guide::is_new_since(&before);
        }
        if !s.state.guided {
            s.state.guided = true;
            s.save_at = Some(Instant::now());
            s.page = Page::Setups;
            s.dialog = Some(Dialog::Guide(Default::default()));
        }
        if s.state.updates && update::possible() {
            s.feeds.look_for_update(!update::due());
        }
        monitor::resize(s.state.size);
        s.monitors = monitor::all();
        s.monitor = s.monitors.iter().position(|m| m.primary).unwrap_or(0);
        s.running = ipc::host().is_some();
        s.seelen = seelen::folder();
        s.pending = !s.running && safety::unfinished();
        s.wants();
        s
    }

    fn bare(feeds: Feeds, scale: f32, profile: Profile) -> Self {
        Self {
            hwnd: HWND::default(),
            scale,
            size: (0, 0),
            bitmap: None,
            kit: Kit::default(),
            mouse: Input { x: -1.0, y: -1.0, ..Default::default() },
            all: vec![profile.clone()],
            presets: presets::all(),
            tab: 0,
            looking: false,
            page: Page::Setups,
            sel: Selection { surface: None, module: None },
            undo: Vec::new(),
            redo: Vec::new(),
            last: (0, Instant::now()),
            feeds,
            stage: Stage::default(),
            backdrop: None,
            thumbs: HashMap::new(),
            thumb_todo: Vec::new(),
            dialog: None,
            toast: None,
            todo: Vec::new(),
            monitor: 0,
            monitors: Vec::new(),
            push_at: None,
            save_at: None,
            stuck: false,
            leaving: false,
            redo_at: None,
            check_at: Instant::now(),
            running: false,
            pending: false,
            crashed: false,
            seelen: None,
            memory: None,
            fonts: Vec::new(),
            carry: None,
            mix: (0, [true, false, false, false]),
            finds: Default::default(),
            group: 0,
            copied: None,
            open_apps: Vec::new(),
            card: card::Options { specs: true, author: true },
            dirty: true,
            closing: false,
            stepped: false,
            recoloring: false,
            stage_rect: Rect::default(),
            facing: false,
            start: 0,
            made: None,
            step: 0,
            looks: 0,
            inside: false,
            plan: None,
            plans: None,
            matches: None,
            open: HashSet::new(),
            troubles: Vec::new(),
            fine: Vec::new(),
            checked: None,
            profile,
            state: State::default(),
            trusting: None,
            saved: State::default(),
            usable: None,
            base: Profile::default(),
            seen: Default::default(),
        }
    }

    fn wants(&mut self) {
        let list: Vec<Module> = self.profile.surfaces.iter().flat_map(|s| &s.modules).filter(|m| m.kind != "visualizer").cloned().collect();
        self.feeds.studio = true;
        self.feeds.allowed.clone_from(&self.state.allowed);
        self.feeds.fonts = (self.profile.theme.font.clone(), self.profile.theme.number_font.clone());
        self.feeds.want(list.iter());
    }

    fn dips(&self) -> Rect {
        Rect::new(0.0, 0.0, self.size.0 as f32 / self.scale, self.size.1 as f32 / self.scale)
    }

    fn resize(&mut self) {
        let mut r = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut r);
            self.scale = GetDpiForWindow(self.hwnd).max(96) as f32 / 96.0;
        }
        if r.right <= 0 || r.bottom <= 0 || (self.size == (r.right, r.bottom) && self.bitmap.is_some()) {
            return;
        }
        self.size = (r.right, r.bottom);
        self.bitmap = None;
        self.bitmap = Bitmap::new(r.right, r.bottom);
        self.backdrop = None;
        self.dirty = true;
    }

    fn handle(&mut self, e: Event) {
        let at = |x: i32, y: i32, k: f32| (x as f32 / k, y as f32 / k);
        let mut i = Input { held: self.mouse.held, x: self.mouse.x, y: self.mouse.y, ..Default::default() };
        (i.ctrl, i.shift, i.alt) = (window::key_down(VK_CONTROL), window::key_down(VK_SHIFT), window::key_down(VK_MENU));
        match e {
            Event::Move(_, x, y) => (i.x, i.y) = at(x, y, self.scale),
            Event::Leave(_) if !i.held => (i.x, i.y) = (-1.0, -1.0),
            Event::Down(_, Button::Left, x, y) => {
                (i.x, i.y) = at(x, y, self.scale);
                i.down = true;
                i.held = true;
                unsafe {
                    SetCapture(self.hwnd);
                }
            }
            Event::Up(_, Button::Left, x, y) if self.mouse.held => {
                (i.x, i.y) = at(x, y, self.scale);
                i.up = true;
                i.held = false;
                window::release_mouse();
            }
            Event::Double(..) => i.double = true,
            Event::Wheel(_, d) => i.wheel = d,
            Event::Key(_, vk, m) => {
                (i.ctrl, i.shift, i.alt) = (m.ctrl, m.shift, m.alt);
                i.key = Some(vk);
                if self.shortcut(vk, &i) {
                    self.dirty = true;
                    return;
                }
            }
            Event::Char(_, c) => i.ch = Some(c),
            Event::Drop(_, files, _) => {
                let setups = |f: &&String| f.to_lowercase().ends_with(".luxe");
                if files.iter().filter(setups).count() > 1 {
                    files.iter().filter(setups).take(40).for_each(|f| self.dropped(f));
                } else if let Some(f) = files.first() {
                    self.dropped(f);
                }
                return;
            }
            Event::Size(..) | Event::Dpi(_) => {
                self.resize();
                self.frame(Input { x: i.x, y: i.y, held: i.held, ..Default::default() });
                return;
            }
            Event::Paint(_) => {
                self.paint();
                return;
            }
            Event::Active(_, true) => {
                self.monitors = monitor::all();
                self.monitor = self.monitor.min(self.monitors.len().saturating_sub(1));
                self.dirty = true;
                self.sync();
                return;
            }
            Event::Command(Verb::Seek, ref name) => {
                self.open_setting(name);
                self.dirty = true;
            }
            Event::Close(_) => {
                self.closing = self.keep();
                return;
            }
            Event::Display => {
                self.monitors = monitor::all();
                self.monitor = self.monitor.min(self.monitors.len().saturating_sub(1));
                self.dirty = true;
                return;
            }
            _ => return,
        }
        let hovering = matches!(e, Event::Move(..) | Event::Leave(_)) && !i.held && !self.dirty && self.carry.is_none();
        let editing = (self.arranging() || self.pointing()) && self.dialog.is_none() && [(self.mouse.x, self.mouse.y), (i.x, i.y)].iter().any(|p| self.stage_rect.contains(p.0, p.1));
        (self.mouse.x, self.mouse.y, self.mouse.held) = (i.x, i.y, i.held);
        if !hovering || editing || !self.kit.settled(i.x * self.scale, i.y * self.scale) {
            self.frame(i);
        }
    }

    fn shortcut(&mut self, vk: u16, i: &Input) -> bool {
        let k = VIRTUAL_KEY(vk);
        let own_text = self.page == Page::Scenes || (self.page == Page::Launcher && self.kit.typing());
        if i.ctrl && !i.alt && matches!(k, VK_Z | VK_Y) && self.dialog.is_none() && !own_text && !self.kit.recording() {
            self.kit.stop_typing();
        }
        if self.kit.typing() || self.kit.overlay.is_some() {
            return false;
        }
        if self.dialog.is_some() {
            if k == VK_ESCAPE {
                if let Some(Dialog::Guide(g)) = self.dialog.take() {
                    self.leave_guide(&g);
                }
                return true;
            }
            return false;
        }
        match k {
            VK_Z if i.ctrl && !i.shift => self.step_back(),
            VK_Y if i.ctrl => self.step_forward(),
            VK_Z if i.ctrl => self.step_forward(),
            VK_F1 => self.dialog = Some(Dialog::Keys),
            VK_F if i.ctrl && matches!(self.page, Page::Setups | Page::Layout) => self.kit.type_in(key_of(&("find", self.page as u8))),
            VK_K if i.ctrl && !i.alt => self.open_finder(),
            VK_F if i.ctrl && !i.alt => self.open_finder(),
            VK_S if i.ctrl => {
                self.save_at = Some(Instant::now());
                self.say("Saved. It also saves by itself after every change");
            }
            VK_C if i.ctrl && self.arranging() => self.copy_selected(),
            VK_V if i.ctrl && !i.alt => self.todo.push(Todo::Paste),
            VIRTUAL_KEY(d @ 0x31..=0x38) if i.ctrl && !i.alt => self.go_to(PAGES[(d - 0x31) as usize].0),
            VK_D if i.ctrl && self.arranging() => self.duplicate_surface(),
            VK_DELETE if self.arranging() => self.remove_selected(),
            VK_ESCAPE if self.sel.module.is_some() => self.sel.module = None,
            VK_ESCAPE => self.sel.surface = None,
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN if self.arranging() && !self.kit.ring => {
                let n = if i.shift { 10.0 } else { 1.0 };
                let (dx, dy) = match k {
                    VK_LEFT => (-n, 0.0),
                    VK_RIGHT => (n, 0.0),
                    VK_UP => (0.0, -n),
                    _ => (0.0, n),
                };
                self.nudge(dx, dy);
            }
            _ => return false,
        }
        true
    }

    fn arranging(&self) -> bool {
        self.page == Page::Layout || (self.page == Page::Make && matches!(self.step, 2 | 4))
    }

    fn pointing(&self) -> bool {
        matches!(self.page, Page::Setups | Page::Look | Page::Wallpaper)
    }

    fn nudge(&mut self, dx: f32, dy: f32) {
        let Some(id) = self.sel.surface.clone() else { return };
        let Some(b) = self.stage.rect_of(&id) else { return };
        let screen = self.area();
        let mut p = self.profile.clone();
        if let Some(s) = p.surfaces.iter_mut().find(|s| s.id == id && !s.is_edge()) {
            crate::layout::set_widget_position(s, screen, b.x + dx, b.y + dy);
            self.stage.shift(&id, dx, dy);
        }
        self.change(key_of("nudge"), p);
    }

    fn go_to(&mut self, page: Page) {
        self.kit.stop_typing();
        window::take_alt_space(false);
        self.open_apps.clear();
        self.facing = false;
        self.page = page;
    }

    fn copy_selected(&mut self) {
        let (s, m) = (self.sel.surface.clone().unwrap_or_default(), self.sel.module.clone().unwrap_or_default());
        if let Some(m) = self.part(&s, &m) {
            let name = crate::catalog::find(&m.kind).map_or("Part", |d| d.name);
            self.copied = Some(Copied::Part(Box::new(m.clone()), clipboard::count()));
            self.say(fill("{} copied. Pick a bar or widget and press Ctrl+V", &[own(&name)]));
        } else if let Some(s) = self.profile.surfaces.iter().find(|x| x.id == s) {
            self.todo.push(Todo::CopyPiece(Box::new(s.clone())));
        }
    }

    fn paste(&mut self) {
        let fresh = !matches!(&self.copied, Some(Copied::Part(_, n)) if *n == clipboard::count());
        let text = clipboard::read().filter(|t| fresh && share::looks_like_code(t));
        if let Some(code) = text.filter(|t| !matches!(&self.copied, Some(Copied::Surface(_, c)) if c == t.trim())) {
            return match share::open(&code) {
                Ok(share::Shared::Setup(p)) => self.todo.push(Todo::Adopt(p)),
                Ok(share::Shared::Piece(s)) => self.todo.push(Todo::AddPiece(s)),
                Err(e) => self.say(e),
            };
        }
        let mut p = self.profile.clone();
        match self.copied.clone() {
            None => self.say("Copy a widget, a part or a code first"),
            Some(Copied::Surface(s, _)) => {
                self.add_copy(*s, &mut p);
                self.go_to(Page::Layout);
                self.change(0, p);
            }
            Some(Copied::Part(mut m, _)) => {
                m.id = new_id();
                let Some(d) = crate::catalog::find(&m.kind) else { return };
                let spot = p.surfaces.iter_mut().find(|s| Some(&s.id) == self.sel.surface.as_ref());
                match spot.filter(|s| if s.is_edge() { d.in_bars } else { d.in_widgets }) {
                    Some(s) => {
                        self.sel.module = Some(m.id.clone());
                        s.modules.push(*m);
                        self.change(0, p);
                    }
                    None => self.say(fill("Pick a bar or widget that {} fits in first", &[own(d.name)])),
                }
            }
        }
    }

    fn add_copy(&mut self, mut c: Surface, p: &mut Profile) {
        c.id = new_id();
        c.name = format!("{} copy", c.name.strip_suffix(" copy").unwrap_or(&c.name));
        c.offset_x += 24.0;
        c.offset_y += 24.0;
        c.modules.iter_mut().for_each(|m| m.id = new_id());
        self.sel = Selection { surface: Some(c.id.clone()), module: None };
        p.surfaces.push(c);
    }

    fn area(&mut self) -> Rect {
        let Some(m) = self.monitors.get(self.monitor) else { return self.screen() };
        if self.profile.system.hide_taskbar && self.profile.replaces_taskbar() {
            return m.dips();
        }
        if let Some((_, _, r)) = self.usable.as_ref().filter(|u| u.0.elapsed() < Duration::from_secs(1) && u.1 == m.device) {
            return *r;
        }
        let r = m.to_dips(win::taskbar::usable(m));
        self.usable = Some((Instant::now(), m.device.clone(), r));
        r
    }

    fn screen(&self) -> Rect {
        self.monitors.get(self.monitor).map_or(Rect::new(0.0, 0.0, 1920.0, 1080.0), |m| m.dips())
    }

    fn change(&mut self, key: u64, mut p: Profile) {
        if p == self.profile {
            return;
        }
        if p.surfaces.len() > store::MOST_SURFACES {
            self.say("This setup is full. Remove something first");
            return;
        }
        if let Err(e) = store::normalize(&mut p) {
            self.say(e);
            return;
        }
        let now = Instant::now();
        let merge = key != 0 && key == self.last.0 && now.duration_since(self.last.1) < Duration::from_millis(900);
        let modules = p.surfaces.iter().map(|s| s.modules.len()).sum::<usize>() != self.profile.surfaces.iter().map(|s| s.modules.len()).sum::<usize>();
        if !self.recoloring && p.wallpaper.follow && self.profile.wallpaper.follow && palettes::colors(&p) != palettes::colors(&self.profile) {
            p.wallpaper.follow = false;
            self.say("Your own colour now. It no longer follows the wallpaper");
        }
        let old = std::mem::replace(&mut self.profile, p);
        if !merge {
            self.undo.push(old);
            if self.undo.len() > 120 {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.last = (key, now);
        self.touched(modules);
    }

    fn remake(&mut self, key: u64, p: Profile) {
        self.recoloring = true;
        self.change(key, p);
        self.recoloring = false;
    }

    fn touched(&mut self, modules: bool) {
        self.leaving = false;
        let now = Instant::now();
        self.push_at.get_or_insert(now + Duration::from_millis(50));
        self.save_at = Some(now + Duration::from_millis(600));
        if let Some(p) = self.all.iter_mut().find(|p| p.id == self.profile.id) {
            *p = self.profile.clone();
        }
        if modules {
            self.wants();
        }
        self.dirty = true;
    }

    fn new_icons(&mut self) {
        self.feeds.forget_icons();
        self.stage.stale = true;
        self.dirty = true;
        ipc::send(Verb::Icons, "");
    }

    fn step_back(&mut self) {
        if let Some(p) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.profile, p));
            self.last.0 = 0;
            self.touched(true);
        }
    }

    fn step_forward(&mut self) {
        if let Some(p) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.profile, p));
            self.last.0 = 0;
            self.touched(true);
        }
    }

    fn keep(&mut self) -> bool {
        if self.save_at.is_some() {
            self.save();
        } else {
            self.save_state();
        }
        if self.save_at.is_none() || self.leaving {
            return true;
        }
        self.leaving = true;
        self.say("This setup could not be saved. Do that again to leave it without saving");
        false
    }

    pub(super) fn language_changed(&mut self) {
        self.stage.stale = true;
        self.redo_at = Some(Instant::now());
    }

    fn save_state(&mut self) {
        if self.state == self.saved {
            return;
        }
        if store::stamps(&self.profile.id)[0] != self.seen[0] {
            self.state = store::merge(&self.saved, &self.state, &store::load_state());
        }
        match store::save_state(&self.state) {
            Ok(()) => self.saved = self.state.clone(),
            Err(e) => self.say(fill("Could not save: {}", &[&e.to_string()])),
        }
        self.seen = store::stamps(&self.profile.id);
        if self.state.active != self.profile.id {
            self.seen[0] = None;
        }
    }

    fn resize_all(&mut self) {
        if monitor::resize(self.state.size) {
            self.usable = None;
            self.monitors = monitor::all();
            self.monitor = self.monitor.min(self.monitors.len().saturating_sub(1));
            self.stage.stale = true;
            self.dirty = true;
        }
    }

    fn sync(&mut self) {
        let now = store::stamps(&self.profile.id);
        if now == self.seen || self.save_at.is_some() || self.mouse.held || self.dialog.is_some() {
            return;
        }
        self.seen = now;
        self.state = store::load_state();
        self.saved = self.state.clone();
        self.dirty = true;
        crate::lang::choose(&self.state.language);
        self.resize_all();
        let Some(p) = store::load_profile(&self.state.active).filter(|p| *p != self.profile) else { return };
        self.kit.stop_typing();
        if p.id != self.profile.id {
            self.sel = Selection { surface: None, module: None };
            self.undo.clear();
            self.redo.clear();
        } else {
            self.carry(&self.profile.clone(), &p);
        }
        self.last.0 = 0;
        self.profile = p;
        self.base = self.profile.clone();
        self.seen = store::stamps(&self.profile.id);
        if let Some(q) = self.all.iter_mut().find(|q| q.id == self.profile.id) {
            *q = self.profile.clone();
        }
        self.wants();
        self.stage.stale = true;
    }

    fn save(&mut self) {
        self.save_at = None;
        self.merge_desktop();
        self.wants();
        let same = self.profile == self.base && store::stamps(&self.profile.id)[1].is_some();
        match if same { Ok(()) } else { store::save_profile(&self.profile) } {
            Ok(()) => {
                self.base = self.profile.clone();
                (self.stuck, self.leaving) = (false, false);
            }
            Err(e) => {
                self.save_at = Some(Instant::now() + Duration::from_secs(3));
                if !std::mem::replace(&mut self.stuck, true) {
                    self.say(fill("Could not save: {}", &[&e.to_string()]));
                }
            }
        }
        let state = self.seen[0];
        self.seen = store::stamps(&self.profile.id);
        self.seen[0] = state;
        self.save_state();
    }

    fn carry(&mut self, from: &Profile, to: &Profile) {
        store::carry(&mut self.undo, from, to);
        store::carry(&mut self.redo, from, to);
    }

    fn merge_desktop(&mut self) {
        if self.base.id != self.profile.id || store::stamps(&self.profile.id)[1] == self.seen[1] {
            return;
        }
        let Some(disk) = store::load_profile(&self.profile.id).filter(|p| *p != self.base) else { return };
        let mut p = store::merge(&self.base, &self.profile, &disk);
        if store::normalize(&mut p).is_ok() && p != self.profile {
            self.carry(&self.base.clone(), &disk);
            self.profile = p;
            self.stage.stale = true;
            self.dirty = true;
            self.push_at.get_or_insert(Instant::now());
        }
    }

    fn say(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), Instant::now() + Duration::from_millis(3600)));
        self.dirty = true;
    }

    fn switch(&mut self, id: &str) -> bool {
        if !self.keep() {
            return false;
        }
        self.kit.stop_typing();
        let Some(p) = store::load_profile(id) else { return false };
        if let Some(q) = self.all.iter_mut().find(|q| self.leaving && q.id == self.base.id) {
            *q = self.base.clone();
        }
        self.base = p.clone();
        self.profile = p;
        self.made = None;
        self.state.active = id.into();
        self.undo.clear();
        self.redo.clear();
        self.sel = Selection { surface: None, module: None };
        self.save();
        self.touched(true);
        true
    }

    fn adopt(&mut self, mut p: Profile, note: &str) {
        if !self.keep() {
            return;
        }
        store::keep_pins(&mut p, &self.profile);
        p.launcher.hotkey = self.profile.launcher.hotkey.clone();
        p.id = new_id();
        for s in &mut p.surfaces {
            s.id = new_id();
            s.modules.iter_mut().for_each(|m| m.id = new_id());
        }
        let same = |n: &str, all: &[Profile]| all.iter().any(|x| x.name == n);
        if same(&p.name, &self.all) {
            let base = p.name.clone();
            p.name = (2..).map(|i| format!("{base} {i}")).find(|n| !same(n, &self.all)).unwrap_or(base);
        }
        if let Err(e) = store::save_profile(&p) {
            self.say(fill("Could not save: {}", &[&e.to_string()]));
            return;
        }
        self.all.push(p.clone());
        self.all.sort_by_key(|p| p.name.to_lowercase());
        if self.switch(&p.id) {
            self.show_mine();
            self.say(note);
        }
    }

    fn show_mine(&mut self) {
        self.tab = 2;
        self.kit.scroll.remove(&key_of(&("shelf", Page::Setups as u8, self.tab)));
    }

    fn stand_in(&self, p: &Profile) -> Option<Wallpaper> {
        if p.wallpaper.mode != PaperMode::Keep || !win::wallpaper::none_of_your_own() {
            return None;
        }
        let real = |p: &&Profile| p.wallpaper.mode == PaperMode::Image && std::path::Path::new(&p.wallpaper.image).is_file();
        Some(&self.profile).filter(real).or_else(|| self.all.iter().find(real)).map(|q| Wallpaper { follow: p.wallpaper.follow, ..q.wallpaper.clone() })
    }

    fn set_path(&mut self, surface: &str, module: &str, file: &std::path::Path) {
        let mut p = self.profile.clone();
        if let Some(m) = p.surfaces.iter_mut().filter(|s| s.id == surface).flat_map(|s| &mut s.modules).find(|m| m.id == module) {
            m.set("path", file.to_string_lossy());
        }
        self.change(0, p);
    }

    fn came_from(&mut self, before: String) {
        if self.profile.id == before {
            return;
        }
        let before = self.state.mac.get(&before).cloned().unwrap_or(before);
        self.state.mac.insert(self.profile.id.clone(), before);
        self.save_state();
    }

    fn mac(&mut self, on: bool, glass: bool) {
        let here = self.profile.id.clone();
        let there = |id: &String| self.all.iter().any(|p| p.id == *id);
        if !on {
            match self.state.mac.get(&here).filter(|id| there(id)).cloned() {
                Some(id) => {
                    if self.switch(&id) {
                        self.say(fill("Back to {}", &[&self.profile.name]));
                    }
                }
                None => self.say("Your old setup is gone. Pick another one on the Setups page"),
            }
            return;
        }
        let from = self.state.mac.get(&here).filter(|id| there(id)).unwrap_or(&here).clone();
        let alike = |id: &String| self.all.iter().any(|p| p.id == *id && presets::is_liquid(p) == glass);
        let made = self.state.mac.iter().find(|(mac, old)| **old == from && **mac != here && alike(mac)).map(|(mac, _)| mac.clone());
        if let Some(id) = made {
            if self.switch(&id) {
                self.say(if glass { "Liquid Glass is on" } else { "Mac look is on" });
            }
            return;
        }
        let p = presets::mac_from(&self.profile, glass);
        self.adopt(p, "Mac look is on. Your own setup is kept");
        self.came_from(here);
    }

    fn duplicate_surface(&mut self) {
        let mut p = self.profile.clone();
        let Some(s) = p.surfaces.iter().find(|s| Some(&s.id) == self.sel.surface.as_ref()) else { return };
        self.add_copy(s.clone(), &mut p);
        self.change(0, p);
    }

    fn remove_selected(&mut self) {
        let Some(id) = self.sel.surface.clone() else { return };
        let mut p = self.profile.clone();
        self.say(REMOVED);
        match self.sel.module.take() {
            Some(m) => p.surfaces.iter_mut().filter(|s| s.id == id).for_each(|s| s.modules.retain(|x| x.id != m)),
            None => {
                p.surfaces.retain(|s| s.id != id);
                self.sel.surface = None;
            }
        }
        self.change(0, p);
    }

    fn dropped(&mut self, file: &str) {
        let path = std::path::Path::new(file);
        match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() {
            "luxe" => match share::import(path) {
                Ok(p) => {
                    let note = fill("{} added to your setups", &[&p.name]);
                    let next = self.trust_for(&p.name, script::strangers(&p, &self.state.allowed));
                    self.adopt(p, &note);
                    let asking = self.dialog.take().filter(|d| matches!(d, Dialog::Trust(_)));
                    self.dialog = match (asking, next) {
                        (Some(Dialog::Trust(mut a)), Some(b)) => {
                            a.add(b);
                            Some(Dialog::Trust(a))
                        }
                        (asking, next) => asking.or(next.map(|t| Dialog::Trust(Box::new(t)))),
                    };
                }
                Err(e) => self.say(e),
            },
            "jpg" | "jpeg" | "png" | "bmp" | "jfif" | "webp" | "gif" | "tif" | "tiff" | "heic" | "avif" | "jxl" => {
                let Some(path) = store::plain_picture(path) else { return self.say("Windows can't open this kind of picture. Save it as PNG or JPG first") };
                let mut p = self.profile.clone();
                p.wallpaper.mode = PaperMode::Image;
                p.wallpaper.image = path.to_string_lossy().into_owned();
                self.kit.stop_typing();
                window::take_alt_space(false);
                self.page = Page::Wallpaper;
                self.change(0, p);
            }
            "lua" | "luau" if self.sel.surface.is_some() && self.sel.module.is_some() => {
                let (s, m) = (self.sel.surface.clone().unwrap_or_default(), self.sel.module.clone().unwrap_or_default());
                if self.part(&s, &m).is_some_and(|m| m.kind == "script") {
                    self.set_path(&s, &m, path);
                }
            }
            _ => self.say("Drop a .luxe setup or a picture"),
        }
    }

    fn trust_for<'a>(&self, what: &str, list: impl Iterator<Item = &'a Module>) -> Option<Trust> {
        let mut t = Trust { what: what.into(), uses: String::new(), sites: Vec::new(), code: String::new(), odd: false, passes: Vec::new(), next: None };
        let mut uses: Vec<String> = Vec::new();
        for m in list {
            let found = script::look_into(m.str("code"));
            t.odd |= found.is_err();
            let info = found.unwrap_or_default();
            t.passes.extend(script::passes(m, &info));
            t.sites.extend(info.sites);
            uses.extend(info.uses);
            t.code.push_str(m.str("code"));
            t.code.push('\n');
        }
        uses.sort();
        uses.dedup();
        t.sites.sort();
        t.sites.dedup();
        t.uses = uses.join(", ");
        (!t.passes.is_empty()).then_some(t)
    }

    fn asks_first(&mut self, what: &str, p: &Profile, next: Todo) -> bool {
        let found = self.trust_for(what, script::strangers(p, &self.state.allowed));
        let asks = found.is_some();
        if let Some(t) = found {
            self.dialog = Some(Dialog::Trust(Box::new(Trust { next: Some(next), ..t })));
            self.dirty = true;
        }
        asks
    }

    fn part(&self, surface: &str, module: &str) -> Option<&Module> {
        self.profile.surfaces.iter().filter(|s| s.id == surface).flat_map(|s| &s.modules).find(|m| m.id == module)
    }

    fn write_code(&mut self, surface: &str, module: &str, code: &str, pictures: &str) {
        let dir = store::root().join("code");
        let Some(own) = (1..).map(|n| dir.join(format!("widget {n}"))).find(|d| !d.exists()) else { return };
        let file = own.join("widget.lua");
        let done = std::fs::create_dir_all(&own).and_then(|_| std::fs::write(&file, code)).and_then(|_| script::unpack(pictures, &own));
        if let Err(e) = done {
            return self.say(fill("Could not make the file: {}", &[&e.to_string()]));
        }
        let mut p = self.profile.clone();
        if let Some(m) = p.surfaces.iter_mut().filter(|s| s.id == surface).flat_map(|s| &mut s.modules).find(|m| m.id == module) {
            m.settings.remove("code");
            m.settings.remove("pictures");
            m.set("path", file.to_string_lossy());
        }
        self.change(0, p);
        crate::win::show_code(&file.to_string_lossy());
    }

    fn run_todo(&mut self, t: Todo) {
        match t {
            Todo::Adopt(p) if self.asks_first(&p.name, &p, Todo::Adopt(p.clone())) => {}
            Todo::AddPiece(s) if self.asks_first(&s.name, &Profile { surfaces: vec![*s.clone()], ..Default::default() }, Todo::AddPiece(s.clone())) => {}
            Todo::Allow(t) => {
                let extra = (self.state.allowed.len() + t.passes.len()).saturating_sub(500);
                self.state.allowed.drain(..extra.min(self.state.allowed.len()));
                self.state.allowed.extend(t.passes);
                self.save();
                ipc::send(Verb::Reload, "");
                self.wants();
                self.stage.stale = true;
                self.dirty = true;
                if let Some(next) = t.next {
                    self.run_todo(next);
                }
            }
            Todo::PickCode(surface, module) => {
                if let Some(f) = dialog::open(self.hwnd, &dialog::CODE) {
                    self.set_path(&surface, &module, &f);
                }
            }
            Todo::NewCode(surface, module, n) => self.write_code(&surface, &module, script::STARTS[n].1, ""),
            Todo::KeepCode(surface, module) => {
                if let Some((code, pictures)) = self.part(&surface, &module).map(|m| (m.str("code").to_string(), m.str("pictures").to_string())) {
                    self.write_code(&surface, &module, &code, &pictures);
                }
            }
            Todo::Page(url) => crate::win::shell_open(url),
            Todo::Show(code) => {
                let file = std::env::temp_dir().join("Luxury UI widget code.txt");
                match std::fs::write(&file, code) {
                    Ok(()) => crate::win::shell_open(&file.to_string_lossy()),
                    Err(e) => self.say(fill("Could not show the code: {}", &[&e.to_string()])),
                }
            }
            Todo::Switch(id) => {
                let bare = self.all.iter().find(|q| q.id == id).filter(|q| self.presets.iter().any(|r| untouched(q, r))).and_then(|q| self.stand_in(q));
                if self.switch(&id)
                    && let Some(w) = bare
                {
                    let p = Profile { wallpaper: w, ..self.profile.clone() };
                    self.change(0, p);
                }
            }
            Todo::Adopt(mut p) => {
                let lent = self.stand_in(&p);
                let same = |q: &Profile| untouched(q, &p) || (lent.is_some() && untouched(&Profile { wallpaper: p.wallpaper.clone(), ..q.clone() }, &p));
                if let Some(q) = self.all.iter().map(|q| if q.id == self.profile.id { &self.profile } else { q }).find(|q| same(q)) {
                    let (id, note) = (q.id.clone(), fill("Opened {}, you already have this one", &[&q.name]));
                    if id == self.profile.id || self.switch(&id) {
                        if let Some(w) = lent.filter(|_| self.profile.wallpaper.mode == PaperMode::Keep) {
                            let p = Profile { wallpaper: w, ..self.profile.clone() };
                            self.change(0, p);
                        }
                        self.show_mine();
                        self.say(note);
                    }
                    return;
                }
                if let Some(w) = lent {
                    p.wallpaper = w;
                }
                let note = fill("{} is now yours to edit", &[&p.name]);
                let mac = p.id.starts_with("preset-mac");
                let before = self.profile.id.clone();
                self.adopt(*p, &note);
                if mac {
                    self.came_from(before);
                }
            }
            Todo::Mac(on, glass) => self.mac(on, glass),
            Todo::Duplicate => {
                let p = self.profile.clone();
                self.adopt(p, "Copy made");
            }
            Todo::Import => {
                if let Some(f) = dialog::open(self.hwnd, &dialog::SETUPS) {
                    self.dropped(&f.to_string_lossy());
                }
            }
            Todo::Export => {
                if let Some(f) = dialog::save(self.hwnd, &dialog::SETUPS, &self.profile.name) {
                    match share::export(&self.profile, &f) {
                        Ok(()) => self.say("Setup saved. Anyone with Luxury UI can open it"),
                        Err(e) => self.say(e),
                    }
                }
            }
            Todo::Paste => self.paste(),
            Todo::Backup => {
                if !self.keep() {
                    return;
                }
                let day = win::clock::date(&win::clock::now(), "yyyy-MM-dd");
                if let Some(f) = dialog::save(self.hwnd, &dialog::BACKUP, &format!("Luxury UI backup {day}")) {
                    let all = store::load_profiles();
                    let n = all.len();
                    match store::write_backup(&f, &all, &self.state) {
                        Ok(()) => self.say(fill("Backup saved, setups in it: {}. Keep the file somewhere safe", &[&n.to_string()])),
                        Err(e) => self.say(fill("Could not save: {}", &[&e.to_string()])),
                    }
                }
            }
            Todo::BringBack => {
                let Some(f) = dialog::open(self.hwnd, &dialog::BACKUP) else { return };
                if !self.keep() {
                    return;
                }
                match store::read_backup(&f, &self.all) {
                    Ok((list, scenes, shortcuts, words)) => {
                        let mut n = 0;
                        let ask = self.trust_for(crate::lang::tr("This backup"), list.iter().flat_map(|p| script::strangers(p, &self.state.allowed)));
                        for p in list {
                            if let Err(e) = store::save_profile(&p) {
                                return self.say(fill("Could not save: {}", &[&e.to_string()]));
                            }
                            self.all.push(p);
                            n += 1;
                        }
                        self.all.sort_by_key(|p| p.name.to_lowercase());
                        let (more, own_scenes) = store::bring(&mut self.state, scenes, shortcuts, words);
                        self.save_state();
                        self.go_to(Page::Setups);
                        self.show_mine();
                        self.say(match (n, more) {
                            (0, 0) if own_scenes => "Nothing new to bring back. Your own scenes stay as they are".into(),
                            (0, 0) => "You already have everything in that backup".into(),
                            (0, _) => "Your scenes, shortcuts and words are back".into(),
                            (n, 0) => fill("Setups brought back: {}. Yours are untouched", &[&n.to_string()]),
                            (n, _) => fill("Setups brought back: {}, with scenes, shortcuts and words. Yours are untouched", &[&n.to_string()]),
                        });
                        if let Some(t) = ask {
                            self.dialog = Some(Dialog::Trust(Box::new(t)));
                        }
                    }
                    Err(e) => self.say(e),
                }
            }
            Todo::Card => {
                if let Some(f) = dialog::save(self.hwnd, &dialog::PNG, &format!("{} setup", card::title(&self.profile))) {
                    let img = card::render(&self.profile, &self.feeds, &self.card);
                    match img.save_png(&f) {
                        Ok(()) => self.say("Card saved"),
                        Err(e) => self.say(fill("Could not save: {}", &[&e.to_string()])),
                    }
                }
            }
            Todo::PickWallpaper => {
                if let Some(f) = dialog::open(self.hwnd, &dialog::PICTURES) {
                    self.dropped(&f.to_string_lossy());
                }
            }
            Todo::PickPhoto(surface, module) => {
                if let Some(f) = dialog::open(self.hwnd, &dialog::PICTURES) {
                    match store::plain_picture(&f) {
                        Some(f) => self.set_path(&surface, &module, &f),
                        None => self.say("Windows can't open this kind of picture. Save it as PNG or JPG first"),
                    }
                }
            }
            Todo::PickPart(surface, module, folder) => {
                if let Some(f) = if folder { dialog::folder(self.hwnd) } else { dialog::open(self.hwnd, &dialog::TEXT) } {
                    self.set_path(&surface, &module, &f);
                }
            }
            Todo::Example(surface, module) => {
                let dir = store::root().join("custom");
                let free = (1..).map(|n| dir.join(format!("part {n}.txt"))).find(|f| !f.exists());
                if let Some(f) = free {
                    match std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&f, crate::custom::EXAMPLE)) {
                        Ok(()) => {
                            self.set_path(&surface, &module, &f);
                            crate::win::shell_open(&f.to_string_lossy());
                        }
                        Err(e) => self.say(fill("Could not make the file: {}", &[&e.to_string()])),
                    }
                }
            }
            Todo::PickFolder => {
                if let Some(f) = dialog::folder(self.hwnd) {
                    let mut p = self.profile.clone();
                    p.wallpaper.folder = f.to_string_lossy().into_owned();
                    self.change(0, p);
                }
            }
            Todo::PickIcon(name) => {
                let Some(f) = dialog::open(self.hwnd, &dialog::ICONS) else { return };
                let saved = std::fs::create_dir_all(store::icons_dir()).is_ok() && Image::load(&f, 256).is_some_and(|i| i.save_icon(&apps::icon_file(&name, "png")).is_ok());
                if saved { self.new_icons() } else { self.say("That picture could not be used") }
            }
            Todo::DropIcon(name) => {
                if let Some(f) = apps::own_icon(&name) {
                    let _ = std::fs::remove_file(f);
                }
                self.new_icons();
            }
            Todo::IconPack => {
                let Some(dir) = dialog::folder(self.hwnd) else { return };
                let usable = |f: &std::path::PathBuf| f.extension().is_some_and(|e| ["png", "ico", "jpg"].iter().any(|k| e.eq_ignore_ascii_case(k)));
                let files: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(usable).take(5000).collect();
                let found: Vec<_> = self.feeds.apps.iter().filter_map(|a| Some((&a.name, apps::best_match(&a.name, &files)?))).collect();
                let pack = apps::pack_dir();
                let fresh = pack.with_extension("new");
                let _ = std::fs::remove_dir_all(&fresh);
                let _ = std::fs::create_dir_all(&fresh);
                let put = |name: &str, from: &std::path::Path| Image::load(from, 256)?.save_icon(&fresh.join(apps::icon_file(name, "png").file_name()?)).ok();
                match found.into_iter().filter(|(name, from)| put(name, from).is_some()).count() {
                    0 => {
                        let _ = std::fs::remove_dir_all(&fresh);
                        self.say("No picture in that folder is named after one of your apps")
                    }
                    n => {
                        let old = pack.with_extension("old");
                        let _ = std::fs::remove_dir_all(&old);
                        let _ = std::fs::rename(&pack, &old);
                        if let Err(e) = std::fs::rename(&fresh, &pack) {
                            let _ = std::fs::rename(&old, &pack);
                            self.say(fill("Could not save: {}", &[&e.to_string()]));
                            return;
                        }
                        let _ = std::fs::remove_dir_all(&old);
                        self.new_icons();
                        self.say(fill("Icons changed: {}", &[&n.to_string()]));
                    }
                }
            }
            Todo::DropIcons => {
                let _ = std::fs::remove_dir_all(apps::pack_dir());
                self.new_icons();
            }
            Todo::PickPreview => {
                let mut p = self.profile.clone();
                if let Some(w) = self.stage.wall() {
                    palettes::apply(&mut p, &crate::gfx::art::palette_of(w));
                }
                let placed = self.stage.placed.clone();
                self.suit_walls(&mut p, &placed);
                self.remake(self.last.0, p);
            }
            Todo::Seelen => {
                let Some(dir) = self.seelen.clone() else { return };
                match seelen::bring(&dir, &self.feeds.apps) {
                    Ok(b) => self.dialog = Some(Dialog::Brought(Box::new(b))),
                    Err(e) => self.say(e),
                }
            }
            Todo::Brought(mut p) => {
                seelen::keep_picture(&mut p);
                self.adopt(*p, "Your Seelen setup is here. Look around, then press Turn on");
            }
            Todo::TurnOn if self.seelen.is_some() && seelen::running() => self.dialog = Some(Dialog::Clash),
            Todo::TurnOn | Todo::TurnOnAnyway => {
                self.state.welcomed = true;
                self.save();
                let _ = std::fs::remove_file(store::root().join("crashed"));
                store::remove_json(&win::wallpaper::worn_file());
                match win::spawn_self(&["--guard"]) {
                    Ok(_) => {
                        self.running = true;
                        self.pending = false;
                        self.crashed = false;
                        self.check_at = Instant::now() + Duration::from_secs(3);
                        self.say("Your setup is on");
                    }
                    Err(e) => self.say(fill("Could not start: {}", &[&e.to_string()])),
                }
            }
            Todo::TurnOff => {
                if !ipc::stop() && ipc::host().is_some() {
                    self.say(fill("The desktop is not answering. Press {} to restore Windows", &[crate::guard::PANIC_KEYS]));
                    return;
                }
                self.running = false;
                self.check_at = Instant::now() + Duration::from_secs(3);
                self.say("Off. Windows is back to how it was");
            }
            Todo::RestoreNow => {
                let asked = ipc::stop();
                if !asked {
                    safety::restore_all();
                }
                self.running = false;
                self.pending = !asked && safety::unfinished();
                self.check_at = Instant::now() + Duration::from_secs(3);
                self.say(if self.pending { "Something could not be put back yet. Try again in a moment" } else { "Windows restored" });
            }
            Todo::CopyCode => {
                match share::whole(&self.profile).map(|p| share::encode(&p)).and_then(share::checked) {
                    Ok(code) => self.say(if clipboard::write(self.hwnd, &code) { "Code copied. Paste it anywhere" } else { "The clipboard is busy, try again" }),
                    Err(e) => self.say(e),
                }
            }
            Todo::CopyPiece(s) => {
                match share::whole_piece(&s).map(|s| share::encode_piece(&s)).and_then(share::checked) {
                    Ok(code) => {
                        let done = clipboard::write(self.hwnd, &code);
                        self.copied = Some(Copied::Surface(s.clone(), code));
                        self.say(if done { fill("Code for {} copied. Paste it anywhere", &[own(&s.name)]) } else { "The clipboard is busy, try again".into() });
                    }
                    Err(e) => self.say(e),
                }
            }
            Todo::AddPiece(_) if self.profile.surfaces.len() >= store::MOST_SURFACES => self.say("This setup is full. Remove something first"),
            Todo::AddPiece(mut s) => {
                s.monitor = self.target();
                s.id = new_id();
                s.modules.iter_mut().for_each(|m| m.id = new_id());
                let (id, note) = (s.id.clone(), fill("{} added. Undo takes it away again", &[own(&s.name)]));
                let mut p = self.profile.clone();
                p.surfaces.push(*s);
                store::keep_pins(&mut p, &self.profile);
                self.kit.stop_typing();
                window::take_alt_space(false);
                if !self.arranging() {
                    self.page = Page::Layout;
                }
                self.suit_new(&mut p, &id);
                self.remake(0, p);
                self.sel = Selection { surface: Some(id), module: None };
                self.say(note);
            }
            Todo::FixStart => {
                let done = wins::restart_menus() > 0;
                self.say(if done { "The Start menu was restarted. Press the Windows key" } else { "Windows did not allow it. Restart the PC instead" });
            }
            Todo::Look => {
                self.looking = true;
                self.feeds.look_for_update(false);
            }
            Todo::Update => {
                if self.keep() {
                    if update::start(true, false, true) {
                        self.say("Updating. Luxury UI opens again in a moment");
                    } else {
                        self.feeds.update = Some(Status::Refused);
                    }
                }
            }
            Todo::Standby(show) => {
                self.save_state();
                ipc::send(Verb::Standby, if show { "show" } else { "" });
            }
            Todo::OpenLogs => win::shell_open(&store::root().to_string_lossy()),
            Todo::Report => {
                let words = report::words(&self.profile, &self.state, &self.monitors, self.running);
                self.say(if clipboard::write(self.hwnd, &words) { "Report copied. Read it, then paste it where you write about the problem" } else { "The clipboard is busy, try again" });
            }
            Todo::ReloadApps => self.feeds.reload_apps(),
            Todo::Begin => self.begin(),
            Todo::ThrowAway => self.throw_away(),
            Todo::Luck => self.luck(),
            Todo::Mend => self.mend(),
            Todo::Tidy => self.tidy_up(),
            Todo::Settle => self.settle_style(),
            Todo::Plan(n) => self.use_plan(n),
            Todo::Resize => {
                self.resize_all();
                self.save();
                ipc::send(Verb::Reload, "");
            }
        }
    }

    fn tick(&mut self, now: Instant) {
        for t in std::mem::take(&mut self.todo) {
            self.run_todo(t);
        }
        let changed = self.feeds.drain() | self.feeds.tick(now);
        let needs = self.profile.surfaces.iter().fold(0, |n, s| n | view::needs(s));
        if changed & (needs | crate::feeds::bit::APPS) & !crate::feeds::bit::SPECTRUM != 0 {
            self.stage.stale = true;
            self.dirty = true;
        }
        if let Some(c) = self.feeds.new_color.take() {
            if let Some(((id, alpha), c)) = self.kit.dropper.take().zip(c) {
                self.kit.show_color(id, Color::hex(&c).with_alpha(alpha));
            }
            self.dirty = true;
        }
        if self.kit.dropper.is_some() {
            self.feeds.pick_color();
        }
        if changed & crate::feeds::bit::UPDATE != 0 {
            self.looking = false;
            self.dirty = true;
        }
        self.dirty |= changed & crate::feeds::bit::SHARED != 0;
        if changed & crate::feeds::bit::APPS != 0 {
            self.redo_at = Some(now + Duration::from_millis(500));
        }
        if self.redo_at.is_some_and(|t| now >= t) {
            self.redo_at = None;
            self.thumb_todo = self.thumbs.drain().filter(|t| t.0 == t.1.0.id).map(|t| t.1.0).collect();
        }
        if self.push_at.is_some_and(|t| now >= t) {
            self.push_at = None;
            if self.running
                && let Ok(json) = serde_json::to_string(&self.profile)
            {
                ipc::send(Verb::Apply, &json);
            }
        }
        if self.save_at.is_some_and(|t| now >= t) {
            self.save();
        }
        if now >= self.check_at {
            self.check_at = now + Duration::from_secs(2);
            self.sync();
            let host = ipc::host();
            let running = host.is_some();
            let memory = host.map(|h| [Some(h), window::find("LuxuryGuard")].into_iter().flatten().filter_map(|h| sensors::process_memory(wins::pid(h))).sum::<usize>() as f32 / 1_048_576.0);
            let pending = !running && safety::unfinished();
            let crashed = !running && store::root().join("crashed").exists();
            let near = |a: Option<f32>, b: Option<f32>| (a.unwrap_or(0.0) - b.unwrap_or(0.0)).abs() < 0.1;
            if running && !self.running {
                self.push_at = Some(now);
            }
            if running != self.running || pending != self.pending || crashed != self.crashed || !near(memory, self.memory) {
                (self.running, self.pending, self.crashed, self.memory) = (running, pending, crashed, memory);
                self.dirty = true;
            }
        }
        if self.toast.as_ref().is_some_and(|t| now >= t.1) {
            self.toast = None;
            self.dirty = true;
        }
        if let Some(p) = self.thumb_todo.pop() {
            self.make_thumb(p);
            self.dirty = true;
        }
        let moving = self.kit.anim.busy();
        if moving {
            self.kit.anim.step(now);
        }
        if (self.dirty || moving) && !self.minimised() {
            let i = Input { x: self.mouse.x, y: self.mouse.y, held: self.mouse.held, ..Default::default() };
            self.frame(i);
            if moving {
                unsafe {
                    let _ = DwmFlush();
                }
            }
        }
        self.feeds.load_wanted();
    }

    fn minimised(&self) -> bool {
        unsafe { IsIconic(self.hwnd).as_bool() }
    }

    fn next(&self, now: Instant) -> Option<Instant> {
        if (self.dirty || self.kit.anim.busy()) && !self.minimised() || !self.todo.is_empty() || !self.thumb_todo.is_empty() {
            return Some(now);
        }
        [self.push_at, self.save_at, self.redo_at, Some(self.check_at), self.toast.as_ref().map(|t| t.1), self.feeds.next(now)].into_iter().flatten().min()
    }

    fn make_thumb(&mut self, mut p: Profile) {
        let k = self.scale;
        if p.id.starts_with("ready-") && p.surfaces.len() == 1 {
            let kept = p.clone();
            let (wide, screen) = pages::window_of(&p.surfaces[0]);
            let (w, h) = ((wide * k) as u32, (112.5 * k) as u32);
            let s = &mut p.surfaces[0];
            (s.width, s.height) = (screen.w, s.height.max(screen.h));
            (s.style.border_width, s.style.shadow) = (Some(0.0), Some(0.0));
            let wall = crate::gfx::art::preview(&p.wallpaper, w, h).map(|i| i.softened(0.45, 2.0));
            let blur = wall.as_ref().map(Image::blurred);
            let (img, _) = stage::compose(&p, w, h, screen, &self.feeds, wall.as_ref(), blur.as_ref(), None, screen);
            self.thumbs.insert(kept.id.clone(), (kept, img));
            return;
        }
        let (w, h) = ((200.0 * k) as u32, (112.5 * k) as u32);
        let screen = match p.surfaces.as_slice() {
            [s] if p.id == s.id => {
                let tall = (s.height + 44.0).max((s.width + 44.0) * 9.0 / 16.0);
                Rect::new(0.0, 0.0, tall * 16.0 / 9.0, tall)
            }
            _ => Rect::new(0.0, 0.0, 1600.0, 900.0),
        };
        let wall = crate::gfx::art::preview(&p.wallpaper, w, h);
        let wall = if p.id == "plan-paper" { wall.map(|i| i.softened(0.2, 1.4)) } else { wall };
        let blur = wall.as_ref().map(Image::blurred);
        let (img, _) = stage::compose(&p, w, h, screen, &self.feeds, wall.as_ref(), blur.as_ref(), None, screen);
        self.thumbs.insert(p.id.clone(), (p, img));
    }

    fn paint(&self) {
        if let Some(b) = &self.bitmap {
            unsafe {
                let dc = GetDC(Some(self.hwnd));
                b.blit(dc);
                ReleaseDC(Some(self.hwnd), dc);
            }
        }
    }

    fn frame(&mut self, i: Input) {
        self.draw(i);
        for _ in 0..3 {
            if !std::mem::take(&mut self.kit.again) && !self.dirty {
                break;
            }
            self.draw(Input { x: self.mouse.x, y: self.mouse.y, held: self.mouse.held, ..Default::default() });
        }
        window::set_cursor(self.kit.cursor);
        self.paint();
    }

    fn draw(&mut self, i: Input) {
        self.dirty = false;
        let Some(mut bmp) = self.bitmap.take() else { return };
        let (w, h, k) = (bmp.w, bmp.h, self.scale);
        bmp.draw(w, h, k, |c| self.compose(c, i));
        self.bitmap = Some(bmp);
    }

    fn compose(&mut self, c: &mut Canvas, i: Input) {
        let mut kit = std::mem::take(&mut self.kit);
        kit.modal = self.dialog.is_some();
        kit.accent = lifted(Color::hex(&self.profile.theme.accent));
        let sought = kit.seek.filter(|s| s.1 && !kit.modal);
        let mut ui = Ui::new(c, &mut kit, i);
        self.view(&mut ui);
        ui.finish();
        if let Some((name, _)) = sought.filter(|_| kit.seek == sought) {
            kit.seek = finder::stand_in(self.page, name).map(|n| (n, true));
            kit.again = true;
            if kit.seek.is_none() {
                self.say("This setup hides that setting right now");
            }
        }
        self.kit = kit;
    }

    fn view(&mut self, ui: &mut Ui) {
        let room = self.dips();
        self.background(ui);
        let mut p = self.profile.clone();
        if !self.ready() {
            self.thumbs.retain(|k, _| !k.starts_with("ready-"));
        }
        if self.page != Page::Setups || self.tab != 3 {
            self.close_gallery();
        }
        self.nav(ui, room);
        self.topbar(ui, room, &mut p);
        let shelf = matches!(self.page, Page::Setups | Page::Look | Page::Layout | Page::Wallpaper | Page::Windows | Page::Make);
        let tabs = matches!(self.page, Page::Setups | Page::Look | Page::Layout);
        let side = Rect::new(room.w - SIDE - 14.0, TOP, SIDE, room.h - TOP - 14.0);
        let mid = Rect::new(NAV, TOP, side.x - NAV - 16.0, room.h - TOP - 14.0 - if shelf { SHELF + 12.0 } else { 0.0 } - if tabs { TABS } else { 0.0 });
        self.stage_view(ui, mid, &mut p);
        if shelf {
            let mut r = Rect::new(NAV, mid.bottom() + 12.0, mid.w, SHELF);
            if tabs {
                let n = self.page == Page::Layout;
                let wide: f32 = match self.page {
                    Page::Layout => 560.0,
                    Page::Look => 240.0,
                    _ => 420.0,
                };
                let bar = Rect::new(r.x, r.y, wide.min(r.w - 130.0), 34.0);
                if n {
                    let names: Vec<&str> = std::iter::once("All").chain(pages::GROUPS.iter().map(|g| g.0)).chain(["Ready made", "Arrange"]).collect();
                    ui.segments_at(key_of("part-tabs"), bar, &names, &mut self.group);
                } else if self.page == Page::Look {
                    ui.segments_at(key_of("look-tabs"), bar, &["Colours", "Style"], &mut self.looks);
                } else {
                    let yours = fill("Yours ({})", &[&self.all.len().to_string()]);
                    ui.segments_at(key_of("setup-tabs"), bar, &["Ready made", "Mac", &yours, "Shared"], &mut self.tab);
                }
                let searched = self.page == Page::Setups || (n && self.group != pages::ARRANGE);
                let f = Rect::new((bar.right() + 12.0).max(r.right() - 220.0), r.y, 0.0, 34.0);
                let f = Rect::new(f.x, f.y, r.right() - f.x, f.h);
                let hint = if n && self.ready() { "Find a widget" } else if n { "Find a part" } else { "Find a setup" };
                let words = &mut self.finds[n as usize];
                if searched {
                    ui.edit_at(key_of(&("find", self.page as u8)), f, words, hint, 40, &body(13.0), false);
                }
                if searched && !words.is_empty() {
                    let x = Rect::new(f.right() - 32.0, f.y + 2.0, 30.0, 30.0);
                    if ui.button_at(key_of("find-clear"), x, "\u{E711}", "", Tone::Quiet) {
                        words.clear();
                        ui.k.stop_typing();
                        ui.k.again = true;
                    }
                }
                r.y += TABS;
            }
            self.shelf(ui, r, &mut p);
        }
        ui.c.fill(side, 16.0, Color::rgb(0x1C1619).with_alpha(0.82));
        ui.c.stroke(side, 16.0, 1.0, INK.with_alpha(0.07));
        let foot = if self.page == Page::Make { 52.0 } else { 0.0 };
        let inner = Rect::new(side.x + 18.0, side.y + 6.0, side.w - 38.0, side.h - 12.0 - foot);
        let step = if self.page == Page::Make { self.step } else { 0 };
        let name = format!("{:?}{step}{}{}", self.page, self.sel.surface.is_some(), self.sel.module.is_some());
        ui.scroll(&name, inner, |ui| {
            ui.gap(8.0);
            self.inspector(ui, &mut p);
            ui.gap(14.0);
        });
        if foot > 0.0 {
            self.making_foot(ui, Rect::new(side.x + 14.0, side.bottom() - 48.0, side.w - 28.0, 36.0));
        }
        self.carried(ui, &mut p);
        if let Some(t) = self.trusting.take() {
            self.dialog = Some(Dialog::Trust(Box::new(t)));
        }
        if self.dialog.is_some() {
            self.dialogs(ui, room, &mut p);
        }
        ui.draw_overlay(room);
        self.toasts(ui, room);
        ui.draw_tip(room);
        let key = if ui.k.active != 0 { ui.k.active } else { ui.k.focus };
        let key = if self.stage.drag.is_some() { key_of("stage-drag") } else { key };
        self.change(if ui.i.up { 0 } else { key }, p);
    }

    fn background(&mut self, ui: &mut Ui) {
        let (w, h) = (self.size.0 as u32, self.size.1 as u32);
        if self.backdrop.as_ref().is_none_or(|b| b.w != w || b.h != h) {
            let mut img = Image::blank(w, h);
            if let Some(mut c) = Canvas::new(&mut img.data, w, h, 1.0) {
                let all = Rect::new(0.0, 0.0, w as f32, h as f32);
                c.fill(all, 0.0, BASE);
                if let Some(b) = &self.stage.blur {
                    c.image(b, all, 0.0, 0.42, true);
                    c.fill(all, 0.0, Paint::Linear(BASE.with_alpha(0.28), BASE.with_alpha(0.78), 90.0));
                    c.fill(all, 0.0, Paint::Linear(BASE.with_alpha(0.6), BASE.with_alpha(0.0), 0.0));
                }
            }
            grain(&mut img);
            self.backdrop = Some(img);
        }
        if let Some(b) = &self.backdrop {
            ui.c.copy_from(b);
        }
    }

    fn nav(&mut self, ui: &mut Ui, room: Rect) {
        let a = ui.k.accent;
        let still = view::Anim::default();
        let look = view::Look::new(&self.profile.theme);
        let mark = crate::modules::logo(20.0, a.into());
        let mut p = view::Painter { look: &look, anim: &still, hits: Vec::new(), module: String::new() };
        mark.paint(ui.c, Rect::new(24.0, 20.0, 20.0, 20.0), &mut p);
        ui.line("Luxury", &title(18.0), Rect::new(54.0, 16.0, 110.0, 28.0), INK);
        let mut y = TOP + 10.0;
        for (page, name, glyph) in PAGES {
            let id = key_of(&("nav", name));
            let r = Rect::new(12.0, y, NAV - 28.0, 36.0);
            if ui.press(id, r) && self.page != page {
                self.page = page;
                self.facing = false;
                if page == Page::Windows {
                    self.feeds.volume = win::audio::volume();
                }
                self.open_apps.clear();
                ui.k.again = true;
            }
            let on = self.page == page || (self.page == Page::Make && page == Page::Setups);
            if on {
                if ui.k.anim.target(key_of("nav-at")) == 0.0 {
                    ui.k.anim.set(key_of("nav-at"), y);
                }
                ui.k.anim.aim(key_of("nav-at"), y);
                let at = Rect::new(r.x, ui.k.anim.get(key_of("nav-at")), r.w, r.h);
                ui.c.fill(at, 10.0, INK.with_alpha(0.1));
            }
            let ink = if on { INK } else { MUTED.mix(INK, ui.heat(id)) };
            ui.glyph(glyph, 15.0, Rect::new(r.x + 8.0, r.y, 24.0, r.h), if on { a } else { ink });
            ui.line(name, &if on { strong(13.5) } else { body(13.5) }, Rect::new(r.x + 42.0, r.y, r.w - 46.0, r.h), ink);
            ui.ring(id, r, 10.0);
            y += 39.0;
        }

        let r = Rect::new(12.0, room.h - 74.0, NAV - 28.0, 60.0);
        let id = key_of("power");
        if ui.press(id, r) {
            if self.running {
                self.todo.push(Todo::TurnOff);
            } else if self.state.welcomed {
                self.todo.push(Todo::TurnOn);
            } else {
                self.dialog = Some(Dialog::Welcome);
            }
            ui.k.again = true;
        }
        ui.k.anim.aim(id ^ 1, self.running as u8 as f32);
        let t = ui.k.anim.get(id ^ 1);
        let h = ui.heat(id);
        ui.c.fill(r, 14.0, INK.with_alpha(0.07 + 0.04 * h).mix(a.with_alpha(0.9), t));
        let ink = INK.mix(a.readable(), t);
        ui.glyph("\u{E7E8}", 17.0, Rect::new(r.x + 10.0, r.y, 30.0, r.h), ink);
        ui.line(if self.running { "On" } else { "Turn on" }, &strong(14.0), Rect::new(r.x + 48.0, r.y + 9.0, r.w - 54.0, 22.0), ink);
        let note = match (self.running, self.memory) {
            (true, Some(m)) => fill("{} MB of memory", &[&format!("{m:.0}")]),
            (true, None) => "Running".into(),
            _ => "Preview only".into(),
        };
        ui.line(&note, &body(11.5), Rect::new(r.x + 48.0, r.y + 30.0, r.w - 52.0, 18.0), ink.with_alpha(0.72));
        ui.ring(id, r, 14.0);
    }

    fn topbar(&mut self, ui: &mut Ui, room: Rect, p: &mut Profile) {
        let name = p.name.clone();
        let f = title(20.0);
        let w = text::measure(&name, &f, self.scale, None).0.clamp(80.0, 380.0) + 24.0;
        ui.edit_at(key_of("setup-name"), Rect::new(NAV - 8.0, 14.0, w, 34.0), &mut p.name, "Name this setup", 60, &f, true);
        let mut x = room.w - 14.0;
        let mut put = |ui: &mut Ui, w: f32, icon: &str, label: &str, tone: Tone, tip: &str, on: bool| {
            x -= w;
            let r = Rect::new(x, 14.0, w, 34.0);
            x -= 8.0;
            let id = key_of(&("top", icon, label));
            if !on {
                ui.glyph(icon, 14.0, r, INK.with_alpha(0.22));
                return false;
            }
            let hit = ui.button_at(id, r, icon, label, tone);
            ui.tip(id, r, tip);
            hit
        };
        if put(ui, 124.0, "\u{E72D}", "Show it off", Tone::Primary, "Make a picture of your setup to share", true) {
            self.dialog = Some(Dialog::Card);
            ui.k.again = true;
        }
        if put(ui, 34.0, "\u{E8C8}", "", Tone::Quiet, "Copy a code friends can paste", true) {
            self.todo.push(Todo::CopyCode);
        }
        if put(ui, 34.0, "\u{E7A6}", "", Tone::Quiet, "Redo (Ctrl+Y)", !self.redo.is_empty()) {
            self.todo_step(ui, false);
        }
        if put(ui, 34.0, "\u{E7A7}", "", Tone::Quiet, "Undo (Ctrl+Z)", !self.undo.is_empty()) {
            self.todo_step(ui, true);
        }
        if put(ui, 34.0, "\u{E8A9}", "", Tone::Quiet, "Tidy up: puts every widget in line", self.profile.surfaces.iter().any(|s| !s.is_edge())) {
            self.todo.push(Todo::Tidy);
        }
        if put(ui, 34.0, "\u{E721}", "", Tone::Quiet, "Find a setting (Ctrl+K)", true) {
            self.dialog = Some(Dialog::Find(String::new(), 0));
            ui.k.type_in(key_of("find-setting"));
        }
        if put(ui, 34.0, "\u{E897}", "", Tone::Quiet, "Show the guide", true) {
            self.dialog = Some(Dialog::Guide(Default::default()));
            ui.k.again = true;
        }
        if std::mem::take(&mut self.stepped) {
            *p = self.profile.clone();
        }
        if self.monitors.len() > 1 {
            let names: Vec<String> = self.monitors.iter().map(|m| if m.primary { fill("{} (main)", &[&m.name()]) } else { m.name() }).collect();
            let old = (ui.x, ui.y, ui.w);
            (ui.x, ui.y, ui.w) = (x - 160.0, 15.0, 156.0);
            let mut v = self.monitor;
            if ui.combo_as("screen", "", &names, &mut v, false) {
                self.monitor = v;
                self.stage.stale = true;
                ui.k.again = true;
            }
            (ui.x, ui.y, ui.w) = old;
        }
    }

    fn extra(&self) -> Option<Extra> {
        match self.page {
            Page::Launcher if self.profile.launcher.enabled => Some(Extra::Launcher),
            Page::Windows if self.profile.glance.place != GlancePlace::Off => Some(Extra::Volume),
            Page::Computer if self.facing => Some(Extra::Standby(self.state.standby)),
            _ => None,
        }
    }

    fn stage_view(&mut self, ui: &mut Ui, room: Rect, p: &mut Profile) {
        let Some(m) = self.monitors.get(self.monitor).cloned() else { return };
        let mut room = room;
        let notice = match (self.pending, self.crashed, &self.feeds.update) {
            (true, ..) => Some(("Windows still has a few changes from last time.".to_string(), "Restore Windows", Todo::RestoreNow)),
            (_, true, _) => Some(("Luxury UI crashed three times and stayed off. Your setup is safe.".into(), "Copy a report", Todo::Report)),
            (_, _, Some(Status::Ready(v))) => Some((fill("Version {} is ready. It takes a few seconds and keeps your setups.", &[v]), "Update now", Todo::Update)),
            _ => None,
        };
        if let Some((words, button, act)) = notice {
            let b = Rect::new(room.x, room.y, room.w, 44.0);
            ui.c.fill(b, 12.0, ui.k.accent.with_alpha(0.16));
            ui.line(&words, &body(13.0), Rect::new(b.x + 16.0, b.y, b.w - 180.0, b.h), INK);
            if ui.button_at(key_of("recover"), Rect::new(b.right() - 146.0, b.y + 6.0, 138.0, 32.0), "", button, Tone::Primary) {
                self.todo.push(act);
            }
            room = Rect::new(room.x, room.y + 54.0, room.w, room.h - 54.0);
        }
        let screen = m.dips();
        let k = (room.w / screen.w).min(room.h / screen.h);
        let (w, h) = (((screen.w * k * self.scale) as u32).max(16), ((screen.h * k * self.scale) as u32).max(16));
        let r = Rect::new(room.x + (room.w - screen.w * k) / 2.0, room.y + (room.h - screen.h * k) / 2.0, w as f32 / self.scale, h as f32 / self.scale);
        let r = Rect::new((r.x * self.scale).round() / self.scale, (r.y * self.scale).round() / self.scale, r.w, r.h);
        let area = self.area();
        if self.stage.refresh(&self.profile, &m, &self.monitors, &self.feeds, w, h, area, self.extra()) {
            self.backdrop = None;
            (self.matches, self.checked) = (None, None);
            ui.k.again = true;
            if p.wallpaper.follow {
                self.todo.push(Todo::PickPreview);
            }
        }
        ui.c.shadow(r, 12.0, 34.0, 12.0, Color::BLACK.with_alpha(0.55));
        if let Some(i) = &self.stage.image {
            ui.c.image(i, r, 12.0, 1.0, false);
        }
        ui.c.stroke(r, 12.0, 1.0, INK.with_alpha(0.16));
        self.check(ui, area, screen);
        if self.arranging() {
            let was = self.sel.surface.clone();
            self.stage.edit(ui, r, screen, area, p, &mut self.sel);
            self.inside &= was == self.sel.surface;
        } else if self.pointing() && self.dialog.is_none() {
            self.point(ui, r, screen, p);
        }
        self.stage_rect = r;
    }

    fn todo_step(&mut self, ui: &mut Ui, back: bool) {
        if back { self.step_back() } else { self.step_forward() }
        self.stepped = true;
        ui.k.again = true;
    }

    fn carried(&mut self, ui: &mut Ui, p: &mut Profile) {
        let Some((kind, from)) = self.carry.clone() else { return };
        let far = (ui.i.x - from.0).abs() + (ui.i.y - from.1).abs() > 8.0;
        if ui.i.held && far {
            let ready = crate::ready::all().into_iter().find(|r| r.0.id == kind).map(|r| ("\u{E71D}", r.0.name));
            let Some((icon, name)) = ready.or_else(|| crate::catalog::find(&kind).map(|d| (d.icon, d.name.to_string()))) else { return };
            let r = Rect::new(ui.i.x - 60.0, ui.i.y - 18.0, 130.0, 36.0);
            ui.panel(r, 10.0);
            ui.glyph(icon, 14.0, Rect::new(r.x + 8.0, r.y, 24.0, r.h), INK);
            ui.line(&name, &strong(12.5), Rect::new(r.x + 38.0, r.y, r.w - 44.0, r.h), INK);
        }
        if ui.i.up {
            self.carry = None;
            let (r, screen) = (self.stage_rect, self.screen());
            let k = r.w / screen.w;
            let at = r.contains(ui.i.x, ui.i.y).then(|| ((ui.i.x - r.x) / k, (ui.i.y - r.y) / k));
            if !far || at.is_some() {
                self.add_module(p, &kind, at.filter(|_| far));
                ui.k.again = true;
            }
        }
    }

    fn target(&self) -> String {
        self.monitors.get(self.monitor).filter(|m| !m.primary).map_or("primary".into(), |m| m.device.clone())
    }

    fn close_gallery(&mut self) {
        if let Gallery::Unseen = self.feeds.shared {
            return;
        }
        self.feeds.asked += 1;
        if let Gallery::Here(list) = std::mem::take(&mut self.feeds.shared) {
            for i in list {
                self.thumbs.remove(&i.look.id);
                self.thumb_todo.retain(|t| t.id != i.look.id);
            }
        }
    }

    fn ready(&self) -> bool {
        (self.page == Page::Layout && self.group == pages::READY) || (self.page == Page::Make && self.step == 4)
    }

    fn add_ready(&mut self, mut s: Surface, at: Option<(f32, f32)>) {
        let screen = self.area();
        tidy::fit(&mut s, &self.profile.theme, &self.feeds, false);
        let p = self.profile.clone();
        self.put(&p, &mut s, screen, at);
        s.id = new_id();
        s.modules.iter_mut().for_each(|m| m.id = new_id());
        s.modules.iter_mut().for_each(own_examples);
        self.todo.push(Todo::AddPiece(Box::new(s)));
    }

    fn add_module(&mut self, p: &mut Profile, kind: &str, at: Option<(f32, f32)>) {
        if let Some((s, _)) = crate::ready::all().into_iter().find(|r| r.0.id == kind) {
            return self.add_ready(s, at);
        }
        let Some(d) = crate::catalog::find(kind) else { return };
        let screen = self.area();
        let target = match at {
            Some((x, y)) => self.stage.at(x, y).map(|s| s.id.clone()),
            None => self.sel.surface.clone().filter(|id| self.inside || p.surfaces.iter().any(|s| s.id == *id && s.is_edge())),
        };
        let mut m = Module::new(kind);
        own_examples(&mut m);
        let id = m.id.clone();
        let fits = |s: &Surface| if s.is_edge() { d.in_bars } else { d.in_widgets };
        let mut slot = p.surfaces.iter().position(|s| Some(&s.id) == target.as_ref() && fits(s));
        if slot.is_none() && !d.in_widgets {
            slot = p.surfaces.iter().position(|s| s.is_edge() && s.enabled);
            if slot.is_none() {
                self.say(fill("{} needs a bar or dock first", &[own(d.name)]));
                return;
            }
        }
        if let Some(i) = slot {
            let s = &mut p.surfaces[i];
            m.zone = match (at, self.stage.rect_of(&s.id)) {
                (Some((x, y)), Some(b)) if s.is_edge() => {
                    let t = if s.vertical() { (y - b.y) / b.h } else { (x - b.x) / b.w };
                    if t < 0.33 { Align::Start } else if t > 0.67 { Align::End } else { Align::Center }
                }
                _ => s.modules.last().map_or(Align::Center, |l| l.zone),
            };
            s.modules.push(m);
            tidy::fit(s, &p.theme, &self.feeds, false);
            self.sel = Selection { surface: Some(s.id.clone()), module: Some(id) };
            return;
        }
        roomy(&mut m);
        let padding = (m.zone == Align::Start && kind != "media").then_some(16.0);
        let mut s = Surface { style: Style { padding, ..Default::default() }, id: new_id(), name: d.name.into(), monitor: self.target(), kind: Kind::Widget, width: d.size.0, height: d.size.1, reserve: false, modules: vec![m], ..Default::default() };
        tidy::fit(&mut s, &p.theme, &self.feeds, false);
        self.put(p, &mut s, screen, at);
        self.inside = false;
        self.sel = Selection { surface: Some(s.id.clone()), module: None };
        p.surfaces.push(s);
    }

    fn put(&self, p: &Profile, s: &mut Surface, screen: Rect, at: Option<(f32, f32)>) {
        let (w, h) = (s.width, s.height);
        let found = if at.is_none() { tidy::spot(p, &self.stage.placed, screen, (w, h)) } else { None };
        let taken = p.surfaces.iter().filter(|o| o.name == s.name).count() as f32 * 24.0;
        let middle = at.unwrap_or((screen.cx() + taken, screen.cy() + taken));
        let (x, y) = found.unwrap_or((middle.0 - w / 2.0, middle.1 - h / 2.0));
        crate::layout::set_widget_position(s, screen, x, y);
    }

    fn toasts(&mut self, ui: &mut Ui, room: Rect) {
        let Some((s, _)) = &self.toast else { return };
        let (s, f) = (own(s), body(13.0));
        let w = text::measure(s, &f, self.scale, None).0 + 36.0;
        let r = Rect::new(NAV + (room.w - SIDE - NAV - w) / 2.0, room.h - 64.0, w, 38.0);
        ui.c.shadow(r, 19.0, 18.0, 6.0, Color::BLACK.with_alpha(0.5));
        ui.c.fill(r, 19.0, INK);
        ui.c.text_center(s, &f, r, Color::rgb(0x1A1215));
    }
}

fn own_examples(m: &mut Module) {
    let lines: &[(&str, &str)] = match m.kind.as_str() {
        "todo" => &[("", "Water the plants"), ("", "Call home"), ("", "Back up photos")],
        "habits" => &[("", "Drink water"), ("", "Read a page"), ("", "Go outside")],
        "dates" => &[("1 January ", "New year"), ("14 February ", "Valentine"), ("31 October ", "Halloween"), ("25 December ", "Christmas")],
        "countdown" => &[("", "New year")],
        _ => return,
    };
    let key = if m.kind == "countdown" { "title" } else { "items" };
    if !crate::lang::english() && !m.settings.contains_key(key) {
        m.set(key, lines.iter().map(|(day, name)| format!("{day}{}", crate::lang::tr(name))).collect::<Vec<_>>().join("\n"));
    }
}

pub fn lifted(c: Color) -> Color {
    let l = c.luma();
    if l < 0.42 { c.mix(Color::WHITE, (0.42 - l).min(0.5)) } else { c }
}

fn grain(img: &mut Image) {
    let mut n = 0x9E37_79B9u32;
    for p in img.data.chunks_exact_mut(4) {
        n ^= n << 13;
        n ^= n >> 17;
        n ^= n << 5;
        let d = (n & 3) as i16 - 1;
        p[..3].iter_mut().for_each(|v| *v = (*v as i16 + d).clamp(0, 255) as u8);
    }
}

fn roomy(m: &mut Module) {
    let larger: &[(&str, &str)] = match m.kind.as_str() {
        "clock" => &[("size", "64"), ("stack", "Stacked"), ("date", "Long")],
        "weather" => &[("size", "34"), ("forecast", "true")],
        "text" => &[("size", "32")],
        "monitor" => &[("width", "220")],
        "media" => &[("width", "200"), ("hide", "false")],
        "visualizer" => &[("width", "440"), ("height", "96"), ("bars", "48")],
        "countdown" => &[("size", "48")],
        "timer" => &[("size", "40")],
        "launcher" => &[("size", "34")],
        "desktops" => &[("size", "14")],
        "world" => &[("size", "44")],
        "progress" => &[("width", "220")],
        "moon" => &[("size", "120")],
        "language" | "desk" | "awake" | "bin" | "shortcut" => &[("size", "20")],
        "todo" => &[("more", "true")],
        "greeting" => &[("size", "34")],
        "separator" => &[("length", "160")],
        _ => &[],
    };
    larger.iter().for_each(|(k, v)| m.set(k, v));
    let reads = ["clock", "weather", "monitor", "countdown", "text", "note", "todo", "habits", "dates", "agenda", "news", "devices", "watched", "games", "rates", "busy", "world", "progress", "greeting", "media", "specs", "sun"];
    if !reads.contains(&m.kind.as_str()) {
        m.zone = Align::Center;
    }
}

#[cfg(test)]
pub fn said() -> Vec<String> {
    use crate::catalog::{ALL, Input};
    let cities: Vec<&str> = crate::win::clock::cities().collect();
    let labels = [
        Kind::LABELS, Edge::LABELS, Length::LABELS, Align::LABELS, Blur::LABELS, Hover::LABELS, Motion::LABELS, PaperMode::LABELS, Paints::LABELS, Corners::LABELS, ColorMode::LABELS,
        LauncherLayout::LABELS, TileLayout::LABELS, HotCorner::LABELS, ShortcutJob::LABELS, GlancePlace::LABELS, Face::LABELS, Days::LABELS, SceneKind::LABELS,
    ];
    let mut out: Vec<&str> = labels.concat();
    for d in ALL {
        out.extend([d.name, d.about]);
        out.extend(d.settings.iter().map(|s| s.label));
        out.extend(d.settings.iter().filter(|s| s.key != "weight").flat_map(|s| if let Input::Choice(o) = s.input { o } else { &[] }));
    }
    out.extend(PAGES.iter().map(|p| p.1));
    out.extend(pages::said());
    out.extend(finder::said());
    out.extend(make::said());
    out.extend(crate::moods::said());
    out.retain(|w| !cities.contains(w) && !["CPU", "GPU", "Celsius", "Fahrenheit"].contains(w));
    let ready = crate::ready::all();
    let made = ready.iter().flat_map(|(s, about)| [s.name.clone(), about.to_string()]);
    let setups = presets::all().into_iter().filter(|p| !p.id.contains("owner")).flat_map(|p| std::iter::once(p.tagline).chain(p.surfaces.into_iter().map(|s| s.name)).collect::<Vec<_>>());
    let same = ["PC", "Mantel", "Quay", "Legend"];
    let more = made.chain(setups).filter(|w| w.starts_with(char::is_uppercase) && !cities.contains(&w.as_str()) && !same.contains(&w.as_str()));
    out.into_iter().filter(|w| !same.contains(w)).map(String::from).chain(more).chain(script::USES.iter().map(|u| u.0.to_string())).collect()
}
