use windows::Win32::Networking::WinHttp::*;
use std::time::{Duration, Instant};
use windows::core::{HSTRING, PCWSTR, Result, w};

fn longest(most: usize) -> Duration {
    Duration::from_secs((most as u64 / 4096).clamp(300, 7200))
}

struct Handle(*mut core::ffi::c_void);

impl Handle {
    fn new(h: *mut core::ffi::c_void) -> Result<Self> {
        if h.is_null() { Err(windows::core::Error::from_thread()) } else { Ok(Self(h)) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

pub fn get(host: &str, path: &str, most: usize) -> Result<Vec<u8>> {
    fetch(host, path, most, true).map(|f| f.0)
}

pub fn get_from(host: &str, path: &str, most: usize) -> Result<(Vec<u8>, String)> {
    fetch(host, path, most, true)
}

pub fn get_only(host: &str, path: &str, most: usize) -> Result<Vec<u8>> {
    fetch(host, path, most, false).map(|f| f.0)
}

fn fetch(host: &str, path: &str, most: usize, moves: bool) -> Result<(Vec<u8>, String)> {
    let started = Instant::now();
    unsafe {
        let session = Handle::new(WinHttpOpen(w!("LuxuryUI"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(session.0, 8000, 8000, 8000, 8000)?;
        let conn = Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), 443, 0))?;
        let req = Handle::new(WinHttpOpenRequest(conn.0, w!("GET"), &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        if !moves {
            let never = WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_le_bytes();
            WinHttpSetOption(Some(req.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&never))?;
        }
        WinHttpSendRequest(req.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(req.0, std::ptr::null_mut())?;
        let (mut status, mut size) = (0u32, 4u32);
        WinHttpQueryHeaders(req.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut status as *mut u32 as _), &mut size, std::ptr::null_mut())?;
        if status != 200 {
            return Err(windows::core::Error::new(windows::Win32::Foundation::E_FAIL, format!("the server answered {status}")));
        }
        let mut out = Vec::new();
        let mut buf = [0u8; 16 * 1024];
        loop {
            let mut n = 0;
            WinHttpReadData(req.0, buf.as_mut_ptr() as _, buf.len() as u32, &mut n)?;
            if n == 0 {
                let (mut from, mut size) = ([0u16; 2048], 4096u32);
                let known = WinHttpQueryOption(req.0, WINHTTP_OPTION_URL, Some(from.as_mut_ptr() as _), &mut size).is_ok();
                return Ok((out, if known { super::from_wide(&from) } else { String::new() }));
            }
            if started.elapsed() > longest(most) {
                return Err(windows::core::Error::new(windows::Win32::Foundation::E_FAIL, "the answer takes too long"));
            }
            if out.len() + n as usize > most {
                return Err(windows::core::Error::new(windows::Win32::Foundation::E_FAIL, "the answer is too long"));
            }
            out.extend_from_slice(&buf[..n as usize]);
        }
    }
}
