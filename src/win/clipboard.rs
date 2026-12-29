use super::wide;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::core::{PCWSTR, w};

const TEXT: u32 = 13;

pub fn count() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

pub fn read() -> Option<String> {
    open_text().ok().flatten()
}

fn open_text() -> Result<Option<String>, ()> {
    unsafe {
        OpenClipboard(None).map_err(|_| ())?;
        let text = GetClipboardData(TEXT).ok().and_then(|h| {
            let g = HGLOBAL(h.0);
            let p = GlobalLock(g) as *const u16;
            if p.is_null() {
                return None;
            }
            let max = GlobalSize(g) / 2;
            let s = std::slice::from_raw_parts(p, max);
            let out = super::from_wide(s);
            let _ = GlobalUnlock(g);
            Some(out)
        });
        let _ = CloseClipboard();
        Ok(text)
    }
}

pub fn watch(h: HWND, on: bool) {
    let done = unsafe { if on { AddClipboardFormatListener(h) } else { RemoveClipboardFormatListener(h) } };
    if let Err(e) = done {
        crate::store::log("clipboard", e);
    }
}

fn private() -> bool {
    let has = |name: PCWSTR| unsafe { IsClipboardFormatAvailable(RegisterClipboardFormatW(name)).is_ok() };
    has(w!("ExcludeClipboardContentFromMonitorProcessing")) || has(w!("CanIncludeInClipboardHistory")) || has(w!("Clipboard Viewer Ignore"))
}

pub fn keepable() -> Result<Option<String>, ()> {
    if private() {
        return Ok(None);
    }
    Ok(open_text()?.filter(|t| !t.trim().is_empty() && t.len() <= 8000))
}

pub fn write(owner: HWND, s: &str) -> bool {
    let w = wide(s);
    unsafe {
        let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2) else { return false };
        let p = GlobalLock(g) as *mut u16;
        if p.is_null() {
            let _ = GlobalFree(Some(g));
            return false;
        }
        p.copy_from_nonoverlapping(w.as_ptr(), w.len());
        let _ = GlobalUnlock(g);
        let free = (0..6).any(|n| {
            std::thread::sleep(std::time::Duration::from_millis(n * 8));
            OpenClipboard(Some(owner)).is_ok()
        });
        if !free {
            let _ = GlobalFree(Some(g));
            return false;
        }
        let _ = EmptyClipboard();
        let ok = SetClipboardData(TEXT, Some(HANDLE(g.0))).is_ok();
        if !ok {
            let _ = GlobalFree(Some(g));
        }
        let _ = CloseClipboard();
        ok
    }
}
