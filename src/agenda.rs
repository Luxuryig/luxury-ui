use crate::lang::{fill, tr};
use crate::model::Module;
use crate::win::{clock, web};
use std::collections::{HashMap, HashSet};
use windows::Win32::System::Time::{DYNAMIC_TIME_ZONE_INFORMATION, SystemTimeToTzSpecificLocalTimeEx, TzSpecificLocalTimeToSystemTimeEx};

const LARGEST: usize = 12 << 20;
const MOST: usize = 300;
const AHEAD: i64 = 45;
pub const DAY: i64 = 1440;
pub const EXAMPLE: &str = "example";

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub start: i64,
    pub end: i64,
    pub whole: bool,
    pub name: String,
    pub place: String,
}

impl Event {
    pub fn day(&self) -> i32 {
        self.start.div_euclid(DAY) as i32
    }

    pub fn when(&self, now: i64, hours24: bool) -> String {
        let (today, day) = (now.div_euclid(DAY) as i32, self.day());
        let named = |d: i32| if d == today { tr("Today").to_string() } else { clock::date(&clock::system(d), if d < today + 7 { "ddd" } else { "d MMM" }) };
        let time = crate::board::time_of(self.start.rem_euclid(DAY) as u32, hours24);
        match self.start - now {
            _ if self.whole => named(day.max(today)),
            m if m < 60 => wait(m),
            _ if day == today => time,
            _ => format!("{} {time}", named(day)),
        }
    }

    pub fn title(&self) -> &str {
        if self.name.is_empty() { tr("Busy") } else { &self.name }
    }
}

pub fn links(m: &Module) -> Vec<String> {
    ["link", "second"].iter().map(|k| m.str(k).trim()).filter(|l| !l.is_empty()).map(String::from).collect()
}

pub fn lead(m: &Module) -> Option<i64> {
    match m.str("remind") {
        "When it starts" => Some(0),
        "5 minutes before" => Some(5),
        "10 minutes before" => Some(10),
        "30 minutes before" => Some(30),
        _ => None,
    }
}

pub fn wait(minutes: i64) -> String {
    match minutes {
        ..=0 => tr("Now").into(),
        1..60 => fill("in {} min", &[&minutes.to_string()]),
        _ => String::new(),
    }
}

#[derive(Default)]
pub struct Agenda {
    pub events: Vec<Event>,
    pub known: bool,
    pub lost: u8,
}

impl Agenda {
    pub fn left(&self, now: i64) -> impl Iterator<Item = &Event> {
        self.events.iter().filter(move |e| e.end > now || e.start >= now)
    }
}

pub fn now() -> i64 {
    clock::today() as i64 * DAY + clock::minute() as i64
}

#[derive(Clone, Copy)]
enum Zone {
    Here,
    Utc,
    There(DYNAMIC_TIME_ZONE_INFORMATION),
}

impl Zone {
    fn local(&self, at: i64) -> i64 {
        let mut t = clock::system(at.div_euclid(DAY) as i32);
        let minute = at.rem_euclid(DAY) as u16;
        (t.wHour, t.wMinute) = (minute / 60, minute % 60);
        let mut out = Default::default();
        let done = unsafe {
            match self {
                Zone::Here => return at,
                Zone::Utc => SystemTimeToTzSpecificLocalTimeEx(None, &t, &mut out),
                Zone::There(z) => {
                    let mut utc = Default::default();
                    TzSpecificLocalTimeToSystemTimeEx(Some(z), &t, &mut utc).and_then(|_| SystemTimeToTzSpecificLocalTimeEx(None, &utc, &mut out))
                }
            }
        };
        if done.is_err() {
            return at;
        }
        clock::days(out.wYear as i32, out.wMonth as i32, out.wDay as i32) as i64 * DAY + out.wHour as i64 * 60 + out.wMinute as i64
    }
}

#[derive(Clone, Copy)]
struct When {
    at: i64,
    whole: bool,
    zone: Zone,
}

