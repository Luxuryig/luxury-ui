use crate::catalog::{self, Input};
use crate::model::*;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub fn root() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("LuxuryUI"))
}
pub fn profiles_dir() -> PathBuf {
    root().join("profiles")
}
pub fn assets_dir() -> PathBuf {
    root().join("assets")
}
pub fn icons_dir() -> PathBuf {
    root().join("icons")
}
pub fn backup_dir() -> PathBuf {
    root().join("backup")
}
pub fn journal_file() -> PathBuf {
    root().join("restore.json")
}

pub fn log(area: &str, message: impl std::fmt::Display) {
    if cfg!(test) {
        return;
    }
    let path = root().join("log.txt");
    let _ = fs::create_dir_all(root());
    if fs::metadata(&path).is_ok_and(|m| m.len() > 512 * 1024) {
        let _ = fs::rename(&path, root().join("log.old.txt"));
    }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = f.write_all(format!("{} [{area}] {message}\n", crate::win::clock::stamp()).as_bytes());
    }
}

fn backup_of(path: &Path) -> PathBuf {
    path.with_extension("json.bak")
}

pub fn write_json<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut f = fs::File::create(&tmp)?;
    f.write_all(serde_json::to_string_pretty(value)?.as_bytes())?;
    f.sync_all()?;
    drop(f);
    if path.exists() {
        let _ = fs::copy(path, backup_of(path));
    }
    fs::rename(&tmp, path)
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    [path.to_path_buf(), backup_of(path)].iter().find_map(|p| {
        let text = fs::read_to_string(p).ok()?;
        match serde_json::from_str(&text) {
            Ok(v) => Some(v),
            Err(e) => {
                log("store", format!("{}: {e}", p.display()));
                None
            }
        }
    })
}

pub fn remove_json(path: &Path) -> bool {
    let _ = fs::remove_file(backup_of(path));
    fs::remove_file(path).is_ok() || !path.exists()
}

pub fn load_state() -> State {
    read_json(&root().join("state.json")).unwrap_or_default()
}
pub fn save_state(s: &State) -> std::io::Result<()> {
    write_json(&root().join("state.json"), s)
}

pub type Stamps = [Option<std::time::SystemTime>; 2];

pub fn stamps(id: &str) -> Stamps {
    [root().join("state.json"), file_of(id)].map(|p| fs::metadata(p).and_then(|m| m.modified()).ok())
}

fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 40 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}
fn file_of(id: &str) -> PathBuf {
    profiles_dir().join(format!("{id}.json"))
}

pub const MOST_SHORTCUTS: usize = 12;
pub const MOST_WORDS: usize = 40;
pub const MOST_SURFACES: usize = 40;

pub fn load_profiles() -> Vec<Profile> {
    let mut list: Vec<Profile> = fs::read_dir(profiles_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| {
            let mut p: Profile = read_json(&e.path())?;
            p.id = e.path().file_stem()?.to_str()?.to_string();
            if !safe_id(&p.id) {
                p.id = new_id();
                fs::rename(e.path(), file_of(&p.id)).ok()?;
            }
            normalize(&mut p).ok()?;
            Some(p)
        })
        .collect();
    list.sort_by_key(|p| p.name.to_lowercase());
    list
}

pub fn load_profile(id: &str) -> Option<Profile> {
    if !safe_id(id) {
        return None;
    }
    let mut p: Profile = read_json(&file_of(id))?;
    p.id = id.into();
    normalize(&mut p).ok()?;
    Some(p)
}

pub fn save_profile(p: &Profile) -> std::io::Result<()> {
    if !safe_id(&p.id) {
        return Err(std::io::Error::other("bad profile id"));
    }
    write_json(&file_of(&p.id), p)
}

pub fn delete_profile(id: &str) {
    if safe_id(id) {
        remove_json(&file_of(id));
    }
}

pub fn plain_picture(path: &Path) -> Option<PathBuf> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    if ["jpg", "jpeg", "png", "bmp"].contains(&ext.as_str()) {
        return Some(path.into());
    }
    let img = crate::gfx::Image::load(path, 3840)?;
    fs::create_dir_all(assets_dir()).ok()?;
    let name = path.file_stem()?.to_string_lossy().into_owned();
    let to = assets_dir().join(format!("{name} {:08x}.png", crate::view::key_of(&path.to_string_lossy()) as u32));
    img.save_png(&to).inspect_err(|e| log("picture", e)).ok()?;
    Some(to)
}

