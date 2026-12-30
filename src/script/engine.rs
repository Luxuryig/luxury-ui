use super::*;
use crate::gfx::Font;
use crate::gfx::text::{Weight, measure};
use crate::win::clock;
use mlua::{ChunkMode, Function, Lua, LuaOptions, MultiValue, StdLib, Table, Value, Variadic, VmState};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

const MEMORY: usize = 24 << 20;
const TO_LOAD: Duration = Duration::from_millis(500);
const TO_ANSWER: Duration = Duration::from_millis(100);
const MOST_MARKS: usize = 4000;
const MOST_POINTS: usize = 4000;
const MOST_TIMERS: usize = 16;
const MOST_KEPT: usize = 200;
const CALLS_AT_ONCE: usize = 4;
const CALLS_A_MINUTE: usize = 30;

type Answer<T> = std::result::Result<T, mlua::Error>;

fn wrong<T>(words: impl Into<String>) -> Answer<T> {
    Err(mlua::Error::runtime(words.into()))
}

struct Pen {
    marks: Vec<Mark>,
    cost: f32,
    room: (f32, f32),
    turns: Vec<(f32, f32, f32)>,
    open: bool,
    fonts: (Rc<str>, Rc<str>),
}

impl Pen {
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        self.turns.iter().rev().fold((x, y), |(x, y), (a, cx, cy)| {
            let (s, c) = a.sin_cos();
            (cx + (x - cx) * c - (y - cy) * s, cy + (x - cx) * s + (y - cy) * c)
        })
    }

    fn put(&mut self, m: Mark, cost: f32) -> Answer<()> {
        if !self.open {
            return wrong("Drawing only works inside draw");
        }
        self.cost += cost.max(0.0) + 400.0;
        let most = (self.room.0 * self.room.1 * 40.0).clamp(3e6, 12e6);
        if self.marks.len() >= MOST_MARKS || self.cost > most {
            return wrong("This draws too much in one go");
        }
        self.marks.push(m);
        Ok(())
    }

    fn spread(&self, w: f32, h: f32) -> f32 {
        w.abs().min(self.room.0) * h.abs().min(self.room.1)
    }
}

pub struct Web {
    pub number: u32,
    pub host: String,
    pub path: String,
}

struct Timer {
    every: Duration,
    next: Instant,
    job: Function,
}

pub struct Engine {
    lua: Lua,
    pen: Rc<RefCell<Pen>>,
    brush: Table,
    until: Rc<Cell<Instant>>,
    hands: Rc<Cell<bool>>,
    deeds: Rc<RefCell<Vec<Deed>>>,
    said: Rc<RefCell<Vec<String>>>,
    web: Rc<RefCell<Vec<Web>>>,
    waiting: Rc<RefCell<HashMap<u32, Function>>>,
    timers: Rc<RefCell<Vec<Timer>>>,
    kept: Rc<RefCell<Kept>>,
    pub info: Info,
}

struct Kept {
    file: Option<PathBuf>,
    list: BTreeMap<String, serde_json::Value>,
    changed: bool,
}

fn number(v: f64, what: &str) -> Answer<f32> {
    if v.is_finite() { Ok(v.clamp(-20_000.0, 20_000.0) as f32) } else { wrong(format!("{what} is not a number")) }
}

fn named(o: Option<&Table>, key: &str) -> Answer<Option<f32>> {
    match o.map(|o| o.raw_get::<Value>(key)).transpose()? {
        None | Some(Value::Nil) => Ok(None),
        Some(Value::Number(n)) => number(n, key).map(Some),
        Some(Value::Integer(n)) => number(n as f64, key).map(Some),
        Some(_) => wrong(format!("{key} has to be a number")),
    }
}

fn yes(o: Option<&Table>, key: &str) -> Answer<bool> {
    Ok(matches!(o.map(|o| o.raw_get::<Value>(key)).transpose()?, Some(Value::Boolean(true))))
}

fn word(o: Option<&Table>, key: &str) -> Answer<Option<String>> {
    match o.map(|o| o.raw_get::<Value>(key)).transpose()? {
        None | Some(Value::Nil) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.to_string_lossy())),
        Some(_) => wrong(format!("{key} has to be text")),
    }
}

fn tint(s: &str) -> Answer<Tint> {
    let (name, alpha) = match s.trim().split_once(' ') {
        Some((n, a)) => (n, a.trim().parse::<f32>().ok().filter(|a| a.is_finite())),
        None => (s.trim(), Some(1.0)),
    };
    let base = match name {
        "text" => Base::Text,
        "muted" => Base::Muted,
        "accent" => Base::Accent,
        "accent2" => Base::AccentEnd,
        "surface" => Base::Surface,
        "white" => Base::Own(Color::WHITE),
        "black" => Base::Own(Color::BLACK),
        _ => {
            let digits = name.strip_prefix('#').filter(|d| [6, 8].contains(&d.len()) && d.bytes().all(|b| b.is_ascii_hexdigit()));
            let Some(v) = digits.and_then(|d| u32::from_str_radix(d, 16).ok().map(|v| if d.len() == 8 { v } else { v << 8 | 0xFF })) else {
                return wrong(format!("{name} is not a colour. Use accent, text, muted, surface or #RRGGBB"));
            };
            Base::Own(Color::rgb(v >> 8).with_alpha((v & 0xFF) as f32 / 255.0))
        }
    };
    match alpha {
        Some(a) => Ok(Tint { base, alpha: a.clamp(0.0, 1.0) }),
        None => wrong(format!("{s} is not a colour")),
    }
}

