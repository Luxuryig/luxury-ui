use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const NAMED: &[(&str, u16)] = &[
    ("Space", 0x20),
    ("Tab", 0x09),
    ("Enter", 0x0D),
    ("Backspace", 0x08),
    ("Insert", 0x2D),
    ("Delete", 0x2E),
    ("Home", 0x24),
    ("End", 0x23),
    ("PageUp", 0x21),
    ("PageDown", 0x22),
    ("Left", 0x25),
    ("Up", 0x26),
    ("Right", 0x27),
    ("Down", 0x28),
    ("Pause", 0x13),
    (";", 0xBA),
    ("=", 0xBB),
    (",", 0xBC),
    ("-", 0xBD),
    (".", 0xBE),
    ("/", 0xBF),
    ("`", 0xC0),
];

pub fn key_name(vk: u16) -> Option<String> {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => Some((vk as u8 as char).to_string()),
        0x70..=0x87 => Some(format!("F{}", vk - 0x6F)),
        _ => NAMED.iter().find(|k| k.1 == vk).map(|k| k.0.to_string()),
    }
}

fn key_code(name: &str) -> Option<u16> {
    let up = name.to_uppercase();
    if let [b @ (b'0'..=b'9' | b'A'..=b'Z')] = up.as_bytes() {
        return Some(*b as u16);
    }
    if let Some(n) = up.strip_prefix('F').and_then(|n| n.parse::<u16>().ok()).filter(|n| (1..=24).contains(n)) {
        return Some(0x6F + n);
    }
    NAMED.iter().find(|k| k.0.eq_ignore_ascii_case(name)).map(|k| k.1)
}

pub fn parse(s: &str) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let mut mods = HOT_KEY_MODIFIERS(0);
    let mut key = None;
    for part in s.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_lowercase().as_str() {
            "alt" => mods |= MOD_ALT,
            "ctrl" => mods |= MOD_CONTROL,
            "shift" => mods |= MOD_SHIFT,
            "win" => mods |= MOD_WIN,
            _ => key = Some(key_code(part)?),
        }
    }
    let key = key?;
    let types_a_letter = mods == MOD_SHIFT && !(0x70..=0x87).contains(&key);
    let edits_text = mods == MOD_CONTROL && b"ACFNOPSVXYZ".iter().any(|k| *k as u16 == key);
    (mods.0 != 0 && !types_a_letter && !edits_text).then_some((mods, key as u32))
}

static SAMPLE: AtomicBool = AtomicBool::new(false);

pub fn pretend_plain_keyboard() {
    SAMPLE.store(true, Relaxed);
}

fn matters(c: u16) -> bool {
    let mark = matches!(c, 0x0300..=0x036F | 0x0591..=0x05C7 | 0x064B..=0x065F);
    let c = char::from_u32(c as u32).unwrap_or('a');
    !mark && !c.is_control() && (c.is_ascii() || c == '\u{20AC}' || c.is_alphanumeric())
}

pub fn types_a_letter(keys: &str) -> bool {
    if SAMPLE.load(Relaxed) {
        return false;
    }
    let Some((mods, vk)) = parse(keys).filter(|k| k.0 & (MOD_CONTROL | MOD_ALT | MOD_WIN) == MOD_CONTROL | MOD_ALT) else { return false };
    let mut held = [0u8; 256];
    for (on, k) in [(true, VK_CONTROL), (true, VK_MENU), (mods.contains(MOD_SHIFT), VK_SHIFT)] {
        held[k.0 as usize] = if on { 0x80 } else { 0 };
    }
    let mut layouts = [HKL::default(); 16];
    let n = unsafe { GetKeyboardLayoutList(Some(&mut layouts)) }.clamp(0, 16) as usize;
    layouts[..n].iter().any(|l| {
        let mut out = [0u16; 8];
        let made = unsafe { ToUnicodeEx(vk, MapVirtualKeyExW(vk, MAPVK_VK_TO_VSC, Some(*l)), &held, &mut out, 4, Some(*l)) };
        made < 0 || (made > 0 && matters(out[0]))
    })
}

pub fn bind(h: HWND, id: i32, keys: &str) -> bool {
    release(h, id);
    !types_a_letter(keys) && bind_always(h, id, keys)
}

pub fn bind_always(h: HWND, id: i32, keys: &str) -> bool {
    release(h, id);
    let Some((mods, vk)) = parse(keys) else { return false };
    unsafe { RegisterHotKey(Some(h), id, mods | MOD_NOREPEAT, vk).is_ok() }
}

pub const VOLUME_KEYS: [(i32, VIRTUAL_KEY); 3] = [(40, VK_VOLUME_MUTE), (41, VK_VOLUME_DOWN), (42, VK_VOLUME_UP)];

pub fn hold_volume(h: HWND, on: bool) -> bool {
    VOLUME_KEYS.iter().for_each(|k| release(h, k.0));
    let all = !on || VOLUME_KEYS.iter().all(|(id, vk)| unsafe { RegisterHotKey(Some(h), *id, HOT_KEY_MODIFIERS(0), vk.0 as u32).is_ok() });
    if !all {
        VOLUME_KEYS.iter().for_each(|k| release(h, k.0));
    }
    all
}

pub fn release(h: HWND, id: i32) {
    unsafe {
        let _ = UnregisterHotKey(Some(h), id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_matter_and_vowel_points_do_not() {
        assert!(['\u{107}', '\u{17C}', '@', '\u{20AC}'].iter().all(|c| matters(*c as u16)));
        assert!(![0x05B1, 0x0301, 0x00A9, 3].iter().any(|c| matters(*c)));
    }
}
