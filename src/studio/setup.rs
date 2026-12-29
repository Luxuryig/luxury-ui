use super::*;
use crate::gfx::art;
use crate::win::install;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use windows::Win32::UI::HiDpi::AdjustWindowRectExForDpi;
use windows::core::w;

const CLASS: PCWSTR = w!("LuxurySetup");
const W: f32 = 560.0;
const H: f32 = 512.0;
const PICTURE: f32 = 236.0;
const EDGE: f32 = 32.0;
const SHORTCUT: &str = "Shortcut on the desktop";
const FRAME: WINDOW_STYLE = WINDOW_STYLE(WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0);

#[derive(Clone, Copy, PartialEq)]
pub enum Job {
    Install,
    Remove,
}

enum Step {
    Ask,
    Work(Instant),
    Done(bool),
    Failed(String),
}

enum Act {
    Go,
    Pick,
    Open,
    Leave,
}

pub struct Setup {
    hwnd: HWND,
    scale: f32,
    bitmap: Option<Bitmap>,
    kit: Kit,
    mouse: Input,
    job: Job,
    step: Step,
    dir: PathBuf,
    update: bool,
    desktop: bool,
    wipe: bool,
    picture: Option<Image>,
    result: Option<Receiver<Result<bool, String>>>,
    act: Option<Act>,
    dirty: bool,
    closing: bool,
    removed: Option<PathBuf>,
}

fn work(job: Job, dir: PathBuf, option: bool) -> Result<bool, String> {
    match job {
        Job::Install => install::install(&dir, option),
        Job::Remove => install::remove(option).map(|_| false),
    }
}

fn quietly(job: Job, dir: PathBuf) -> i32 {
    match work(job, dir.clone(), false) {
        Ok(_) => {
            if job == Job::Remove {
                install::clean_up(&dir);
            }
            0
        }
        Err(e) => {
            log("setup", e);
            1
        }
    }
}

pub fn run(job: Job) -> i32 {
    crate::lang::whole();
    crate::lang::choose(&crate::store::load_state().language);
    let found = install::installed();
    let dir = found.clone().unwrap_or_else(install::usual_place);
    if std::env::args().any(|a| a == "--quiet" || a == "/S") {
        return quietly(job, dir);
    }
    unsafe {
        if let Ok(h) = FindWindowW(CLASS, PCWSTR::null()) {
            wins::activate(h);
            return 0;
        }
    }
    window::register(CLASS);
    let (x, y) = window::cursor_pos();
    let Some(m) = monitor::at(x, y) else { return 3 };
    let r = framed(m.scale, m.work.left, m.work.top);
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let (l, t) = (m.work.left + (m.work.right - m.work.left - w) / 2, m.work.top + (m.work.bottom - m.work.top - h) / 2);
    let name = if job == Job::Install { "Luxury UI Setup" } else { "Remove Luxury UI" };
    let hwnd = match window::create(CLASS, name, WINDOW_EX_STYLE(0), FRAME, RECT { left: l, top: t, right: l + w, bottom: t + h }, window::APP) {
        Ok(h) => h,
        Err(e) => {
            log("setup", e);
            return 3;
        }
    };
    dress(hwnd);
    let mut s = Setup::new(job, dir, found.is_some(), m.scale);
    s.hwnd = hwnd;
    s.resize();
    s.frame(Input { x: -1.0, y: -1.0, ..Default::default() });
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
    window::destroy(hwnd);
    if let Some(dir) = s.removed {
        install::clean_up(&dir);
    }
    0
}

fn framed(scale: f32, left: i32, top: i32) -> RECT {
    let mut r = RECT { left, top, right: left + (W * scale).round() as i32, bottom: top + (H * scale).round() as i32 };
    unsafe {
        let _ = AdjustWindowRectExForDpi(&mut r, FRAME, false, WINDOW_EX_STYLE(0), (96.0 * scale).round() as u32);
    }
    r
}

fn hero(scale: f32) -> Option<Image> {
    let mut p = presets::velvet();
    p.surfaces.retain(Surface::is_edge);
    let (w, h) = ((W * scale) as u32, (W * scale * 9.0 / 16.0) as u32);
    let wall = art::preview(&p.wallpaper, w, h);
    let screen = Rect::new(0.0, 0.0, 1280.0, 720.0);
    Some(stage::compose(&p, w, h, screen, &Feeds::sample(), wall.as_ref(), None, None, screen).0)
}