#[derive(Serialize, serde::Deserialize)]
struct Backup {
    luxury_backup: u32,
    setups: Vec<Profile>,
    #[serde(default)]
    scenes: Vec<Scene>,
    #[serde(default)]
    shortcuts: Vec<Shortcut>,
    #[serde(default)]
    words: Vec<Word>,
}

pub fn write_backup(file: &Path, setups: &[Profile], state: &State) -> std::io::Result<()> {
    let mut setups = setups.to_vec();
    setups.iter_mut().for_each(crate::script::pack_most);
    let b = Backup { luxury_backup: 1, setups, scenes: state.scenes.clone(), shortcuts: state.shortcuts.clone(), words: state.words.clone() };
    fs::write(file, serde_json::to_vec_pretty(&b)?)
}

fn elsewhere(path: &str) -> bool {
    let path = path.trim_start_matches(|c: char| c.is_whitespace() || c.is_control() || c == '"' || c == '\'');
    let known = ["http", "https", "webcal", "webcals", "mailto", "ms-settings", "steam"];
    let scheme = path.split_once(':').map(|p| p.0).filter(|s| s.len() > 1 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b)));
    path.starts_with(['\\', '/']) || scheme.is_some_and(|s| !known.iter().any(|k| s.eq_ignore_ascii_case(k)))
}

type Kept = (Vec<Profile>, Vec<Scene>, Vec<Shortcut>, Vec<Word>);

pub fn read_backup(file: &Path, mine: &[Profile]) -> Result<Kept, String> {
    if fs::metadata(file).map_err(|e| e.to_string())?.len() > 64 << 20 {
        return Err("This file is too big to be a backup".into());
    }
    let text = fs::read_to_string(file).map_err(|e| e.to_string())?;
    let b: Backup = serde_json::from_str(&text).map_err(|_| "This is not a Luxury UI backup".to_string())?;
    let mut back: Vec<Profile> = Vec::new();
    let packed = |p: &Profile| {
        let mut p = p.clone();
        crate::script::pack_most(&mut p);
        p
    };
    let mine: Vec<Profile> = mine.iter().map(packed).collect();
    for mut p in b.setups.into_iter().take(500) {
        normalize(&mut p)?;
        if mine.iter().any(|m| m.id == p.id && *m == p) {
            continue;
        }
        for m in p.surfaces.iter_mut().flat_map(|s| &mut s.modules) {
            for key in ["path", "target", "link", "second", "third"] {
                if elsewhere(m.str(key)) {
                    m.settings.remove(key);
                }
            }
        }
        [&mut p.wallpaper.image, &mut p.wallpaper.folder].into_iter().filter(|w| elsewhere(w)).for_each(String::clear);
        if !safe_id(&p.id) || mine.iter().chain(&back).any(|m| m.id == p.id) {
            p.id = new_id();
            p.name = format!("{} (backup)", p.name.chars().take(50).collect::<String>());
            let same = |a: &Profile| Profile { id: String::new(), ..a.clone() } == Profile { id: String::new(), ..p.clone() };
            if mine.iter().any(same) {
                continue;
            }
        }
        back.push(p);
    }
    Ok((back, b.scenes, b.shortcuts.into_iter().filter(|s| !elsewhere(&s.target)).collect(), b.words))
}

pub fn bring(state: &mut State, scenes: Vec<Scene>, shortcuts: Vec<Shortcut>, words: Vec<Word>) -> (usize, bool) {
    let mut n = 0;
    let own_scenes = !state.scenes.is_empty() && scenes.iter().any(|s| !state.scenes.contains(s));
    if state.scenes.is_empty() {
        n += scenes.len();
        state.scenes = scenes;
    }
    for s in shortcuts {
        let taken = |o: &Shortcut| o == &s || !s.keys.is_empty() && o.keys.eq_ignore_ascii_case(&s.keys);
        if state.shortcuts.len() < MOST_SHORTCUTS && !state.shortcuts.iter().any(taken) {
            state.shortcuts.push(s);
            n += 1;
        }
    }
    for w in words {
        if state.words.len() < MOST_WORDS && !state.words.iter().any(|o| o.word.eq_ignore_ascii_case(&w.word)) {
            state.words.push(w);
            n += 1;
        }
    }
    (n, own_scenes)
}

