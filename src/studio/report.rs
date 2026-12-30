use crate::model::{Profile, State};
use crate::win::monitor::Monitor;
use crate::win::{install, registry};
use crate::store;
use std::collections::BTreeMap;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;

const LINES: usize = 25;
const OUTSIDE: [&str; 3] = ["open", "open with", "widget"];

fn build() -> String {
    let key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let n = registry::get_str(HKEY_LOCAL_MACHINE, key, "CurrentBuild").unwrap_or_default();
    format!("{n}.{}", registry::get_u32(HKEY_LOCAL_MACHINE, key, "UBR").unwrap_or_default())
}

fn covered(line: &str) -> String {
    let (mut out, mut rest) = (String::new(), line);
    loop {
        let drive = rest.find(r":\").filter(|i| rest[..*i].ends_with(|c: char| c.is_ascii_alphabetic())).map(|i| i - 1);
        let share = rest.find(r"\\");
        let web = rest.find("://").map(|i| rest[..i].rfind(|c: char| !c.is_ascii_alphanumeric()).map_or(0, |n| n + rest[n..].chars().next().map_or(1, char::len_utf8)));
        let Some(at) = [drive, share, web].into_iter().flatten().min() else { break };
        out += &rest[..at];
        out += "(hidden)";
        let after = &rest[at..];
        let end = if Some(at) == web && Some(at) != drive { after.find(char::is_whitespace) } else { after.find(": ") };
        rest = end.map_or("", |e| &after[e..]);
    }
    (out + rest).split('"').enumerate().map(|(i, s)| if i % 2 == 1 { "\"...\"" } else { s }).collect()
}

fn shown(line: &str) -> Option<String> {
    let (stamp, more) = line.split_once(" [")?;
    let (area, message) = more.split_once("] ")?;
    if stamp.len() != 19 {
        return None;
    }
    let message = if OUTSIDE.contains(&area) { "(hidden)".into() } else { covered(message) };
    Some(format!("{stamp} [{area}] {}", message.chars().take(200).collect::<String>()))
}

fn short(lines: impl Iterator<Item = String>) -> Vec<String> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for l in lines {
        match out.last_mut().filter(|o| o.0.get(19..) == l.get(19..)) {
            Some(o) => *o = (l, o.1 + 1),
            None => out.push((l, 1)),
        }
    }
    out.into_iter().map(|(l, n)| if n > 1 { format!("{l} (\u{D7}{n})") } else { l }).collect()
}

pub fn words(p: &Profile, state: &State, monitors: &[Monitor], running: bool) -> String {
    let mut parts: BTreeMap<&str, usize> = BTreeMap::new();
    for m in p.surfaces.iter().filter(|s| s.enabled).flat_map(|s| &s.modules).filter(|m| m.enabled) {
        *parts.entry(&m.kind).or_default() += 1;
    }
    let parts: Vec<String> = parts.into_iter().map(|(k, n)| if n > 1 { format!("{k} \u{D7}{n}") } else { k.into() }).collect();
    let screens: Vec<String> = monitors.iter().map(|m| format!("{}\u{D7}{} at {:.0}%", m.size().0, m.size().1, m.scale * 100.0)).collect();
    let bars = p.surfaces.iter().filter(|s| s.enabled && s.is_edge()).count();
    let widgets = p.surfaces.iter().filter(|s| s.enabled && !s.is_edge()).count();
    let log = std::fs::read(store::root().join("log.txt")).unwrap_or_default();
    let log = String::from_utf8_lossy(&log[log.len().saturating_sub(16 << 10)..]).into_owned();
    let mut last = short(log.lines().filter_map(shown));
    last.drain(..last.len().saturating_sub(LINES));
    let language = if state.language.is_empty() { "same as Windows" } else { &state.language };
    [
        format!("Luxury UI {} ({}, {})", env!("CARGO_PKG_VERSION"), if install::installed().is_some() { "installed" } else { "portable" }, if running { "on" } else { "off" }),
        format!("Windows build {}", build()),
        format!("Language: {language}"),
        format!("Screens: {} (size {}%)", screens.join(", "), state.size),
        format!("Setup: {bars} bars and docks, {widgets} widgets, {:?} glass", p.theme.blur),
        format!("Parts: {}", parts.join(", ")),
        String::new(),
        "What happened:".into(),
        String::new(),
        "Log:".into(),
        last.join("\n"),
    ]
    .join("\r\n")
    .replace("\r\n", "\n")
    .replace('\n', "\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_hides_folders_and_addresses() {
        assert_eq!(covered(r"C:\Users\Someone\My pictures\a.png: not found"), "(hidden): not found");
        assert_eq!(covered(r"could not read D:\x.txt"), "could not read (hidden)");
        assert_eq!(covered(r"\\nas\home\a.png: gone"), "(hidden): gone");
        assert_eq!(covered("GET https://calendar.example/private-abc/basic.ics failed"), "GET (hidden) failed");
        assert_eq!(covered("\u{E9}https://a.example"), "\u{E9}(hidden)");
        assert_eq!(covered("invalid value: string \"secret\", expected 3"), "invalid value: string \"...\", expected 3");
        assert_eq!(covered("plain words: nothing to hide"), "plain words: nothing to hide");
        assert_eq!(shown("2026-12-30 02:16:43 [open] some.app: no"), Some("2026-12-30 02:16:43 [open] (hidden)".into()));
        assert_eq!(shown("a loose second line"), None);
        let twice = ["2026-12-30 02:16:43 [a] no", "2026-12-30 02:17:00 [a] no", "2026-12-30 02:18:00 [b] no"];
        assert_eq!(short(twice.into_iter().map(String::from)), ["2026-12-30 02:17:00 [a] no (\u{D7}2)", "2026-12-30 02:18:00 [b] no"]);
    }

    #[test]
    fn a_report_names_kinds_and_never_the_users_words() {
        let mut p = crate::presets::all().into_iter().next().unwrap();
        p.name = "My own name".into();
        let mut m = crate::model::Module::new("note");
        m.set("text", "call the bank");
        p.surfaces[0].modules.push(m);
        let w = words(&p, &State::default(), &[], true);
        assert!(w.starts_with("Luxury UI ") && w.contains("note") && !w.contains("bank") && !w.contains("My own name"));
    }
}
