mod asks;
mod emoji;
mod finds;
mod tricks;
mod boards;
mod calc;
mod controls;
mod launcher;
pub mod money;
pub mod order;
mod page;
pub mod panel;
mod pad;
mod popup;
mod corners;
mod previews;
mod seen;
mod shade;
pub mod standby;
mod glance;
mod units;

use crate::agenda;
use crate::lang::{self, fill, tr};
use crate::events::{self, Button, Event, Mods, WinChange};
use crate::feeds::{self, Feeds, Msg, bit};
use crate::gfx::art::Palette;
use crate::gfx::glass::Behind;
use crate::gfx::{self, Color, Image, art};
use crate::studio::palettes;
use crate::layout;
use crate::model::*;
use crate::script::{Ask, Deed, Life};
use crate::store::{self, log};
use crate::modules::tick;
use crate::view::{self, Act, Hit, Look, Slide};
use crate::win::ipc::{self, HOST_CLASS, Verb};
use crate::win::media::Control;
use crate::win::sensors::Battery;
use crate::win::monitor::{self, Monitor};
use crate::win::surface::Bitmap;
use crate::win::tiler::{Snap, Tiler};
use crate::win::windows::{self as wins, Tracker};
use crate::win::{self, apps, audio, bin, borders, clipboard, desktops, files, hotkey, power, registry, safety, sensors, taskbar, update, wallpaper};
use crate::window;
use launcher::{Launcher, Pick};
use order::{Carried, Held};
use panel::Panel;
use glance::{Glance, News};
use controls::Links;
use popup::{MenuItem, PopKind, Popup};
use previews::Previews;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, RECT, WAIT_OBJECT_0};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Job {
    Wallpaper,
    NextPaper,
    Relayout,
    Count,
    Tile,
    Windows,
    PeekEnd,
    Settle,
    Drop,
    Dodge,
    Full,
    FullAgain,
    PreviewOpen,
    PreviewClose,
    Corner,
    Tune,
    Shade,
    Watch,
    Update,
    Tuck,
    Clip,
    Files,
    Note,
    Glass,
    PlanSoon,
    Seek,
    Sought,
    Plan,
}

const LAUNCHER_KEY: i32 = 1;
const SPARE_KEYS: &str = "Ctrl+Alt+Space";
static PAPER_DONE: AtomicBool = AtomicBool::new(true);

const OWN_KEYS: i32 = 100;
pub const TILE_KEYS: [(i32, &str); 7] = [
    (10, "Ctrl+Alt+Left"),
    (11, "Ctrl+Alt+Right"),
    (12, "Ctrl+Alt+Up"),
    (13, "Ctrl+Alt+Down"),
    (14, "Ctrl+Alt+C"),
    (15, "Ctrl+Alt+T"),
    (16, "Ctrl+Alt+Z"),
];

fn low_step(level: f32, charging: bool) -> u8 {
    match level {
        _ if charging => 0,
        l if l <= 0.1 => 2,
        l if l <= 0.2 => 1,
        _ => 0,
    }
}

fn notch(sum: &mut f32, d: f32) -> Option<bool> {
    if *sum * d < 0.0 {
        *sum = 0.0;
    }
    *sum += d;
    if sum.abs() < 0.99 {
        return None;
    }
    let up = *sum > 0.0;
    *sum = 0.0;
    Some(up)
}

fn second_on_edge(all: &[(&Surface, &Monitor)], i: usize) -> bool {
    let depth = |s: &Surface| s.thickness + 2.0 * s.edge_gap;
    let (s, m) = all[i];
    s.keeps_clear()
        && all.iter().enumerate().any(|(j, (o, n))| {
            let deeper = depth(o) > depth(s) || (depth(o) == depth(s) && j < i);
            j != i && o.keeps_clear() && o.edge == s.edge && n.device == m.device && deeper
        })
}

static STOPPED: AtomicBool = AtomicBool::new(false);
static PAPER: AtomicU32 = AtomicU32::new(0);

struct Hover {
    key: u64,
    act: Act,
    from: RECT,
    panel: isize,
}

struct Host {
    msg: HWND,
    many: usize,
    profile: Profile,
    state: State,
    panels: Vec<(String, Panel)>,
    feeds: Feeds,
    scratch: Option<Bitmap>,
    jobs: HashMap<Job, Instant>,
    tracker: Option<Tracker>,
    tiler: Tiler,
    popup: Option<Popup>,
    pad: Option<pad::Pad>,
    popup_closed: (u64, Instant),
    launcher: Option<Launcher>,
    previews: Option<Previews>,
    hover: Option<Hover>,
    pressed: Option<(isize, u64)>,
    sliding: Option<(isize, Slide, Rect)>,
    held: Option<Held>,
    carried: Option<Carried>,
    loose: Option<isize>,
    hidden: String,
    standby: Option<standby::Standby>,
    dozing: Option<bool>,
    dozed: bool,
    stack: Option<(String, (isize, Hit), Instant)>,
    hotkey: String,
    key_missed: bool,
    shortcuts: Vec<Shortcut>,
    tile_keys: bool,
    tile_retry: bool,
    taskbar_hidden: bool,
    borders_on: bool,
    border_sig: String,
    icons_hidden: bool,
    cleared: Vec<isize>,
    corners: corners::Corners,
    shade: shade::Shade,
    cornered: bool,
    watching: bool,
    clip_tries: u8,
    turned: f32,
    lifted: bool,
    chosen: Option<String>,
    palette: Option<Palette>,
    tune: Option<(Color, Color)>,
    own: Option<[String; 3]>,
    peeking: bool,
    gaming: bool,
    filled: bool,
    glance: Option<glance::Glance>,
    volume_keys: bool,
    song: String,
    plugged: Option<bool>,
    low: u8,
    late: Vec<News>,
    told: HashSet<(i64, String)>,
    soon: Vec<feeds::Due>,
    born: Instant,
    editing: bool,
    front: isize,
    under: isize,
    exe: String,
    scene: String,
    paper: Option<Wallpaper>,
    behind: Option<Rc<Image>>,
    beside: Vec<((i32, i32), Rc<Image>)>,
    sharp: Option<bool>,
    filling: Vec<(isize, isize)>,
    pointing: Option<String>,
    held_widget: Option<String>,
    kept: Option<Wallpaper>,
    seen: wallpaper::Seen,
    fresh: bool,
    color: Option<ColorMode>,
    screens: Vec<(String, RECT, f32)>,
    minute: u32,
    stop: bool,
}

pub fn run() -> i32 {
    if !win::only_one(w!("Local\\LuxuryUI.Shell")) {
        return 0;
    }
    window::register(HOST_CLASS);
    window::register(window::SURFACE_CLASS);
    let Ok(msg) = window::create(HOST_CLASS, "Luxury UI", WS_EX_TOOLWINDOW, WS_POPUP, RECT::default(), window::HOST) else { return 3 };
    let mut host = Host::new(msg);
    window::hear_calls(msg);
    let guard = ipc::guard().and_then(|h| unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, wins::pid(h)).ok() });
    host.reload(true);
    host.feeds.bring_timers();
    while !host.stop {
        if !window::pump() {
            break;
        }
        while let Some(e) = events::pop() {
            host.handle(e);
        }
        let now = Instant::now();
        host.tick(now);
        if !host.stop {
            window::wait_with(host.next(Instant::now()), guard);
            if guard.is_some_and(|g| unsafe { WaitForSingleObject(g, 0) } == WAIT_OBJECT_0) {
                log("shell", "the guard is gone, closing");
                host.stop = true;
            }
        }
    }
    host.close();
    0
}

pub fn control_panel(p: &Profile, feeds: &Feeds, monitor: &Monitor, wall: &Rc<Image>, at: (i32, i32)) -> Option<Image> {
    Popup::picture(PopKind::Quick, 0, &Look::new(&p.theme), monitor, feeds, Some(Rc::new(Behind::new(wall.clone(), monitor.size(), at))))
}

pub fn group_panel(p: &Profile, name: &str, apps: Vec<String>, feeds: &Feeds, monitor: &Monitor, wall: &Rc<Image>, at: (i32, i32)) -> Option<Image> {
    Popup::picture(PopKind::Group(name.into(), apps), 0, &Look::new(&p.theme), monitor, feeds, Some(Rc::new(Behind::new(wall.clone(), monitor.size(), at))))
}

#[derive(Clone, Copy, PartialEq)]
pub enum Extra {
    Launcher,
    Volume,
    Standby(crate::model::Standby),
}

pub fn draw_extra(img: &mut Image, what: Extra, p: &Profile, feeds: &Feeds, wall: Option<&Image>, k: f32, area: crate::model::Rect) {
    let (w, h) = (img.w as i32, img.h as i32);
    if let Extra::Standby(how) = what {
        let Some(mut b) = Bitmap::new(w, h) else { return };
        let base = standby::backdrop(&mut b, wall, k);
        b.draw_over(&base, k, |c| standby::paint(c, &base, p, how, feeds, 0));
        *img = b.copy();
        return;
    }
    let px = |v: f32| (v * k).round() as i32;
    let work = RECT { left: px(area.x), top: px(area.y), right: px(area.right()), bottom: px(area.bottom()) };
    let monitor = Monitor { handle: 0, device: String::new(), primary: true, bounds: RECT { left: 0, top: 0, right: w, bottom: h }, work, scale: k };
    let whole = crate::model::Rect::new(0.0, 0.0, w as f32 / k, h as f32 / k);
    let full = p.launcher.layout == LauncherLayout::Full;
    if what == Extra::Launcher && p.launcher.dim && !full
        && let Some(mut c) = gfx::Canvas::new(&mut img.data, w as u32, h as u32, k)
    {
        c.fill(whole, 0.0, Color::BLACK.with_alpha(90.0 / 255.0));
    }
    let glass = p.theme.blur == Blur::Liquid;
    let under = glass.then(|| Rc::new(img.clone()));
    let behind = |at: (i32, i32)| Some(Rc::new(Behind::new(under.clone()?, (w, h), at)));
    let made = match what {
        Extra::Launcher => Launcher::picture(p, monitor, feeds, Vec::new(), "", behind, full.then(|| img.blurred())),
        _ => Glance::picture(News::Volume, &p.theme, &monitor, feeds, p.glance.place, |_, at| behind(at)),
    };
    if let (Some((top, at)), Some(mut c)) = (made, gfx::Canvas::new(&mut img.data, w as u32, h as u32, k)) {
        c.image(&top, crate::model::Rect::new(at.0 as f32 / k, at.1 as f32 / k, top.w as f32 / k, top.h as f32 / k), 0.0, 1.0, false);
    }
}

pub fn pictures(p: &Profile, feeds: &Feeds, monitor: &Monitor, setups: &[Profile], page: Option<Image>) -> Vec<(&'static str, Image)> {
    let look = Look::new(&p.theme);
    let names: Vec<_> = setups.iter().map(|s| (s.id.clone(), s.name.clone())).collect();
    let size = monitor.size();
    let paper = page.or_else(|| art::preview(&p.wallpaper, 1280, 720)).map(Rc::new);
    let behind = |x: i32, y: i32| Some(Rc::new(Behind::new(paper.clone()?, size, (x, y))));
    let mut dated = p.clone();
    dated.surfaces.extend(crate::ready::all().into_iter().map(|r| Surface { enabled: false, ..r.0 }));
    let launcher = |query: &str| Launcher::picture(&dated, monitor.clone(), feeds, names.clone(), query, |_| behind(size.0 / 4, size.1 / 4), None).map(|l| l.0);
    let mut busy = p.clone();
    let mut own = Module::new("agenda");
    own.set("link", "sample");
    busy.surfaces.push(Surface { modules: vec![own], ..Default::default() });
    let mut full = Feeds::sample();
    full.agendas.insert("sample".into(), agenda::Agenda { events: agenda::sample(), known: true, lost: 0 });
    let doze_of = |p: &Profile, feeds: &Feeds, face: Face| {
        let mut b = Bitmap::new(size.0, size.1)?;
        let base = standby::backdrop(&mut b, art::preview(&p.wallpaper, size.0 as u32, size.1 as u32).as_ref(), monitor.scale);
        b.draw_over(&base, monitor.scale, |c| standby::paint(c, &base, p, crate::model::Standby { face, ..Default::default() }, feeds, 0));
        Some(b.copy())
    };
    let doze = |face: Face| doze_of(p, feeds, face);
    let mut many = Feeds::sample();
    many.apps = apps::list().unwrap_or_default().into_iter().filter(|a| a.id.contains("Microsoft.") && COMMON.contains(&a.name.as_str())).collect();
    many.battery = Some(sensors::Battery { level: 0.82, charging: true, minutes: None });
    let mut weak = Feeds::sample();
    weak.plan = Some((power::Power::ShutDown, Instant::now()));
    weak.battery = Some(sensors::Battery { level: 0.18, charging: false, minutes: Some(34) });
    weak.found = Some(("holiday".into(), [r"C:\Me\Documents\Holiday plan.docx", r"C:\Me\Pictures\Holiday 2026", r"C:\Me\Downloads\holiday-tickets.pdf"].iter().map(std::path::PathBuf::from).map(|p| (p.file_name().unwrap_or_default().to_string_lossy().into_owned(), p)).collect()));
    weak.rates = Some(win::rates::sample());
    let whole = |query: &str, many: &Feeds| Launcher::picture(p, monitor.clone(), many, names.clone(), query, |_| None, paper.as_deref().map(Image::blurred)).map(|l| l.0);
    whole("", &many);
    many.fetch_now();
    let glance = |news: News, feeds: &Feeds| Glance::picture(news, &p.theme, monitor, feeds, GlancePlace::Top, |_, at| behind(at.0 - monitor.bounds.left, at.1 - monitor.bounds.top)).map(|g| g.0);
    let opened = |kind: PopKind, key: u64| Popup::picture(kind, key, &look, monitor, feeds, behind(size.0 * 2 / 3, 40));
    let pop = |kind: PopKind| opened(kind, 0);
    [
        ("launcher", launcher("")),
        ("launcher-search", launcher("se")),
        ("launcher-units", launcher("10 km to mi")),
        ("launcher-timer", launcher("timer 10 min tea")),
        ("launcher-page", launcher("blue")),
        ("launcher-site", launcher("yt lofi beats")),
        ("launcher-files", Launcher::picture(p, monitor.clone(), &weak, names.clone(), "holiday", |_| behind(size.0 / 4, size.1 / 4), None).map(|l| l.0)),
        ("launcher-money", Launcher::picture(p, monitor.clone(), &weak, names.clone(), "250 usd to eur", |_| behind(size.0 / 4, size.1 / 4), None).map(|l| l.0)),
        ("launcher-clips", launcher("clip")),
        ("launcher-word", launcher("address")),
        ("launcher-time", launcher("time")),
        ("launcher-colour", launcher("#f48fb1")),
        ("launcher-emoji", launcher(":star")),
        ("launcher-signs", launcher(":arrow")),
        ("launcher-full", whole("", &many)),
        ("launcher-full-search", whole("s", &many)),
        ("standby-digits", doze(Face::Digits)),
        ("standby-agenda", doze_of(&busy, &full, Face::Digits)),
        ("standby-glass", doze(Face::Glass)),
        ("standby-analog", doze(Face::Analog)),
        ("standby-words", doze(Face::Words)),
        ("standby-poster", doze(Face::Poster)),
        ("standby-flip", doze(Face::Flip)),
        ("standby-ring", doze(Face::Ring)),
        ("glance-volume", glance(News::Volume, feeds)),
        ("glance-song", glance(News::Song, feeds)),
        ("glance-power", glance(News::Power, &many)),
        ("glance-low", glance(News::Low, &weak)),
        ("glance-timer", glance(News::Timer, feeds)),
        ("glance-soon", glance(News::Soon, feeds)),
        ("glance-plan", glance(News::Plan, &weak)),
        ("glance-hears", glance(News::Hears, feeds)),
        ("glance-awake", glance(News::Awake, feeds)),
        ("glance-above", glance(News::Above, feeds)),
        ("glance-hidden", glance(News::Hidden, feeds)),
        ("glance-busy", glance(News::Busy, feeds)),
        ("glance-stuck", glance(News::Stuck, feeds)),
        ("glance-colour", glance(News::Color, feeds)),
        ("launcher-later", launcher("shut down in 30 min")),
        ("launcher-days", launcher("days until 1 march")),
        ("launcher-password", launcher("password 24")),
        ("launcher-commands", launcher("mu")),
        ("launcher-setting", launcher("size")),
        ("launcher-ideas", launcher("?")),
        ("launcher-level", launcher("volume 40")),
        ("launcher-weather", launcher("weather")),
        ("launcher-agenda", launcher("agenda")),
        ("launcher-news", launcher("news")),
        ("launcher-uptime", launcher("uptime")),
        ("launcher-disk", launcher("disk")),
        ("launcher-day", launcher("date 14 march 2027 ")),
        ("launcher-date", launcher("date 14 march 2027 Dentist")),
        ("launcher-quit", launcher("close mus")),
        ("launcher-remind", launcher("remind me at 23:55 to go to bed")),
        ("popup-calendar", pop(PopKind::Calendar)),
        ("popup-quick", pop(PopKind::Quick)),
        ("popup-outputs", opened(PopKind::Quick, 1)),
        ("popup-weeks", opened(PopKind::Calendar, 1)),
        ("popup-weather", pop(PopKind::Weather(String::new(), false))),
        ("popup-song", pop(PopKind::Song)),
        ("popup-pc", pop(PopKind::Pc)),
        ("popup-power", pop(PopKind::Power)),
        ("popup-group", pop(PopKind::Group("Every day".into(), feeds.apps.iter().take(6).map(|a| a.id.clone()).collect()))),
        ("popup-files", pop(PopKind::Files("Downloads".into(), sample_files()))),
        ("pad-note", {
            let mut m = Module::new("note");
            m.set("text", "Milk, bread, coffee\nCall the dentist before noon\n\nIdea: move the clock to the left and make it bigger");
            pad::Pad::picture(&m, &look, monitor, (280.0, 180.0))
        }),
        ("popup-app", {
            let mut items = vec![MenuItem::new("\u{E7C4}", "Trip plan.docx - Word", Act::None), MenuItem::line()];
            items.extend(recent_rows("", &["Trip plan.docx", "Shopping list.docx", "Letter to the landlord.docx"].map(std::path::PathBuf::from)));
            items.extend([("\u{E8A7}", "Open new window"), ("\u{E7EF}", "Open as administrator"), ("\u{E838}", "Open its folder"), ("\u{E77A}", "Unpin"), ("\u{E74A}", "Keep on top"), ("\u{E8BB}", "Close window")].map(|(g, name)| MenuItem::new(g, tr(name), Act::None)));
            pop(PopKind::Menu(items))
        }),
        ("popup-menu", pop(PopKind::Menu(background_menu()))),
        ("popup-widget", pop(PopKind::Menu(widget_menu(0, Some(String::new()), false).into_iter().chain(background_menu()).collect()))),
    ]
    .into_iter()
    .filter_map(|(name, img)| Some((name, img?)))
    .collect()
}

