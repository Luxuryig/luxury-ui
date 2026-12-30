pub mod engine;

use crate::feeds::{Feeds, Msg, Post, bit};
use crate::gfx::canvas::cover_rect;
use crate::gfx::text::{Weight, measure};
use crate::gfx::{Canvas, Color, Font, Image, Paint};
use crate::lang::{fill, tr};
use crate::model::{Align, Module, Profile, Rect};
use crate::view::{Act, Cx, Look, Node, column, fixed, icon, key_of, text};
use crate::{share, store, win};
use engine::Engine;
use std::cell::Cell;
use std::f32::consts::TAU;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

pub const STARTS: [(&str, &str); 5] = [
    ("Hello", include_str!("../../assets/examples/hello.lua")),
    ("A clock", include_str!("../../assets/examples/clock.lua")),
    ("A counter you can click", include_str!("../../assets/examples/counter.lua")),
    ("Rings for the PC", include_str!("../../assets/examples/rings.lua")),
    ("Bars that follow the sound", include_str!("../../assets/examples/bars.lua")),
];
pub const LONGEST: u64 = 128 * 1024;
const LARGEST_PICTURES: usize = 40 * 1024;
const FRAME: Duration = Duration::from_millis(33);

pub const USES: [(&str, u32); 8] = [
    ("music", bit::MEDIA),
    ("sound", bit::SPECTRUM),
    ("volume", bit::VOLUME),
    ("battery", bit::BATTERY),
    ("pc", bit::CPU | bit::MEMORY | bit::DISK | bit::NET),
    ("gpu", bit::GPU | bit::HEAT),
    ("weather", bit::WEATHER),
    ("mouse", 0),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Base {
    Text,
    Muted,
    Accent,
    AccentEnd,
    Surface,
    Own(Color),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tint {
    pub base: Base,
    pub alpha: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    pub from: Tint,
    pub to: Option<Tint>,
    pub angle: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Letters {
    pub family: Option<String>,
    pub numbers: bool,
    pub size: f32,
    pub weight: Weight,
    pub spacing: f32,
    pub wrap: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Cover,
    File(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    Box { r: Rect, round: f32, ink: Ink, line: Option<f32> },
    Line { points: Vec<(f32, f32)>, ink: Ink, line: f32, closed: bool, smooth: bool },
    Shape { points: Vec<(f32, f32)>, ink: Ink },
    Text { text: String, at: (f32, f32), letters: Letters, align: Align, middle: bool, ink: Ink },
    Picture { source: Source, r: Rect, round: f32, alpha: f32, part: Option<Rect> },
    Shadow { r: Rect, round: f32, blur: f32, down: f32, ink: Ink },
    Clip(Rect),
    Fade(f32),
    Back,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Deed {
    Toggle,
    Next,
    Back,
    Volume(f32),
    Mute,
    Open(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    pub size: (f32, f32),
    pub every: f32,
    pub uses: Vec<String>,
    pub sites: Vec<String>,
    pub city: String,
    pub mouse: bool,
    pub wheel: bool,
}

impl Default for Info {
    fn default() -> Self {
        Self { size: (300.0, 200.0), every: 1.0, uses: Vec::new(), sites: Vec::new(), city: String::new(), mouse: false, wheel: false }
    }
}

impl Info {
    pub fn needs(&self) -> u32 {
        USES.iter().filter(|u| self.uses.iter().any(|n| n == u.0)).fold(0, |n, u| n | u.1)
    }
}

#[derive(Clone, Default, PartialEq)]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub at: f32,
    pub length: f32,
}

#[derive(Clone, PartialEq)]
pub struct Sky {
    pub place: String,
    pub degrees: f32,
    pub code: u32,
    pub day: bool,
    pub ahead: Vec<(i32, u32, f32, f32)>,
}

#[derive(Clone, Default, PartialEq)]
pub struct Data {
    pub music: Song,
    pub volume: (f32, bool),
    pub battery: Option<(f32, bool)>,
    pub pc: [f32; 8],
    pub gpu: (f32, f32),
    pub online: bool,
    pub weather: Option<Sky>,
    pub font: String,
    pub numbers: String,
    pub still: bool,
}

#[cfg(test)]
impl Data {
    fn sample() -> Self {
        Self { font: "Segoe UI".into(), numbers: "Segoe UI".into(), still: true, ..Default::default() }
    }
}

pub enum Ask {
    Data(Box<Data>),
    Shown(f32),
    Rest(bool),
    Click(f32, f32),
    Press(f32, f32),
    Move(f32, f32),
    Gone,
    Wheel(f32),
    Web(u32, Result<Vec<u8>, String>),
}

pub enum News {
    Ready(Box<Info>),
    Asks(Box<Info>),
    Drawn(Vec<Mark>),
    Broken(String),
    Said(Vec<String>),
    Do(Vec<Deed>),
}

#[derive(Clone, PartialEq)]
pub enum Life {
    Starting,
    Asks(Box<Info>),
    Broken(String),
    Good,
}

pub struct Runner {
    pub number: u64,
    pub key: u64,
    pub state: Life,
    pub info: Info,
    pub marks: Rc<Vec<Mark>>,
    pub said: Vec<String>,
    pub cost: Rc<Cell<f32>>,
    pub sent: Option<Data>,
    pub ask: Option<Sender<Ask>>,
    pub resting: bool,
}

impl Runner {
    pub fn pictures(&self) -> impl Iterator<Item = &str> {
        self.marks.iter().filter_map(|m| match m {
            Mark::Picture { source: Source::File(f), .. } => Some(f.as_str()),
            _ => None,
        })
    }

    pub fn tell(&self, a: Ask) {
        if let Some(s) = &self.ask {
            let _ = s.send(a);
        }
    }

    pub fn still(key: u64, state: Life) -> Self {
        Self { number: 0, key, state, info: Info::default(), marks: Rc::default(), said: Vec::new(), cost: Rc::default(), sent: None, ask: None, resting: false }
    }
}

pub fn pretend() -> [f32; win::audio::BANDS] {
    std::array::from_fn(|i| {
        let t = i as f32 * 0.42;
        (0.32 + 0.5 * (t.sin() * (t * 0.31).cos()).abs()) * (1.0 - i as f32 / 130.0)
    })
}

fn hash(parts: &[&str]) -> String {
    let mut all = Vec::new();
    for p in parts {
        all.extend((p.len() as u64).to_le_bytes());
        all.extend(p.as_bytes());
    }
    win::update::sha256(&all).map(|h| h.iter().map(|b| format!("{b:02x}")).collect()).unwrap_or_default()
}

pub fn pass_for_code(code: &str, pictures: &str) -> String {
    hash(&["code", code, pictures])
}

pub fn pass_for_file(path: &str, sites: &[String]) -> String {
    hash(&["file", path, &sites.join(" ")])
}

fn pass_online(path: &str, code: &str, pictures: &str, info: &Info) -> String {
    if path.is_empty() { hash(&["online", code, pictures, &info.sites.join(" "), &info.uses.join(" ")]) } else { pass_for_file(path, &info.sites) }
}

pub fn passes(m: &Module, info: &Info) -> Vec<String> {
    let (path, code, pictures) = (m.str("path"), m.str("code"), m.str("pictures"));
    let online = (!info.sites.is_empty() || !path.is_empty()).then(|| pass_online(path, code, pictures, info));
    path.is_empty().then(|| pass_for_code(code, pictures)).into_iter().chain(online).collect()
}

pub fn look_into(code: &str) -> Result<Info, String> {
    let known = Data { font: "Segoe UI".into(), numbers: "Segoe UI".into(), still: true, ..Default::default() };
    Engine::new(code, None, None, &known).map(|e| e.info)
}

pub fn strangers<'a>(p: &'a Profile, allowed: &'a [String]) -> impl Iterator<Item = &'a Module> {
    p.surfaces.iter().flat_map(|s| &s.modules).filter(|m| {
        m.kind == "script" && m.str("path").is_empty() && !m.str("code").is_empty() && !allowed.contains(&pass_for_code(m.str("code"), m.str("pictures")))
    })
}

pub fn unpack(pictures: &str, into: &Path) -> std::io::Result<()> {
    for one in pictures.split('|').filter(|p| !p.is_empty()) {
        let Some((name, data)) = one.split_once(':') else { continue };
        let Some(bytes) = share::from_base64(data).filter(|b| b.len() <= LARGEST_PICTURES && Image::size_of(b).is_some_and(|(w, h)| w as u64 * h as u64 <= 16_000_000)) else { continue };
        if engine::pictures_in(&format!("\"{name}\"")).len() == 1 {
            std::fs::create_dir_all(into)?;
            let file = into.join(name);
            if !file.exists() {
                std::fs::write(file, bytes)?;
            }
        }
    }
    Ok(())
}

pub fn unpacked(pass: &str, still: bool) -> PathBuf {
    let short = pass.get(..24).unwrap_or("none");
    if still { std::env::temp_dir().join("LuxuryWidgets").join(short) } else { store::root().join("widgets").join(short) }
}

pub fn pack(p: &mut Profile) -> Result<(), String> {
    from_files(p).try_for_each(pack_one)
}

pub fn pack_most(p: &mut Profile) {
    from_files(p).for_each(|m| drop(pack_one(m)));
}

fn from_files(p: &mut Profile) -> impl Iterator<Item = &mut Module> {
    p.surfaces.iter_mut().flat_map(|s| &mut s.modules).filter(|m| m.kind == "script" && !m.str("path").is_empty())
}

fn pack_one(m: &mut Module) -> Result<(), String> {
    let path = PathBuf::from(m.str("path"));
    let (code, whole) = win::files::read_most(m.str("path"), LONGEST).ok_or("The code file of a widget is gone. Choose it again first.")?;
    if !whole {
        return Err("The code file of a widget is too long to share.".into());
    }
    let mut pictures = Vec::new();
    let mut total = 0;
    for name in engine::pictures_in(&code) {
        let Some(bytes) = path.parent().and_then(|d| std::fs::read(d.join(&name)).ok()) else { continue };
        let clean = crate::privacy::strip(&bytes, Image::orientation_of(&bytes)).ok_or_else(|| format!("{name} can't be shared. Save it as PNG again."))?;
        total += clean.len();
        if total > LARGEST_PICTURES {
            return Err("The pictures of a widget are too large to share. 40 KB together is the most.".into());
        }
        pictures.push(format!("{name}:{}", share::to_base64(&clean)));
    }
    m.set("code", code);
    m.set("pictures", pictures.join("|"));
    m.settings.remove("path");
    Ok(())
}

pub struct Job {
    pub id: String,
    pub number: u64,
    pub code: String,
    pub folder: Option<PathBuf>,
    pub pictures: String,
    pub notes: Option<PathBuf>,
    pub path: Option<String>,
    pub allowed: Vec<String>,
    pub data: Data,
}

pub fn start(job: Job, post: Post) -> Sender<Ask> {
    let (tx, rx) = channel();
    let back = tx.clone();
    win::thread("widget", move || {
        unsafe {
            use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
        }
        run(job, post, back, rx);
    });
    tx
}

fn run(job: Job, post: Post, back: Sender<Ask>, rx: Receiver<Ask>) {
    let send = |n: News| {
        post.send(Msg::Widget(job.id.clone(), job.number, n));
    };
    if let Some(f) = job.folder.as_ref().filter(|_| !job.pictures.is_empty())
        && let Err(e) = unpack(&job.pictures, f)
    {
        store::log("widget", e);
    }
    let engine = match Engine::new(&job.code, job.folder.as_deref(), job.notes.clone(), &job.data) {
        Ok(e) => e,
        Err(e) => return send(News::Broken(e)),
    };
    if !engine.info.sites.is_empty() && !job.allowed.contains(&pass_online(job.path.as_deref().unwrap_or(""), &job.code, &job.pictures, &engine.info)) {
        return send(News::Asks(Box::new(engine.info.clone())));
    }
    send(News::Ready(Box::new(engine.info.clone())));
    let every = Duration::from_secs_f32(engine.info.every).max(FRAME);
    let loud = engine.info.uses.iter().any(|u| u == "sound");
    let every = if loud { FRAME } else { every };
    let mut data = job.data;
    let mut last: Option<Vec<Mark>> = None;
    let (mut due, mut gap, mut shown, mut rest) = (Instant::now(), FRAME, true, false);
    let (mut drawn_at, mut slow, mut said) = (Instant::now() - FRAME, 0, Vec::new());
    let mut kept_at = Instant::now();
    loop {
        let now = Instant::now();
        let ready = shown || drawn_at.elapsed() > Duration::from_secs(3);
        let wake = if rest {
            Duration::from_secs(3600)
        } else {
            let draw = if ready { due.max(drawn_at + gap) } else { drawn_at + Duration::from_millis(3010) };
            engine.next().map_or(draw, |t| t.min(draw)).saturating_duration_since(now)
        };
        let mut again = false;
        let mut fault = None;
        match rx.recv_timeout(wake) {
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
            Ok(first) => {
                for a in std::iter::once(first).chain(rx.try_iter()) {
                    let done = match a {
                        Ask::Data(d) => {
                            data = *d;
                            again = true;
                            engine.data(&data).map_err(|e| engine::tell(&e))
                        }
                        Ask::Shown(ms) => {
                            shown = true;
                            gap = gap.max(Duration::from_secs_f32((ms / 1000.0 * 3.0).clamp(0.0, 2.0)));
                            Ok(())
                        }
                        Ask::Rest(on) => {
                            (rest, again) = (on, !on);
                            Ok(())
                        }
                        Ask::Click(x, y) => {
                            again = true;
                            engine.point(x, y, true);
                            engine.call("up", &[x, y], true).and_then(|_| engine.call("click", &[x, y], true)).map(drop)
                        }
                        Ask::Press(x, y) => {
                            again = true;
                            engine.point(x, y, true);
                            engine.call("down", &[x, y], true).map(drop)
                        }
                        Ask::Move(x, y) => {
                            again = true;
                            engine.point(x, y, true);
                            engine.call("move", &[x, y], false).map(drop)
                        }
                        Ask::Gone => {
                            again = true;
                            engine.point(-1.0, -1.0, false);
                            Ok(())
                        }
                        Ask::Wheel(by) => {
                            again = true;
                            engine.call("wheel", &[by], true).map(drop)
                        }
                        Ask::Web(n, found) => {
                            again = true;
                            engine.answer(n, found)
                        }
                    };
                    fault = fault.or(done.err());
                }
            }
        }
        if rest {
            engine.keep();
            continue;
        }
        let now = Instant::now();
        match engine.ring(now) {
            Ok(any) => again |= any,
            Err(e) => fault = fault.or(Some(e)),
        }
        if again {
            due = due.min(now);
        }
        for w in engine.web() {
            let back = back.clone();
            win::thread("widget-web", move || {
                let found = win::web::get_only(&w.host, &w.path, 512 * 1024).map_err(|e| e.message());
                let _ = back.send(Ask::Web(w.number, found));
            });
        }
        let ready = shown || drawn_at.elapsed() > Duration::from_secs(3);
        if fault.is_none() && ready && now >= due && now >= drawn_at + gap {
            if loud {
                let _ = engine.data(&data);
            }
            match engine.draw() {
                Ok(marks) => {
                    let took = now.elapsed();
                    gap = (took * 3).clamp(FRAME, Duration::from_secs(2));
                    slow = 0;
                    if last.as_ref() != Some(&marks) {
                        shown = false;
                        last = Some(marks.clone());
                        send(News::Drawn(marks));
                    }
                }
                Err(e) => fault = Some(e),
            }
            drawn_at = Instant::now();
            due = now + if loud && !win::audio::playing() { Duration::from_millis(400) } else { every };
            if engine.info.every >= 1.0 && engine.info.every.fract() == 0.0 && engine.info.every <= 60.0 {
                let t = win::clock::now();
                let step = engine.info.every as u64 * 1000;
                let past = (t.wMinute as u64 * 60_000 + t.wSecond as u64 * 1000 + t.wMilliseconds as u64) % step;
                due = now + Duration::from_millis(step - past + 4);
            }
        }
        let deeds = engine.deeds();
        if !deeds.is_empty() {
            send(News::Do(deeds));
        }
        let words = engine.said();
        if words != said {
            said = words.clone();
            send(News::Said(words));
        }
        if now.duration_since(kept_at) > Duration::from_secs(2) {
            kept_at = now;
            engine.keep();
        }
        if let Some(e) = fault {
            slow += 1;
            last = None;
            if slow == 1 || slow == 5 {
                send(News::Broken(if slow == 5 { format!("{e}. It was stopped after five tries") } else { e }));
            }
            if slow >= 5 {
                break;
            }
            drawn_at = Instant::now();
            due = drawn_at + Duration::from_secs(2);
        }
    }
    engine.keep();
}

impl Ink {
    pub fn plain(from: Tint) -> Self {
        Self { from, to: None, angle: 0.0 }
    }

    fn paint(&self, t: &Look) -> Paint {
        let color = |t: &Look, c: &Tint| {
            let base = match c.base {
                Base::Text => t.text,
                Base::Muted => t.muted,
                Base::Accent => t.accent,
                Base::AccentEnd => t.accent_end,
                Base::Surface => t.surface,
                Base::Own(c) => c,
            };
            base.fade(c.alpha)
        };
        match &self.to {
            Some(to) => Paint::Linear(color(t, &self.from), color(t, to), self.angle),
            None => color(t, &self.from).into(),
        }
    }
}

impl Mark {
    fn with(self, new: Vec<(f32, f32)>) -> Self {
        match self {
            Mark::Shape { ink, .. } => Mark::Shape { points: new, ink },
            Mark::Line { ink, line, closed, smooth, .. } => Mark::Line { points: new, ink, line, closed, smooth },
            other => other,
        }
    }
}

fn draw(c: &mut Canvas, marks: &[Mark], pictures: &[Option<Rc<Image>>], t: &Look, room: (f32, f32)) {
    let whole = c.push_clip(Rect::new(0.0, 0.0, room.0, room.1));
    let mut undo: Vec<(Option<Rect>, f32)> = Vec::new();
    let mut next = pictures.iter();
    for m in marks {
        match m {
            Mark::Box { r, round, ink, line: None } => c.fill(*r, *round, ink.paint(t)),
            Mark::Box { r, round, ink, line: Some(w) } => c.stroke(*r, *round, w.clamp(0.2, 400.0), ink.paint(t)),
            Mark::Line { points, ink, line, smooth: true, .. } => c.curve(points, line.clamp(0.2, 400.0), ink.paint(t)),
            Mark::Line { points, ink, line, closed, .. } => c.polyline(points, *closed, line.clamp(0.2, 400.0), ink.paint(t)),
            Mark::Shape { points, ink } => c.polygon(points, ink.paint(t)),
            Mark::Text { text, at, letters, align, middle, ink } => {
                let family = letters.family.as_deref().map_or_else(|| if letters.numbers { t.number_font.clone() } else { t.font.clone() }, Rc::from);
                let font = Font { family, size: letters.size, weight: letters.weight, tracking: letters.spacing };
                let (w, h) = measure(text, &font, c.scale, letters.wrap);
                let x = match align {
                    Align::Start => at.0,
                    Align::Center => at.0 - w / 2.0,
                    Align::End => at.0 - w,
                };
                c.text_in(text, &font, x, if *middle { at.1 - h / 2.0 } else { at.1 }, letters.wrap, ink.paint(t));
            }
            Mark::Picture { r, round, alpha, part, .. } => {
                if let Some(img) = next.next().and_then(Option::as_ref) {
                    let whole = Rect::new(0.0, 0.0, img.w as f32, img.h as f32);
                    let from = match part {
                        Some(p) => Rect::new(whole.w * p.x, whole.h * p.y, whole.w * p.w, whole.h * p.h),
                        None => cover_rect(img, *r),
                    };
                    c.image_part(img, *r, *round, *alpha, from);
                }
            }
            Mark::Shadow { r, round, blur, down, ink } => c.shadow(*r, *round, *blur, *down, ink.paint(t).first()),
            Mark::Clip(r) => undo.push((Some(c.push_clip(*r)), c.alpha)),
            Mark::Fade(k) => {
                undo.push((None, c.alpha));
                c.alpha *= k;
            }
            Mark::Back => {
                if let Some((clip, alpha)) = undo.pop() {
                    c.alpha = alpha;
                    if let Some(old) = clip {
                        c.pop_clip(old);
                    }
                }
            }
        }
    }
    while let Some((clip, alpha)) = undo.pop() {
        c.alpha = alpha;
        if let Some(old) = clip {
            c.pop_clip(old);
        }
    }
    c.pop_clip(whole);
}

pub fn fit(size: (f32, f32), cx: &Cx) -> f32 {
    if cx.widget {
        let alone = cx.surface.modules.iter().filter(|m| m.enabled).count() == 1;
        let wide = cx.room / size.0;
        let high = (cx.surface.height - 2.0 * cx.look.padding) / size.1;
        if alone { wide.min(high).clamp(0.05, 8.0) } else { wide.clamp(0.05, 1.0) }
    } else {
        let deep = cx.surface.thickness - 4.0;
        (deep / if cx.vertical { size.0 } else { size.1 }).clamp(0.02, 1.0)
    }
}

pub fn note(glyph: &str, words: String, act: Act, m: &Module, cx: &Cx) -> Node {
    let t = cx.look;
    if !cx.widget {
        return icon(glyph, t.size + 2.0, t.muted).pad(6.0, 5.0).press(key_of(&m.id), act);
    }
    let kids = vec![icon(glyph, t.size * 1.5, t.muted), text(words, t.font(t.size * 0.92, Weight::Regular), t.muted).wrapped(cx.room)];
    column(8.0, cx.zone, kids).press(key_of(&m.id), act)
}

pub fn build(m: &Module, cx: &Cx) -> Node {
    let Some(run) = cx.feeds.widgets.get(&m.id) else {
        let words = if m.str("path").is_empty() && m.str("code").is_empty() { tr("Choose a code file for this widget") } else { tr("Your own code") };
        return note("\u{E943}", words.into(), Act::Studio, m, cx);
    };
    match &run.state {
        Life::Starting => fixed(run.info.size.0 * fit(run.info.size, cx), run.info.size.1 * fit(run.info.size, cx), |_, _| {}),
        Life::Broken(e) => note("\u{E7BA}", e.clone(), Act::Studio, m, cx),
        Life::Asks(i) if i.sites.is_empty() => note("\u{E72E}", tr("Somebody else wrote this code. Open Luxury UI to allow it").into(), Act::Studio, m, cx),
        Life::Asks(i) => note("\u{E72E}", fill("This code wants to go online to {}. Open Luxury UI to allow it", &[&i.sites.join(", ")]), Act::Studio, m, cx),
        Life::Good => {
            let (size, look, marks, cost) = (run.info.size, cx.look.clone(), run.marks.clone(), run.cost.clone());
            let k = fit(size, cx);
            let px = |r: &Rect, part: Option<Rect>| {
                let z = k * cx.scale;
                let grow = part.map_or((1.0, 1.0), |p| (1.0 / p.w.clamp(0.02, 1.0), 1.0 / p.h.clamp(0.02, 1.0)));
                ((r.w * z * grow.0).ceil().max(1.0) as u32, (r.h * z * grow.1).ceil().max(1.0) as u32)
            };
            let pictures: Vec<Option<Rc<Image>>> = marks
                .iter()
                .filter_map(|m| match m {
                    Mark::Picture { source: Source::Cover, .. } => Some(cx.feeds.cover.clone()),
                    Mark::Picture { source: Source::File(f), r, part, .. } => Some(cx.feeds.picture(f, px(r, *part))),
                    _ => None,
                })
                .collect();
            fixed(size.0 * k, size.1 * k, move |c, r| {
                let begun = Instant::now();
                let (scale, ox, oy) = (c.scale, c.ox, c.oy);
                (c.ox, c.oy) = (ox + r.x * scale, oy + r.y * scale);
                c.scale = scale * k;
                draw(c, &marks, &pictures, &look, size);
                (c.scale, c.ox, c.oy) = (scale, ox, oy);
                cost.set(begun.elapsed().as_secs_f32() * 1000.0);
            })
        }
    }
}

impl Feeds {
    fn facts(&self, i: &Info) -> Data {
        let has = |b: u32| i.needs() & b != 0;
        let mut d = Data { font: self.fonts.0.clone(), numbers: self.fonts.1.clone(), still: self.still, ..Default::default() };
        if let Some(m) = self.media.as_ref().filter(|_| has(bit::MEDIA)) {
            d.music = Song { title: m.title.clone(), artist: m.artist.clone(), playing: m.playing, at: if self.still { m.span.at } else { m.at() }, length: m.span.length };
        }
        if has(bit::VOLUME) {
            d.volume = (self.volume.level, self.volume.muted);
        }
        if has(bit::BATTERY) {
            d.battery = self.battery.as_ref().map(|b| (b.level, b.charging));
        }
        if has(bit::CPU) {
            d.pc = [self.cpu.now, self.memory.load, self.memory.used, self.memory.total, self.disk.0, self.disk.1, self.down.now, self.up.now];
            d.online = self.network.online;
        }
        if has(bit::GPU) {
            d.gpu = (self.gpu.now, self.heat.now);
        }
        if has(bit::WEATHER) {
            d.weather = self.weather.get(&i.city).or_else(|| self.weather.get("").filter(|_| self.still)).map(|w| Sky {
                place: w.place.clone(),
                degrees: w.celsius,
                code: w.code,
                day: w.day,
                ahead: w.ahead.iter().map(|d| (d.day, d.code, d.high, d.low)).collect(),
            });
        }
        d
    }

    pub fn inform(&mut self, changed: u32) {
        let mut widgets = std::mem::take(&mut self.widgets);
        for r in widgets.values_mut().filter(|r| r.state == Life::Good || matches!(r.state, Life::Broken(_))) {
            if changed & r.info.needs() & !bit::SPECTRUM != 0 {
                let d = self.facts(&r.info);
                if r.sent.as_ref() != Some(&d) {
                    r.sent = Some(d.clone());
                    r.tell(Ask::Data(Box::new(d)));
                }
            }
        }
        self.widgets = widgets;
    }

    pub fn hear(&mut self, id: String, number: u64, news: News) -> u32 {
        let Some(r) = self.widgets.get_mut(&id).filter(|r| r.number == number) else { return 0 };
        match news {
            News::Ready(i) => {
                r.info = *i;
                r.state = Life::Starting;
                r.sent = None;
                self.fresh_needs = true;
                0
            }
            News::Asks(i) => {
                r.state = Life::Asks(i);
                bit::WIDGET
            }
            News::Drawn(marks) => {
                r.state = Life::Good;
                r.marks = Rc::new(marks);
                r.tell(Ask::Shown(r.cost.get()));
                bit::WIDGET
            }
            News::Broken(e) => {
                r.state = Life::Broken(e);
                bit::WIDGET
            }
            News::Said(words) => {
                r.said = words;
                if self.studio { bit::WIDGET } else { 0 }
            }
            News::Do(deeds) => {
                if !self.studio {
                    self.deeds.extend(deeds.into_iter().take(8));
                }
                0
            }
        }
    }

    pub fn run_widgets(&mut self) {
        let wanted = std::mem::take(&mut self.wanted_widgets);
        self.widgets.retain(|id, _| wanted.iter().any(|m| m.id == *id));
        for m in &wanted {
            let (path, code, pictures) = (m.str("path"), m.str("code"), m.str("pictures"));
            let (words, folder) = if path.is_empty() {
                if code.is_empty() {
                    self.widgets.remove(&m.id);
                    continue;
                }
                (code.to_string(), (!pictures.is_empty()).then(|| unpacked(&pass_for_code(code, pictures), self.still)))
            } else {
                let Some((stamp, words)) = self.texts.get(path) else { continue };
                if stamp.is_none() && words.is_empty() {
                    if self.widgets.get(&m.id).is_none_or(|r| r.key != 1) && self.read_once.contains(path) {
                        self.widgets.insert(m.id.clone(), Runner::still(1, Life::Broken("The code file is gone".into())));
                    }
                    continue;
                }
                if stamp.is_some_and(|s| s.1 > LONGEST) {
                    self.widgets.insert(m.id.clone(), Runner::still(2, Life::Broken("The code file is too long. 128 KB is the most".into())));
                    continue;
                }
                (words.to_string(), Path::new(path).parent().map(Path::to_path_buf))
            };
            let mine = pass_for_code(code, pictures);
            let fine = !path.is_empty() || self.allowed.contains(&mine) || self.still;
            let passes = self.allowed.clone();
            let key = key_of(&(&words, path, pictures, fine, &passes));
            if self.widgets.get(&m.id).is_some_and(|r| r.key == key) {
                continue;
            }
            if !fine {
                self.widgets.insert(m.id.clone(), Runner::still(key, Life::Asks(Box::default())));
                continue;
            }
            self.count += 1;
            let known = Data { font: self.fonts.0.clone(), numbers: self.fonts.1.clone(), still: self.still, ..Default::default() };
            let notes = (!self.still).then(|| store::root().join("widgets").join(format!("{}.json", m.id)));
            if self.still {
                self.widgets.insert(m.id.clone(), self.pose(key, &words, folder.as_deref(), pictures));
                continue;
            }
            let job = Job {
                id: m.id.clone(),
                number: self.count,
                code: words,
                folder,
                pictures: pictures.into(),
                notes,
                path: (!path.is_empty()).then(|| path.into()),
                allowed: passes,
                data: known,
            };
            let ask = start(job, self.post());
            let mut r = Runner::still(key, Life::Starting);
            if let Some(old) = self.widgets.get(&m.id) {
                (r.info, r.marks) = (old.info.clone(), old.marks.clone());
                if old.state == Life::Good {
                    r.state = Life::Good;
                }
            }
            (r.number, r.ask) = (self.count, Some(ask));
            self.widgets.insert(m.id.clone(), r);
        }
        self.wanted_widgets = wanted;
        self.rest_widgets(None);
    }

    fn pose(&self, key: u64, code: &str, folder: Option<&Path>, pictures: &str) -> Runner {
        if let Some(f) = folder.filter(|_| !pictures.is_empty()) {
            let _ = unpack(pictures, f);
        }
        let mut r = Runner::still(key, Life::Good);
        let first = Data { font: self.fonts.0.clone(), numbers: self.fonts.1.clone(), still: true, ..Default::default() };
        let drawn = Engine::new(code, folder, None, &first).and_then(|e| {
            let _ = e.data(&self.facts(&e.info));
            let marks = e.draw()?;
            Ok((e.info.clone(), marks))
        });
        match drawn {
            Ok((info, marks)) => (r.info, r.marks) = (info, Rc::new(marks)),
            Err(e) => r.state = Life::Broken(e),
        }
        r
    }
}