pub fn load_active() -> Profile {
    let mut state = load_state();
    let found = load_profile(&state.active).or_else(|| load_profiles().into_iter().next());
    let p = found.unwrap_or_else(|| {
        let mut p = crate::presets::velvet();
        p.id = new_id();
        if let Err(e) = save_profile(&p) {
            log("store", e);
        }
        p
    });
    if state.active != p.id {
        state.active = p.id.clone();
        let _ = save_state(&state);
    }
    p
}

pub fn is_color(s: &str) -> bool {
    matches!(s.len(), 7 | 9) && s.starts_with('#') && s.bytes().skip(1).all(|b| b.is_ascii_hexdigit())
}

fn color(v: &mut String, fallback: &str) {
    if !is_color(v) {
        *v = fallback.into();
    }
}
fn num(v: &mut f32, min: f32, max: f32) {
    *v = if v.is_finite() { v.clamp(min, max) } else { min };
}
fn opt_num(v: &mut Option<f32>, min: f32, max: f32) {
    if let Some(x) = v {
        num(x, min, max);
    }
}
fn short(v: &mut String, max: usize) {
    if v.chars().count() > max {
        *v = v.chars().take(max).collect();
    }
}

pub fn normalize(p: &mut Profile) -> Result<(), String> {
    if p.schema > SCHEMA {
        return Err("This setup was made with a newer version of Luxury UI.".into());
    }
    p.schema = SCHEMA;
    short(&mut p.name, 60);
    short(&mut p.author, 60);
    short(&mut p.tagline, 140);
    if p.name.trim().is_empty() {
        p.name = "Untitled".into();
    }

    let d = Theme::default();
    let t = &mut p.theme;
    color(&mut t.surface, &d.surface);
    let base = t.surface.clone();
    color(&mut t.surface_end, &base);
    color(&mut t.text, &d.text);
    color(&mut t.muted, &d.muted);
    color(&mut t.accent, &d.accent);
    let accent = t.accent.clone();
    color(&mut t.accent_end, &accent);
    color(&mut t.border, &d.border);
    num(&mut t.border_width, 0.0, 6.0);
    num(&mut t.radius, 0.0, 60.0);
    num(&mut t.opacity, 0.0, 1.0);
    num(&mut t.frost, 0.0, 1.0);
    num(&mut t.shadow, 0.0, 1.0);
    num(&mut t.font_size, 9.0, 28.0);
    num(&mut t.padding, 0.0, 40.0);
    num(&mut t.gap, 0.0, 40.0);
    num(&mut t.speed, 0.25, 3.0);
    num(&mut t.angle, 0.0, 360.0);
    short(&mut t.font, 80);
    short(&mut t.number_font, 80);
    if t.font.is_empty() {
        t.font = d.font.clone();
    }
    if t.number_font.is_empty() {
        t.number_font = d.number_font.clone();
    }

    p.surfaces.truncate(MOST_SURFACES);
    for s in &mut p.surfaces {
        if !safe_id(&s.id) {
            s.id = new_id();
        }
        short(&mut s.name, 60);
        short(&mut s.monitor, 60);
        num(&mut s.thickness, 20.0, 240.0);
        num(&mut s.edge_gap, 0.0, 200.0);
        num(&mut s.side_gap, 0.0, 2000.0);
        num(&mut s.width, 40.0, 4000.0);
        num(&mut s.height, 30.0, 3000.0);
        num(&mut s.offset_x, -8000.0, 8000.0);
        num(&mut s.offset_y, -8000.0, 8000.0);
        let y = &mut s.style;
        for c in [&mut y.surface, &mut y.surface_end, &mut y.text, &mut y.accent, &mut y.border] {
            if c.as_deref().is_some_and(|v| !is_color(v)) {
                *c = None;
            }
        }
        if let Some(f) = &mut y.font {
            short(f, 80);
        }
        opt_num(&mut y.border_width, 0.0, 6.0);
        opt_num(&mut y.radius, 0.0, 200.0);
        opt_num(&mut y.opacity, 0.0, 1.0);
        opt_num(&mut y.shadow, 0.0, 1.0);
        opt_num(&mut y.font_size, 9.0, 28.0);
        opt_num(&mut y.padding, 0.0, 60.0);
        opt_num(&mut y.gap, 0.0, 60.0);
        s.modules.retain(|m| catalog::find(&m.kind).is_some());
        s.modules.truncate(40);
        for m in &mut s.modules {
            if !safe_id(&m.id) {
                m.id = new_id();
            }
            let Some(def) = catalog::find(&m.kind) else { continue };
            m.settings.retain(|k, _| def.settings.iter().any(|s| s.key == k));
            for set in def.settings {
                let v = m.num(set.key);
                let Some(raw) = m.settings.get_mut(set.key) else { continue };
                match set.input {
                    Input::Slider { min, max, .. } => *raw = v.clamp(min, max).to_string(),
                    Input::Choice(o) if !o.contains(&raw.as_str()) => *raw = set.default.into(),
                    Input::Text => short(raw, if matches!(set.key, "target" | "link" | "second" | "third") { 2000 } else { 200 }),
                    Input::Lines => short(raw, 4000),
                    Input::Hidden => short(raw, crate::script::LONGEST as usize),
                    _ => short(raw, 4000),
                }
            }
        }
    }

    let w = Wallpaper::default();
    color(&mut p.wallpaper.a, &w.a);
    color(&mut p.wallpaper.b, &w.b);
    color(&mut p.wallpaper.c, &w.c);
    color(&mut p.system.active_border, &p.theme.accent);
    color(&mut p.system.inactive_border, "#3A2A31");
    num(&mut p.system.screen_corners, 0.0, 48.0);
    num(&mut p.system.dim, 0.0, 0.8);
    num(&mut p.wallpaper.minutes, 1.0, 1440.0);
    num(&mut p.wallpaper.dark, 0.0, 0.8);
    num(&mut p.wallpaper.soft, 0.0, 1.0);
    short(&mut p.system.tiling.skip, 1000);
    num(&mut p.system.tiling.gap, 0.0, 80.0);
    num(&mut p.system.tiling.ratio, 0.3, 0.8);
    num(&mut p.launcher.width, 420.0, 1200.0);
    p.launcher.columns = p.launcher.columns.clamp(3, 10);
    short(&mut p.launcher.hotkey, 40);
    Ok(())
}

