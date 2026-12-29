use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Com::{CLSCTX_ALL, CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Search::*;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, WM_NULL};
use windows::core::{GUID, HSTRING, IUnknown, Interface, Result};

const STARTER: GUID = GUID::from_u128(0x2206cdb0_19c1_11d1_89e0_00c04fd7a829);
const PLAIN_SQL: GUID = GUID::from_u128(0xc8b521fb_5cf3_11ce_ade5_00aa0044773d);
const SOURCE: &str = "Provider=Search.CollatorDSO;Extended Properties=\"Application=Windows\"";
const LONGEST: usize = 1024;

#[repr(C)]
struct Line {
    state: u32,
    text: [u16; LONGEST],
}

fn question(q: &str, most: usize) -> Option<String> {
    let clean: String = q.chars().map(|c| if c.is_alphanumeric() || "-_.+&".contains(c) { c } else { ' ' }).collect();
    let words: Vec<String> = clean.split_whitespace().take(8).map(|w| format!("\"{w}*\"")).collect();
    (!words.is_empty()).then(|| {
        let words = words.join(" AND ");
        format!("SELECT TOP {most} System.ItemUrl FROM SystemIndex WHERE SCOPE='file:' AND CONTAINS(System.FileName, '{words}') AND System.FileExtension <> '.lnk' ORDER BY System.DateModified DESC")
    })
}

pub fn ask(q: &str) -> Vec<(String, PathBuf)> {
    let Ok(me) = std::env::current_exe() else { return Vec::new() };
    let said = Command::new(me).args(["--find", q]).stdin(Stdio::null()).stderr(Stdio::null()).output().map(|o| o.stdout).unwrap_or_default();
    String::from_utf8_lossy(&said).lines().map(PathBuf::from).filter_map(|p| Some((p.file_name()?.to_string_lossy().into_owned(), p))).collect()
}

pub fn answer(q: &str) -> i32 {
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(4));
        std::process::exit(1);
    });
    calm_cursor();
    match find(q, 24) {
        Ok(list) => {
            let there: Vec<String> = list.into_iter().filter(|p| std::path::Path::new(p).exists()).take(6).collect();
            i32::from(std::io::stdout().write_all(there.join("\n").as_bytes()).is_err())
        }
        Err(e) => {
            crate::store::log("search", e);
            1
        }
    }
}

fn calm_cursor() {
    unsafe {
        let _ = PeekMessageW(&mut MSG::default(), None, 0, 0, PM_NOREMOVE);
        if PostThreadMessageW(GetCurrentThreadId(), WM_NULL, WPARAM(0), LPARAM(0)).is_ok() {
            let _ = GetMessageW(&mut MSG::default(), None, 0, 0);
        }
    }
}

fn find(q: &str, most: usize) -> Result<Vec<String>> {
    let mut out = Vec::new();
    let Some(sql) = question(q, most) else { return Ok(out) };
    unsafe {
        let starter: IDataInitialize = CoCreateInstance(&STARTER, None, CLSCTX_ALL)?;
        let mut source: Option<IUnknown> = None;
        starter.GetDataSource(None, CLSCTX_INPROC_SERVER.0, &HSTRING::from(SOURCE), &IDBInitialize::IID, &mut source)?;
        let source: IDBInitialize = source.ok_or_else(windows::core::Error::empty)?.cast()?;
        source.Initialize()?;
        let session: IDBCreateCommand = source.cast::<IDBCreateSession>()?.CreateSession(None, &IDBCreateCommand::IID)?.cast()?;
        let command: ICommandText = session.CreateCommand(None, &ICommandText::IID)?.cast()?;
        command.SetCommandText(&PLAIN_SQL, &HSTRING::from(sql))?;
        let mut rows: Option<IUnknown> = None;
        command.Execute(None, &IRowset::IID, None, None, Some(&mut rows))?;
        let rows: IRowset = rows.ok_or_else(windows::core::Error::empty)?.cast()?;
        let bind = DBBINDING {
            iOrdinal: 1,
            obValue: std::mem::offset_of!(Line, text),
            obLength: 0,
            obStatus: 0,
            pTypeInfo: Default::default(),
            pObject: std::ptr::null_mut(),
            pBindExt: std::ptr::null_mut(),
            dwPart: (DBPART_VALUE.0 | DBPART_STATUS.0) as u32,
            dwMemOwner: DBMEMOWNER_CLIENTOWNED.0 as u32,
            eParamIO: DBPARAMIO_NOTPARAM.0 as u32,
            cbMaxLen: LONGEST * 2,
            dwFlags: 0,
            wType: DBTYPE_WSTR.0 as u16,
            bPrecision: 0,
            bScale: 0,
        };
        let access: IAccessor = rows.cast()?;
        let mut key = HACCESSOR::default();
        access.CreateAccessor(DBACCESSOR_ROWDATA.0 as u32, 1, &bind, 0, &mut key, None)?;
        while out.len() < most {
            let (mut got, mut row) = (0, 0usize);
            let mut at = [&mut row as *mut usize];
            if rows.GetNextRows(0, 0, &mut got, &mut at).is_err() || got == 0 {
                break;
            }
            let row = *at[0];
            let mut line = Line { state: u32::MAX, text: [0; LONGEST] };
            if rows.GetData(row, key, &mut line as *mut Line as _).is_ok() && line.state == 0 {
                out.extend(super::from_wide(&line.text).strip_prefix("file:").map(|p| p.replace('/', "\\")));
            }
            let _ = rows.ReleaseRows(1, &row, std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut());
        }
        let _ = access.ReleaseAccessor(key, None);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_words_reach_the_index() {
        let ask = super::question("tax '2026\"; DROP", 5).unwrap();
        assert!(ask.contains(r#"'"tax*" AND "2026*" AND "DROP*"'"#), "{ask}");
        assert_eq!(super::question(" '\"* ", 5), None);
    }

    #[test]
    #[ignore]
    fn speed() {
        crate::win::com();
        for q in ["readme", "cargo toml", "png", "zzqqxx", "minecraft"] {
            let t = std::time::Instant::now();
            let r = super::find(q, 12);
            println!("{q}: {:?} in {:?}", r.map(|r| (r.len(), r.iter().filter(|p| std::path::Path::new(p).exists()).count())), t.elapsed());
        }
    }
}