const COMMON: [&str; 24] = [
    "Calculator", "Camera", "Clock", "File Explorer", "Mail", "Maps", "Microsoft Edge", "Microsoft Store", "Notepad", "Paint", "Photos", "Settings", "Snipping Tool", "Sound Recorder",
    "Sticky Notes", "Task Manager", "Terminal", "Weather", "Media Player", "Calendar", "Magnifier", "Control Panel", "Movies & TV", "Clipchamp",
];

fn has_hint(act: &Act) -> bool {
    use Act::*;
    matches!(act, Launcher | Calendar | Weather(..) | Song | Pc | Quick | PowerMenu | Notifications | Tray | Tile | PlayPause | Next | Previous | Mute(_) | Language | ShowDesktop | Awake | Bin | Group(..) | Desktop(_) | TaskManager | Settings("network" | "powersleep" | "bluetooth"))
}

fn sample_files() -> Vec<(String, std::path::PathBuf)> {
    [("Holiday.jpg", "Photos"), ("Song.mp3", "Music"), ("Notes.txt", "Code"), ("Trip plan.pdf", "Browser"), ("Project", "Files"), ("A very long file name.zip", "Files")].map(|(n, i)| (n.into(), i.into())).into()
}

fn recent_rows(app: &str, files: &[std::path::PathBuf]) -> Vec<MenuItem> {
    let row = |f: &std::path::PathBuf| {
        let part = |p: Option<&std::ffi::OsStr>| p.map_or(String::new(), |n| n.to_string_lossy().into_owned());
        let twin = files.iter().any(|o| o != f && o.file_name() == f.file_name());
        let name = if twin { format!("{} ({})", part(f.file_name()), part(f.parent().and_then(|d| d.file_name()))) } else { part(f.file_name()) };
        MenuItem::new("\u{E8A5}", name, Act::OpenIn(app.into(), f.to_string_lossy().into_owned()))
    };
    let mut rows: Vec<MenuItem> = files.iter().map(row).collect();
    if !rows.is_empty() {
        rows.push(MenuItem::line());
    }
    rows
}

fn widget_menu(h: isize, note: Option<String>, above: bool) -> Vec<MenuItem> {
    let edit = note.map(|id| MenuItem::new("\u{E70F}", tr("Edit the text"), Act::Write(h, id)));
    let top = MenuItem::new(if above { "\u{E74B}" } else { "\u{E74A}" }, if above { tr("Back behind windows") } else { tr("Keep above windows") }, Act::Float(h));
    let rest = [MenuItem::new("\u{E7C2}", tr("Move, or hold Alt and drag"), Act::Carry(h)), top, MenuItem::new("\u{ED1A}", tr("Hide this widget"), Act::Hide(h)), MenuItem::line()];
    edit.into_iter().chain(rest).collect()
}

fn background_menu() -> Vec<MenuItem> {
    vec![
        MenuItem::new("\u{E790}", tr("Customize"), Act::Studio),
        MenuItem::new("\u{E8A9}", tr("Arrange windows"), Act::Tile),
        MenuItem::new("\u{E823}", tr("Standby clock"), Act::Standby),
        MenuItem::new("\u{E9D9}", tr("Task Manager"), Act::TaskManager),
        MenuItem::new("\u{E713}", tr("Windows settings"), Act::Settings("")),
        MenuItem::line(),
        MenuItem::new("\u{E7E8}", tr("Turn off Luxury UI"), Act::TurnOff),
    ]
}

fn largest(list: &[Monitor]) -> Option<(i32, i32)> {
    list.iter().map(|m| m.size()).max_by_key(|(w, h)| *w as i64 * *h as i64)
}

fn shape(list: &[Monitor]) -> Vec<(String, RECT, f32)> {
    list.iter().map(|m| (m.device.clone(), m.bounds, m.scale)).collect()
}

impl Host {
    fn new(msg: HWND) -> Self {
        Self {
            msg,
            profile: Profile::default(),
            state: State::default(),
            panels: Vec::new(),
            feeds: Feeds::new(msg.0 as isize),
            scratch: None,
            jobs: HashMap::new(),
            tracker: Some(Tracker::new()),
            tiler: Tiler::default(),
            popup: None,
            pad: None,
            popup_closed: (0, Instant::now()),
            launcher: None,
            previews: None,
            hover: None,
            pressed: None,
            sliding: None,
            held: None,
            carried: None,
            loose: None,
            hidden: String::new(),
            standby: None,
            dozing: None,
            dozed: false,
            stack: None,
            hotkey: String::new(),
            key_missed: false,
            shortcuts: Vec::new(),
            tile_keys: false,
            tile_retry: false,
            taskbar_hidden: false,
            borders_on: false,
            border_sig: String::new(),
            icons_hidden: false,
            cleared: Vec::new(),
            corners: Default::default(),
            shade: Default::default(),
            cornered: false,
            watching: false,
            clip_tries: 0,
            turned: 0.0,
            lifted: false,
            chosen: None,
            palette: None,
            tune: None,
            own: None,
            peeking: false,
            gaming: false,
            filled: false,
            glance: None,
            volume_keys: false,
            song: String::new(),
            plugged: sensors::battery().map(|b| b.charging),
            low: 0,
            late: Vec::new(),
            told: HashSet::new(),
            soon: Vec::new(),
            born: Instant::now(),
            editing: false,
            front: 0,
            under: 0,
            exe: String::new(),
            scene: String::new(),
            paper: None,
            behind: None,
            beside: Vec::new(),
            sharp: None,
            filling: Vec::new(),
            pointing: None,
            held_widget: None,
            kept: store::read_json(&wallpaper::worn_file()),
            seen: wallpaper::Seen::load(),
            fresh: false,
            color: None,
            screens: Vec::new(),
            minute: u32::MAX,
            many: monitor::all().len(),
            stop: false,
        }
    }

    fn later(&mut self, job: Job, ms: u64) {
        self.jobs.insert(job, Instant::now() + Duration::from_millis(ms));
    }

    fn speak(&mut self) {
        if lang::choose(&self.state.language) {
            self.panels.iter_mut().for_each(|p| p.1.dirty = true);
            self.close_popup();
            self.close_previews();
            self.feeds.reread_specs();
        }
    }

    fn reload(&mut self, force: bool) {
        self.editing = false;
        self.state = store::load_state();
        if monitor::resize(self.state.size) {
            self.close_launcher();
            self.close_popup();
            self.close_pad();
        }
        self.speak();
        self.bind_shortcuts();
        view::set_calm(self.rests());
        let p = self.pick();
        self.apply(p, force);
        self.later(Job::Settle, 6000);
        if !self.jobs.contains_key(&Job::Update) {
            self.later(Job::Update, 90_000);
        }
    }

    fn bind_shortcuts(&mut self) {
        if self.shortcuts == self.state.shortcuts {
            return;
        }
        if self.key_missed {
            hotkey::release(self.msg, LAUNCHER_KEY);
        }
        (0..self.shortcuts.len()).for_each(|i| hotkey::release(self.msg, OWN_KEYS + i as i32));
        self.shortcuts = self.state.shortcuts.clone();
        for (i, s) in self.shortcuts.iter().enumerate().filter(|(_, s)| !s.keys.is_empty()) {
            if !hotkey::bind(self.msg, OWN_KEYS + i as i32, &s.keys) {
                log("shell", format!("{} is used by another app", s.keys));
            }
        }
    }

    fn own_shortcut(&mut self, id: i32) {
        let Some(s) = usize::try_from(id - OWN_KEYS).ok().and_then(|i| self.shortcuts.get(i)).cloned() else { return };
        let act = match s.job {
            ShortcutJob::App if s.target.is_empty() => return,
            ShortcutJob::App => Act::Launch(s.target),
            ShortcutJob::Open => Act::Open(s.target),
            ShortcutJob::Setup => return self.wear_if_there(&s.target),
            ShortcutJob::Next => {
                let ids: Vec<String> = store::load_profiles().into_iter().map(|p| p.id).collect();
                let now = ids.iter().position(|i| *i == self.profile.id).map_or(0, |i| i + 1);
                return ids.get(now % ids.len().max(1)).map_or((), |id| self.wear_if_there(id));
            }
            ShortcutJob::Quick => Act::Quick,
            ShortcutJob::Theme => Act::Theme,
            ShortcutJob::Desktop => Act::ShowDesktop,
            ShortcutJob::Paper => Act::NextPaper,
            ShortcutJob::Play => Act::PlayPause,
            ShortcutJob::Skip => Act::Next,
            ShortcutJob::Back => Act::Previous,
            ShortcutJob::Mute => Act::Mute(0.05),
            ShortcutJob::Hears => {
                self.perform(Act::Microphone, None);
                return self.tell(News::Hears);
            }
            ShortcutJob::Shot => Act::Screenshot,
            ShortcutJob::Color => Act::PickColor,
            ShortcutJob::Above => Act::Above(vec![unsafe { GetForegroundWindow() }.0 as isize]),
            ShortcutJob::Awake => {
                self.perform(Act::Awake, None);
                return self.tell(News::Awake);
            }
            ShortcutJob::Power => Act::PowerMenu,
            ShortcutJob::Standby => Act::Standby,
        };
        self.perform(act, None);
    }

    fn wear_if_there(&mut self, id: &str) {
        if !self.editing && store::load_profile(id).is_some() {
            self.wear(id);
        }
    }

    fn scene_now(&self) -> String {
        let on_battery = self.state.scenes.iter().any(|s| s.kind == SceneKind::Battery) && sensors::on_battery();
        let (minute, day) = (win::clock::minute(), win::clock::weekday(win::clock::today()));
        let now = Moment { minute, weekday: day, exe: &self.exe, on_battery, screens: self.many };
        self.state.scenes.iter().find(|s| s.matches(&now)).map(|s| s.profile.clone()).unwrap_or_default()
    }

    fn pick(&mut self) -> Profile {
        self.scene = self.scene_now();
        if self.chosen.as_ref() == Some(&self.scene) {
            return store::load_active();
        }
        self.chosen = None;
        store::load_profile(&self.scene).unwrap_or_else(store::load_active)
    }

    fn count_screens(&mut self) {
        let many = monitor::all().len();
        if many < self.many && power::idle() > Duration::from_secs(60) {
            self.later(Job::Count, 60_000);
            return;
        }
        self.many = many;
        self.check_scenes();
    }

    fn check_scenes(&mut self) {
        if !self.editing && !self.state.scenes.is_empty() && self.scene_now() != self.scene {
            self.close_pad();
            let p = self.pick();
            self.apply(p, false);
        }
    }

    fn apply(&mut self, mut p: Profile, force: bool) {
        if let Some(c) = self.palette.as_ref().filter(|_| p.wallpaper.follow) {
            palettes::apply(&mut p, c);
        }
        self.own = None;
        if let Some((a, b)) = self.tune.filter(|_| p.theme.music) {
            let (t, s) = (&mut p.theme, &mut p.system);
            let own = [(&mut t.accent, a), (&mut t.accent_end, b), (&mut s.active_border, a)];
            self.own = Some(own.map(|(slot, c)| std::mem::replace(slot, c.to_hex())));
        }
        self.profile = p;
        self.close_previews();
        self.apply_system(force);
        let monitors = monitor::all();
        self.screens = shape(&monitors);
        self.corners.set(self.profile.system.screen_corners, self.profile.system.hot_corners, &monitors);
        self.shade.set(self.profile.system.dim, &monitors);
        let mut wanted: Vec<(&Surface, &Monitor)> = Vec::new();
        for s in self.profile.surfaces.iter().filter(|s| s.enabled) {
            let mut on: Vec<&Monitor> = monitors.iter().filter(|m| m.matches(&s.monitor)).collect();
            if on.is_empty() {
                on = monitors.iter().filter(|m| m.primary).collect();
            }
            wanted.extend(on.into_iter().map(|m| (s, m)));
        }
        let name = |s: &Surface, m: &Monitor| format!("{}|{}|{:?}|{}", s.id, m.device, s.kind, s.on_top());
        let follows: Vec<bool> = (0..wanted.len()).map(|i| second_on_edge(&wanted, i)).collect();
        let keep: Vec<String> = wanted.iter().map(|(s, m)| name(s, m)).collect();
        self.panels.retain(|(k, _)| keep.contains(k));
        for turn in [true, false] {
            for (i, (s, m)) in wanted.iter().enumerate().filter(|(i, _)| follows[*i] == turn) {
                match self.panels.iter_mut().find(|p| p.0 == keep[i]) {
                    Some((_, p)) => p.update(s, &self.profile.theme, m, turn),
                    None => {
                        if let Some(p) = Panel::new(s, &self.profile.theme, m, turn) {
                            self.panels.push((keep[i].clone(), p));
                        }
                    }
                }
            }
        }
        if let Some((w, h)) = largest(&monitors) {
            let fills = wallpaper::fills();
            self.panels.iter_mut().for_each(|p| p.1.stand_in(&self.profile.wallpaper, (w as u32, h as u32), fills));
        }
        let leads: Vec<(String, Edge, Rect)> = wanted.iter().filter_map(|(s, m)| Some((m.device.clone(), s.edge, self.panels.iter().find_map(|p| p.1.leads(&m.device, s.edge))?))).collect();
        self.panels.iter_mut().for_each(|p| p.1.follow(&leads));
        self.feeds.allowed.clone_from(&self.state.allowed);
        self.feeds.fonts = (self.profile.theme.font.clone(), self.profile.theme.number_font.clone());
        self.feeds.want(self.profile.surfaces.iter().filter(|s| s.enabled).flat_map(|s| &s.modules));
        if self.popup.as_ref().is_some_and(|p| p.kind == PopKind::Pc) {
            self.feeds.look_at_pc(true);
        }
        if self.profile.glance.place != GlancePlace::Off && self.profile.glance.songs {
            self.feeds.want_media();
        }
        if self.profile.theme.music {
            self.feeds.want_media();
            self.later(Job::Tune, 200);
        }
        let sharp = self.profile.surfaces.iter().any(|s| s.sees_through(&self.profile.theme));
        if !self.wants_glass() {
            self.behind = None;
            self.beside = Vec::new();
            self.sharp = None;
        } else if self.sharp != Some(sharp) {
            self.sharp = Some(sharp);
            self.later(Job::Glass, 0);
        }
        let dims = |s: &Surface| s.modules.iter().any(|m| m.enabled && m.kind == "levels" && m.str("show") != "Volume");
        if let Some(screen) = self.panels.iter().map(|p| &p.1).find(|p| dims(&p.surface)).map(|p| p.monitor.handle) {
            self.feeds.read_brightness(screen);
        }
        self.back_panels();
        self.later(Job::Full, 200);
        self.later(Job::Dodge, 400);
    }