impl Setup {
    pub fn new(job: Job, dir: PathBuf, update: bool, scale: f32) -> Self {
        let mut kit = Kit::default();
        kit.anim.set(key_of(&("toggle", SHORTCUT)) ^ 1, 1.0);
        Self {
            hwnd: HWND::default(),
            scale,
            bitmap: None,
            kit,
            mouse: Input { x: -1.0, y: -1.0, ..Default::default() },
            job,
            step: Step::Ask,
            dir,
            update,
            desktop: true,
            wipe: false,
            picture: hero(scale),
            result: None,
            act: None,
            dirty: true,
            closing: false,
            removed: None,
        }
    }

    pub fn pictures(scale: f32) -> Vec<(&'static str, Image)> {
        let place = PathBuf::from(r"C:\Users\Sam\AppData\Local\Programs\Luxury UI");
        let failed = || Step::Failed("Windows did not allow writing to this folder. Pick another one.".into());
        [
            ("setup-ask", Job::Install, false, Step::Ask),
            ("setup-update", Job::Install, true, Step::Ask),
            ("setup-work", Job::Install, false, Step::Work(Instant::now() - Duration::from_millis(700))),
            ("setup-done", Job::Install, false, Step::Done(false)),
            ("setup-failed", Job::Install, false, failed()),
            ("setup-remove", Job::Remove, true, Step::Ask),
            ("setup-removed", Job::Remove, true, Step::Done(false)),
        ]
        .into_iter()
        .map(|(name, job, update, step)| {
            let mut s = Setup { step, ..Setup::new(job, place.clone(), update, scale) };
            let (w, h) = ((W * scale) as u32, (H * scale) as u32);
            let mut img = Image::blank(w, h);
            for _ in 0..10 {
                for _ in 0..40 {
                    s.kit.anim.step(Instant::now() + Duration::from_millis(50));
                }
                if let Some(mut c) = Canvas::new(&mut img.data, w, h, scale) {
                    s.compose(&mut c, Input { x: -1.0, y: -1.0, ..Default::default() });
                }
            }
            (name, img)
        })
        .collect()
    }

    fn busy(&self) -> bool {
        matches!(self.step, Step::Work(_))
    }

