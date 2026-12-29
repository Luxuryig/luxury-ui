use super::wide;
use std::path::PathBuf;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::core::{HSTRING, PCWSTR, Result};

pub struct Kind {
    pub name: &'static str,
    pub pattern: &'static str,
    pub ext: &'static str,
}

pub const PICTURES: Kind = Kind { name: "Pictures", pattern: "*.jpg;*.jpeg;*.jfif;*.png;*.bmp;*.webp;*.gif;*.tif;*.tiff;*.heic;*.avif;*.jxl", ext: "jpg" };
pub const BACKUP: Kind = Kind { name: "Luxury UI backup", pattern: "*.luxbackup", ext: "luxbackup" };
pub const ICONS: Kind = Kind { name: "Pictures and icons", pattern: "*.png;*.ico;*.jpg;*.jpeg;*.bmp", ext: "png" };
pub const SETUPS: Kind = Kind { name: "Luxury UI setup", pattern: "*.luxe", ext: "luxe" };
pub const TEXT: Kind = Kind { name: "Text file", pattern: "*.txt;*.md;*.log", ext: "txt" };
pub const CODE: Kind = Kind { name: "Lua code", pattern: "*.lua;*.luau", ext: "lua" };
pub const PNG: Kind = Kind { name: "PNG picture", pattern: "*.png", ext: "png" };

unsafe fn finish(d: &IFileDialog, owner: HWND, kind: &Kind) -> Result<PathBuf> {
    let (n, p, e) = (wide(crate::lang::tr(kind.name)), wide(kind.pattern), wide(kind.ext));
    unsafe {
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(n.as_ptr()), pszSpec: PCWSTR(p.as_ptr()) }])?;
        d.SetDefaultExtension(PCWSTR(e.as_ptr()))?;
        ask(d, owner)
    }
}

unsafe fn ask(d: &IFileDialog, owner: HWND) -> Result<PathBuf> {
    unsafe {
        d.SetOptions(d.GetOptions()? | FOS_FORCEFILESYSTEM)?;
        d.Show(Some(owner))?;
        let name = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = PathBuf::from(name.to_string().unwrap_or_default());
        CoTaskMemFree(Some(name.0 as _));
        Ok(path)
    }
}

pub fn open(owner: HWND, kind: &Kind) -> Option<PathBuf> {
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        finish(&windows::core::Interface::cast(&d).ok()?, owner, kind).ok()
    }
}

pub fn folder(owner: HWND) -> Option<PathBuf> {
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS).ok()?;
        ask(&windows::core::Interface::cast(&d).ok()?, owner).ok()
    }
}

pub fn save(owner: HWND, kind: &Kind, name: &str) -> Option<PathBuf> {
    let clean: String = name.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '-' } else { c }).collect();
    unsafe {
        let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetFileName(&HSTRING::from(clean)).ok()?;
        finish(&windows::core::Interface::cast(&d).ok()?, owner, kind).ok()
    }
}