    fn dodge(&mut self) {
        if !self.panels.iter().any(|p| p.1.surface.dodge) {
            return;
        }
        let h = unsafe { GetForegroundWindow() };
        let front = if wins::is_app(h) && wins::on_screen(h) { wins::seen_frame(h) } else { None };
        self.panels.iter_mut().for_each(|p| p.1.make_room(front));
        self.later(Job::Dodge, 500);
    }

    fn plain(&self) -> Profile {
        let mut p = self.profile.clone();
        if let Some([a, b, c]) = self.own.clone() {
            (p.theme.accent, p.theme.accent_end, p.system.active_border) = (a, b, c);
        }
        p
    }

    fn playing(&self) -> bool {
        self.feeds.media.as_ref().is_some_and(|t| t.playing)
    }

    fn retune(&mut self) {
        let light = Color::hex(&self.profile.theme.surface).luma() > 0.5;
        let tune = self.feeds.cover.as_ref().filter(|_| self.playing()).and_then(|i| art::accents_of(i, light));
        if std::mem::replace(&mut self.tune, tune) != tune {
            let p = self.plain();
            self.apply(p, false);
        }
    }

    fn apply_system(&mut self, force: bool) {
        let s = self.profile.system.clone();
        let hide = s.hide_taskbar && self.profile.replaces_taskbar();
        if hide && (force || !self.taskbar_hidden) {
            self.taskbar_hidden |= taskbar::hide();
        } else if !hide && std::mem::take(&mut self.taskbar_hidden) {
            safety::restore_taskbar();
            self.later(Job::Relayout, 400);
        }
        if self.color.replace(s.color_mode) != Some(s.color_mode) {
            match s.color_mode {
                ColorMode::Keep => safety::restore_color(),
                m => safety::set_color(m == ColorMode::Dark),
            }
        }
        let sig = format!("{}{}{}{:?}", s.borders, s.active_border, s.inactive_border, s.corners);
        if force || sig != self.border_sig {
            if self.borders_on {
                borders::reset_all();
            }
            self.borders_on = borders::wanted(&s);
            if self.borders_on {
                borders::paint_all(&s);
            }
            self.border_sig = sig;
        }
        if s.hide_icons != self.icons_hidden || (force && s.hide_icons) {
            self.icons_hidden = s.hide_icons;
            safety::hide_icons(s.hide_icons);
        }
        if s.tiling.shortcuts != self.tile_keys || (self.tile_retry && !self.editing) {
            self.tile_retry = false;
            self.tile_keys = s.tiling.shortcuts;
            for (id, keys) in TILE_KEYS {
                if !s.tiling.shortcuts {
                    hotkey::release(self.msg, id);
                } else if !hotkey::bind(self.msg, id, keys) {
                    self.tile_retry |= !hotkey::types_a_letter(keys);
                    log("shell", format!("{keys} is not available as a shortcut"));
                }
            }
        }
        if s.tiling.auto {
            self.later(Job::Tile, 250);
        } else {
            self.tiler.forget();
        }
        let watch = self.profile.launcher.enabled && self.profile.launcher.clips;
        if watch != self.watching {
            self.watching = watch;
            clipboard::watch(self.msg, watch);
            if !watch {
                self.feeds.clips = Vec::new();
            }
        }
        let want = if self.profile.launcher.enabled { self.profile.launcher.hotkey.clone() } else { String::new() };
        if want != self.hotkey || (self.key_missed && !self.editing) {
            hotkey::release(self.msg, LAUNCHER_KEY);
            let bound = want.is_empty() || hotkey::bind(self.msg, LAUNCHER_KEY, &want);
            if !bound {
                let spare = hotkey::bind(self.msg, LAUNCHER_KEY, SPARE_KEYS);
                if want != self.hotkey {
                    log("shell", format!("{want} is not available as a shortcut{}", if spare { format!(", using {SPARE_KEYS}") } else { String::new() }));
                }
            }
            self.key_missed = !bound;
            self.hotkey = want;
        }
        self.hold_volume_keys();
        self.later(Job::Wallpaper, if force { 50 } else { 600 });
    }

    fn hold_volume_keys(&mut self) {
        let g = &self.profile.glance;
        let want = g.place != GlancePlace::Off && g.volume && !self.filled;
        if want == self.volume_keys {
            return;
        }
        let held = hotkey::hold_volume(self.msg, want);
        self.volume_keys = want && held;
        if !held {
            log("shell", "the volume keys are used by another app");
        }
    }

    fn turn_volume(&mut self, id: i32) {
        let v = audio::volume();
        let up = id == hotkey::VOLUME_KEYS[2].0;
        if id == hotkey::VOLUME_KEYS[0].0 {
            audio::set_mute(!v.muted);
        } else {
            let step = (v.level * 50.0).round() + if up { 1.0 } else { -1.0 };
            audio::set_volume(step / 50.0);
            if up && v.muted {
                audio::set_mute(false);
            }
        }
        let changed = self.feeds.read_volume();
        self.touch(changed);
        self.tell(News::Volume);
    }

    fn tell(&mut self, news: News) {
        let place = match self.profile.glance.place {
            GlancePlace::Off if matches!(news, News::Timer | News::Plan | News::Soon | News::Hidden) => GlancePlace::Top,
            place => place,
        };
        let urgent = matches!(news, News::Timer | News::Plan | News::Soon);
        if self.glance.as_ref().is_some_and(|g| g.stays_over(news)) {
            if matches!(news, News::Low | News::Timer | News::Soon) && !self.late.contains(&news) {
                self.late.push(news);
            }
            return;
        }
        if news != News::Soon && self.glance.as_ref().is_some_and(Glance::reminds) {
            self.soon.insert(0, self.feeds.due.clone());
        } else if news == News::Soon && !self.soon.is_empty() {
            self.feeds.due = self.soon.remove(0);
        }
        if !self.soon.is_empty() && !self.late.contains(&News::Soon) {
            self.late.push(News::Soon);
        }
        let (x, y) = window::cursor_pos();
        let Some(m) = monitor::at(x, y).filter(|_| place != GlancePlace::Off && (urgent || !self.filled)) else { return };
        match self.glance.as_mut().filter(|g| g.fits(&m)) {
            Some(g) => g.tell(news),
            None => self.glance = Glance::open(news, &self.profile.theme, &m, place),
        }
    }

    fn remind(&mut self, due: feeds::Due) {
        self.soon.push(due);
        if !self.glance.as_ref().is_some_and(Glance::reminds) {
            self.tell(News::Soon);
        } else if !self.late.contains(&News::Soon) {
            self.late.push(News::Soon);
        }
    }

    fn check_song(&mut self) {
        let Some(t) = self.feeds.media.as_ref().filter(|t| t.playing && !t.title.is_empty()) else { return };
        let name = format!("{}\n{}", t.title, t.artist);
        if name != self.song {
            self.song = name;
            if self.profile.glance.songs && self.born.elapsed() > Duration::from_secs(8) {
                self.tell(News::Song);
            }
        }
    }

    fn check_timers(&mut self) {
        let part = |id: &String| self.profile.surfaces.iter().flat_map(|s| &s.modules).find(|m| m.id == *id);
        let rung = std::mem::take(&mut self.feeds.rung);
        for id in &rung {
            let rest = part(id).map_or(0.0, |m| m.num("rest"));
            if rest >= 1.0 && self.feeds.timers.get(id) == Some(&feeds::Timer::Done) {
                self.feeds.timers.insert(id.clone(), feeds::Timer::Rest(Instant::now() + Duration::from_secs_f32(rest * 60.0)));
            }
        }
        let shows = self.profile.glance.place != GlancePlace::Off && self.profile.glance.timers;
        let (own, parts): (Vec<String>, Vec<String>) = rung.into_iter().partition(|r| r.starts_with(feeds::OWN_TIMER));
        let mut said: Vec<String> = own.iter().filter_map(|o| o.strip_prefix(feeds::OWN_TIMER)).map(|o| o.replace('\u{200B}', "")).filter(|o| !o.is_empty()).collect();
        let last = parts.iter().rfind(|id| shows && part(id).is_some());
        match last.and_then(|id| self.feeds.timers.get(id)) {
            Some(feeds::Timer::Rest(_)) => said.push(tr("Take a break").into()),
            Some(feeds::Timer::Idle) => said.push(tr("Break is over").into()),
            _ => {}
        }
        if last.is_some() || !own.is_empty() {
            if self.late.contains(&News::Timer) && !self.feeds.rang.is_empty() {
                said.insert(0, std::mem::take(&mut self.feeds.rang));
            }
            self.feeds.rang = said.join(", ");
            self.feeds.naps = !own.is_empty();
            self.tell(News::Timer);
        }
        if !own.is_empty() {
            self.feeds.timers.retain(|k, t| !k.starts_with(feeds::OWN_TIMER) || !matches!(t, feeds::Timer::Done));
            self.feeds.save_timers();
        }
    }

    fn check_agenda(&mut self) {
        let now = agenda::now();
        let parts = self.profile.surfaces.iter().filter(|s| s.enabled).flat_map(|s| &s.modules).filter(|m| m.enabled && m.kind == "agenda");
        let mut due: Vec<agenda::Event> = Vec::new();
        for (links, lead) in parts.filter_map(|m| Some((agenda::links(m), agenda::lead(m)?))) {
            let events = links.iter().filter_map(|l| self.feeds.agendas.get(l)).flat_map(|a| &a.events);
            due.extend(events.filter(|e| !e.whole && (e.start - lead..=e.start + 5).contains(&now) && !self.told.contains(&(e.start, e.name.clone()))).cloned());
        }
        self.told.retain(|t| t.0 + 5 >= now);
        for e in due {
            if self.told.insert((e.start, e.name.clone())) {
                let wait = agenda::wait(e.start - now);
                self.remind((e.title().to_string(), if e.place.is_empty() { wait } else { format!("{wait} \u{B7} {}", e.place) }, "\u{E787}"));
            }
        }
    }

    fn check_charge(&mut self) {
        if self.feeds.battery.is_none() && self.plugged.is_none() {
            return;
        }
        let changed = self.feeds.read_battery();
        self.touch(changed);
        let Some(b) = self.feeds.battery else { return };
        let step = low_step(b.level, b.charging);
        if step > std::mem::replace(&mut self.low, step) && self.profile.glance.battery {
            self.tell(News::Low);
        }
    }

    fn check_power(&mut self) {
        let changed = self.feeds.read_battery();
        self.touch(changed);
        let plugged = self.feeds.battery.map(|b| b.charging);
        if plugged != self.plugged {
            self.plugged = plugged;
            if self.profile.glance.charging && plugged.is_some() {
                self.tell(News::Power);
            }
        }
        self.check_charge();
        self.check_saving();
    }

    fn rests(&self) -> bool {
        self.state.save_battery && sensors::saving() || self.state.like_windows && !win::animates()
    }

    fn check_saving(&mut self) {
        if view::set_calm(self.rests()) {
            let p = self.plain();
            self.apply(p, false);
        }
    }

    fn apply_wallpaper(&mut self) {
        let w = self.profile.wallpaper.clone();
        if self.paper.as_ref() == Some(&w) {
            return;
        }
        self.paper = Some(w.clone());
        self.jobs.remove(&Job::NextPaper);
        let post = self.feeds.post();
        self.fresh &= !PAPER_DONE.load(Relaxed);
        if self.kept.as_ref() != Some(&w) {
            self.fresh = true;
            self.seen = Default::default();
            wallpaper::forget_picked();
            if let Err(e) = store::write_json(&wallpaper::worn_file(), &w) {
                log("wallpaper", e);
            }
            self.kept = Some(w.clone());
        }
        PAPER_DONE.store(false, Relaxed);
        if w.mode == PaperMode::Folder || (w.mode == PaperMode::Art && w.daylight) {
            self.later(Job::NextPaper, art::next_turn(&w).as_millis() as u64 + 20);
        }
        let Some((width, height)) = largest(&monitor::all()) else { return };
        let turn = PAPER.fetch_add(1, Relaxed) + 1;
        let (fresh, seen) = (self.fresh, self.seen.clone());
        win::thread("wallpaper", move || {
            let still = || !STOPPED.load(Relaxed) && PAPER.load(Relaxed) == turn;
            let file = art::file_for(&w, width as u32, height as u32);
            let mut set = false;
            if w.mode == PaperMode::Keep {
                safety::restore_wallpaper(&still);
            } else if let Some(f) = &file {
                set = wallpaper::apply(f, fresh, &seen, &still).unwrap_or_else(|e| {
                    log("wallpaper", e);
                    false
                });
            }
            if still() {
                PAPER_DONE.store(true, Relaxed);
                post.send(Msg::Painted);
            }
            if w.follow
                && let Some(img) = file.filter(|_| set).or_else(wallpaper::current).and_then(|f| Image::load(&f, 320))
                && still()
            {
                post.send(Msg::Colors(art::palette_of(&img)));
            }
        });
    }

    fn wants_glass(&self) -> bool {
        self.profile.surfaces.iter().any(|s| s.enabled && s.is_clear() || s.sees_through(&self.profile.theme))
    }

    fn look_behind(&mut self) {
        if !self.wants_glass() {
            return;
        }
        let size = if self.profile.surfaces.iter().any(|s| s.sees_through(&self.profile.theme)) { 1280 } else { 160 };
        let post = self.feeds.post();
        win::thread("glass", move || {
            let first = wallpaper::shown();
            let others = if first.is_some() { wallpaper::others(first.as_deref()) } else { Vec::new() };
            let others = others.into_iter().filter_map(|(at, f)| Some((at, Image::load(&f, size)?))).collect();
            post.send(Msg::Behind(first.and_then(|f| Image::load(&f, size)).unwrap_or_else(wallpaper::backdrop), others));
        });
    }

    fn back_panels(&mut self) {
        for (_, p) in &mut self.panels {
            let at = (p.monitor.bounds.left, p.monitor.bounds.top);
            let own = self.beside.iter().find(|b| b.0 == at).map(|b| &b.1);
            p.back_with(own.or(self.behind.as_ref()));
        }
    }

    fn dropped(&mut self, h: isize, mut files: Vec<String>, x: i32, y: i32) {
        files.retain(|f| std::path::Path::new(f).file_name().is_some());
        let act = self.panel(h).and_then(|p| p.hit(x, y)).map(|t| t.act.clone());
        if files.is_empty() {
            return;
        }
        self.later(Job::Settle, 8000);
        match act {
            Some(Act::App { id, .. }) => {
                let target = self.feeds.apps.iter().find(|a| a.id == id).map(|a| a.target.clone()).unwrap_or_default();
                win::thread("open with", move || apps::open_with(&id, &target, &files));
            }
            Some(Act::Bin) => self.feeds.throw_away(files),
            Some(Act::Files(dir)) if !dir.is_empty() => win::thread("copy", move || files::copy_into(&files, &dir)),
            _ => {}
        }
    }

    fn panel(&mut self, h: isize) -> Option<&mut Panel> {
        self.panels.iter_mut().map(|p| &mut p.1).find(|p| p.hwnd.0 as isize == h)
    }

    fn doze(&mut self, asked: bool) {
        if self.standby.is_some() || self.dozing.is_some() {
            return;
        }
        self.dozing = Some(asked);
        let size = monitor::all().iter().find(|m| m.primary).map_or((1920, 1080), |m| m.size());
        let post = self.feeds.post();
        win::thread("standby", move || {
            let picture = wallpaper::shown().and_then(|f| Image::load_to_cover(&f, (size.0 as u32, size.1 as u32)));
            post.send(Msg::Wall(picture.or_else(|| Some(wallpaper::backdrop()))));
        });
    }

    fn keep_new(&mut self) {
        self.later(Job::Update, 10 * 60_000);
        if !self.state.updates || !update::possible() {
            return;
        }
        update::clear_old();
        if update::due() {
            self.feeds.look_for_update(false);
            return;
        }
        let h = unsafe { GetForegroundWindow() };
        let free = !self.editing && !self.filled && !self.playing() && !self.feeds.awake && !self.feeds.timing() && self.feeds.plan.is_none() && !power::screen_in_use();
        let covered = wins::is_app(h) && monitor::all().iter().any(|m| wins::covers(h, &m.bounds));
        if free && !covered && power::idle() > Duration::from_secs(600) && window::find("LuxuryStudio").is_none() {
            update::start(false, true, false);
        }
    }