fn ink(v: Value, usual: &str) -> Answer<Ink> {
    match v {
        Value::Nil => tint(usual).map(Ink::plain),
        Value::String(s) if &*s.as_bytes() == b"gradient" => Ok(Ink { from: tint("accent")?, to: Some(tint("accent2")?), angle: 0.0 }),
        Value::String(s) => tint(&s.to_string_lossy()).map(Ink::plain),
        Value::Table(t) => {
            let end = |i: i64| -> Answer<Tint> {
                match t.raw_get::<Value>(i)? {
                    Value::String(s) => tint(&s.to_string_lossy()),
                    _ => wrong("A gradient is two colours, like { \"accent\", \"#FFFFFF\" }"),
                }
            };
            Ok(Ink { from: end(1)?, to: Some(end(2)?), angle: named(Some(&t), "angle")?.unwrap_or(0.0) })
        }
        _ => wrong("That is not a colour"),
    }
}

fn options(lua: &Lua, v: Value) -> Answer<Option<Table>> {
    match v {
        Value::Nil => Ok(None),
        Value::Table(t) if t.raw_len() >= 2 => {
            let o = lua.create_table()?;
            o.raw_set("color", t)?;
            Ok(Some(o))
        }
        Value::Table(t) => Ok(Some(t)),
        s @ Value::String(_) => {
            let o = lua.create_table()?;
            o.raw_set("color", s)?;
            Ok(Some(o))
        }
        _ => wrong("Put colours and sizes in { }, like { color = \"accent\" }"),
    }
}

fn paint(o: Option<&Table>, usual: &str) -> Answer<Ink> {
    ink(o.map(|o| o.raw_get::<Value>("color")).transpose()?.unwrap_or(Value::Nil), usual)
}

fn font_of(o: Option<&Table>, pen: &Pen) -> Answer<Letters> {
    let family = word(o, "font")?.map(|f| f.chars().take(80).collect::<String>());
    let numbers = yes(o, "numbers")?;
    let weight = word(o, "weight")?.unwrap_or_default().to_lowercase();
    let weight = match weight.as_str() {
        "" | "regular" => Weight::Regular,
        "light" => Weight::Light,
        "semibold" => Weight::SemiBold,
        "bold" => Weight::Bold,
        _ => return wrong("weight is light, regular, semibold or bold"),
    };
    let _ = pen;
    Ok(Letters {
        family,
        numbers,
        size: named(o, "size")?.unwrap_or(16.0).clamp(4.0, 400.0),
        weight,
        spacing: named(o, "spacing")?.unwrap_or(0.0).clamp(-10.0, 60.0),
        wrap: named(o, "width")?.map(|w| w.clamp(10.0, 4000.0)),
    })
}

fn plain_name(name: &str) -> bool {
    let ext = name.rsplit_once('.').map(|e| e.1.to_lowercase());
    name.len() <= 80 && !name.starts_with('.') && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) && !name.chars().any(char::is_control) && matches!(ext.as_deref(), Some("png" | "jpg" | "jpeg"))
}

pub fn pictures_in(code: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for quote in ['"', '\''] {
        for name in code.lines().flat_map(|l| l.split(quote).skip(1).step_by(2)) {
            if plain_name(name) && !out.iter().any(|o| o == name) && out.len() < 24 {
                out.push(name.into());
            }
        }
    }
    out
}

fn site(name: &str) -> bool {
    let end = name.rsplit('.').next().unwrap_or("");
    name.len() <= 120
        && name.contains('.')
        && name.split('.').all(|p| !p.is_empty() && !p.starts_with('-') && p.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))
        && end.bytes().any(|b| b.is_ascii_lowercase())
        && !["local", "localhost", "internal", "lan", "home", "arpa"].contains(&end)
}

fn split(url: &str) -> Option<(String, String)> {
    let rest = url.strip_prefix("https://")?;
    let cut = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = rest[..cut].to_lowercase();
    let path = rest[cut..].split('#').next().unwrap_or("");
    let fine = site(&host) && url.len() <= 2000 && path.bytes().all(|b| (0x21..0x7F).contains(&b));
    fine.then(|| (host, if path.starts_with('/') { path.into() } else { format!("/{path}") }))
}

fn to_lua(lua: &Lua, v: &serde_json::Value) -> Answer<Value> {
    use serde_json::Value as J;
    Ok(match v {
        J::Null => Value::Nil,
        J::Bool(b) => Value::Boolean(*b),
        J::Number(n) => Value::Number(n.as_f64().unwrap_or(0.0)),
        J::String(s) => Value::String(lua.create_string(s)?),
        J::Array(list) => {
            let t = lua.create_table_with_capacity(list.len(), 0)?;
            for (i, v) in list.iter().enumerate() {
                t.raw_set(i + 1, to_lua(lua, v)?)?;
            }
            Value::Table(t)
        }
        J::Object(map) => {
            let t = lua.create_table_with_capacity(0, map.len())?;
            for (k, v) in map {
                t.raw_set(k.as_str(), to_lua(lua, v)?)?;
            }
            Value::Table(t)
        }
    })
}

fn words(v: &Value) -> String {
    match v {
        Value::Nil => "nil".into(),
        Value::Boolean(b) => b.to_string(),
        Value::Integer(n) => n.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.to_string_lossy(),
        other => other.type_name().into(),
    }
}

pub fn tell(e: &mlua::Error) -> String {
    let mut inner = e;
    while let mlua::Error::CallbackError { cause, .. } = inner {
        inner = cause;
    }
    if matches!(inner, mlua::Error::MemoryError(_)) {
        return "This code uses too much memory".into();
    }
    let place = |s: &str| s.find("widget:").and_then(|i| s[i + 7..].split(':').next().and_then(|n| n.parse::<u32>().ok()));
    let line = place(&inner.to_string()).or_else(|| place(&e.to_string()));
    let text = inner.to_string();
    let first = text.lines().next().unwrap_or("").trim_start_matches("runtime error: ").trim_start_matches("syntax error: ");
    let clean = first.strip_prefix("widget:").and_then(|r| r.split_once(": ")).map_or(first, |r| r.1);
    let clean: String = clean.chars().take(240).collect();
    line.map_or(clean.clone(), |n| format!("Line {n}: {clean}"))
}

