use super::windows::Win;
use crate::gfx::Image;
use windows::Win32::Foundation::{PROPERTYKEY, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO, PrivateExtractIconsW};
use windows::core::{GUID, HSTRING, Interface, PWSTR, Result, w};

#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub id: String,
    pub name: String,
    pub target: String,
}

impl App {
    pub fn named(&self, w: &Win) -> bool {
        !w.app_id.is_empty() && w.app_id.eq_ignore_ascii_case(&self.id)
    }

    pub fn runs(&self, w: &Win) -> bool {
        let files = self.id.eq_ignore_ascii_case("Microsoft.Windows.Explorer") && w.exe.to_lowercase().ends_with(r"\explorer.exe");
        files || !self.target.is_empty() && w.exe.eq_ignore_ascii_case(&self.target)
    }
}

const LINK_ARGUMENTS: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x436F2667_14E2_4FEB_B30A_146C53B5B674), pid: 100 };
const LINK_TARGET: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xB9B4B3FC_2B51_4A42_B5D8_324146AFCF25), pid: 2 };

unsafe fn take(p: PWSTR) -> String {
    unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}

pub fn list() -> Result<Vec<App>> {
    let mut out = Vec::new();
    unsafe {
        let folder: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut slot = [None];
            let mut got = 0;
            if items.Next(&mut slot, Some(&mut got)).is_err() || got == 0 {
                break;
            }
            let Some(item) = slot[0].take() else { break };
            let (Ok(name), Ok(id)) = (item.GetDisplayName(SIGDN_NORMALDISPLAY), item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING)) else { continue };
            let (name, id) = (take(name), take(id));
            let target = item.cast::<IShellItem2>().and_then(|i| i.GetString(&LINK_TARGET)).map(|p| take(p)).unwrap_or_default();
            if !name.is_empty() && !id.is_empty() && !id.starts_with("http") {
                out.push(App { id, name, target });
            }
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    Ok(out)
}

pub fn launch(id: &str) {
    super::shell_open(&format!(r"shell:AppsFolder\{id}"));
}

pub fn open_with(id: &str, target: &str, files: &[String]) {
    if target.to_lowercase().ends_with(".exe") {
        let own = unsafe { SHCreateItemFromParsingName::<_, _, IShellItem2>(&HSTRING::from(format!(r"shell:AppsFolder\{id}")), None).and_then(|i| i.GetString(&LINK_ARGUMENTS)).map(|p| take(p)) }.unwrap_or_default();
        let list = std::iter::once(own).filter(|a| !a.is_empty()).chain(files.iter().map(|f| if f.ends_with('\\') { format!("\"{f}\\\"") } else { format!("\"{f}\"") })).collect::<Vec<_>>().join(" ");
        super::start(w!("open"), target, &list);
        return;
    }
    let give = |f: &String| unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(f), None)?;
        let list: IShellItemArray = SHCreateShellItemArrayFromShellItem(&item)?;
        let starter: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_ALL)?;
        starter.ActivateForFile(&HSTRING::from(id), &list, w!("open"))
    };
    for f in files {
        if let Err(e) = give(f) {
            crate::store::log("open with", e);
        }
    }
}

pub fn launch_as_admin(id: &str) {
    if !super::shell_do(w!("runas"), &format!(r"shell:AppsFolder\{id}")) {
        launch(id);
    }
}

pub fn icon_file(name: &str, ext: &str) -> std::path::PathBuf {
    let clean: String = name.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '-' } else { c }).collect();
    crate::store::icons_dir().join(format!("{clean}.{ext}"))
}

pub fn own_icon(name: &str) -> Option<std::path::PathBuf> {
    ["png", "ico", "jpg"].iter().map(|e| icon_file(name, e)).find(|f| f.is_file())
}

pub fn pack_dir() -> std::path::PathBuf {
    crate::store::icons_dir().join("pack")
}

pub fn chosen_icon(name: &str) -> Option<std::path::PathBuf> {
    own_icon(name).or_else(|| Some(pack_dir().join(icon_file(name, "png").file_name()?)).filter(|f| f.is_file()))
}

fn words(name: &str) -> Vec<String> {
    name.to_lowercase().split(|c: char| !c.is_alphanumeric() && !"+#".contains(c)).filter(|w| !w.is_empty()).map(String::from).collect()
}

const COMMON: [&str; 14] = ["desktop", "launcher", "player", "settings", "installer", "store", "manager", "viewer", "help", "tools", "update", "documentation", "center", "client"];

pub fn best_match<'a>(app: &str, files: &'a [std::path::PathBuf]) -> Option<&'a std::path::PathBuf> {
    let name = words(app);
    let same = |f: &std::path::PathBuf, want: &[String]| f.file_stem().is_some_and(|s| words(&s.to_string_lossy()).concat() == want.concat());
    let last = name.last().filter(|w| name.len() > 1 && w.chars().count() > 3 && name[0] != "uninstall" && !COMMON.contains(&w.as_str())).cloned();
    files.iter().find(|f| !name.is_empty() && same(f, &name)).or_else(|| last.and_then(|w| files.iter().find(|f| same(f, std::slice::from_ref(&w)))))
}