    fn doze_if_idle(&mut self) {
        if !self.idle_enough() {
            self.dozed = false;
            return;
        }
        if self.dozed || self.editing {
            return;
        }
        let busy = if self.feeds.awake { self.playing() } else { power::screen_in_use() };
        let h = unsafe { GetForegroundWindow() };
        let covered = wins::is_app(h) && monitor::all().iter().any(|m| wins::covers(h, &m.bounds));
        if !busy && !covered {
            self.dozed = true;
            self.doze(false);
        }
    }

    fn idle_enough(&self) -> bool {
        let after = self.state.standby.after;
        after > 0 && power::idle() >= Duration::from_secs(after as u64 * 60)
    }

    fn handle(&mut self, e: Event) {
        if let Some(s) = &mut self.standby {
            match e {
                Event::Key(h, ..) | Event::Down(h, ..) if s.hwnd.0 as isize == h => return s.leave(),
                Event::Move(h, ..) | Event::Up(h, ..) | Event::Char(h, _) if s.hwnd.0 as isize == h => return,
                _ => {}
            }
        }
        if let Some(p) = &mut self.pad
            && let Event::Move(h, ..) | Event::Leave(h) | Event::Down(h, ..) | Event::Up(h, ..) | Event::Double(h, ..) | Event::Wheel(h, _) | Event::Key(h, ..) | Event::Char(h, _) | Event::Active(h, _) | Event::Close(h) = e
            && p.hwnd.0 as isize == h
        {
            if !p.handle(&e) {
                self.close_pad();
            } else if p.changed() && !self.jobs.contains_key(&Job::Note) {
                self.later(Job::Note, 2000);
            }
            return;
        }
        match e {
            Event::Move(h, x, y) => self.moved(h, x, y),
            Event::Leave(h) => {
                self.point_at(None);
                if let Some(g) = self.glance.as_mut().filter(|g| g.hwnd.0 as isize == h) {
                    g.point(None);
                }
                if self.corners.owns(h) {
                    self.cornered = self.corners.touched();
                    self.jobs.remove(&Job::Corner);
                }
                if let Some(p) = self.panel(h) {
                    p.pointer(None);
                    self.hover = None;
                    self.jobs.remove(&Job::PreviewOpen);
                }
                if let Some(p) = self.popup.as_mut().filter(|p| p.hwnd.0 as isize == h) {
                    p.dirty |= p.anim.hover(None);
                }
                if self.previews.is_some() {
                    self.later(Job::PreviewClose, 240);
                }
            }
            Event::Down(h, b, x, y) => self.pressed(h, b, x, y),
            Event::Up(h, b, x, y) => self.released(h, b, x, y),
            Event::Wheel(h, d) => self.wheel(h, d),
            Event::Key(h, vk, mods) => self.key(h, vk, mods),
            Event::Char(h, c) => {
                if let Some(l) = self.launcher.as_mut().filter(|l| l.owns(h)) {
                    l.typed(c, &self.feeds);
                    self.look_for_files();
                }
            }
            Event::Active(h, false) => {
                if self.launcher.as_ref().is_some_and(|l| l.hwnd.0 as isize == h) {
                    self.close_launcher();
                }
                if self.popup.as_ref().is_some_and(|p| p.hwnd.0 as isize == h) {
                    self.close_popup();
                }
            }
            Event::Paint(h) => {
                if let Some(p) = self.previews.as_ref().filter(|p| p.hwnd.0 as isize == h) {
                    p.paint();
                }
            }
            Event::Drop(h, files, (x, y)) => self.dropped(h, files, x, y),
            Event::Hotkey(id) => self.shortcut(id),
            Event::Command(verb, body) => self.command(verb, &body),
            Event::Window(c, h) => self.window_changed(c, h),
            Event::Dpi(_) if shape(&monitor::all()) == self.screens => {}
            Event::Display | Event::Dpi(_) | Event::Resume => {
                if self.feeds.plan.is_some_and(|p| p.1 <= Instant::now()) {
                    self.feeds.plan = None;
                }
                self.paper = None;
                self.later(Job::Relayout, 500);
            }
            Event::Power => self.check_power(),
            Event::WorkArea => self.later(Job::Relayout, 700),
            Event::Paper => self.later(Job::Glass, 700),
            Event::Motion => self.check_saving(),
            Event::Copied => {
                self.clip_tries = 0;
                self.later(Job::Clip, 80);
            }
            Event::Clock => {
                self.paper = None;
                self.later(Job::Wallpaper, 500);
            }
            Event::TaskbarCreated => {
                log("shell", "Explorer restarted, applying the setup again");
                self.icons_hidden = false;
                self.panels.iter_mut().for_each(|p| p.1.forget_appbar());
                self.later(Job::Relayout, 900);
            }
            _ => {}
        }
    }

    fn command(&mut self, verb: Verb, body: &str) {
        match verb {
            Verb::Apply => match serde_json::from_str::<Profile>(body) {
                Ok(mut p) => {
                    if store::normalize(&mut p).is_ok() {
                        self.editing = true;
                        self.apply(p, false);
                    }
                }
                Err(e) => log("shell", e),
            },
            Verb::Reload => self.reload(false),
            Verb::Stop => self.stop = true,
            Verb::Seek => {}
            Verb::Standby => {
                let now = store::load_state();
                self.state.standby = now.standby;
                if now.language != self.state.language {
                    self.state.language = now.language;
                    self.speak();
                }
                if body == "show" {
                    self.doze(true);
                }
            }
            Verb::Icons => {
                self.feeds.forget_icons();
                self.touch(crate::feeds::bit::APPS);
            }
        }
    }

    fn corner(&mut self) {
        match self.corners.under_pointer() {
            HotCorner::Nothing => {}
            HotCorner::Launcher => self.toggle_launcher(false),
            HotCorner::Desktop => self.perform(Act::ShowDesktop, None),
            HotCorner::Quick => self.perform(Act::Quick, None),
            HotCorner::Tile => self.perform(Act::Tile, None),
            HotCorner::Paper => self.perform(Act::NextPaper, None),
            HotCorner::Shot => self.perform(Act::Screenshot, None),
            HotCorner::Standby => self.perform(Act::Standby, None),
            HotCorner::Lock => power::Power::Lock.run(),
        }
    }

    fn moved(&mut self, h: isize, x: i32, y: i32) {
        if self.corners.owns(h) {
            if !std::mem::replace(&mut self.cornered, true) {
                self.later(Job::Corner, 130);
            }
            return;
        }
        if self.cornered {
            self.cornered = self.corners.touched();
        }
        if let Some(g) = self.glance.as_mut().filter(|g| g.hwnd.0 as isize == h) {
            return g.point(Some((x, y)));
        }
        if let Some(p) = self.popup.as_mut().filter(|p| p.hwnd.0 as isize == h) {
            if let Some((what, r)) = p.dragging {
                let v = p.ratio(r, x);
                self.slide(what, v);
            } else {
                let over = p.hit(x, y).cloned();
                p.dirty |= p.anim.hover(over.as_ref().map(|h| h.key));
                let from = over.map(|t| (p.screen(t.rect), t)).filter(|_| p.kind == PopKind::Quick);
                let from = from.filter(|(_, t)| !self.hint(&t.act).is_empty());
                self.hover_over(h, from.map(|(r, t)| (t, r)));
            }
            return;
        }
        if let Some((_, what, r)) = self.sliding.filter(|s| s.0 == h) {
            let Some(v) = self.panel(h).map(|p| p.local(x, y).0).map(|x| (x - r.x) / r.w.max(1.0)) else { return };
            self.slide(what, v.clamp(0.0, 1.0));
            return;
        }
        if let Some(l) = self.launcher.as_mut().filter(|l| l.hwnd.0 as isize == h) {
            l.hover(x, y);
            return;
        }
        if self.previews.as_ref().is_some_and(|p| p.hwnd.0 as isize == h) {
            self.jobs.remove(&Job::PreviewClose);
            return;
        }
        if self.carry_on(h) || self.drag_icon(h, x, y) {
            return;
        }
        let over = self.widget_at(h, x, y);
        self.point_at(over);
        let Some(p) = self.panel(h) else { return };
        p.pointer(Some((x, y)));
        let bar = p.surface.is_edge();
        let over = p.hit(x, y).filter(|t| matches!(t.act, Act::App { .. }) || (bar && has_hint(&t.act))).cloned();
        let over = over.map(|t| (p.screen(t.rect), t)).map(|(r, t)| (t, r));
        self.hover_over(h, over);
    }

    fn hover_over(&mut self, h: isize, over: Option<(Hit, RECT)>) {
        let old = self.hover.as_ref().map(|h| h.key);
        match over {
            Some((t, from)) => {
                if old != Some(t.key) {
                    let open = self.previews.is_some();
                    self.jobs.remove(&Job::PreviewClose);
                    self.later(Job::PreviewOpen, if open { 90 } else { 420 });
                }
                self.hover = Some(Hover { key: t.key, act: t.act, from, panel: h });
            }
            _ => {
                self.hover = None;
                self.jobs.remove(&Job::PreviewOpen);
                if self.previews.is_some() && !self.jobs.contains_key(&Job::PreviewClose) {
                    self.later(Job::PreviewClose, 240);
                }
            }
        }
    }

    fn open_preview(&mut self) {
        let Some(h) = &self.hover else { return };
        let popup = self.popup.as_ref().filter(|p| p.hwnd.0 as isize == h.panel);
        if self.popup.is_some() && popup.is_none() || self.previews.as_ref().is_some_and(|p| p.key == h.key) {
            return;
        }
        let hint = self.hint(&h.act);
        if let Some(p) = popup {
            self.previews = Previews::label(h.key, &hint, &p.look, &p.monitor, h.from, Edge::Bottom);
            return;
        }
        let (windows, name) = match &h.act {
            Act::App { windows, name, .. } => (windows.as_slice(), name.as_str()),
            _ => (&[][..], hint.as_str()),
        };
        let Some((_, p)) = self.panels.iter().find(|p| p.1.hwnd.0 as isize == h.panel) else { return };
        let edge = if p.surface.is_edge() { p.surface.edge } else { Edge::Bottom };
        if name.is_empty() {
            return;
        }
        let open = if windows.is_empty() {
            Previews::label(h.key, name, &p.look, &p.monitor, h.from, edge)
        } else {
            Previews::windows(h.key, windows, &p.look, &p.monitor, h.from, edge)
        };
        self.previews = open;
    }

    fn hint(&self, act: &Act) -> String {
        let f = &self.feeds;
        match act {
            Act::Launcher => tr("Search").into(),
            Act::Weather(city, _) => f.weather.get(city).map_or(String::new(), |w| format!("{}, {}", tr(w.text()), w.place)),
            Act::Song => f.media.as_ref().map_or(String::new(), |t| if t.artist.is_empty() { t.title.clone() } else { format!("{}, {}", t.title, t.artist) }),
            Act::Calendar => win::clock::date(&win::clock::now(), "dddd, d MMMM"),
            Act::Group(name, apps) if name.is_empty() => apps.iter().filter_map(|id| f.app(id)).take(3).map(|a| a.name.as_str()).collect::<Vec<_>>().join(", "),
            Act::Group(name, _) => name.clone(),
            Act::Quick => tr("Quick settings").into(),
            Act::PowerMenu => tr("Power").into(),
            Act::Notifications => tr("Notifications").into(),
            Act::Tray => tr("Windows tray").into(),
            Act::Tile => tr("Arrange windows").into(),
            Act::PlayPause => tr("Play or pause").into(),
            Act::Next => tr("Next track").into(),
            Act::Previous => tr("Previous track").into(),
            Act::Mute(_) if f.volume.muted => tr("Muted").into(),
            Act::Mute(_) => format!("{} {:.0}%", tr("Volume"), f.volume.level * 100.0),
            Act::Language => tr("Keyboard language").into(),
            Act::ShowDesktop => tr("Show desktop").into(),
            Act::Awake if f.awake => tr("Staying awake").into(),
            Act::Awake => tr("Sleeps as usual").into(),
            Act::Microphone if self.popup.as_ref().is_some_and(|p| p.links.hears == Some(false)) => tr("Microphone is off").into(),
            Act::Microphone => tr("Microphone is on").into(),
            Act::Screenshot => tr("Screenshot").into(),
            Act::PickColor => tr("Pick a colour").into(),
            Act::Standby => tr("Standby clock").into(),
            Act::Studio => tr("Customize").into(),
            Act::Write(..) => tr("Click to edit").into(),
            Act::Power(power::Power::Lock) => tr("Lock").into(),
            Act::Settings("display") => tr("Display settings").into(),
            Act::Settings("nightlight") => tr("Night light").into(),
            Act::Bin if f.bin == 0 => tr("Recycle bin, empty").into(),
            Act::Bin if f.bin == 1 => tr("Recycle bin, 1 item").into(),
            Act::Bin => fill("Recycle bin, {} items", &[&f.bin.to_string()]),
            Act::Desktop(i) => fill("Desktop {}", &[&(i + 1).to_string()]),
            Act::Pc => tr("How the PC is doing").into(),
            Act::TaskManager => tr("Task Manager").into(),
            Act::Settings("bluetooth") => tr("Bluetooth").into(),
            Act::Settings("privacy-webcam" | "privacy-microphone") => match f.watched.first() {
                Some(u) => fill(if u.camera { "{} uses the camera" } else { "{} uses the microphone" }, &[&u.app]),
                None => tr("Nothing is watching or listening").into(),
            },
            Act::Settings("network") if !f.network.online => tr("Not connected").into(),
            Act::Settings("network") => f.network.name.clone(),
            Act::Settings("powersleep") => match &f.battery {
                Some(b) if b.charging => fill("{}%, plugged in", &[&format!("{:.0}", b.level * 100.0)]),
                Some(Battery { level, minutes: Some(m), .. }) => format!("{:.0}%, {}", level * 100.0, fill("{} h {} min left", &[&(m / 60).to_string(), &(m % 60).to_string()])),
                Some(b) => format!("{:.0}%", b.level * 100.0),
                None => tr("No battery").into(),
            },
            _ => String::new(),
        }
    }

    fn close_previews(&mut self) {
        self.previews = None;
        self.hover = None;
        self.jobs.remove(&Job::PreviewOpen);
        self.jobs.remove(&Job::PreviewClose);
    }

    fn pressed(&mut self, h: isize, b: Button, x: i32, y: i32) {
        if let Some(held) = self.held.take().filter(|d| d.moving) {
            self.pressed = None;
            return self.drop_icon(held);
        }
        if let Some(g) = self.glance.as_ref().filter(|g| g.hwnd.0 as isize == h) {
            self.pressed = g.hit(x, y).map(|t| (h, t.key));
            return;
        }
        if self.launcher.as_ref().is_some_and(|l| l.owns(h) && l.hwnd.0 as isize != h) {
            self.close_launcher();
            return;
        }
        if let Some(l) = self.launcher.as_ref().filter(|l| l.hwnd.0 as isize == h) {
            self.pressed = (b == Button::Left && !l.just_opened()).then_some((h, 0));
            return;
        }
        if let Some(p) = self.popup.as_mut().filter(|p| p.hwnd.0 as isize == h) {
            let hit = p.hit(x, y).cloned();
            self.pressed = hit.as_ref().map(|t| (h, t.key));
            if let Some(Hit { act: Act::Slide(what), rect, .. }) = hit
                && b == Button::Left
            {
                p.dragging = Some((what, rect));
                let v = p.ratio(rect, x);
                unsafe {
                    SetCapture(p.hwnd);
                }
                self.slide(what, v);
            }
            return;
        }
        if self.previews.as_ref().is_some_and(|p| p.hwnd.0 as isize == h) {
            self.pressed = Some((h, 0));
            return;
        }
        self.held_widget = None;
        if self.pick_up(h, b) {
            return;
        }
        if b == Button::Left
            && let Some((id, x, y)) = self.widget_at(h, x, y)
        {
            self.tell_widget(&id, Ask::Press(x, y));
            self.held_widget = Some(id);
        }
        if let Some(p) = self.panel(h) {
            let screen = p.monitor.handle;
            let hit = p.hit(x, y).cloned();
            self.held = match &hit {
                Some(Hit { act: Act::App { id, .. }, module, .. }) if b == Button::Left && !id.is_empty() => {
                    Some(Held { panel: h, part: module.clone(), id: id.clone(), from: (x, y), moving: false, changed: false })
                }
                _ => None,
            };
            let slider = hit.as_ref().filter(|_| b == Button::Left).and_then(|t| if let Act::Slide(what) = t.act { Some((what, t.rect)) } else { None });
            self.pressed = Some((h, hit.map_or(0, |t| t.key)));
            self.close_previews();
            self.close_popup();
            if let Some((what, r)) = slider {
                if what == Slide::Brightness {
                    self.feeds.brightness.0 = screen;
                }
                self.sliding = Some((h, what, r));
                unsafe {
                    SetCapture(crate::win::windows::hwnd(h));
                }
                self.moved(h, x, y);
            }
        }
    }

