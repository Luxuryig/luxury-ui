use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::Win32::Storage::FileSystem::GetDriveTypeW;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::Common::IObjectArray;
use windows::Win32::UI::Shell::{ADLT_RECENT, ApplicationDocumentLists, IApplicationDocumentLists, IShellItem, SIGDN_FILESYSPATH};
use windows::core::{HSTRING, Result};

const MOST: usize = 5;

fn here(path: &Path) -> bool {
    const REMOTE: u32 = 4;
    let p = path.to_string_lossy();
    !p.starts_with(r"\\") && p.get(..3).is_some_and(|root| unsafe { GetDriveTypeW(&HSTRING::from(root)) } != REMOTE)
}

unsafe fn read(app: &str) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    unsafe {
        let lists: IApplicationDocumentLists = CoCreateInstance(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER)?;
        lists.SetAppID(&HSTRING::from(app))?;
        let found: IObjectArray = lists.GetList(ADLT_RECENT, 20)?;
        for i in 0..found.GetCount()? {
            let Ok(name) = found.GetAt::<IShellItem>(i).and_then(|item| item.GetDisplayName(SIGDN_FILESYSPATH)) else { continue };
            let path = PathBuf::from(name.to_string().unwrap_or_default());
            CoTaskMemFree(Some(name.0 as _));
            if out.len() < MOST && path.is_absolute() && here(&path) && path.is_file() {
                out.push(path);
            }
        }
    }
    Ok(out)
}

pub fn of(app: &str) -> Vec<PathBuf> {
    let (send, wait) = std::sync::mpsc::channel();
    let app = app.to_string();
    super::thread("recent", move || drop(send.send(unsafe { read(&app) }.unwrap_or_default())));
    wait.recv_timeout(Duration::from_millis(150)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn recent_files_are_found() {
        let _ = crate::win::com();
        let apps = crate::win::apps::list().unwrap();
        let from = std::time::Instant::now();
        let sums: Vec<usize> = apps.iter().map(|a| super::of(&a.id).len()).collect();
        println!("{} apps, {} with recent files, {} files, {:?} for each", apps.len(), sums.iter().filter(|n| **n > 0).count(), sums.iter().sum::<usize>(), from.elapsed() / apps.len() as u32);
    }
}
