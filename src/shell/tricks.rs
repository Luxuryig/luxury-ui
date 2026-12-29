use super::finds;
use crate::lang::{fill, tr};
use crate::view::Slide;
use crate::dates::day_in;
use crate::win::clock;
use crate::win::power::Power;
use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};

fn long(day: i32) -> String {
    clock::date(&clock::system(day), "dddd, d MMMM yyyy")
}

fn count(n: i32) -> String {
    fill(if n == 1 { "{} day" } else { "{} days" }, &[&n.to_string()])
}

pub fn dates(q: &str, today: i32) -> Option<(String, String)> {
    let q = q.trim();
    for (start, back) in [("days until ", false), ("days till ", false), ("days to ", false), ("days since ", true)] {
        let Some(rest) = q.strip_prefix(start) else { continue };
        let mut day = day_in(rest.trim(), today)?;
        if back && day > today {
            let (y, m, d) = clock::civil(day);
            day = clock::days(y - 1, m, d);
        }
        let n = if back { today - day } else { day - today };
        return (n >= 0).then(|| (count(n), long(day)));
    }
    let (rest, sign) = match (q.strip_prefix("in "), q.strip_suffix(" from now"), q.strip_suffix(" from today"), q.strip_suffix(" ago")) {
        (Some(r), ..) | (_, Some(r), ..) | (_, _, Some(r), _) => (r, 1),
        (.., Some(r)) => (r, -1),
        _ => return None,
    };
    let (n, unit) = rest.trim().split_once(' ')?;
    let n = n.parse::<i32>().ok().filter(|n| (0..=20_000).contains(n))?;
    let each = match unit {
        "day" | "days" => 1,
        "week" | "weeks" => 7,
        _ => return None,
    };
    let note = match sign * n * each {
        0 => tr("Today").into(),
        1 => tr("Tomorrow").into(),
        -1 => tr("Yesterday").into(),
        n if n > 0 => fill("in {} days", &[&n.to_string()]),
        n => fill("{} days ago", &[&(-n).to_string()]),
    };
    Some((long(today + sign * n * each), note))
}

fn random(below: u32) -> Option<u32> {
    let top = u32::MAX - u32::MAX % below.max(1);
    for _ in 0..64 {
        let mut b = [0u8; 4];
        if unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.is_err() {
            return None;
        }
        let n = u32::from_le_bytes(b);
        if n < top {
            return Some(n % below.max(1));
        }
    }
    None
}

pub fn password(q: &str) -> Option<String> {
    const SIGNS: &[u8] = b"abcdefghijkmnopqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789!#%+-=?@_";
    let rest = q.trim().strip_prefix("password")?.trim();
    let n: usize = if rest.is_empty() { 18 } else { rest.parse().ok().filter(|n| (8..=64).contains(n))? };
    loop {
        let word = (0..n).map(|_| Some(SIGNS[random(SIGNS.len() as u32)? as usize] as char)).collect::<Option<String>>()?;
        let has = |f: fn(char) -> bool| word.chars().any(f);
        if has(|c| c.is_ascii_lowercase()) && has(|c| c.is_ascii_uppercase()) && has(|c| c.is_ascii_digit()) && has(|c| !c.is_ascii_alphanumeric()) {
            return Some(word);
        }
    }
}

pub fn chance(q: &str) -> Option<(String, String)> {
    match q.trim() {
        "coin" | "flip a coin" | "flip coin" | "heads or tails" => Some((if random(2)? == 0 { tr("Heads") } else { tr("Tails") }.into(), tr("Coin").into())),
        "dice" | "roll" | "roll a dice" | "roll a die" | "roll dice" => Some(((random(6)? + 1).to_string(), tr("Dice").into())),
        q => {
            let n = q.strip_prefix("roll ").or_else(|| q.strip_prefix("random "))?.trim().trim_start_matches('d').parse::<u32>().ok().filter(|n| (2..=1_000_000).contains(n))?;
            Some(((random(n)? + 1).to_string(), format!("1 - {n}")))
        }
    }
}

pub fn level(q: &str) -> Option<(Slide, f32)> {
    let (word, rest) = q.trim().split_once(' ')?;
    let what = match word {
        "volume" | "vol" | "sound" => Slide::Volume,
        "brightness" | "bright" => Slide::Brightness,
        _ => return None,
    };
    let n = rest.trim().trim_start_matches("to ").trim_end_matches('%').trim().parse::<u32>().ok().filter(|n| *n <= 100)?;
    Some((what, n as f32 / 100.0))
}

pub fn alike(name: &str, q: &str) -> bool {
    let q: Vec<char> = q.chars().collect();
    let allowed = if q.len() < 5 { return false } else if q.len() < 8 { 1 } else { 2 };
    let name = name.to_lowercase();
    std::iter::once(name.as_str()).chain(name.split(' ')).any(|w| {
        let w: Vec<char> = w.chars().collect();
        w.len() > 2 && w[0] == q[0] && (apart(&w, &q) <= allowed || q.len() > 5 && w.len() > q.len() && apart(&w[..q.len()], &q) <= allowed)
    })
}

