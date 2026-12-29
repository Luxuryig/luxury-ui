use super::safety::{self, Paper};
use super::{desktops, from_wide, registry};
use crate::gfx::Image;
use crate::store;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PWSTR, Result};

unsafe fn take(p: PWSTR) -> String {
    unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}

pub fn can_change() -> bool {
    let key = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Wallpapers";
    !matches!(registry::get_u32(registry::USER, key, "BackgroundType"), Some(2 | 3))
}

fn transcoded() -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var_os("APPDATA")?).join(r"Microsoft\Windows\Themes\TranscodedWallpaper");
    p.is_file().then_some(p)
}

pub fn current() -> Option<PathBuf> {
    let mut buf = [0u16; 1024];
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETDESKWALLPAPER, 1024, Some(buf.as_mut_ptr() as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
    Some(PathBuf::from(from_wide(&buf))).filter(|p| p.is_file()).or_else(transcoded)
}

pub fn shown() -> Option<PathBuf> {
    if plain_colour() {
        return None;
    }
    let first = || -> Result<String> {
        let api = api()?;
        let id = monitors(&api)?.into_iter().next().ok_or_else(windows::core::Error::empty)?;
        unsafe { api.GetWallpaper(&id).map(|p| take(p)) }
    };
    first().ok().map(PathBuf::from).filter(|p| p.is_file()).or_else(current)
}

pub fn others(first: Option<&Path>) -> Vec<((i32, i32), PathBuf)> {
    let find = || -> Result<Vec<_>> {
        let api = api()?;
        let mut list = Vec::new();
        for id in monitors(&api)? {
            let (Ok(r), Ok(p)) = (unsafe { api.GetMonitorRECT(&id) }, unsafe { api.GetWallpaper(&id).map(|p| take(p)) }) else { continue };
            let file = PathBuf::from(p);
            if file.is_file() && Some(file.as_path()) != first {
                list.push(((r.left, r.top), file));
            }
        }
        Ok(list)
    };
    find().unwrap_or_default()
}

fn api() -> Result<IDesktopWallpaper> {
    unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) }
}

fn monitors(api: &IDesktopWallpaper) -> Result<Vec<HSTRING>> {
    unsafe {
        let n = api.GetMonitorDevicePathCount()?;
        Ok((0..n).filter_map(|i| Some(HSTRING::from(take(api.GetMonitorDevicePathAt(i).ok()?)))).filter(|s| !s.is_empty()).collect())
    }
}

struct Desk {
    id: String,
    first: bool,
    all: Vec<String>,
}

impl Desk {
    fn now() -> Self {
        let (all, id) = desktops::names();
        Self { first: all.first().is_none_or(|f| *f == id), id, all }
    }

    fn holds(&self, key: &str) -> bool {
        match key.split_once('|') {
            Some((_, d)) => d == self.id,
            None => self.first,
        }
    }

    fn gone(&self, key: &str) -> bool {
        key.split_once('|').is_some_and(|(_, d)| !self.all.is_empty() && !self.all.iter().any(|a| a == d))
    }

    fn spot(&self, screen: &str) -> String {
        format!("{screen}|{}", self.id)
    }

    fn key(&self, screen: &str, map: &BTreeMap<String, Paper>) -> String {
        if self.id.is_empty() || (self.first && map.contains_key(screen)) { screen.into() } else { format!("{screen}|{}", self.id) }
    }
}

fn screen_of(key: &str) -> &str {
    key.split_once('|').map_or(key, |k| k.0)
}

