use super::web;
use crate::store;
use serde::{Deserialize, Serialize};
use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_SINTLSYMBOL};
use windows::core::PCWSTR;

pub const FRESH: u64 = 6 * 3600;

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Rates {
    pub day: String,
    pub at: u64,
    pub per: Vec<(String, f64)>,
}

impl Rates {
    pub fn of(&self, code: &str) -> Option<f64> {
        if code == "EUR" { Some(1.0) } else { self.per.iter().find(|p| p.0 == code).map(|p| p.1) }
    }
}

fn read(text: &str, at: u64) -> Option<Rates> {
    let inside = |from: &str, key: &str| from.split_once(key)?.1.split_once('\'').map(|v| v.0.to_string());
    let day = inside(text, "time='").filter(|d| super::clock::parse_date(d).is_some())?;
    let per: Vec<(String, f64)> = text
        .split("<Cube ")
        .filter_map(|c| Some((inside(c, "currency='")?, inside(c, "rate='")?.parse::<f64>().ok()?)))
        .filter(|(code, rate)| code.len() == 3 && rate.is_finite() && *rate > 0.0)
        .take(100)
        .collect();
    (!per.is_empty()).then_some(Rates { day, at, per })
}

pub fn today(now: u64) -> Option<Rates> {
    let file = store::root().join("rates.json");
    let old = store::read_json::<Rates>(&file);
    if old.as_ref().is_some_and(|r| now.saturating_sub(r.at) < FRESH) {
        return old;
    }
    let new = web::get("www.ecb.europa.eu", "/stats/eurofxref/eurofxref-daily.xml", 64 << 10).inspect_err(|e| store::log("rates", e)).ok();
    let Some(new) = new.and_then(|b| read(&String::from_utf8_lossy(&b), now)) else { return old };
    if let Err(e) = store::write_json(&file, &new) {
        store::log("rates", e);
    }
    Some(new)
}

pub fn sample() -> Rates {
    Rates { day: "2026-12-29".into(), at: 0, per: vec![("USD".into(), 1.0662), ("GBP".into(), 0.83415), ("JPY".into(), 173.57)] }
}

pub fn home() -> String {
    let mut b = [0u16; 9];
    unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_SINTLSYMBOL, Some(&mut b)) };
    super::from_wide(&b).chars().take(3).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_the_daily_file() {
        let r = super::read("<Cube><Cube time='2026-12-29'><Cube currency='USD' rate='1.0662'/><Cube currency='JPY' rate='173.57'/><Cube currency='BAD' rate='x'/></Cube></Cube>", 5).unwrap();
        assert_eq!((r.day.as_str(), r.per.len(), r.of("USD"), r.of("EUR"), r.of("BAD")), ("2026-12-29", 2, Some(1.0662), Some(1.0), None));
        assert!(super::read("<html>not today</html>", 5).is_none());
    }
}