fn apart(a: &[char], b: &[char]) -> usize {
    if a.len().abs_diff(b.len()) > 2 {
        return 3;
    }
    let mut rows = [vec![0; b.len() + 1], (0..=b.len()).collect::<Vec<usize>>(), vec![0; b.len() + 1]];
    for i in 1..=a.len() {
        rows[2][0] = i;
        for j in 1..=b.len() {
            let same = a[i - 1] == b[j - 1];
            let mut best = (rows[1][j] + 1).min(rows[2][j - 1] + 1).min(rows[1][j - 1] + usize::from(!same));
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(rows[0][j - 2] + 1);
            }
            rows[2][j] = best;
        }
        rows.rotate_left(1);
    }
    rows[1][b.len()]
}

pub fn later(q: &str) -> Option<(Power, u32)> {
    let names = [("shut down in ", Power::ShutDown), ("shutdown in ", Power::ShutDown), ("turn off in ", Power::ShutDown), ("restart in ", Power::Restart), ("reboot in ", Power::Restart), ("sleep in ", Power::Sleep), ("lock in ", Power::Lock)];
    let (rest, what) = names.iter().find_map(|(n, p)| Some((q.trim().strip_prefix(n)?, *p)))?;
    let (seconds, name) = finds::timer(&format!("timer {rest}"))?;
    (name.is_empty() && seconds >= 60).then_some((what, seconds))
}

pub fn deed(p: Power) -> &'static str {
    match p {
        Power::Lock => "Lock",
        Power::Sleep => "Sleep",
        Power::Hibernate => "Hibernate",
        Power::SignOut => "Sign out",
        Power::Restart => "Restart",
        Power::ShutDown => "Shut down",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_typos_are_forgiven() {
        for (name, q) in [("Google Chrome", "chorme"), ("Spotify", "spotfy"), ("Discord", "dicsord"), ("Visual Studio Code", "visaul"), ("Calculator", "calcualtr"), ("Notepad", "notpead")] {
            assert!(alike(name, q), "{q}");
        }
        for (name, q) in [("Google Chrome", "steam"), ("Paint", "pai"), ("Discord", "record"), ("File Explorer", "film"), ("Paint", "rain"), ("Steam", "cream"), ("Notepad", "weather")] {
            assert!(!alike(name, q), "{q}");
        }
    }

    #[test]
    fn levels_in_plain_words() {
        assert_eq!(level("volume 40"), Some((Slide::Volume, 0.4)));
        assert_eq!(level("vol to 5%"), Some((Slide::Volume, 0.05)));
        assert_eq!(level("brightness 100"), Some((Slide::Brightness, 1.0)));
        assert!(["volume", "volume 140", "volume mixer", "40 volume"].iter().all(|q| level(q).is_none()));
    }

    #[test]
    fn counts_days_both_ways() {
        let today = clock::days(2026, 12, 29);
        let n = |q: &str| dates(q, today).map(|d| d.0);
        assert_eq!(n("days until 1 jan").as_deref(), Some("3 days"));
        assert_eq!(n("days until 30 december").as_deref(), Some("1 day"));
        assert_eq!(n("days until christmas").as_deref(), Some("361 days"));
        assert_eq!(n("days until 2027-03-01").as_deref(), Some("62 days"));
        assert_eq!(n("days until march 1st, 2027").as_deref(), Some("62 days"));
        assert_eq!(n("days since christmas").as_deref(), Some("4 days"));
        assert_eq!(dates("in 2 weeks", today).map(|d| d.0), Some(long(today + 14)));
        assert_eq!(dates("10 days ago", today).map(|d| d.0), Some(long(today - 10)));
        for q in ["days until", "days until 31 feb", "days until spring", "in a while", "in 3 cups", "days until 2020-01-01"] {
            assert!(n(q).is_none(), "{q}");
        }
    }

    #[test]
    fn passwords_are_long_and_mixed() {
        let (a, b) = (password("password").unwrap(), password("password").unwrap());
        assert!(a.len() == 18 && a != b);
        assert_eq!(password("password 30").unwrap().len(), 30);
        assert!(password("password 3").is_none() && password("passwords").is_none() && password("password reset").is_none());
    }

    #[test]
    fn chance_stays_inside() {
        for _ in 0..200 {
            assert!((1..=6).contains(&chance("dice").unwrap().0.parse::<u32>().unwrap()));
            assert!((1..=20).contains(&chance("roll d20").unwrap().0.parse::<u32>().unwrap()));
        }
        assert!(chance("roll").is_some() && chance("roll 1").is_none() && chance("rolling stones").is_none());
    }

    #[test]
    fn power_can_wait() {
        assert_eq!(later("shut down in 30 min"), Some((Power::ShutDown, 1800)));
        assert_eq!(later("sleep in 1h 30m"), Some((Power::Sleep, 5400)));
        assert_eq!(later("restart in 5"), Some((Power::Restart, 300)));
        assert!(later("shut down in 10 s").is_none() && later("shut down in style").is_none() && later("sleep in 5 min tea").is_none() && later("shut down").is_none());
    }
}