pub fn apply(file: &Path, fresh: bool, seen: &Seen, still: &dyn Fn() -> bool) -> Result<bool> {
    let held = safety::lock();
    if !still() {
        return Ok(false);
    }
    if !can_change() {
        store::log("wallpaper", "left alone: Windows is using a slideshow or Spotlight");
        return Ok(false);
    }
    let api = api()?;
    let Some(mut o) = safety::load() else { return Ok(false) };
    let map = o.wallpapers.get_or_insert_default();
    let desk = Desk::now();
    let known = map.values().find(|p| original(p).is_some()).cloned();
    let next = file.to_string_lossy().into_owned();
    let mut screens = Vec::new();
    for id in monitors(&api)? {
        let screen = id.to_string();
        let spot = desk.spot(&screen);
        if listed(&seen.picked, &spot) {
            continue;
        }
        let key = desk.key(&screen, map);
        let Ok(path) = (unsafe { api.GetWallpaper(&id).map(|p| take(p)) }) else { continue };
        let ours = is_ours(&path, map.values().flat_map(|p| &p.ours));
        let had = map.contains_key(&key);
        let elsewhere = map.keys().chain(&seen.picked).chain(&seen.painted).any(|k| screen_of(k) == screen);
        let visiting = !had && elsewhere && !listed(&seen.painted, &spot);
        if visiting && !ours && !fresh {
            continue;
        }
        let was_set = map.get(&key).is_some_and(|p| p.set);
        if map.get(&key).is_none_or(|p| chosen_since(&path, p)) {
            let paper = if ours { known.clone().unwrap_or_default() } else { Paper { copy: keep_copy(&path, &key), path: path.clone(), ..Default::default() } };
            map.insert(key.clone(), paper);
        }
        let Some(p) = map.get_mut(&key) else { continue };
        if was_set && !ours && !fresh && !kept_by_windows(&path) {
            p.ours.clear();
            p.set = true;
            continue;
        }
        p.ours.retain(|o| *o != next && path.eq_ignore_ascii_case(o));
        p.ours.push(next.clone());
        screens.push((id, path, key));
    }
    if !held.sure() || !safety::write(&held, &o) {
        return Ok(false);
    }
    let target = HSTRING::from(file);
    let mut noted = true;
    for (id, path, key) in &screens {
        if !still() {
            break;
        }
        if (Path::new(path) != file || plain_colour()) && !hang(&api, id, &target) {
            continue;
        }
        if let Some(p) = o.wallpapers.as_mut().and_then(|m| m.get_mut(key)).filter(|p| !p.set) {
            p.set = true;
            noted = false;
        }
    }
    if !noted {
        safety::write(&held, &o);
    }
    Ok(!screens.is_empty())
}

fn hang(api: &IDesktopWallpaper, id: &HSTRING, target: &HSTRING) -> bool {
    let mut taken = false;
    for turn in 0..4 {
        if turn > 0 {
            std::thread::sleep(std::time::Duration::from_millis(350));
        }
        if plain_colour() {
            let _ = unsafe { api.Enable(true) };
        }
        match unsafe { api.SetWallpaper(id, target) } {
            Err(e) if turn == 3 => store::log("wallpaper", e),
            Err(_) => continue,
            Ok(()) => taken = true,
        }
        let now = unsafe { api.GetWallpaper(id).map(|p| take(p)) }.unwrap_or_default();
        if now.eq_ignore_ascii_case(&target.to_string()) {
            let shown = (0..5).any(|i| {
                std::thread::sleep(std::time::Duration::from_millis(if i == 0 { 0 } else { 120 }));
                !plain_colour()
            });
            if shown {
                return true;
            }
        }
    }
    store::log("wallpaper", format!("Windows shows something else than {target}"));
    taken
}

pub fn none_of_your_own() -> bool {
    match safety::read().wallpapers.filter(|w| !w.is_empty()) {
        Some(w) => w.values().all(|p| p.path.is_empty() && original(p).is_none()),
        None => plain_colour(),
    }
}

pub fn worn_file() -> PathBuf {
    store::root().join("worn.json")
}

fn picked_file() -> PathBuf {
    store::root().join("picked")
}

#[derive(Clone, Default, PartialEq)]
pub struct Seen {
    pub picked: Vec<String>,
    pub painted: Vec<String>,
}

