const UNITS: &[(&str, u8, f64)] = &[
    ("mm", 0, 0.001),
    ("cm", 0, 0.01),
    ("m", 0, 1.0),
    ("km", 0, 1000.0),
    ("in", 0, 0.0254),
    ("inch", 0, 0.0254),
    ("inches", 0, 0.0254),
    ("ft", 0, 0.3048),
    ("feet", 0, 0.3048),
    ("yd", 0, 0.9144),
    ("mi", 0, 1609.344),
    ("miles", 0, 1609.344),
    ("mg", 1, 0.001),
    ("g", 1, 1.0),
    ("kg", 1, 1000.0),
    ("oz", 1, 28.349_523_125),
    ("lb", 1, 453.592_37),
    ("lbs", 1, 453.592_37),
    ("ml", 2, 0.001),
    ("l", 2, 1.0),
    ("cup", 2, 0.236_588_236_5),
    ("cups", 2, 0.236_588_236_5),
    ("floz", 2, 0.029_573_529_562_5),
    ("gal", 2, 3.785_411_784),
    ("kb", 3, 1.0),
    ("mb", 3, 1024.0),
    ("gb", 3, 1_048_576.0),
    ("tb", 3, 1_073_741_824.0),
    ("kmh", 4, 1.0),
    ("km/h", 4, 1.0),
    ("mph", 4, 1.609_344),
    ("s", 5, 1.0),
    ("sec", 5, 1.0),
    ("min", 5, 60.0),
    ("h", 5, 3600.0),
    ("hours", 5, 3600.0),
    ("days", 5, 86_400.0),
    ("weeks", 5, 604_800.0),
];

fn temperature(v: f64, from: &str, to: &str) -> Option<f64> {
    let kelvin = match from {
        "c" => v + 273.15,
        "f" => (v - 32.0) / 1.8 + 273.15,
        "k" => v,
        _ => return None,
    };
    match to {
        "c" => Some(kelvin - 273.15),
        "f" => Some((kelvin - 273.15) * 1.8 + 32.0),
        "k" => Some(kelvin),
        _ => None,
    }
}

pub fn convert(text: &str) -> Option<String> {
    let text = super::calc::plain(&text.trim().replace('\u{B0}', ""));
    let (left, to) = text.rsplit_once(" to ").or_else(|| text.rsplit_once(" in "))?;
    let (left, to) = (left.trim(), to.trim());
    let split = left.find(|c: char| !c.is_ascii_digit() && !matches!(c, '.' | '-'))?;
    let (v, from) = (left[..split].parse::<f64>().ok()?, left[split..].trim());
    let find = |name: &str| UNITS.iter().find(|u| u.0 == name);
    let out = match (find(from), find(to)) {
        (Some(a), Some(b)) if a.1 == b.1 => v * a.2 / b.2,
        _ => temperature(v, from, to)?,
    };
    let s = if out != 0.0 && out.abs() < 0.01 { format!("{out:.6}") } else { format!("{out:.2}") };
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { &s };
    Some(format!("{s} {}", if to.len() == 1 && "cfk".contains(to) { to.to_uppercase() } else { to.into() }))
}

#[cfg(test)]
mod tests {
    use super::convert;

    #[test]
    fn converts_common_units() {
        assert_eq!(convert("10 km to mi").as_deref(), Some("6.21 mi"));
        assert_eq!(convert("5 ft in in").as_deref(), Some("60 in"));
        assert_eq!(convert("20c to f").as_deref(), Some("68 F"));
        assert_eq!(convert("1 gb to mb").as_deref(), Some("1024 mb"));
        assert_eq!(convert("1,000 km to mi").as_deref(), Some("621.37 mi"));
        assert_eq!(convert("1,5 km to m").as_deref(), Some("1500 m"));
    }

    #[test]
    fn leaves_other_text_alone() {
        assert_eq!(convert("10 km to kg"), None);
        assert_eq!(convert("back to school"), None);
        assert_eq!(convert("notes in word"), None);
    }
}