impl When {
    fn local(&self) -> i64 {
        if self.whole { self.at } else { self.zone.local(self.at) }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Every {
    Day,
    Week,
    Month,
    Year,
}

#[derive(Clone, Debug)]
struct Rule {
    every: Every,
    step: i32,
    count: Option<u32>,
    until: Option<i64>,
    days: Vec<(i32, i32)>,
    dates: Vec<i32>,
    months: Vec<i32>,
    places: Vec<i32>,
    monday: bool,
}

#[derive(Default)]
struct Draft {
    start: Option<When>,
    end: Option<When>,
    lasts: Option<i64>,
    rule: Option<Rule>,
    except: Vec<i64>,
    uid: String,
    instead: Option<i64>,
    name: String,
    place: String,
    off: bool,
}

type Zones = HashMap<String, Zone>;

fn zone(name: &str, known: &mut Zones) -> Zone {
    let name = name.trim_matches('"').trim_start_matches('/');
    if let Some(z) = known.get(name) {
        return *z;
    }
    let z = clock::zone_called(name).map_or(if matches!(name, "UTC" | "Etc/UTC" | "GMT" | "Etc/GMT") { Zone::Utc } else { Zone::Here }, Zone::There);
    known.insert(name.into(), z);
    z
}

fn stamp(value: &str) -> Option<(i64, bool)> {
    let v = value.trim().trim_end_matches('Z').as_bytes();
    let part = |from: usize, to: usize| std::str::from_utf8(v.get(from..to)?).ok().filter(|s| s.bytes().all(|b| b.is_ascii_digit()))?.parse::<i32>().ok();
    let (y, m, d) = (part(0, 4)?, part(4, 6)?, part(6, 8)?);
    if !(1601..=9000).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let day = clock::days(y, m, d) as i64 * DAY;
    if v.len() < 13 || v[8] != b'T' {
        return Some((day, true));
    }
    let (h, min) = (part(9, 11)?, part(11, 13)?);
    (h < 24 && min < 60).then_some((day + h as i64 * 60 + min as i64, false))
}

fn when(params: &str, value: &str, known: &mut Zones) -> Option<When> {
    let (at, whole) = stamp(value)?;
    let own = params.split(';').find_map(|p| p.strip_prefix("TZID="));
    let zone = if value.trim().ends_with('Z') { Zone::Utc } else { own.map_or(Zone::Here, |z| zone(z, known)) };
    Some(When { at, whole, zone })
}

fn lasts(value: &str) -> Option<i64> {
    let v = value.trim();
    if v.starts_with('-') {
        return None;
    }
    let (mut n, mut all) = (0i64, 0i64);
    for c in v.trim_start_matches('+').strip_prefix('P')?.chars() {
        match c {
            '0'..='9' => n = (n * 10 + c as i64 - '0' as i64).min(1_000_000),
            'T' => {}
            'W' | 'D' | 'H' | 'M' | 'S' => {
                all += n * match c {
                    'W' => 7 * DAY,
                    'D' => DAY,
                    'H' => 60,
                    'M' => 1,
                    _ => 0,
                };
                n = 0;
            }
            _ => return None,
        }
    }
    Some(all)
}

const DAYS: [&str; 7] = ["SU", "MO", "TU", "WE", "TH", "FR", "SA"];

fn rule(value: &str) -> Option<Rule> {
    let get = |k: &str| value.trim().split(';').filter_map(|p| p.split_once('=')).find(|p| p.0 == k).map(|p| p.1);
    let numbers = |k: &str| get(k).map_or(Vec::new(), |v| v.split(',').filter_map(|n| n.trim().parse::<i32>().ok()).collect());
    let every = match get("FREQ")? {
        "DAILY" => Every::Day,
        "WEEKLY" => Every::Week,
        "MONTHLY" => Every::Month,
        "YEARLY" => Every::Year,
        _ => return None,
    };
    if get("BYWEEKNO").is_some() || get("BYYEARDAY").is_some() {
        return None;
    }
    let day = |v: &str| {
        let v = v.trim();
        let (n, name) = v.split_at_checked(v.len().checked_sub(2)?)?;
        Some((if n.is_empty() { 0 } else { n.parse().ok()? }, DAYS.iter().position(|d| *d == name)? as i32))
    };
    let until = get("UNTIL").and_then(|u| {
        let (at, whole) = stamp(u)?;
        Some(if whole { at + DAY - 1 } else if u.trim().ends_with('Z') { Zone::Utc.local(at) } else { at })
    });
    Some(Rule {
        every,
        step: get("INTERVAL").and_then(|n| n.parse().ok()).unwrap_or(1).max(1),
        count: get("COUNT").and_then(|n| n.parse().ok()),
        until,
        days: get("BYDAY").map_or(Vec::new(), |v| v.split(',').filter_map(day).collect()),
        dates: numbers("BYMONTHDAY"),
        months: numbers("BYMONTH"),
        places: numbers("BYSETPOS"),
        monday: get("WKST") != Some("SU"),
    })
}

impl Rule {
    fn in_month(&self, day: i32, first: i32) -> bool {
        let (y, m, d) = clock::civil(day);
        let long = clock::days(if m == 12 { y + 1 } else { y }, m % 12 + 1, 1) - clock::days(y, m, 1);
        let named = |d: i32| {
            let week = clock::weekday(day - clock::civil(day).2 + d);
            self.days.iter().any(|(n, w)| *w == week && (*n == 0 || !self.dates.is_empty() || *n > 0 && (d - 1) / 7 + 1 == *n || *n < 0 && (long - d) / 7 + 1 == -*n))
        };
        let fits = |d: i32| {
            let dated = self.dates.iter().any(|x| *x == d || *x < 0 && long + x + 1 == d);
            match (self.dates.is_empty(), self.days.is_empty()) {
                (true, true) => d == clock::civil(first).2,
                (true, false) => named(d),
                (false, true) => dated,
                (false, false) => dated && named(d),
            }
        };
        if !fits(d) || self.places.is_empty() {
            return fits(d);
        }
        let all: Vec<i32> = (1..=long).filter(|d| fits(*d)).collect();
        self.places.iter().any(|p| all.get(if *p > 0 { *p as usize - 1 } else { (all.len() as i32 + p) as usize }) == Some(&d))
    }

    fn on(&self, day: i32, first: i32) -> bool {
        let ((y, m, _), (y0, m0, _)) = (clock::civil(day), clock::civil(first));
        let week = clock::weekday(day);
        let start = |d: i32| d - (clock::weekday(d) + 7 - i32::from(self.monday)) % 7;
        let month = self.months.is_empty() || self.months.contains(&m);
        match self.every {
            Every::Day => (day - first) % self.step == 0 && month && (self.days.is_empty() || self.days.iter().any(|d| d.1 == week)) && (self.dates.is_empty() || self.in_month(day, first)),
            Every::Week => (start(day) - start(first)) / 7 % self.step == 0 && month && if self.days.is_empty() { week == clock::weekday(first) } else { self.days.iter().any(|d| d.1 == week) },
            Every::Month => ((y - y0) * 12 + m - m0) % self.step == 0 && month && self.in_month(day, first),
            Every::Year => (y - y0) % self.step == 0 && (if self.months.is_empty() { m == m0 } else { month }) && self.in_month(day, first),
        }
    }
}

fn plain(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('n' | 'N') => out.push(' '),
                Some(c) => out.push(c),
                None => {}
            },
            c if c.is_control() => {}
            c => out.push(c),
        }
        if out.len() > 300 {
            break;
        }
    }
    out.trim().chars().take(140).collect()
}

