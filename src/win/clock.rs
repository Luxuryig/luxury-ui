use super::{from_wide, wide};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::RwLock;
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Globalization::{ENUM_DATE_FORMATS_FLAGS, GetDateFormatEx};
use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};
use windows::Win32::System::Time::{DYNAMIC_TIME_ZONE_INFORMATION, EnumDynamicTimeZoneInformation, SystemTimeToTzSpecificLocalTimeEx};
use windows::Win32::Foundation::FreeLibrary;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::core::{PCWSTR, s, w};

pub fn unix() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub fn now() -> SYSTEMTIME {
    unsafe { GetLocalTime() }
}

pub fn minute() -> u32 {
    let t = now();
    t.wHour as u32 * 60 + t.wMinute as u32
}

pub fn minute_at(shift: i32) -> u32 {
    let t = unsafe { GetSystemTime() };
    (t.wHour as i32 * 60 + t.wMinute as i32 + shift / 60).rem_euclid(1440) as u32
}

pub fn stamp() -> String {
    let t = now();
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

static TONGUE: RwLock<Option<Vec<u16>>> = RwLock::new(None);

pub fn speak(locale: Option<&str>) -> bool {
    let (mut now, new) = (TONGUE.write().unwrap_or_else(|e| e.into_inner()), locale.map(wide));
    let changed = *now != new;
    *now = new;
    changed
}

pub fn date(t: &SYSTEMTIME, format: &str) -> String {
    let own = TONGUE.read().unwrap_or_else(|e| e.into_inner());
    shaped(t, if format.contains("MMM") { crate::lang::tr(format) } else { format }, own.as_deref())
}

pub fn month(name: &str) -> Option<i32> {
    month_in(name, TONGUE.read().unwrap_or_else(|e| e.into_inner()).as_deref())
}

pub fn month_in(name: &str, locale: Option<&[u16]>) -> Option<i32> {
    let name = name.trim_end_matches('.');
    let own = |m: i32| {
        let t = system(days(2001, m, 1));
        let after = shaped(&t, "d MMMM", locale);
        [shaped(&t, "MMMM", locale), after.trim_start_matches(|c: char| !c.is_alphabetic()).into()]
    };
    (1..=12).find(|m| own(*m).iter().any(|n| n.to_lowercase().starts_with(name)))
}

fn shaped(t: &SYSTEMTIME, format: &str, locale: Option<&[u16]>) -> String {
    let f = wide(format);
    let mut buf = [0u16; 96];
    let n = unsafe { GetDateFormatEx(PCWSTR(locale.map_or(std::ptr::null(), |l| l.as_ptr())), ENUM_DATE_FORMATS_FLAGS(0), Some(t), PCWSTR(f.as_ptr()), Some(&mut buf), PCWSTR::null()) };
    if n > 0 { from_wide(&buf) } else { String::new() }
}

pub fn time(t: &SYSTEMTIME, hours24: bool, seconds: bool) -> String {
    let s = if seconds { format!(":{:02}", t.wSecond) } else { String::new() };
    if hours24 {
        format!("{:02}:{:02}{s}", t.wHour, t.wMinute)
    } else {
        format!("{}:{:02}{s} {}", (t.wHour + 11) % 12 + 1, t.wMinute, if t.wHour < 12 { "AM" } else { "PM" })
    }
}

pub fn days(y: i32, m: i32, d: i32) -> i32 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

pub fn civil(z: i32) -> (i32, i32, i32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    (yoe + era * 400 + (m <= 2) as i32, m, d)
}

pub fn weekday(days: i32) -> i32 {
    (days + 4).rem_euclid(7)
}

pub fn week(day: i32) -> i32 {
    let thursday = day - (weekday(day) + 6) % 7 + 3;
    let (y, ..) = civil(thursday);
    (thursday - days(y, 1, 1)) / 7 + 1
}

pub fn system(days: i32) -> SYSTEMTIME {
    let (y, m, d) = civil(days);
    SYSTEMTIME { wYear: y as u16, wMonth: m as u16, wDay: d as u16, wDayOfWeek: weekday(days) as u16, ..Default::default() }
}

pub fn today() -> i32 {
    let t = now();
    days(t.wYear as i32, t.wMonth as i32, t.wDay as i32)
}

pub fn parse_date(s: &str) -> Option<i32> {
    let mut it = s.trim().split('-').map(|p| p.parse::<i32>().ok());
    let (y, m, d) = (it.next()??, it.next()??, it.next()??);
    ((1..=9999).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d)).then(|| days(y, m, d))
}

