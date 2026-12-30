use crate::win::{clock, from_wide};
use std::collections::HashMap;
use std::sync::RwLock;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Globalization::{GetUserDefaultLocaleName, GetUserDefaultUILanguage, LCIDToLocaleName};

type Lang = (&'static str, &'static str, &'static str, &'static str, &'static str);
type Words = HashMap<&'static str, &'static str>;

static WORDS: RwLock<Option<Words>> = RwLock::new(None);
static NOW: RwLock<&'static str> = RwLock::new("en");

const ENGLISH: &str = include_str!("lang/en.txt");
const SETTINGS: &str = include_str!("lang/studio/en.txt");
static WHOLE: AtomicBool = AtomicBool::new(false);

pub const ALL: [Lang; 9] = [
    ("en", "en-GB", "English", ENGLISH, SETTINGS),
    ("de", "de-DE", "Deutsch", include_str!("lang/de.txt"), include_str!("lang/studio/de.txt")),
    ("es", "es-ES", "Espa\u{F1}ol", include_str!("lang/es.txt"), include_str!("lang/studio/es.txt")),
    ("fr", "fr-FR", "Fran\u{E7}ais", include_str!("lang/fr.txt"), include_str!("lang/studio/fr.txt")),
    ("it", "it-IT", "Italiano", include_str!("lang/it.txt"), include_str!("lang/studio/it.txt")),
    ("pl", "pl-PL", "Polski", include_str!("lang/pl.txt"), include_str!("lang/studio/pl.txt")),
    ("pt", "pt-BR", "Portugu\u{EA}s", include_str!("lang/pt.txt"), include_str!("lang/studio/pt.txt")),
    ("ru", "ru-RU", "\u{420}\u{443}\u{441}\u{441}\u{43A}\u{438}\u{439}", include_str!("lang/ru.txt"), include_str!("lang/studio/ru.txt")),
    ("tr", "tr-TR", "T\u{FC}rk\u{E7}e", include_str!("lang/tr.txt"), include_str!("lang/studio/tr.txt")),
];

fn known(name: &str) -> Option<&'static Lang> {
    ALL.iter().find(|l| name.split('-').next() == Some(l.0))
}

pub fn whole() {
    WHOLE.store(true, Ordering::Relaxed);
}

pub fn choose(code: &str) -> bool {
    let mut b = [[0u16; 85]; 2];
    unsafe {
        LCIDToLocaleName(GetUserDefaultUILanguage() as u32, Some(&mut b[0]), 0);
        GetUserDefaultLocaleName(&mut b[1]);
    }
    let [words, dates] = b.map(|b| from_wide(&b));
    let own = known(code);
    let l = own.or_else(|| known(&words)).unwrap_or(&ALL[0]);
    let foreign = (own.is_some() || l.0 != "en") && !dates.starts_with(l.0);
    let changed = clock::speak(foreign.then_some(l.1));
    if *NOW.read().unwrap_or_else(|e| e.into_inner()) == l.0 {
        return changed;
    }
    let more = if WHOLE.load(Ordering::Relaxed) { (SETTINGS, l.4) } else { ("", "") };
    let words = (l.0 != "en").then(|| ENGLISH.lines().zip(l.3.lines()).chain(more.0.lines().zip(more.1.lines())).collect());
    *WORDS.write().unwrap_or_else(|e| e.into_inner()) = words;
    *NOW.write().unwrap_or_else(|e| e.into_inner()) = l.0;
    true
}

pub fn english() -> bool {
    WORDS.read().unwrap_or_else(|e| e.into_inner()).is_none()
}

pub fn tr(words: &str) -> &str {
    WORDS.read().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|w| w.get(words).copied()).unwrap_or(words)
}

pub fn from_settings(names: &[&'static str]) -> Vec<&'static str> {
    let now = *NOW.read().unwrap_or_else(|e| e.into_inner());
    let mut out = names.to_vec();
    let Some(l) = ALL.iter().find(|l| l.0 == now && now != "en") else { return out };
    for (en, own) in SETTINGS.lines().zip(l.4.lines()).chain(ENGLISH.lines().zip(l.3.lines())) {
        names.iter().zip(&mut out).filter(|(n, _)| **n == en).for_each(|(_, o)| *o = own);
    }
    out
}

pub fn fill(words: &str, parts: &[&str]) -> String {
    let mut out = String::new();
    let mut parts = parts.iter();
    for (n, piece) in tr(words).split("{}").enumerate() {
        if n > 0 {
            out.push_str(parts.next().unwrap_or(&""));
        }
        out.push_str(piece);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn sources(dir: &Path, out: &mut String) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                sources(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push_str(&std::fs::read_to_string(&p).unwrap().replace("\\u{2026}", "\u{2026}").replace("\\u{201C}", "\u{201C}").replace("\\u{201D}", "\u{201D}"));
            }
        }
    }

    fn asked(dir: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                asked(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("lang.rs") {
                let text = std::fs::read_to_string(&p).unwrap();
                for start in ["tr(\"", "fill(\""] {
                    for (at, _) in text.match_indices(start).filter(|(at, _)| !text[..*at].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_')) {
                        let piece = &text[at + start.len()..];
                        let word = piece.split('"').next().unwrap();
                        out.push(word.replace("\\u{2026}", "\u{2026}").replace("\\u{201C}", "\u{201C}").replace("\\u{201D}", "\u{201D}"));
                    }
                }
            }
        }
    }

    #[test]
    fn every_language_has_every_line() {
        let count = |s: &str| s.matches("{}").count();
        for (code, _, _, desktop, settings) in ALL {
            for (base, text) in [(ENGLISH, desktop), (SETTINGS, settings)] {
                assert_eq!(text.lines().count(), base.lines().count(), "{code}");
                for (a, b) in base.lines().zip(text.lines()) {
                    assert!(!b.trim().is_empty() && count(a) == count(b), "{code}: {a} / {b}");
                }
            }
        }
    }

    #[test]
    fn nothing_is_left_out() {
        let known: Vec<&str> = ENGLISH.lines().chain(SETTINGS.lines()).collect();
        let mut all = Vec::new();
        asked(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
        all.extend(crate::shell::said());
        all.extend(crate::studio::said());
        let lost: Vec<_> = all.iter().filter(|w| !w.is_empty() && !known.contains(&w.as_str())).collect();
        assert!(all.len() > 200 && lost.is_empty(), "{lost:#?}");
        let mut code = String::new();
        sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut code);
        let stale: Vec<_> = SETTINGS.lines().filter(|l| !code.contains(&format!("\"{}\"", l.replace('"', "\\\"")))).collect();
        assert!(stale.is_empty(), "{stale:#?}");
        let twice: Vec<_> = known.iter().enumerate().filter(|(i, w)| known[..*i].contains(w)).collect();
        assert!(twice.is_empty(), "{twice:?}");
    }
}