impl Seen {
    pub fn load() -> Self {
        let text = std::fs::read_to_string(picked_file()).unwrap_or_default();
        let (painted, picked): (Vec<_>, Vec<_>) = text.lines().partition(|l| l.starts_with('+'));
        Self { picked: picked.into_iter().map(String::from).collect(), painted: painted.into_iter().map(|l| l[1..].into()).collect() }
    }

    fn save(&self) {
        let lines: Vec<String> = self.picked.iter().cloned().chain(self.painted.iter().map(|p| format!("+{p}"))).collect();
        let _ = std::fs::write(picked_file(), lines.join("\n"));
    }

    fn note(list: &mut Vec<String>, spot: String) {
        if !list.contains(&spot) {
            list.push(spot);
        }
    }
}

fn listed(list: &[String], spot: &str) -> bool {
    list.iter().any(|l| l == spot || (l.ends_with('|') && screen_of(l) == screen_of(spot)))
}

pub fn forget_picked() {
    let _ = std::fs::remove_file(picked_file());
}

fn kept_by_windows(path: &str) -> bool {
    let low = path.to_lowercase();
    [r"\themes\transcoded", r"\themes\cachedfiles"].iter().any(|k| low.contains(k))
}

fn is_ours<'a>(path: &str, mut set: impl Iterator<Item = &'a String>) -> bool {
    Path::new(path).starts_with(store::assets_dir()) || set.any(|o| o.eq_ignore_ascii_case(path))
}

fn chosen_since(path: &str, p: &Paper) -> bool {
    let known = [&p.path, &p.copy].iter().any(|k| k.eq_ignore_ascii_case(path));
    !kept_by_windows(path) && !known && !is_ours(path, p.ours.iter()) && (!path.is_empty() || plain_colour())
}

pub fn fills() -> bool {
    registry::get_str(registry::USER, r"Control Panel\Desktop", "WallpaperStyle").is_some_and(|s| s == "10")
}

pub fn backdrop() -> Image {
    let set = registry::get_str(registry::USER, r"Control Panel\Colors", "Background").unwrap_or_default();
    let part: Vec<u8> = set.split(' ').filter_map(|n| n.parse().ok()).collect();
    let (r, g, b) = if let [r, g, b] = part[..] { (r, g, b) } else { (0, 0, 0) };
    Image { w: 16, h: 9, data: [b, g, r, 255].repeat(16 * 9) }
}

fn plain_colour() -> bool {
    registry::get_str(registry::USER, r"Control Panel\Desktop", "WallPaper").is_some_and(|w| w.is_empty())
}