const ZONES: &[(&str, &str)] = &[
    ("Amsterdam", "W. Europe Standard Time"),
    ("Anchorage", "Alaskan Standard Time"),
    ("Athens", "GTB Standard Time"),
    ("Auckland", "New Zealand Standard Time"),
    ("Bangkok", "SE Asia Standard Time"),
    ("Beijing", "China Standard Time"),
    ("Berlin", "W. Europe Standard Time"),
    ("Bogot\u{E1}", "SA Pacific Standard Time"),
    ("Brisbane", "E. Australia Standard Time"),
    ("Buenos Aires", "Argentina Standard Time"),
    ("Cairo", "Egypt Standard Time"),
    ("Cape Town", "South Africa Standard Time"),
    ("Chicago", "Central Standard Time"),
    ("Copenhagen", "Romance Standard Time"),
    ("Delhi", "India Standard Time"),
    ("Denver", "Mountain Standard Time"),
    ("Dhaka", "Bangladesh Standard Time"),
    ("Dubai", "Arabian Standard Time"),
    ("Dublin", "GMT Standard Time"),
    ("Helsinki", "FLE Standard Time"),
    ("Hong Kong", "China Standard Time"),
    ("Honolulu", "Hawaiian Standard Time"),
    ("Istanbul", "Turkey Standard Time"),
    ("Jakarta", "SE Asia Standard Time"),
    ("Jerusalem", "Israel Standard Time"),
    ("Karachi", "Pakistan Standard Time"),
    ("Kyiv", "FLE Standard Time"),
    ("Lagos", "W. Central Africa Standard Time"),
    ("Lima", "SA Pacific Standard Time"),
    ("Lisbon", "GMT Standard Time"),
    ("London", "GMT Standard Time"),
    ("Los Angeles", "Pacific Standard Time"),
    ("Madrid", "Romance Standard Time"),
    ("Manila", "Singapore Standard Time"),
    ("Mexico City", "Central Standard Time (Mexico)"),
    ("Montreal", "Eastern Standard Time"),
    ("Moscow", "Russian Standard Time"),
    ("Nairobi", "E. Africa Standard Time"),
    ("New York", "Eastern Standard Time"),
    ("Oslo", "W. Europe Standard Time"),
    ("Paris", "Romance Standard Time"),
    ("Perth", "W. Australia Standard Time"),
    ("Prague", "Central Europe Standard Time"),
    ("Riyadh", "Arab Standard Time"),
    ("Rome", "W. Europe Standard Time"),
    ("Santiago", "Pacific SA Standard Time"),
    ("S\u{E3}o Paulo", "E. South America Standard Time"),
    ("Seoul", "Korea Standard Time"),
    ("Shanghai", "China Standard Time"),
    ("Singapore", "Singapore Standard Time"),
    ("Stockholm", "W. Europe Standard Time"),
    ("Sydney", "AUS Eastern Standard Time"),
    ("Taipei", "Taipei Standard Time"),
    ("Tehran", "Iran Standard Time"),
    ("Tokyo", "Tokyo Standard Time"),
    ("Toronto", "Eastern Standard Time"),
    ("Vancouver", "Pacific Standard Time"),
    ("Vienna", "W. Europe Standard Time"),
    ("Warsaw", "Central European Standard Time"),
    ("Zurich", "W. Europe Standard Time"),
    ("UTC", "UTC"),
];