pub const DESKTOP: &str = "windows:109";
pub const BIN_FULL: &str = "windows:54";
pub const BIN_EMPTY: &str = "windows:55";

fn windows_icon(id: i32, size: i32) -> Option<Image> {
    let file = std::path::PathBuf::from(std::env::var_os("SystemRoot")?).join(r"System32\imageres.dll");
    let mut name = [0u16; 260];
    file.to_string_lossy().encode_utf16().take(259).zip(&mut name).for_each(|(c, slot)| *slot = c);
    unsafe {
        let mut found = [HICON::default()];
        PrivateExtractIconsW(&name, -id, size, size, Some(&mut found), None, 0);
        if found[0].is_invalid() {
            return None;
        }
        let mut info = ICONINFO::default();
        let read = GetIconInfo(found[0], &mut info);
        let _ = DestroyIcon(found[0]);
        read.ok()?;
        let img = pixels(info.hbmColor);
        let _ = DeleteObject(info.hbmColor.into());
        let _ = DeleteObject(info.hbmMask.into());
        let mut img = img?;
        for p in img.data.chunks_exact_mut(4) {
            let a = p[3] as u32;
            p[..3].iter_mut().for_each(|c| *c = ((*c as u32 * a + 127) / 255) as u8);
        }
        Some(img)
    }
}

pub fn icon(id_or_path: &str, size: i32) -> Option<Image> {
    if let Some(id) = id_or_path.strip_prefix("windows:") {
        return windows_icon(id.parse().ok()?, size);
    }
    if id_or_path.starts_with(['\\', '/']) {
        return None;
    }
    let absolute = std::path::Path::new(id_or_path).is_absolute();
    let path = if absolute { id_or_path.to_string() } else { format!(r"shell:AppsFolder\{id_or_path}") };
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
        let program = std::path::Path::new(id_or_path).extension().is_none_or(|e| ["exe", "lnk", "url"].iter().any(|p| e.eq_ignore_ascii_case(p)));
        let kind = if !absolute || program { SIIGBF_ICONONLY } else { SIIGBF_RESIZETOFIT };
        let bmp = f.GetImage(SIZE { cx: size, cy: size }, kind).ok()?;
        let img = pixels(bmp);
        let _ = DeleteObject(bmp.into());
        img
    }
}

unsafe fn pixels(bmp: HBITMAP) -> Option<Image> {
    unsafe {
        let mut b = BITMAP::default();
        GetObjectW(bmp.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut BITMAP as _));
        if b.bmWidth <= 0 || b.bmHeight == 0 {
            return None;
        }
        let (w, h) = (b.bmWidth, b.bmHeight.abs());
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let mut img = Image::blank(w as u32, h as u32);
        let dc = GetDC(None);
        let rows = GetDIBits(dc, bmp, 0, h as u32, Some(img.data.as_mut_ptr() as _), &mut info, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        if rows == 0 {
            return None;
        }
        if img.data.chunks_exact(4).all(|p| p[3] == 0) {
            img.data.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        }
        Some(img)
    }
}

#[cfg(test)]
mod tests {
    use super::best_match;
    use std::path::PathBuf;

    #[test]
    #[ignore]
    fn cost() {
        crate::win::com();
        let now = || crate::win::sensors::process_memory(std::process::id()).unwrap_or(0) as f32 / 1048576.0;
        println!("start {:.1}", now());
        let list = super::list().unwrap();
        println!("list of {} {:.1}", list.len(), now());
        crate::win::give_back_memory();
        println!("given back {:.1}", now());
        for size in [32, 48, 64, 96, 256] {
            let n = list.iter().take(12).filter(|a| super::icon(&a.id, size).is_some()).count();
            crate::win::give_back_memory();
            println!("{n} icons of {size}: {:.1}", now());
        }
        let n = list.iter().take(40).filter(|a| super::icon(&a.id, 64).is_some()).count();
        println!("{n} icons of 64: {:.1}", now());
    }

    #[test]
    fn icon_packs_find_their_apps() {
        let files: Vec<PathBuf> = ["chrome.png", "Visual Studio Code.png", "spotify.ico", "ok.png"].map(PathBuf::from).into();
        let found = |app| best_match(app, &files).map(|f| f.to_string_lossy().into_owned());
        assert_eq!(found("Google Chrome").as_deref(), Some("chrome.png"));
        assert_eq!(found("Visual Studio Code").as_deref(), Some("Visual Studio Code.png"));
        assert_eq!(found("Spotify").as_deref(), Some("spotify.ico"));
        assert_eq!(found("Not ok"), None);
        assert_eq!(found("Uninstall Spotify"), None);
        assert_eq!(found("Chrome++"), None);
        assert_eq!(found("Paint"), None);
        assert_eq!(found(""), None);
    }
}
