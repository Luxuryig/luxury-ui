use crate::lang::{fill, tr};
use crate::win::clock;

pub const MONTHS: [&str; 12] = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];

pub fn day_in(words: &str, today: i32) -> Option<i32> {
    match words {
        "christmas" | "xmas" => return day_in("25 december", today),
        "new year" => return day_in("1 january", today),
        "halloween" => return day_in("31 october", today),
        _ => {}
    }
    if let Some(d) = clock::parse_date(words) {
        return Some(d);
    }
    let (mut day, mut month, mut year) = (None, None, None);
    for w in words.split([' ', ',']).filter(|w| !w.is_empty()) {
        let digits: String = w.chars().take_while(char::is_ascii_digit).collect();
        match digits.parse::<i32>() {
            Ok(n) if n > 31 && digits.len() == w.len() && year.is_none() => year = Some(n),
            Ok(n) if day.is_none() && ["", "st", "nd", "rd", "th", ".", "er", "\u{BA}", "\u{B0}"].contains(&&w[digits.len()..]) => day = Some(n),
            Err(_) if matches!(w, "de" | "of") && day.is_some() => {}
            Err(_) if month.is_none() && w.chars().count() > 2 => month = Some(MONTHS.iter().position(|m| m.starts_with(w)).map(|m| m as i32 + 1).or_else(|| clock::month(w))?),
            _ => return None,
        }
    }
    let (d, m) = (day?, month?);
    let real = |y: i32| Some(clock::days(y, m, d)).filter(|z| clock::civil(*z) == (y, m, d));
    match year {
        Some(y) => real(y),
        None => {
            let y = clock::civil(today).0;
            (y..y + 5).find_map(|y| real(y).filter(|z| *z >= today))
        }
    }
}