thread_local!(static KNOWN: RefCell<HashMap<&'static str, DYNAMIC_TIME_ZONE_INFORMATION>> = RefCell::default());

fn zone(key: &'static str) -> Option<DYNAMIC_TIME_ZONE_INFORMATION> {
    if let Some(z) = KNOWN.with_borrow(|k| k.get(key).copied()) {
        return Some(z);
    }
    let mut z = DYNAMIC_TIME_ZONE_INFORMATION::default();
    for i in 0..400 {
        if unsafe { EnumDynamicTimeZoneInformation(i, &mut z) } != 0 {
            break;
        }
        let name = from_wide(&z.TimeZoneKeyName);
        if let Some(k) = ZONES.iter().map(|z| z.1).find(|k| *k == name) {
            KNOWN.with_borrow_mut(|known| known.insert(k, z));
        }
    }
    KNOWN.with_borrow(|k| k.get(key).copied())
}

pub fn zone_called(name: &str) -> Option<DYNAMIC_TIME_ZONE_INFORMATION> {
    let city = name.rsplit('/').next().unwrap_or(name).replace('_', " ");
    let own = ZONES.iter().find(|z| name.contains('/') && plain_city(z.0) == plain_city(&city)).map(|z| z.1.to_string());
    let key = own.or_else(|| name.contains('/').then(|| windows_zone(name)).flatten()).unwrap_or_else(|| name.into());
    let mut z = DYNAMIC_TIME_ZONE_INFORMATION::default();
    for i in 0..400 {
        if unsafe { EnumDynamicTimeZoneInformation(i, &mut z) } != 0 {
            return None;
        }
        if from_wide(&z.TimeZoneKeyName) == key {
            return Some(z);
        }
    }
    None
}

fn plain_city(name: &str) -> String {
    name.replace('\u{E1}', "a").replace('\u{E3}', "a").to_lowercase()
}

fn windows_zone(name: &str) -> Option<String> {
    type Find = unsafe extern "C" fn(*const u16, i32, *mut u16, i32, *mut i32) -> i32;
    let (id, mut out, mut state) = (wide(name), [0u16; 128], 0i32);
    unsafe {
        let icu = LoadLibraryExW(w!("icu.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let n = GetProcAddress(icu, s!("ucal_getWindowsTimeZoneID")).map(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, Find>(f)(id.as_ptr(), -1, out.as_mut_ptr(), 128, &mut state));
        let _ = FreeLibrary(icu);
        (n? > 0 && state <= 0).then(|| from_wide(&out))
    }
}

pub fn words(hour: u16, minute: u16) -> String {
    const HOURS: [&str; 12] = ["twelve", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven"];
    const PARTS: [&str; 7] = ["", "five", "ten", "quarter", "twenty", "twenty-five", "half"];
    let step = (minute + 2) / 5;
    let hour = (hour + (step > 6) as u16) % 24;
    let name = match hour {
        0 => "midnight",
        12 => "noon",
        h => HOURS[h as usize % 12],
    };
    let line = match step {
        0 | 12 if hour % 12 == 0 => name.to_string(),
        0 | 12 => format!("{name} o'clock"),
        1..=6 => format!("{} past {name}", PARTS[step as usize]),
        _ => format!("{} to {name}", PARTS[12 - step as usize]),
    };
    line[..1].to_uppercase() + &line[1..]
}

pub fn cities() -> impl Iterator<Item = &'static str> {
    ZONES.iter().map(|z| z.0)
}

pub fn there(city: &str) -> Option<SYSTEMTIME> {
    let key = ZONES.iter().find(|z| z.0 == city)?.1;
    let (z, utc, mut local) = (zone(key)?, unsafe { GetSystemTime() }, SYSTEMTIME::default());
    unsafe { SystemTimeToTzSpecificLocalTimeEx(Some(&z), &utc, &mut local) }.ok()?;
    Some(local)
}

fn since_2000(t: &SYSTEMTIME) -> f64 {
    let noon = days(2000, 1, 1) as f64 + 0.5;
    days(t.wYear as i32, t.wMonth as i32, t.wDay as i32) as f64 + (t.wHour as f64 * 60.0 + t.wMinute as f64) / 1440.0 - noon
}

fn moon_at(d: f64) -> f64 {
    let s = |x: f64| x.to_radians().sin();
    let (apart, sun, moon) = (297.8501921 + 12.19074911 * d, 357.5291092 + 0.98560028 * d, 134.9633964 + 13.06499295 * d);
    let bend = 6.289 * s(moon) - 2.1 * s(sun) + 1.274 * s(2.0 * apart - moon) + 0.658 * s(2.0 * apart) + 0.214 * s(2.0 * moon) + 0.11 * s(apart);
    ((apart + bend) / 360.0).rem_euclid(1.0)
}

pub struct Moon {
    pub phase: f32,
    pub name: &'static str,
    pub full_in: i32,
}

pub fn moon() -> Moon {
    moon_on(since_2000(&unsafe { GetSystemTime() }))
}

fn moon_on(d: f64) -> Moon {
    let phase = moon_at(d);
    let name = match phase {
        p if !(0.02..=0.98).contains(&p) => "New moon",
        p if p < 0.23 => "Waxing crescent",
        p if p < 0.27 => "First quarter",
        p if p < 0.48 => "Waxing gibbous",
        p if p <= 0.52 => "Full moon",
        p if p < 0.73 => "Waning gibbous",
        p if p < 0.77 => "Last quarter",
        _ => "Waning crescent",
    };
    let hours = (0..31 * 24).find(|h| moon_at(d + *h as f64 / 24.0) < 0.5 && moon_at(d + (*h + 1) as f64 / 24.0) >= 0.5).unwrap_or(0);
    Moon { phase: phase as f32, name, full_in: if name == "Full moon" { 0 } else { (hours + 12) / 24 } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moons_on_known_nights() {
        let at = |y, m, d, h: f64| days(y, m, d) as f64 + h / 24.0 - days(2000, 1, 1) as f64 - 0.5;
        assert_eq!(moon_on(at(2026, 12, 24, 1.5)).name, "Full moon");
        assert_eq!(moon_on(at(2026, 8, 12, 17.6)).name, "New moon");
        assert_eq!(moon_on(at(2026, 12, 14, 1.5)).full_in, 10);
    }

    #[test]
    fn days_and_back() {
        for d in [-800_000, -1, 0, 59, 11_016, 20_814, 400_000] {
            let (y, m, dd) = civil(d);
            assert_eq!(days(y, m, dd), d);
        }
        assert_eq!(weekday(days(2026, 12, 27)), 0);
        assert_eq!([(2026, 1, 1), (2026, 12, 29), (2027, 1, 1), (2027, 1, 4), (2024, 12, 30)].map(|(y, m, d)| week(days(y, m, d))), [1, 53, 53, 1, 1]);
    }

    #[test]
    fn tells_the_time_in_words() {
        for (h, m, s) in [(2, 30, "Half past two"), (14, 43, "Quarter to three"), (23, 58, "Midnight"), (12, 0, "Noon"), (9, 1, "Nine o'clock"), (11, 35, "Twenty-five to noon"), (0, 10, "Ten past midnight")] {
            assert_eq!(words(h, m), s);
        }
    }

    #[test]
    fn every_offered_city_has_a_zone() {
        let def = crate::catalog::find("world").unwrap();
        let crate::catalog::Input::Choice(cities) = def.settings[0].input else { panic!() };
        assert!(cities.iter().all(|c| ZONES.iter().any(|z| z.0 == *c)));
        assert_eq!(cities.len(), ZONES.len());
        let lost: Vec<_> = cities.iter().filter(|c| there(c).is_none()).collect();
        assert!(lost.is_empty(), "{lost:?}");
    }
}