fn lines(text: &str) -> impl Iterator<Item = String> + '_ {
    let mut rest = text.lines().peekable();
    std::iter::from_fn(move || {
        let mut line = rest.next()?.to_string();
        while let Some(more) = rest.peek().and_then(|l| l.strip_prefix([' ', '\t'])) {
            if line.len() < 20_000 {
                line.push_str(more);
            }
            rest.next();
        }
        Some(line)
    })
}

fn split(line: &str) -> Option<(&str, &str, &str)> {
    let mut quoted = false;
    let at = line.bytes().position(|b| {
        quoted ^= b == b'"';
        b == b':' && !quoted
    })?;
    let (head, value) = (&line[..at], &line[at + 1..]);
    let (name, params) = head.split_once(';').unwrap_or((head, ""));
    Some((name, params, value))
}

impl Draft {
    fn take(&mut self, name: &str, params: &str, value: &str, known: &mut Zones) {
        match name {
            "DTSTART" => self.start = when(params, value, known),
            "DTEND" => self.end = when(params, value, known),
            "DURATION" => self.lasts = lasts(value),
            "RRULE" => self.rule = rule(value),
            "EXDATE" => self.except.extend(value.split(',').filter_map(|v| Some(when(params, v, known)?.local()))),
            "RECURRENCE-ID" => self.instead = when(params, value, known).map(|w| w.local()),
            "UID" => self.uid = value.trim().into(),
            "SUMMARY" => self.name = plain(value),
            "LOCATION" => self.place = plain(value),
            "STATUS" => self.off = value.trim().eq_ignore_ascii_case("CANCELLED"),
            _ => {}
        }
    }