    fn resize(&mut self) {
        let mut r = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut r);
        }
        let scale = unsafe { GetDpiForWindow(self.hwnd) }.max(96) as f32 / 96.0;
        if scale != self.scale {
            self.scale = scale;
            self.picture = hero(scale);
        }
        if r.right > 0 && r.bottom > 0 && self.bitmap.as_ref().is_none_or(|b| (b.w, b.h) != (r.right, r.bottom)) {
            self.bitmap = Bitmap::new(r.right, r.bottom);
        }
        self.dirty = true;
    }

    fn handle(&mut self, e: Event) {
        let k = self.scale;
        let at = |x: i32, y: i32| (x as f32 / k, y as f32 / k);
        let mut i = Input { x: self.mouse.x, y: self.mouse.y, held: self.mouse.held, ..Default::default() };
        match e {
            Event::Move(_, x, y) => (i.x, i.y) = at(x, y),
            Event::Leave(_) if !i.held => (i.x, i.y) = (-1.0, -1.0),
            Event::Down(_, Button::Left, x, y) => {
                (i.x, i.y) = at(x, y);
                (i.down, i.held) = (true, true);
                unsafe {
                    SetCapture(self.hwnd);
                }
            }
            Event::Up(_, Button::Left, x, y) if i.held => {
                (i.x, i.y) = at(x, y);
                (i.up, i.held) = (true, false);
                window::release_mouse();
            }
            Event::Key(_, vk, _) if vk == VK_ESCAPE.0 => {
                self.closing |= !self.busy();
                return;
            }
            Event::Key(_, vk, m) => {
                i.key = Some(vk);
                i.shift = m.shift;
            }
            Event::Size(..) | Event::Dpi(_) => {
                self.resize();
                return;
            }
            Event::Paint(_) => {
                self.paint();
                return;
            }
            Event::Close(_) => {
                self.closing |= !self.busy();
                return;
            }
            _ => return,
        }
        let hovering = matches!(e, Event::Move(..) | Event::Leave(_)) && !i.held && !self.dirty;
        (self.mouse.x, self.mouse.y, self.mouse.held) = (i.x, i.y, i.held);
        if !hovering || !self.kit.settled(i.x * k, i.y * k) {
            self.frame(i);
        }
    }

    fn tick(&mut self, now: Instant) {
        match self.act.take() {
            Some(Act::Go) => self.start(now),
            Some(Act::Pick) => {
                if let Some(d) = dialog::folder(self.hwnd) {
                    self.dir = install::inside(d);
                }
                self.step = Step::Ask;
                self.dirty = true;
            }
            Some(Act::Open) => {
                if let Err(e) = install::open(&self.dir) {
                    log("setup", e);
                }
                self.closing = true;
            }
            Some(Act::Leave) => self.closing = true,
            None => {}
        }
        if let Step::Work(since) = self.step
            && now.duration_since(since) > Duration::from_millis(900)
            && let Some(r) = self.result.as_ref().and_then(|r| r.try_recv().ok())
        {
            self.result = None;
            self.step = match r {
                Ok(on) => {
                    self.removed = (self.job == Job::Remove).then(|| self.dir.clone());
                    Step::Done(on)
                }
                Err(e) => Step::Failed(e),
            };
            self.dirty = true;
        }
        let moving = self.kit.anim.busy();
        if moving {
            self.kit.anim.step(now);
        }
        let shown = unsafe { !IsIconic(self.hwnd).as_bool() };
        if (self.dirty || moving || self.busy()) && shown {
            self.frame(Input { x: self.mouse.x, y: self.mouse.y, held: self.mouse.held, ..Default::default() });
            if moving || self.busy() {
                unsafe {
                    let _ = DwmFlush();
                }
            }
        }
    }

    fn next(&self, now: Instant) -> Option<Instant> {
        if unsafe { IsIconic(self.hwnd).as_bool() } {
            return self.busy().then(|| now + Duration::from_millis(200));
        }
        (self.dirty || self.act.is_some() || self.busy() || self.kit.anim.busy()).then_some(now)
    }

    fn start(&mut self, now: Instant) {
        let (send, get) = channel();
        let (job, dir, option) = (self.job, self.dir.clone(), if self.job == Job::Install { self.desktop } else { self.wipe });
        win::thread("setup", move || drop(send.send(work(job, dir, option))));
        self.result = Some(get);
        self.step = Step::Work(now);
        self.dirty = true;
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
        let mut i = i;
        for _ in 0..3 {
            self.dirty = false;
            let Some(mut bmp) = self.bitmap.take() else { return };
            let (w, h, k) = (bmp.w, bmp.h, self.scale);
            bmp.draw(w, h, k, |c| self.compose(c, i));
            self.bitmap = Some(bmp);
            if !std::mem::take(&mut self.kit.again) {
                break;
            }
            i = Input { x: self.mouse.x, y: self.mouse.y, held: self.mouse.held, ..Default::default() };
        }
        window::set_cursor(self.kit.cursor);
        self.paint();
    }

    fn compose(&mut self, c: &mut Canvas, i: Input) {
        let mut kit = std::mem::take(&mut self.kit);
        let mut ui = Ui::new(c, &mut kit, i);
        self.view(&mut ui);
        ui.finish();
        self.kit = kit;
    }

    fn view(&mut self, ui: &mut Ui) {
        ui.c.fill(Rect::new(0.0, 0.0, W, H), 0.0, BASE);
        if let Some(p) = &self.picture {
            let top = Rect::new(0.0, 0.0, W, PICTURE);
            ui.c.clipped(top, |c| c.image(p, Rect::new(0.0, 0.0, W, p.h as f32 / c.scale), 0.0, 1.0, false));
            let fade = Rect::new(0.0, PICTURE - 96.0, W, 97.0);
            ui.c.fill(fade, 0.0, Paint::Linear(BASE.with_alpha(0.0), BASE, 90.0));
        }
        (ui.x, ui.y, ui.w) = (EDGE, PICTURE + 6.0, W - EDGE * 2.0);
        let install = self.job == Job::Install;
        match &self.step {
            Step::Ask => {
                let (name, text) = match (install, self.update) {
                    (true, false) => ("Install Luxury UI", "Your desktop stays as it is until you pick a setup and press Turn on."),
                    (true, true) => ("Update Luxury UI", "This puts the new version in place. Your setups and settings stay."),
                    _ => ("Remove Luxury UI?", "Your taskbar, wallpaper, colours and window borders go back to how they were."),
                };
                self.words(ui, name, text);
                if install {
                    self.place(ui);
                    ui.toggle(SHORTCUT, &mut self.desktop);
                } else {
                    ui.toggle("Also delete my setups and settings", &mut self.wipe);
                    if self.wipe {
                        ui.wrapped("Everything you made in Luxury UI will be gone for good.", &body(12.5), MUTED);
                    }
                }
                let main = match (install, self.update) {
                    (true, false) => ("Install", Tone::Primary),
                    (true, true) => ("Update", Tone::Primary),
                    _ => ("Remove", Tone::Danger),
                };
                match self.buttons(ui, &[main, (if install { "Cancel" } else { "Keep it" }, Tone::Plain)]) {
                    Some(0) => self.act = Some(Act::Go),
                    Some(_) => self.act = Some(Act::Leave),
                    None => {}
                }
            }
            Step::Work(since) => {
                let t = since.elapsed().as_secs_f32();
                self.words(ui, if install { "Installing" } else { "Removing" }, if install { "This takes a few seconds." } else { "Putting Windows back to how it was." });
                let track = Rect::new(ui.x, ui.y + 8.0, ui.w, 4.0);
                let a = ui.k.accent;
                ui.c.fill(track, 2.0, INK.with_alpha(0.1));
                let at = (1.0 - (t * 2.6).cos()) / 2.0;
                ui.c.fill(Rect::new(track.x + (track.w - 140.0) * at, track.y, 140.0, 4.0), 2.0, a);
            }
            Step::Done(on) => {
                let (name, text) = match (install, self.wipe) {
                    (true, _) if *on => ("Luxury UI is ready", "Your setup is back on. You can also find Luxury UI in the Start menu."),
                    (true, _) => ("Luxury UI is ready", "You can find it in the Start menu any time."),
                    (false, true) => ("Luxury UI is removed", "Windows is back to how it was, and your setups are deleted."),
                    (false, false) => ("Luxury UI is removed", "Windows is back to how it was. Your setups are kept in case you come back."),
                };
                self.words(ui, name, text);
                let list: &[(&str, Tone)] = if install { &[("Open Luxury UI", Tone::Primary), ("Close", Tone::Plain)] } else { &[("Close", Tone::Plain)] };
                match self.buttons(ui, list) {
                    Some(0) if install => self.act = Some(Act::Open),
                    Some(_) => self.act = Some(Act::Leave),
                    None => {}
                }
            }
            Step::Failed(why) => {
                self.words(ui, if install { "That did not work" } else { "Luxury UI is still here" }, why);
                if install {
                    self.place(ui);
                }
                match self.buttons(ui, &[("Try again", Tone::Primary), ("Close", Tone::Plain)]) {
                    Some(0) => self.act = Some(Act::Go),
                    Some(_) => self.act = Some(Act::Leave),
                    None => {}
                }
            }
        }
    }

    fn words(&self, ui: &mut Ui, name: &str, text: &str) {
        let r = Rect::new(ui.x, ui.y, ui.w, 34.0);
        ui.line(name, &title(25.0), r, INK);
        ui.y += 42.0;
        ui.wrapped(text, &body(13.5), MUTED);
        ui.gap(14.0);
    }

    fn place(&mut self, ui: &mut Ui) {
        let r = ui.slot(44.0);
        ui.c.fill(r, 10.0, INK.with_alpha(0.05));
        ui.glyph("\u{E8B7}", 16.0, Rect::new(r.x + 10.0, r.y, 26.0, r.h), MUTED);
        let room = if self.update { r.w - 60.0 } else { r.w - 148.0 };
        ui.name(&self.dir.to_string_lossy(), &body(13.0), Rect::new(r.x + 46.0, r.y, room, r.h), INK);
        if !self.update && ui.button_at(key_of("setup-pick"), Rect::new(r.right() - 90.0, r.y + 6.0, 84.0, 32.0), "", "Change", Tone::Plain) {
            self.act = Some(Act::Pick);
        }
    }

    fn buttons(&self, ui: &mut Ui, list: &[(&str, Tone)]) -> Option<usize> {
        let mut x = W - EDGE;
        let mut hit = None;
        for (n, (label, tone)) in list.iter().enumerate() {
            let w = if n == 0 { 148.0 } else { 104.0 };
            x -= w;
            if ui.button_at(key_of(&("setup", label)), Rect::new(x, H - 62.0, w, 38.0), "", label, *tone) {
                hit = Some(n);
            }
            x -= 10.0;
        }
        hit
    }
}