    fn released(&mut self, h: isize, b: Button, x: i32, y: i32) {
        let pressed = self.pressed.take();
        if self.sliding.take().is_some() {
            window::release_mouse();
            return;
        }
        if let Some(held) = self.held.take().filter(|d| d.moving) {
            self.drop_icon(held);
            return;
        }
        if let Some(g) = self.glance.as_mut().filter(|g| g.hwnd.0 as isize == h) {
            if let Some(act) = g.hit(x, y).filter(|t| pressed == Some((h, t.key))).map(|t| t.act.clone()) {
                g.leave();
                self.perform(act, None);
            }
            return;
        }
        if let Some(c) = self.carried.take() {
            return self.put_down(c);
        }
        if let Some(l) = self.launcher.as_ref().filter(|l| l.hwnd.0 as isize == h) {
            if b != Button::Left || pressed != Some((h, 0)) {
                return;
            }
            match l.click(x, y) {
                Some(pick) => self.choose(pick),
                None if l.leaves(x, y) => self.close_launcher(),
                None => {}
            }
            return;
        }
        if let Some(p) = self.popup.as_mut().filter(|p| p.hwnd.0 as isize == h) {
            if p.dragging.take().is_some() {
                window::release_mouse();
                return;
            }
            let Some(t) = p.hit(x, y).cloned().filter(|t| pressed == Some((h, t.key))) else { return };
            match (b, t.act.clone()) {
                (Button::Left, act) => self.press_in_popup(act),
                (Button::Right, Act::App { id, windows, name }) => self.app_menu(h, &t, id, windows, name),
                (Button::Middle, Act::App { id, .. }) if !id.is_empty() => {
                    self.close_popup();
                    apps::launch(&id);
                }
                _ => {}
            }
            return;
        }
        if let Some(p) = self.previews.as_ref().filter(|p| p.hwnd.0 as isize == h) {
            let hit = p.click(x, y);
            self.close_previews();
            if let Some((w, close)) = hit {
                if close || b == Button::Middle { wins::close(wins::hwnd(w)) } else { wins::activate(wins::hwnd(w)) }
            }
            return;
        }
        if let Some(held) = self.held_widget.take().filter(|_| b == Button::Left)
            && let Some((id, x, y)) = self.widget_at(h, x, y)
            && id == held
        {
            self.tell_widget(&id, Ask::Click(x, y));
            return;
        }
        let Some(p) = self.panel(h) else { return };
        let hit = p.hit(x, y).cloned();
        let same = pressed == Some((h, hit.as_ref().map_or(0, |t| t.key)));
        match (b, hit) {
            (Button::Left, Some(t)) if same => self.perform(t.act.clone(), Some((h, t))),
            (Button::Right, Some(t)) if same && t.alt != Act::None => match t.alt.clone() {
                Act::App { id, windows, name } => self.app_menu(h, &t, id, windows, name),
                alt => self.perform(alt, Some((h, t))),
            },
            (Button::Right, _) => self.panel_menu(Some((h, x, y))),
            (Button::Middle, Some(t)) => {
                if let Act::App { id, .. } = t.act
                    && !id.is_empty()
                {
                    apps::launch(&id);
                }
            }
            _ => {}
        }
    }

    fn press_in_popup(&mut self, act: Act) {
        self.close_previews();
        let stays = matches!(act, Act::Month(_) | Act::Today | Act::Mute(_) | Act::Theme | Act::Slide(_) | Act::PlayPause | Act::Next | Act::Previous | Act::Awake | Act::Microphone | Act::Outputs | Act::Output(_));
        if !stays {
            self.close_popup();
        }
        self.perform(act, None);
    }

    fn key_in_popup(&mut self, vk: u16) {
        let Some(p) = &mut self.popup else { return };
        let (dx, dy) = match VIRTUAL_KEY(vk) {
            VK_LEFT => (-1.0, 0.0),
            VK_RIGHT => (1.0, 0.0),
            VK_UP => (0.0, -1.0),
            VK_DOWN => (0.0, 1.0),
            VK_HOME if p.kind == PopKind::Calendar => return p.today(),
            VK_RETURN | VK_SPACE => {
                if let Some(act) = p.chosen().map(|t| t.act.clone()).filter(|a| !matches!(a, Act::Slide(_))) {
                    self.press_in_popup(act);
                }
                return;
            }
            _ => return,
        };
        if p.kind == PopKind::Calendar {
            return p.turn(if dx + dy > 0.0 { 1 } else { -1 });
        }
        match p.chosen().map(|t| t.act.clone()) {
            Some(Act::Slide(what)) if dx != 0.0 => self.slide_by(what, dx * 0.05),
            _ => p.walk(dx, dy),
        }
    }

    fn slide_by(&mut self, what: Slide, by: f32) {
        match what {
            Slide::Volume => self.nudge(by),
            Slide::Song => self.slide(what, self.feeds.media.as_ref().map_or(0.0, |t| t.progress()) + by),
            Slide::Brightness => self.slide(what, self.feeds.brightness.1.unwrap_or(1.0) + by),
            Slide::App(i) => self.slide(what, self.feeds.mixer.get(i).map_or(1.0, |s| s.level) + by),
        }
    }

    fn wheel(&mut self, h: isize, d: f32) {
        if let Some(l) = self.launcher.as_mut().filter(|l| l.owns(h)) {
            if let Some(up) = notch(&mut self.turned, d) {
                l.wheel(if up { 1.0 } else { -1.0 });
            }
            return;
        }
        if self.popup.as_ref().is_some_and(|p| p.hwnd.0 as isize == h && p.kind == PopKind::Quick) {
            let over = self.popup.as_ref().and_then(|p| p.hits.iter().find(|t| Some(t.key) == p.anim.hovered)).map(|t| t.act.clone());
            self.slide_by(if let Some(Act::Slide(what)) = over { what } else { Slide::Volume }, d * 0.05);
            return;
        }
        if let Some(p) = self.popup.as_mut().filter(|p| p.hwnd.0 as isize == h && p.kind == PopKind::Calendar) {
            if let Some(up) = notch(&mut self.turned, d) {
                p.turn(if up { -1 } else { 1 });
            }
            return;
        }
        if let Some(id) = self.pointing.clone().filter(|id| self.feeds.widgets.get(id).is_some_and(|r| r.info.wheel)) {
            self.tell_widget(&id, Ask::Wheel(d));
            return;
        }
        let Some(p) = self.panel(h) else { return };
        match p.anim.hovered.and_then(|k| p.hits.iter().find(|t| t.key == k)).map(|t| t.act.clone()) {
            Some(Act::Mute(s)) => {
                self.nudge(d * s);
                if self.previews.take().is_some() {
                    self.open_preview();
                }
            }
            Some(Act::Slide(what)) => self.slide_by(what, d * 0.05),
            Some(Act::App { windows, .. }) if !windows.is_empty() => {
                let Some(up) = notch(&mut self.turned, d) else { return };
                let n = windows.len();
                let next = match windows.iter().position(|w| *w == self.feeds.active) {
                    Some(i) => (i + if up { n - 1 } else { 1 }) % n,
                    None => 0,
                };
                wins::activate(wins::hwnd(windows[next]));
            }
            Some(Act::Desktop(_)) => {
                let Some(up) = notch(&mut self.turned, d) else { return };
                let (count, now) = desktops::read();
                desktops::go(if up { now.saturating_sub(1) } else { (now + 1).min(count - 1) });
            }
            _ => {}
        }
    }

    fn key(&mut self, h: isize, vk: u16, mods: Mods) {
        let escape = vk == VK_ESCAPE.0;
        if let Some(l) = self.launcher.as_mut().filter(|l| l.owns(h)) {
            if escape {
                self.close_launcher();
            } else if let Some(pick) = l.key(vk, mods, &self.feeds) {
                if mods.ctrl && vk == VK_RETURN.0 { self.choose_other(pick) } else { self.choose(pick) }
            } else {
                self.look_for_files();
            }
        } else if self.popup.as_ref().is_some_and(|p| p.hwnd.0 as isize == h) {
            if escape { self.close_popup() } else { self.key_in_popup(vk) }
        }
    }

    fn slide(&mut self, what: Slide, v: f32) {
        match what {
            Slide::Volume => self.set_volume(v),
            Slide::Song => {
                self.feeds.seek(v);
                self.later(Job::Seek, 150);
                self.touch(bit::TRACK);
            }
            Slide::Brightness => {
                let v = v.clamp(0.05, 1.0);
                self.feeds.brightness.1 = Some(v);
                win::brightness::set(self.feeds.brightness.0, v);
                self.touch(bit::VOLUME);
            }
            Slide::App(i) => {
                if let Some(s) = self.feeds.mixer.get_mut(i) {
                    s.set(v);
                }
                self.touch(bit::VOLUME);
            }
        }
    }

    fn nudge(&mut self, by: f32) {
        self.feeds.read_volume();
        let v = (self.feeds.volume.level + by).clamp(0.0, 1.0);
        if by > 0.0 || !self.feeds.volume.muted {
            self.set_volume(v);
            return;
        }
        self.feeds.volume.level = v;
        audio::set_volume(v);
        self.touch(bit::VOLUME);
    }

    fn set_volume(&mut self, v: f32) {
        let v = v.clamp(0.0, 1.0);
        self.feeds.volume.level = v;
        audio::set_volume(v);
        if self.feeds.volume.muted && v > 0.0 {
            self.feeds.volume.muted = false;
            audio::set_mute(false);
        }
        self.touch(bit::VOLUME);
    }

    fn touch(&mut self, bits: u32) {
        for (_, p) in self.panels.iter_mut().filter(|p| p.1.needs & bits != 0) {
            p.dirty = true;
        }
        if let Some(p) = &mut self.popup {
            p.dirty |= match p.kind {
                PopKind::Quick => bits & (bit::VOLUME | bit::APPS | bit::MEDIA) != 0,
                PopKind::Files(..) => bits & bit::ICONS != 0,
                PopKind::Group(..) => bits & (bit::APPS | bit::WINDOWS | bit::ICONS) != 0,
                PopKind::Calendar => bits & bit::CLOCK != 0,
                PopKind::Song => bits & (bit::MEDIA | bit::TRACK) != 0,
                PopKind::Weather(..) => bits & bit::WEATHER != 0,
                PopKind::Pc => bits & (bit::CPU | bit::MEMORY | bit::BUSY) != 0,
                _ => false,
            };
        }
        if let Some(g) = &mut self.glance {
            g.dirty |= bits & (bit::VOLUME | bit::MEDIA | bit::BATTERY) != 0;
        }
        if let Some(s) = &mut self.standby {
            s.dirty |= bits & (bit::CLOCK | bit::MEDIA | bit::TRACK | bit::WEATHER) != 0;
        }
        if bits & (bit::APPS | bit::WINDOWS) != 0
            && let Some(l) = &mut self.launcher
        {
            l.dirty = true;
        }
    }

    fn perform(&mut self, act: Act, from: Option<(isize, Hit)>) {
        match act {
            Act::None | Act::Slide(_) => {}
            Act::App { id, windows, .. } => {
                let at = windows.iter().position(|w| *w == self.feeds.active);
                match (windows.len(), at) {
                    (0, _) if !id.is_empty() => {
                        if let Some((h, t)) = &from
                            && let Some(p) = self.panel(*h)
                        {
                            p.anim.hop(t.key);
                            p.dirty = true;
                        }
                        apps::launch(&id);
                    }
                    (0, _) => {}
                    (1, Some(_)) => wins::minimize(wins::hwnd(windows[0])),
                    (n, at) => wins::activate(wins::hwnd(windows[at.map_or(0, |i| (i + 1) % n)])),
                }
            }
            Act::Focus(w) => wins::activate(wins::hwnd(w)),
            Act::Launch(id) => apps::launch(&id),
            Act::Day(day) => {
                self.toggle_launcher(false);
                if let Some(l) = &mut self.launcher {
                    l.ask_day(day, &self.feeds);
                }
            }
            Act::Carry(h) => self.loose = Some(h),
            Act::Hide(h) => self.hide_widget(h),
            Act::Float(h) => {
                let id = self.panel(h).map(|p| p.surface.id.clone()).filter(|_| !self.editing);
                if let Some(s) = self.profile.surfaces.iter_mut().find(|s| id.as_ref() == Some(&s.id)) {
                    s.above = !s.above;
                    self.keep_part();
                }
            }
            Act::Unhide if self.editing => self.tell(News::Busy),
            Act::Unhide => {
                if let Some(s) = self.profile.surfaces.iter_mut().find(|s| s.id == self.hidden) {
                    s.enabled = true;
                    self.keep_part();
                }
            }
            Act::Snooze => {
                let name = std::mem::take(&mut self.feeds.rang);
                self.feeds.start_timer(300, &name);
                self.feeds.save_timers();
                self.touch(bit::TIMER);
            }
            Act::CancelPlan => self.cancel_plan(),
            Act::Write(h, id) => match from {
                Some((h, t)) => self.write_on(h, &t.module),
                None => self.write_on(h, &id),
            },
            Act::Above(mut list) => {
                if list.is_empty() {
                    list.extend([self.under, self.feeds.active].into_iter().find(|w| wins::is_app(wins::hwnd(*w))));
                }
                let done = win::tiler::keep_above(&list);
                self.tell(match done {
                    Some(true) => News::Above,
                    Some(false) => News::Below,
                    None => News::Stuck,
                });
                self.list_changed();
            }
            Act::CloseAll(list) => list.iter().for_each(|w| wins::close(wins::hwnd(*w))),
            Act::Pin(id, part, on) => self.pin(&id, &part, on),
            Act::Launcher => {
                let part = from.as_ref().map(|f| f.1.module.as_str());
                let full = part.is_some_and(|id| self.profile.surfaces.iter().flat_map(|s| &s.modules).any(|m| m.id == id && m.str("opens") != "Launcher"));
                self.toggle_launcher(full);
            }
            Act::Calendar => self.toggle_popup(PopKind::Calendar, from),
            Act::Weather(city, f) => self.toggle_popup(PopKind::Weather(city, f), from),
            Act::Song => self.toggle_popup(PopKind::Song, from),
            Act::Pc => self.toggle_popup(PopKind::Pc, from),
            Act::Quick => {
                self.feeds.read_volume();
                self.toggle_popup(PopKind::Quick, from);
            }
            Act::PowerMenu => self.toggle_popup(PopKind::Power, from),
            Act::Month(by) => {
                let part = from.as_ref().map(|f| f.1.module.clone()).unwrap_or_default();
                match (&mut self.popup, from) {
                    (_, Some((h, _))) if !part.is_empty() => {
                        *self.feeds.months.entry(part).or_default() += by;
                        if let Some(p) = self.panel(h) {
                            p.dirty = true;
                        }
                    }
                    (Some(p), _) => p.turn(by),
                    _ => {}
                }
            }
            Act::Today => match (&mut self.popup, from) {
                (_, Some((h, t))) if !t.module.is_empty() => {
                    self.feeds.months.remove(&t.module);
                    if let Some(p) = self.panel(h) {
                        p.dirty = true;
                    }
                }
                (Some(p), _) => p.today(),
                _ => {}
            },
            Act::Power(p) => p.run(),
            Act::Notifications => power::win_key(b'N'),
            Act::Tray => self.peek(),
            Act::Tile => self.tiler.arrange(&self.profile.system.tiling),
            Act::PutBack => self.tiler.put_back(),
            Act::PlayPause => self.feeds.control(Control::Toggle),
            Act::Next => self.feeds.control(Control::Next),
            Act::Previous => self.feeds.control(Control::Previous),
            Act::Mute(_) => {
                self.feeds.read_volume();
                self.feeds.volume.muted = !self.feeds.volume.muted;
                audio::set_mute(self.feeds.volume.muted);
                self.touch(bit::VOLUME);
            }
            Act::Timer(minutes) => {
                if let Some((_, t)) = from {
                    self.feeds.click_timer(&t.module, minutes, minutes < 0.0);
                    self.touch(bit::TIMER);
                }
            }
            Act::Settings(page) => win::open_settings(page),
            Act::Theme => {
                let dark = registry::color_mode().0 == 0;
                if self.state.mac.contains_key(&self.profile.id) && self.profile.system.color_mode != ColorMode::Keep {
                    self.close_popup();
                    let mut p = self.plain();
                    crate::presets::mac_tone(&mut p, !dark);
                    if let Err(e) = store::save_profile(&p) {
                        log("shell", e);
                    }
                    self.apply(p, false);
                    return;
                }
                safety::choose_color(!dark);
                if let Some(p) = &mut self.popup {
                    p.dirty = true;
                }
            }
            Act::Studio => {
                if let Err(e) = win::spawn_self(&[]) {
                    log("shell", e);
                }
            }
            Act::TaskManager => win::shell_open("taskmgr.exe"),
            Act::TurnOff => self.stop = true,
            Act::Desktop(i) => desktops::go(i),
            Act::Language => power::win_key(VK_SPACE.0 as u8),
            Act::Awake => {
                self.feeds.awake = !self.feeds.awake;
                power::stay_awake(self.feeds.awake);
                self.touch(bit::AWAKE);
                if let Some(p) = &mut self.popup {
                    p.dirty = true;
                }
            }
            Act::Microphone => {
                let on = audio::hears() == Some(false);
                audio::set_hears(on);
                self.feeds.hears = audio::hears();
                if let Some(p) = &mut self.popup {
                    p.links.hears = self.feeds.hears;
                    p.dirty = true;
                }
            }
            Act::Outputs => {
                if let Some(p) = &mut self.popup {
                    p.links.choosing = !p.links.choosing;
                    p.dirty = true;
                }
            }
            Act::Output(id) => {
                audio::use_output(&id);
                self.feeds.read_volume();
                self.feeds.mixer = audio::sources(5);
                if let Some(p) = &mut self.popup {
                    p.links.outputs = audio::outputs();
                    p.links.choosing = false;
                    p.dirty = true;
                }
                self.touch(bit::VOLUME);
            }
            Act::Screenshot => win::shell_open("ms-screenclip:"),
            Act::PickColor => self.feeds.pick_color(),
            Act::NextPaper => self.next_paper(),
            Act::Bin => bin::open(),
            Act::EmptyBin => self.feeds.empty_bin(),
            Act::Standby => self.doze(true),
            Act::Group(name, apps) => self.toggle_popup(PopKind::Group(name, apps), from),
            Act::Files(dir) if dir.is_empty() => {}
            Act::Files(dir) => {
                let key = from.as_ref().map_or(1, |f| f.1.key);
                if self.popup_closed.0 != key || self.popup_closed.1.elapsed() > Duration::from_millis(250) {
                    self.stack = from.map(|f| (dir.clone(), f, Instant::now()));
                    self.feeds.list_folder(dir);
                }
            }
            Act::Open(target) => {
                if !target.is_empty() {
                    win::shell_open(&target);
                }
            }
            Act::ShowDesktop => {
                let mut before = std::mem::take(&mut self.cleared);
                before.retain(|h| wins::minimized(wins::hwnd(*h)));
                let mut now = wins::clear_away();
                if now.is_empty() {
                    wins::bring_back(before);
                } else {
                    now.extend(before);
                    self.cleared = now;
                }
            }
            Act::Check(line) => {
                if let Some((_, t)) = from {
                    self.tick_off(&t.module, line);
                }
            }
            Act::Forget(line) => {
                if let Some((_, t)) = from {
                    self.forget_line(&t.module, line);
                }
            }
            Act::Ask(words, id) => {
                if self.launcher.is_none() {
                    self.toggle_launcher(false);
                }
                if let Some(l) = &mut self.launcher {
                    l.part = id;
                    words.chars().for_each(|c| l.typed(c, &self.feeds));
                }
            }
            Act::Admin(id) => win::thread("admin", move || apps::launch_as_admin(&id)),
            Act::OpenIn(id, file) => {
                let target = self.feeds.app(&id).map(|a| a.target.clone()).unwrap_or_default();
                win::thread("open with", move || apps::open_with(&id, &target, &[file]));
            }
            Act::Reveal(file) => win::thread("reveal", move || files::reveal(std::path::Path::new(&file))),
            Act::Habit(line, ago) => {
                if let Some((_, t)) = from {
                    self.keep_habit(&t.module, line, ago);
                }
            }
        }
    }

