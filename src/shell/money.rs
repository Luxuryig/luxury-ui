use super::calc;
use crate::win::rates::Rates;

const NAMES: &[(&str, &[&str])] = &[
    ("EUR", &["euro", "euros", "\u{20AC}"]),
    ("USD", &["dollar", "dollars", "$", "us$"]),
    ("GBP", &["pound", "pounds", "\u{A3}", "sterling", "quid"]),
    ("JPY", &["yen", "\u{A5}"]),
    ("ILS", &["shekel", "shekels", "nis", "\u{20AA}"]),
    ("CHF", &["franc", "francs"]),
    ("CNY", &["yuan", "rmb"]),
    ("INR", &["rupee", "rupees", "\u{20B9}"]),
    ("KRW", &["won", "\u{20A9}"]),
    ("TRY", &["lira", "\u{20BA}"]),
    ("PLN", &["zloty", "z\u{142}"]),
    ("BRL", &["real", "reais", "r$"]),
    ("MXN", &["peso", "pesos"]),
    ("SEK", &["krona", "kronor"]),
    ("NOK", &["krone", "kroner"]),
    ("CZK", &["koruna", "k\u{10D}"]),
    ("HUF", &["forint"]),
    ("RON", &["leu", "lei"]),
    ("THB", &["baht", "\u{E3F}"]),
    ("ZAR", &["rand"]),
    ("PHP", &["\u{20B1}"]),
    ("IDR", &["rupiah"]),
    ("MYR", &["ringgit"]),
    ("CAD", &[]),
    ("AUD", &[]),
    ("NZD", &[]),
    ("SGD", &[]),
    ("HKD", &[]),
    ("DKK", &[]),
    ("ISK", &[]),
    ("BGN", &[]),
];

pub struct Question {
    amount: f64,
    from: &'static str,
    to: Option<&'static str>,
}

pub fn code(word: &str) -> Option<&'static str> {
    let word = word.trim();
    NAMES.iter().find(|n| n.0.eq_ignore_ascii_case(word) || n.1.contains(&word)).map(|n| n.0)
}

pub fn ask(q: &str) -> Option<Question> {
    let q = calc::plain(q.trim());
    let (left, to) = match [" to ", " in ", " as "].iter().find_map(|w| q.rsplit_once(w)) {
        Some((left, to)) => (left, Some(code(to)?)),
        None => (q.as_str(), None),
    };
    let left = left.trim();
    let start = left.find(|c: char| c.is_ascii_digit())?;
    let rest = &left[start..];
    let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(rest.len());
    let amount = rest[..end].parse::<f64>().ok().filter(|v| *v < 1e12)?;
    let (before, after) = (left[..start].trim(), rest[end..].trim());
    let from = code(if before.is_empty() { after } else if after.is_empty() { before } else { return None })?;
    Some(Question { amount, from, to })
}

pub fn amount(text: &str) -> Option<f64> {
    let mut t: String = text.chars().filter(|c| !c.is_whitespace() && !matches!(c, '\'' | '\u{2019}')).collect();
    let many = |t: &str, c: char| t.matches(c).count() > 1;
    match (t.rfind('.'), t.rfind(',')) {
        (Some(dot), Some(comma)) if dot < comma => t = t.replace('.', "").replace(',', "."),
        (Some(_), Some(_)) => t = t.replace(',', ""),
        (Some(_), None) if many(&t, '.') => t = t.replace('.', ""),
        (None, Some(_)) if many(&t, ',') => t = t.replace(',', ""),
        _ => t = super::calc::plain(&t),
    }
    t.parse::<f64>().ok().filter(|a| *a > 0.0 && *a < 1e12)
}

pub fn spell(v: f64) -> String {
    let small = if v > 0.0 && v < 0.1 { (2 - v.log10().floor() as i32).clamp(4, 12) as usize } else { 2 };
    let whole = format!("{v:.small$}");
    let (int, part) = whole.split_once('.').unwrap_or((&whole, "00"));
    let mut out = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if part.bytes().all(|b| b == b'0') { out } else { format!("{out}.{part}") }
}

pub fn answer(q: &Question, rates: &Rates, home: &str) -> Vec<String> {
    let mut to: Vec<&str> = match q.to {
        Some(t) => vec![t],
        None => vec![home, "USD", "EUR", "GBP"],
    };
    let mut seen = Vec::new();
    to.retain(|t| (q.to.is_some() || *t != q.from) && !seen.contains(t) && { seen.push(*t); true });
    let Some(from) = rates.of(q.from) else { return Vec::new() };
    to.into_iter().filter_map(|t| Some(format!("{} {t}", spell(q.amount / from * rates.of(t)?)))).collect()
}

impl Question {
    pub fn words(&self) -> String {
        format!("{} {}", spell(self.amount), self.from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_in_plain_words() {
        let rates = Rates { day: "2026-12-29".into(), at: 0, per: vec![("USD".into(), 1.25), ("GBP".into(), 0.8), ("JPY".into(), 170.0)] };
        let say = |q: &str| ask(q).map(|a| answer(&a, &rates, "USD"));
        assert_eq!(say("100 usd to eur"), Some(vec!["80 EUR".into()]));
        assert_eq!(say("$1,250.50 in pounds"), Some(vec!["800.32 GBP".into()]));
        assert_eq!(say("10000\u{20AC} to yen"), Some(vec!["1,700,000 JPY".into()]));
        assert_eq!(say("5 eur"), Some(vec!["6.25 USD".into(), "4 GBP".into()]));
        assert_eq!(say("5 eur to ils"), Some(Vec::new()));
        for q in ["10 km to mi", "100", "usd", "usd to eur", "5 pounds to kg", "$5 usd to eur", "5 in 6", "1 eur to the moon"] {
            assert!(ask(q).is_none(), "{q}");
        }
    }

    #[test]
    fn amounts_are_read_the_way_people_write_them() {
        for (text, v) in [("1", 1.0), ("1,000", 1000.0), ("1 000", 1000.0), ("1,250.50", 1250.5), ("1.250,50", 1250.5), ("1.250.000", 1_250_000.0), ("12,5", 12.5), ("0.5", 0.5), ("1'000", 1000.0)] {
            assert_eq!(amount(text), Some(v), "{text}");
        }
        assert!(["", "0", "-5", "many", "1e40"].iter().all(|t| amount(t).is_none()));
        assert_eq!((spell(0.000051).as_str(), spell(0.05).as_str(), spell(1234.5).as_str(), spell(0.0).as_str()), ("0.0000510", "0.0500", "1,234.50", "0"));
    }
}
