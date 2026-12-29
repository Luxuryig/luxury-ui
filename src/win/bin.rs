use windows::Win32::UI::Shell::{SHEmptyRecycleBinW, SHQUERYRBINFO, SHQueryRecycleBinW};
use windows::core::PCWSTR;

pub fn count() -> usize {
    let mut info = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    let done = unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut info) }.is_ok();
    if done { info.i64NumItems.max(0) as usize } else { 0 }
}

pub fn open() {
    super::shell_open("shell:RecycleBinFolder");
}

pub fn empty(done: impl FnOnce(usize) + Send + 'static) {
    super::thread("bin", move || {
        unsafe {
            let _ = SHEmptyRecycleBinW(None, PCWSTR::null(), 0);
        }
        done(count());
    });
}
