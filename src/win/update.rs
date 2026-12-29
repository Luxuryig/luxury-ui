use super::web;
use crate::store::{self, log};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;
use windows::Win32::Security::Cryptography::*;

pub const HOST: &str = "luxury-ui.com";
const NEWS: &str = "/update.json";
const NOW: &str = env!("CARGO_PKG_VERSION");
const DAY: Duration = Duration::from_secs(20 * 3600);
const BEFORE: &str = "before.exe";
const LARGEST: usize = 64 << 20;
const KEY: &str = "dc053922d06d04245b7870e199f8559accd4df9bd4c3e6b7a16312a4a0cc88205d89d2d8738c3bf491ac0e89ae3c9912428711158206d821ed90022c1d2e9d6c";

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Newest,
    Ready(String),
    Offline,
    Refused,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Offer {
    version: String,
    path: String,
    size: usize,
    sha256: String,
    sign: String,
}

fn number(v: &str) -> Option<[u32; 3]> {
    let parts: Vec<u32> = v.split('.').map(|n| n.parse().ok()).collect::<Option<_>>()?;
    parts.try_into().ok()
}

fn newer(v: &str) -> bool {
    number(v).zip(number(NOW)).is_some_and(|(there, here)| there > here)
}

fn bytes(hex: &str) -> Option<Vec<u8>> {
    let h = hex.as_bytes();
    if h.len() % 2 != 0 {
        return None;
    }
    h.chunks_exact(2).map(|p| u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok()).collect()
}

pub fn sha256(data: &[u8]) -> Option<[u8; 32]> {
    let mut out = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut out) }.is_ok().then_some(out)
}

fn signed(text: &str, sign: &str) -> bool {
    let (Some(key), Some(sign), Some(hash)) = (bytes(KEY), bytes(sign), sha256(text.as_bytes())) else { return false };
    let mut blob = BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes().to_vec();
    blob.extend(32u32.to_le_bytes());
    blob.extend(key);
    unsafe {
        let mut h = BCRYPT_KEY_HANDLE::default();
        if BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, None, BCRYPT_ECCPUBLIC_BLOB, &mut h, &blob, 0).is_err() {
            return false;
        }
        let ok = BCryptVerifySignature(h, None, &hash, &sign, BCRYPT_FLAGS(0)).is_ok();
        let _ = BCryptDestroyKey(h);
        ok
    }
}

impl Offer {
    fn honest(&self) -> bool {
        let text = format!("Luxury UI\n{}\n{}\n{}\n{}", self.version, self.path, self.size, self.sha256);
        self.size <= LARGEST && signed(&text, &self.sign)
    }

    fn matches(&self, data: &[u8]) -> bool {
        data.len() == self.size && sha256(data).is_some_and(|h| bytes(&self.sha256).as_deref() == Some(&h))
    }

    fn file(&self) -> PathBuf {
        folder().join(format!("luxury-ui-{}.exe", self.version))
    }
}

fn folder() -> PathBuf {
    store::root().join("update")
}

pub fn possible() -> bool {
    std::env::current_exe().is_ok_and(|p| !p.to_string_lossy().to_lowercase().contains(r"\windowsapps\"))
}

fn offered() -> Option<Offer> {
    let o: Offer = serde_json::from_slice(&fs::read(folder().join("ready.json")).ok()?).ok()?;
    (newer(&o.version) && o.honest()).then_some(o)
}

fn waiting() -> Option<Offer> {
    offered().filter(|o| fs::read(o.file()).is_ok_and(|d| o.matches(&d)))
}

pub fn ready() -> Option<String> {
    waiting().map(|o| o.version)
}

pub fn due() -> bool {
    let file = folder().join("checked");
    let wait = if fs::read_to_string(&file).is_ok_and(|t| t.starts_with('-')) { DAY / 8 } else { DAY };
    let last = fs::metadata(file).and_then(|m| m.modified());
    last.ok().and_then(|t| t.elapsed().ok()).is_none_or(|t| t > wait)
}

fn note(reached: bool) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs());
    let text = format!("{}{now}", if reached { "" } else { "-" });
    if let Err(e) = fs::create_dir_all(folder()).and_then(|_| fs::write(folder().join("checked"), text)) {
        log("update", e);
    }
}

