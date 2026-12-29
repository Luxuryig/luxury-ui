use crate::model::Rect;
use crate::view::{Act, Anim, Hit, key_of};

pub struct Held {
    pub panel: isize,
    pub part: String,
    pub id: String,
    pub from: (i32, i32),
    pub moving: bool,
    pub changed: bool,
}

pub struct Carried {
    pub panel: isize,
    pub id: String,
    pub from: (i32, i32),
    pub start: Rect,
    pub moving: bool,
}

pub fn carry_key(part: &str, id: &str) -> u64 {
    key_of(&("carry", part, id))
}

pub fn lift_key(part: &str, id: &str) -> u64 {
    key_of(&("lift", part, id))
}

pub fn placed(list: &[String], id: &str, onto: &str, after: bool) -> Option<Vec<String>> {
    let mut out: Vec<String> = list.iter().filter(|x| *x != id).cloned().collect();
    let at = out.iter().position(|x| x == onto)?;
    out.insert(at + after as usize, id.into());
    (out != list).then_some(out)
}

pub struct Row<'a> {
    pub vertical: bool,
    pub boxes: &'a [(String, Rect)],
    pub hits: &'a [Hit],
    pub anim: &'a mut Anim,
}

pub fn drag(row: Row, held: &Held, pinned: &[String], (x, y): (f32, f32)) -> Option<Vec<String>> {
    let vertical = row.vertical;
    let room = row.boxes.iter().find(|b| b.0 == held.part)?.1;
    let span = |r: &Rect| if vertical { (r.y, r.bottom()) } else { (r.x, r.right()) };
    let (low, high) = span(&room);
    let at = if vertical { y } else { x }.clamp(low, high.max(low));
    let mut cells: Vec<(String, f32, f32)> = row
        .hits
        .iter()
        .filter(|h| h.module == held.part)
        .filter_map(|h| match &h.act {
            Act::App { id, .. } if !id.is_empty() => Some((id.clone(), span(&h.rect).0, span(&h.rect).1)),
            _ => None,
        })
        .collect();
    cells.sort_by(|a, b| a.1.total_cmp(&b.1));
    let me = cells.iter().position(|c| c.0 == held.id)?;
    let (start, end) = (cells[me].1, cells[me].2);
    let middle = |c: &(String, f32, f32)| (c.1 + c.2) / 2.0;
    let is_pinned = |c: &(String, f32, f32)| pinned.contains(&c.0);
    let right = (me + 1..cells.len()).rev().find(|i| is_pinned(&cells[*i]) && at > middle(&cells[*i]));
    let left = (0..me).find(|i| is_pinned(&cells[*i]) && at < middle(&cells[*i]));
    let carry = carry_key(&held.part, &held.id);
    let away = at - (start + end) / 2.0;
    row.anim.set(carry, away);
    let to = right.or(left)?;
    let list = placed(pinned, &held.id, &cells[to].0, to > me)?;
    let (passed, step, moved) = if to > me { (me + 1..to + 1, cells[me + 1].1 - start, cells[to].2 - end) } else { (to..me, cells[me - 1].1 - start, cells[to].1 - start) };
    row.anim.set(carry, away - moved);
    for c in &cells[passed] {
        row.anim.fling(carry_key(&held.part, &c.0), step);
    }
    Some(list)
}

#[cfg(test)]
mod tests {
    use super::placed;

    #[test]
    fn icons_land_where_they_are_dropped() {
        let list: Vec<String> = ["a", "b", "c", "d"].map(String::from).into();
        let go = |id, onto, after| placed(&list, id, onto, after).map(|l| l.concat());
        assert_eq!(go("a", "c", true).as_deref(), Some("bcad"));
        assert_eq!(go("d", "b", false).as_deref(), Some("adbc"));
        assert_eq!(go("new", "d", false).as_deref(), Some("abcnewd"));
        assert_eq!(go("a", "b", false), None);
        assert_eq!(go("a", "gone", true), None);
    }
}
