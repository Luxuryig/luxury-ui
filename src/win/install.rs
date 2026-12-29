use super::{ipc, registry, windows as wins};
use crate::{guard, store, window};
use std::fs;
use std::io::{Error, ErrorKind};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IPersistFile};
use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Programs, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellLink};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
use windows::core::{GUID, HSTRING, Interface};

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\LuxuryUI";
const NAME: &str = "Luxury UI";
const EXE: &str = "luxury.exe";
const RESTORE: &str = "Restore Windows.cmd";
const RESTORE_TEXT: &str = include_str!("../../assets/Restore Windows.cmd");
const HIDDEN: u32 = 0x0800_0000;
const CLEAN_UP: &str = r#""for /l %i in (1,1,60) do @if exist "%LUXURY_FILE%" (del /f /q "%LUXURY_FILE%" & ping -n 2 127.0.0.1) else (rd "%LUXURY_DIR%" & exit)""#;

pub fn is_setup() -> bool {
    std::env::current_exe().ok().and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_lowercase())).is_some_and(|s| s.contains("setup"))
}

pub fn installed() -> Option<PathBuf> {
    registry::get_str(registry::USER, KEY, "InstallLocation").map(PathBuf::from).filter(|p| p.join(EXE).is_file())
}

pub fn usual_place() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Programs").join(NAME)
}

pub fn inside(folder: PathBuf) -> PathBuf {
    if folder.file_name().is_some_and(|n| n.eq_ignore_ascii_case(NAME)) { folder } else { folder.join(NAME) }
}

pub fn open(dir: &Path) -> std::io::Result<()> {
    Command::new(dir.join(EXE)).spawn().map(drop)
}

fn known(folder: &GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(folder, KF_FLAG_DEFAULT, None).ok()?;
        let path = p.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(p.0 as _));
        path
    }
}

fn links() -> [Option<PathBuf>; 2] {
    [&FOLDERID_Programs, &FOLDERID_Desktop].map(|f| known(f).map(|d| d.join(format!("{NAME}.lnk"))))
}

fn link(at: &Path, exe: &Path) -> windows::core::Result<()> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&HSTRING::from(exe))?;
        l.SetWorkingDirectory(&HSTRING::from(exe.parent().unwrap_or(exe)))?;
        l.SetDescription(&HSTRING::from(env!("CARGO_PKG_DESCRIPTION")))?;
        l.cast::<IPersistFile>()?.Save(&HSTRING::from(at), true)
    }
}

