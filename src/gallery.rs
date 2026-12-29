use crate::model::Profile;
use crate::share::{self, Shared};
use crate::win::{update, web};
use serde::Deserialize;

const LIST: &str = "/gallery.json";
const LARGEST: usize = 4 << 20;
const MOST: usize = 400;
const ROOM: usize = 12 << 20;

pub struct Item {
    pub about: String,
    pub by: String,
    pub piece: bool,
    pub look: Profile,
}

#[derive(Default)]
pub enum Gallery {
    #[default]
    Unseen,
    Asking,
    Here(Vec<Item>),
    Away,
}

#[derive(Deserialize)]
struct Sent {
    #[serde(default)]
    name: String,
    #[serde(default)]
    about: String,
    #[serde(default)]
    by: String,
    code: String,
}

fn short(text: &str, most: usize) -> String {
    text.chars().filter(|c| !c.is_control()).take(most).collect::<String>().trim().to_string()
}

pub fn read(data: &[u8]) -> Option<Vec<Item>> {
    let list: Vec<serde_json::Value> = serde_json::from_slice(data).ok()?;
    let item = |v: serde_json::Value| {
        let s: Sent = serde_json::from_value(v).ok()?;
        let (piece, mut look) = match share::open(&s.code).ok()? {
            Shared::Setup(p) => (false, *p),
            Shared::Piece(p) => (true, Profile { id: p.id.clone(), name: p.name.clone(), surfaces: vec![*p], ..Default::default() }),
        };
        let name = short(&s.name, 40);
        if !name.is_empty() {
            if piece {
                look.surfaces[0].name.clone_from(&name);
            }
            look.name = name;
        }
        Some(Item { about: short(&s.about, 90), by: short(&s.by, 40), piece, look })
    };
    let mut room = ROOM;
    let fits = |i: &Item| {
        let size = serde_json::to_vec(&i.look).map_or(ROOM, |v| v.len());
        room = room.saturating_sub(size);
        room > 0
    };
    Some(list.into_iter().take(MOST).filter_map(item).take_while(fits).collect())
}

pub fn ask() -> Gallery {
    match web::get_only(update::HOST, LIST, LARGEST).inspect_err(|e| crate::store::log("gallery", e)).ok().and_then(|d| read(&d)) {
        Some(list) => Gallery::Here(list),
        None => Gallery::Away,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Surface;

    #[test]
    fn broken_things_in_the_list_are_left_out() {
        let widget = share::encode_piece(&Surface { name: "Old".into(), ..Default::default() });
        let setup = share::encode(&Profile { name: "Kept".into(), ..Default::default() });
        let text = format!(r#"[{{"name":"New\u0007 name","by":"Sam","about":"x","code":"{widget}"}},{{"code":"{setup}"}},{{"code":"LUXE1-zz"}},{{"name":"no code"}},7]"#);
        let list = read(text.as_bytes()).unwrap();
        assert_eq!(list.iter().map(|i| (i.look.name.as_str(), i.piece)).collect::<Vec<_>>(), [("New name", true), ("Kept", false)]);
        assert_eq!((list[0].look.surfaces[0].name.as_str(), list[0].by.as_str()), ("New name", "Sam"));
        assert!(read(b"<html>").is_none());
    }
}
