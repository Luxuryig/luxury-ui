use super::{from_wide, wide};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::{DEVPKEY_Device_ContainerId, DEVPKEY_NAME};
use windows::Win32::Foundation::DEVPROPKEY;
use windows::core::{GUID, HSTRING, PCWSTR};

const BATTERY: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5), pid: 2 };
const CONNECTED: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x83da6326_97a6_4088_9453_a1923f573b29), pid: 15 };

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub name: String,
    pub level: u32,
}

impl Device {
    pub fn glyph(&self) -> &'static str {
        let name = self.name.to_lowercase();
        let any = |words: &[&str]| words.iter().any(|w| name.contains(w));
        if any(&["mouse", "trackball", "mx master", "mx anywhere"]) {
            "\u{E962}"
        } else if any(&["keyboard", "keys"]) {
            "\u{E765}"
        } else if any(&["controller", "gamepad", "xbox", "dualsense", "joy-con"]) {
            "\u{E7FC}"
        } else if any(&["head", "bud", "airpods", "ear", "wh-", "wf-", "arctis", "beats", "bose", "jabra", "jbl"]) {
            "\u{E7F6}"
        } else {
            "\u{E702}"
        }
    }
}

#[derive(Clone, Default)]
struct Found {
    id: String,
    whole: Vec<u8>,
    name: String,
    level: Option<u32>,
    connected: Option<bool>,
}

fn read(node: u32, key: &DEVPROPKEY) -> Option<Vec<u8>> {
    let (mut kind, mut size, mut buf) = (Default::default(), 512u32, vec![0u8; 512]);
    let done = unsafe { CM_Get_DevNode_PropertyW(node, key, &mut kind, Some(buf.as_mut_ptr()), &mut size, 0) };
    buf.truncate(size.min(512) as usize);
    (done == CR_SUCCESS && !buf.is_empty()).then_some(buf)
}

fn found(id: String) -> Option<Found> {
    let mut node = 0;
    if unsafe { CM_Locate_DevNodeW(&mut node, PCWSTR(wide(&id).as_ptr()), CM_LOCATE_DEVNODE_NORMAL) } != CR_SUCCESS {
        return None;
    }
    let name = read(node, &DEVPKEY_NAME).map_or(String::new(), |b| from_wide(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()));
    let one = |key| read(node, key).map(|b| b[0]);
    Some(Found { id, whole: read(node, &DEVPKEY_Device_ContainerId).unwrap_or_default(), name, level: one(&BATTERY).map(u32::from), connected: one(&CONNECTED).map(|b| b != 0) })
}

fn merge(all: &[Found]) -> Vec<Device> {
    let mut out: Vec<Device> = Vec::new();
    let mut done: Vec<&[u8]> = Vec::new();
    for f in all.iter().filter(|f| f.level.is_some_and(|l| l <= 100)) {
        let same = |o: &&Found| !f.whole.is_empty() && o.whole == f.whole;
        if done.contains(&f.whole.as_slice()) || all.iter().filter(same).any(|o| o.connected == Some(false)) {
            continue;
        }
        let main = all.iter().filter(same).find(|o| o.id.to_uppercase().contains("\\DEV_") && !o.name.is_empty()).unwrap_or(f);
        if !f.whole.is_empty() {
            done.push(&f.whole);
        }
        out.push(Device { name: main.name.clone(), level: f.level.unwrap_or(0) });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub fn list() -> Vec<Device> {
    let mut all = Vec::new();
    for bus in ["BTHENUM", "BTHLE", "BTHLEDEVICE"] {
        let (filter, flags, mut len) = (HSTRING::from(bus), CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT, 0u32);
        if unsafe { CM_Get_Device_ID_List_SizeW(&mut len, &filter, flags) } != CR_SUCCESS || len < 2 {
            continue;
        }
        let mut ids = vec![0u16; len as usize];
        if unsafe { CM_Get_Device_ID_ListW(&filter, &mut ids, flags) } == CR_SUCCESS {
            all.extend(ids.split(|c| *c == 0).filter(|i| !i.is_empty()).filter_map(|i| found(from_wide(i))));
        }
    }
    merge(&all)
}

pub fn sample() -> Vec<Device> {
    [("Headphones", 82), ("Mouse", 46), ("Controller", 12)].map(|(n, level)| Device { name: n.into(), level }).to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_line_for_each_device() {
        let one = |id: &str, whole: u8, name: &str, level: Option<u32>, connected: Option<bool>| Found { id: id.into(), whole: vec![whole; 16], name: name.into(), level, connected };
        let all = [
            one(r"BTHENUM\DEV_001122\7&1", 1, "WH-1000XM4", None, Some(true)),
            one(r"BTHENUM\{0000111E}_VID\8&2", 1, "WH-1000XM4 Hands-Free AG", Some(70), None),
            one(r"BTHLE\DEV_334455\7&3", 2, "MX Master 3", Some(35), Some(true)),
            one(r"BTHENUM\DEV_667788\7&4", 3, "Old speaker", Some(90), Some(false)),
            one(r"BTHLE\DEV_99\7&5", 4, "Watch", None, Some(true)),
            one(r"BTHLE\DEV_98\7&6", 5, "Odd", Some(255), Some(true)),
        ];
        let list = merge(&all);
        assert_eq!(list, [Device { name: "MX Master 3".into(), level: 35 }, Device { name: "WH-1000XM4".into(), level: 70 }]);
        assert_eq!((list[0].glyph(), list[1].glyph()), ("\u{E962}", "\u{E7F6}"));
    }

    #[test]
    fn asking_windows_is_safe() {
        assert!(list().iter().all(|d| d.level <= 100));
    }
}