#[derive(Clone, Copy, PartialEq)]
pub struct Parts {
    pub look: bool,
    pub layout: bool,
    pub wallpaper: bool,
    pub windows: bool,
}

pub fn take(into: &mut Profile, from: &Profile, parts: Parts) {
    if parts.look {
        into.theme = from.theme.clone();
        into.system.active_border = from.system.active_border.clone();
        into.system.inactive_border = from.system.inactive_border.clone();
        if !parts.layout {
            into.surfaces.iter_mut().for_each(|s| s.style.clear_colors());
        }
    }
    if parts.layout {
        let pins = pinned(into).filter(|p| !p.is_empty());
        into.surfaces = from.surfaces.clone();
        into.launcher = crate::model::Launcher { hotkey: into.launcher.hotkey.clone(), clips: into.launcher.clips, ..from.launcher.clone() };
        if let Some(pins) = pins
            && let Some(m) = into.surfaces.iter_mut().flat_map(|s| &mut s.modules).find(|m| m.kind == "apps")
        {
            m.set("pinned", pins);
        }
    }
    if parts.wallpaper {
        into.wallpaper = from.wallpaper.clone();
    }
    if parts.windows {
        into.system = from.system.clone();
    }
}

pub fn keep_pins(into: &mut Profile, from: &Profile) {
    let parts = |p: &Profile| p.surfaces.iter().flat_map(|s| s.modules.clone()).collect::<Vec<_>>();
    if let Some(old) = parts(from).iter().find(|m| m.kind == "weather" && !m.str("city").trim().is_empty()) {
        for m in into.surfaces.iter_mut().flat_map(|s| &mut s.modules).filter(|m| m.kind == "weather" && m.str("city").is_empty()) {
            m.set("city", old.str("city"));
            m.set("units", old.str("units"));
        }
    }
    let Some(pins) = pinned(from).filter(|p| !p.is_empty()) else { return };
    if pinned(into).is_some_and(|p| p.is_empty())
        && let Some(m) = into.surfaces.iter_mut().flat_map(|s| &mut s.modules).find(|m| m.kind == "apps")
    {
        m.set("pinned", pins);
    }
}

