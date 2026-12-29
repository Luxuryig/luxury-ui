use crate::lang::fill;
use crate::gfx::Color;
use crate::win::clock;

pub fn color(q: &str) -> Option<(Color, [String; 3])> {
    let (r, g, b) = if let Some(hex) = q.strip_prefix('#') {
        let v = u32::from_str_radix(hex, 16).ok()?;
        match hex.len() {
            3 => ((v >> 8 & 15) * 17, (v >> 4 & 15) * 17, (v & 15) * 17),
            6 => (v >> 16, v >> 8 & 255, v & 255),
            _ => return None,
        }
    } else {
        let parts: Vec<u32> = q.strip_prefix("rgb")?.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).map(|p| p.parse().unwrap_or(999)).collect();
        match parts[..] {
            [r, g, b] if r.max(g).max(b) < 256 => (r, g, b),
            _ => return None,
        }
    };
    let c = Color::rgb(r << 16 | g << 8 | b);
    let (h, s, l) = hsl(c);
    Some((c, [c.to_hex(), format!("rgb({r}, {g}, {b})"), format!("hsl({h:.0}, {:.0}%, {:.0}%)", s * 100.0, l * 100.0)]))
}

fn hsl(c: Color) -> (f32, f32, f32) {
    let (max, min) = (c.r.max(c.g).max(c.b), c.r.min(c.g).min(c.b));
    let (l, d) = ((max + min) / 2.0, max - min);
    if d == 0.0 {
        return (0.0, 0.0, l);
    }
    let turn = if max == c.r {
        (c.g - c.b) / d
    } else if max == c.g {
        (c.b - c.r) / d + 2.0
    } else {
        (c.r - c.g) / d + 4.0
    };
    ((turn * 60.0).rem_euclid(360.0).round() % 360.0, d / (1.0 - (2.0 * l - 1.0).abs()), l)
}

pub fn times(q: &str, hours24: bool) -> Vec<(String, String)> {
    let Some(place) = q.strip_prefix("time").filter(|r| r.is_empty() || r.starts_with(' ')) else { return Vec::new() };
    let place = place.trim();
    let place = place.strip_prefix("in ").unwrap_or(place).trim();
    let plain = |name: &str| name.to_lowercase().replace(['\u{E1}', '\u{E3}'], "a");
    let here = clock::now().wDay;
    clock::cities()
        .filter(|c| plain(c).split(' ').any(|w| w.starts_with(place)) || plain(c).starts_with(place))
        .filter_map(|c| Some((c, clock::there(c)?)))
        .map(|(c, t)| {
            let day = if t.wDay == here { String::new() } else { format!(", {}", clock::date(&t, "dddd")) };
            (fill("It's {} in {}", &[&clock::time(&t, hours24, false), c]) + &day, clock::time(&t, hours24, false))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_in_every_spelling() {
        let (_, all) = color("#ff8800").unwrap();
        assert_eq!(all, ["#FF8800", "rgb(255, 136, 0)", "hsl(32, 100%, 50%)"]);
        assert_eq!(color("#f80").unwrap().1, all);
        assert_eq!(color("rgb(255, 136, 0)").unwrap().1, all);
        assert!(color("rgb 300 1 1").is_none() && color("#12").is_none() && color("red").is_none());
    }

    #[test]
    fn finds_a_city_by_any_word() {
        assert_eq!(times("time in york", true).len(), 1);
        assert_eq!(times("time sao", true).len(), 1);
        assert!(times("timer", true).is_empty());
    }
}
