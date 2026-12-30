use crate::model::{ArtStyle, PaperMode, Wallpaper};

pub type Mood = (&'static str, &'static str, &'static str, &'static str);

pub const EACH: usize = 6;

pub fn of(style: ArtStyle) -> (u32, &'static [Mood; EACH]) {
    match style {
        ArtStyle::Silk => (7, &[("Rose", "#170C11", "#8C2F4C", "#FFBE94"), ("Ocean", "#061220", "#1F5E8C", "#9FE3F2"), ("Deep green", "#08110C", "#2F5D43", "#CFE3A1"), ("Lavender", "#110E1F", "#5B4A9E", "#E3C7FF"), ("Ember", "#140805", "#A23A17", "#FFC27A"), ("Slate", "#0C0D0F", "#3A4049", "#C9CED6")]),
        ArtStyle::Glow => (12, &[("Dusk", "#140F26", "#5A3FA0", "#FF8FA0"), ("Ocean", "#061826", "#1C6E9C", "#7CF0E0"), ("Coffee", "#0E0D0C", "#5A463A", "#E0B98F"), ("Cream", "#F3E4E4", "#E9A7AE", "#FFD9A8"), ("Lavender", "#EDEAF7", "#B9A8E8", "#FFC9DE"), ("Mint", "#E6F3EE", "#93D1BE", "#FFE9B0")]),
        ArtStyle::Horizon => (9, &[("Sunset", "#1A0A18", "#B23A48", "#FFB37B"), ("Morning", "#0E1830", "#4F7FC0", "#FFE2B0"), ("Midnight", "#05070F", "#22407E", "#A9D0FF"), ("Ember", "#070606", "#A3140C", "#FF7A2F"), ("Lavender", "#120C22", "#6C4BB0", "#FFC2EC"), ("Mint", "#04110F", "#1E7A68", "#D2FFD9")]),
        ArtStyle::Dunes => (8, &[("Sand", "#1C110A", "#A8652F", "#FFDDA0"), ("Dusk", "#07141D", "#1E5570", "#FFB454"), ("Deep green", "#08110D", "#1F5A40", "#D9A94E"), ("Rose", "#1A0C14", "#9A4560", "#FFD0B5"), ("Midnight", "#070914", "#2E3A70", "#C3CCFF"), ("Cream", "#EDE6D6", "#A9B78C", "#F6E3BE")]),
        ArtStyle::Peaks => (31, &[("Golden hour", "#0F0C09", "#5A3517", "#F0B35A"), ("Deep green", "#070C09", "#2C4A38", "#A9D48E"), ("Mist", "#0F161B", "#5E7C8C", "#E4F0F2"), ("Sunset", "#150A18", "#8E3A5E", "#FFB08A"), ("Midnight", "#05070F", "#283C6E", "#D6E4FF"), ("Cherry", "#14070A", "#7E2130", "#FFC0B0")]),
        ArtStyle::Orbit => (3, &[("Mint", "#060909", "#1B6656", "#DDFFE8"), ("Ocean", "#04070F", "#1D4E9A", "#CDE9FF"), ("Ember", "#0A0504", "#9C3A12", "#FFD9A0"), ("Lavender", "#080612", "#5C3FB0", "#F0D4FF"), ("Rose", "#0C0509", "#A03462", "#FFD2DC"), ("Slate", "#070809", "#3E464F", "#F2F5F8")]),
        ArtStyle::City => (5, &[("Dusk", "#0B0A1C", "#4A3E9E", "#FFB489"), ("Sunset", "#2B1B3D", "#C4617A", "#FFD2A1"), ("Midnight", "#05070E", "#1F3157", "#FFE3A0"), ("Neon", "#07060F", "#5A1E8C", "#35F0E0"), ("Mist", "#11171C", "#56707E", "#F3E7CF"), ("Rose", "#150912", "#8E2F5C", "#FFC6D9")]),
        ArtStyle::Aurora => (11, &[("Mint", "#050B18", "#149A78", "#C9A2FF"), ("Ocean", "#040A18", "#1667A8", "#7DF5E6"), ("Rose", "#0A0718", "#8A2F86", "#FFB3C8"), ("Deep green", "#040D0B", "#1F8F4A", "#E9FF9E"), ("Lavender", "#070616", "#5438B8", "#8FE3FF"), ("Winter", "#08111C", "#4C86A8", "#F4FFFF")]),
        ArtStyle::Rain => (23, &[("Neon", "#080711", "#8E1F55", "#FF8F45"), ("Ocean", "#060B14", "#1F4E80", "#8FE6FF"), ("Golden hour", "#0B0906", "#6B4A1E", "#FFD27A"), ("Deep green", "#050B09", "#1F5E4A", "#E2F7A0"), ("Lavender", "#0A0814", "#4E3A92", "#FFB7E6"), ("Slate", "#08090B", "#343C46", "#FFE9C9")]),
        ArtStyle::Contours => (12, &[("Slate", "#0C0F12", "#232C33", "#C07A48"), ("Ocean", "#071420", "#123650", "#6FD3E8"), ("Deep green", "#0A110D", "#1B3326", "#B7D88A"), ("Rose", "#170D12", "#3B1D29", "#F2A0B5"), ("Cream", "#F1EAD8", "#C9CFAE", "#A86A44"), ("Lavender", "#EFEBF6", "#CFC4E6", "#7A5FB5")]),
        ArtStyle::Tide => (6, &[("Moonlight", "#05080F", "#2F4C78", "#F3EBD8"), ("Sunset", "#170A16", "#A5405A", "#FFC79A"), ("Mint", "#04110F", "#2A7A70", "#EAFFE2"), ("Golden hour", "#120C08", "#9A6A34", "#FFE9B4"), ("Lavender", "#0C0918", "#5F4CA6", "#FFDDF2"), ("Storm", "#0A0E12", "#4A5C6B", "#E8EEF2")]),
        ArtStyle::Forest => (4, &[("Deep green", "#050908", "#4A6F60", "#C3CF6E"), ("Mist", "#0C1416", "#7C9A9C", "#E6EFE2"), ("Autumn", "#120805", "#A3501F", "#FFC35C"), ("Golden hour", "#0D0A04", "#8A7430", "#FFE08A"), ("Moonlight", "#04070F", "#34507E", "#BFD8FF"), ("Winter", "#141D26", "#9DB3C6", "#FFFFFF")]),
        ArtStyle::Petals => (5, &[("Dusk", "#0C1038", "#6B3FD6", "#FF9A76"), ("Morning", "#2B62D9", "#F2789F", "#FFE0B0"), ("Cherry", "#1A0711", "#C23A62", "#FFD3DA"), ("Mint", "#042420", "#1FA58A", "#F4FFD0"), ("Lavender", "#1A1238", "#8C6BE0", "#FFD9F5"), ("Sand", "#1E130C", "#B97A46", "#FFE9C7")]),
        ArtStyle::Ribbons => (5, &[("Ocean", "#050C1E", "#2C5BD6", "#8FF0FF"), ("Rose", "#16070F", "#D0406F", "#FFD0A8"), ("Deep green", "#06120C", "#2F9A63", "#E8FFA8"), ("Lavender", "#0E0A20", "#7A54E0", "#FFB8EC"), ("Ember", "#140604", "#D8481A", "#FFD98A"), ("Slate", "#0B0C0E", "#59616C", "#FFFFFF")]),
        ArtStyle::Bubbles => (5, &[("Ocean", "#04101F", "#1F6FB8", "#A8F2FF"), ("Rose", "#180811", "#C44472", "#FFD6C0"), ("Mint", "#03140F", "#1E8F70", "#DCFFC9"), ("Lavender", "#0E0A20", "#6E4FD0", "#FFC6F0"), ("Ember", "#140705", "#C24A1C", "#FFD98F"), ("Slate", "#0A0C0F", "#4E5A67", "#F4F8FB")]),
        ArtStyle::Swell => (9, &[("Ocean", "#04122B", "#1D6FD0", "#BDF3FF"), ("Dusk", "#120A2A", "#6A3FC8", "#FFA98A"), ("Rose", "#1C0818", "#D04E86", "#FFD9C2"), ("Mint", "#03161A", "#17907E", "#DFFFD2"), ("Golden hour", "#180E05", "#C8862E", "#FFF0B8"), ("Slate", "#0C0E11", "#545D68", "#F6F8FA")]),
        ArtStyle::Reef => (11, &[("Mint", "#032436", "#14A287", "#EAFFF4"), ("Ocean", "#041A3C", "#1A78C8", "#D8FBFF"), ("Deep green", "#06201A", "#2E8A5A", "#F2FFC8"), ("Lavender", "#140B34", "#6A4AC8", "#FFD8FF"), ("Sunset", "#2A0A1E", "#D0506A", "#FFE3B8"), ("Storm", "#0D151B", "#4A6A7A", "#F2FBFF")]),
        ArtStyle::Pixels => (16, &[("Lavender", "#0E0C1B", "#6A54B5", "#FFC4CF"), ("Deep green", "#12140F", "#6F7F4A", "#F2D595"), ("Ocean", "#081420", "#2E6EA0", "#FFE7A8"), ("Rose", "#1A0B14", "#B04A70", "#FFD9B0"), ("Golden hour", "#170F08", "#A8702E", "#FFEFA8"), ("Midnight", "#060814", "#2A3A78", "#D8E4FF")]),
        ArtStyle::Alps => (7, &[("Sunset", "#0B0D27", "#A04A7E", "#FFC08E"), ("Morning", "#14203A", "#7F9CC4", "#FFE3C2"), ("Winter", "#0E1A26", "#6F93B0", "#FFFFFF"), ("Moonlight", "#04060F", "#2C3F6B", "#C6D6FF"), ("Rose", "#1B0E1E", "#B4637F", "#FFD6C9"), ("Mint", "#06141A", "#2F7F86", "#D9FFE9")]),
    }
}

