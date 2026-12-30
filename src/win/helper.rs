use super::apps::{self, App};
use crate::gfx::Image;
use std::io::{BufRead, BufReader, Read, Result, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::time::{Duration, Instant};

const REST: Duration = Duration::from_secs(2);
const LONGEST: Duration = Duration::from_secs(10);
const SIDE: u32 = 1024;

struct Helper {
    child: Child,
    ask: Option<ChildStdin>,
    said: BufReader<ChildStdout>,
    used: Instant,
}

impl Drop for Helper {
    fn drop(&mut self) {
        self.ask = None;
        let _ = self.child.wait();
    }
}

static NOW: Mutex<Option<Helper>> = Mutex::new(None);
static RESTING: AtomicBool = AtomicBool::new(false);

impl Helper {
    fn start() -> Option<Self> {
        let me = std::env::current_exe().ok()?;
        let r = Command::new(me).arg("--icons").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
        let mut child = r.inspect_err(|e| crate::store::log("icons", e)).ok()?;
        let (ask, said) = (child.stdin.take(), BufReader::new(child.stdout.take()?));
        Some(Self { child, ask, said, used: Instant::now() })
    }

    fn icon(&mut self, id: &str, size: i32) -> Result<Option<Image>> {
        if let Some(ask) = &mut self.ask {
            ask.write_all(format!("{size} {id}\n").as_bytes())?;
        }
        self.used = Instant::now();
        read(&mut self.said)
    }
}

fn read(from: &mut impl Read) -> Result<Option<Image>> {
    let mut head = [0; 8];
    from.read_exact(&mut head)?;
    let [w, h] = [0, 4].map(|n| u32::from_le_bytes([head[n], head[n + 1], head[n + 2], head[n + 3]]));
    if w == 0 || h == 0 {
        return Ok(None);
    }
    if w > SIDE || h > SIDE {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    let mut img = Image::blank(w, h);
    from.read_exact(&mut img.data)?;
    Ok(Some(img))
}

fn write(to: &mut impl Write, img: Option<&Image>) -> Result<()> {
    let img = img.filter(|i| i.w <= SIDE && i.h <= SIDE);
    let (w, h) = img.map_or((0, 0), |i| (i.w, i.h));
    to.write_all(&w.to_le_bytes())?;
    to.write_all(&h.to_le_bytes())?;
    to.write_all(img.map_or(&[], |i| &i.data))?;
    to.flush()
}

pub fn icon(id: &str, size: i32) -> Option<Image> {
    if cfg!(test) || id.contains(['\n', '\r']) {
        return apps::icon(id, size);
    }
    let mut now = NOW.lock().unwrap_or_else(|e| e.into_inner());
    if now.is_none() {
        *now = Helper::start();
    }
    let Some(h) = now.as_mut() else { return apps::icon(id, size) };
    match h.icon(id, size) {
        Ok(img) => img,
        Err(e) => {
            crate::store::log("icons", e);
            *now = None;
            None
        }
    }
}

pub fn rest() {
    if RESTING.swap(true, SeqCst) {
        return;
    }
    loop {
        std::thread::sleep(REST);
        let mut now = NOW.lock().unwrap_or_else(|e| e.into_inner());
        if now.as_ref().is_none_or(|h| h.used.elapsed() >= REST) {
            *now = None;
            RESTING.store(false, SeqCst);
            return;
        }
    }
}

pub fn apps() -> windows::core::Result<Vec<App>> {
    let ask = || {
        let me = std::env::current_exe().ok()?;
        let o = Command::new(me).arg("--apps").stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
        o.status.success().then(|| unpack(&String::from_utf8_lossy(&o.stdout)))
    };
    let found = if cfg!(test) { None } else { ask() };
    found.map_or_else(apps::list, Ok)
}

fn pack(list: &[App]) -> String {
    let plain = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    list.iter().map(|a| format!("{}\t{}\t{}\n", plain(&a.id), plain(&a.name), plain(&a.target))).collect()
}

fn unpack(s: &str) -> Vec<App> {
    let one = |l: &str| {
        let mut p = l.split('\t').map(String::from);
        Some(App { id: p.next()?, name: p.next()?, target: p.next()? })
    };
    s.lines().filter_map(one).collect()
}

fn watch() -> &'static AtomicU64 {
    static LEFT: AtomicU64 = AtomicU64::new(u64::MAX);
    std::thread::spawn(|| {
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let left = LEFT.load(SeqCst);
            if left == 0 {
                std::process::exit(1);
            }
            if left != u64::MAX {
                let _ = LEFT.compare_exchange(left, left - 1, SeqCst, SeqCst);
            }
        }
    });
    &LEFT
}

pub fn give_apps() -> i32 {
    watch().store(LONGEST.as_secs() * 3, SeqCst);
    match apps::list() {
        Ok(l) => i32::from(std::io::stdout().write_all(pack(&l).as_bytes()).is_err()),
        Err(e) => {
            crate::store::log("apps", e);
            1
        }
    }
}

pub fn give_icons() -> i32 {
    let left = watch();
    let mut out = std::io::stdout().lock();
    for l in std::io::stdin().lock().lines() {
        let Ok(l) = l else { break };
        left.store(LONGEST.as_secs(), SeqCst);
        let img = l.split_once(' ').and_then(|(size, id)| apps::icon(id, size.parse().ok()?));
        left.store(u64::MAX, SeqCst);
        if write(&mut out, img.as_ref()).is_err() {
            break;
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_arrive_whole() {
        let mut img = Image::blank(3, 2);
        img.data.iter_mut().enumerate().for_each(|(n, b)| *b = n as u8);
        let mut pipe = Vec::new();
        write(&mut pipe, Some(&img)).unwrap();
        write(&mut pipe, None).unwrap();
        write(&mut pipe, Some(&img)).unwrap();
        let mut from = pipe.as_slice();
        for want in [Some(()), None, Some(())] {
            let got = read(&mut from).unwrap();
            assert_eq!(got.map(|i| (i.w, i.h, i.data)), want.map(|_| (3, 2, img.data.clone())));
        }
        assert!(read(&mut from).is_err());
        assert!(read(&mut [255u8; 9].as_slice()).is_err());
    }

    #[test]
    fn apps_arrive_whole() {
        let app = |id: &str, name: &str, target: &str| App { id: id.into(), name: name.into(), target: target.into() };
        let back = unpack(&pack(&[app("a!b", "Caf\u{E9}", ""), app("c", "Two\tparts", r"C:\x y\z.exe")]));
        let got: Vec<_> = back.iter().map(|a| (a.id.as_str(), a.name.as_str(), a.target.as_str())).collect();
        assert_eq!(got, [("a!b", "Caf\u{E9}", ""), ("c", "Two parts", r"C:\x y\z.exe")]);
    }
}
