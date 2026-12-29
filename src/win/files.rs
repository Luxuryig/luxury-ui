use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Pictures, ILCreateFromPathW, ILFree, KF_FLAG_DEFAULT, SHGetKnownFolderPath, SHOpenFolderAndSelectItems};

const HIDDEN_OR_SYSTEM: u32 = 0x2 | 0x4;
const LONGEST: u64 = 32 * 1024;

pub fn place(name: &str, own: &str) -> Option<PathBuf> {
    let id = match name {
        "Downloads" => &FOLDERID_Downloads,
        "Desktop" => &FOLDERID_Desktop,
        "Documents" => &FOLDERID_Documents,
        "Pictures" => &FOLDERID_Pictures,
        _ => return Some(PathBuf::from(own)).filter(|_| !own.is_empty()),
    };
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let path = p.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(p.0 as _));
        path
    }
}

pub fn reveal(file: &Path) {
    unsafe {
        let item = ILCreateFromPathW(&windows::core::HSTRING::from(file.as_os_str()));
        if item.is_null() {
            return;
        }
        if let Err(e) = SHOpenFolderAndSelectItems(item, None, 0) {
            crate::store::log("reveal", e);
        }
        ILFree(Some(item));
    }
}

pub fn newest(dir: &Path, count: usize) -> Vec<(String, PathBuf)> {
    let mut list: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            (m.file_attributes() & HIDDEN_OR_SYSTEM == 0).then_some((m.modified().ok()?, e.path()))
        })
        .collect();
    list.sort_by_key(|f| std::cmp::Reverse(f.0));
    list.into_iter().take(count).filter_map(|(_, p)| Some((p.file_name()?.to_string_lossy().into_owned(), p))).collect()
}

pub fn beside(picture: &Path, turn: u64) -> Option<PathBuf> {
    let kinds = ["jpg", "jpeg", "jfif", "png", "bmp", "webp"];
    let mut list: Vec<PathBuf> = std::fs::read_dir(picture.parent()?).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| kinds.iter().any(|k| e.eq_ignore_ascii_case(k)))).collect();
    list.sort();
    let n = list.len() as u64;
    (n > 0).then(|| list.swap_remove((turn % n) as usize))
}

pub fn stamp(file: &str) -> Option<(u64, u64)> {
    let m = std::fs::metadata(file).ok().filter(|m| m.is_file())?;
    Some((m.last_write_time(), m.len()))
}

pub fn read(file: &str) -> Option<String> {
    read_most(file, if is_code(file) { crate::script::LONGEST } else { LONGEST }).map(|r| r.0)
}

pub fn is_code(file: &str) -> bool {
    let end = file.to_lowercase();
    end.ends_with(".lua") || end.ends_with(".luau")
}

pub fn read_most(file: &str, most: u64) -> Option<(String, bool)> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(file).ok()?.take(most + 1).read_to_end(&mut bytes).ok()?;
    let whole = bytes.len() as u64 <= most;
    bytes.truncate(most as usize);
    Some((words(&bytes), whole))
}

fn words(bytes: &[u8]) -> String {
    let wide = |join: fn([u8; 2]) -> u16| String::from_utf16_lossy(&bytes[2..].chunks_exact(2).map(|b| join([b[0], b[1]])).collect::<Vec<_>>());
    match bytes {
        [0xFF, 0xFE, ..] => wide(u16::from_le_bytes),
        [0xFE, 0xFF, ..] => wide(u16::from_be_bytes),
        _ => String::from_utf8_lossy(bytes).trim_start_matches('\u{FEFF}').to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{beside, words};

    #[test]
    fn pictures_in_a_folder_take_turns() {
        let dir = std::env::temp_dir().join(format!("luxury-turns-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for f in ["b.PNG", "a.jpg", "notes.txt", "c.webp"] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        let name = |n| beside(&dir.join("a.jpg"), n).and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned()));
        let seen: Vec<_> = (0..4).filter_map(name).collect();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(seen, ["a.jpg", "b.PNG", "c.webp", "a.jpg"]);
        assert_eq!(beside(&dir.join("a.jpg"), 0), None);
    }

    #[test]
    fn files_from_powershell_are_readable() {
        assert_eq!(words(&[0xFF, 0xFE, b'H', 0, b'i', 0]), "Hi");
        assert_eq!(words(&[0xFE, 0xFF, 0, b'H', 0, b'i']), "Hi");
        assert_eq!(words(b"\xEF\xBB\xBFHi"), "Hi");
    }
}