pub fn look() -> Status {
    let found = match web::get(HOST, NEWS, 16 * 1024) {
        Ok(d) => serde_json::from_slice::<Offer>(&d),
        Err(e) => {
            log("update", e);
            note(false);
            return ready().map_or(Status::Offline, Status::Ready);
        }
    };
    note(true);
    let o = match found {
        Ok(o) if !newer(&o.version) || fs::read_to_string(folder().join("skip")).is_ok_and(|s| s == o.version) => {
            forget();
            return Status::Newest;
        }
        Ok(o) if o.honest() => o,
        _ => {
            log("update", "the website offered something that is not signed by Luxury UI");
            return Status::Refused;
        }
    };
    if ready().as_ref() == Some(&o.version) {
        return Status::Ready(o.version);
    }
    let data = match web::get(HOST, &o.path, o.size) {
        Ok(d) => d,
        Err(e) => {
            log("update", e);
            note(false);
            return Status::Offline;
        }
    };
    if !o.matches(&data) {
        log("update", "the download is not the file that was signed");
        return Status::Refused;
    }
    match keep(&o, &data) {
        Ok(()) => Status::Ready(o.version),
        Err(e) => {
            log("update", e);
            Status::Refused
        }
    }
}

fn stays(e: &fs::DirEntry) -> bool {
    ["checked", "skip"].iter().any(|n| e.file_name() == *n)
}

pub fn keep_old(target: &std::path::Path) {
    let before = folder().join(BEFORE);
    if std::env::current_exe().is_ok_and(|e| e == before) {
        return;
    }
    if let Err(e) = fs::create_dir_all(folder()).and_then(|_| fs::write(&before, fs::read(target)?)) {
        log("update", e);
    }
}

pub fn go_back() -> bool {
    let before = folder().join(BEFORE);
    let Ok(target) = std::env::current_exe() else { return false };
    let been_here = newer(&fs::read_to_string(folder().join("skip")).unwrap_or_default());
    if been_here || !before.is_file() || target == before || fs::write(folder().join("skip"), NOW).is_err() {
        return false;
    }
    log("update", format!("version {NOW} keeps crashing, going back to the one before"));
    Command::new(before).arg("--update").arg(target).arg("--on").spawn().inspect_err(|e| log("update", e)).is_ok()
}

pub fn forget() {
    for e in fs::read_dir(folder()).into_iter().flatten().flatten().filter(|e| !stays(e) && e.file_name() != BEFORE) {
        let _ = fs::remove_file(e.path());
    }
}

pub fn clear_old() {
    let old = |p: &PathBuf| fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t > Duration::from_secs(3600));
    let left: Vec<PathBuf> = fs::read_dir(folder()).into_iter().flatten().flatten().filter(|e| !stays(e) && e.file_name() != BEFORE).map(|e| e.path()).filter(old).collect();
    if !left.is_empty() && waiting().is_none() {
        left.iter().for_each(|p| drop(fs::remove_file(p)));
    }
}

pub fn failed() -> bool {
    let tried = fs::read_to_string(folder().join("tried")).unwrap_or_default();
    newer(&tried)
}

pub fn start(asked: bool, on: bool, open: bool) -> bool {
    let (Some(o), Ok(target)) = (waiting(), std::env::current_exe()) else { return false };
    if !possible() || (failed() && !asked) || fs::write(folder().join("tried"), &o.version).is_err() {
        return false;
    }
    let mut c = Command::new(o.file());
    c.arg("--update").arg(target).args(on.then_some("--on")).args(open.then_some("--open"));
    let Ok(mut child) = c.spawn().inspect_err(|e| log("update", e)) else { return false };
    for _ in 0..12 {
        std::thread::sleep(Duration::from_millis(100));
        if let Ok(Some(s)) = child.try_wait() {
            log("update", format!("version {} ended early: {s}", o.version));
            return s.success();
        }
    }
    true
}

fn keep(o: &Offer, data: &[u8]) -> std::io::Result<()> {
    let part = o.file().with_extension(std::process::id().to_string());
    fs::write(&part, data)?;
    fs::rename(&part, o.file()).inspect_err(|_| drop(fs::remove_file(&part)))?;
    let _ = fs::remove_file(folder().join("tried"));
    store::write_json(&folder().join("ready.json"), o)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_later_versions_count() {
        assert!(number("0.10.0") > number("0.9.9"));
        assert!(!newer(NOW) && !newer("0.1.0") && !newer("later") && !newer("99.0"));
        assert!(newer("99.0.0"));
    }

    #[test]
    fn unsigned_files_are_refused() {
        let o = Offer { version: "99.0.0".into(), path: "/a.exe".into(), size: 3, sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(), sign: "00".repeat(64) };
        assert!(o.matches(b"abc") && !o.matches(b"abd"));
        assert!(!o.honest());
    }
}