pub fn moment(words: &str, today: i32) -> Option<(i32, Option<i32>)> {
    let words = words.trim().to_lowercase();
    let time = words.rsplit_once([' ', 't']).and_then(|(rest, t)| {
        let (h, m) = t.split_once(':')?;
        let (h, m) = (h.parse::<i32>().ok()?, m.parse::<i32>().ok()?);
        ((0..24).contains(&h) && (0..60).contains(&m)).then(|| (rest.to_string(), h * 60 + m))
    });
    match time {
        Some((rest, at)) => Some((day_in(rest.trim(), today)?, Some(at))),
        None => Some((day_in(&words, today)?, None)),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Date {
    pub name: String,
    pub day: i32,
    pub last: i32,
    pub years: i32,
    pub minute: Option<u32>,
    once: bool,
}

impl Date {
    pub fn event(e: &crate::agenda::Event, today: i32) -> Self {
        let day = e.day();
        Self { name: e.title().into(), day: day.max(today), last: ((e.end - 1).div_euclid(crate::agenda::DAY) as i32).max(day), years: 0, minute: (!e.whole && day >= today).then(|| e.start.rem_euclid(crate::agenda::DAY) as u32), once: true }
    }

    pub fn falls_on(&self, day: i32) -> bool {
        let same = || (clock::civil(day).1, clock::civil(day).2) == (clock::civil(self.day).1, clock::civil(self.day).2);
        (self.day..=self.last).contains(&day) || !self.once && same()
    }

    pub fn wait(&self, today: i32) -> String {
        match self.day - today {
            0 => tr("Today").into(),
            1 => tr("Tomorrow").into(),
            n => fill("in {} days", &[&n.to_string()]),
        }
    }
}

const ONCE: &str = ", once";

pub fn only(line: &str) -> String {
    format!("{line}{ONCE}")
}

pub fn spell(day: i32) -> String {
    let (y, m, d) = clock::civil(day);
    let month = MONTHS[m as usize - 1];
    format!("{d} {}{} {y}", month[..1].to_uppercase(), &month[1..])
}

fn read(line: &str, today: i32) -> Option<Date> {
    let (line, once) = line.trim().strip_suffix(ONCE).map_or((line, false), |l| (l, true));
    let words: Vec<&str> = line.split_whitespace().collect();
    let n = words.len();
    for size in (1..=n.min(3)).rev() {
        for (date, rest) in [(&words[..size], &words[size..]), (&words[n - size..], &words[..n - size])] {
            let date = date.join(" ").to_lowercase();
            let Some(day) = day_in(date.trim_end_matches([':', '-']), today) else { continue };
            let name = rest.join(" ");
            let name = name.trim_matches([':', '-', ',', ' ']);
            let name = if name.is_empty() { line.trim() } else { name };
            let dated = date.split([' ', '-', ',']).any(|w| w.len() == 4 && w.chars().all(|c| c.is_ascii_digit()));
            if once && day < today {
                return None;
            }
            let (y, m, d) = clock::civil(day);
            let (next, years) = if day < today {
                let now = clock::civil(today).0;
                (now..now + 9).map(|y| (clock::days(y, m, d), y)).find(|(z, year)| *z >= today && clock::civil(*z) == (*year, m, d)).map(|(z, year)| (z, year - y))?
            } else {
                (day, 0)
            };
            return Some(Date { name: name.into(), day: next, last: next, years, minute: None, once: once || dated && years == 0 });
        }
    }
    None
}

pub fn list(text: &str, today: i32) -> Vec<Date> {
    let mut all: Vec<Date> = text.lines().filter_map(|l| read(l, today)).take(60).collect();
    all.sort_by_key(|d| d.day);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_date_can_have_a_time() {
        let today = clock::days(2026, 12, 30);
        let new = clock::days(2027, 1, 1);
        for (words, want) in [("1 January 00:00", Some((new, Some(0)))), ("2027-01-01 18:30", Some((new, Some(1110)))), ("2027-01-01T18:30", Some((new, Some(1110)))), ("2027-01-01", Some((new, None))), ("30 December", Some((today, None))), ("1 January 25:00", None), ("18:30", None), ("", None)] {
            assert_eq!(moment(words, today), want, "{words}");
        }
    }

    #[test]
    fn months_in_other_languages() {
        for (code, name) in [("de-DE", "m\u{E4}rz"), ("es-ES", "marzo"), ("pl-PL", "marca"), ("ru-RU", "\u{43C}\u{430}\u{440}\u{442}\u{430}"), ("fr-FR", "mars")] {
            assert_eq!(clock::month_in(name, Some(&crate::win::wide(code))), Some(3), "{name}");
        }
        assert_eq!(clock::month_in("brot", Some(&crate::win::wide("de-DE"))), None);
        let march = Some(clock::days(2027, 3, 14));
        assert_eq!(day_in("14. march", clock::days(2026, 12, 30)), march);
        assert_eq!(day_in("14 de march", clock::days(2026, 12, 30)), march);
    }

    #[test]
    fn a_line_is_a_day_and_a_name() {
        let today = clock::days(2026, 12, 29);
        let one = |l: &str| read(l, today).map(|d| (d.name, clock::civil(d.day), d.years));
        assert_eq!(one("3 May Mum"), Some(("Mum".into(), (2027, 5, 3), 0)));
        assert_eq!(one("Mum: 3 May 1970"), Some(("Mum".into(), (2027, 5, 3), 57)));
        assert_eq!(one("2027-03-01 Exam in room 4"), Some(("Exam in room 4".into(), (2027, 3, 1), 0)));
        assert_eq!(one("Christmas"), Some(("Christmas".into(), (2027, 12, 25), 0)));
        assert_eq!(one("Trip 29 December"), Some(("Trip".into(), (2026, 12, 29), 0)));
        assert_eq!(one("Leap 29 feb 2000"), Some(("Leap".into(), (2028, 2, 29), 28)));
        assert_eq!(one("28 December 2026 Dentist, once"), None);
        assert_eq!(one(&only(&format!("{} Dentist", spell(clock::days(2027, 3, 14))))), Some(("Dentist".into(), (2027, 3, 14), 0)));
        for l in ["", "Mum", "31 feb Nothing", "Buy 3 apples"] {
            assert_eq!(one(l), None, "{l}");
        }
    }

    #[test]
    fn the_calendar_knows_every_year() {
        let today = clock::days(2026, 12, 29);
        let all = list("Exam 2027-03-01\nMum 3 May", today);
        let on = |y, m, d| all.iter().filter(|x| x.falls_on(clock::days(y, m, d))).count();
        assert_eq!((on(2027, 5, 3), on(2030, 5, 3), on(2027, 3, 1), on(2028, 3, 1)), (1, 1, 1, 0));
        assert_eq!((all[0].wait(today), all[0].wait(all[0].day - 1), all[0].wait(all[0].day)), ("in 62 days".into(), "Tomorrow".into(), "Today".into()));
    }
}