    fn do_for_widget(&mut self, d: Deed) {
        match d {
            Deed::Toggle => self.perform(Act::PlayPause, None),
            Deed::Next => self.perform(Act::Next, None),
            Deed::Back => self.perform(Act::Previous, None),
            Deed::Volume(v) => self.set_volume(v),
            Deed::Mute => audio::set_mute(!audio::volume().muted),
            Deed::Open(url) => self.perform(Act::Open(url), None),
        }
    }

    fn widget_at(&self, h: isize, x: i32, y: i32) -> Option<(String, f32, f32)> {
        let p = self.panels.iter().map(|p| &p.1).find(|p| p.hwnd.0 as isize == h)?;
        let (x, y) = p.local(x, y);
        let (id, b) = p.boxes.iter().find(|b| b.1.contains(x, y) && self.feeds.widgets.contains_key(&b.0))?;
        let k = self.feeds.widgets.get(id).filter(|r| r.state == Life::Good)?.info.size.0 / b.w.max(1.0);
        Some((id.clone(), (x - b.x) * k, (y - b.y) * k))
    }

    fn tell_widget(&self, id: &str, a: Ask) {
        if let Some(r) = self.feeds.widgets.get(id) {
            r.tell(a);
        }
    }

    fn point_at(&mut self, at: Option<(String, f32, f32)>) {
        let old = std::mem::replace(&mut self.pointing, at.as_ref().map(|a| a.0.clone()));
        let listens = |id: &str| self.feeds.widgets.get(id).is_some_and(|r| r.info.mouse);
        if let Some(id) = old.filter(|o| at.as_ref().is_none_or(|a| a.0 != *o) && listens(o)) {
            self.tell_widget(&id, Ask::Gone);
        }
        if let Some((id, x, y)) = at.filter(|a| listens(&a.0)) {
            self.tell_widget(&id, Ask::Move(x, y));
        }
    }

    fn tick_off(&mut self, id: &str, line: usize) {
        if self.editing {
            return;
        }
        let Some(m) = self.profile.surfaces.iter_mut().flat_map(|s| &mut s.modules).find(|m| m.id == id) else { return };
        if tick(m, line) {
            self.keep_part();
        }
    }

    fn forget_line(&mut self, id: &str, line: usize) {
        if self.editing {
            return;
        }
        let Some(m) = self.profile.surfaces.iter_mut().flat_map(|s| &mut s.modules).find(|m| m.id == id) else { return };
        let left: Vec<&str> = m.str("items").lines().enumerate().filter(|(i, _)| *i != line).map(|(_, l)| l).collect();
        let left = left.join("\n");
        m.set("items", left);
        self.keep_part();
    }

