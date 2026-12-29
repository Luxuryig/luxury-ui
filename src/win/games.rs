use super::registry;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

const LARGEST: u64 = 1 << 20;
const PICTURED: usize = 12;
const FACES: [&str; 2] = ["library_600x900.jpg", "library_capsule.jpg"];
const TOOLS: [&str; 4] = ["Proton ", "Steam Linux Runtime", "Steamworks Common", "SteamVR"];

#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    pub id: u32,
    pub name: String,
    pub played: i64,
    pub cover: String,
}

impl Game {
    pub fn link(&self) -> String {
        format!("steam://rungameid/{}", self.id)
    }
}

fn pairs(text: &str) -> impl Iterator<Item = (&str, String)> {
    text.lines().filter_map(|l| {
        let (key, rest) = l.trim().strip_prefix('"')?.split_once('"')?;
        let value = rest.trim().strip_prefix('"')?.strip_suffix('"')?;
        Some((key, value.replace("\\\\", "\u{0}").replace("\\\"", "\"").replace('\u{0}', "\\")))
    })
}

fn read(path: &Path) -> Option<String> {
    let fits = std::fs::metadata(path).ok()?.len() <= LARGEST;
    fits.then(|| std::fs::read(path).ok()).flatten().map(|d| String::from_utf8_lossy(&d).into_owned())
}

fn game(text: &str) -> Option<Game> {
    let first = |key: &str| pairs(text).find(|p| p.0.eq_ignore_ascii_case(key)).map(|p| p.1);
    let id = first("appid")?.parse().ok()?;
    let name: String = first("name")?.chars().filter(|c| !c.is_control()).take(80).collect();
    let ready = first("StateFlags")?.parse::<u32>().ok()? & 4 != 0;
    let tool = TOOLS.iter().any(|t| name.starts_with(t));
    (ready && !tool && !name.trim().is_empty()).then(|| Game { id, name, played: first("LastPlayed").and_then(|t| t.parse().ok()).unwrap_or(0), cover: String::new() })
}

fn cover(cache: &Path, id: u32) -> Option<PathBuf> {
    let own = cache.join(id.to_string());
    let mut places = vec![own.clone()];
    places.extend(std::fs::read_dir(&own).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).take(40));
    let found = FACES.iter().find_map(|f| places.iter().map(|p| p.join(f)).find(|p| p.is_file()));
    found.or_else(|| Some(cache.join(format!("{id}_library_600x900.jpg"))).filter(|p| p.is_file()))
}

pub fn list() -> Vec<Game> {
    registry::get_str(registry::USER, r"Software\Valve\Steam", "SteamPath").map_or(Vec::new(), |p| within(Path::new(&p.replace('/', "\\"))))
}

fn within(steam: &Path) -> Vec<Game> {
    let more = read(&steam.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();
    let folders = std::iter::once(steam.to_path_buf()).chain(pairs(&more).filter(|p| p.0 == "path").map(|p| PathBuf::from(p.1)));
    let mut seen = HashSet::new();
    let mut all: Vec<Game> = Vec::new();
    for folder in folders {
        let files = std::fs::read_dir(folder.join("steamapps")).into_iter().flatten().flatten().map(|e| e.path());
        for file in files.filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("acf"))).take(2000) {
            all.extend(read(&file).and_then(|t| game(&t)).filter(|g| seen.insert(g.id)));
        }
    }
    all.sort_by(|a, b| b.played.cmp(&a.played).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    let cache = steam.join("appcache").join("librarycache");
    for g in all.iter_mut().take(PICTURED) {
        g.cover = cover(&cache, g.id).map_or(String::new(), |p| p.to_string_lossy().into_owned());
    }
    all
}

pub fn sample() -> Vec<Game> {
    ["Night Harbour", "Paper Kingdoms", "Low Orbit", "The Last Ferry"].iter().enumerate().map(|(i, n)| Game { id: i as u32 + 1, name: n.to_string(), played: 0, cover: format!("cover:{i}") }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_library_is_read() {
        let dir = std::env::temp_dir().join("luxury-games-test");
        let _ = std::fs::remove_dir_all(&dir);
        let (steam, other) = (dir.join("Steam"), dir.join("Other"));
        let put = |p: PathBuf, text: &str| {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        let one = |id: u32, name: &str, state: u32, at: u32| format!("\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{state}\"\n\t\"LastPlayed\"\t\t\"{at}\"\n}}\n");
        put(steam.join("steamapps/libraryfolders.vdf"), &format!("\"libraryfolders\"\n{{\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n", other.display().to_string().replace('\\', "\\\\")));
        put(steam.join("steamapps/appmanifest_10.acf"), &one(10, "Old \\\"One\\\"", 4, 5));
        put(steam.join("steamapps/appmanifest_11.acf"), &one(11, "Half there", 1026, 90));
        put(steam.join("steamapps/appmanifest_12.acf"), &one(12, "Proton 9.0", 4, 80));
        put(other.join("steamapps/appmanifest_13.acf"), &one(13, "New", 6, 50));
        put(other.join("steamapps/appmanifest_14.acf"), "nonsense \"\n\"\"\"");
        put(steam.join("appcache/librarycache/13/abc/library_600x900.jpg"), "x");
        put(steam.join("appcache/librarycache/10_library_600x900.jpg"), "x");
        let found = within(&steam);
        assert_eq!(found.iter().map(|g| (g.id, g.name.as_str())).collect::<Vec<_>>(), [(13, "New"), (10, "Old \"One\"")]);
        assert!(found.iter().all(|g| g.cover.ends_with("library_600x900.jpg")));
        assert_eq!(found[0].link(), "steam://rungameid/13");
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(within(&steam).is_empty());
    }

    #[test]
    #[ignore]
    fn real_games() {
        let now = std::time::Instant::now();
        let all = list();
        println!("{} games, {} covers, {:?}", all.len(), all.iter().filter(|g| !g.cover.is_empty()).count(), now.elapsed());
    }
}