fn lines_up(a: &[Value], b: &[Value]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.get("id") == b.get("id"))
}

fn blend(base: &Value, mine: Value, theirs: Value) -> Value {
    if mine == *base {
        return theirs;
    }
    match (base, mine, theirs) {
        (Value::Object(b), Value::Object(mut m), Value::Object(t)) => {
            m.retain(|k, v| t.contains_key(k) || b.get(k) != Some(v));
            for (k, v) in t {
                match m.remove(&k) {
                    Some(own) => drop(m.insert(k.clone(), blend(b.get(&k).unwrap_or(&Value::Null), own, v))),
                    None if b.get(&k) != Some(&v) => drop(m.insert(k, v)),
                    None => {}
                }
            }
            Value::Object(m)
        }
        (Value::Array(b), Value::Array(m), Value::Array(t)) if lines_up(b, &m) && lines_up(b, &t) => {
            Value::Array(b.iter().zip(m).zip(t).map(|((b, m), t)| blend(b, m, t)).collect())
        }
        (Value::Array(b), Value::Array(m), Value::Array(t)) if m.iter().all(|v| v.get("id").is_some()) => {
            let same = |all: &[Value], one: &Value| all.iter().find(|v| v.get("id") == one.get("id")).cloned();
            Value::Array(m.into_iter().map(|m| match (same(b, &m), same(&t, &m)) {
                (Some(b), Some(t)) => blend(&b, m, t),
                _ => m,
            }).collect())
        }
        (_, mine, _) => mine,
    }
}

pub fn merge<T: Serialize + DeserializeOwned + Clone>(base: &T, mine: &T, theirs: &T) -> T {
    let value = |v: &T| serde_json::to_value(v).unwrap_or_default();
    serde_json::from_value(blend(&value(base), value(mine), value(theirs))).unwrap_or_else(|_| mine.clone())
}

pub fn carry(steps: &mut [Profile], from: &Profile, to: &Profile) {
    let value = |v: &Profile| serde_json::to_value(v).unwrap_or_default();
    let (from, to) = (value(from), value(to));
    for p in steps {
        if let Ok(new) = serde_json::from_value(blend(&from, value(p), to.clone())) {
            *p = new;
        }
    }
}