impl Engine {
    pub fn new(code: &str, folder: Option<&Path>, notes: Option<PathBuf>, data: &Data) -> std::result::Result<Self, String> {
        Self::build(code, folder, notes, data).map_err(|e| tell(&e))
    }

    fn build(code: &str, folder: Option<&Path>, notes: Option<PathBuf>, data: &Data) -> Answer<Self> {
        let safe = StdLib::MATH | StdLib::STRING | StdLib::TABLE | StdLib::UTF8 | StdLib::BIT | StdLib::BUFFER | StdLib::COROUTINE;
        let lua = Lua::new_with(safe, LuaOptions::default())?;
        lua.set_memory_limit(MEMORY)?;
        let until = Rc::new(Cell::new(Instant::now() + TO_LOAD));
        let limit = until.clone();
        lua.set_interrupt(move |_| if Instant::now() > limit.get() { wrong("This code is too slow") } else { Ok(VmState::Continue) });
        let g = lua.globals();
        for gone in ["require", "loadstring", "getfenv", "setfenv", "collectgarbage", "newproxy", "gcinfo"] {
            g.set(gone, Value::Nil)?;
        }
        let pen = Rc::new(RefCell::new(Pen { marks: Vec::new(), cost: 0.0, room: (300.0, 200.0), turns: Vec::new(), open: false, fonts: (data.font.as_str().into(), data.numbers.as_str().into()) }));
        let info = Rc::new(RefCell::new(Info::default()));
        let (told, named_once) = (info.clone(), Rc::new(Cell::new(false)));
        let done = named_once.clone();
        g.set("widget", lua.create_function(move |_, t: Table| {
            if done.replace(true) {
                return wrong("widget works once, at the top of the code");
            }
            let mut i = told.borrow_mut();
            let side = |key: &str, usual: f32| Ok::<f32, mlua::Error>(named(Some(&t), key)?.unwrap_or(usual).clamp(16.0, 2000.0));
            i.size = (side("width", 300.0)?, side("height", 200.0)?);
            i.every = named(Some(&t), "every")?.map_or(1.0, |v| v.clamp(0.0, 3600.0));
            i.city = word(Some(&t), "city")?.unwrap_or_default().chars().take(80).collect();
            let list = |key: &str| -> Answer<Vec<String>> {
                match t.raw_get::<Value>(key)? {
                    Value::Nil => Ok(Vec::new()),
                    Value::Table(l) => l.sequence_values::<String>().take(16).collect(),
                    _ => wrong(format!("{key} is a list, like {{ \"music\" }}")),
                }
            };
            i.uses = list("uses")?;
            if let Some(odd) = i.uses.iter().find(|u| !USES.iter().any(|k| k.0 == u.as_str())) {
                return wrong(format!("There is nothing called {odd} to use"));
            }
            i.sites = list("sites")?.into_iter().map(|s| s.to_lowercase()).collect();
            i.sites.sort();
            i.sites.dedup();
            if let Some(odd) = i.sites.iter().find(|s| !site(s)) {
                return wrong(format!("{odd} is not a website. Write it like api.example.com"));
            }
            Ok(())
        })?)?;
        let me = Self {
            brush: lua.create_table()?,
            pen,
            until,
            hands: Rc::new(Cell::new(false)),
            deeds: Rc::default(),
            said: Rc::default(),
            web: Rc::default(),
            waiting: Rc::default(),
            timers: Rc::default(),
            kept: Rc::new(RefCell::new(Kept::open(notes))),
            info: Info::default(),
            lua,
        };
        me.tools(&info)?;
        me.marks(folder.map(Path::to_path_buf))?;
        for (name, _) in USES {
            me.empty(name)?;
        }
        me.lua.sandbox(true)?;
        me.lua.load(code).set_name("=widget").set_mode(ChunkMode::Text).exec()?;
        named_once.set(true);
        let mut me = me;
        me.info = info.borrow().clone();
        let has = |name: &str| matches!(me.lua.globals().get::<Value>(name), Ok(Value::Function(_)));
        me.info.wheel = has("wheel");
        me.info.mouse = has("move") || me.info.uses.iter().any(|u| u == "mouse");
        if !has("draw") {
            return wrong("There is no draw function yet");
        }
        me.pen.borrow_mut().room = me.info.size;
        me.brush.raw_set("w", me.info.size.0)?;
        me.brush.raw_set("h", me.info.size.1)?;
        me.point(-1.0, -1.0, false);
        me.data(data)?;
        Ok(me)
    }

    fn empty(&self, name: &'static str) -> Answer<()> {
        let (t, rule) = (self.lua.create_table()?, self.lua.create_table()?);
        rule.set("__index", self.lua.create_function(move |_, _: MultiValue| wrong::<()>(format!("Add \"{name}\" to uses in widget first")))?)?;
        t.set_metatable(Some(rule))?;
        self.lua.globals().set(name, t)
    }

