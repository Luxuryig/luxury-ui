use crate::gallery::{self, Gallery};
use crate::gfx::art::{self, Palette};
use crate::gfx::{Canvas, Color, Font, Image, Paint};
use crate::model::{ArtStyle, Module, Profile, Rect, Wallpaper};
use crate::script::{Ask, Deed, News, Runner};
use crate::win::apps::{self, App};
use crate::win::audio::{self, Volume};
use crate::win::media::{self, Control, Pressed, Span, Track};
use crate::win::sensors::{self, Battery, Memory, Network};
use crate::win::update::{self, Status};
use crate::win::specs::{self, Specs};
use crate::agenda::{self, Agenda};
use crate::headlines::{self, Paper};
use crate::win::weather::{self, Weather};
use crate::win::windows::{self as wins, Win};
use crate::win::clock::unix;
use crate::win::{bin, brightness, clock, desktops, devices::{self, Device}, files, games::{self, Game}, helper, keyboard, registry, rates::{self, Rates}, search, thread, watched::{self, Use, Watch}};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, PostMessageW, WM_APP};

pub mod bit {
    pub const CLOCK: u32 = 1;
    pub const SECONDS: u32 = 1 << 1;
    pub const CPU: u32 = 1 << 2;
    pub const MEMORY: u32 = 1 << 3;
    pub const DISK: u32 = 1 << 4;
    pub const NET: u32 = 1 << 5;
    pub const BATTERY: u32 = 1 << 6;
    pub const VOLUME: u32 = 1 << 7;
    pub const MEDIA: u32 = 1 << 8;
    pub const WEATHER: u32 = 1 << 9;
    pub const WINDOWS: u32 = 1 << 10;
    pub const TITLE: u32 = 1 << 11;
    pub const APPS: u32 = 1 << 12;
    pub const SPECTRUM: u32 = 1 << 13;
    pub const TIMER: u32 = 1 << 14;
    pub const PICTURE: u32 = 1 << 15;
    pub const DESKTOPS: u32 = 1 << 16;
    pub const KEYBOARD: u32 = 1 << 17;
    pub const BIN: u32 = 1 << 18;
    pub const AWAKE: u32 = 1 << 19;
    pub const SPECS: u32 = 1 << 20;
    pub const TRACK: u32 = 1 << 21;
    pub const ICONS: u32 = 1 << 22;
    pub const FILES: u32 = 1 << 23;
    pub const UPDATE: u32 = 1 << 24;
    pub const WIDGET: u32 = 1 << 25;
    pub const BUSY: u32 = 1 << 26;
    pub const GPU: u32 = 1 << 27;
    pub const HEAT: u32 = 1 << 28;
    pub const SHARED: u32 = 1 << 29;
    pub const DEVICES: u32 = 1 << 30;
    pub const WATCHED: u32 = 1 << 31;
    pub const ALL: u32 = u32::MAX;
}

#[derive(Clone, Default)]
pub struct Person {
    pub name: String,
    pub picture: String,
}