fn close_all() -> Result<(), String> {
    if let Some(h) = window::find("LuxuryStudio") {
        unsafe {
            let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
    let on = || ipc::host().is_some() || ipc::guard().is_some();
    if on() {
        ipc::stop();
    }
    let end = Instant::now() + Duration::from_secs(15);
    while on() || window::find("LuxuryStudio").is_some() {
        if Instant::now() > end {
            return Err(if on() { format!("Luxury UI is still running. Press {}, then try again.", guard::PANIC_KEYS) } else { "Close the Luxury UI window, then try again.".into() });
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

fn place(data: &[u8], to: &Path) -> std::io::Result<()> {
    let new = to.with_extension("new");
    let mut f = fs::File::create(&new)?;
    std::io::Write::write_all(&mut f, data)?;
    f.sync_all()?;
    drop(f);
    let mut last = Error::from(ErrorKind::Other);
    for _ in 0..40 {
        match fs::rename(&new, to) {
            Ok(()) => return Ok(()),
            Err(e) => last = e,
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = fs::remove_file(&new);
    Err(last)
}

fn copy_to(dir: &Path) -> std::io::Result<usize> {
    let data = fs::read(std::env::current_exe()?)?;
    fs::create_dir_all(dir)?;
    place(&data, &dir.join(EXE))?;
    fs::write(dir.join(RESTORE), RESTORE_TEXT)?;
    Ok(data.len())
}

pub fn install(dir: &Path, desktop: bool) -> Result<bool, String> {
    let before = ipc::guard().or(ipc::host()).map(wins::exe_of).filter(|p| !p.is_empty());
    let again = |exe: &Path| Command::new(exe).arg("--guard").spawn().inspect_err(|e| store::log("setup", e)).is_ok();
    let done = close_all().and_then(|_| {
        copy_to(dir).map_err(|e| {
            store::log("setup", format!("{}: {e}", dir.display()));
            match e.kind() {
                ErrorKind::PermissionDenied => "Windows did not allow writing to this folder. Pick another one.".into(),
                ErrorKind::StorageFull => "There is not enough free space here. Pick another folder.".into(),
                _ => format!("Could not copy the app. {e}"),
            }
        })
    });
    let size = match done {
        Ok(size) => size,
        Err(e) => {
            if let Some(old) = before.filter(|_| ipc::guard().is_none()) {
                again(Path::new(&old));
            }
            return Err(e);
        }
    };
    let exe = dir.join(EXE);
    let [menu, desk] = links();
    for at in [menu, desk.filter(|_| desktop)].into_iter().flatten() {
        if let Err(e) = link(&at, &exe) {
            store::log("setup", format!("{}: {e}", at.display()));
        }
    }
    let shown = exe.display();
    for (name, value) in [
        ("DisplayName", NAME.to_string()),
        ("DisplayVersion", env!("CARGO_PKG_VERSION").into()),
        ("DisplayIcon", shown.to_string()),
        ("Publisher", NAME.into()),
        ("InstallLocation", dir.display().to_string()),
        ("UninstallString", format!("\"{shown}\" --uninstall")),
        ("QuietUninstallString", format!("\"{shown}\" --uninstall --quiet")),
    ] {
        registry::set_str(KEY, name, &value);
    }
    for (name, value) in [("EstimatedSize", size as u32 / 1024), ("NoModify", 1), ("NoRepair", 1)] {
        registry::set_u32(KEY, name, value);
    }
    if installed().is_none() {
        return Err("Windows did not save the installation. Try again.".into());
    }
    registry::move_autostart(&exe);
    Ok(before.is_some() && again(&exe))
}

pub fn replace(target: &Path, on: bool, open: bool) -> i32 {
    let on = on || ipc::guard().or(ipc::host()).is_some();
    let mut open = open || window::find("LuxuryStudio").is_some();
    let start = |arg: Option<&str>| {
        if let Err(e) = Command::new(target).args(arg).spawn() {
            store::log("update", e);
        }
    };
    let done = close_all().and_then(|_| {
        let data = std::env::current_exe().and_then(fs::read).map_err(|e| e.to_string())?;
        super::update::keep_old(target);
        place(&data, target).or_else(|e| {
            open |= window::find("LuxuryStudio").is_some();
            close_all().map_err(|_| e).and_then(|_| place(&data, target))
        })
        .map_err(|e| format!("{}: {e}", target.display()))
    });
    match &done {
        Ok(()) if installed().is_some_and(|d| d.join(EXE).as_os_str().eq_ignore_ascii_case(target)) => registry::set_str(KEY, "DisplayVersion", env!("CARGO_PKG_VERSION")),
        Ok(()) => {}
        Err(e) => store::log("update", e),
    }
    if on && ipc::guard().is_none() {
        start(Some("--guard"));
    }
    if open && window::find("LuxuryStudio").is_none() {
        start(None);
    }
    done.is_err() as i32
}

pub fn remove(wipe: bool) -> Result<PathBuf, String> {
    let dir = installed().ok_or("Luxury UI is not installed on this PC.")?;
    close_all()?;
    if guard::restore() != 0 {
        return Err("Windows could not put everything back yet. Wait a moment, then try again.".into());
    }
    registry::switch_autostart(false);
    registry::forget_startup();
    let exe = dir.join(EXE);
    let ours = exe.to_string_lossy().to_lowercase();
    for at in links().into_iter().flatten().filter(|p| target(p).is_some_and(|t| t.to_lowercase() == ours)) {
        let _ = fs::remove_file(at);
    }
    let _ = fs::remove_file(dir.join(RESTORE));
    if wipe {
        if let Err(e) = fs::remove_dir_all(store::root())
            && e.kind() != ErrorKind::NotFound
        {
            return Err(format!("Your setups could not be deleted. {e}"));
        }
    } else {
        let mut state = store::load_state();
        if std::mem::take(&mut state.autostart) {
            let _ = store::save_state(&state);
        }
    }
    super::update::forget();
    registry::delete_tree(KEY);
    Ok(dir)
}

fn target(at: &Path) -> Option<String> {
    use windows::Win32::System::Com::STGM_READ;
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(at), STGM_READ).ok()?;
        let mut b = [0u16; 1024];
        l.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?;
        Some(super::from_wide(&b)).filter(|s| !s.is_empty())
    }
}

pub fn clean_up(dir: &Path) {
    let Some(windows) = std::env::var_os("SystemRoot").map(PathBuf::from) else { return };
    let r = Command::new(windows.join("System32").join("cmd.exe"))
        .args(["/d", "/q", "/c"])
        .raw_arg(CLEAN_UP)
        .env("LUXURY_FILE", dir.join(EXE))
        .env("LUXURY_DIR", dir)
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(HIDDEN)
        .spawn();
    if let Err(e) = r {
        store::log("setup", e);
    }
}