pub fn paint(w: &mut Wallpaper, mood: &Mood) {
    (w.a, w.b, w.c) = (mood.1.into(), mood.2.into(), mood.3.into());
}

pub fn wears(w: &Wallpaper, mood: &Mood) -> bool {
    [(&w.a, mood.1), (&w.b, mood.2), (&w.c, mood.3)].iter().all(|(a, b)| a.eq_ignore_ascii_case(b))
}

pub fn paper(style: ArtStyle, n: usize, from: &Wallpaper) -> Wallpaper {
    let (seed, moods) = of(style);
    let mut w = Wallpaper { mode: PaperMode::Art, art: style, seed, ..from.clone() };
    paint(&mut w, &moods[n % EACH]);
    w
}

#[cfg(test)]
pub fn said() -> Vec<&'static str> {
    ArtStyle::ALL.iter().flat_map(|a| of(*a).1.iter().map(|m| m.0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Color;

    #[test]
    fn every_mood_runs_from_dark_to_light_or_is_a_pale_one() {
        for style in ArtStyle::ALL {
            let (_, moods) = of(*style);
            for (n, m) in moods.iter().enumerate() {
                assert!([m.1, m.2, m.3].iter().all(|c| crate::store::is_color(c)), "{style:?} {}", m.0);
                assert!(!moods[..n].iter().any(|o| o.0 == m.0), "{style:?} has {} twice", m.0);
                let [a, b, c] = [m.1, m.2, m.3].map(|c| Color::hex(c).luma());
                assert!((a < b && b < c) || a > 0.75, "{style:?} {} {a:.2} {b:.2} {c:.2}", m.0);
            }
        }
    }
}
