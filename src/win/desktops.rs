use super::registry;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops";
const ID: usize = 16;

fn locate(all: &[u8], current: &[u8]) -> (usize, usize) {
    let list: Vec<&[u8]> = all.chunks_exact(ID).collect();
    (list.len().max(1), list.iter().position(|d| *d == current).unwrap_or(0))
}

pub fn names() -> (Vec<String>, String) {
    let get = |name| registry::get_bytes(registry::USER, KEY, name).unwrap_or_default();
    let name = |d: &[u8]| d.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let all: Vec<String> = get("VirtualDesktopIDs").chunks_exact(ID).map(name).collect();
    let now = Some(name(&get("CurrentVirtualDesktop"))).filter(|n| all.contains(n)).or(all.first().cloned());
    (all, now.unwrap_or_default())
}

pub fn read() -> (usize, usize) {
    let get = |name| registry::get_bytes(registry::USER, KEY, name).unwrap_or_default();
    locate(&get("VirtualDesktopIDs"), &get("CurrentVirtualDesktop"))
}

pub fn go(to: usize) {
    let (count, now) = read();
    if to >= count || to == now {
        return;
    }
    let arrow = if to > now { VK_RIGHT } else { VK_LEFT };
    let press = |vk: VIRTUAL_KEY, up: bool| {
        let mut flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
        if vk != VK_LCONTROL {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: flags, ..Default::default() } } }
    };
    let mut keys = vec![press(VK_LCONTROL, false), press(VK_LWIN, false)];
    for _ in 0..to.abs_diff(now) {
        keys.extend([press(arrow, false), press(arrow, true)]);
    }
    keys.extend([press(VK_LWIN, true), press(VK_LCONTROL, true)]);
    unsafe {
        SendInput(&keys, size_of::<INPUT>() as i32);
    }
}

#[cfg(test)]
mod tests {
    use super::locate;

    #[test]
    fn finds_the_current_desktop() {
        let all: Vec<u8> = [[1u8; 16], [2; 16], [3; 16]].concat();
        assert_eq!(locate(&all, &[2; 16]), (3, 1));
        assert_eq!(locate(&all, &[]), (3, 0));
        assert_eq!(locate(&[], &[]), (1, 0));
    }
}