    fn add(self, (from, until): (i64, i64), out: &mut Vec<(Event, String, bool)>, moved: &mut HashSet<(String, i64)>) {
        let Some(start) = self.start else { return };
        if let Some(at) = self.instead {
            moved.insert((self.uid.clone(), at));
        }
        if self.off {
            return;
        }
        let long = match (self.end, self.lasts) {
            (Some(e), _) => e.local() - start.local(),
            (_, Some(l)) => l,
            _ if start.whole => DAY,
            _ => 0,
        }
        .max(0);
        let single = self.instead.is_some();
        let mut push = |at: i64| {
            if out.len() < 20_000 && (at + long > from || at >= from) && at < until && !self.except.contains(&at) {
                out.push((Event { start: at, end: at + long, whole: start.whole, name: self.name.clone(), place: self.place.clone() }, self.uid.clone(), single));
            }
        };
        let Some(rule) = self.rule.as_ref().filter(|_| !single) else { return push(start.local()) };
        let (first, minute) = (start.at.div_euclid(DAY) as i32, start.at.rem_euclid(DAY));
        let last = until.div_euclid(DAY) as i32 + 1;
        let near = ((from - long).div_euclid(DAY) as i32 - 2).max(first);
        let (mut left, mut day) = (rule.count.unwrap_or(u32::MAX), if rule.count.is_some() { first } else { near });
        while day <= last && left > 0 {
            if day == first || rule.on(day, first) {
                left -= 1;
                if day >= near {
                    let at = When { at: day as i64 * DAY + minute, ..start }.local();
                    if rule.until.is_some_and(|u| at > u) {
                        break;
                    }
                    push(at);
                }
            }
            day += 1;
        }
    }
}

pub fn read(text: &str, from: i64) -> Option<Vec<Event>> {
    if !text.contains("BEGIN:VCALENDAR") {
        return None;
    }
    let (mut known, mut out, mut moved) = (Zones::new(), Vec::new(), HashSet::new());
    let (mut draft, mut inside) = (None::<Draft>, 0);
    for line in lines(text) {
        let Some((name, params, value)) = split(&line) else { continue };
        match (name, value.trim()) {
            ("BEGIN", "VEVENT") => (draft, inside) = (Some(Draft::default()), 0),
            ("BEGIN", _) => inside += 1,
            ("END", "VEVENT") => {
                if let Some(d) = draft.take() {
                    d.add((from, from + AHEAD * DAY), &mut out, &mut moved);
                }
            }
            ("END", _) => inside -= 1,
            _ if inside == 0 => {
                if let Some(d) = &mut draft {
                    d.take(name, params, value, &mut known);
                }
            }
            _ => {}
        }
    }
    let mut all: Vec<Event> = out.into_iter().filter(|(e, uid, single)| *single || !moved.contains(&(uid.clone(), e.start))).map(|e| e.0).collect();
    all.sort_by(|a, b| (a.start, !a.whole, &a.name).cmp(&(b.start, !b.whole, &b.name)));
    all.dedup();
    all.truncate(MOST);
    all.shrink_to_fit();
    Some(all)
}