fn original(p: &Paper) -> Option<&str> {
    let shared = p.path.to_lowercase().contains(r"\microsoft\windows\themes\");
    let order = if shared { [&p.copy, &p.path] } else { [&p.path, &p.copy] };
    order.into_iter().map(String::as_str).find(|f| Path::new(f).is_file())
}

fn keep_copy(path: &str, id: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    let Some(source) = Some(PathBuf::from(path)).filter(|p| p.is_file()).or_else(transcoded) else { return String::new() };
    let ext = Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("jpg");
    let copy = store::backup_dir().join(format!("wallpaper-{:016x}.{ext}", crate::view::key_of(id)));
    let done = std::fs::create_dir_all(store::backup_dir()).and_then(|_| std::fs::copy(source, &copy));
    if done.is_ok() { copy.to_string_lossy().into_owned() } else { String::new() }
}

pub fn restore(originals: &BTreeMap<String, Paper>) -> BTreeMap<String, Paper> {
    let (api, here) = match api().and_then(|a| monitors(&a).map(|m| (a, m))) {
        Ok(v) => v,
        Err(e) => {
            store::log("wallpaper", e);
            return originals.clone();
        }
    };
    let desk = Desk::now();
    let mut left = originals.clone();
    let shown = |name: &HSTRING| unsafe { api.GetWallpaper(name).map(|w| take(w)) };
    let mut now = Vec::new();
    let mut seen = Seen::load();
    let known = seen.clone();
    for (key, p) in left.clone() {
        let name = HSTRING::from(screen_of(&key));
        if !here.contains(&name) || !desk.holds(&key) {
            continue;
        }
        let there = shown(&name);
        let chosen = there.as_ref().is_ok_and(|w| chosen_since(w, &p));
        let again = p.set && there.is_ok_and(|w| !kept_by_windows(&w) && !is_ours(&w, p.ours.iter()) && (!w.is_empty() || plain_colour()));
        let spot = desk.spot(screen_of(&key));
        Seen::note(if chosen || again || p.ours.is_empty() { &mut seen.picked } else { &mut seen.painted }, spot);
        if chosen {
            left.remove(&key);
        } else {
            now.push((key, name, p));
        }
    }
    for name in &here {
        let screen = name.to_string();
        let mine = |k: &String| screen_of(k) == screen;
        if originals.keys().any(|k| mine(k) && desk.holds(k)) || !shown(name).is_ok_and(|w| is_ours(&w, originals.values().flat_map(|p| &p.ours))) {
            continue;
        }
        let usable = |(_, p): &(&String, &Paper)| original(p).is_some();
        let donor = originals.iter().filter(|(k, _)| mine(k)).find(usable).or_else(|| originals.iter().find(usable));
        Seen::note(&mut seen.painted, desk.spot(&screen));
        now.push((String::new(), name.clone(), donor.map(|d| d.1.clone()).unwrap_or_default()));
    }
    if seen != known {
        seen.save();
    }
    let spare = now.iter().find_map(|(_, _, p)| original(p)).map(String::from);
    let Some(spare) = spare else {
        if here.is_empty() {
            return left;
        }
        let mut empty = [0u16; 1];
        let others: Vec<_> = here.iter().filter(|h| !now.iter().any(|n| n.1 == **h)).filter_map(|h| Some((h, shown(h).ok().filter(|w| !w.is_empty())?))).collect();
        if now.is_empty() || unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(empty.as_mut_ptr() as _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) }.is_ok() {
            if !now.is_empty() {
                for (name, file) in others {
                    if let Err(e) = unsafe { api.SetWallpaper(name, &HSTRING::from(file)) } {
                        store::log("wallpaper", e);
                    }
                }
            }
            now.iter().for_each(|(key, _, _)| _ = left.remove(key));
            left.retain(|k, _| !desk.gone(k));
        }
        return left;
    };
    let mut failed = false;
    for (key, name, p) in &now {
        let file = HSTRING::from(original(p).unwrap_or(&spare));
        if unsafe { api.SetWallpaper(name, &file) }.inspect_err(|e| store::log("wallpaper", e)).is_ok() {
            left.remove(key);
        } else {
            failed = true;
        }
    }
    if !failed {
        left.retain(|k, _| !desk.gone(k));
    }
    left
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spot_without_a_desktop_counts_for_all() {
        let list = vec!["one|a".to_string(), "two|".to_string()];
        assert!(listed(&list, "one|a") && listed(&list, "two|b"));
        assert!(!listed(&list, "one|b") && !listed(&list, "three|a"));
    }

    #[test]
    fn a_newer_wallpaper_is_kept() {
        let p = Paper { ours: vec![r"C:\Art\one.jpg".into()], ..Default::default() };
        assert!(chosen_since(r"C:\Art\two.jpg", &p));
        assert!(!chosen_since(r"c:\art\ONE.jpg", &p));
        assert!(!chosen_since("", &p));
    }

    #[test]
    fn each_desktop_has_its_own_entry() {
        let mut map = BTreeMap::new();
        let first = Desk { id: "a".into(), first: true, all: vec!["a".into(), "b".into()] };
        let second = Desk { id: "b".into(), first: false, all: first.all.clone() };
        assert_eq!(first.key("screen", &map), "screen|a");
        map.insert("screen".into(), Paper::default());
        assert_eq!((first.key("screen", &map), second.key("screen", &map)), ("screen".into(), "screen|b".into()));
        assert!(first.holds("screen") && !second.holds("screen") && second.holds("screen|b"));
        assert!(second.gone("screen|c") && !second.gone("screen"));
    }
}