    fn tools(&self, info: &Rc<RefCell<Info>>) -> Answer<()> {
        let (lua, g) = (&self.lua, self.lua.globals());
        g.set("now", lua.create_function(|lua, ()| {
            let t = clock::now();
            let out = lua.create_table()?;
            let day = clock::days(t.wYear as i32, t.wMonth as i32, t.wDay as i32);
            for (k, v) in [("year", t.wYear), ("month", t.wMonth), ("day", t.wDay), ("hour", t.wHour), ("minute", t.wMinute), ("second", t.wSecond), ("ms", t.wMilliseconds), ("weekday", (clock::weekday(day) + 6) as u16 % 7 + 1)] {
                out.raw_set(k, v)?;
            }
            Ok(out)
        })?)?;
        g.set("date", lua.create_function(|_, f: String| if f.len() > 60 { wrong("That date format is too long") } else { Ok(clock::date(&clock::now(), &f)) })?)?;
        let born = Instant::now();
        g.set("elapsed", lua.create_function(move |_, ()| Ok(born.elapsed().as_secs_f64()))?)?;
        let said = self.said.clone();
        g.set("print", lua.create_function(move |_, v: Variadic<Value>| {
            let line: String = v.iter().map(words).collect::<Vec<_>>().join(" ").chars().take(200).collect();
            let mut s = said.borrow_mut();
            s.push(line);
            let extra = s.len().saturating_sub(5);
            s.drain(..extra);
            Ok(())
        })?)?;
        let timers = self.timers.clone();
        g.set("timer", lua.create_function(move |_, (seconds, job): (f64, Function)| {
            if timers.borrow().len() >= MOST_TIMERS {
                return wrong("There are too many timers");
            }
            let every = Duration::from_secs_f32(number(seconds, "The time")?.clamp(0.1, 20_000.0));
            timers.borrow_mut().push(Timer { every, next: Instant::now() + every, job });
            Ok(())
        })?)?;
        let json = lua.create_table()?;
        json.set("read", lua.create_function(|lua, s: mlua::String| match serde_json::from_slice(&s.as_bytes()) {
            Ok(v) => to_lua(lua, &v),
            Err(_) => Ok(Value::Nil),
        })?)?;
        g.set("json", json)?;
        let saved = lua.create_table()?;
        let kept = self.kept.clone();
        saved.set("get", lua.create_function(move |lua, k: String| kept.borrow().list.get(&k).map_or(Ok(Value::Nil), |v| to_lua(lua, v)))?)?;
        let kept = self.kept.clone();
        saved.set("set", lua.create_function(move |_, (k, v): (String, Value)| {
            let v = match v {
                Value::Nil => None,
                Value::Boolean(b) => Some(b.into()),
                Value::Integer(n) => Some(n.into()),
                Value::Number(n) if n.is_finite() => Some(n.into()),
                Value::String(s) if s.as_bytes().len() <= 4000 => Some(s.to_string_lossy().into()),
                _ => return wrong("Only numbers, yes or no and short text can be saved"),
            };
            let mut kept = kept.borrow_mut();
            if k.len() > 80 || (v.is_some() && !kept.list.contains_key(&k) && kept.list.len() >= MOST_KEPT) {
                return wrong("There is too much saved already");
            }
            if kept.list.get(&k) != v.as_ref() {
                match v {
                    Some(v) => drop(kept.list.insert(k, v)),
                    None => drop(kept.list.remove(&k)),
                }
                kept.changed = true;
            }
            Ok(())
        })?)?;
        g.set("saved", saved)?;
        let http = lua.create_table()?;
        let (web, waiting, known) = (self.web.clone(), self.waiting.clone(), info.clone());
        let (count, recent) = (Cell::new(0u32), RefCell::new(Vec::<Instant>::new()));
        http.set("get", lua.create_function(move |_, (url, job): (String, Function)| {
            let Some((host, path)) = split(&url) else { return wrong("Write the whole address, starting with https://") };
            if !known.borrow().sites.contains(&host) {
                return wrong(format!("Add \"{host}\" to sites in widget first"));
            }
            let mut recent = recent.borrow_mut();
            recent.retain(|t| t.elapsed() < Duration::from_secs(60));
            if waiting.borrow().len() >= CALLS_AT_ONCE || recent.len() >= CALLS_A_MINUTE {
                return wrong("That is too many downloads at once");
            }
            recent.push(Instant::now());
            count.set(count.get().wrapping_add(1));
            waiting.borrow_mut().insert(count.get(), job);
            web.borrow_mut().push(Web { number: count.get(), host, path });
            Ok(())
        })?)?;
        g.set("http", http)?;
        let (hands, deeds, known) = (self.hands.clone(), self.deeds.clone(), info.clone());
        g.set("open", lua.create_function(move |_, url: String| {
            let Some((host, path)) = split(&url) else { return wrong("Only web pages can be opened, starting with https://") };
            if !known.borrow().sites.contains(&host) {
                return wrong(format!("Add \"{host}\" to sites in widget first"));
            }
            if !hands.get() {
                return wrong("open only works inside click");
            }
            deeds.borrow_mut().push(Deed::Open(format!("https://{host}{path}")));
            Ok(())
        })?)
    }

    fn deed(&self, make: impl Fn(f32) -> Deed + 'static) -> Answer<Function> {
        let (hands, deeds) = (self.hands.clone(), self.deeds.clone());
        self.lua.create_function(move |_, v: Option<f64>| {
            if !hands.get() {
                return wrong("This only works inside click or wheel");
            }
            deeds.borrow_mut().push(make(number(v.unwrap_or(0.0), "The level")?));
            Ok(())
        })
    }