pub fn address(link: &str) -> Option<(String, String)> {
    let link = link.trim();
    let start = link.split_once("://").filter(|(s, _)| ["https", "http", "webcal", "webcals"].iter().any(|k| s.eq_ignore_ascii_case(k)))?.1;
    let (host, path) = start.split_at(start.find('/').unwrap_or(start.len()));
    let good = host.contains('.') && host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')) && !path.contains(char::is_whitespace);
    good.then(|| (host.to_string(), if path.is_empty() { "/".into() } else { path.to_string() }))
}

pub fn fetch(link: &str) -> Option<Vec<Event>> {
    let data = match address(link) {
        Some((host, path)) => web::get(&host, &path, LARGEST).ok()?,
        None => {
            let file = std::path::Path::new(link.trim().trim_matches('"'));
            let fits = file.is_absolute() && std::fs::metadata(file).ok()?.len() <= LARGEST as u64;
            fits.then(|| std::fs::read(file).ok()).flatten()?
        }
    };
    read(&String::from_utf8_lossy(&unfold(data)), now())
}

fn unfold(mut data: Vec<u8>) -> Vec<u8> {
    let (mut to, mut at) = (0, 0);
    while at < data.len() {
        let end = if data[at..].starts_with(b"\r\n") { 2 } else { usize::from(data[at] == b'\n') };
        if end > 0 && matches!(data.get(at + end), Some(b' ' | b'\t')) {
            at += end + 1;
            continue;
        }
        data[to] = data[at];
        (to, at) = (to + 1, at + 1);
    }
    data.truncate(to);
    data
}

