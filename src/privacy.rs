pub fn strip(bytes: &[u8], way: u16) -> Option<Vec<u8>> {
    if bytes.starts_with(&[0xFF, 0xD8]) {
        jpeg(bytes, way)
    } else if bytes.starts_with(PNG) {
        png(bytes)
    } else {
        bytes.starts_with(b"BM").then(|| bytes.to_vec())
    }
}

const PNG: &[u8] = b"\x89PNG\r\n\x1A\n";

fn turned(way: u16) -> Vec<u8> {
    let mut out = vec![0xFF, 0xE1, 0, 34];
    out.extend_from_slice(b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01");
    out.extend_from_slice(&[(way >> 8) as u8, way as u8, 0, 0, 0, 0, 0, 0]);
    out
}

fn jpeg(b: &[u8], way: u16) -> Option<Vec<u8>> {
    let mut out = vec![0xFF, 0xD8];
    if way > 1 {
        out.extend(turned(way));
    }
    let mut at = 2;
    loop {
        if *b.get(at)? != 0xFF {
            return None;
        }
        let kind = *b.get(at + 1)?;
        match kind {
            0xFF => {
                at += 1;
                continue;
            }
            0xD9 => {
                out.extend_from_slice(&[0xFF, 0xD9]);
                return Some(out);
            }
            0x01 | 0xD0..=0xD7 => {
                at += 2;
                continue;
            }
            _ => {}
        }
        let end = at + 2 + u16::from_be_bytes([*b.get(at + 2)?, *b.get(at + 3)?]) as usize;
        let segment = b.get(at..end)?;
        let color = kind == 0xE2 && segment.get(4..).is_some_and(|s| s.starts_with(b"ICC_PROFILE"));
        let note = matches!(kind, 0xE1..=0xED | 0xEF | 0xFE) || (kind == 0xE0 && way > 1);
        if !note || color {
            out.extend_from_slice(segment);
        }
        at = end;
        if kind == 0xDA {
            let marker = |w: &[u8]| w[0] == 0xFF && !matches!(w[1], 0 | 0xD0..=0xD7 | 0xFF);
            let Some(next) = b.get(at..)?.windows(2).position(marker).map(|n| at + n) else {
                out.extend_from_slice(&b[at..]);
                out.extend_from_slice(&[0xFF, 0xD9]);
                return Some(out);
            };
            out.extend_from_slice(&b[at..next]);
            at = next;
        }
    }
}

fn png(b: &[u8]) -> Option<Vec<u8>> {
    let mut out = PNG.to_vec();
    let mut at = PNG.len();
    loop {
        let size = u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize;
        let end = at.checked_add(size)?.checked_add(12)?;
        let (chunk, kind) = (b.get(at..end)?, &b[at + 4..at + 8]);
        if !matches!(kind, b"eXIf" | b"tEXt" | b"zTXt" | b"iTXt" | b"tIME") {
            out.extend_from_slice(chunk);
        }
        if kind == b"IEND" {
            return Some(out);
        }
        at = end;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn photos_lose_their_place_but_keep_their_turn() {
        let mut photo = vec![0xFF, 0xD8, 0xFF, 0xE1, 0, 6, b'g', b'p', b's', b'!'];
        photo.extend([0xFF, 0xDA, 0, 3, 1, 9, 0xFF, 0, 7, 0xFF, 0xD9, b'g', b'p', b's', b'!']);
        let plain = strip(&photo, 1).unwrap();
        assert_eq!(plain, [0xFF, 0xD8, 0xFF, 0xDA, 0, 3, 1, 9, 0xFF, 0, 7, 0xFF, 0xD9]);
        let side = strip(&photo, 6).unwrap();
        assert_eq!(side.len(), plain.len() + 36);
        assert!(!side.windows(4).any(|w| w == b"gps!"));
    }

    #[test]
    fn png_notes_are_dropped() {
        let chunk = |kind: &[u8; 4], body: &[u8]| [&(body.len() as u32).to_be_bytes()[..], kind, body, &[0; 4]].concat();
        let end = chunk(b"IEND", b"");
        let file = [PNG, &chunk(b"tEXt", b"home"), &end].concat();
        assert_eq!(strip(&file, 1).unwrap(), [PNG, &end[..]].concat());
        assert!(strip(b"GIF89a", 1).is_none());
    }
}