    pub fn data(&self, d: &Data) -> Answer<()> {
        let g = self.lua.globals();
        self.pen.borrow_mut().fonts = (d.font.as_str().into(), d.numbers.as_str().into());
        for name in &self.info.uses {
            let t = self.lua.create_table()?;
            match name.as_str() {
                "music" => {
                    let m = &d.music;
                    t.raw_set("title", m.title.as_str())?;
                    t.raw_set("artist", m.artist.as_str())?;
                    t.raw_set("playing", m.playing)?;
                    t.raw_set("length", m.length)?;
                    let (at, length, moves, read) = (m.at, m.length, m.playing && m.length > 0.0, Instant::now());
                    t.raw_set("at", self.lua.create_function(move |_, ()| Ok(if moves { (at + read.elapsed().as_secs_f32()).min(length) } else { at }))?)?;
                    t.raw_set("toggle", self.deed(|_| Deed::Toggle)?)?;
                    t.raw_set("next", self.deed(|_| Deed::Next)?)?;
                    t.raw_set("back", self.deed(|_| Deed::Back)?)?;
                }
                "volume" => {
                    t.raw_set("level", d.volume.0)?;
                    t.raw_set("muted", d.volume.1)?;
                    t.raw_set("set", self.deed(Deed::Volume)?)?;
                    t.raw_set("mute", self.deed(|_| Deed::Mute)?)?;
                }
                "battery" => {
                    t.raw_set("there", d.battery.is_some())?;
                    t.raw_set("level", d.battery.map_or(1.0, |b| b.0))?;
                    t.raw_set("charging", d.battery.is_some_and(|b| b.1))?;
                }
                "pc" => {
                    for (k, v) in ["cpu", "memory", "memory_used", "memory_total", "disk", "disk_free", "download", "upload"].iter().zip(d.pc) {
                        t.raw_set(*k, v)?;
                    }
                    t.raw_set("online", d.online)?;
                }
                "gpu" => {
                    t.raw_set("load", d.gpu.0)?;
                    t.raw_set("heat", d.gpu.1)?;
                }
                "weather" => {
                    t.raw_set("ready", d.weather.is_some())?;
                    let days = self.lua.create_table()?;
                    if let Some(w) = &d.weather {
                        t.raw_set("place", w.place.as_str())?;
                        t.raw_set("degrees", w.degrees)?;
                        t.raw_set("code", w.code)?;
                        t.raw_set("daylight", w.day)?;
                        for (i, (at, code, high, low)) in w.ahead.iter().enumerate() {
                            let day = self.lua.create_table()?;
                            day.raw_set("name", ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][clock::weekday(*at) as usize % 7])?;
                            day.raw_set("label", clock::date(&clock::system(*at), "ddd"))?;
                            day.raw_set("code", *code)?;
                            day.raw_set("high", *high)?;
                            day.raw_set("low", *low)?;
                            days.raw_set(i + 1, day)?;
                        }
                    }
                    t.raw_set("days", days)?;
                }
                "sound" => {
                    t.raw_set("playing", crate::win::audio::playing())?;
                    t.raw_set("levels", self.lua.create_sequence_from(if d.still { super::pretend() } else { crate::win::audio::levels() })?)?;
                }
                _ => continue,
            }
            g.set(name.as_str(), t)?;
        }
        Ok(())
    }

    fn marks(&self, folder: Option<PathBuf>) -> Answer<()> {
        let (lua, c) = (&self.lua, &self.brush);
        let pen = self.pen.clone();
        c.set("rect", lua.create_function(move |lua, (_, x, y, w, h, o): (Table, f64, f64, f64, f64, Value)| {
            let o = options(lua, o)?;
            let (x, y, w, h) = (number(x, "x")?, number(y, "y")?, number(w, "The width")?, number(h, "The height")?);
            let round = named(o.as_ref(), "round")?.unwrap_or(0.0).clamp(0.0, 2000.0);
            let (ink, line) = (paint(o.as_ref(), "text")?, named(o.as_ref(), "line")?);
            if w <= 0.0 || h <= 0.0 {
                return Ok(());
            }
            let mut p = pen.borrow_mut();
            let cost = p.spread(w, h);
            if p.turns.is_empty() {
                return p.put(Mark::Box { r: Rect::new(x, y, w, h), round, ink, line }, cost);
            }
            let points = corners(x, y, w, h, round).into_iter().map(|(x, y)| p.at(x, y)).collect();
            let m = line.map_or(Mark::Shape { points: Vec::new(), ink }, |line| Mark::Line { points: Vec::new(), ink, line, closed: true, smooth: false });
            p.put(m.with(points), cost)
        })?)?;
        let pen = self.pen.clone();
        c.set("circle", lua.create_function(move |lua, (_, x, y, r, o): (Table, f64, f64, f64, Value)| {
            let o = options(lua, o)?;
            let (x, y, r) = (number(x, "x")?, number(y, "y")?, number(r, "The radius")?);
            let (ink, line) = (paint(o.as_ref(), "text")?, named(o.as_ref(), "line")?);
            if r <= 0.0 {
                return Ok(());
            }
            let mut p = pen.borrow_mut();
            let ((x, y), cost) = (p.at(x, y), p.spread(r * 2.0, r * 2.0));
            p.put(Mark::Box { r: Rect::new(x - r, y - r, r * 2.0, r * 2.0), round: r, ink, line }, cost)
        })?)?;
        let pen = self.pen.clone();
        c.set("arc", lua.create_function(move |lua, (_, x, y, r, from, to, o): (Table, f64, f64, f64, f64, f64, Value)| {
            let o = options(lua, o)?;
            let (x, y, r) = (number(x, "x")?, number(y, "y")?, number(r, "The radius")?);
            let (from, to) = (number(from, "The start")?.clamp(-10.0, 10.0), number(to, "The end")?.clamp(-10.0, 10.0));
            let (ink, line) = (paint(o.as_ref(), "accent")?, named(o.as_ref(), "line")?.unwrap_or(4.0));
            let sweep = (to - from).clamp(-1.0, 1.0);
            if r <= 0.0 || sweep == 0.0 {
                return Ok(());
            }
            let steps = ((sweep.abs() * 72.0).ceil() as usize).max(2);
            let mut p = pen.borrow_mut();
            let points = (0..=steps)
                .map(|i| {
                    let a = (from + sweep * i as f32 / steps as f32 - 0.25) * TAU;
                    p.at(x + r * a.cos(), y + r * a.sin())
                })
                .collect();
            let cost = p.spread(r * 2.0, r * 2.0);
            p.put(Mark::Line { points, ink, line, closed: sweep.abs() >= 1.0, smooth: false }, cost)
        })?)?;
        let pen = self.pen.clone();
        c.set("line", lua.create_function(move |lua, (_, x1, y1, x2, y2, o): (Table, f64, f64, f64, f64, Value)| {
            let o = options(lua, o)?;
            let mut p = pen.borrow_mut();
            let points = vec![p.at(number(x1, "x")?, number(y1, "y")?), p.at(number(x2, "x")?, number(y2, "y")?)];
            let (ink, line) = (paint(o.as_ref(), "text")?, named(o.as_ref(), "line")?.unwrap_or(2.0));
            let cost = p.spread(points[0].0 - points[1].0, points[0].1 - points[1].1);
            p.put(Mark::Line { points, ink, line, closed: false, smooth: false }, cost)
        })?)?;
        let pen = self.pen.clone();
        c.set("path", lua.create_function(move |lua, (_, list, o): (Table, Table, Value)| {
            let o = options(lua, o)?;
            let n = list.raw_len();
            if n % 2 != 0 || n / 2 > MOST_POINTS {
                return wrong("A path is a list of x and y, up to 4000 points");
            }
            if n < 4 {
                return Ok(());
            }
            let mut p = pen.borrow_mut();
            let mut points = Vec::with_capacity(n / 2);
            for i in (1..n).step_by(2) {
                points.push(p.at(number(list.raw_get(i)?, "x")?, number(list.raw_get(i + 1)?, "y")?));
            }
            let (line, closed) = (named(o.as_ref(), "line")?, yes(o.as_ref(), "close")?);
            let ink = paint(o.as_ref(), "accent")?;
            let (low, high) = points.iter().fold(((f32::MAX, f32::MAX), (f32::MIN, f32::MIN)), |(a, b), q| ((a.0.min(q.0), a.1.min(q.1)), (b.0.max(q.0), b.1.max(q.1))));
            let cost = p.spread(high.0 - low.0, high.1 - low.1) + points.len() as f32 * 60.0;
            if yes(o.as_ref(), "fill")? {
                return p.put(Mark::Shape { points, ink }, cost);
            }
            p.put(Mark::Line { points, ink, line: line.unwrap_or(2.0), closed, smooth: yes(o.as_ref(), "smooth")? }, cost)
        })?)?;
        let pen = self.pen.clone();
        c.set("text", lua.create_function(move |lua, (_, s, x, y, o): (Table, Value, f64, f64, Value)| {
            let o = options(lua, o)?;
            let mut p = pen.borrow_mut();
            let text: String = words(&s).chars().filter(|c| !c.is_control() || *c == '\n').take(2000).collect();
            let letters = font_of(o.as_ref(), &p)?;
            let align = match word(o.as_ref(), "align")?.as_deref() {
                None | Some("left") => Align::Start,
                Some("center") => Align::Center,
                Some("right") => Align::End,
                _ => return wrong("align is left, center or right"),
            };
            let (at, ink, middle) = (p.at(number(x, "x")?, number(y, "y")?), paint(o.as_ref(), "text")?, yes(o.as_ref(), "middle")?);
            let cost = letters.size * letters.size * text.chars().count() as f32;
            if text.trim().is_empty() { Ok(()) } else { p.put(Mark::Text { text, at, letters, align, middle, ink }, cost) }
        })?)?;
        let pen = self.pen.clone();
        c.set("measure", lua.create_function(move |lua, (_, s, o): (Table, Value, Value)| {
            let o = options(lua, o)?;
            let p = pen.borrow();
            let l = font_of(o.as_ref(), &p)?;
            let family = l.family.clone().map_or_else(|| if l.numbers { p.fonts.1.clone() } else { p.fonts.0.clone() }, |f| f.as_str().into());
            let text: String = words(&s).chars().take(2000).collect();
            Ok(measure(&text, &Font { family, size: l.size, weight: l.weight, tracking: l.spacing }, 1.0, l.wrap))
        })?)?;
        let pen = self.pen.clone();
        c.set("picture", lua.create_function(move |lua, (_, name, x, y, w, h, o): (Table, String, f64, f64, f64, f64, Value)| {
            let o = options(lua, o)?;
            let source = if name == "cover" {
                Source::Cover
            } else if plain_name(&name) {
                match &folder {
                    Some(f) => Source::File(f.join(&name).to_string_lossy().into_owned()),
                    None => return wrong(format!("{name} is not here")),
                }
            } else {
                return wrong(format!("{name} has to be a png or jpg next to the code file"));
            };
            let (w, h) = (number(w, "The width")?, number(h, "The height")?);
            let part = match o.as_ref().map(|o| o.raw_get::<Value>("part")).transpose()? {
                Some(Value::Table(t)) => Some(Rect::new(number(t.raw_get(1)?, "part")?, number(t.raw_get(2)?, "part")?, number(t.raw_get(3)?, "part")?, number(t.raw_get(4)?, "part")?)),
                _ => None,
            };
            let mut p = pen.borrow_mut();
            let (x, y) = p.at(number(x, "x")?, number(y, "y")?);
            if w <= 0.0 || h <= 0.0 {
                return Ok(());
            }
            let cost = p.spread(w, h) * 2.0;
            p.put(Mark::Picture { source, r: Rect::new(x, y, w, h), round: named(o.as_ref(), "round")?.unwrap_or(0.0).max(0.0), alpha: named(o.as_ref(), "alpha")?.unwrap_or(1.0).clamp(0.0, 1.0), part }, cost)
        })?)?;
        let pen = self.pen.clone();
        c.set("shadow", lua.create_function(move |lua, (_, x, y, w, h, o): (Table, f64, f64, f64, f64, Value)| {
            let o = options(lua, o)?;
            let mut p = pen.borrow_mut();
            let (x, y) = p.at(number(x, "x")?, number(y, "y")?);
            let (w, h) = (number(w, "The width")?, number(h, "The height")?);
            if w <= 0.0 || h <= 0.0 {
                return Ok(());
            }
            let blur = named(o.as_ref(), "blur")?.unwrap_or(16.0).clamp(1.0, 60.0);
            let cost = p.spread(w + blur * 2.0, h + blur * 2.0) * 3.0;
            p.put(Mark::Shadow { r: Rect::new(x, y, w, h), round: named(o.as_ref(), "round")?.unwrap_or(0.0).max(0.0), blur, down: named(o.as_ref(), "down")?.unwrap_or(0.0), ink: paint(o.as_ref(), "black 0.5")? }, cost)
        })?)?;
        let pen = self.pen.clone();
        c.set("turn", lua.create_function(move |_, (_, by, x, y, job): (Table, f64, f64, f64, Function)| {
            {
                let mut p = pen.borrow_mut();
                if p.turns.len() >= 16 {
                    return wrong("There are too many turns inside each other");
                }
                p.turns.push(((number(by, "The turn")? % 1.0) * TAU, number(x, "x")?, number(y, "y")?));
            }
            let done = job.call::<()>(());
            pen.borrow_mut().turns.pop();
            done
        })?)?;
        let pen = self.pen.clone();
        c.set("clip", lua.create_function(move |_, (_, x, y, w, h, job): (Table, f64, f64, f64, f64, Function)| {
            let r = Rect::new(number(x, "x")?, number(y, "y")?, number(w, "The width")?.max(0.0), number(h, "The height")?.max(0.0));
            pen.borrow_mut().put(Mark::Clip(r), 0.0)?;
            let done = job.call::<()>(());
            pen.borrow_mut().put(Mark::Back, 0.0)?;
            done
        })?)?;
        let pen = self.pen.clone();
        c.set("fade", lua.create_function(move |_, (_, by, job): (Table, f64, Function)| {
            pen.borrow_mut().put(Mark::Fade(number(by, "The fade")?.clamp(0.0, 1.0)), 0.0)?;
            let done = job.call::<()>(());
            pen.borrow_mut().put(Mark::Back, 0.0)?;
            done
        })?)
    }

    fn hurry(&self) {
        self.until.set(Instant::now() + TO_ANSWER);
    }

    pub fn draw(&self) -> std::result::Result<Vec<Mark>, String> {
        {
            let mut p = self.pen.borrow_mut();
            p.marks.clear();
            p.turns.clear();
            (p.cost, p.open) = (0.0, true);
        }
        self.hurry();
        let done = self.lua.globals().get::<Function>("draw").and_then(|f| f.call::<()>(self.brush.clone()));
        let mut p = self.pen.borrow_mut();
        p.open = false;
        done.map(|_| std::mem::take(&mut p.marks)).map_err(|e| tell(&e))
    }

    pub fn call(&self, name: &str, args: &[f32], hands: bool) -> std::result::Result<bool, String> {
        let Ok(Value::Function(f)) = self.lua.globals().get::<Value>(name) else { return Ok(false) };
        self.run(&f, args.iter().map(|v| Value::Number(*v as f64)).collect(), hands).map(|_| true)
    }

    fn run(&self, f: &Function, args: MultiValue, hands: bool) -> std::result::Result<(), String> {
        self.hurry();
        self.hands.set(hands);
        let done = f.call::<()>(args);
        self.hands.set(false);
        done.map_err(|e| tell(&e))
    }

    pub fn point(&self, x: f32, y: f32, inside: bool) {
        let set = || -> Answer<()> {
            let t = self.lua.create_table()?;
            t.raw_set("x", x)?;
            t.raw_set("y", y)?;
            t.raw_set("inside", inside)?;
            self.lua.globals().set("mouse", t)
        };
        if self.info.uses.iter().any(|u| u == "mouse") {
            let _ = set();
        }
    }

    pub fn answer(&self, number: u32, found: std::result::Result<Vec<u8>, String>) -> std::result::Result<(), String> {
        let Some(job) = self.waiting.borrow_mut().remove(&number) else { return Ok(()) };
        let args = match found {
            Ok(body) => self.lua.create_string(&body).map(|s| MultiValue::from_vec(vec![Value::String(s)])),
            Err(e) => self.lua.create_string(&e).map(|s| MultiValue::from_vec(vec![Value::Nil, Value::String(s)])),
        };
        self.run(&job, args.map_err(|e| tell(&e))?, false)
    }

    pub fn ring(&self, now: Instant) -> std::result::Result<bool, String> {
        let due: Vec<Function> = self
            .timers
            .borrow_mut()
            .iter_mut()
            .filter(|t| t.next <= now)
            .map(|t| {
                t.next = now + t.every;
                t.job.clone()
            })
            .collect();
        for f in &due {
            self.run(f, MultiValue::new(), false)?;
        }
        Ok(!due.is_empty())
    }

    pub fn next(&self) -> Option<Instant> {
        self.timers.borrow().iter().map(|t| t.next).min()
    }

    pub fn deeds(&self) -> Vec<Deed> {
        self.deeds.take()
    }

    pub fn said(&self) -> Vec<String> {
        self.said.borrow().clone()
    }

    pub fn web(&self) -> Vec<Web> {
        self.web.take()
    }

    pub fn keep(&self) {
        self.kept.borrow_mut().save();
    }
}

