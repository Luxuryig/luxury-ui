use crate::gfx::Image;
use crate::model::*;
use crate::{privacy, store};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, value::RawValue};
use std::path::Path;

const PREFIX: &str = "LUXE1-";
const PIECE: &str = "LUXW1-";

pub enum Shared {
    Setup(Box<Profile>),
    Piece(Box<Surface>),
}
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

pub fn to_base64(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..=c.len() {
            out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

pub fn from_base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0);
    for b in text.bytes() {
        let v = ALPHABET.iter().position(|a| *a == b)? as u32;
        acc = acc << 6 | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

fn scrub(p: &mut Profile) {
    for s in &mut p.surfaces {
        if s.monitor != "all" {
            s.monitor = "primary".into();
        }
        for m in &mut s.modules {
            let private: &[&str] = match m.kind.as_str() {
                "weather" | "sun" => &["city"],
                "photo" | "folder" | "custom" | "script" => &["path"],
                "note" => &["text"],
                "todo" => &["items", "day"],
                "dates" => &["items"],
                "agenda" => &["link", "second"],
                "news" => &["link", "second", "third"],
                "rates" => &["amount", "mine"],
                "habits" => &["items", "done"],
                "greeting" | "user" => &["name"],
                "shortcut" => &["target", "label"],
                "countdown" => &["title", "date"],
                "apps" => &["pinned"],
                "group" => &["name", "apps"],
                _ => continue,
            };
            m.settings.retain(|k, _| !private.contains(&k.as_str()));
        }
    }
    p.system.tiling.skip.clear();
    p.launcher.clips = false;
    p.launcher.hotkey = Launcher::default().hotkey;
    p.system.hot_corners = Default::default();
    p.wallpaper.folder.clear();
    if p.wallpaper.mode == PaperMode::Folder {
        p.wallpaper = drawn(p);
    }
}

fn drawn(p: &Profile) -> Wallpaper {
    let t = &p.theme;
    Wallpaper { mode: PaperMode::Art, a: t.surface.clone(), b: t.accent.clone(), c: t.accent_end.clone(), ..p.wallpaper.clone() }
}

fn node<T: Serialize>(v: &T) -> Map<String, Value> {
    match serde_json::to_value(v) {
        Ok(Value::Object(m)) => m,
        _ => Map::new(),
    }
}

fn prune(o: &mut Map<String, Value>, base: &Map<String, Value>) {
    o.retain(|k, v| {
        let Some(d) = base.get(k) else { return true };
        if v == d {
            return false;
        }
        if k != "settings"
            && let (Value::Object(a), Value::Object(b)) = (v, d)
        {
            prune(a, b);
        }
        true
    });
}

pub fn whole(profile: &Profile) -> Result<Profile, String> {
    let mut p = profile.clone();
    crate::script::pack(&mut p)?;
    Ok(p)
}

pub fn whole_piece(s: &Surface) -> Result<Surface, String> {
    let p = whole(&Profile { surfaces: vec![s.clone()], ..Default::default() })?;
    Ok(p.surfaces.into_iter().next().unwrap_or_default())
}

pub fn checked(code: String) -> Result<String, String> {
    if code.len() < 60_000 { Ok(code) } else { Err("This is too long for a code. Use smaller pictures, or save the setup as a file.".into()) }
}

pub fn encode(profile: &Profile) -> String {
    let mut p = profile.clone();
    scrub(&mut p);
    if p.wallpaper.mode == PaperMode::Image {
        p.wallpaper = drawn(&p);
    }
    p.wallpaper.image.clear();
    p.id.clear();
    for s in &mut p.surfaces {
        s.id.clear();
        s.modules.iter_mut().for_each(|m| m.id.clear());
    }
    let mut root = node(&p);
    let (surface, module) = (node(&Surface::default()), node(&Module::default()));
    if let Some(Value::Array(list)) = root.get_mut("surfaces") {
        for s in list.iter_mut().filter_map(Value::as_object_mut) {
            if let Some(Value::Array(ms)) = s.get_mut("modules") {
                ms.iter_mut().filter_map(Value::as_object_mut).for_each(|m| prune(m, &module));
            }
            prune(s, &surface);
        }
    }
    prune(&mut root, &node(&Profile::default()));
    let packed = miniz_oxide::deflate::compress_to_vec(Value::Object(root).to_string().as_bytes(), 10);
    format!("{PREFIX}{}", to_base64(&packed))
}

fn unpack(data: &[u8], limit: usize) -> Result<Vec<u8>, String> {
    miniz_oxide::inflate::decompress_to_vec_with_limit(data, limit).map_err(|_| "The data is damaged or too large.".into())
}

fn accept(mut p: Profile) -> Result<Profile, String> {
    p.id = new_id();
    p.surfaces.iter_mut().for_each(|s| {
        s.id = new_id();
        s.modules.iter_mut().for_each(|m| m.id = new_id());
    });
    store::normalize(&mut p)?;
    if serde_json::to_vec(&p).map_or(0, |v| v.len()) > LARGEST_SETUP {
        return Err("That setup is too large to open.".into());
    }
    scrub(&mut p);
    p.wallpaper.image.clear();
    Ok(p)
}

pub fn looks_like_code(text: &str) -> bool {
    [PREFIX, PIECE].iter().any(|p| text.trim_start().starts_with(p))
}

pub fn encode_piece(s: &Surface) -> String {
    encode(&Profile { surfaces: vec![s.clone()], ..Default::default() }).replacen(PREFIX, PIECE, 1)
}

pub fn open(text: &str) -> Result<Shared, String> {
    let clean: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let Some(body) = clean.strip_prefix(PIECE) else {
        return decode(&clean).map(|p| Shared::Setup(Box::new(p)));
    };
    let p = decode(&format!("{PREFIX}{body}"))?;
    p.surfaces.into_iter().next().map(|s| Shared::Piece(Box::new(s))).ok_or_else(|| "There is no widget in that code.".into())
}

pub fn decode(text: &str) -> Result<Profile, String> {
    let clean: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let body = clean.strip_prefix(PREFIX).filter(|b| b.len() < 64_000).ok_or("That is not a Luxury UI code. Codes start with LUXE1- or LUXW1-.")?;
    let broken = || "The code is incomplete. Copy all of it and try again.".to_string();
    let raw = unpack(&from_base64(body).ok_or_else(broken)?, LARGEST_SETUP).map_err(|_| broken())?;
    let mut p = accept(serde_json::from_slice(&raw).map_err(|_| broken())?)?;
    if p.wallpaper.mode == PaperMode::Image {
        p.wallpaper.mode = PaperMode::Art;
    }
    Ok(p)
}

#[derive(Serialize)]
struct Bundle {
    profile: Profile,
    #[serde(skip_serializing_if = "Option::is_none")]
    image: Option<(String, String)>,
}

#[derive(Deserialize)]
struct Received {
    profile: Box<RawValue>,
    #[serde(default)]
    image: Option<(String, String)>,
}

const LARGEST_SETUP: usize = 512 * 1024;
const LARGEST_PICTURE: u64 = 150_000_000;

fn fits(picture: &[u8]) -> bool {
    Image::size_of(picture).is_some_and(|(w, h)| w as u64 * h as u64 <= LARGEST_PICTURE)
}

const IMAGE_TYPES: [&str; 4] = ["jpg", "jpeg", "png", "bmp"];

pub fn export(profile: &Profile, path: &Path) -> Result<(), String> {
    let mut p = whole(profile)?;
    scrub(&mut p);
    let mut image = None;
    if p.wallpaper.mode == PaperMode::Image {
        let source = std::path::PathBuf::from(&p.wallpaper.image);
        let ext = source.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if IMAGE_TYPES.contains(&ext.as_str()) {
            let bytes = std::fs::read(&source).map_err(|e| format!("Could not read the wallpaper: {e}"))?;
            if bytes.len() > 40 << 20 {
                return Err("The wallpaper is larger than 40 MB.".into());
            }
            if !fits(&bytes) {
                return Err("The wallpaper is damaged or has too many pixels to share. Make it smaller first.".into());
            }
            let way = Image::orientation_of(&bytes);
            let clean = privacy::strip(&bytes, way).ok_or("This kind of picture can't travel with a setup. Save it as JPG or PNG first.")?;
            image = Some((ext, to_base64(&clean)));
        }
    }
    p.wallpaper.image.clear();
    p.id.clear();
    let json = serde_json::to_vec(&Bundle { profile: p, image }).map_err(|e| e.to_string())?;
    std::fs::write(path, miniz_oxide::deflate::compress_to_vec(&json, 6)).map_err(|e| format!("Could not save the file: {e}"))
}

pub fn import(path: &Path) -> Result<Profile, String> {
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > 64 << 20 {
        return Err("That file is too large to be a setup.".into());
    }
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let stranger = |_| "That file is not a Luxury UI setup.";
    let bundle: Received = serde_json::from_slice(&unpack(&data, 64 << 20)?).map_err(stranger)?;
    if bundle.profile.get().len() > LARGEST_SETUP {
        return Err("That setup is too large to open.".into());
    }
    let mut p = accept(serde_json::from_str(bundle.profile.get()).map_err(stranger)?)?;
    if p.wallpaper.mode == PaperMode::Image {
        p.wallpaper.mode = PaperMode::Art;
        if let Some((ext, bytes)) = bundle.image.and_then(|(e, b)| Some((e, from_base64(&b)?)))
            && IMAGE_TYPES.contains(&ext.as_str())
        {
            if !fits(&bytes) {
                return Err("The wallpaper in that file is damaged or too large.".into());
            }
            let file = store::assets_dir().join(format!("{}.{ext}", p.id));
            std::fs::create_dir_all(store::assets_dir()).and_then(|_| std::fs::write(&file, bytes)).map_err(|e| e.to_string())?;
            p.wallpaper.mode = PaperMode::Image;
            p.wallpaper.image = file.to_string_lossy().into_owned();
        }
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_huge_setup_file_is_refused() {
        let json = format!("{{\"profile\":{{\"surfaces\":[{}{{}}]}}}}", "{},".repeat(400_000));
        let path = std::env::temp_dir().join(format!("{}.luxe", new_id()));
        std::fs::write(&path, miniz_oxide::deflate::compress_to_vec(json.as_bytes(), 6)).unwrap();
        let answer = import(&path);
        let _ = std::fs::remove_file(&path);
        assert!(answer.is_err_and(|e| e.contains("too large")));
    }

    fn sample() -> Profile {
        let mut p = Profile::default();
        let mut s = Surface::default();
        for (kind, key, value) in [("rates", "amount", "4210"), ("apps", "pinned", r"\\example\share\a.exe"), ("todo", "items", "Call the bank"), ("dates", "items", "3 May Mum"), ("agenda", "link", "https://example.com/private/basic.ics"), ("agenda", "second", r"C:\\Users\\someone\\work.ics"), ("news", "third", "https://example.com/private/feed"), ("habits", "done", "Call the bank\t20450"), ("shortcut", "target", r"C:\Users\sam"), ("folder", "path", r"D:\sam"), ("custom", "path", r"C:\Users\sam\a.txt"), ("countdown", "title", "Our wedding")] {
            let mut m = Module::new(kind);
            m.set(key, value);
            s.modules.push(m);
        }
        p.surfaces.push(s);
        p
    }

    #[test]
    fn a_code_says_nothing_private() {
        let back = decode(&encode(&sample())).unwrap();
        let kept: Vec<_> = back.surfaces.iter().flat_map(|s| &s.modules).flat_map(|m| m.settings.values()).collect();
        for secret in ["example", "bank", "sam", "wedding"] {
            assert!(!kept.iter().any(|v| v.contains(secret)), "{secret}");
        }
    }

    #[test]
    fn a_piece_travels_alone() {
        let code = encode_piece(&sample().surfaces[0]);
        assert!(looks_like_code(&code) && decode(&code).is_err());
        let Ok(Shared::Piece(s)) = open(&format!(" {code}\n")) else { panic!("not a piece") };
        assert_eq!(s.modules.len(), sample().surfaces[0].modules.len());
        assert!(s.modules.iter().all(|m| m.settings.is_empty()));
        assert!(matches!(open(&encode(&sample())), Ok(Shared::Setup(_))));
        assert!(open("LUXW1-abc").is_err() && open(&encode(&Profile::default()).replacen(PREFIX, PIECE, 1)).is_err());
    }

    #[test]
    fn a_hostile_setup_is_cleaned_on_arrival() {
        let p = accept(sample()).unwrap();
        assert!(!p.surfaces.iter().flat_map(|s| &s.modules).any(|m| m.settings.contains_key("pinned") && !m.str("pinned").is_empty()));
    }
}
