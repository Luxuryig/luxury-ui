use crate::model::{Align, Style, Surface};
use crate::presets::{m, widget};

const A: Align = Align::Start;
const B: Align = Align::Center;

pub const COUNT: usize = 14;

pub fn all() -> [(Surface, &'static str); COUNT] {
    let card = |name: &str, size: (f32, f32), gap: f32, parts| widget(name, (B, B, 0.0, 0.0), size, Style { padding: Some(20.0), gap: Some(gap), ..Default::default() }, parts);
    let mut list = [
        (
            card("Good morning", (340.0, 350.0), 14.0, vec![
                m("greeting", A, &[("size", "24")]),
                m("clock", A, &[("size", "58"), ("stack", "Stacked"), ("date", "Long")]),
                m("weather", A, &[("size", "18"), ("forecast", "true")]),
            ]),
            "Greeting, clock and weather",
        ),
        (card("Plan the day", (300.0, 250.0), 16.0, vec![m("clock", A, &[("size", "36"), ("stack", "Stacked"), ("date", "Long")]), m("todo", A, &[("size", "15"), ("more", "true")])]), "Clock and to-do list"),
        (card("My month", (290.0, 470.0), 18.0, vec![m("calendar", B, &[]), m("dates", A, &[])]), "Calendar and your dates"),
        (card("Focus", (280.0, 190.0), 18.0, vec![m("timer", B, &[("size", "46"), ("rest", "5")]), m("progress", B, &[("span", "Day"), ("width", "220")])]), "Timer and the day so far"),
        (card("PC check", (350.0, 340.0), 18.0, vec![m("rings", B, &[("size", "78")]), m("busy", A, &[("count", "4")])]), "Load, and the busiest apps"),
        (
            card("Internet", (290.0, 180.0), 18.0, vec![
                m("monitor", A, &[("metric", "Download"), ("style", "Filled graph"), ("width", "250")]),
                m("monitor", A, &[("metric", "Upload"), ("style", "Filled graph"), ("width", "250")]),
            ]),
            "Download and upload",
        ),
        (
            card("Music", (360.0, 210.0), 18.0, vec![m("media", A, &[("hide", "false"), ("width", "180")]), m("visualizer", B, &[("width", "300"), ("height", "64"), ("bars", "36")])]),
            "The song and a visualizer",
        ),
        (card("Around the world", (350.0, 270.0), 18.0, vec![m("clock", B, &[("size", "46"), ("stack", "Stacked"), ("date", "Long")]), m("clocks", B, &[])]), "Your time and three cities"),
        (card("Good habits", (360.0, 230.0), 18.0, vec![m("habits", A, &[]), m("progress", A, &[("span", "Week"), ("style", "Dots"), ("width", "318")])]), "Habits and the week so far"),
        (card("Night sky", (230.0, 350.0), 18.0, vec![m("moon", B, &[("size", "96"), ("next", "false")]), m("sun", B, &[])]), "Moon, sunrise and sunset"),
        (card("My day", (340.0, 370.0), 16.0, vec![m("weather", A, &[("size", "18")]), m("agenda", A, &[("size", "15")])]), "The weather and your calendar"),
        (card("Morning paper", (360.0, 390.0), 16.0, vec![m("clock", A, &[("size", "36"), ("stack", "Stacked"), ("date", "Long")]), m("news", A, &[("size", "14"), ("count", "4")])]), "Clock and the latest headlines"),
        (card("Game night", (360.0, 260.0), 16.0, vec![m("games", B, &[("count", "4"), ("names", "false")]), m("levels", B, &[("size", "26")])]), "Your last games, volume and brightness"),
        (card("Travel", (350.0, 300.0), 20.0, vec![m("clocks", B, &[]), m("rates", A, &[("size", "15")])]), "Three cities and what money is worth"),
    ];
    for (n, (s, _)) in list.iter_mut().enumerate() {
        s.id = format!("ready-{n}");
        s.modules.iter_mut().enumerate().for_each(|(k, m)| m.id = format!("ready-{n}-{k}"));
    }
    list
}

#[cfg(test)]
mod tests {
    use crate::feeds::Feeds;
    use crate::model::Theme;
    use crate::view::{Anim, Look, View};

    #[test]
    fn every_ready_widget_fits_its_card() {
        let (feeds, anim, theme) = (Feeds::sample(), Anim::default(), Theme::default());
        let mut wrong = Vec::new();
        for (s, about) in super::all() {
            let v = View::build(&s, &Look::of(&s, &theme), &feeds, &anim, 1.0, true);
            let (w, h) = v.natural;
            assert!(!about.is_empty() && s.modules.iter().all(|m| crate::catalog::find(&m.kind).is_some_and(|d| d.in_widgets)));
            if w > s.width || h > s.height || h < s.height - 40.0 {
                wrong.push(format!("{} is {}x{} and needs {w:.0}x{h:.0}", s.name, s.width, s.height));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