fn corners(x: f32, y: f32, w: f32, h: f32, round: f32) -> Vec<(f32, f32)> {
    let q = round.min(w / 2.0).min(h / 2.0);
    if q < 0.2 {
        return vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
    }
    let steps = (q.sqrt() * 2.0).ceil().clamp(3.0, 24.0) as usize;
    [(x + q, y + q, 0.5), (x + w - q, y + q, 0.75), (x + w - q, y + h - q, 0.0), (x + q, y + h - q, 0.25)]
        .iter()
        .flat_map(|(cx, cy, from)| {
            (0..=steps).map(move |i| {
                let a = (from + 0.25 * i as f32 / steps as f32) * TAU;
                (cx + q * a.cos(), cy + q * a.sin())
            })
        })
        .collect()
}

impl Kept {
    fn open(file: Option<PathBuf>) -> Self {
        let list = file.as_ref().and_then(|f| std::fs::read(f).ok()).filter(|b| b.len() < 1 << 20).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Self { file, list, changed: false }
    }

    fn save(&mut self) {
        if !std::mem::take(&mut self.changed) {
            return;
        }
        if let Some(f) = &self.file {
            let done = f.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(f, serde_json::to_vec(&self.list).unwrap_or_default()));
            if let Err(e) = done {
                crate::store::log("widget", e);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn try_out(code: &str) -> std::result::Result<Vec<Mark>, String> {
        Engine::new(code, None, None, &Data::sample()).and_then(|e| e.draw())
    }

    #[test]
    fn code_can_draw() {
        let got = try_out("widget { width = 100, height = 50 }\nfunction draw(c)\n c:rect(0, 0, c.w, c.h, \"accent\")\n c:text(now().hour, 10, 10)\nend").unwrap();
        assert_eq!(got.len(), 2);
    }

    #[test]
    fn websites_are_named_once_and_before_it_runs() {
        let start = |code: &str| Engine::new(code, None, None, &Data::sample());
        let late = "widget { }\nfunction draw(c)\n widget { sites = { \"a.example.com\" } }\nend";
        let e = start(late).ok().unwrap();
        assert!(e.info.sites.is_empty() && e.draw().unwrap_err().contains("once"));
        let hidden = "function draw(c)\n pcall(widget, { sites = { \"a.example.com\" } })\n http.get(\"https://a.example.com/\", print)\nend";
        let e = start(hidden).ok().unwrap();
        assert!(e.draw().unwrap_err().contains("sites") && e.web().is_empty());
        let twice = "widget { sites = { \"a.example.com\" } }\npcall(widget, { })\nfunction draw(c) end";
        assert_eq!(start(twice).ok().unwrap().info.sites, ["a.example.com"]);
        let mut m = crate::model::Module::new("script");
        m.set("code", twice);
        let one = |site: &str| Info { sites: vec![site.into()], ..Default::default() };
        let (a, b) = (super::super::passes(&m, &one("a.example.com")), super::super::passes(&m, &one("b.example.com")));
        assert!(a.len() == 2 && a[0] == b[0] && a[1] != b[1]);
        assert_eq!(super::super::passes(&m, &Info::default()), a[..1]);
    }

    #[test]
    fn code_reads_the_graphics_card() {
        let d = Data { gpu: (0.5, 61.0), ..Data::sample() };
        let seen = |code: &str| Engine::new(code, None, None, &d).and_then(|e| e.draw()).map(|m| m.len());
        assert_eq!(seen("widget{uses={'gpu'}} function draw(c) if gpu.load == 0.5 and gpu.heat == 61 then c:rect(0,0,9,9) end end"), Ok(1));
        assert!(seen("function draw(c) c:text(gpu.load,0,0) end").unwrap_err().contains("uses"));
    }

    #[test]
    fn every_example_draws() {
        for (name, code) in crate::script::STARTS {
            let got = try_out(code).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(!got.is_empty(), "{name}");
        }
    }

    #[test]
    fn mistakes_name_the_line() {
        assert!(try_out("function draw(c)\n c:rect(1)\nend").unwrap_err().starts_with("Line 2"));
        assert!(try_out("function draw(c").unwrap_err().starts_with("Line 1"));
        assert!(try_out("function draw(c)\n return music.title\nend").unwrap_err().contains("uses"));
        assert!(try_out("local a = 1").unwrap_err().contains("draw"));
    }

    #[test]
    fn code_stays_in_its_box() {
        for bad in ["os.execute('x')", "io.open('x')", "require('x')", "loadstring('x')()", "debug.getinfo(1)", "getfenv()"] {
            assert!(try_out(&format!("{bad}\nfunction draw() end")).is_err(), "{bad}");
        }
        assert!(try_out("function draw() while true do end end").unwrap_err().contains("slow"));
        assert!(try_out("function draw(c) while true do c:rect(0,0,9,9) end end").unwrap_err().contains("too much"));
        assert!(try_out("function draw(c) c:picture('..\\\\a.png',0,0,9,9) end").is_err());
        assert!(try_out("widget{sites={'a.com'}} function draw() open('https://a.com/') end").unwrap_err().contains("click"));
        assert!(try_out("widget{uses={'music'}} function draw() music.next() end").unwrap_err().contains("click"));
    }

    #[test]
    fn only_real_websites() {
        for good in ["api.example.com", "a.io", "xn--bcher-kva.example"] {
            assert!(site(good), "{good}");
        }
        for bad in ["localhost", "192.168.0.1", "router.local", "a", "a..b", "a.com:80", "me@a.com", "1.1"] {
            assert!(!site(bad), "{bad}");
        }
        assert_eq!(split("https://A.com?x=1#y"), Some(("a.com".into(), "/?x=1".into())));
        for bad in ["http://a.com", "https://u@a.com/", "https://a.com:81/", "https://a.com/a b", "https://a.com\\@b.com/"] {
            assert!(split(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn pictures_are_found_in_code() {
        assert_eq!(pictures_in("c:picture(\"cat.png\", 1)\nc:picture('dog.jpg')\nlocal x = \"..\\\\a.png\""), ["cat.png", "dog.jpg"]);
    }
}
