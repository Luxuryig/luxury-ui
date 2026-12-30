use crate::model::Module;

pub type Design = (&'static str, &'static [(&'static str, &'static str)]);

pub fn of(kind: &str) -> &'static [Design] {
    match kind {
        "clock" => &[
            ("Big and light", &[("face", "Digital"), ("size", "110"), ("weight", "Light"), ("stack", "Stacked"), ("date", "Long")]),
            ("Bold", &[("face", "Digital"), ("size", "88"), ("weight", "Bold"), ("stack", "Stacked"), ("date", "Short")]),
            ("In one line", &[("face", "Digital"), ("size", "30"), ("weight", "SemiBold"), ("stack", "Side by side"), ("date", "Long")]),
            ("Glass", &[("face", "Glass"), ("size", "150"), ("weight", "Bold"), ("stack", "Stacked"), ("date", "Long")]),
            ("Hands", &[("face", "Analog"), ("size", "140"), ("stack", "Stacked"), ("date", "Hidden")]),
            ("In words", &[("face", "Words"), ("size", "40"), ("stack", "Stacked"), ("date", "Hidden")]),
            ("Flip", &[("face", "Flip"), ("size", "84"), ("stack", "Stacked"), ("date", "Hidden")]),
            ("Poster", &[("face", "Poster"), ("size", "90"), ("stack", "Stacked"), ("date", "Long")]),
        ],
        "weather" => &[
            ("The next hours", &[("layout", "Hours"), ("tone", "Colour"), ("forecast", "false")]),
            ("Square", &[("layout", "Square"), ("tone", "Colour"), ("forecast", "false")]),
            ("The next days", &[("layout", "Line"), ("forecast", "true"), ("size", "32")]),
            ("Just now", &[("layout", "Line"), ("forecast", "false"), ("size", "40")]),
        ],
        "media" => &[
            ("Wide", &[("layout", "Wide"), ("hide", "false")]),
            ("Player", &[("layout", "Player"), ("hide", "false")]),
            ("Card", &[("layout", "Card"), ("hide", "false"), ("width", "200")]),
            ("Cover", &[("layout", "Tile"), ("hide", "false")]),
        ],
        "calendar" => &[
            ("Whole month", &[("layout", "Full"), ("cell", "34")]),
            ("Small month", &[("layout", "Compact"), ("cell", "24")]),
            ("Only today", &[("layout", "Day")]),
        ],
        "visualizer" => &[
            ("Bars", &[("style", "Bars"), ("width", "440"), ("height", "96"), ("bars", "48")]),
            ("Mirror", &[("style", "Mirror"), ("width", "600"), ("height", "120"), ("bars", "64")]),
            ("Wave", &[("style", "Wave"), ("width", "520"), ("height", "110"), ("bars", "40")]),
            ("Circle", &[("style", "Circle"), ("height", "240"), ("width", "260"), ("bars", "64")]),
        ],
        "monitor" => &[
            ("Filled graph", &[("style", "Filled graph"), ("width", "300"), ("label", "true")]),
            ("Graph", &[("style", "Graph"), ("width", "240"), ("label", "true")]),
            ("Ring", &[("style", "Ring"), ("width", "110"), ("label", "true")]),
            ("Bar", &[("style", "Bar"), ("width", "240"), ("label", "true")]),
        ],
        "progress" => &[
            ("Bar", &[("style", "Bar"), ("width", "260")]),
            ("Ring", &[("style", "Ring"), ("width", "110")]),
            ("Dots", &[("style", "Dots"), ("width", "420")]),
        ],
        "timer" => &[("Large", &[("size", "72")]), ("Small", &[("size", "32")])],
        "todo" => &[("Roomy", &[("size", "18"), ("more", "true")]), ("Small", &[("size", "14"), ("more", "false")])],
        "greeting" => &[("Large", &[("size", "48"), ("weight", "Light")]), ("Small", &[("size", "24"), ("weight", "SemiBold")])],
        "text" => &[("Title", &[("size", "72"), ("weight", "Bold"), ("color", "Text")]), ("In your colour", &[("size", "48"), ("weight", "SemiBold"), ("color", "Accent")]), ("Quiet", &[("size", "20"), ("weight", "Regular"), ("color", "Muted")])],
        "moon" => &[("Large", &[("size", "180")]), ("Small", &[("size", "80")])],
        "countdown" => &[("Large", &[("size", "96")]), ("Small", &[("size", "40")])],
        _ => &[],
    }
}

pub fn wear(m: &mut Module, d: &Design) {
    d.1.iter().for_each(|(k, v)| m.set(k, v));
}

pub fn worn(m: &Module, d: &Design) -> bool {
    d.1.iter().all(|(k, v)| m.str(k) == *v || m.num(k) == v.parse().unwrap_or(f32::NAN))
}

pub fn first(key: &str) -> bool {
    let known = [
        "pinned", "apps", "text", "items", "city", "first", "second", "third", "fourth", "title", "date", "name", "target", "label", "link", "path", "place", "codes", "amount", "mine", "minutes", "metric", "face", "layout", "style", "size", "icon", "count", "show", "span",
        "mode", "by", "opens", "depth", "cell", "code",
    ];
    known.contains(&key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{self, Input};

    #[test]
    fn designs_only_use_settings_that_exist() {
        for d in catalog::ALL {
            for (name, set) in of(d.kind) {
                for (k, v) in *set {
                    let s = d.settings.iter().find(|s| s.key == *k).unwrap_or_else(|| panic!("{} {name}: {k}", d.kind));
                    let fits = match s.input {
                        Input::Choice(o) => o.contains(v),
                        Input::Slider { min, max, .. } => v.parse::<f32>().is_ok_and(|n| (min..=max).contains(&n)),
                        Input::Toggle => matches!(*v, "true" | "false"),
                        _ => false,
                    };
                    assert!(fits, "{} {name}: {k} = {v}", d.kind);
                }
            }
        }
    }
}