    fn room_for(&self, kind: &str, what: &str, id: &str) -> Result<(String, String), &'static str> {
        if self.editing {
            return Err(tr("Close the Luxury UI window first"));
        }
        let all = self.profile.surfaces.iter().flat_map(|s| s.modules.iter().map(move |m| (s.enabled && m.enabled, m)));
        let Some((_, m)) = all.filter(|(_, m)| m.kind == kind).min_by_key(|(on, m)| (m.id != id, !on)) else { return Err(tr("There is no list for it")) };
        let items = format!("{}\n{what}", m.str(if kind == "note" { "text" } else { "items" }).trim_end());
        if items.chars().count() > 4000 { Err(tr("It is full. Remove something first")) } else { Ok((m.id.clone(), items.trim_start().into())) }
    }

    fn remember(&mut self, kind: &str, what: &str, id: &str) {
        let Ok((id, items)) = self.room_for(kind, what, id) else { return };
        let Some(m) = self.profile.surfaces.iter_mut().flat_map(|s| &mut s.modules).find(|m| m.id == id) else { return };
        m.set(if kind == "note" { "text" } else { "items" }, items);
        self.keep_part();
    }

    fn write_on(&mut self, h: isize, id: &str) {
        if self.editing {
            return self.tell(News::Busy);
        }
        self.close_pad();
        let Some(p) = self.panels.iter().map(|p| &p.1).find(|p| p.hwnd.0 as isize == h) else { return };
        let Some(m) = p.surface.modules.iter().find(|m| m.id == id) else { return };
        let over = p.boxes.iter().find(|b| b.0 == id).map_or(p.screen(Rect::default()), |b| p.screen(b.1));
        self.pad = pad::Pad::open(m, &p.look, &p.monitor, over);
    }

    fn close_pad(&mut self) {
        let Some(p) = self.pad.take() else { return };
        self.jobs.remove(&Job::Note);
        window::set_cursor(IDC_ARROW);
        self.later(Job::Settle, 1500);
        if self.editing || !(p.changed() || p.saved) {
            return;
        }
        if self.put_note(&p.part, &p.text) {
            self.keep_part();
        }
    }

    fn put_note(&mut self, part: &str, words: &str) -> bool {
        let Some(m) = self.profile.surfaces.iter_mut().flat_map(|s| &mut s.modules).find(|m| m.id == part) else { return false };
        let Some((key, _)) = pad::setting(&m.kind) else { return false };
        if m.kind == "todo" {
            crate::modules::write_list(m, words.trim_end());
        } else {
            m.set(key, words.trim_end());
        }
        true
    }

    fn keep_note(&mut self) {
        let Some((part, words)) = self.pad.as_ref().filter(|_| !self.editing).map(|p| (p.part.clone(), p.text.clone())) else { return };
        if self.put_note(&part, &words)
            && let Err(e) = store::save_profile(&self.plain())
        {
            log("shell", e);
        }
        self.pad.iter_mut().for_each(|p| p.kept());
    }

    fn keep_habit(&mut self, id: &str, line: usize, ago: i32) {
        if self.editing {
            return;
        }
        let Some(m) = self.profile.surfaces.iter_mut().flat_map(|s| &mut s.modules).find(|m| m.id == id) else { return };
        let today = crate::win::clock::today();
        let Some(done) = crate::habits::names(m.str("items")).nth(line).map(|n| crate::habits::flip(m.str("done"), n, today - ago, today)) else { return };
        m.set("done", done);
        self.keep_part();
    }

    fn keep_part(&mut self) {
        if let Err(e) = store::save_profile(&self.plain()) {
            log("shell", e);
        }
        let p = self.plain();
        self.apply(p, false);
    }

    fn wear(&mut self, id: &str) {
        self.close_pad();
        self.state = store::load_state();
        self.state.active = id.into();
        if let Err(e) = store::save_state(&self.state) {
            log("shell", e);
        }
        self.chosen = Some(self.scene_now());
        self.reload(false);
    }

    fn next_paper(&mut self) {
        if self.editing {
            return;
        }
        self.profile.wallpaper.seed = self.profile.wallpaper.seed.wrapping_add(1);
        if let Err(e) = store::save_profile(&self.plain()) {
            log("shell", e);
        }
        self.apply_wallpaper();
    }

    fn pick_up(&mut self, h: isize, b: Button) -> bool {
        let loose = self.loose.take();
        if loose.is_some() {
            window::set_cursor(IDC_ARROW);
        }
        if b != Button::Left || self.editing || (loose != Some(h) && !window::held_now(VK_MENU)) {
            return false;
        }
        let Some(p) = self.panel(h).filter(|p| !p.surface.is_edge()) else { return false };
        let c = Carried { panel: h, id: p.surface.id.clone(), from: window::cursor_pos(), start: p.rest(), moving: false };
        unsafe {
            SetCapture(p.hwnd);
        }
        self.close_previews();
        self.close_popup();
        window::set_cursor(IDC_SIZEALL);
        self.carried = Some(c);
        true
    }

    fn carry_on(&mut self, h: isize) -> bool {
        window::set_cursor(if self.carried.is_some() || self.loose == Some(h) { IDC_SIZEALL } else { IDC_ARROW });
        let Some(mut c) = self.carried.take_if(|c| c.panel == h) else { return false };
        if self.editing || !window::pressing() {
            self.put_down(c);
            return true;
        }
        let (x, y) = window::cursor_pos();
        let Some(p) = self.panel(h) else { return true };
        let (k, area) = (p.monitor.scale, p.area);
        let by = ((x - c.from.0) as f32 / k, (y - c.from.1) as f32 / k);
        c.moving |= by.0.abs().max(by.1.abs()) > 4.0;
        if c.moving {
            let mut r = c.start.shift(by.0, by.1);
            if !window::held_now(VK_SHIFT) {
                let screen = p.monitor.handle;
                let near: Vec<Rect> = self.panels.iter().map(|p| &p.1).filter(|p| p.monitor.handle == screen && !p.surface.is_edge() && p.hwnd.0 as isize != h).map(Panel::rest).collect();
                let across: Vec<f32> = near.iter().flat_map(|o| [o.x, o.cx(), o.right()]).chain([area.x + 48.0, area.cx(), area.right() - 48.0]).collect();
                let down: Vec<f32> = near.iter().flat_map(|o| [o.y, o.cy(), o.bottom()]).chain([area.y + 48.0, area.cy(), area.bottom() - 48.0]).collect();
                r.x = layout::nearest(r.x, r.w, &across, 7.0).map_or(r.x, |n| n.1);
                r.y = layout::nearest(r.y, r.h, &down, 7.0).map_or(r.y, |n| n.1);
            }
            r.x = r.x.clamp(area.x, (area.right() - r.w).max(area.x));
            r.y = r.y.clamp(area.y, (area.bottom() - r.h).max(area.y));
            if let Some(p) = self.panel(h) {
                p.carry(r);
            }
        }
        self.carried = Some(c);
        true
    }

    fn put_down(&mut self, c: Carried) {
        window::release_mouse();
        window::set_cursor(IDC_ARROW);
        let Some(p) = self.panel(c.panel) else { return };
        p.dirty = true;
        let (area, at, screen) = (p.area, p.carried.take(), p.monitor.clone());
        let Some(r) = at.filter(|_| c.moving && !self.editing) else { return };
        if let Some(s) = self.profile.surfaces.iter_mut().find(|s| s.id == c.id) {
            layout::set_widget_position(s, area, r.x, r.y);
            if !screen.matches(&s.monitor) {
                s.monitor = "primary".into();
            }
            self.keep_part();
        }
    }

    fn cancel_plan(&mut self) {
        self.feeds.plan = None;
        self.jobs.retain(|j, _| !matches!(j, Job::Plan | Job::PlanSoon));
        if let Some(g) = self.glance.as_mut().filter(|g| g.news == News::Plan) {
            g.leave();
        }
    }

    fn hide_widget(&mut self, h: isize) {
        let Some(id) = self.panel(h).map(|p| p.surface.id.clone()).filter(|_| !self.editing) else { return };
        if let Some(s) = self.profile.surfaces.iter_mut().find(|s| s.id == id) {
            s.enabled = false;
            self.hidden = id;
            self.keep_part();
            self.tell(News::Hidden);
        }
    }

    fn drag_icon(&mut self, h: isize, x: i32, y: i32) -> bool {
        let Some(mut held) = self.held.take_if(|d| d.panel == h) else { return false };
        if !window::pressing() {
            self.drop_icon(held);
            return false;
        }
        let pinned = self.profile.surfaces.iter().flat_map(|s| &s.modules).find(|m| m.kind == "apps" && m.id == held.part).map(|m| m.list("pinned"));
        let (Some(pinned), false, true) = (pinned, self.editing, self.panel(h).is_some()) else {
            self.drop_icon(held);
            return false;
        };
        let Some(p) = self.panel(h) else { return false };
        if !held.moving {
            let far = (x - held.from.0).abs().max((y - held.from.1).abs()) as f32;
            if far < 7.0 * p.monitor.scale {
                self.held = Some(held);
                return false;
            }
            held.moving = true;
            p.anim.aim(order::lift_key(&held.part, &held.id), 1.0);
            unsafe {
                SetCapture(p.hwnd);
            }
        }
        p.pointer(Some((x, y)));
        p.dirty = true;
        let at = p.local(x, y);
        let row = order::Row { vertical: p.surface.vertical(), boxes: &p.boxes, hits: &p.hits, anim: &mut p.anim };
        if let Some(list) = order::drag(row, &held, &pinned, at) {
            p.hits.clear();
            let list = list.join("|");
            let parts = self.profile.surfaces.iter_mut().chain(self.panels.iter_mut().map(|p| &mut p.1.surface)).flat_map(|s| &mut s.modules);
            parts.filter(|m| m.kind == "apps" && m.id == held.part).for_each(|m| m.set("pinned", &list));
            held.changed = true;
            self.touch(bit::APPS);
        }
        self.held = Some(held);
        true
    }

    fn drop_icon(&mut self, held: Held) {
        if !held.moving {
            return;
        }
        window::release_mouse();
        if let Some(p) = self.panel(held.panel) {
            p.anim.aim(order::carry_key(&held.part, &held.id), 0.0);
            p.anim.aim(order::lift_key(&held.part, &held.id), 0.0);
            p.dirty = true;
        }
        if held.changed
            && !self.editing
            && let Err(e) = store::save_profile(&self.plain())
        {
            log("shell", e);
        }
    }

    fn pin(&mut self, id: &str, part: &str, on: bool) {
        if self.editing {
            return;
        }
        let Some(m) = self.profile.surfaces.iter_mut().flat_map(|s| &mut s.modules).find(|m| m.kind == "apps" && m.id == part) else { return };
        let mut list = m.list("pinned");
        list.retain(|x| x != id);
        if on {
            list.push(id.into());
        }
        m.set("pinned", list.join("|"));
        if let Err(e) = store::save_profile(&self.plain()) {
            log("shell", e);
        }
        let p = self.plain();
        self.apply(p, false);
    }

    fn app_menu(&mut self, h: isize, hit: &Hit, id: String, windows: Vec<isize>, name: String) {
        let mut items = Vec::new();
        for w in windows.iter().take(10) {
            let title: String = wins::title(wins::hwnd(*w)).chars().take(60).collect();
            items.push(MenuItem::new("\u{E7C4}", if title.is_empty() { name.clone() } else { title }, Act::Focus(*w)));
        }
        if !items.is_empty() {
            items.push(MenuItem::line());
        }
        let recent = if id.is_empty() { Vec::new() } else { win::recent::of(&id) };
        items.extend(recent_rows(&id, &recent));
        if !id.is_empty() {
            items.push(MenuItem::new("\u{E8A7}", if windows.is_empty() { tr("Open") } else { tr("Open new window") }, Act::Launch(id.clone())));
            items.push(MenuItem::new("\u{E7EF}", tr("Open as administrator"), Act::Admin(id.clone())));
            if let Some(file) = self.feeds.app(&id).map(|a| a.target.clone()).filter(|t| std::path::Path::new(t).is_file()) {
                items.push(MenuItem::new("\u{E838}", tr("Open its folder"), Act::Reveal(file)));
            }
            let dock = self.profile.surfaces.iter().flat_map(|s| &s.modules).any(|m| m.id == hit.module && m.kind == "apps");
            if dock && !self.editing {
                let pinned = self.profile.surfaces.iter().flat_map(|s| &s.modules).any(|m| m.id == hit.module && m.list("pinned").contains(&id));
                items.push(MenuItem::new(if pinned { "\u{E77A}" } else { "\u{E718}" }, if pinned { tr("Unpin") } else { tr("Keep here") }, Act::Pin(id, hit.module.clone(), !pinned)));
            }
        }
        if !windows.is_empty() {
            let above = wins::floats(wins::hwnd(windows[0]));
            items.push(MenuItem::new(if above { "\u{E74B}" } else { "\u{E74A}" }, if above { tr("No longer on top") } else { tr("Keep on top") }, Act::Above(windows.clone())));
            let label = if windows.len() == 1 { tr("Close window").into() } else { fill("Close {} windows", &[&windows.len().to_string()]) };
            items.push(MenuItem::new("\u{E8BB}", label, Act::CloseAll(windows)));
        }
        self.toggle_popup(PopKind::Menu(items), Some((h, hit.clone())));
    }

    fn panel_menu(&mut self, at: Option<(isize, i32, i32)>) {
        let mut items = background_menu();
        let mut own = Vec::new();
        if let Some((h, x, y)) = at.filter(|_| !self.editing)
            && let Some(p) = self.panel(h).filter(|p| !p.surface.is_edge())
        {
            let (x, y) = p.local(x, y);
            let writes = |id: &String| p.surface.modules.iter().any(|m| m.id == *id && pad::setting(&m.kind).is_some());
            let note = p.boxes.iter().find(|b| b.1.contains(x, y) && writes(&b.0)).or_else(|| p.boxes.iter().find(|b| writes(&b.0)));
            own = widget_menu(h, note.map(|b| b.0.clone()), p.surface.above);
        }
        if matches!(self.profile.wallpaper.mode, PaperMode::Folder | PaperMode::Art) && !self.editing {
            items.insert(1, MenuItem::new("\u{E8B9}", tr("Next wallpaper"), Act::NextPaper));
        }
        own.append(&mut items);
        let items = own;
        self.toggle_popup(PopKind::Menu(items), None);
    }

    fn toggle_popup(&mut self, kind: PopKind, from: Option<(isize, Hit)>) {
        let key = from.as_ref().map_or(1, |f| f.1.key);
        let reopen = self.popup_closed.0 == key && self.popup_closed.1.elapsed() < Duration::from_millis(250);
        let open = self.popup.as_ref().is_some_and(|p| p.key == key && p.kind == kind);
        self.close_popup();
        self.close_previews();
        if (reopen || open) && !matches!(kind, PopKind::Menu(_)) {
            return;
        }
        if kind == PopKind::Pc {
            self.feeds.look_at_pc(true);
            let changed = self.feeds.tick(Instant::now());
            self.feeds.hurry();
            self.touch(changed);
        }
        let made = match from.as_ref().and_then(|(h, t)| Some((self.panels.iter().find(|p| p.1.hwnd.0 as isize == *h)?, t))) {
            Some(((_, p), t)) => {
                let edge = if p.surface.is_edge() { p.surface.edge } else { Edge::Top };
                Popup::open(kind, key, &p.look, &p.monitor, p.screen(t.rect), edge)
            }
            None => {
                let (x, y) = window::cursor_pos();
                let Some(m) = monitor::at(x, y) else { return self.feeds.look_at_pc(false) };
                let at = RECT { left: x, top: y, right: x, bottom: y };
                Popup::open(kind, key, &Look::new(&self.profile.theme), &m, at, Edge::Top)
            }
        };
        self.popup = made;
        if self.popup.is_none() {
            self.feeds.look_at_pc(false);
        }
        if let Some(p) = &mut self.popup {
            let parts = || self.profile.surfaces.iter().flat_map(|s| &s.modules);
            if let Some((_, t)) = &from {
                p.hours24 = parts().find(|m| m.id == t.module).is_none_or(|m| m.kind != "clock" || m.on("hours24"));
            }
            self.feeds.watching = p.kind == PopKind::Song;
            if matches!(p.kind, PopKind::Weather(..)) {
                p.hours24 = parts().find(|m| m.kind == "clock").is_none_or(|m| m.on("hours24"));
            }
            p.sunday = parts().any(|m| m.kind == "calendar" && m.str("start") == "Sunday");
            p.weeks = parts().any(|m| m.kind == "calendar" && m.on("weeks"));
            p.hibernates = p.kind == PopKind::Power && power::may_hibernate();
            if p.kind == PopKind::Quick {
                self.feeds.read_brightness(p.monitor.handle);
                p.links = Links { network: sensors::network(), bluetooth: sensors::bluetooth(), hears: audio::hears(), outputs: audio::outputs(), ..Default::default() };
                self.feeds.mixer = audio::sources(5);
            }
            p.render(&self.feeds, Instant::now());
            p.show();
        }
    }

    fn close_popup(&mut self) {
        self.stack = None;
        if self.hover.as_ref().is_some_and(|h| self.popup.as_ref().is_some_and(|p| p.hwnd.0 as isize == h.panel)) {
            self.close_previews();
        }
        if let Some(p) = self.popup.take() {
            self.popup_closed = (p.key, Instant::now());
            self.feeds.watching = false;
            self.feeds.look_at_pc(false);
            self.feeds.mixer = Vec::new();
            self.later(Job::Settle, 400);
        }
    }

    fn toggle_launcher(&mut self, full: bool) {
        if self.launcher.is_some() {
            self.close_launcher();
            return;
        }
        self.under = unsafe { GetForegroundWindow() }.0 as isize;
        self.close_popup();
        self.close_previews();
        self.feeds.load_apps();
        self.feeds.searching = true;
        self.feeds.find_games();
        let changed = self.feeds.scan_windows();
        self.touch(changed);
        let (x, y) = window::cursor_pos();
        let Some(m) = monitor::at(x, y) else { return };
        let words = if self.editing { store::load_state().words } else { self.state.words.clone() };
        self.launcher = Launcher::open(&self.profile, m, &self.feeds, words, full);
        self.feeds.searching = self.launcher.is_some();
        if let Some(l) = &mut self.launcher {
            l.render(&self.feeds, Instant::now());
            l.show();
        }
        self.feeds.load_wanted();
    }

    fn close_launcher(&mut self) {
        if self.launcher.take().is_some() {
            self.feeds.searching = false;
            self.feeds.found = None;
            self.feeds.forget_games();
            self.feeds.forget_rates();
            self.jobs.remove(&Job::Files);
            self.list_changed();
            self.later(Job::Settle, 4000);
        }
    }

    fn look_for_files(&mut self) {
        if self.launcher.as_ref().is_some_and(|l| l.money) {
            self.feeds.want_rates();
        }
        if self.launcher.as_ref().is_some_and(Launcher::wants_files) {
            self.later(Job::Files, 220);
        } else {
            self.jobs.remove(&Job::Files);
        }
    }

    fn choose(&mut self, pick: Pick) {
        if let (Some(l), Pick::Type(words)) = (&mut self.launcher, &pick) {
            if !words.is_empty() {
                l.try_out(words, &self.feeds);
            }
            return self.look_for_files();
        }
        if let Pick::Remember(kind, what, id) = &pick
            && let Err(why) = self.room_for(kind, what, id)
            && let Some(l) = &mut self.launcher
        {
            return l.refuse(why);
        }
        if let (Some(l), Pick::App(id)) = (&mut self.launcher, &pick) {
            l.count(id);
        }
        self.close_launcher();
        match pick {
            Pick::App(id) => apps::launch(&id),
            Pick::Window(h) => wins::activate(wins::hwnd(h)),
            Pick::Copy(s) => drop(clipboard::write(self.msg, &s)),
            Pick::Type(_) => {}
            Pick::Level(what, v) => {
                if what == Slide::Brightness {
                    let (x, y) = window::cursor_pos();
                    self.feeds.brightness.0 = monitor::at(x, y).map_or(0, |m| m.handle);
                }
                if what == Slide::Volume {
                    self.feeds.read_volume();
                }
                self.slide(what, v);
                if what == Slide::Volume {
                    self.tell(News::Volume);
                }
            }
            Pick::Quit(list) => list.into_iter().for_each(|h| wins::close(wins::hwnd(h))),
            Pick::Web(q) => win::shell_open(&format!("https://duckduckgo.com/?q={}", win::weather::escape(&q))),
            Pick::Power(p) => p.run(),
            Pick::Tile => self.perform(Act::Tile, None),
            Pick::Studio => self.perform(Act::Studio, None),
            Pick::Settings => win::open_settings(""),
            Pick::Setting(name) => drop(win::spawn_self(&["--setting", name]).inspect_err(|e| log("shell", e))),
            Pick::Setup(id) => self.wear(&id),
            Pick::File(f) => win::shell_open(&f.to_string_lossy()),
            Pick::NextPaper => self.next_paper(),
            Pick::Link(url) => win::shell_open(&url),
            Pick::Page(page) => win::open_settings(page),
            Pick::Timer(seconds, name) => {
                self.feeds.start_timer(seconds, &name);
                self.feeds.save_timers();
            }
            Pick::Do(act) => self.perform(act, None),
            Pick::Later(what, seconds) => {
                let ms = seconds as u64 * 1000;
                self.feeds.plan = Some((what, Instant::now() + Duration::from_millis(ms)));
                self.jobs.remove(&Job::PlanSoon);
                if seconds > 90 {
                    self.later(Job::PlanSoon, ms - 60_000);
                }
                self.later(Job::Plan, ms);
            }
            Pick::CancelPlan => self.cancel_plan(),
            Pick::Remember(kind, what, id) => self.remember(kind, &what, &id),
            Pick::StopTimer(key) => {
                self.feeds.timers.remove(&key);
                self.feeds.save_timers();
            }
        }
    }

    fn choose_other(&mut self, pick: Pick) {
        match &pick {
            Pick::App(id) => {
                let id = id.clone();
                if let Some(l) = &mut self.launcher {
                    l.count(&id);
                }
                self.close_launcher();
                win::thread("admin", move || apps::launch_as_admin(&id));
            }
            Pick::File(f) => {
                let f = f.clone();
                self.close_launcher();
                win::thread("reveal", move || files::reveal(&f));
            }
            Pick::Window(h) => {
                wins::close(wins::hwnd(*h));
                self.list_changed();
                self.close_launcher();
            }
            _ => self.choose(pick),
        }
    }

    fn shortcut(&mut self, id: i32) {
        let gap = self.profile.system.tiling.gap;
        match id {
            LAUNCHER_KEY => self.toggle_launcher(false),
            40..=42 => self.turn_volume(id),
            10 => self.tiler.snap(Snap::Left, gap),
            11 => self.tiler.snap(Snap::Right, gap),
            12 => self.tiler.snap(Snap::Top, gap),
            13 => self.tiler.snap(Snap::Bottom, gap),
            14 => self.tiler.snap(Snap::Center, gap),
            15 => self.tiler.arrange(&self.profile.system.tiling),
            16 => self.tiler.put_back(),
            _ => self.own_shortcut(id)
        }
    }

    fn peek(&mut self) {
        if !self.taskbar_hidden {
            return;
        }
        if self.peeking {
            self.end_peek(true);
            return;
        }
        self.peeking = true;
        taskbar::reveal();
        if let Some(h) = taskbar::windows().first() {
            unsafe {
                let _ = SetForegroundWindow(*h);
            }
        }
        self.later(Job::PeekEnd, 8000);
    }

    fn tuck(&mut self) {
        if !self.taskbar_hidden || self.peeking || !taskbar::on_show() {
            return;
        }
        if wins::windows_menu_open() {
            self.later(Job::Tuck, 600);
        } else {
            taskbar::conceal();
        }
    }

    fn end_peek(&mut self, now: bool) {
        let busy = wins::windows_menu_open();
        if busy && !now {
            self.later(Job::PeekEnd, 2000);
            return;
        }
        self.jobs.remove(&Job::PeekEnd);
        self.peeking = false;
        if self.taskbar_hidden {
            taskbar::conceal();
        }
    }

    fn window_changed(&mut self, c: WinChange, id: isize) {
        let h = wins::hwnd(id);
        match c {
            WinChange::Shown => {
                if self.taskbar_hidden && !self.peeking && matches!(wins::class(h).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
                    self.later(Job::Tuck, 1500);
                    return;
                }
                if self.borders_on && wins::is_app(h) {
                    borders::paint(h, &self.profile.system, unsafe { GetForegroundWindow() } == h);
                }
                self.list_changed();
            }
            WinChange::List => self.list_changed(),
            WinChange::Moved => self.tiler.moved_by_hand(id),
            WinChange::Calls => {
                if !self.feeds.calls(id) {
                    return;
                }
                for (_, p) in &mut self.panels {
                    let icon = p.hits.iter().find(|t| matches!(&t.act, Act::App { windows, .. } if windows.contains(&id)));
                    let Some(key) = icon.filter(|t| p.surface.modules.iter().any(|m| m.id == t.module && m.on("calls"))).map(|t| t.key) else { continue };
                    p.anim.hop(key);
                    p.dirty = true;
                    p.peek();
                }
                self.touch(bit::WINDOWS);
            }
            WinChange::Gone => {
                if self.feeds.windows.iter().any(|w| w.hwnd == id) || self.tiler.knows(id) {
                    self.list_changed();
                }
            }
            WinChange::Title => {
                let changed = self.feeds.scan_front();
                self.touch(changed);
            }
            WinChange::Foreground => {
                if self.taskbar_hidden && !self.peeking && taskbar::on_show() {
                    self.later(Job::Tuck, 900);
                }
                self.widgets_over_desktop(h);
                if self.shade.on() && self.shade.follow(h) {
                    self.dim();
                }
                if self.borders_on {
                    if self.front != 0 && unsafe { IsWindow(Some(wins::hwnd(self.front))).as_bool() } {
                        borders::paint(wins::hwnd(self.front), &self.profile.system, false);
                    }
                    if wins::is_app(h) {
                        borders::paint(h, &self.profile.system, true);
                        self.front = id;
                    }
                }
                let changed = self.feeds.scan_front();
                self.touch(changed);
                self.later(Job::Full, 60);
                if self.jobs.contains_key(&Job::Dodge) {
                    self.later(Job::Dodge, 60);
                }
                self.later(Job::FullAgain, 1300);
                if self.state.scenes.iter().any(|s| s.kind == SceneKind::App) {
                    self.exe = wins::exe_name(h);
                    self.check_scenes();
                }
            }
        }
    }

    fn dim(&mut self) {
        if self.shade.step(view::calm() || self.profile.theme.motion == Motion::None) {
            self.later(Job::Shade, 16);
        }
    }

    fn widgets_over_desktop(&mut self, front: HWND) {
        let raised = wins::is_desktop(front);
        let widgets: Vec<HWND> = self.panels.iter().filter(|p| !p.1.surface.on_top()).map(|p| p.1.hwnd).collect();
        let lift = raised && (self.lifted || widgets.iter().any(|w| wins::is_above(front, *w)));
        if lift != self.lifted {
            window::lift(lift);
            widgets.iter().for_each(|w| wins::put_behind(*w, if lift { wins::just_above(front) } else { HWND_BOTTOM }));
            self.lifted = lift;
        } else if lift {
            widgets.iter().filter(|w| wins::is_above(front, **w)).for_each(|w| wins::put_behind(*w, wins::just_above(front)));
        }
    }

    fn list_changed(&mut self) {
        if !self.jobs.contains_key(&Job::Windows) {
            self.later(Job::Windows, 140);
        }
    }

    fn check_fullscreen(&mut self) {
        let h = unsafe { GetForegroundWindow() };
        let app = wins::is_app(h);
        if self.lifted && wins::is_desktop(h) {
            self.widgets_over_desktop(h);
        }
        if self.shade.on() && self.shade.follow(h) {
            self.dim();
        }
        let mut game = false;
        let monitors = monitor::all();
        let full_on = |m: &Monitor| {
            if app && wins::covers(h, &m.bounds) {
                return Some((m.handle, h.0 as isize));
            }
            self.filling.iter().find(|f| f.0 == m.handle).copied().filter(|f| monitors.len() > 1 && wins::still_fills(wins::hwnd(f.1), m))
        };
        let filling: Vec<(isize, isize)> = monitors.iter().filter_map(full_on).collect();
        let before = std::mem::replace(&mut self.filling, filling);
        if self.borders_on {
            let now = &self.filling;
            let changed = before.iter().filter(|f| !now.contains(f)).chain(now.iter().filter(|f| !before.contains(f)));
            for w in changed.map(|f| wins::hwnd(f.1)).filter(|w| wins::is_app(*w)) {
                borders::paint(w, &self.profile.system, w == h);
            }
        }
        let filled: Vec<isize> = self.filling.iter().map(|f| f.0).collect();
        for (_, p) in &mut self.panels {
            let front = app && wins::covers(h, &p.monitor.bounds);
            game |= front;
            let full = front || filled.contains(&p.monitor.handle);
            p.set_covered(full && (p.surface.on_top() || self.state.game_mode));
        }
        let hidden: HashSet<String> = {
            let parts = |on: bool| self.panels.iter().filter(move |p| p.1.is_covered() == on).flat_map(|p| &p.1.surface.modules).filter(|m| m.kind == "script").map(|m| m.id.clone());
            let seen: HashSet<String> = parts(false).collect();
            parts(true).filter(|id| !seen.contains(id)).collect()
        };
        self.feeds.rest_widgets(Some(hidden));
        for m in &monitors {
            self.corners.cover(m.handle, filled.contains(&m.handle));
        }
        if game != self.filled {
            self.filled = game;
            self.hold_volume_keys();
        }
        let pause = game && self.state.game_mode && monitors.len() == 1;
        if pause != self.gaming {
            self.gaming = pause;
            self.feeds.pause(pause);
            if pause {
                self.close_previews();
                self.later(Job::Settle, 1500);
            }
        }
    }

    fn run_job(&mut self, job: Job) {
        match job {
            Job::PlanSoon if self.feeds.plan.is_none() => {}
            Job::PlanSoon => self.tell(News::Plan),
            Job::Seek => {
                self.feeds.jump();
                self.later(Job::Sought, 900);
            }
            Job::Sought => self.feeds.control(win::media::Control::Timeline),
            Job::Plan => {
                if let Some((what, at)) = self.feeds.plan.take()
                    && at.elapsed() < Duration::from_secs(10)
                {
                    self.close_pad();
                    what.run();
                }
            }
            Job::Wallpaper => self.apply_wallpaper(),
            Job::NextPaper => {
                self.paper = None;
                self.apply_wallpaper();
            }
            Job::Relayout => {
                self.count_screens();
                let p = self.plain();
                self.apply(p, true);
            }
            Job::Tile => {
                if self.profile.system.tiling.auto && !self.gaming {
                    if window::pressing() {
                        self.later(Job::Tile, 300);
                    } else {
                        self.tiler.keep(&self.profile.system.tiling);
                    }
                }
            }
            Job::Windows => {
                let changed = self.feeds.scan_windows();
                self.touch(changed);
                if self.profile.system.tiling.auto {
                    self.later(Job::Tile, 160);
                }
            }
            Job::PeekEnd => self.end_peek(false),
            Job::Drop => self.scratch = None,
            Job::Dodge => self.dodge(),
            Job::Settle => {
                self.scratch = None;
                gfx::text::trim();
                if self.launcher.is_none() {
                    self.feeds.tidy(&self.profile);
                }
                win::give_back_memory();
            }
            Job::Full | Job::FullAgain => {
                self.check_fullscreen();
                self.panels.iter_mut().for_each(|p| p.1.stay_up());
                if self.taskbar_hidden && !self.peeking && !self.jobs.contains_key(&Job::Tuck) && taskbar::on_show() {
                    self.later(Job::Tuck, 1500);
                }
                self.doze_if_idle();
                self.later(Job::FullAgain, 2000);
            }
            Job::Note => self.keep_note(),
            Job::Count => self.count_screens(),
            Job::Files => {
                if let Some(q) = self.launcher.as_mut().filter(|l| l.wants_files()).map(Launcher::ask_files) {
                    self.feeds.find_files(q);
                }
            }
            Job::PreviewOpen => self.open_preview(),
            Job::PreviewClose => self.close_previews(),
            Job::Corner => self.corner(),
            Job::Tune => self.retune(),
            Job::Glass => self.look_behind(),
            Job::Shade => self.dim(),
            Job::Update => self.keep_new(),
            Job::Tuck => self.tuck(),
            Job::Watch => {
                if let Some(s) = &mut self.standby {
                    s.watch();
                    self.later(Job::Watch, 200);
                }
            }
            Job::Clip => {
                match clipboard::keepable() {
                    _ if !self.watching => {}
                    Ok(Some(t)) => self.feeds.copied(t),
                    Ok(None) => {}
                    Err(()) if self.clip_tries < 6 => {
                        self.clip_tries += 1;
                        self.later(Job::Clip, 150);
                    }
                    Err(()) => {}
                }
            }
        }
    }

    fn animating(&self, now: Instant) -> bool {
        self.panels.iter().any(|p| p.1.anim.busy() && !p.1.covered())
            || self.popup.as_ref().is_some_and(|p| p.unsettled() || p.anim.busy())
            || self.launcher.as_ref().is_some_and(|l| l.opening(now))
            || self.standby.as_ref().is_some_and(|s| s.moving())
            || self.glance.as_ref().is_some_and(|g| g.moving())
    }

    fn tick(&mut self, now: Instant) {
        let due: Vec<Job> = self.jobs.iter().filter(|j| *j.1 <= now).map(|j| *j.0).collect();
        for j in due {
            self.jobs.remove(&j);
            self.run_job(j);
        }
        let changed = self.feeds.drain() | self.feeds.tick(now);
        for d in std::mem::take(&mut self.feeds.deeds) {
            self.do_for_widget(d);
        }
        if let Some(c) = self.feeds.palette.take() {
            self.palette = Some(c);
            let p = self.plain();
            self.apply(p, false);
        }
        if std::mem::take(&mut self.feeds.painted) {
            self.later(Job::Glass, 0);
        }
        if let Some(wall) = self.feeds.wall.take()
            && let Some(asked) = self.dozing.take()
            && (asked || self.idle_enough())
        {
            self.close_popup();
            self.close_launcher();
            self.close_previews();
            self.standby = standby::Standby::open(&monitor::all(), wall.as_ref(), asked);
            self.later(Job::Watch, 200);
        }
        if let Some((dir, list)) = self.feeds.listed.take()
            && let Some((_, from, asked)) = self.stack.take_if(|s| s.0 == dir)
            && asked.elapsed() < Duration::from_secs(3)
        {
            self.popup_closed.0 = 0;
            self.toggle_popup(PopKind::Files(dir, list), Some(from));
        }
        if let Some((img, others)) = self.feeds.behind.take().filter(|_| self.wants_glass()) {
            self.behind = Some(Rc::new(img));
            self.beside = others.into_iter().map(|(at, img)| (at, Rc::new(img))).collect();
            self.back_panels();
        }
        if let Some(c) = self.feeds.new_color.take().flatten() {
            let _ = clipboard::write(self.msg, &c);
            self.feeds.color = c;
            self.tell(News::Color);
            self.later(Job::Settle, 4000);
        }
        if std::mem::take(&mut self.feeds.new_rates)
            && let Some(l) = self.launcher.as_mut().filter(|l| l.money)
        {
            l.show_files(&self.feeds);
        }
        if std::mem::take(&mut self.feeds.new_games)
            && let Some(l) = self.launcher.as_mut().filter(|l| l.typing())
        {
            l.show_files(&self.feeds);
        }
        if std::mem::take(&mut self.feeds.news_found)
            && let Some(l) = &mut self.launcher
        {
            l.show_files(&self.feeds);
        }
        if changed & bit::APPS != 0
            && let Some(l) = &mut self.launcher
            && l.empty()
        {
            l.search(&self.feeds);
        }
        if changed & bit::MEDIA != 0 {
            self.check_song();
        }
        if !self.feeds.rung.is_empty() {
            self.check_timers();
        }
        if let Some(d) = self.feeds.weak.take() {
            let glyph = d.glyph();
            self.remind((d.name, format!("{}, {}%", tr("Battery is low"), d.level), glyph));
        }
        if changed & bit::MEDIA != 0 && self.profile.theme.music {
            self.later(Job::Tune, if self.playing() && self.feeds.cover.is_some() { 200 } else { 4000 });
        }
        self.touch(changed);
        let minute = win::clock::minute();
        if minute != self.minute {
            self.minute = minute;
            if self.editing && window::find("LuxuryStudio").is_none() {
                self.reload(false);
            }
            self.check_scenes();
            self.check_fullscreen();
            self.check_charge();
            self.check_agenda();
            self.check_saving();
            if minute % 60 == 7 && self.launcher.is_none() && self.popup.is_none() {
                self.feeds.tidy(&self.profile);
            }
            let again = self.feeds.retry();
            self.touch(again);
        }
        let moving = self.animating(now);
        let (mut raised, mut drawn) = (false, false);
        for (_, p) in &mut self.panels {
            p.tick(now);
            if p.dirty {
                p.render(&self.feeds, &mut self.scratch);
                drawn = true;
            }
            raised |= std::mem::take(&mut p.raised);
        }
        if drawn {
            self.later(Job::Drop, 500);
        }
        if raised {
            self.corners.raise();
        }
        if let Some(p) = &mut self.popup {
            p.anim.step(now);
            if p.dirty || p.anim.busy() {
                p.render(&self.feeds, now);
            } else {
                p.settle(now);
            }
        }
        if let Some(l) = &mut self.launcher {
            if l.dirty {
                l.render(&self.feeds, now);
            } else {
                l.settle(now);
            }
        }
        if self.standby.as_ref().is_some_and(|s| s.gone(now)) {
            self.standby = None;
            self.later(Job::Settle, 500);
        }
        if let Some(s) = &mut self.standby {
            if s.dirty {
                s.render(&self.profile, self.state.standby, &self.feeds, self.minute, now);
            } else {
                s.settle(now);
            }
        }
        if self.glance.as_mut().is_some_and(|g| !g.step(&self.feeds, now)) {
            self.glance = None;
            while self.glance.is_none() && !self.late.is_empty() {
                let news = self.late.remove(0);
                if news != News::Low || self.low > 0 {
                    self.tell(news);
                }
            }
        }
        self.feeds.load_wanted();
        if moving {
            unsafe {
                let _ = DwmFlush();
            }
        }
    }

    fn next(&self, now: Instant) -> Option<Instant> {
        if self.animating(now) || self.panels.iter().any(|p| p.1.dirty && !p.1.covered()) {
            return Some(now);
        }
        let hide = self.panels.iter().filter_map(|p| p.1.hide_at);
        let popup = self.popup.as_ref().map(|_| now + Duration::from_millis(1000));
        self.jobs.values().copied().chain(hide).chain(self.feeds.next(now)).chain(popup).chain(self.glance.as_ref().map(|g| g.wakes())).min()
    }

    fn close(mut self) {
        STOPPED.store(true, Relaxed);
        self.close_pad();
        self.close_launcher();
        self.close_popup();
        self.close_previews();
        self.panels.clear();
        self.tracker = None;
        audio::listen(false);
        for (id, _) in TILE_KEYS {
            hotkey::release(self.msg, id);
        }
        hotkey::hold_volume(self.msg, false);
        hotkey::release(self.msg, LAUNCHER_KEY);
        (0..self.shortcuts.len()).for_each(|i| hotkey::release(self.msg, OWN_KEYS + i as i32));
        safety::restore_all();
        window::destroy(self.msg);
    }
}

