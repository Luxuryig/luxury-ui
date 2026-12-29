use crate::gfx::Paint;
use crate::gfx::text::Weight;
use crate::model::*;
use crate::view::*;

pub const EXAMPLE: &str = "> Living room\n# 21.5\u{B0}\nWindow is closed\nbar 64 Humidity\nchart 18 19 19 20 21 21 22 21\n---\n* Heating is on\n";
const MOST: usize = 40;

#[derive(Debug, PartialEq)]
pub enum Line<'a> {
    Big(&'a str),
    Plain(&'a str),
    Quiet(&'a str),
    Lit(&'a str),
    Rule,
    Bar(f32, &'a str),
    Chart(Vec<f32>),
}

fn number(s: &str) -> Option<f32> {
    s.trim_end_matches('%').parse::<f32>().ok().filter(|v| v.is_finite())
}

fn line(l: &str) -> Line<'_> {
    if l.chars().all(|c| c == '-') && l.len() >= 3 {
        return Line::Rule;
    }
    if let Some(rest) = l.strip_prefix("bar ") {
        let (n, name) = rest.trim().split_once(' ').unwrap_or((rest.trim(), ""));
        if let Some(v) = number(n) {
            return Line::Bar((v / 100.0).clamp(0.0, 1.0), name.trim());
        }
    }
    if let Some(rest) = l.strip_prefix("chart ") {
        let list: Option<Vec<f32>> = rest.split([' ', ',']).filter(|s| !s.is_empty()).take(120).map(number).collect();
        if let Some(list) = list.filter(|l| l.len() > 1) {
            return Line::Chart(list);
        }
    }
    match l.split_at_checked(2) {
        Some(("# ", rest)) => Line::Big(rest.trim()),
        Some(("> ", rest)) => Line::Quiet(rest.trim()),
        Some(("* ", rest)) => Line::Lit(rest.trim()),
        _ => Line::Plain(l),
    }
}

pub fn read(text: &str) -> Vec<Line<'_>> {
    text.lines().map(str::trim).filter(|l| !l.is_empty()).take(MOST).map(line).collect()
}

pub fn first(text: &str) -> Option<String> {
    read(text).into_iter().find_map(|l| match l {
        Line::Big(s) | Line::Plain(s) | Line::Quiet(s) | Line::Lit(s) => Some(s.to_string()),
        Line::Bar(v, name) => Some(format!("{name} {:.0}%", v * 100.0).trim().to_string()),
        _ => None,
    })
}

pub fn draw(text_in: &str, size: f32, t: &Look, room: f32, zone: Align) -> Node {
    let kids = read(text_in)
        .into_iter()
        .map(|line| match line {
            Line::Big(s) => text(s, t.number(size * 2.1, Weight::SemiBold), t.text).wrapped(room),
            Line::Plain(s) => text(s, t.font(size, Weight::Regular), t.text).wrapped(room),
            Line::Quiet(s) => text(s, t.font(size * 0.92, Weight::Regular), t.muted).wrapped(room),
            Line::Lit(s) => text(s, t.font(size, Weight::SemiBold), t.gradient(0.0)).wrapped(room),
            Line::Rule => {
                let c = t.text.with_alpha(0.14);
                fixed(room, 9.0, move |g, r| g.fill(Rect::new(r.x, r.y + 4.0, r.w, 1.0), 0.0, c))
            }
            Line::Bar(v, name) => {
                let (track, fill) = (t.text.with_alpha(0.14), t.gradient(0.0));
                let bar = fixed(room, 6.0, move |g, r| {
                    g.fill(r, 3.0, track);
                    g.fill(Rect::new(r.x, r.y, (r.w * v).max(6.0), r.h), 3.0, fill);
                });
                let head = Node::Split {
                    w: room,
                    left: Box::new(text(name, t.font(size * 0.92, Weight::Regular), t.muted)),
                    right: Box::new(text(format!("{:.0}%", v * 100.0), t.number(size, Weight::SemiBold), t.text)),
                };
                column(5.0, Align::Start, vec![head, bar])
            }
            Line::Chart(list) => chart(list, size, t.gradient(0.0), room),
        })
        .collect();
    column(5.0, zone, kids)
}

fn chart(list: Vec<f32>, size: f32, paint: Paint, room: f32) -> Node {
    let (low, high) = list.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
    let span = (high - low).max(1e-6);
    fixed(room, size * 2.4, move |g, r| {
        let step = r.w / (list.len() - 1) as f32;
        let points: Vec<_> = list.iter().enumerate().map(|(i, v)| (r.x + i as f32 * step, r.bottom() - 2.0 - (v - low) / span * (r.h - 4.0))).collect();
        g.curve(&points, 1.8, paint);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_line_is_understood() {
        use Line::*;
        let got = read("# Hi\n\n> small\n* lit\nplain # text\n---\nbar 140 Full\nbar 20%\nchart 1, 2 3\n");
        assert_eq!(got, [Big("Hi"), Quiet("small"), Lit("lit"), Plain("plain # text"), Rule, Bar(1.0, "Full"), Bar(0.2, ""), Chart(vec![1.0, 2.0, 3.0])]);
    }

    #[test]
    fn odd_lines_are_just_text() {
        for odd in ["bar soap", "chart 1", "chart 1 NaN", "--", "#tag", "bar inf"] {
            assert_eq!(read(odd), [Line::Plain(odd)], "{odd}");
        }
        assert_eq!(read(&"a\n".repeat(500)).len(), MOST);
        assert_eq!(first("---\nbar 40 Tea").as_deref(), Some("Tea 40%"));
    }
}