pub fn sample() -> Vec<Event> {
    let (today, now) = (clock::today() as i64 * DAY, now().div_euclid(15) * 15);
    let one = |start: i64, long: i64, name: &str, place: &str| Event { start, end: start + long, whole: long == DAY, name: name.into(), place: place.into() };
    vec![
        one(now - 15, 45, "Design review", "Room 4"),
        one(now + 30, 30, "Call with Mia", ""),
        one(today + DAY, DAY, "Mum's birthday", ""),
        one(today + DAY + 9 * 60 + 30, 60, "Dentist", "Station Road 12"),
        one(today + 3 * DAY + 18 * 60, 120, "Football", "North field"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_cut_by_a_fold_come_back() {
        let whole = "SUMMARY:Caf\u{E9} Zo\u{EB}\r\nEND:VEVENT\r\n";
        let at = whole.find('\u{E9}').unwrap() + 1;
        let cut = [&whole.as_bytes()[..at], b"\r\n ", &whole.as_bytes()[at..]].concat();
        assert_eq!(unfold(cut), whole.as_bytes());
        assert_eq!(unfold(b"a\n\tb\nc\r\n".to_vec()), b"ab\nc\r\n");
    }

    #[test]
    fn far_events_show_their_date() {
        let now = at(2026, 3, 2, 8, 0);
        let on = |start: i64| Event { start, end: start + 30, whole: false, name: String::new(), place: String::new() }.when(now, true);
        assert!(!on(now + 3 * DAY).contains('5') && on(now + 14 * DAY).contains("16"));
    }

    fn at(y: i32, m: i32, d: i32, h: i64, min: i64) -> i64 {
        clock::days(y, m, d) as i64 * DAY + h * 60 + min
    }

    fn found(body: &str, from: i64) -> Vec<(i64, String)> {
        read(&format!("BEGIN:VCALENDAR\r\n{body}\r\nEND:VCALENDAR\r\n"), from).unwrap().into_iter().map(|e| (e.start, e.name)).collect()
    }

    fn days(rule: &str, start: &str, from: i64) -> Vec<(i32, i32)> {
        let all = found(&format!("BEGIN:VEVENT\r\nDTSTART:{start}\r\nRRULE:{rule}\r\nSUMMARY:x\r\nEND:VEVENT"), from);
        all.iter().map(|e| clock::civil(e.0.div_euclid(DAY) as i32)).map(|(_, m, d)| (m, d)).collect()
    }

    #[test]
    fn reads_plain_and_folded_events() {
        let from = at(2026, 12, 30, 12, 0);
        let body = "BEGIN:VEVENT\r\nDTSTART:20261230T140000\r\nDTEND:20261230T150000\r\nSUMMARY:Lunch\\, the lo\r\n ng one\r\nLOCATION:Room 1\\nUpstairs\r\nBEGIN:VALARM\r\nSUMMARY:no\r\nDURATION:PT5M\r\nEND:VALARM\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART:20261230T100000\r\nDURATION:PT30M\r\nSUMMARY:Gone\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20270101\r\nSUMMARY:Holiday\r\nEND:VEVENT";
        let all = read(&format!("BEGIN:VCALENDAR\r\n{body}\r\nEND:VCALENDAR"), from).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0], Event { start: at(2026, 12, 30, 14, 0), end: at(2026, 12, 30, 15, 0), whole: false, name: "Lunch, the long one".into(), place: "Room 1 Upstairs".into() });
        assert!(all[1].whole && all[1].end - all[1].start == DAY);
        assert_eq!(read("<html>", from), None);
        assert_eq!(read("BEGIN:VCALENDAR\nBEGIN:VEVENT\nDTSTART:2026\u{E9}1230\nEND:VEVENT\nBEGIN:VEVENT\nEND:VEVENT\nEND", from), Some(Vec::new()));
    }

    #[test]
    fn follows_the_rules() {
        let from = at(2027, 1, 1, 0, 0);
        assert_eq!(days("FREQ=WEEKLY;BYDAY=MO,WE;UNTIL=20270113T235959", "20261207T090000", from), [(1, 4), (1, 6), (1, 11), (1, 13)]);
        assert_eq!(days("FREQ=WEEKLY;INTERVAL=2;COUNT=4", "20261218T090000", from), [(1, 1), (1, 15), (1, 29)]);
        assert_eq!(days("FREQ=MONTHLY;BYDAY=2TU", "20200114T090000", from), [(1, 12), (2, 9)]);
        assert_eq!(days("FREQ=MONTHLY;BYDAY=-1FR", "20200131T090000", from), [(1, 29)]);
        assert_eq!(days("FREQ=MONTHLY;BYMONTHDAY=-1", "20200131T090000", from), [(1, 31)]);
        assert_eq!(days("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1", "20200131T090000", from), [(1, 29)]);
        assert_eq!(days("FREQ=YEARLY", "19900203", from), [(2, 3)]);
        assert_eq!(days("FREQ=DAILY;INTERVAL=10;UNTIL=20270125", "20270103T080000", from), [(1, 3), (1, 13), (1, 23)]);
        assert_eq!(days("FREQ=DAILY;COUNT=3", "20200103T080000", from), []);
    }

    #[test]
    fn moved_and_cancelled_ones_are_left_out() {
        let from = at(2027, 1, 1, 0, 0);
        let body = "BEGIN:VEVENT\nUID:a\nDTSTART:20270104T090000\nRRULE:FREQ=WEEKLY;COUNT=4\nEXDATE:20270111T090000\nSUMMARY:Class\nEND:VEVENT\nBEGIN:VEVENT\nUID:a\nRECURRENCE-ID:20270118T090000\nDTSTART:20270119T100000\nSUMMARY:Class, later\nEND:VEVENT\nBEGIN:VEVENT\nUID:a\nRECURRENCE-ID:20270125T090000\nDTSTART:20270125T090000\nSTATUS:CANCELLED\nSUMMARY:Class\nEND:VEVENT";
        assert_eq!(found(body, from), [(at(2027, 1, 4, 9, 0), "Class".into()), (at(2027, 1, 19, 10, 0), "Class, later".into())]);
    }

    #[test]
    fn other_time_zones_become_local_time() {
        let from = at(2027, 1, 1, 0, 0);
        let one = |start: &str| found(&format!("BEGIN:VEVENT\nDTSTART{start}\nSUMMARY:x\nEND:VEVENT"), from)[0].0;
        let utc = one(":20270115T120000Z");
        assert_eq!(one(";TZID=Asia/Tokyo:20270115T210000"), utc);
        assert_eq!(one(";TZID=\"W. Europe Standard Time\":20270115T130000"), utc);
        assert_eq!(one(";TZID=America/New_York:20270115T070000"), utc);
        assert_eq!(one(";TZID=Somewhere/Odd:20270115T120000"), at(2027, 1, 15, 12, 0));
    }

    #[test]
    #[ignore]
    fn a_real_calendar() {
        let link = std::env::var("CALENDAR").unwrap();
        let events = fetch(&link).unwrap();
        events.iter().take(12).for_each(|e| println!("{:?} {} {}", clock::civil(e.day()), e.whole, e.name));
    }

    #[test]
    fn a_muddled_calendar_is_quick_and_harmless() {
        const BITS: &[&str] = &[
            "BEGIN:VCALENDAR", "BEGIN:VEVENT", "END:VEVENT", "END:VCALENDAR", "BEGIN:VALARM", "END:VALARM", "SUMMARY:a\\,b\\n\u{E9}", "SUMMARY;LANGUAGE=\"x:y\":z", "LOCATION:", "DTSTART:20270115T120000Z", "DTSTART;VALUE=DATE:20270229", "DTSTART:99999999T999999", "DTSTART;TZ=:20270115T120000",
            "DTSTART:00000000", "DTSTART:2027\u{E9}0115", "DTEND:20270115T100000Z", "DTEND:99991231", "DURATION:PT1H", "DURATION:-P99999999999D", "DURATION:P", "RRULE:FREQ=DAILY", "RRULE:FREQ=SECONDLY;INTERVAL=0", "RRULE:FREQ=WEEKLY;INTERVAL=0;BYDAY=MO,XX,", "RRULE:FREQ=MONTHLY;BYDAY=-5SU,99MO;BYMONTHDAY=31,-31,0,99",
            "RRULE:FREQ=YEARLY;INTERVAL=4294967295;COUNT=-1", "RRULE:FREQ=YEARLY;BYMONTH=2,13;BYMONTHDAY=30", "RRULE:FREQ=DAILY;COUNT=99999999999999999999;UNTIL=x", "RRULE:FREQ=DAILY;UNTIL=00010101", "RRULE:;;=;", "EXDATE:20270116T120000Z,,x", "RECURRENCE-ID:20270115T120000Z", "UID:1", "UID:2", "STATUS:CANCELLED", ":", ";", " folded", "\t", "\u{1F600}:\u{1F600}", "",
        ];
        let mut n = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = |most: usize| {
            n ^= n << 13;
            n ^= n >> 7;
            n ^= n << 17;
            n as usize % most
        };
        let started = std::time::Instant::now();
        for _ in 0..4000 {
            let lines: Vec<&str> = (0..next(24)).map(|_| BITS[next(BITS.len())]).collect();
            let text = format!("BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\n{}\r\nEND:VEVENT\r\n", lines.join("\r\n"));
            for e in read(&text, at(2027, 1, 1, 0, 0)).unwrap_or_default() {
                let _ = (e.when(at(2027, 1, 1, 0, 0), true), e.day());
            }
        }
        assert!(started.elapsed().as_secs() < 20, "{:?}", started.elapsed());
    }

    #[test]
    fn links() {
        assert_eq!(address("webcal://p1.icloud.com/x?a=b"), Some(("p1.icloud.com".into(), "/x?a=b".into())));
        assert_eq!(address("https://a.com"), Some(("a.com".into(), "/".into())));
        for bad in ["", "file:///c:/x.ics", "https://a.com:81/x", "https://me@a.com/", r"C:\a.ics", "https://a.com/x y"] {
            assert_eq!(address(bad), None, "{bad}");
        }
    }
}
