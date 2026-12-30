use super::page::{ICON, Page};
use super::seen::Seen;
use super::{asks, calc, emoji, finds, money, tricks, units};
use crate::lang::{english, fill, from_settings, tr};
use crate::events::Mods;
use crate::feeds::Feeds;
use crate::gfx::text::{Weight, fit, has_rtl, measure, places, rtl};
use crate::gfx::glass::Behind;
use crate::gfx::{Canvas, Color, Font, Image};
use crate::model::*;
use crate::store;
use crate::view::{Act, ICONS, Look, Slide};
use crate::win::clipboard;
use crate::win::monitor::Monitor;
use crate::win::clock;
use crate::win::rates;
use crate::win::power::{Power, may_hibernate};
use crate::win::{sensors, specs};
use crate::win::surface::Bitmap;
use crate::window;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;
use windows::Win32::Foundation::{COLORREF, HWND};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, PartialEq)]
pub enum Pick {
    App(String),
    Window(isize),
    Copy(String),
    Web(String),
    Power(Power),
    Tile,
    Studio,
    Settings,
    Setting(&'static str),
    Setup(String),
    File(PathBuf),
    NextPaper,
    Link(String),
    Page(&'static str),
    Timer(u32, String),
    StopTimer(String),
    Later(Power, u32),
    CancelPlan,
    Do(Act),
    Remember(&'static str, String, String),
    Type(&'static str),
    Level(Slide, f32),
    Quit(Vec<isize>),
}

impl Pick {
    fn other(&self) -> Option<&'static str> {
        match self {
            Pick::App(_) => Some(tr("Ctrl+Enter as administrator")),
            Pick::File(_) => Some(tr("Ctrl+Enter shows its folder")),
            Pick::Window(_) => Some(tr("Open window, Ctrl+Enter closes it")),
            _ => None,
        }
    }
}

enum Face {
    Swatch(Color),
    Glyph(&'static str),
    Emoji(&'static str),
    Icon(String),
}

struct Row {
    face: Face,
    title: String,
    note: String,
    pick: Pick,
}

pub struct Launcher {
    pub hwnd: HWND,
    pub dirty: bool,
    shade: Option<HWND>,
    look: Look,
    cfg: crate::model::Launcher,
    monitor: Monitor,
    query: String,
    rows: Vec<Row>,
    chosen: usize,
    top: usize,
    bitmap: Option<Bitmap>,
    usage: HashMap<String, u32>,
    setups: Vec<(String, String)>,
    files: Option<Vec<(String, PathBuf)>>,
    folder: bool,
    pub part: String,
    fahrenheit: bool,
    pub asked: String,
    pub money: bool,
    list: bool,
    clips: bool,
    words: Vec<Word>,
    note: bool,
    dates: bool,
    agenda: bool,
    news: bool,
    drives: Option<Vec<(String, f32, f32)>>,
    luck: (String, Option<(String, String)>, Option<String>),
    hours24: bool,
    opened: Instant,
    origin: (i32, i32),
    pad: f32,
    pointer: (i32, i32),
    settled: bool,
    seen: Seen,
    page: Option<Page>,
    soft: Option<Image>,
    base: Option<Image>,
}

const HEAD: f32 = 62.0;
const ROW: f32 = 46.0;
const CELL: f32 = 98.0;
const SHOWN: usize = 8;

const IDEAS: [(&str, &str, &str); 22] = [
    ("\u{EA8F}", "remind me at 18:30 to call Mum", "Reminder"),
    ("\u{E916}", "timer 10 min tea", "Timer"),
    ("\u{E8EF}", "18% of 240", "Sum"),
    ("\u{E8EF}", "10 km to miles", "Units"),
    ("\u{E8C7}", "100 usd to eur", "Money"),
    ("\u{E787}", "days until christmas", "Days"),
    ("\u{E774}", "time in tokyo", "Time somewhere else"),
    ("\u{E76E}", ":heart", "Emoji and signs"),
    ("\u{E790}", "#F08CA6", "Colour codes"),
    ("\u{E8D7}", "password 20", "New password"),
    ("\u{E721}", "yt lofi", "Search on a website"),
    ("\u{E7E8}", "shut down in 30 min", "Plan a shutdown"),
    ("\u{E767}", "volume 40", "Volume, or brightness"),
    ("\u{E711}", "close chrome", "Close an app"),
    ("\u{E77F}", "clipboard", "What you copied"),
    ("\u{E73A}", "todo Water the plants", "Your to-do list"),
    ("\u{E787}", "date 14 march Dentist", "Your dates"),
    ("\u{E8A1}", "news", "The latest headlines"),
    ("\u{E8BF}", "agenda", "What comes next in your calendar"),
    ("\u{E713}", "text size", "Settings of Luxury UI and Windows"),
    ("\u{EDA2}", "disk", "Free space. Or ip, ram, uptime"),
    ("\u{E8B1}", "flip a coin", "Coin, or roll a dice"),
];

fn usage_file() -> std::path::PathBuf {
    store::root().join("usage.json")
}

fn recent() -> Vec<(String, PathBuf)> {
    let Some(dir) = std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join(r"Microsoft\Windows\Recent")) else { return Vec::new() };
    let mut list: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .filter(|(_, p)| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")))
        .collect();
    list.sort_by_key(|f| std::cmp::Reverse(f.0));
    list.into_iter().take(200).filter_map(|(_, p)| Some((p.file_stem()?.to_string_lossy().into_owned(), p))).collect()
}

fn commands() -> [(&'static str, &'static str, Pick); 19] {
    [
        ("\u{E72E}", "Lock", Pick::Power(Power::Lock)),
        ("\u{E708}", "Sleep", Pick::Power(Power::Sleep)),
        ("\u{E777}", "Restart", Pick::Power(Power::Restart)),
        ("\u{E7E8}", "Shut down the PC", Pick::Power(Power::ShutDown)),
        ("\u{F3B1}", "Sign out", Pick::Power(Power::SignOut)),
        ("\u{E8A9}", "Arrange windows", Pick::Tile),
        ("\u{E790}", "Customize Luxury UI", Pick::Studio),
        ("\u{E713}", "Windows settings", Pick::Settings),
        ("\u{E74F}", "Mute", Pick::Do(Act::Mute(0.05))),
        ("\u{E720}", "Microphone on or off", Pick::Do(Act::Microphone)),
        ("\u{E722}", "Screenshot", Pick::Do(Act::Screenshot)),
        ("\u{EF3C}", "Pick a colour from the screen", Pick::Do(Act::PickColor)),
        ("\u{E74A}", "Keep window on top, or let it go", Pick::Do(Act::Above(Vec::new()))),
        ("\u{E793}", "Dark or light mode", Pick::Do(Act::Theme)),
        ("\u{EC32}", "Stay awake", Pick::Do(Act::Awake)),
        ("\u{E823}", "Standby clock", Pick::Do(Act::Standby)),
        ("\u{E7F4}", "Show desktop", Pick::Do(Act::ShowDesktop)),
        ("\u{E74D}", "Empty recycle bin", Pick::Do(Act::EmptyBin)),
        ("\u{E9D9}", "Task Manager", Pick::Do(Act::TaskManager)),
    ]
}

pub fn either(name: &str, query: &str) -> Option<i32> {
    score(name, query).max(score(tr(name), query))
}

pub fn score(name: &str, query: &str) -> Option<i32> {
    let name = name.to_lowercase();
    if let Some(at) = name.find(query) {
        let word = at == 0 || !name[..at].ends_with(char::is_alphanumeric);
        return Some(1000 + if at == 0 { 400 } else { 0 } + if word { 200 } else { 0 } - name.chars().count() as i32);
    }
    let (mut total, mut last_hit, mut fresh) = (0, false, true);
    let mut want = query.chars().filter(|c| !c.is_whitespace()).peekable();
    for c in name.chars() {
        let Some(w) = want.peek() else { break };
        if c == *w {
            total += if fresh { 40 } else if last_hit { 14 } else { 2 };
            last_hit = true;
            want.next();
        } else {
            last_hit = false;
        }
        fresh = !c.is_alphanumeric();
    }
    (want.peek().is_none() && total >= query.chars().count() as i32 * 8).then_some(total)
}

fn tail(show: &str, font: &Font, k: f32) -> Option<f32> {
    let all: Vec<char> = show.chars().collect();
    if has_rtl(&all) { places(show, font, k).last().map(|p| p.1) } else { None }
}

impl Launcher {
    pub fn open(p: &Profile, monitor: Monitor, feeds: &Feeds, words: Vec<Word>, full: bool) -> Option<Self> {
        let hwnd = window::create_layered("Luxury launcher", true, 0).inspect_err(|e| store::log("launcher", e)).ok()?;
        let setups = store::load_profiles().into_iter().filter(|q| q.id != p.id).map(|q| (q.id, q.name)).collect();
        let mut l = Self::with(hwnd, p, monitor, store::read_json(&usage_file()).unwrap_or_default(), setups);
        l.words = words;
        if full || l.page.is_some() {
            l.fill_screen(Bitmap::seen(l.monitor.bounds).map(|i| i.blurred()));
        }
        l.shade = (p.launcher.dim && l.page.is_none()).then(|| shade(&l.monitor)).flatten();
        l.search(feeds);
        Some(l)
    }

    pub fn ask_day(&mut self, day: i32, feeds: &Feeds) {
        let name = clock::civil(day);
        let words = format!("{} {} {}", name.2, crate::dates::MONTHS[name.1 as usize - 1], name.0);
        self.try_out(&if self.dates && day >= clock::today() { format!("date {words} ") } else { format!("days {} {words}", if day < clock::today() { "since" } else { "until" }) }, feeds);
    }

    pub fn picture(p: &Profile, monitor: Monitor, feeds: &Feeds, setups: Vec<(String, String)>, query: &str, behind: impl Fn((i32, i32)) -> Option<Rc<Behind>>, soft: Option<Image>) -> Option<(Image, (i32, i32))> {
        let usage = if feeds.still { HashMap::new() } else { store::read_json(&usage_file()).unwrap_or_default() };
        let mut l = Self::with(HWND::default(), p, monitor, usage, setups);
        if soft.is_some() || l.page.is_some() {
            l.fill_screen(soft);
        }
        l.query = query.into();
        l.words = [("mail", "https://mail.example.com"), ("address", "12 Garden Street, Haarlem")].map(|(w, t)| Word { word: w.into(), text: t.into() }).to_vec();
        l.search(feeds);
        l.draw(feeds);
        l.seen.behind = behind(l.origin);
        if l.seen.behind.is_some() {
            l.draw(feeds);
        }
        Some((l.bitmap.as_mut()?.copy(), l.origin))
    }

    fn with(hwnd: HWND, p: &Profile, monitor: Monitor, usage: HashMap<String, u32>, setups: Vec<(String, String)>) -> Self {
        let has = |kind: &str| p.surfaces.iter().flat_map(|s| &s.modules).any(|m| m.kind == kind);
        let mut look = Look::new(&p.theme);
        look.thicken();
        look.shadow = look.shadow.max(0.5);
        look.radius = look.radius.min(24.0);
        look.border_width = look.border_width.max(1.0);
        Self {
            hwnd,
            dirty: true,
            shade: None,
            pad: look.margin(),
            look,
            cfg: p.launcher.clone(),
            monitor,
            query: String::new(),
            rows: Vec::new(),
            chosen: 0,
            top: 0,
            bitmap: None,
            usage,
            setups,
            files: (!p.launcher.recent || hwnd.is_invalid()).then(Vec::new),
            folder: matches!(p.wallpaper.mode, PaperMode::Folder | PaperMode::Art),
            part: String::new(),
            asked: String::new(),
            money: false,
            fahrenheit: p.surfaces.iter().flat_map(|s| &s.modules).any(|m| m.kind == "weather" && m.str("units") == "Fahrenheit"),
            clips: p.launcher.clips,
            list: has("todo"),
            note: has("note"),
            dates: has("dates"),
            agenda: has("agenda"),
            news: has("news"),
            luck: Default::default(),
            drives: None,
            words: Vec::new(),
            hours24: p.surfaces.iter().flat_map(|s| &s.modules).find(|m| m.kind == "clock").is_none_or(|m| m.on("hours24")),
            opened: Instant::now(),
            origin: (0, 0),
            pointer: window::cursor_pos(),
            settled: false,
            seen: Seen::default(),
            page: (p.launcher.layout == LauncherLayout::Full).then_some(Page::on(1.0, 1.0)),
            soft: None,
            base: None,
        }
    }

    fn fill_screen(&mut self, soft: Option<Image>) {
        let (b, k) = (self.monitor.bounds, self.monitor.scale);
        self.page = Some(Page::on((b.right - b.left) as f32 / k, (b.bottom - b.top) as f32 / k));
        self.soft = soft;
        self.pad = 0.0;
    }

    pub fn leaves(&self, x: i32, y: i32) -> bool {
        let k = self.monitor.scale;
        self.page.is_some_and(|p| !p.field.contains(x as f32 / k, y as f32 / k))
    }

    pub fn show(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOW);
        }
        crate::win::windows::take_focus(self.hwnd);
    }

    pub fn owns(&self, h: isize) -> bool {
        self.hwnd.0 as isize == h || self.shade.is_some_and(|s| s.0 as isize == h)
    }

    fn grid(&self) -> bool {
        self.page.is_some() || self.cfg.layout == LauncherLayout::Grid && self.query.trim().is_empty()
    }

    fn across(&self) -> usize {
        match self.page {
            Some(p) => p.cols,
            None if self.grid() => self.cfg.columns as usize,
            None => 1,
        }
    }

    pub fn wants_files(&self) -> bool {
        self.cfg.recent && self.query.trim().chars().count() > 2 && self.query != self.asked && matches!(self.rows.last(), Some(Row { pick: Pick::Web(_), .. }))
    }

    pub fn ask_files(&mut self) -> String {
        self.asked = self.query.clone();
        self.query.clone()
    }

    pub fn show_files(&mut self, feeds: &Feeds) {
        let (chosen, top) = (self.rows.get(self.chosen).map(|r| (r.title.clone(), r.note.clone())), self.top);
        self.search(feeds);
        self.chosen = self.rows.iter().position(|r| chosen.as_ref().is_some_and(|c| (&c.0, &c.1) == (&r.title, &r.note))).unwrap_or(0);
        self.top = top.min(self.chosen);
    }

    fn ideas(&self) -> Vec<Row> {
        let can = |words: &str| (self.list || !words.starts_with("todo")) && (self.dates || !words.starts_with("date ")) && (self.clips || words != "clipboard") && (self.agenda || words != "agenda") && (self.news || words != "news");
        IDEAS.iter().filter(|i| can(i.1)).map(|(glyph, words, note)| Row { face: Face::Glyph(glyph), title: words.to_string(), note: tr(note).to_string(), pick: Pick::Type(words) }).collect()
    }

    pub fn search(&mut self, feeds: &Feeds) {
        self.rows.clear();
        self.chosen = 0;
        self.top = 0;
        self.dirty = true;
        let q = self.query.trim().to_lowercase();
        if q.is_empty() {
            let mut apps: Vec<_> = feeds.apps.iter().collect();
            apps.sort_by_key(|a| std::cmp::Reverse(self.usage.get(&a.id).copied().unwrap_or(0)));
            self.rows = apps.into_iter().map(|a| app_row(&a.id, &a.name)).collect();
            return;
        }
        if q == "?" {
            self.rows = self.ideas();
            return;
        }
        if let Some(list) = emoji::find(&q).filter(|l| !l.is_empty()) {
            self.rows = list.into_iter().map(|(face, names)| Row { face: Face::Emoji(face), title: capital(names), note: tr("Copy").into(), pick: Pick::Copy(face.into()) }).collect();
            return;
        }
        if let Some(v) = calc::eval(&q).or_else(|| units::convert(&q)) {
            self.rows.push(Row { face: Face::Glyph("\u{E8EF}"), title: v.clone(), note: tr("Copy result").into(), pick: Pick::Copy(v) });
        }
        let money = if self.rows.is_empty() { money::ask(&q) } else { None };
        self.money = money.is_some();
        if let (Some(m), Some(r)) = (&money, &feeds.rates) {
            let day = clock::parse_date(&r.day).map_or(String::new(), |d| clock::date(&clock::system(d), "d MMMM"));
            for line in money::answer(m, r, &rates::home()) {
                self.rows.push(Row { face: Face::Glyph("\u{E8C7}"), title: line.clone(), note: fill("{}, rate of {}", &[&m.words(), &day]), pick: Pick::Copy(line) });
            }
        }
        if let Some((seconds, name)) = finds::timer(self.query.trim()) {
            let title = if name.is_empty() { tr("Start a timer").to_string() } else { fill("Start a timer for {}", &[&name]) };
            self.rows.push(Row { face: Face::Glyph("\u{E916}"), title, note: finds::spell(seconds), pick: Pick::Timer(seconds, name) });
        }
        if let Some((seconds, name)) = finds::remind(self.query.trim(), &clock::now()) {
            let at = clock::minute() * 60 + clock::now().wSecond as u32 + seconds + 30;
            let time = crate::board::time_of(at / 60, self.hours24);
            self.rows.push(Row { face: Face::Glyph("\u{EA8F}"), title: fill("Remind me: {}", &[&name]), note: fill("{}, in {}", &[&time, &finds::spell(seconds)]), pick: Pick::Timer(seconds, name) });
        }
        let word = q.split(' ').next().unwrap_or_default();
        if word.len() > 3 && ["timers", "reminders", "alarms"].iter().any(|w| w.starts_with(word)) {
            for (key, name, left) in feeds.own_timers() {
                let name = if name.is_empty() { tr("timer").to_string() } else { name };
                self.rows.push(Row { face: Face::Glyph("\u{E71A}"), title: fill("Stop {}", &[&name]), note: fill("{} left", &[&finds::spell(left)]), pick: Pick::StopTimer(key) });
            }
        }
        if self.luck.0 != q {
            self.luck = (q.clone(), tricks::chance(&q), tricks::password(&q));
        }
        if let Some((title, note)) = tricks::dates(&q, clock::today()).or_else(|| self.luck.1.clone()) {
            self.rows.push(Row { face: Face::Glyph(if q.contains("day") || q.contains("week") { "\u{E787}" } else { "\u{E8B1}" }), title: title.clone(), note, pick: Pick::Copy(title) });
        }
        if let Some(word) = self.luck.2.clone() {
            self.rows.push(Row { face: Face::Glyph("\u{E8D7}"), title: word.clone(), note: tr("Copy a new password").into(), pick: Pick::Copy(word) });
        }
        if q.chars().count() > 3 && ("weather".starts_with(q.as_str()) || tr("Weather").to_lowercase().starts_with(q.as_str())) {
            let mut all: Vec<_> = feeds.weather.iter().collect();
            all.sort_by(|a, b| a.0.cmp(b.0));
            for (city, w) in all {
                let show = |c: f32| format!("{:.0}\u{B0}", if self.fahrenheit { c * 1.8 + 32.0 } else { c });
                let feels = w.air.map_or(String::new(), |a| format!("{} {}", tr("Feels like"), show(a.feels)));
                let feels = w.soon(clock::unix() as i64).map_or(feels, |(what, hour)| fill("{} from around {}", &[tr(what), &crate::board::time_of(hour * 60, self.hours24)]));
                self.rows.push(Row { face: Face::Glyph("\u{E753}"), title: if english() { format!("{}, {} in {}", show(w.celsius), w.text().to_lowercase(), w.place) } else { format!("{}: {}, {}", w.place, show(w.celsius), tr(w.text())) }, note: feels, pick: Pick::Do(Act::Weather(city.clone(), self.fahrenheit)) });
            }
        }
        if q.chars().count() > 3 && ["agenda", "meetings", &tr("Agenda").to_lowercase()].iter().any(|w| w.starts_with(q.as_str())) {
            let now = crate::agenda::now();
            let mut all: Vec<_> = feeds.agendas.values().flat_map(|a| a.left(now)).collect();
            all.sort_by_key(|e| e.start);
            all.dedup();
            let row = |e: &&crate::agenda::Event| Row { face: Face::Glyph("\u{E787}"), title: e.title().into(), note: e.when(now, self.hours24), pick: Pick::Do(Act::Calendar) };
            self.rows.extend(all.iter().take(8).map(row));
        }
        if q.chars().count() > 3 && ["headlines", &tr("Headlines").to_lowercase()].iter().any(|w| w.starts_with(q.as_str())) || q == "news" {
            let now = clock::unix() as i64;
            let mut all: Vec<_> = feeds.papers.values().flat_map(|p| p.items.iter().map(|i| (&p.name, i))).filter(|(_, i)| !i.link.is_empty()).collect();
            all.sort_by_key(|(_, i)| std::cmp::Reverse(i.at));
            self.rows.extend(all.iter().take(8).map(|(site, i)| Row { face: Face::Glyph("\u{E8A1}"), title: i.title.clone(), note: [site.as_str(), &i.age(now)].iter().filter(|w| !w.is_empty()).copied().collect::<Vec<_>>().join(" \u{B7} "), pick: Pick::Do(Act::Open(i.link.clone())) }));
        }
        let own = [("disk", "Disk"), ("memory", "Memory"), ("battery", "Battery")].into_iter().find(|w| tr(w.1).to_lowercase() == q);
        match own.map_or(q.as_str(), |w| w.0) {
            "ip" | "my ip" | "ip address" => {
                if let Some(ip) = sensors::address() {
                    self.rows.push(Row { face: Face::Glyph("\u{E968}"), title: ip.clone(), note: tr("This PC in your network. Copy").into(), pick: Pick::Copy(ip) });
                }
            }
            "disk" | "disks" | "drive" | "drives" | "storage" | "free space" => {
                let drives = self.drives.clone().unwrap_or_else(|| {
                    let (list, whole) = sensors::drives();
                    self.drives = whole.then(|| list.clone());
                    list
                });
                self.rows.extend(drives.into_iter().map(|(d, free, total)| Row {
                    face: Face::Glyph("\u{EDA2}"),
                    title: fill("{} has {} GB free", &[d.trim_end_matches('\\'), &format!("{free:.0}")]),
                    note: fill("of {} GB", &[&format!("{total:.0}")]),
                    pick: Pick::Do(Act::Open(d)),
                }));
            }
            "ram" | "memory" => {
                let m = sensors::memory();
                self.rows.push(Row { face: Face::Glyph("\u{E950}"), title: fill("{} of {} GB of memory in use", &[&format!("{:.1}", m.used), &format!("{:.0}", m.total.ceil())]), note: tr("Task Manager").into(), pick: Pick::Do(Act::TaskManager) });
            }
            "battery" => {
                if let Some(b) = feeds.battery {
                    let left = b.minutes.filter(|m| *m > 0).map_or(String::new(), |m| fill("{} left", &[&specs::spell(m as u64)]));
                    self.rows.push(Row { face: Face::Glyph("\u{E83F}"), title: fill("Battery at {}%", &[&format!("{:.0}", b.level * 100.0)]), note: if b.charging { tr("Charging").into() } else { left }, pick: Pick::Page("powersleep") });
                }
            }
            _ => {}
        }
        if q == "uptime" {
            let on = specs::spell(specs::uptime());
            self.rows.push(Row { face: Face::Glyph("\u{E823}"), title: fill("This PC has been on for {}", &[&on]), note: tr("Copy").into(), pick: Pick::Copy(on) });
        }
        if let Some((what, v)) = tricks::level(&q) {
            let (glyph, name) = if what == Slide::Volume { ("\u{E767}", tr("Volume")) } else { ("\u{E706}", tr("Brightness")) };
            self.rows.push(Row { face: Face::Glyph(glyph), title: fill("{} to {}%", &[name, &format!("{:.0}", v * 100.0)]), note: tr("Command").into(), pick: Pick::Level(what, v) });
        }
        if let Some(name) = ["quit ", "close ", "exit "].iter().find_map(|w| q.strip_prefix(w)).map(str::trim).filter(|n| !n.is_empty()) {
            let mut open: Vec<(i32, String, String, Vec<isize>)> = Vec::new();
            for w in &feeds.windows {
                let (icon, title) = feeds.owner(w).map_or_else(|| (w.exe.clone(), w.title.clone()), |a| (a.id.clone(), a.name.clone()));
                let Some(fits) = score(&title, name).filter(|s| *s > 1100) else { continue };
                match open.iter_mut().find(|o| o.1 == icon) {
                    Some(o) => o.3.push(w.hwnd),
                    None => open.push((fits, icon, title, vec![w.hwnd])),
                }
            }
            open.sort_by_key(|o| std::cmp::Reverse(o.0));
            for (_, icon, title, list) in open {
                let note = if list.len() == 1 { tr("1 window").to_string() } else { fill("{} windows", &[&list.len().to_string()]) };
                self.rows.push(Row { face: Face::Icon(icon), title: fill("Close {}", &[&title]), note, pick: Pick::Quit(list) });
            }
        }
        if let Some((what, seconds)) = tricks::later(&q) {
            self.rows.push(Row { face: Face::Glyph("\u{E7E8}"), title: fill("{} in {}", &[tr(tricks::deed(what)), &finds::spell(seconds)]), note: tr("Command").into(), pick: Pick::Later(what, seconds) });
        }
        if let Some((what, at)) = feeds.plan.filter(|_| q.len() > 2 && ("cancel".starts_with(&q) || "shut down restart sleep lock".contains(&q))) {
            let left = at.saturating_duration_since(Instant::now()).as_secs() as u32;
            self.rows.push(Row { face: Face::Glyph("\u{E711}"), title: fill("Cancel: {}", &[&if english() { tricks::deed(what).to_lowercase() } else { tr(tricks::deed(what)).into() }]), note: fill("{} left", &[&finds::spell(left / 60 * 60 + 60)]), pick: Pick::CancelPlan });
        }
        if let Some(what) = self.query.trim().split_once(' ').filter(|(k, _)| self.list && k.eq_ignore_ascii_case("todo")).map(|(_, w)| w.trim()).filter(|w| !w.is_empty()) {
            self.rows.push(Row { face: Face::Glyph("\u{E73A}"), title: fill("Add \u{201C}{}\u{201D}", &[what]), note: tr("To-do list").into(), pick: Pick::Remember("todo", what.into(), self.part.clone()) });
        }
        if let Some(what) = self.query.trim().split_once(' ').filter(|(k, _)| self.note && k.eq_ignore_ascii_case("note")).map(|(_, w)| w.trim()).filter(|w| !w.is_empty()) {
            self.rows.push(Row { face: Face::Glyph("\u{E70B}"), title: fill("Write \u{201C}{}\u{201D}", &[what]), note: tr("Your note").into(), pick: Pick::Remember("note", what.into(), String::new()) });
        }
        if let Some(what) = self.query.trim().split_once(' ').filter(|(k, _)| self.dates && k.eq_ignore_ascii_case("date")).map(|(_, w)| w.trim())
            && let Some(d) = crate::dates::list(what, clock::today()).into_iter().next()
        {
            let when = crate::dates::spell(d.day);
            let shown = if english() { when.clone() } else { clock::date(&clock::system(d.day), "d MMMM yyyy") };
            let mut add = |title: String, note: &str, pick: Pick| self.rows.push(Row { face: Face::Glyph("\u{E787}"), title, note: note.into(), pick });
            if d.name == what {
                add(fill("What is on {}?", &[&shown]), tr("Type a name"), Pick::Type(""));
            } else {
                let yearly = if d.years > 0 { what.to_string() } else { format!("{} {}", when.rsplit_once(' ').map_or("", |w| w.0), d.name) };
                if d.years == 0 {
                    add(fill("Add {}, {}", &[&d.name, &shown]), tr("Your dates"), Pick::Remember("dates", crate::dates::only(&format!("{when} {}", d.name)), String::new()));
                }
                add(fill("Add {}, every year", &[&d.name]), tr("Your dates"), Pick::Remember("dates", yearly, String::new()));
            }
        }
        if let Some((c, names)) = asks::color(&q) {
            self.rows.extend(names.map(|n| Row { face: Face::Swatch(c), title: n.clone(), note: tr("Copy").into(), pick: Pick::Copy(n) }));
        }
        let mut found: Vec<(i32, Row)> = Vec::new();
        for (i, (line, time)) in asks::times(&q, self.hours24).into_iter().enumerate() {
            let first = if q == "time" { 900 } else { 2000 };
            found.push((first - i as i32, Row { face: Face::Glyph("\u{E774}"), title: line, note: tr("Copy").into(), pick: Pick::Copy(time) }));
        }
        let (first, rest) = q.split_once(' ').unwrap_or((&q, ""));
        if first.len() > 3 && ("clipboard".starts_with(first) || first == "clips") {
            for (i, c) in feeds.clips.iter().enumerate().filter(|(_, c)| c.to_lowercase().contains(rest.trim())) {
                let title = c.split_whitespace().take(40).collect::<Vec<_>>().join(" ").chars().take(120).collect();
                found.push((3000 - i as i32, Row { face: Face::Glyph("\u{E77F}"), title, note: tr("Copy again").into(), pick: Pick::Copy(c.clone()) }));
            }
        }
        let mut known = false;
        for a in &feeds.apps {
            if let Some(s) = score(&a.name, &q) {
                known |= s > 1000;
                found.push((s + self.usage.get(&a.id).copied().unwrap_or(0).min(40) as i32 * 12, app_row(&a.id, &a.name)));
            }
        }
        for g in feeds.games.iter().filter(|g| !feeds.apps.iter().any(|a| a.name.eq_ignore_ascii_case(&g.name))) {
            if let Some(s) = score(&g.name, &q) {
                known |= s > 1000;
                found.push((s - 10, Row { face: Face::Glyph("\u{E7FC}"), title: g.name.clone(), note: tr("Steam game").into(), pick: Pick::Do(Act::Open(g.link())) }));
            }
        }
        if !known {
            found.extend(feeds.apps.iter().filter(|a| tricks::alike(&a.name, &q) && score(&a.name, &q).is_none()).map(|a| (880, app_row(&a.id, &a.name))));
        }
        for w in &self.words {
            let (word, text) = (w.word.trim().to_lowercase(), w.text.trim());
            if text.is_empty() || !word.starts_with(&q) {
                continue;
            }
            let show: String = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect();
            let row = match finds::address(text) {
                Some(url) => Row { face: Face::Glyph("\u{E774}"), title: fill("Open {}", &[&show]), note: w.word.trim().into(), pick: Pick::Link(url) },
                None if finds::on_disk(text) => Row { face: Face::Glyph("\u{E8B7}"), title: fill("Open {}", &[&show]), note: w.word.trim().into(), pick: Pick::File(text.into()) },
                None => Row { face: Face::Glyph("\u{E8C8}"), title: show, note: format!("{}, {}", tr("Copy"), w.word.trim()), pick: Pick::Copy(w.text.clone()) },
            };
            found.push((if word == q { 6000 } else { 1700 }, row));
        }
        let web = if known { 950 } else { 5000 };
        if let Some((title, url)) = finds::site(&self.query) {
            found.push((web, Row { face: Face::Glyph("\u{E721}"), title, note: tr("Website").into(), pick: Pick::Link(url) }));
        }
        if let Some(url) = finds::address(&self.query) {
            found.push((web, Row { face: Face::Glyph("\u{E774}"), title: fill("Open {}", &[self.query.trim()]), note: tr("Website").into(), pick: Pick::Link(url) }));
        }
        for w in &feeds.windows {
            if let Some(s) = score(&w.title, &q).filter(|s| *s > 900) {
                let icon = feeds.owner(w).map_or(w.exe.clone(), |a| a.id.clone());
                found.push((s - 60, Row { face: Face::Icon(icon), title: w.title.clone(), note: tr("Open window").into(), pick: Pick::Window(w.hwnd) }));
            }
        }
        for (name, path) in self.files.get_or_insert_with(recent) {
            if let Some(s) = score(name, &q).filter(|s| *s > 900) {
                found.push((s - 120, Row { face: Face::Glyph("\u{E8A5}"), title: name.clone(), note: tr("Recent").into(), pick: Pick::File(path.clone()) }));
            }
        }
        if self.folder
            && let Some(s) = either("Next wallpaper", &q).filter(|s| *s > 900)
        {
            found.push((s - 150, Row { face: Face::Glyph("\u{E8B9}"), title: tr("Next wallpaper").into(), note: tr("Command").into(), pick: Pick::NextPaper }));
        }
        let songs = [("\u{E768}", "Play or pause", Act::PlayPause), ("\u{E893}", "Next song", Act::Next), ("\u{E892}", "Previous song", Act::Previous)];
        let songs = songs.into_iter().filter(|_| feeds.media.is_some()).map(|(g, name, act)| (g, name, Pick::Do(act)));
        let deep = Some(("\u{E823}", "Hibernate", Pick::Power(Power::Hibernate))).filter(|_| q.chars().count() > 2 && either("Hibernate", &q).is_some_and(|s| s > 900) && may_hibernate());
        for (g, name, pick) in commands().into_iter().chain(songs).chain(deep) {
            if let Some(s) = either(name, &q).filter(|s| *s > 900) {
                found.push((s - 150, Row { face: Face::Glyph(g), title: tr(name).into(), note: tr("Command").into(), pick }));
            }
        }
        for (s, glyph, name, page) in finds::pages(&q) {
            found.push((s - 180, Row { face: Face::Glyph(glyph), title: tr(name).into(), note: tr("Windows settings").into(), pick: Pick::Page(page) }));
        }
        if q.chars().count() > 2 {
            let (glyphs, names): (Vec<_>, Vec<_>) = crate::studio::settings().unzip();
            let mut own: Vec<_> = from_settings(&names).into_iter().enumerate().filter_map(|(i, name)| Some((score(name, &q).max(score(names[i], &q)).filter(|s| *s > 1100)?, i, name))).collect();
            own.sort_by_key(|o| std::cmp::Reverse(o.0));
            for (s, i, name) in own.into_iter().take(3) {
                found.push((s - 190, Row { face: Face::Glyph(glyphs[i]), title: name.into(), note: tr("Luxury UI settings").into(), pick: Pick::Setting(names[i]) }));
            }
        }
        for (id, name) in &self.setups {
            let every = q.len() > 3 && "setups".starts_with(q.as_str());
            if let Some(s) = every.then_some(1000).or_else(|| score(name, &q)).filter(|s| *s > 900) {
                found.push((s - 100, Row { face: Face::Glyph("\u{E790}"), title: name.clone(), note: tr("Switch setup").into(), pick: Pick::Setup(id.clone()) }));
            }
        }
        found.sort_by_key(|f| std::cmp::Reverse(f.0));
        self.rows.extend(found.into_iter().take(40).map(|f| f.1));
        if q == "help" {
            self.rows.extend(self.ideas());
        }
        let files: Vec<Row> = feeds
            .found
            .iter()
            .filter(|f| f.0 == self.query)
            .flat_map(|f| &f.1)
            .filter(|(name, _)| !self.rows.iter().any(|r| r.title == *name && matches!(r.pick, Pick::File(_))))
            .map(|(name, path)| {
                let place = path.parent().and_then(|p| p.file_name()).map_or(String::new(), |p| p.to_string_lossy().into_owned());
                Row { face: Face::Glyph(if path.extension().is_none() { "\u{E8B7}" } else { "\u{E8A5}" }), title: name.clone(), note: place, pick: Pick::File(path.clone()) }
            })
            .collect();
        let at = if self.rows.is_empty() { 1 } else { self.rows.len() };
        self.rows.push(Row { face: Face::Glyph("\u{E774}"), title: fill("Search the web for \u{201C}{}\u{201D}", &[self.query.trim()]), note: String::new(), pick: Pick::Web(self.query.trim().into()) });
        self.rows.splice(at..at, files);
    }

    pub fn typed(&mut self, c: char, feeds: &Feeds) {
        if self.query.chars().count() < 120 {
            self.query.push(c);
            self.search(feeds);
        }
    }

    pub fn refuse(&mut self, why: &str) {
        if let Some(r) = self.rows.get_mut(self.chosen) {
            r.note = why.into();
            self.dirty = true;
        }
    }

    pub fn try_out(&mut self, words: &str, feeds: &Feeds) {
        self.query = words.into();
        self.search(feeds);
    }

    pub fn key(&mut self, vk: u16, mods: Mods, feeds: &Feeds) -> Option<Pick> {
        let step = self.across();
        let last = self.rows.len().saturating_sub(1);
        let ctrl = mods.ctrl;
        match VIRTUAL_KEY(vk) {
            VIRTUAL_KEY(d @ 0x31..=0x39) if ctrl && !mods.alt => {
                let n = self.top + (d - 0x31) as usize;
                return self.rows.get(n).filter(|_| n < self.top + self.visible()).map(|r| r.pick.clone());
            }
            VK_RETURN => return self.rows.get(self.chosen).map(|r| r.pick.clone()),
            VK_BACK => {
                if ctrl {
                    let t = self.query.trim_end();
                    self.query.truncate(t.rfind(' ').map_or(0, |i| i + 1));
                } else {
                    self.query.pop();
                }
                self.search(feeds);
            }
            VK_V if ctrl => {
                let t: String = clipboard::read().unwrap_or_default().chars().filter(|c| !c.is_control()).take(120).collect();
                self.query.push_str(&t);
                self.search(feeds);
            }
            VK_DOWN => self.choose((self.chosen + step).min(last)),
            VK_UP => self.choose(self.chosen.saturating_sub(step)),
            VK_TAB if mods.shift => self.choose(self.chosen.saturating_sub(1)),
            VK_TAB => self.choose((self.chosen + 1).min(last)),
            VK_RIGHT if self.grid() => self.choose((self.chosen + 1).min(last)),
            VK_LEFT if self.grid() => self.choose(self.chosen.saturating_sub(1)),
            VK_HOME => self.choose(0),
            VK_END => self.choose(last),
            VK_NEXT => self.choose((self.chosen + self.jump()).min(last)),
            VK_PRIOR => self.choose(self.chosen.saturating_sub(self.jump())),
            _ => {}
        }
        None
    }

    fn jump(&self) -> usize {
        self.page.map_or(self.across() * 5, |p| p.holds())
    }

    fn visible(&self) -> usize {
        if let Some(p) = self.page {
            return p.holds();
        }
        if self.grid() { 4 * self.cfg.columns as usize } else { SHOWN }
    }

    fn choose(&mut self, i: usize) {
        self.chosen = i;
        let (cols, shown) = (self.across(), self.visible());
        if self.page.is_some() {
            self.top = i / shown * shown;
        }
        if i < self.top {
            self.top = i / cols * cols;
        }
        if i >= self.top + shown {
            self.top = (i / cols + 1) * cols - shown;
        }
        self.dirty = true;
    }

    pub fn wheel(&mut self, d: f32) {
        if self.page.is_some() {
            let (per, last) = (self.visible(), self.rows.len().saturating_sub(1));
            self.top = if d > 0.0 { self.top.saturating_sub(per) } else { (self.top + per).min(last / per * per) };
            self.chosen = self.chosen.clamp(self.top, (self.top + per - 1).min(last));
            self.dirty = true;
            return;
        }
        let cols = self.across();
        let max = self.rows.len().saturating_sub(self.visible()).div_ceil(cols) * cols;
        self.top = if d > 0.0 { self.top.saturating_sub(cols) } else { (self.top + cols).min(max) };
        self.dirty = true;
    }

    fn at(&self, x: i32, y: i32) -> Option<usize> {
        let k = self.monitor.scale;
        if let Some(p) = self.page {
            return p.at(x as f32 / k, y as f32 / k).map(|i| i + self.top).filter(|i| *i < self.rows.len());
        }
        let (x, y) = (x as f32 / k - self.pad, y as f32 / k - self.pad - HEAD);
        if y < 0.0 || x < 8.0 || x > self.cfg.width - 8.0 {
            return None;
        }
        let i = if self.grid() {
            let cols = self.cfg.columns as usize;
            let w = (self.cfg.width - 16.0) / cols as f32;
            self.top + (y / CELL) as usize * cols + (((x - 8.0) / w) as usize).min(cols - 1)
        } else {
            self.top + (y / ROW) as usize
        };
        (i < self.rows.len() && i < self.top + self.visible()).then_some(i)
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        let p = window::cursor_pos();
        if std::mem::replace(&mut self.pointer, p) != p
            && let Some(i) = self.at(x, y).filter(|i| *i != self.chosen)
        {
            self.chosen = i;
            self.dirty = true;
        }
    }

    pub fn click(&self, x: i32, y: i32) -> Option<Pick> {
        self.at(x, y).map(|i| self.rows[i].pick.clone())
    }

    pub fn count(&mut self, id: &str) {
        *self.usage.entry(id.into()).or_default() += 1;
        if let Err(e) = store::write_json(&usage_file(), &self.usage) {
            store::log("launcher", e);
        }
    }

    pub fn empty(&self) -> bool {
        self.rows.len() < 2
    }

    pub fn typing(&self) -> bool {
        !self.query.trim().is_empty()
    }

    pub fn settle(&mut self, now: Instant) {
        if !self.settled {
            self.settled = !self.opening(now);
            self.present(now);
        }
    }

    pub fn just_opened(&self) -> bool {
        self.opened.elapsed().as_millis() < 350
    }

    pub fn opening(&self, now: Instant) -> bool {
        self.look.motion != Motion::None && now.duration_since(self.opened).as_millis() < 120
    }

    fn draw_page(&mut self, feeds: &Feeds, page: Page) {
        let (k, b) = (self.monitor.scale, self.monitor.bounds);
        let (bw, bh) = (b.right - b.left, b.bottom - b.top);
        self.origin = (b.left, b.top);
        if self.bitmap.as_ref().is_none_or(|m| m.w != bw || m.h != bh) {
            self.bitmap = Bitmap::new(bw, bh);
            self.base = None;
        }
        let l = &self.look;
        let whole = Rect::new(0.0, 0.0, bw as f32 / k, bh as f32 / k);
        let (query, list, top, chosen, soft) = (&self.query, &self.rows, self.top, self.chosen, &self.soft);
        let Some(bmp) = self.bitmap.as_mut() else { return };
        let base = self.base.get_or_insert_with(|| {
            bmp.draw(bw, bh, k, |c| match soft {
                Some(i) => {
                    c.image(i, whole, 0.0, 1.0, true);
                    c.fill(whole, 0.0, l.surface.with_alpha(0.46));
                }
                None => c.fill(whole, 0.0, l.surface.with_alpha(0.97)),
            });
            bmp.copy()
        });
        bmp.draw_over(base, k, |c| {
            let f = page.field;
            let mut pill = l.clone();
            pill.radius = f.h / 2.0;
            pill.opacity = pill.opacity.min(0.4);
            pill.paint_panel(c, f);
            c.text_center("\u{E721}", &Font::new(ICONS, 15.0), Rect::new(f.x + 10.0, f.y, 30.0, f.h), l.muted);
            let font = l.font(16.0, Weight::Regular);
            let (_, th) = measure("Ag", &font, k, None);
            let (x, y) = (f.x + 44.0, f.y + (f.h - th) / 2.0);
            let mut end = x;
            if query.is_empty() {
                c.text(tr("Search"), &font, x, y, l.muted);
            } else {
                let mut show = query.as_str();
                while measure(show, &font, k, None).0 > f.w - 64.0 {
                    show = &show[show.chars().next().map_or(1, char::len_utf8)..];
                }
                let wide = c.text(show, &font, x, y, l.text).0;
                end = x + tail(show, &font, k).map_or(wide + 1.0, |at| if rtl(show) { at - 3.0 } else { at + 1.0 });
            }
            c.fill(Rect::new(end, y + 1.0, 2.0, th - 2.0), 1.0, l.accent);
            let name = l.font(13.0, Weight::Regular);
            for (n, row) in list.iter().enumerate().skip(top).take(page.holds()) {
                let s = page.spot(n - top);
                if n == chosen {
                    c.fill(s, 22.0, l.text.with_alpha(0.12));
                }
                let ib = Rect::new(s.cx() - ICON / 2.0, s.y + 12.0, ICON, ICON);
                paint_face(c, &row.face, ib, ICON * 0.52, l, feeds, k);
                c.text_center(&fit(&row.title, &name, k, s.w + 14.0), &name, Rect::new(s.x - 10.0, s.bottom() - 32.0, s.w + 20.0, 24.0), l.text);
            }
            let pages = list.len().div_ceil(page.holds());
            if pages > 1 {
                let (gap, d) = (18.0, 7.0);
                let left = whole.cx() - (pages as f32 * gap) / 2.0;
                for i in 0..pages {
                    let on = i == top / page.holds();
                    c.fill(Rect::new(left + i as f32 * gap + (gap - d) / 2.0, page.dots - d / 2.0, d, d), d / 2.0, l.text.with_alpha(if on { 0.9 } else { 0.3 }));
                }
            }
        });
    }

    fn draw(&mut self, feeds: &Feeds) {
        self.dirty = false;
        if let Some(p) = self.page {
            return self.draw_page(feeds, p);
        }
        let (k, pad, w, grid, cols) = (self.monitor.scale, self.pad, self.cfg.width, self.grid(), self.cfg.columns as usize);
        let shown = self.visible();
        let rows = self.rows.len().saturating_sub(self.top).min(shown);
        let fixed = if grid { 4.0 * CELL } else { SHOWN as f32 * ROW };
        let tall = HEAD + fixed + 10.0;
        let body = if grid { rows.div_ceil(cols) as f32 * CELL } else { rows as f32 * ROW };
        let h = HEAD + body + if rows > 0 { 10.0 } else { 0.0 };
        let (bw, bh) = (((w + 2.0 * pad) * k).ceil() as i32, ((tall + 2.0 * pad) * k).ceil() as i32);
        if self.bitmap.as_ref().is_none_or(|b| b.w != bw || b.h != bh) {
            self.bitmap = Bitmap::new(bw, bh);
        }
        let m = self.monitor.bounds;
        self.origin = ((m.left + m.right - bw) / 2, m.top + ((m.bottom - m.top) - bh) * 2 / 5);
        if !self.hwnd.is_invalid() {
            self.seen.show(&mut self.look, self.origin, (bw, bh), &self.monitor);
        }
        let l = &self.look;
        let (query, list, top, chosen) = (&self.query, &self.rows, self.top, self.chosen);
        let Some(bmp) = self.bitmap.as_mut() else { return };
        let behind = self.seen.behind.clone();
        bmp.draw(bw, bh, k, |c| {
            c.behind = behind;
            let r = Rect::new(pad, pad, w, h);
            l.paint_panel(c, r);
            c.text_center("\u{E721}", &Font::new(ICONS, 18.0), Rect::new(r.x + 14.0, r.y, 34.0, HEAD), l.gradient(45.0));
            let font = l.font(19.0, Weight::Regular);
            let x = r.x + 58.0;
            let (_, th) = measure("Ag", &font, k, None);
            let ty = r.y + (HEAD - th) / 2.0;
            let mut end = x;
            if query.is_empty() {
                c.text(tr("Search apps, files or settings, or type ? for ideas"), &font, x, ty, l.muted.fade(0.75));
            } else {
                let room = w - 90.0;
                let mut show = query.as_str();
                while measure(show, &font, k, None).0 > room {
                    show = &show[show.chars().next().map_or(1, char::len_utf8)..];
                }
                let wide = c.text(show, &font, x, ty, l.text).0;
                end = x + tail(show, &font, k).map_or(wide + 1.0, |at| if rtl(show) { at - 3.0 } else { at + 1.0 });
            }
            c.fill(Rect::new(end, ty + 1.0, 2.0, th - 2.0), 1.0, l.accent);
            if rows > 0 {
                c.fill(Rect::new(r.x + 14.0, r.y + HEAD - 6.0, w - 28.0, 1.0), 0.0, l.text.with_alpha(0.08));
            }
            let round = (l.radius * 0.6).min(12.0);
            for (n, row) in list.iter().enumerate().skip(top).take(rows) {
                let i = n - top;
                let b = if grid {
                    let cw = (w - 16.0) / cols as f32;
                    Rect::new(r.x + 8.0 + (i % cols) as f32 * cw, r.y + HEAD + (i / cols) as f32 * CELL, cw, CELL)
                } else {
                    Rect::new(r.x + 8.0, r.y + HEAD + i as f32 * ROW, w - 16.0, ROW)
                };
                if n == chosen {
                    c.fill(b.inset(1.0), round, l.text.with_alpha(0.09));
                }
                let size = if grid { 40.0 } else { 26.0 };
                let ib = if grid { Rect::new(b.cx() - size / 2.0, b.y + 14.0, size, size) } else { Rect::new(b.x + 10.0, b.cy() - size / 2.0, size, size) };
                paint_face(c, &row.face, ib, 17.0, l, feeds, k);
                if grid {
                    let f = l.font(12.0, Weight::Regular);
                    let t = fit(&row.title, &f, k, b.w - 12.0);
                    c.text_center(&t, &f, Rect::new(b.x, b.y + 58.0, b.w, 30.0), l.text);
                } else {
                    let (f, small) = (l.font(14.0, Weight::Regular), l.font(12.0, Weight::Regular));
                    let note = if n == chosen { row.pick.other().unwrap_or(&row.note) } else { &row.note };
                    let nw = if note.is_empty() { 0.0 } else { measure(note, &small, k, None).0 + 16.0 };
                    let t = fit(&row.title, &f, k, b.w - 60.0 - nw);
                    let (_, fh) = measure(&t, &f, k, None);
                    c.text(&t, &f, b.x + 48.0, b.cy() - fh / 2.0, l.text);
                    if nw > 0.0 {
                        let sh = measure(note, &small, k, None).1;
                        c.text(note, &small, b.right() - nw, b.cy() - sh / 2.0, l.muted);
                    }
                }
            }
            if list.len() > shown {
                let track = Rect::new(r.right() - 5.0, r.y + HEAD, 2.5, body);
                let size = (track.h * shown as f32 / list.len() as f32).max(24.0);
                let y = track.y + (track.h - size) * top as f32 / (list.len() - shown).max(1) as f32;
                c.fill(Rect::new(track.x, y.min(track.bottom() - size), 2.5, size), 1.2, Color::from(l.text).with_alpha(0.25));
            }
        });
    }

    pub fn render(&mut self, feeds: &Feeds, now: Instant) {
        self.draw(feeds);
        self.present(now);
    }

    pub fn present(&self, now: Instant) {
        let Some(bmp) = &self.bitmap else { return };
        let t = if self.look.motion == Motion::None { 1.0 } else { (now.duration_since(self.opened).as_secs_f32() / 0.12).min(1.0) };
        let t = 1.0 - (1.0 - t).powi(3);
        bmp.present(self.hwnd, self.origin.0, self.origin.1 + if self.page.is_some() { 0 } else { ((1.0 - t) * 10.0 * self.monitor.scale) as i32 }, bmp.w, bmp.h, (t * 255.0) as u8);
    }
}

fn paint_face(c: &mut Canvas, face: &Face, at: Rect, glyph: f32, l: &Look, feeds: &Feeds, k: f32) {
    let (inner, round) = (at.inset(2.0), at.w * 0.27);
    match face {
        Face::Swatch(s) => {
            c.fill(inner, round, *s);
            c.stroke(inner, round, 1.0, l.text.with_alpha(0.2));
        }
        Face::Glyph(g) => c.text_center(g, &Font::new(ICONS, glyph), at, l.text),
        Face::Emoji(e) => c.text_center(e, &Font::new("Segoe UI Emoji", at.w * 0.72), at, l.text),
        Face::Icon(id) => match feeds.app_icon(id, (at.w * k * if at.w < 50.0 { 1.5 } else { 1.0 }).ceil() as i32) {
            Some(img) => c.image(&img, at, 0.0, 1.0, false),
            None => c.fill(inner, round, l.text.with_alpha(0.1)),
        },
    }
}

fn app_row(id: &str, name: &str) -> Row {
    Row { face: Face::Icon(id.into()), title: name.into(), note: String::new(), pick: Pick::App(id.into()) }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

fn shade(m: &Monitor) -> Option<HWND> {
    let h = window::create_sheet(WS_EX_TOPMOST, m.bounds).ok()?;
    unsafe {
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), 90, LWA_ALPHA);
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
    }
    Some(h)
}

impl Drop for Launcher {
    fn drop(&mut self) {
        window::destroy(self.hwnd);
        if let Some(h) = self.shade {
            window::destroy(h);
        }
    }
}

#[cfg(test)]
pub fn said() -> Vec<String> {
    let songs = ["Play or pause", "Next song", "Previous song", "Hibernate"];
    commands().iter().map(|c| c.1).chain(songs).chain(IDEAS.iter().map(|i| i.2)).map(String::from).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win::apps::App;
    use crate::win::windows::Win;

    #[test]
    fn your_own_words_come_first() {
        let feeds = Feeds::sample();
        let area = windows::Win32::Foundation::RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let screen = Monitor { handle: 0, device: String::new(), primary: true, bounds: area, work: area, scale: 1.0 };
        let mut l = Launcher::with(HWND::default(), &Profile::default(), screen, HashMap::new(), Vec::new());
        l.words = [("mail", "example.com"), ("Notes", r"C:\\notes"), ("addr", "1 Main\nStreet"), ("empty", " ")].map(|(w, t)| Word { word: w.into(), text: t.into() }).to_vec();
        let mut first = |q: &str| {
            l.query = q.into();
            l.search(&feeds);
            l.rows.first().map(|r| r.title.clone()).unwrap_or_default()
        };
        assert_eq!([first("mail"), first("notes"), first("ADDR")], ["Open example.com", r"Open C:\\notes", "1 Main Street"]);
        assert_ne!(first("empty"), "");
    }

    #[test]
    fn a_setting_is_found_but_never_before_an_app() {
        let mut feeds = Feeds::sample();
        feeds.windows.clear();
        feeds.apps = ["Glass Notes", "Colour Studio"].iter().map(|n| App { id: n.to_string(), name: n.to_string(), target: String::new() }).collect();
        let area = windows::Win32::Foundation::RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let screen = Monitor { handle: 0, device: String::new(), primary: true, bounds: area, work: area, scale: 1.0 };
        let mut l = Launcher::with(HWND::default(), &Profile::default(), screen, HashMap::new(), Vec::new());
        let mut rows = |q: &str| {
            l.try_out(q, &feeds);
            l.rows.iter().map(|r| (r.title.clone(), matches!(r.pick, Pick::Setting(_)))).collect::<Vec<_>>()
        };
        let glass = rows("glass");
        assert_eq!(glass[0], ("Glass Notes".to_string(), false));
        assert!(glass.contains(&("Glass".to_string(), true)));
        assert!(rows("size of ev")[0].1);
        assert!(rows("gl").iter().all(|r| !r.1));
    }

    #[test]
    fn an_app_comes_before_a_search_on_a_website() {
        let mut feeds = Feeds::sample();
        feeds.windows.clear();
        feeds.apps = ["Google Chrome", "Paint.NET", "Steam"].iter().map(|n| App { id: n.to_string(), name: n.to_string(), target: String::new() }).collect();
        let area = windows::Win32::Foundation::RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let screen = Monitor { handle: 0, device: String::new(), primary: true, bounds: area, work: area, scale: 1.0 };
        let mut l = Launcher::with(HWND::default(), &Profile::default(), screen, HashMap::new(), Vec::new());
        let mut first = |q: &str| {
            l.try_out(q, &feeds);
            l.rows[0].title.clone()
        };
        assert_eq!(first("google chrome"), "Google Chrome");
        assert_eq!(first("paint.net"), "Paint.NET");
        assert_eq!(first("chorme"), "Google Chrome");
        assert_eq!(first("google cats"), "Search Google for \u{201C}cats\u{201D}");
        assert_eq!(first("luxury-ui.com"), "Open luxury-ui.com");
        let sample = Feeds::sample().windows.swap_remove(0);
        feeds.windows = ["OneNote", "Notepad"].iter().enumerate().map(|(i, n)| Win { hwnd: i as isize + 1, title: n.to_string(), exe: format!("{n}.exe"), ..sample.clone() }).collect();
        l.try_out("close note", &feeds);
        assert_eq!(l.rows.iter().take_while(|r| r.title.starts_with("Close ")).map(|r| r.title.as_str()).collect::<Vec<_>>(), ["Close Notepad"]);
    }

    #[test]
    fn nothing_you_type_breaks_it() {
        const BITS: &[&str] = &[
            "remind me", "at", "in", "to", "tomorrow", "timer", "alarm", "wake me up", "volume", "brightness", "close", "quit", "todo", "note", "password", "roll", "random", "days until", "days since", "week", "time in", "time", "clip", "shut down in", "cancel", "help", "disk", "ram", "battery", "date 14 march", "date", "pick a colour", "?", ":", ":heart", "#", "#f0", "#ff8800",
            "rgb(", "255, 1, 1)", "hsl(", "yt", "g", "http://", "www.", ".com", "km", "to miles", "usd", "in", "%", "of", "^", "**", "(", ")", "/", "/0", "-", "+", "*", "e", "pi", "sqrt", "sqrt(-1)", "1e999", "99999999999999999999", "0", "0.", ".5", "7", "18:30", "25:61", "am", "pm", "min", "h", "days", "2027-02-30", "31 february", "christmas",
            "\u{5E9}\u{5DC}\u{5D5}\u{5DD}", "\u{645}\u{631}\u{62D}\u{628}\u{627}", "\u{1F600}", "\u{1F468}\u{200D}\u{1F469}", "\u{130}", "\u{DF}", "e\u{301}", "\u{FF11}\u{FF12}", "\u{0}", "\t", "\u{202E}", "\u{FEFF}", "\"", "'", "\\", "chrome", "Notepad",
        ];
        let feeds = Feeds::sample();
        let area = windows::Win32::Foundation::RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let screen = Monitor { handle: 0, device: String::new(), primary: true, bounds: area, work: area, scale: 1.0 };
        let mut l = Launcher::with(HWND::default(), &Profile::default(), screen, HashMap::new(), Vec::new());
        let mut n = 0x2545_F491_4F6C_DD1Du64;
        let mut next = |most: usize| {
            n ^= n << 13;
            n ^= n >> 7;
            n ^= n << 17;
            n as usize % most
        };
        for _ in 0..6000 {
            let q: Vec<&str> = (0..=next(5)).map(|_| BITS[next(BITS.len())]).collect();
            let q = q.join(if next(4) == 0 { "" } else { " " });
            let cut: String = q.chars().take(1 + next(40)).collect();
            l.try_out(&cut, &feeds);
            assert!(!l.rows.is_empty(), "{cut:?}");
        }
    }

    #[test]
    fn prefers_starts_and_words() {
        let start = score("Firefox", "fire").unwrap();
        let word = score("Mozilla Firefox", "fire").unwrap();
        let inside = score("Campfire", "fire").unwrap();
        assert!(start > word && word > inside);
        assert!(score("Visual Studio Code", "vsc").is_some());
        assert!(score("Notepad", "xyz").is_none());
    }
}