fn pinned(p: &Profile) -> Option<String> {
    let rows: Vec<&Module> = p.surfaces.iter().flat_map(|s| &s.modules).filter(|m| m.kind == "apps").collect();
    let mut all: Vec<String> = Vec::new();
    for id in rows.iter().flat_map(|m| m.list("pinned")) {
        if !all.contains(&id) {
            all.push(id);
        }
    }
    (!rows.is_empty()).then(|| all.join("|"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn long_calendar_links_stay_whole() {
        let link = format!("https://calendar.example/{}/basic.ics", "a".repeat(400));
        let mut m = Module::new("agenda");
        m.set("link", &link);
        let mut p = Profile { surfaces: vec![Surface { modules: vec![m], ..Default::default() }], ..Default::default() };
        normalize(&mut p).unwrap();
        assert_eq!(p.surfaces[0].modules[0].str("link"), link);
    }

    #[test]
    fn a_backup_never_writes_over_a_setup() {
        let file = std::env::temp_dir().join(format!("luxury-backup-test-{}.luxbackup", std::process::id()));
        let one = |id: &str, name: &str| {
            let mut p = Profile { id: id.into(), name: name.into(), ..Default::default() };
            normalize(&mut p).unwrap();
            p
        };
        let (a, b) = (one("a", "First"), one("b", "Second"));
        let b_again = b.clone();
        write_backup(&file, &[a.clone(), b.clone()], &State::default()).unwrap();
        let names = |mine: &[Profile]| read_backup(&file, mine).unwrap().0.into_iter().map(|p| (p.id == "a" || p.id == "b", p.name)).collect::<Vec<_>>();
        assert_eq!(names(&[]), [(true, "First".into()), (true, "Second".into())]);
        assert_eq!(names(&[a.clone(), b.clone()]), []);
        assert_eq!(names(&[one("a", "Changed"), b]), [(false, "First (backup)".into())]);
        let mut c = a.clone();
        let code = |path: &str| {
            let mut m = Module::new("script");
            m.set("path", path);
            m
        };
        c.surfaces.push(Surface { modules: vec![code(r"\\far\away.lua"), code(r"C:\near.lua")], ..Default::default() });
        let keys = |target: &str| Shortcut { target: target.into(), ..Default::default() };
        write_backup(&file, &[c], &State { shortcuts: vec![keys("//far/away.exe"), keys("File://far/away.exe"), keys("Chrome")], words: vec![Word { word: "addr".into(), text: "1 Main Street".into() }], ..Default::default() }).unwrap();
        let (back, _, shortcuts, words) = read_backup(&file, &[]).unwrap();
        let paths: Vec<&str> = back[0].surfaces.last().unwrap().modules.iter().map(|m| m.str("path")).collect();
        assert_eq!(paths, ["", r"C:\near.lua"]);
        let near = file.with_extension("lua");
        fs::write(&near, "return text('hi')").unwrap();
        let mut d = b_again.clone();
        d.surfaces.push(Surface { modules: vec![code(&near.to_string_lossy())], ..Default::default() });
        normalize(&mut d).unwrap();
        write_backup(&file, std::slice::from_ref(&d), &State::default()).unwrap();
        assert!(read_backup(&file, std::slice::from_ref(&d)).unwrap().0.is_empty());
        fs::remove_file(&near).unwrap();
        let kept = read_backup(&file, &[]).unwrap().0;
        assert_eq!(kept[0].surfaces.last().unwrap().modules[0].str("code"), "return text('hi')");
        assert_eq!(words[0].text, "1 Main Street");
        assert_eq!(shortcuts.iter().map(|s| s.target.as_str()).collect::<Vec<_>>(), ["Chrome"]);
        fs::write(&file, "{}").unwrap();
        assert!(read_backup(&file, &[]).is_err());
        let _ = fs::remove_file(&file);
    }

    #[test]
    fn other_places_are_seen() {
        for far in [r"\\host\a.ics", "//host/a", " \"//host/a\"", "'//host/a", "file:///c:/a", "FILE:x", "made-up:x"] {
            assert!(elsewhere(far), "{far}");
        }
        for near in ["", r"C:\a\b.exe", "\"C:/a b/c.ics\"", "https://a.com/x", "webcal://a.com/x", "a.com", "Notepad", "London", "ms-settings:display", "steam://rungameid/1"] {
            assert!(!elsewhere(near), "{near}");
        }
    }

    #[test]
    fn a_backup_adds_what_is_missing() {
        let word = |w: &str, t: &str| Word { word: w.into(), text: t.into() };
        let keys = |k: &str| Shortcut { keys: k.into(), ..Default::default() };
        let mut s = State { words: vec![word("mail", "mine")], shortcuts: vec![keys("Ctrl+1")], ..Default::default() };
        assert_eq!(bring(&mut s, vec![Scene::default()], vec![keys("ctrl+1"), keys("Ctrl+2")], vec![word("Mail", "other"), word("addr", "x")]), (3, false));
        assert_eq!((s.words[0].text.as_str(), s.words.len(), s.shortcuts.len(), s.scenes.len()), ("mine", 2, 2, 1));
        assert_eq!(bring(&mut s, Vec::new(), vec![keys("Ctrl+2")], vec![word("addr", "x")]), (0, false));
    }

    #[test]
    fn both_sides_keep_their_changes() {
        let base = json!({"look": 1, "parts": [{"id": "a", "items": "x"}, {"id": "b", "size": 4}]});
        let mine = json!({"look": 2, "parts": [{"id": "a", "items": "x"}, {"id": "b", "size": 9}]});
        let theirs = json!({"look": 1, "parts": [{"id": "a", "items": "x done"}, {"id": "b", "size": 4}]});
        assert_eq!(merge(&base, &mine, &theirs), json!({"look": 2, "parts": [{"id": "a", "items": "x done"}, {"id": "b", "size": 9}]}));
    }

    #[test]
    fn a_moved_part_is_not_mixed_up() {
        let base = json!([{"id": "a", "n": 1}, {"id": "b", "n": 2}]);
        let mine = json!([{"id": "b", "n": 2}, {"id": "a", "n": 1}]);
        let theirs = json!([{"id": "a", "n": 5}, {"id": "b", "n": 2}]);
        assert_eq!(merge(&base, &mine, &theirs), json!([{"id": "b", "n": 2}, {"id": "a", "n": 5}]));
        let more = json!([{"id": "c", "n": 7}, {"id": "a", "n": 1}, {"id": "b", "n": 2}]);
        assert_eq!(merge(&base, &more, &theirs), json!([{"id": "c", "n": 7}, {"id": "a", "n": 5}, {"id": "b", "n": 2}]));
        assert_eq!(merge(&base, &json!([{"id": "b", "n": 2}]), &theirs), json!([{"id": "b", "n": 2}]));
    }

    #[test]
    fn undo_keeps_what_the_desktop_wrote() {
        let mut note = Module::new("note");
        (note.id, note.settings) = ("n".into(), [("text".to_string(), "old".to_string())].into());
        let first = Profile { surfaces: vec![Surface { id: "s".into(), modules: vec![note], ..Default::default() }], ..Default::default() };
        let mut second = first.clone();
        second.theme.radius += 5.0;
        let mut now = second.clone();
        now.surfaces.push(Surface { id: "t".into(), ..Default::default() });
        let mut written = now.clone();
        written.surfaces[0].modules[0].set("text", "new");
        let mut steps = vec![first.clone(), second.clone()];
        carry(&mut steps, &now, &written);
        assert!(steps.iter().all(|p| p.surfaces.len() == 1 && p.surfaces[0].modules[0].str("text") == "new"));
        assert_eq!((steps[0].theme.radius, steps[1].theme.radius), (first.theme.radius, second.theme.radius));
    }

    #[test]
    fn removed_settings_stay_removed() {
        assert_eq!(merge(&json!({"a": 1, "b": 2}), &json!({"a": 1, "b": 2}), &json!({"b": 2})), json!({"b": 2}));
        assert_eq!(merge(&json!({"a": 1, "b": 2}), &json!({"b": 3}), &json!({"a": 1, "b": 2})), json!({"b": 3}));
    }

    #[test]
    #[ignore]
    fn an_older_folder_loses_nothing() {
        fn leaves(v: &serde_json::Value, at: String, out: &mut std::collections::BTreeMap<String, String>) {
            match v {
                serde_json::Value::Object(o) => o.iter().for_each(|(k, v)| leaves(v, format!("{at}/{k}"), out)),
                serde_json::Value::Array(a) => a.iter().enumerate().for_each(|(i, v)| leaves(v, format!("{at}/{i}"), out)),
                serde_json::Value::Number(n) => drop(out.insert(at, format!("{:.3}", n.as_f64().unwrap_or(0.0)))),
                v => drop(out.insert(at, v.to_string())),
            }
        }
        let folder = std::env::var("OLD_FOLDER").unwrap();
        let mut files = 0;
        for e in fs::read_dir(folder).unwrap().flatten() {
            let text = fs::read_to_string(e.path()).unwrap();
            let old: serde_json::Value = serde_json::from_str(&text).unwrap();
            let new = if e.file_name() == "state.json" {
                serde_json::to_value(serde_json::from_str::<State>(&text).unwrap()).unwrap()
            } else {
                let mut p: Profile = serde_json::from_str(&text).unwrap();
                normalize(&mut p).unwrap();
                serde_json::to_value(p).unwrap()
            };
            let (mut a, mut b) = Default::default();
            leaves(&old, String::new(), &mut a);
            leaves(&new, String::new(), &mut b);
            let lost: Vec<_> = a.iter().filter(|(k, v)| b.get(*k) != Some(v)).map(|(k, _)| k).collect();
            println!("{} values, {} changed: {:?}", a.len(), lost.len(), &lost[..lost.len().min(12)]);
            files += 1;
        }
        assert!(files > 0);
    }
}