impl Person {
    fn read() -> Self {
        let var = |k: &str| std::env::var(k).unwrap_or_default();
        let home = var("USERPROFILE");
        let shared = std::path::PathBuf::from(var("PUBLIC")).join("AccountPictures");
        let own = std::fs::read_dir(shared).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).find_map(|id| {
            let machine = |key: String, name: &str| registry::get_str(registry::MACHINE, &key, name);
            let folder = machine(format!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList\{id}"), "ProfileImagePath")?;
            folder.eq_ignore_ascii_case(&home).then(|| machine(format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\AccountPicture\Users\{id}"), "Image96")).flatten()
        });
        let plain = std::path::PathBuf::from(var("ProgramData")).join(r"Microsoft\User Account Pictures\user-48.png");
        Self { name: var("USERNAME"), picture: own.filter(|f| std::path::Path::new(f).is_file()).unwrap_or_else(|| plain.to_string_lossy().into_owned()) }
    }
}

pub enum Msg {
    Media(Option<Track>),
    Song(Track),
    Pressed,
    Timeline(Span),
    Weather(String, weather::Answer),
    Apps(Vec<App>),
    Icon(String, Option<Image>),
    Picture(String, (u32, u32), Option<Image>),
    Bin(usize),
    Brightness(isize, Option<f32>),
    Colors(Palette),
    Painted,
    Behind(Image, Vec<((i32, i32), Image)>),
    Text(String, Option<(Option<(u64, u64)>, String)>),
    Files(String, Vec<(String, std::path::PathBuf)>),
    Rates(Option<Rates>),
    Devices(Vec<Device>),
    Watched(usize),
    Games(Vec<Game>),
    Agenda(String, Option<Vec<agenda::Event>>),
    Paper(String, Option<Paper>),
    Color(Option<String>),
    Found(String, Vec<(String, std::path::PathBuf)>),
    Wall(Option<Image>),
    Update(Status),
    Shared(u32, Gallery),
    Widget(String, u64, News),
    Turned(String, String),
}

struct Turn {
    chosen: String,
    every: u64,
    slot: u64,
    now: String,
    next: String,
}


pub struct Post {
    tx: Sender<Msg>,
    hwnd: isize,
}

impl Clone for Post {
    fn clone(&self) -> Self {
        Self { tx: self.tx.clone(), hwnd: self.hwnd }
    }
}

impl Post {
    pub fn send(&self, m: Msg) -> bool {
        let ok = self.tx.send(m).is_ok();
        unsafe {
            let _ = PostMessageW(Some(wins::hwnd(self.hwnd)), WM_APP, WPARAM(0), LPARAM(0));
        }
        ok
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Timer {
    Idle,
    Running(Instant),
    Paused(Duration),
    Rest(Instant),
    Up(Instant),
    Held(Duration),
    Done,
}

impl Timer {
    pub fn end(&self) -> Option<Instant> {
        if let Timer::Running(end) | Timer::Rest(end) = self { Some(*end) } else { None }
    }
    fn moves(&self) -> bool {
        self.end().is_some() || matches!(self, Timer::Up(_))
    }
}

pub const OWN_TIMER: &str = "own:";
pub const HISTORY: usize = 48;

#[derive(Default)]
pub struct Series {
    pub now: f32,
    pub past: VecDeque<f32>,
}

impl Series {
    fn push(&mut self, v: f32) {
        self.now = v;
        self.past.push_back(v);
        if self.past.len() > HISTORY {
            self.past.pop_front();
        }
    }
    pub fn peak(&self) -> f32 {
        self.past.iter().copied().fold(0.0, f32::max)
    }
}

pub type Due = (String, String, &'static str);

pub struct Feeds {
    pub cpu: Series,
    pub mem: Series,
    pub gpu: Series,
    pub heat: Series,
    pub down: Series,
    pub up: Series,
    pub memory: Memory,
    pub disk: (f32, f32),
    pub network: Network,
    pub battery: Option<Battery>,
    pub hears: Option<bool>,
    pub volume: Volume,
    pub media: Option<Track>,
    pub cover: Option<Rc<Image>>,
    pub weather: HashMap<String, Weather>,
    pub unknown: HashSet<String>,
    pub apps: Vec<App>,
    pub windows: Vec<Win>,
    pub active: isize,
    pub desktops: (usize, usize),
    pub language: [String; 2],
    pub person: Person,
    pub bin: usize,
    pub brightness: (isize, Option<f32>),
    pub mixer: Vec<audio::Source>,
    pub searching: bool,
    pub watching: bool,
    before: Option<u32>,
    dates: String,
    sought: Option<(f32, Instant)>,
    pub clips: Vec<String>,
    pub specs: Specs,
    pub busy: sensors::Busy,
    pub uptime: u64,
    pub awake: bool,
    pub palette: Option<Palette>,
    pub painted: bool,
    pub behind: Option<(Image, Vec<((i32, i32), Image)>)>,
    pub title: String,
    pub timers: HashMap<String, Timer>,
    pub rung: Vec<String>,
    pub rang: String,
    pub naps: bool,
    pub plan: Option<(crate::win::power::Power, Instant)>,
    pub months: HashMap<String, i32>,
    icons: RefCell<HashMap<String, (i32, Option<Rc<Image>>)>>,
    pictures: RefCell<HashMap<String, ((u32, u32), Option<Rc<Image>>)>>,
    failed: HashMap<String, u8>,
    toned: RefCell<HashMap<(String, u64), (Rc<Image>, Rc<Image>)>>,
    wanted_icons: RefCell<Vec<(String, i32)>>,
    wanted_pictures: RefCell<Vec<(String, (u32, u32))>>,
    two_sizes: RefCell<HashSet<String>>,
    turns: HashMap<String, Turn>,
    needs: u32,
    cities: HashSet<String>,
    post: Post,
    rx: Receiver<Msg>,
    remote: Option<Sender<Control>>,
    pressed: Pressed,
    apps_asked: Option<Instant>,
    fast: Instant,
    slow: Instant,
    weather_at: Instant,
    pub agendas: HashMap<String, Agenda>,
    agenda_at: Instant,
    pub papers: HashMap<String, Paper>,
    paper_at: Instant,
    papers_at: Instant,
    marks: Vec<String>,
    pub due: Due,
    pub devices: Vec<Device>,
    pub watched: Vec<Use>,
    pub wanting: Vec<isize>,
    pub games: Vec<Game>,
    games_at: Instant,
    plays: bool,
    watch: Option<Watch>,
    devices_at: Instant,
    warns: bool,
    warned: HashSet<String>,
    pub weak: Option<Device>,
    bin_at: Instant,
    busy_at: Instant,
    pub texts: HashMap<String, (Option<(u64, u64)>, Rc<str>)>,
    reading: HashSet<String>,
    pub wall: Option<Option<Image>>,
    pub update: Option<Status>,
    pub shared: Gallery,
    pub asked: u32,
    pub plates: bool,
    pub listed: Option<(String, Vec<(String, std::path::PathBuf)>)>,
    pub found: Option<(String, Vec<(String, std::path::PathBuf)>)>,
    pub news_found: bool,
    pub rates: Option<Rates>,
    pub asked_rates: bool,
    finding: bool,
    wanted_files: String,
    pub new_rates: bool,
    pub new_games: bool,
    rates_at: Instant,
    spends: bool,
    pub color: String,
    pub new_color: Option<Option<String>>,
    picking: bool,
    minute: u32,
    second: u16,
    pub paused: bool,
    pub widgets: HashMap<String, Runner>,
    pub wanted_widgets: Vec<Module>,
    pub allowed: Vec<String>,
    pub fonts: (String, String),
    pub still: bool,
    pub studio: bool,
    pub fresh_needs: bool,
    pub deeds: Vec<Deed>,
    pub count: u64,
    kept: Vec<Module>,
    pub read_once: HashSet<String>,
    asleep: HashSet<String>,
    loud: bool,
}

const FRAME: Duration = Duration::from_millis(33);

impl Feeds {
    pub fn new(hwnd: isize) -> Self {
        let (tx, rx) = channel();
        let now = Instant::now();
        Self {
            cpu: Series::default(),
            mem: Series::default(),
            gpu: Series::default(),
            heat: Series::default(),
            down: Series::default(),
            up: Series::default(),
            memory: Memory::default(),
            disk: (0.0, 0.0),
            network: Network::default(),
            battery: None,
            hears: None,
            volume: Volume::default(),
            media: None,
            cover: None,
            weather: HashMap::new(),
            unknown: HashSet::new(),
            apps: Vec::new(),
            windows: Vec::new(),
            active: 0,
            desktops: (1, 0),
            language: Default::default(),
            person: Person::default(),
            bin: 0,
            brightness: (0, None),
            mixer: Vec::new(),
            searching: false,
            watching: false,
            before: None,
            dates: String::new(),
            sought: None,
            clips: Vec::new(),
            specs: Vec::new(),
            busy: Default::default(),
            uptime: specs::uptime(),
            awake: false,
            palette: None,
            painted: false,
            behind: None,
            title: String::new(),
            timers: HashMap::new(),
            rung: Vec::new(),
            rang: String::new(),
            naps: false,
            plan: None,
            months: HashMap::new(),
            icons: RefCell::default(),
            pictures: RefCell::default(),
            failed: HashMap::new(),
            toned: RefCell::default(),
            wanted_icons: RefCell::default(),
            wanted_pictures: RefCell::default(),
            two_sizes: RefCell::default(),
            turns: HashMap::new(),
            needs: 0,
            cities: HashSet::new(),
            post: Post { tx, hwnd },
            rx,
            remote: None,
            pressed: Pressed::default(),
            apps_asked: None,
            fast: now,
            slow: now,
            weather_at: now,
            agendas: HashMap::new(),
            agenda_at: now,
            papers: HashMap::new(),
            paper_at: now,
            papers_at: now,
            marks: Vec::new(),
            due: Default::default(),
            devices: Vec::new(),
            watched: Vec::new(),
            wanting: Vec::new(),
            games: Vec::new(),
            games_at: now,
            plays: false,
            watch: None,
            devices_at: now,
            warns: false,
            warned: HashSet::new(),
            weak: None,
            bin_at: now,
            busy_at: now,
            texts: HashMap::new(),
            reading: HashSet::new(),
            wall: None,
            update: None,
            shared: Gallery::Unseen,
            asked: 0,
            plates: false,
            listed: None,
            found: None,
            news_found: false,
            rates: None,
            asked_rates: false,
            finding: false,
            wanted_files: String::new(),
            new_rates: false,
            new_games: false,
            rates_at: now,
            spends: false,
            color: String::new(),
            new_color: None,
            picking: false,
            minute: u32::MAX,
            second: u16::MAX,
            paused: false,
            widgets: HashMap::new(),
            wanted_widgets: Vec::new(),
            allowed: Vec::new(),
            fonts: Default::default(),
            still: false,
            studio: false,
            fresh_needs: false,
            deeds: Vec::new(),
            count: 0,
            kept: Vec::new(),
            read_once: HashSet::new(),
            asleep: HashSet::new(),
            loud: false,
        }
    }

    pub fn sample() -> Self {
        let mut f = Self::new(0);
        f.paused = true;
        f.still = true;
        f.hears = Some(true);
        f.color = "#F08CA6".into();
        f.fonts = ("Segoe UI Variable Text".into(), "Segoe UI Variable Display".into());
        for i in 0..HISTORY {
            let t = i as f32 * 0.31;
            f.cpu.push(0.24 + 0.16 * (t.sin() * (t * 0.37).cos()).abs() + 0.1 * (t * 1.9).sin().max(0.0));
            f.mem.push(0.46 + 0.03 * (t * 0.4).sin());
            f.gpu.push(0.3 + 0.35 * (t * 0.6).sin().max(0.0));
            f.heat.push(51.0 + 6.0 * (t * 0.3).sin());
            f.down.push(2.4e6 * (0.3 + (t * 0.8).sin().abs()));
            f.up.push(3.0e5 * (0.4 + (t * 0.5).cos().abs()));
        }
        f.memory = Memory { load: 0.46, used: 14.7, total: 32.0 };
        f.disk = (0.58, 412.0);
        f.network = Network { online: true, wifi: true, name: "Wi-Fi".into(), down: 0.0, up: 0.0 };
        f.volume = Volume { level: 0.62, muted: false };
        f.media = Some(Track { title: "Slow Dancing in the Dark Hours".into(), artist: "The Lanterns".into(), playing: true, art: None, span: Span { at: 74.0, length: 203.0, read: None } });
        let sleeve = Wallpaper { art: ArtStyle::Horizon, a: "#1B1030".into(), b: "#C2456B".into(), c: "#FFC38A".into(), ..Default::default() };
        f.cover = Some(Rc::new(art::render(&sleeve, 320, 320)));
        let marks = [("Files", "\u{E8B7}", 0x3E7BFA), ("Browser", "\u{E774}", 0xF2643D), ("Music", "\u{E8D6}", 0x1DB97A), ("Chat", "\u{E8BD}", 0x6C5CE7), ("Code", "\u{E943}", 0x2B2B33), ("Photos", "\u{E8B9}", 0xE0518D)];
        for (i, (name, glyph, color)) in marks.into_iter().enumerate() {
            f.apps.push(App { id: name.into(), name: name.into(), target: String::new() });
            let mut img = Image::blank(128, 128);
            if let Some(mut c) = Canvas::new(&mut img.data, 128, 128, 1.0) {
                let (r, base) = (Rect::new(6.0, 6.0, 116.0, 116.0), Color::rgb(color));
                c.fill(r, 30.0, Paint::Linear(base.mix(Color::WHITE, 0.25), base, 90.0));
                c.text_center(glyph, &Font::new(crate::view::ICONS, 56.0), r, Color::WHITE);
            }
            f.icons.borrow_mut().insert(name.into(), (i32::MAX, Some(Rc::new(img))));
            if i < 3 {
                f.windows.push(Win { hwnd: i as isize + 1, title: name.into(), app_id: name.into(), exe: String::new() });
            }
        }
        f.active = 2;
        f.desktops = (4, 1);
        f.language = ["EN".into(), "ENG".into()];
        f.person.name = "Alex".into();
        f.bin = 3;
        f.brightness = (0, Some(0.8));
        f.clips = ["Meet at the north entrance, 18:30", "#F08CA6", "https://example.org/setups"].map(String::from).into();
        f.mixer = [("Music", 0.7), ("Browser", 0.45), ("Chat", 1.0)].map(|(id, v)| audio::Source::sample(id, v)).into();
        let ahead = [(20815, 1, 7.0, 1.0), (20816, 61, 5.0, 2.0), (20817, 71, 1.0, -3.0), (20818, 0, 3.0, -4.0), (20819, 3, 6.0, 0.0)].map(|(day, code, high, low)| weather::Day { day, code, high, low }).to_vec();
        let hours = [(18, 1, 4.0), (21, 61, 3.0), (0, 61, 2.0), (3, 3, 2.0), (6, 71, 1.0), (9, 1, 2.0)].map(|(hour, code, celsius)| weather::Hour { hour, code, celsius, day: hour == 9 }).to_vec();
        f.weather.insert(String::new(), Weather { place: "Oslo".into(), celsius: 4.0, code: 1, day: true, ahead, hours, today: Some((6.0, 1.0)), sun: Some((9 * 60 + 18, 15 * 60 + 17)), shift: 3600, at: 0, air: Some(weather::Air { feels: 1.0, wind: 14.0, damp: 81, rain: Some(60) }) });
        f.uptime = 134;
        f.specs = [("Processor", "Ryzen 7 9800X3D"), ("Graphics", "GeForce RTX 5080"), ("Memory", "32 GB"), ("Display", "2560 \u{D7} 1440")].map(|(k, v)| (k, v.to_string())).to_vec();
        f.busy = [
            [("Chrome", 1840.0), ("Discord", 612.0), ("Spotify", 388.0), ("VS Code", 356.0), ("File Explorer", 214.0), ("Steam", 180.0)].map(|(n, v)| (n.to_string(), v)).to_vec(),
            [("Chrome", 0.114), ("VS Code", 0.062), ("Discord", 0.031), ("Spotify", 0.012), ("Steam", 0.008), ("File Explorer", 0.004)].map(|(n, v)| (n.to_string(), v)).to_vec(),
        ];
        f.agendas.insert(String::new(), Agenda { events: agenda::sample(), known: true, lost: 0 });
        f.papers.insert(String::new(), headlines::sample());
        f.due = ("Call with Mia".into(), agenda::wait(10), "\u{E787}");
        f.devices = devices::sample();
        f.watched = watched::sample();
        f.games = games::sample();
        f.rates = Some(rates::sample());
        for (g, (from, to, glyph)) in f.games.iter().zip([(0x1B2A49, 0xD98E73, "\u{E708}"), (0xE8C872, 0xB5473C, "\u{E826}"), (0x2B1B4E, 0x5FA8D3, "\u{E909}"), (0x234E52, 0xE9D8A6, "\u{E7E3}")]) {
            let mut img = Image::blank(192, 288);
            if let Some(mut c) = Canvas::new(&mut img.data, 192, 288, 1.0) {
                let r = Rect::new(0.0, 0.0, 192.0, 288.0);
                c.fill(r, 0.0, Paint::Linear(Color::rgb(from), Color::rgb(to), 70.0));
                c.text_center(glyph, &Font::new(crate::view::ICONS, 72.0), r, Color::WHITE.with_alpha(0.9));
            }
            f.pictures.borrow_mut().insert(g.cover.clone(), ((192, 288), Some(Rc::new(img))));
        }
        f.rang = "Tea".into();
        f.naps = true;
        f.dates = "1 January New year\n14 January Dentist\n2 January Mum".into();
        f.title = "Weekend plans".into();
        f
    }

    pub fn own_desk<'a>(&mut self, modules: impl Iterator<Item = &'a Module>) {
        self.apps = apps::list().unwrap_or_default();
        self.windows = wins::snapshot();
        (self.icons, self.media, self.battery, self.active, self.person) = (RefCell::default(), None, None, 0, Person::read());
        self.title = String::new();
        self.network = sensors::network();
        self.volume = audio::volume();
        self.bin = bin::count();
        for city in modules.filter(|m| matches!(m.kind.as_str(), "weather" | "sun")).map(|m| m.str("city").trim().to_string()) {
            self.weather.insert(city, Weather { place: "Here".into(), celsius: 7.0, code: 51, day: true, ..Default::default() });
        }
    }

    #[cfg(test)]
    pub fn minute_for_tests(&mut self, turn: u32) {
        if let Some(m) = &mut self.media {
            m.title = format!("Song number {turn}");
            m.artist = format!("Artist {}", turn * 7);
        }
        for (i, w) in self.windows.iter_mut().enumerate() {
            w.title = format!("Window {i} at minute {turn}");
        }
    }

    pub fn show_as(&mut self, id: &str, img: Image) {
        self.icons.borrow_mut().insert(id.into(), (i32::MAX, Some(Rc::new(img))));
    }

    pub fn fetch_now(&mut self) {
        for (id, size) in std::mem::take(&mut *self.wanted_icons.borrow_mut()) {
            let img = apps::icon(&id, size).map(Rc::new);
            self.icons.borrow_mut().insert(id, (size, img));
        }
        for (path, size) in std::mem::take(&mut *self.wanted_pictures.borrow_mut()) {
            let img = Image::load_to_cover(std::path::Path::new(&path), size).map(Rc::new);
            self.pictures.borrow_mut().insert(path, (size, img));
        }
    }

    pub fn want<'a>(&mut self, modules: impl Iterator<Item = &'a Module>) {
        let all: Vec<Module> = modules.cloned().collect();
        self.want_all(&all);
        self.kept = if all.iter().any(|m| m.kind == "script") { all } else { Vec::new() };
    }

    pub fn reread_specs(&mut self) {
        if !self.specs.is_empty() {
            self.specs = specs::read();
        }
    }

    fn want_all(&mut self, modules: &[Module]) {
        let (mut cities, mut texts) = (HashSet::new(), HashSet::new());
        let mut turning = HashSet::new();
        self.before = None;
        self.needs = 0;
        self.plates = false;
        self.wanted_widgets.clear();
        self.dates.clear();
        self.marks.clear();
        self.warns = false;
        self.plays = false;
        self.spends = false;
        let (mut links, mut sites) = (HashSet::new(), HashSet::new());
        for m in modules.iter().filter(|m| m.enabled) {
            self.plates |= m.kind == "apps" && m.str("shape") == "Rounded";
            self.needs |= crate::modules::needs(m);
            if m.kind == "user" && self.person.name.is_empty() {
                self.person = Person::read();
            }
            let every = if m.kind == "photo" && !m.str("path").is_empty() { ["Every 5 minutes", "Every hour", "Every day"].iter().position(|k| *k == m.str("turns")).map(|i| [300, 3600, 86_400][i]) } else { None };
            if let Some(every) = every {
                let path = m.str("path").to_string();
                turning.insert(m.id.clone());
                if self.turns.get(&m.id).is_none_or(|t| t.chosen != path || t.every != every) {
                    self.turns.insert(m.id.clone(), Turn { chosen: path.clone(), every, slot: u64::MAX, now: path.clone(), next: path });
                }
            }
            if m.kind == "dates" && m.on("mark") {
                self.dates.push_str(m.str("items"));
                self.dates.push('\n');
            }
            self.warns |= m.kind == "devices" && m.on("warn");
            self.plays |= m.kind == "games";
            self.spends |= m.kind == "rates";
            if m.kind == "agenda" {
                let own = agenda::links(m);
                if m.on("mark") {
                    let new: Vec<_> = own.iter().filter(|l| !self.marks.contains(l)).cloned().collect();
                    self.marks.extend(new);
                }
                links.extend(own);
            }
            if m.kind == "news" {
                sites.extend(headlines::links(m));
            }
            if m.kind == "script" {
                self.wanted_widgets.push(m.clone());
            }
            if matches!(m.kind.as_str(), "custom" | "script") && !m.str("path").is_empty() {
                texts.insert(m.str("path").to_string());
            }
            let city = m.str("city").trim();
            if matches!(m.kind.as_str(), "weather" | "sun") && !city.is_empty() {
                cities.insert(city.to_string());
            }
        }
        self.turns.retain(|id, _| turning.contains(id));
        self.texts.retain(|f, _| texts.contains(f));
        for f in texts {
            self.texts.entry(f).or_insert_with(|| (None, "".into()));
        }
        self.read_once.retain(|f| self.texts.contains_key(f));
        self.read_texts();
        self.run_widgets();
        self.loud = false;
        for i in self.widgets.values().map(|r| &r.info) {
            self.needs |= i.needs() & !bit::SPECTRUM;
            self.loud |= i.needs() & bit::SPECTRUM != 0 && !self.studio;
            if i.needs() & bit::WEATHER != 0 {
                cities.insert(i.city.trim().to_string());
            }
        }
        if !self.still && (links.len() != self.agendas.len() || links.iter().any(|l| !self.agendas.contains_key(l))) {
            self.agendas.retain(|l, _| links.contains(l));
            for l in links {
                self.agendas.entry(l).or_default();
            }
            self.agenda_at = Instant::now() + Duration::from_millis(1500);
        }
        if !self.still && (sites.len() != self.papers.len() || sites.iter().any(|l| !self.papers.contains_key(l))) {
            self.papers.retain(|l, _| sites.contains(l));
            for l in sites {
                self.papers.entry(l).or_default();
            }
            self.paper_at = Instant::now() + Duration::from_millis(1500);
        }
        if self.spends && self.rates.is_none() && !self.asked_rates {
            self.rates_at = Instant::now();
        }
        if self.plays && self.games.is_empty() {
            self.games_at = Instant::now();
        } else if !self.plays && !self.searching && !self.still {
            self.games = Vec::new();
        }
        if !self.still && (self.needs & bit::WATCHED != 0) != self.watch.is_some() {
            let post = self.post.clone();
            self.watch = if self.watch.is_none() { Watch::new(move |n| {
                post.send(Msg::Watched(n));
            }) } else { None };
            self.watched = if self.watch.is_some() { watched::list() } else { Vec::new() };
        }
        if cities != self.cities {
            self.weather.retain(|c, _| cities.contains(c));
            self.unknown.retain(|c| cities.contains(c));
            self.cities = cities;
            self.weather_at = Instant::now() + Duration::from_millis(1200);
        }
        if self.needs & bit::MEDIA != 0 {
            self.want_media();
        }
        if self.needs & bit::SPECS != 0 && self.specs.is_empty() {
            self.specs = specs::read();
        }
        if self.needs & bit::APPS != 0 {
            self.load_apps();
        }
        if self.needs & (bit::WINDOWS | bit::TITLE | bit::DESKTOPS | bit::KEYBOARD) != 0 {
            self.scan_windows();
        }
        audio::listen(self.listens() && !self.paused);
        self.fast = Instant::now();
        self.slow = self.fast;
    }

    fn listens(&self) -> bool {
        self.needs & bit::SPECTRUM != 0 || self.loud
    }

    pub fn rest_widgets(&mut self, asleep: Option<HashSet<String>>) {
        self.asleep = asleep.unwrap_or_else(|| std::mem::take(&mut self.asleep));
        for (id, r) in &mut self.widgets {
            let rest = self.paused || self.asleep.contains(id);
            if std::mem::replace(&mut r.resting, rest) != rest {
                r.tell(Ask::Rest(rest));
            }
        }
    }

    fn settle_widgets(&mut self) {
        if std::mem::take(&mut self.fresh_needs) {
            let all = std::mem::take(&mut self.kept);
            let open = self.before.is_some();
            self.want_all(&all);
            self.look_at_pc(open);
            self.kept = all;
            self.inform(bit::ALL);
        }
    }

    pub fn read_battery(&mut self) -> u32 {
        let b = sensors::battery();
        if b == self.battery {
            return 0;
        }
        self.battery = b;
        bit::BATTERY
    }

    pub fn look_for_update(&self, only_kept: bool) {
        let post = self.post();
        thread("update", move || {
            let found = if only_kept { update::ready().map(Status::Ready) } else { Some(update::look()) };
            if let Some(s) = found {
                post.send(Msg::Update(s));
            }
        });
    }

    pub fn look_in_gallery(&mut self) {
        self.shared = Gallery::Asking;
        self.asked += 1;
        let (post, turn) = (self.post(), self.asked);
        thread("gallery", move || {
            post.send(Msg::Shared(turn, gallery::ask()));
        });
    }

    pub fn timing(&self) -> bool {
        self.timers.values().any(|t| t.end().is_some())
    }

    pub fn copied(&mut self, text: String) {
        self.clips.retain(|c| *c != text);
        self.clips.insert(0, text);
        self.clips.truncate(30);
    }

    pub fn want_media(&mut self) {
        self.needs |= bit::MEDIA;
        if self.remote.is_none() {
            self.remote = Some(media::start(self.post.clone()));
        }
    }

    pub fn pause(&mut self, on: bool) {
        self.paused = on;
        audio::listen(self.listens() && !on);
        self.rest_widgets(None);
        if !on {
            self.fast = Instant::now();
            self.slow = self.fast;
        }
    }

    pub fn load_apps(&mut self) {
        if self.apps_asked.is_none_or(|t| t.elapsed() > Duration::from_secs(300)) {
            self.apps_asked = Some(Instant::now());
            self.reload_apps();
        }
    }

    pub fn reload_apps(&self) {
        let post = self.post.clone();
        thread("apps", move || match helper::apps() {
            Ok(list) => drop(post.send(Msg::Apps(list))),
            Err(e) => {
                crate::store::log("apps", e);
                post.send(Msg::Apps(Vec::new()));
            }
        });
    }

    pub fn throw_away(&self, list: Vec<String>) {
        let post = self.post.clone();
        thread("bin", move || {
            files::throw_away(&list);
            post.send(Msg::Bin(bin::count()));
        });
    }

    pub fn empty_bin(&self) {
        let post = self.post.clone();
        bin::empty(move |left| {
            post.send(Msg::Bin(left));
        });
    }

    pub fn scan_windows(&mut self) -> u32 {
        let list = if self.needs & bit::WINDOWS != 0 || self.searching { wins::snapshot() } else { Vec::new() };
        let mut order: Vec<Win> = Vec::with_capacity(list.len());
        for old in &self.windows {
            if let Some(w) = list.iter().find(|w| w.hwnd == old.hwnd) {
                order.push(w.clone());
            }
        }
        order.extend(list.iter().filter(|w| !self.windows.iter().any(|o| o.hwnd == w.hwnd)).cloned());
        let changed = if order != self.windows { bit::WINDOWS } else { 0 };
        self.windows = order;
        let here = &self.windows;
        self.wanting.retain(|h| here.iter().any(|w| w.hwnd == *h) || wins::elsewhere(wins::hwnd(*h)));
        changed | self.scan_front()
    }

    fn read_desktops(&mut self) -> u32 {
        if self.needs & bit::DESKTOPS == 0 {
            return 0;
        }
        let now = desktops::read();
        if std::mem::replace(&mut self.desktops, now) == now { 0 } else { bit::DESKTOPS }
    }

    fn read_language(&mut self) -> u32 {
        if self.needs & bit::KEYBOARD == 0 {
            return 0;
        }
        let now = keyboard::language();
        if now[0].is_empty() || now == self.language {
            return 0;
        }
        self.language = now;
        bit::KEYBOARD
    }

    pub fn find_games(&mut self) {
        self.games_at = Instant::now() + Duration::from_secs(20 * 60);
        let post = self.post.clone();
        thread("games", move || {
            post.send(Msg::Games(games::list()));
        });
    }

    pub fn forget_rates(&mut self) {
        self.asked_rates = false;
        if !self.spends {
            self.rates = None;
        }
    }

    pub fn forget_games(&mut self) {
        if !self.plays {
            self.games = Vec::new();
        }
    }

    pub fn calls(&mut self, h: isize) -> bool {
        let new = h != self.active && !self.wanting.contains(&h) && (self.windows.iter().any(|w| w.hwnd == h) || wins::is_app(wins::hwnd(h)) || wins::elsewhere(wins::hwnd(h)));
        if new {
            self.wanting.push(h);
        }
        new
    }

    pub fn scan_front(&mut self) -> u32 {
        let front = unsafe { GetForegroundWindow() };
        let mut changed = self.read_desktops();
        let ours = wins::class(front) == "LuxurySurface";
        if ours {
            return changed;
        }
        changed |= self.read_language();
        let real = wins::is_app(front);
        let (active, title) = if real { (front.0 as isize, wins::title(front)) } else { (0, String::new()) };
        if active != self.active {
            self.active = active;
            self.wanting.retain(|h| *h != active);
            changed |= bit::WINDOWS | bit::TITLE;
        }
        if title != self.title {
            self.title = title;
            changed |= bit::TITLE;
        }
        changed
    }

    fn ring(&mut self, now: Instant) -> u32 {
        let mut changed = 0;
        for (id, t) in &mut self.timers {
            if t.end().is_some_and(|end| end <= now) {
                *t = if matches!(t, Timer::Rest(_)) { Timer::Idle } else { Timer::Done };
                self.rung.push(id.clone());
                changed = bit::TIMER;
                unsafe {
                    let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(windows::Win32::UI::WindowsAndMessaging::MB_ICONASTERISK);
                }
            }
        }
        changed
    }

    fn turn_photos(&mut self) {
        for (id, t) in &mut self.turns {
            let slot = if t.every == 86_400 { clock::today() as u64 } else { unix() / t.every };
            if std::mem::replace(&mut t.slot, slot) == slot {
                continue;
            }
            let (post, id, chosen) = (self.post.clone(), id.clone(), t.chosen.clone());
            thread("photo", move || {
                if let Some(p) = files::beside(std::path::Path::new(&chosen), slot) {
                    post.send(Msg::Turned(id, p.to_string_lossy().into_owned()));
                }
            });
        }
    }

    pub fn photo(&self, m: &Module, size: (u32, u32)) -> Option<Rc<Image>> {
        match self.turns.get(&m.id) {
            Some(t) => self.picture(&t.next, size).or_else(|| self.picture(&t.now, size)),
            None => self.picture(m.str("path"), size),
        }
    }

    pub fn tick(&mut self, now: Instant) -> u32 {
        let mut changed = self.ring(now);
        if self.paused {
            return changed;
        }
        let t = clock::now();
        let minute = t.wHour as u32 * 60 + t.wMinute as u32;
        if minute != self.minute {
            self.minute = minute;
            self.uptime = specs::uptime();
            changed |= bit::CLOCK;
        }
        self.turn_photos();
        if t.wSecond != self.second {
            self.second = t.wSecond;
            changed |= bit::SECONDS;
            if self.follows_track() {
                changed |= bit::TRACK;
            }
            if self.timers.values().any(Timer::moves) {
                changed |= bit::TIMER;
            }
        }
        if now >= self.fast {
            self.fast = now + Duration::from_millis(2000);
            if self.needs & bit::CPU != 0 {
                self.cpu.push(sensors::cpu());
                changed |= bit::CPU;
            }
            if self.needs & bit::GPU != 0 {
                self.gpu.push(sensors::gpu());
                changed |= bit::GPU;
            }
            if self.needs & bit::NET != 0 {
                let n = sensors::network();
                self.down.push(n.down);
                self.up.push(n.up);
                self.network = n;
                changed |= bit::NET;
            }
            changed |= self.read_desktops() | self.read_language();
            self.read_texts();
            if self.needs & bit::VOLUME != 0 {
                changed |= self.read_volume();
            }
        }
        if now >= self.slow {
            self.slow = now + Duration::from_secs(10);
            if self.needs & bit::MEMORY != 0 {
                self.memory = sensors::memory();
                self.mem.push(self.memory.load);
                changed |= bit::MEMORY;
            }
            if self.needs & bit::HEAT != 0 {
                self.heat.push(sensors::gpu_heat().unwrap_or(0.0));
                changed |= bit::HEAT;
            }
            if self.needs & bit::DISK != 0 {
                self.disk = sensors::disk();
                changed |= bit::DISK;
            }
            if self.needs & bit::BATTERY != 0 {
                changed |= self.read_battery();
            }
        }
        if self.needs & bit::BUSY != 0 && now >= self.busy_at {
            self.busy_at = now + Duration::from_secs(5);
            self.busy = sensors::busy();
            changed |= bit::BUSY;
        }
        if self.needs & bit::BIN != 0 && now >= self.bin_at {
            self.bin_at = now + Duration::from_secs(60);
            let post = self.post.clone();
            thread("bin", move || {
                post.send(Msg::Bin(bin::count()));
            });
        }
        if self.needs & bit::DEVICES != 0 && now >= self.devices_at {
            self.devices_at = now + Duration::from_secs(120);
            let post = self.post.clone();
            thread("devices", move || {
                post.send(Msg::Devices(devices::list()));
            });
        }
        if now >= self.weather_at && !self.cities.is_empty() {
            self.weather_at = now + Duration::from_secs(20 * 60);
            for city in self.cities.iter().cloned() {
                let post = self.post.clone();
                thread("weather", move || {
                    let w = weather::fetch(&city);
                    post.send(Msg::Weather(city, w));
                });
            }
        }
        if self.spends && now >= self.rates_at {
            self.rates_at = now + Duration::from_secs(6 * 3600 + 60);
            self.asked_rates = false;
            self.want_rates();
        }
        if self.plays && now >= self.games_at {
            self.find_games();
        }
        if now >= self.agenda_at && !self.agendas.is_empty() {
            self.agenda_at = now + Duration::from_secs(15 * 60);
            for link in self.agendas.keys().cloned() {
                let post = self.post.clone();
                thread("agenda", move || {
                    let events = agenda::fetch(&link);
                    post.send(Msg::Agenda(link, events));
                });
            }
        }
        if now >= self.paper_at && !self.papers.is_empty() {
            let all = now >= self.papers_at;
            if all {
                self.papers_at = now + Duration::from_secs(30 * 60);
            }
            self.paper_at = self.papers_at;
            for link in self.papers.iter().filter(|(_, p)| all || !p.known || p.lost > 0).map(|(l, _)| l.clone()) {
                let post = self.post.clone();
                thread("headlines", move || {
                    let paper = headlines::fetch(&link);
                    post.send(Msg::Paper(link, paper));
                });
            }
        }
        if self.needs & bit::SPECTRUM != 0 && audio::playing() {
            changed |= bit::SPECTRUM;
        }
        self.inform(changed);
        changed
    }

    fn follows_track(&self) -> bool {
        (self.watching || self.needs & bit::TRACK != 0) && self.media.as_ref().is_some_and(Track::moves)
    }

    pub fn next(&self, now: Instant) -> Option<Instant> {
        let rings = self.timers.values().filter_map(Timer::end).min();
        if self.paused {
            return rings;
        }
        let t = clock::now();
        let to_second = Duration::from_millis(1005 - t.wMilliseconds.min(999) as u64);
        let ticking = self.needs & bit::SECONDS != 0 || self.follows_track() || (self.needs & bit::TIMER != 0 && self.timers.values().any(Timer::moves));
        let at = now + if ticking { to_second } else { to_second + Duration::from_secs(59 - t.wSecond.min(59) as u64) };
        let mut at = rings.map_or(at, |r| r.min(at));
        if self.needs & (bit::CPU | bit::GPU | bit::NET | bit::VOLUME | bit::DESKTOPS | bit::KEYBOARD | bit::FILES) != 0 {
            at = at.min(self.fast);
        }
        if self.needs & (bit::MEMORY | bit::HEAT | bit::DISK | bit::BATTERY) != 0 {
            at = at.min(self.slow);
        }
        if self.needs & bit::BIN != 0 {
            at = at.min(self.bin_at);
        }
        if self.needs & bit::DEVICES != 0 {
            at = at.min(self.devices_at);
        }
        if self.needs & bit::BUSY != 0 {
            at = at.min(self.busy_at);
        }
        if !self.cities.is_empty() {
            at = at.min(self.weather_at);
        }
        if !self.agendas.is_empty() {
            at = at.min(self.agenda_at);
        }
        if self.spends {
            at = at.min(self.rates_at);
        }
        if self.plays {
            at = at.min(self.games_at);
        }
        if !self.papers.is_empty() {
            at = at.min(self.paper_at);
        }
        if self.needs & bit::SPECTRUM != 0 {
            at = at.min(now + if audio::playing() { FRAME * if crate::view::calm() { 3 } else { 1 } } else { Duration::from_millis(400) });
        }
        Some(at)
    }

    pub fn read_brightness(&mut self, monitor: isize) {
        if self.brightness.0 != monitor {
            self.brightness = (monitor, None);
        }
        let post = self.post.clone();
        thread("brightness", move || {
            post.send(Msg::Brightness(monitor, brightness::read(monitor)));
        });
    }

    fn read_texts(&mut self) {
        for (f, seen) in self.texts.iter().map(|(f, t)| (f.clone(), t.0)) {
            if !self.reading.insert(f.clone()) {
                continue;
            }
            let post = self.post.clone();
            thread("texts", move || {
                let now = files::stamp(&f);
                let new = (now != seen).then(|| (now, files::read(&f).unwrap_or_default()));
                post.send(Msg::Text(f, new));
            });
        }
    }

    pub fn list_folder(&self, dir: String) {
        let post = self.post.clone();
        thread("folder", move || {
            let list = files::newest(std::path::Path::new(&dir), 12);
            post.send(Msg::Files(dir, list));
        });
    }

    pub fn want_rates(&mut self) {
        if !std::mem::replace(&mut self.asked_rates, true) {
            let post = self.post.clone();
            thread("rates", move || {
                post.send(Msg::Rates(rates::today(unix())));
            });
        }
    }

    pub fn pick_color(&mut self) {
        if !std::mem::replace(&mut self.picking, true) {
            let post = self.post.clone();
            thread("colour", move || {
                post.send(Msg::Color(crate::win::dropper::pick()));
            });
        }
    }

    pub fn find_files(&mut self, q: String) {
        self.wanted_files.clone_from(&q);
        if std::mem::replace(&mut self.finding, true) {
            return;
        }
        let post = self.post.clone();
        thread("find", move || {
            let list = search::ask(&q);
            post.send(Msg::Found(q, list));
        });
    }

    pub fn read_volume(&mut self) -> u32 {
        let v = audio::volume();
        if v == self.volume {
            return 0;
        }
        self.volume = v;
        bit::VOLUME
    }

    pub fn drain(&mut self) -> u32 {
        let mut changed = 0;
        while let Ok(m) = self.rx.try_recv() {
            changed |= match m {
                Msg::Media(mut t) => {
                    self.cover = t.as_mut().and_then(|t| t.art.take()).map(Rc::new);
                    t.iter_mut().for_each(|t| self.pressed.hold(t, self.media.as_ref()));
                    self.media = t;
                    bit::MEDIA
                }
                Msg::Song(mut t) => {
                    self.cover.take_if(|_| !self.media.as_ref().is_some_and(|m| m.same(&t)));
                    self.pressed.hold(&mut t, self.media.as_ref());
                    self.media = Some(t);
                    bit::MEDIA
                }
                Msg::Pressed => {
                    self.media.iter_mut().for_each(|t| self.pressed.press(t));
                    bit::MEDIA
                }
                Msg::Timeline(_) if self.sought.is_some_and(|s| s.1.elapsed() < Duration::from_millis(700)) => 0,
                Msg::Timeline(span) => {
                    self.media.iter_mut().for_each(|t| t.span = span);
                    bit::TRACK
                }
                Msg::Weather(city, w) => {
                    match w {
                        _ if !self.cities.contains(&city) => {}
                        weather::Answer::Found(w) => {
                            self.unknown.remove(&city);
                            self.weather.insert(city, w);
                        }
                        weather::Answer::Unknown => drop(self.unknown.insert(city)),
                        weather::Answer::Offline => self.weather_at = self.weather_at.min(Instant::now() + Duration::from_secs(90)),
                    }
                    bit::WEATHER
                }
                Msg::Apps(list) if list.is_empty() => {
                    self.apps_asked = None;
                    0
                }
                Msg::Apps(list) => {
                    self.apps = list;
                    bit::APPS
                }
                Msg::Icon(id, img) => {
                    self.note(&id, img.is_some());
                    if let (Some(img), Some(slot)) = (img, self.icons.borrow_mut().get_mut(&id)) {
                        slot.1 = Some(Rc::new(img));
                    }
                    bit::APPS | bit::WINDOWS | bit::ICONS
                }
                Msg::Colors(c) => {
                    self.palette = Some(c);
                    0
                }
                Msg::Painted => {
                    self.painted = true;
                    0
                }
                Msg::Text(f, new) => {
                    self.reading.remove(&f);
                    let first = self.read_once.insert(f.clone());
                    let fresh = match (self.texts.get_mut(&f), new) {
                        (Some(t), Some((stamp, words))) => {
                            *t = (stamp, words.into());
                            true
                        }
                        _ => first,
                    };
                    if fresh && self.wanted_widgets.iter().any(|m| m.str("path") == f) {
                        self.run_widgets();
                    }
                    if fresh { bit::FILES } else { 0 }
                }
                Msg::Widget(id, number, news) => self.hear(id, number, news),
                Msg::Update(s) => {
                    self.update = Some(s);
                    bit::UPDATE
                }
                Msg::Shared(turn, g) if turn == self.asked => {
                    self.shared = g;
                    bit::SHARED
                }
                Msg::Shared(..) => 0,
                Msg::Wall(img) => {
                    self.wall = Some(img);
                    0
                }
                Msg::Files(dir, list) => {
                    self.listed = Some((dir, list));
                    0
                }
                Msg::Agenda(link, events) => match (self.agendas.get_mut(&link), events) {
                    (Some(a), Some(events)) => {
                        *a = Agenda { events, known: true, lost: 0 };
                        bit::CLOCK | bit::SHARED
                    }
                    (Some(a), None) => {
                        a.lost = a.lost.saturating_add(1);
                        if a.lost < 4 {
                            self.agenda_at = self.agenda_at.min(Instant::now() + Duration::from_secs(90 << a.lost));
                        }
                        bit::CLOCK | bit::SHARED
                    }
                    _ => 0,
                },
                Msg::Paper(link, paper) => match (self.papers.get_mut(&link), paper) {
                    (Some(p), Some(paper)) => {
                        *p = paper;
                        bit::CLOCK | bit::SHARED
                    }
                    (Some(p), None) => {
                        p.lost = p.lost.saturating_add(1);
                        self.paper_at = self.paper_at.min(Instant::now() + Duration::from_secs(120 << p.lost.min(3)));
                        bit::CLOCK | bit::SHARED
                    }
                    _ => 0,
                },
                Msg::Games(list) if !self.plays && !self.searching => {
                    drop(list);
                    0
                }
                Msg::Games(list) => {
                    if self.games == list { 0 } else { self.games = list; self.new_games = true; bit::PICTURE }
                }
                Msg::Watched(n) => {
                    let Some(w) = &self.watch else { continue };
                    w.arm(n);
                    let list = watched::list();
                    if self.watched == list { 0 } else { self.watched = list; bit::WATCHED }
                }
                Msg::Devices(list) => {
                    self.warned.retain(|n| list.iter().all(|d| d.name != *n || d.level <= 25));
                    if let Some(d) = list.iter().find(|d| self.warns && d.level <= 15 && !self.warned.contains(&d.name)) {
                        self.warned.insert(d.name.clone());
                        self.weak = Some(d.clone());
                    }
                    if self.devices == list { 0 } else { self.devices = list; bit::DEVICES }
                }
                Msg::Rates(r) => {
                    let old = r.as_ref().map_or(rates::FRESH, |r| unix().saturating_sub(r.at)).min(rates::FRESH);
                    self.rates_at = Instant::now() + Duration::from_secs(if old == rates::FRESH { 600 } else { rates::FRESH - old + 60 });
                    self.asked_rates = old == rates::FRESH;
                    self.rates = r.or(self.rates.take()).filter(|_| self.searching || self.spends);
                    self.new_rates = true;
                    if self.spends { bit::CLOCK } else { 0 }
                }
                Msg::Color(c) => {
                    self.picking = false;
                    self.new_color = Some(c);
                    0
                }
                Msg::Found(q, list) => {
                    self.finding = false;
                    if self.searching && q != self.wanted_files {
                        self.find_files(self.wanted_files.clone());
                    } else {
                        self.found = Some((q, list)).filter(|_| self.searching);
                        self.news_found = true;
                    }
                    0
                }
                Msg::Behind(img, others) => {
                    self.behind = Some((img, others));
                    0
                }
                Msg::Brightness(m, v) => {
                    self.brightness = (m, v);
                    bit::VOLUME
                }
                Msg::Bin(n) => {
                    if std::mem::replace(&mut self.bin, n) == n { 0 } else { bit::BIN }
                }
                Msg::Turned(id, path) => {
                    self.turns.get_mut(&id).map_or(0, |t| {
                        t.next = path;
                        bit::PICTURE
                    })
                }
                Msg::Picture(path, size, img) => {
                    self.note(&path, img.is_some());
                    if img.is_some() {
                        for t in self.turns.values_mut().filter(|t| t.next == path && t.now != path) {
                            self.pictures.borrow_mut().remove(&t.now);
                            t.now = path.clone();
                        }
                    }
                    if let (Some(img), Some(slot)) = (img, self.pictures.borrow_mut().get_mut(&path))
                        && slot.0 == size
                    {
                        slot.1 = Some(Rc::new(img));
                    }
                    bit::PICTURE
                }
            };
        }
        self.settle_widgets();
        self.inform(changed);
        changed
    }

    fn note(&mut self, key: &str, worked: bool) {
        if worked {
            self.failed.remove(key);
        } else {
            *self.failed.entry(key.into()).or_default() += 1;
        }
    }

    pub fn retry(&mut self) -> u32 {
        let (mut icons, mut pictures, mut changed) = (self.icons.borrow_mut(), self.pictures.borrow_mut(), 0);
        for (key, _) in self.failed.iter().filter(|f| *f.1 < 6) {
            let waiting = match icons.get_mut(key) {
                Some(i) if i.1.is_some() => std::mem::take(&mut i.0) != 0,
                _ => icons.remove(key).is_some(),
            };
            let missing = match pictures.get_mut(key) {
                Some(p) if p.1.is_some() => std::mem::take(&mut p.0) != (0, 0),
                _ => pictures.remove(key).is_some(),
            };
            changed |= if waiting { bit::APPS | bit::WINDOWS } else { 0 } | if missing { bit::PICTURE } else { 0 };
        }
        changed
    }

    pub fn control(&mut self, c: Control) {
        if c == Control::Toggle {
            self.post.send(Msg::Pressed);
        }
        if self.remote.as_ref().is_none_or(|r| r.send(c).is_err()) {
            let r = media::start(self.post.clone());
            let _ = r.send(c);
            self.remote = Some(r);
        }
    }

    pub fn hurry(&mut self) {
        self.fast = self.fast.min(Instant::now() + Duration::from_millis(600));
    }

    pub fn look_at_pc(&mut self, on: bool) {
        if on && self.before.is_none() {
            self.before = Some(self.needs);
            self.needs |= bit::CPU | bit::GPU | bit::HEAT | bit::MEMORY | bit::DISK | bit::NET | bit::BUSY;
            self.fast = Instant::now();
            (self.slow, self.busy_at) = (self.fast, self.fast);
        } else if let Some(needs) = self.before.take_if(|_| !on) {
            self.needs = needs;
            if needs & bit::BUSY == 0 {
                self.busy = Default::default();
            }
        }
    }

    pub fn seek(&mut self, part: f32) {
        if let Some(t) = self.media.as_mut().filter(|t| t.span.length > 0.0) {
            (t.span.at, t.span.read) = (t.span.length * part.clamp(0.0, 1.0), Some(Instant::now()));
            self.sought = Some((t.span.at, Instant::now()));
        }
    }

    pub fn jump(&mut self) {
        if let Some((at, _)) = self.sought {
            self.control(Control::Seek((at * 1000.0) as u32));
        }
    }

    pub fn icon(&self, id: &str, size: i32) -> Option<Rc<Image>> {
        let size = [32, 48, 64, 96, 128, 160, 192].into_iter().find(|s| *s >= size).unwrap_or(256);
        let known = self.icons.borrow().get(id).cloned();
        if id.is_empty() || known.as_ref().is_some_and(|(had, img)| *had >= size || img.is_none()) {
            return known.and_then(|k| k.1);
        }
        let mut w = self.wanted_icons.borrow_mut();
        match w.iter_mut().find(|(k, _)| k == id) {
            Some(w) => w.1 = w.1.max(size),
            None => w.push((id.into(), size)),
        }
        known.and_then(|k| k.1)
    }

    pub fn toned(&self, id: &str, size: i32, tones: [Color; 3]) -> Option<Rc<Image>> {
        self.made(id, size, crate::view::key_of(&tones.map(Color::to_hex)), |i| i.toned(tones))
    }

    pub fn app_icon(&self, id: &str, size: i32) -> Option<Rc<Image>> {
        if self.plates { self.plated(id, size) } else { self.icon(id, size) }
    }

    pub fn plated(&self, id: &str, size: i32) -> Option<Rc<Image>> {
        let step = (size.max(32) as u32).next_multiple_of(32);
        self.made(id, size, step as u64, |i| crate::gfx::plate::plate(i, i.w.max(i.h).min(step * 2)))
    }

    fn made(&self, id: &str, size: i32, how: u64, make: impl FnOnce(&Image) -> Image) -> Option<Rc<Image>> {
        let source = self.icon(id, size)?;
        let key = (id.to_string(), how);
        let mut all = self.toned.borrow_mut();
        if let Some((_, img)) = all.get(&key).filter(|(from, _)| Rc::ptr_eq(from, &source)) {
            return Some(img.clone());
        }
        if all.keys().filter(|k| k.0 == id).count() > 2 {
            all.retain(|k, _| k.0 != id);
        }
        if all.len() > 64 {
            all.clear();
        }
        let img = Rc::new(make(&source));
        all.insert(key, (source, img.clone()));
        Some(img)
    }

    pub fn post(&self) -> Post {
        self.post.clone()
    }

    pub fn forget_icons(&self) {
        let mut icons = self.icons.borrow_mut();
        icons.retain(|_, (_, img)| img.is_some());
        icons.values_mut().for_each(|i| i.0 = 0);
    }

    pub fn tidy(&self, p: &Profile) {
        let parts = || p.surfaces.iter().filter(|s| s.enabled).flat_map(|s| &s.modules).filter(|m| m.enabled);
        let mut icons: HashSet<String> = parts().filter(|m| m.kind == "apps").flat_map(|m| m.list("pinned")).collect();
        icons.extend(parts().filter(|m| m.kind == "group").flat_map(|m| m.list("apps")));
        icons.extend(self.windows.iter().map(|w| self.owner(w).map_or(&w.exe, |a| &a.id).clone()));
        icons.extend(self.mixer.iter().map(|s| s.exe.clone()));
        icons.extend(parts().filter_map(crate::modules::own_picture));
        icons.extend(parts().filter(|m| m.kind == "title").map(|_| apps::DESKTOP.to_string()));
        icons.extend([apps::BIN_FULL, apps::BIN_EMPTY].map(String::from).into_iter().filter(|_| parts().any(|m| m.kind == "bin")));
        self.icons.borrow_mut().retain(|id, _| icons.contains(id));
        self.toned.borrow_mut().retain(|(id, _), _| icons.contains(id));
        let mut photos: HashSet<&str> = parts().filter(|m| m.kind == "photo").map(|m| m.str("path")).collect();
        photos.extend(self.turns.values().flat_map(|t| [t.now.as_str(), t.next.as_str()]));
        photos.extend(self.widgets.values().flat_map(|r| r.pictures()));
        photos.extend(self.games.iter().map(|g| g.cover.as_str()).filter(|_| self.plays));
        let me = parts().any(|m| m.kind == "user");
        self.pictures.borrow_mut().retain(|path, _| photos.contains(path.as_str()) || (me && *path == self.person.picture));
        self.icons.borrow_mut().shrink_to_fit();
        self.two_sizes.borrow_mut().clear();
    }

    pub fn picture(&self, path: &str, (w, h): (u32, u32)) -> Option<Rc<Image>> {
        if path.is_empty() {
            return None;
        }
        let size = (w.next_multiple_of(32).min(3840), h.next_multiple_of(32).min(3840));
        let known = self.pictures.borrow().get(path).cloned();
        if known.as_ref().is_some_and(|(had, img)| (had.0 >= size.0 && had.1 >= size.1 && (had.0 <= size.0 * 2 || had.1 <= size.1 * 2)) || img.is_none()) {
            return known.and_then(|k| k.1);
        }
        let had = known.as_ref().map_or((0, 0), |k| k.0);
        let far = had.0 > size.0 * 2 && had.1 > size.1 * 2;
        if far && self.two_sizes.borrow().contains(path) {
            return known.and_then(|k| k.1);
        }
        if !far && had != (0, 0) {
            self.two_sizes.borrow_mut().insert(path.into());
        }
        let mut w = self.wanted_pictures.borrow_mut();
        match w.iter_mut().find(|(k, _)| k == path) {
            Some(w) => w.1 = (w.1.0.max(size.0), w.1.1.max(size.1)),
            None => w.push((path.into(), if far { size } else { (had.0.max(size.0), had.1.max(size.1)) })),
        }
        known.and_then(|k| k.1)
    }

    pub fn load_wanted(&self) {
        let icons = std::mem::take(&mut *self.wanted_icons.borrow_mut());
        let pictures = std::mem::take(&mut *self.wanted_pictures.borrow_mut());
        if icons.is_empty() && pictures.is_empty() {
            return;
        }
        {
            let (mut a, mut b) = (self.icons.borrow_mut(), self.pictures.borrow_mut());
            icons.iter().for_each(|(k, size)| a.entry(k.clone()).or_default().0 = *size);
            pictures.iter().for_each(|(k, size)| b.entry(k.clone()).or_default().0 = *size);
        }
        let post = self.post.clone();
        let own: HashMap<String, std::path::PathBuf> = icons.iter().filter_map(|(id, _)| Some((id.clone(), apps::chosen_icon(&self.app(id)?.name)?))).collect();
        thread("images", move || {
            let any = !icons.is_empty();
            for (id, size) in icons {
                let img = own.get(&id).and_then(|f| Image::load(f, size as u32)).or_else(|| helper::icon(&id, size));
                post.send(Msg::Icon(id, img));
            }
            for (path, size) in pictures {
                let img = Image::load_to_cover(std::path::Path::new(&path), size);
                post.send(Msg::Picture(path, size, img));
            }
            if any {
                helper::rest();
            }
        });
    }

    pub fn app(&self, id: &str) -> Option<&App> {
        self.apps.iter().find(|a| a.id == id)
    }

    pub fn owner(&self, w: &Win) -> Option<&App> {
        self.apps.iter().find(|a| a.named(w)).or_else(|| self.apps.iter().find(|a| a.runs(w)))
    }

    pub fn start_timer(&mut self, seconds: u32, name: &str) {
        let mut key = format!("{OWN_TIMER}{name}");
        while self.timers.contains_key(&key) {
            key.push('\u{200B}');
        }
        self.timers.insert(key, Timer::Running(Instant::now() + Duration::from_secs(seconds as u64)));
    }

    pub fn marked(&self) -> Vec<crate::dates::Date> {
        let today = clock::today();
        let mut all = if self.dates.is_empty() { Vec::new() } else { crate::dates::list(&self.dates, today) };
        let now = agenda::now();
        for e in self.marks.iter().filter_map(|l| self.agendas.get(l)).flat_map(|a| a.left(now)) {
            all.push(crate::dates::Date::event(e, today));
        }
        all.sort_by_key(|d| (d.day, d.minute));
        all
    }

    pub fn save_timers(&self) {
        let now = unix();
        let list: Vec<(u64, String)> = self.own_timers().into_iter().map(|(_, name, left)| (now + left as u64, name)).collect();
        if let Err(e) = crate::store::write_json(&crate::store::root().join("timers.json"), &list) {
            crate::store::log("timers", e);
        }
    }

    pub fn bring_timers(&mut self) {
        let now = unix();
        let list: Vec<(u64, String)> = crate::store::read_json(&crate::store::root().join("timers.json")).unwrap_or_default();
        for (end, name) in list.into_iter().take(50).filter(|t| t.0 + 86_400 > now) {
            self.start_timer(end.saturating_sub(now).clamp(3, 86_400) as u32, &name);
        }
    }

    pub fn own_timers(&self) -> Vec<(String, String, u32)> {
        let now = Instant::now();
        let left = |t: &Timer| if let Timer::Running(end) = t { Some(end.saturating_duration_since(now).as_secs_f32().ceil() as u32) } else { None };
        let mut list: Vec<_> = self.timers.iter().filter_map(|(k, t)| Some((k.clone(), k.strip_prefix(OWN_TIMER)?.trim_end_matches('\u{200B}').to_string(), left(t)?))).collect();
        list.sort_by_key(|t| t.2);
        list
    }

    pub fn click_timer(&mut self, id: &str, minutes: f32, reset: bool) {
        let now = Instant::now();
        let full = Duration::from_secs_f32(minutes.max(0.0) * 60.0);
        let next = match self.timers.get(id).copied().unwrap_or(Timer::Idle) {
            _ if reset => Timer::Idle,
            Timer::Up(from) => Timer::Held(now.saturating_duration_since(from)),
            Timer::Held(spent) => Timer::Up(now.checked_sub(spent).unwrap_or(now)),
            _ if minutes == 0.0 => Timer::Up(now),
            Timer::Rest(_) => Timer::Idle,
            Timer::Idle => Timer::Running(now + full),
            Timer::Running(end) => Timer::Paused(end.saturating_duration_since(now)),
            Timer::Paused(left) => Timer::Running(now + left),
            Timer::Done => Timer::Idle,
        };
        self.timers.insert(id.into(), next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_photo_at_two_sizes_comes_to_rest() {
        let f = Feeds::sample();
        let blank = |size: (u32, u32)| (size, Some(Rc::new(Image::blank(1, 1))));
        f.pictures.borrow_mut().insert("a.jpg".into(), blank((640, 480)));
        let mut loads = 0;
        for _ in 0..20 {
            f.picture("a.jpg", (600, 400));
            f.picture("a.jpg", (160, 120));
            for (path, size) in std::mem::take(&mut *f.wanted_pictures.borrow_mut()) {
                f.pictures.borrow_mut().insert(path, blank(size));
                loads += 1;
            }
        }
        assert!(loads <= 2, "{loads}");
        assert!(f.pictures.borrow()["a.jpg"].0.0 >= 600);
    }

    #[test]
    fn a_call_is_told_once() {
        let mut f = Feeds::sample();
        assert!(!f.calls(f.active) && !f.calls(99));
        assert!(f.calls(1) && !f.calls(1));
        assert_eq!(f.wanting, [1]);
        f.scan_windows();
        assert!(f.wanting.is_empty());
    }
}
