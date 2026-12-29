use super::{clock, web};
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Weather {
    pub place: String,
    pub celsius: f32,
    pub code: u32,
    pub day: bool,
    pub ahead: Vec<Day>,
    pub hours: Vec<Hour>,
    pub today: Option<(f32, f32)>,
    pub sun: Option<(u32, u32)>,
    pub shift: i32,
    pub at: i64,
    pub air: Option<Air>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Air {
    pub feels: f32,
    pub wind: f32,
    pub damp: u32,
    pub rain: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hour {
    pub hour: u32,
    pub code: u32,
    pub celsius: f32,
    pub day: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    pub name: &'static str,
    pub code: u32,
    pub high: f32,
    pub low: f32,
}

fn weekday(date: &str) -> Option<&'static str> {
    let n = clock::weekday(clock::parse_date(date)?);
    Some(["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][n as usize])
}

fn ahead(daily: &Value) -> Option<Vec<Day>> {
    let list = |k: &str| daily.get(k).and_then(Value::as_array);
    let (dates, codes, highs, lows) = (list("time")?, list("weather_code")?, list("temperature_2m_max")?, list("temperature_2m_min")?);
    let days = dates.iter().zip(codes).zip(highs).zip(lows).skip(1);
    days.map(|(((t, c), h), l)| Some(Day { name: weekday(t.as_str()?)?, code: c.as_u64()? as u32, high: h.as_f64()? as f32, low: l.as_f64()? as f32 })).collect()
}

fn minute(stamp: &str) -> Option<u32> {
    let (h, m) = stamp.split_once('T')?.1.split_once(':')?;
    let (h, m) = (h.parse::<u32>().ok()?, m.get(..2)?.parse::<u32>().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

fn hours(hourly: &Value) -> Option<Vec<Hour>> {
    let list = |k: &str| hourly.get(k).and_then(Value::as_array);
    let all = list("time")?.iter().zip(list("weather_code")?).zip(list("temperature_2m")?).zip(list("is_day")?);
    all.map(|(((t, c), d), s)| Some(Hour { hour: minute(t.as_str()?)? / 60, code: c.as_u64()? as u32, celsius: d.as_f64()? as f32, day: s.as_u64()? == 1 })).collect()
}

fn air(all: &Value) -> Option<Air> {
    let now = |k: &str| all.get("current")?.get(k)?.as_f64().map(|v| v as f32);
    let rain = all.get("daily").and_then(|d| d.get("precipitation_probability_max")?.get(0)?.as_f64()).map(|v| v.round() as u32);
    Some(Air { feels: now("apparent_temperature")?, wind: now("wind_speed_10m")?, damp: now("relative_humidity_2m")?.round() as u32, rain })
}

fn sun(daily: &Value) -> Option<(u32, u32)> {
    let first = |k: &str| minute(daily.get(k)?.get(0)?.as_str()?);
    let (rise, set) = (first("sunrise")?, first("sunset")?);
    (rise > 0 && rise < set).then_some((rise, set))
}

pub fn escape(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn json(host: &str, path: &str) -> Option<Value> {
    let bytes = web::get(host, path, 1 << 20).inspect_err(|e| crate::store::log("weather", e)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub enum Answer {
    Found(Weather),
    Unknown,
    Offline,
}

fn here() -> Option<Value> {
    let found = json("wttr.in", "/?format=j1")?;
    let area = found.get("nearest_area")?.get(0)?;
    let number = |k: &str| area.get(k)?.as_str()?.parse::<f64>().ok();
    let name = area.get("areaName")?.get(0)?.get("value")?.as_str()?;
    Some(serde_json::json!({"name": name, "latitude": number("latitude")?, "longitude": number("longitude")?}))
}

pub fn fetch(city: &str) -> Answer {
    if city.eq_ignore_ascii_case("auto") {
        return here().and_then(|p| forecast(&p)).map_or(Answer::Offline, Answer::Found);
    }
    let (name, area) = city.split_once(',').unwrap_or((city, ""));
    let area: Vec<String> = area.split(',').map(|a| a.trim().replace('.', "").to_lowercase()).filter(|a| !a.is_empty()).collect();
    let Some(found) = json("geocoding-api.open-meteo.com", &format!("/v1/search?count=20&name={}", escape(name.trim()))) else { return Answer::Offline };
    let places = found.get("results").and_then(Value::as_array).cloned().unwrap_or_default();
    let says = |p: &Value, k: &str, ok: &dyn Fn(&str) -> bool| p.get(k).and_then(Value::as_str).is_some_and(|v| ok(&v.replace('.', "").to_lowercase()));
    let fields = ["admin1", "country", "country_code", "admin2"];
    let exact = |p: &&Value| area.iter().all(|a| fields.iter().any(|k| says(p, k, &|v| named(v, a))));
    let close = |p: &&Value| area.iter().all(|a| fields.iter().any(|k| says(p, k, &|v| named(v, a) || (a.chars().count() > 3 && v.starts_with(a.as_str())))));
    let place = if area.is_empty() { places.first() } else { places.iter().find(exact).or_else(|| places.iter().find(close)) };
    match place {
        Some(place) => forecast(place).map_or(Answer::Offline, Answer::Found),
        None => Answer::Unknown,
    }
}

const SHORT: &[(&str, &str)] = &[
    ("al", "alabama"),
    ("ak", "alaska"),
    ("az", "arizona"),
    ("ar", "arkansas"),
    ("ca", "california"),
    ("co", "colorado"),
    ("ct", "connecticut"),
    ("de", "delaware"),
    ("fl", "florida"),
    ("ga", "georgia"),
    ("hi", "hawaii"),
    ("id", "idaho"),
    ("il", "illinois"),
    ("in", "indiana"),
    ("ia", "iowa"),
    ("ks", "kansas"),
    ("ky", "kentucky"),
    ("la", "louisiana"),
    ("me", "maine"),
    ("md", "maryland"),
    ("ma", "massachusetts"),
    ("mi", "michigan"),
    ("mn", "minnesota"),
    ("ms", "mississippi"),
    ("mo", "missouri"),
    ("mt", "montana"),
    ("ne", "nebraska"),
    ("nv", "nevada"),
    ("nh", "new hampshire"),
    ("nj", "new jersey"),
    ("nm", "new mexico"),
    ("ny", "new york"),
    ("nc", "north carolina"),
    ("nd", "north dakota"),
    ("oh", "ohio"),
    ("ok", "oklahoma"),
    ("or", "oregon"),
    ("pa", "pennsylvania"),
    ("ri", "rhode island"),
    ("sc", "south carolina"),
    ("sd", "south dakota"),
    ("tn", "tennessee"),
    ("tx", "texas"),
    ("ut", "utah"),
    ("vt", "vermont"),
    ("va", "virginia"),
    ("wa", "washington"),
    ("wv", "west virginia"),
    ("wi", "wisconsin"),
    ("wy", "wyoming"),
    ("dc", "washington, dc"),
    ("dc", "district of columbia"),
    ("on", "ontario"),
    ("qc", "quebec"),
    ("bc", "british columbia"),
    ("ab", "alberta"),
    ("mb", "manitoba"),
    ("sk", "saskatchewan"),
    ("ns", "nova scotia"),
    ("nb", "new brunswick"),
    ("nl", "newfoundland and labrador"),
    ("pe", "prince edward island"),
    ("nsw", "new south wales"),
    ("vic", "victoria"),
    ("qld", "queensland"),
    ("wa", "western australia"),
    ("sa", "south australia"),
    ("tas", "tasmania"),
    ("act", "australian capital territory"),
    ("nt", "northern territory"),
    ("uk", "united kingdom"),
    ("usa", "united states"),
    ("uae", "united arab emirates"),
];

fn named(name: &str, asked: &str) -> bool {
    name == asked || SHORT.iter().any(|s| s.0 == asked && s.1 == name)
}

fn forecast(place: &Value) -> Option<Weather> {
    let (lat, lon) = (place.get("latitude")?.as_f64()?, place.get("longitude")?.as_f64()?);
    let now = json("api.open-meteo.com", &format!("/v1/forecast?latitude={lat:.3}&longitude={lon:.3}&current=temperature_2m,weather_code,is_day,apparent_temperature,relative_humidity_2m,wind_speed_10m&hourly=temperature_2m,weather_code,is_day&forecast_hours=24&daily=weather_code,temperature_2m_max,temperature_2m_min,sunrise,sunset,precipitation_probability_max&forecast_days=6&timezone=auto"))?;
    let c = now.get("current")?;
    Some(Weather {
        place: place.get("name")?.as_str()?.into(),
        celsius: c.get("temperature_2m")?.as_f64()? as f32,
        code: c.get("weather_code")?.as_u64()? as u32,
        day: c.get("is_day")?.as_u64()? == 1,
        ahead: now.get("daily").and_then(ahead).unwrap_or_default(),
        hours: now.get("hourly").and_then(hours).unwrap_or_default(),
        today: now.get("daily").and_then(|d| Some((d.get("temperature_2m_max")?.get(0)?.as_f64()? as f32, d.get("temperature_2m_min")?.get(0)?.as_f64()? as f32))),
        sun: now.get("daily").and_then(sun),
        shift: now.get("utc_offset_seconds").and_then(Value::as_i64).unwrap_or(0) as i32,
        at: clock::unix() as i64,
        air: air(&now),
    })
}

fn falls(code: u32) -> Option<&'static str> {
    match code {
        71..=77 | 85 | 86 => Some("Snow"),
        51..=67 | 80..=82 => Some("Rain"),
        95.. => Some("Storm"),
        _ => None,
    }
}

impl Weather {
    fn late(&self, now: i64) -> usize {
        let hour = |t: i64| (t + self.shift as i64).div_euclid(3600);
        if self.at == 0 { 0 } else { (hour(now) - hour(self.at)).max(0) as usize }
    }

    pub fn coming(&self, now: i64) -> &[Hour] {
        &self.hours[self.late(now).min(self.hours.len())..]
    }

    pub fn soon(&self, now: i64) -> Option<(&'static str, u32)> {
        let late = self.late(now);
        let hours = self.coming(now);
        let ahead = || hours.iter().skip(1).take(12);
        if late > 6 {
            return None;
        }
        match falls(if late == 0 { self.code } else { hours.first()?.code }) {
            Some(_) => ahead().find(|h| falls(h.code).is_none()).map(|h| ("Dry", h.hour)),
            None => ahead().find_map(|h| Some((falls(h.code)?, h.hour))),
        }
    }

    pub fn text(&self) -> &'static str {
        match self.code {
            0 => "Clear",
            1 | 2 => "Partly cloudy",
            3 => "Overcast",
            45 | 48 => "Fog",
            51 | 56 => "Light drizzle",
            52..=57 => "Drizzle",
            61 | 66 | 80 => "Light rain",
            65 | 67 | 82 => "Heavy rain",
            61..=67 | 80..=82 => "Rain",
            71 | 85 => "Light snow",
            75 | 86 => "Heavy snow",
            71..=77 => "Snow",
            95.. => "Storm",
            _ => "Fair",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_weekdays() {
        assert_eq!(weekday("2026-12-27"), Some("Sun"));
        assert_eq!(weekday("2024-02-29"), Some("Thu"));
        assert_eq!(weekday("soon"), None);
    }

    #[test]
    fn reads_the_days_after_today() {
        let v = serde_json::json!({"time": ["2026-12-27", "2026-12-28"], "weather_code": [0, 61], "temperature_2m_max": [4.0, 6.5], "temperature_2m_min": [-1.0, 2.0]});
        assert_eq!(ahead(&v), Some(vec![Day { name: "Mon", code: 61, high: 6.5, low: 2.0 }]));
    }

    #[test]
    fn says_when_the_rain_comes_and_goes() {
        let day = |code: u32, codes: &[u32]| Weather { code, hours: codes.iter().zip(20..).map(|(c, h)| Hour { hour: h % 24, code: *c, celsius: 4.0, day: false }).collect(), ..Default::default() };
        assert_eq!(day(2, &[2, 3, 61, 61]).soon(0), Some(("Rain", 22)));
        assert_eq!(day(0, &[0, 0, 1, 3, 71]).soon(0), Some(("Snow", 0)));
        assert_eq!(day(63, &[63, 63, 3]).soon(0), Some(("Dry", 22)));
        let old = Weather { at: 3000, shift: 7200, ..day(2, &[2, 3, 61, 61, 0]) };
        assert_eq!((old.soon(3500), old.soon(3700), old.soon(3600 * 2 + 5), old.soon(3600 * 9)), (Some(("Rain", 22)), Some(("Rain", 22)), Some(("Dry", 0)), None));
        assert_eq!((day(3, &[3, 3, 45]).soon(0), day(61, &[61, 80]).soon(0), day(0, &[]).soon(0)), (None, None, None));
    }

    #[test]
    fn reads_the_hours_and_the_sun() {
        let v = serde_json::json!({"time": ["2026-12-28T22:00", "2026-12-28T23:00"], "weather_code": [3, 0], "temperature_2m": [4.0, 3.5], "is_day": [0, 0]});
        assert_eq!(hours(&v).map(|h| h.iter().map(|h| h.hour).collect::<Vec<_>>()), Some(vec![22, 23]));
        let day = |rise: &str, set: &str| serde_json::json!({"sunrise": [rise], "sunset": [set]});
        assert_eq!(sun(&day("2026-12-28T07:45", "2026-12-28T17:26")), Some((465, 1046)));
        assert_eq!(sun(&day("1970-01-01T00:00", "1970-01-01T00:00")), None);
        assert_eq!(sun(&day("soon", "later")), None);
    }

    #[test]
    fn reads_the_air() {
        let mut v = serde_json::json!({"current": {"apparent_temperature": 1.4, "wind_speed_10m": 14.0, "relative_humidity_2m": 81}, "daily": {"precipitation_probability_max": [60, 20]}});
        assert_eq!(air(&v), Some(Air { feels: 1.4, wind: 14.0, damp: 81, rain: Some(60) }));
        v["daily"] = serde_json::json!({"precipitation_probability_max": [null]});
        assert_eq!(air(&v).map(|a| a.rain), Some(None));
        v["current"] = serde_json::json!({});
        assert_eq!(air(&v), None);
    }

    #[test]
    fn states_and_countries_in_short() {
        assert!(named("texas", "tx") && named("texas", "texas") && named("united kingdom", "uk") && named("de", "de"));
        assert!(!named("mississippi", "mi") && !named("monroe", "mn") && !named("france", "texas"));
    }
}