#[cfg(test)]
pub fn said() -> Vec<String> {
    let sky = ["Dry", "Rain", "Snow", "Storm", "Clear", "Partly cloudy", "Overcast", "Fog", "Light drizzle", "Drizzle", "Light rain", "Heavy rain", "Light snow", "Heavy snow", "Fair"];
    let power = ["Lock", "Sleep", "Hibernate", "Sign out", "Restart", "Shut down"];
    let plan = ["Nothing planned", "Your calendar did not answer", "Looking at your calendar"];
    let gauges = ["Processor", "Graphics", "Memory", "Disk", "Network", "Battery", "Plugged in", "Volume", "Today", "This week", "This month", "This year", "Display", "GPU heat"];
    let spans = ["Day", "Week", "Month", "Year", "Sunset", "Sunrise", "{} year", "{} years", "{} day", "{} days", "day since {}", "days since {}"];
    let moon = ["New moon", "Waxing crescent", "First quarter", "Waxing gibbous", "Full moon", "Waning gibbous", "Last quarter", "Waning crescent"];
    let days = ["dddd, d MMMM", "dddd, d MMMM yyyy", "ddd d MMMM", "ddd d MMM", "d MMMM", "d MMMM yyyy", "MMMM d, yyyy", "MMM d, yyyy"];
    let all = sky.into_iter().chain(moon).chain(days).chain(power).chain(gauges).chain(spans).chain(plan).map(String::from);
    all.chain(launcher::said()).chain(finds::said()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_on_one_edge_share_their_space() {
        let all = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let m = Monitor { handle: 0, device: "one".into(), primary: true, bounds: all, work: all, scale: 1.0 };
        let bar = |edge, thickness| Surface { edge, thickness, ..Default::default() };
        let bars = [bar(Edge::Top, 38.0), bar(Edge::Top, 44.0), bar(Edge::Top, 44.0), bar(Edge::Bottom, 30.0)];
        let wanted: Vec<_> = bars.iter().map(|b| (b, &m)).collect();
        let follows: Vec<bool> = (0..4).map(|i| second_on_edge(&wanted, i)).collect();
        assert_eq!(follows, [true, false, true, false]);
    }

    #[test]
    fn a_low_battery_is_told_twice_at_most() {
        let steps: Vec<u8> = [0.5, 0.21, 0.2, 0.15, 0.1, 0.04].map(|l| low_step(l, false)).into();
        assert_eq!(steps, [0, 0, 1, 1, 2, 2]);
        assert_eq!(low_step(0.05, true), 0);
    }

    #[test]
    fn small_turns_add_up_to_one_step() {
        let mut sum = 0.0;
        assert_eq!(notch(&mut sum, 0.5), None);
        assert_eq!(notch(&mut sum, 0.5), Some(true));
        assert_eq!(notch(&mut sum, 0.5), None);
        assert_eq!(notch(&mut sum, -1.0), Some(false));
    }
}
