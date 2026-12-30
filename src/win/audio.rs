use crate::store::log;
use std::f32::consts::PI;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CLSCTX_ALL, STGM_READ, CoCreateInstance, CoTaskMemFree};
use windows::core::{HRESULT, HSTRING, IUnknown, IUnknown_Vtbl, Interface, PCWSTR, Result, interface};

fn device() -> Result<IMMDevice> {
    unsafe { CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)?.GetDefaultAudioEndpoint(eRender, eMultimedia) }
}

fn endpoint() -> Result<IAudioEndpointVolume> {
    unsafe { device()?.Activate(CLSCTX_ALL, None) }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Volume {
    pub level: f32,
    pub muted: bool,
}

pub fn volume() -> Volume {
    endpoint()
        .and_then(|e| unsafe { Ok(Volume { level: e.GetMasterVolumeLevelScalar()?, muted: e.GetMute()?.as_bool() }) })
        .unwrap_or_default()
}

pub fn set_volume(level: f32) {
    let _ = endpoint().and_then(|e| unsafe { e.SetMasterVolumeLevelScalar(level.clamp(0.0, 1.0), std::ptr::null()) });
}

pub fn set_mute(on: bool) {
    let _ = endpoint().and_then(|e| unsafe { e.SetMute(on, std::ptr::null()) });
}

#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub id: String,
    pub name: String,
    pub on: bool,
}

fn text_of(p: windows::core::PWSTR) -> String {
    unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}

pub fn outputs() -> Vec<Output> {
    let read = || unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let now = all.GetDefaultAudioEndpoint(eRender, eMultimedia).and_then(|d| d.GetId()).map(text_of).unwrap_or_default();
        let list = all.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut out = Vec::new();
        for i in 0..list.GetCount()? {
            let Ok(d) = list.Item(i) else { continue };
            let id = text_of(d.GetId()?);
            let name = d.OpenPropertyStore(STGM_READ).and_then(|s| s.GetValue(&NAME)).map(|v| v.to_string()).unwrap_or_default();
            out.push(Output { on: id == now, id, name });
        }
        Ok::<_, windows::core::Error>(out)
    };
    read().inspect_err(|e| log("outputs", e)).unwrap_or_default()
}

#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn mix_format(&self) -> HRESULT;
    fn device_format(&self) -> HRESULT;
    fn reset_format(&self) -> HRESULT;
    fn set_format(&self) -> HRESULT;
    fn period(&self) -> HRESULT;
    fn set_period(&self) -> HRESULT;
    fn share_mode(&self) -> HRESULT;
    fn set_share_mode(&self) -> HRESULT;
    fn value(&self) -> HRESULT;
    fn set_value(&self) -> HRESULT;
    fn choose(&self, id: PCWSTR, role: ERole) -> HRESULT;
}

const NAME: PROPERTYKEY = PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };
const POLICY: windows::core::GUID = windows::core::GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

pub fn use_output(id: &str) {
    let id = HSTRING::from(id);
    let done = unsafe {
        CoCreateInstance::<_, IPolicyConfig>(&POLICY, None, CLSCTX_ALL).and_then(|p| [eConsole, eMultimedia, eCommunications].into_iter().try_for_each(|role| p.choose(PCWSTR(id.as_ptr()), role).ok()))
    };
    if let Err(e) = done {
        log("output", e);
    }
}

static OURS: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn microphones() -> Result<Vec<(String, IAudioEndpointVolume)>> {
    let open = |d: IMMDevice| unsafe {
        let p = d.GetId()?;
        let id = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        Ok((id, d.Activate(CLSCTX_ALL, None)?))
    };
    unsafe {
        let list = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)?.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        Ok((0..list.GetCount()?).filter_map(|i| list.Item(i).and_then(open).inspect_err(|e| log("microphone", e)).ok()).collect())
    }
}

pub fn hears() -> Option<bool> {
    let all = microphones().inspect_err(|e| log("microphone", e)).ok()?;
    (!all.is_empty()).then(|| all.iter().any(|m| !is_off(&m.1)))
}

fn is_off(m: &IAudioEndpointVolume) -> bool {
    unsafe { m.GetMute() }.is_ok_and(|m| m.as_bool())
}

fn to_switch(all: &[(String, bool)], ours: &mut Vec<String>, on: bool) -> Vec<String> {
    let off = |want: bool| all.iter().filter(move |m| m.1 == want).map(|m| m.0.clone());
    if !on {
        let now: Vec<String> = off(false).collect();
        ours.extend(now.iter().filter(|m| !ours.contains(m)).cloned().collect::<Vec<_>>());
        return now;
    }
    let mine: Vec<String> = off(true).filter(|m| ours.contains(m)).collect();
    ours.clear();
    if mine.is_empty() { off(true).collect() } else { mine }
}

pub fn set_hears(on: bool) {
    let all = microphones().unwrap_or_default();
    let mut ours = OURS.lock().unwrap_or_else(|e| e.into_inner());
    let states: Vec<(String, bool)> = all.iter().map(|m| (m.0.clone(), is_off(&m.1))).collect();
    let turn = to_switch(&states, &mut ours, on);
    for (_, m) in all.iter().filter(|m| turn.contains(&m.0)) {
        if let Err(e) = unsafe { m.SetMute(!on, std::ptr::null()) } {
            log("microphone", e);
        }
    }
}

#[derive(Default)]
pub struct Source {
    pub exe: String,
    pub level: f32,
    live: bool,
    controls: Vec<ISimpleAudioVolume>,
}

impl Source {
    pub fn sample(exe: &str, level: f32) -> Self {
        Self { exe: exe.into(), level, ..Default::default() }
    }

    pub fn set(&mut self, level: f32) {
        self.level = level.clamp(0.0, 1.0);
        for c in &self.controls {
            unsafe {
                let _ = c.SetMasterVolume(self.level, std::ptr::null());
                if self.level > 0.0 {
                    let _ = c.SetMute(false, std::ptr::null());
                }
            }
        }
    }
}

pub fn sources(most: usize) -> Vec<Source> {
    let mut list: Vec<Source> = Vec::new();
    if let Err(e) = gather(&mut list) {
        log("app volume", e);
    }
    list.sort_by_key(|s| !s.live);
    list.truncate(most);
    list
}

fn gather(list: &mut Vec<Source>) -> Result<()> {
    unsafe {
        let all = device()?.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)?.GetSessionEnumerator()?;
        for i in 0..all.GetCount()? {
            let Ok(s) = all.GetSession(i).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
            let state = s.GetState().unwrap_or(AudioSessionStateExpired);
            let pid = s.GetProcessId().unwrap_or(0);
            let exe = super::windows::exe_by_pid(pid);
            if state == AudioSessionStateExpired || exe.is_empty() || pid == std::process::id() {
                continue;
            }
            let Ok(control) = s.cast::<ISimpleAudioVolume>() else { continue };
            let muted = control.GetMute().is_ok_and(|m| m.as_bool());
            let level = if muted { 0.0 } else { control.GetMasterVolume().unwrap_or(1.0) };
            let at = list.iter().position(|o| o.exe.eq_ignore_ascii_case(&exe)).unwrap_or_else(|| {
                list.push(Source { exe, ..Default::default() });
                list.len() - 1
            });
            let o = &mut list[at];
            o.level = o.level.max(level);
            o.live |= state == AudioSessionStateActive;
            o.controls.push(control);
        }
        Ok(())
    }
}

pub const BANDS: usize = 72;
const N: usize = 1024;
static LEVELS: [AtomicU32; BANDS] = [const { AtomicU32::new(0) }; BANDS];
static WANTED: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);
static ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn listen(on: bool) {
    WANTED.store(on, Relaxed);
    if on && !RUNNING.swap(true, Relaxed) {
        super::thread("spectrum", || {
            let (mut said, mut wait) = (String::new(), 3);
            while WANTED.load(Relaxed) {
                if let Err(e) = capture() {
                    let e = e.to_string();
                    wait = if e == said { (wait * 2).min(30) } else { 3 };
                    if e != said {
                        log("spectrum", &e);
                        said = e;
                    }
                    silence();
                    std::thread::sleep(Duration::from_secs(wait));
                }
            }
            silence();
            RUNNING.store(false, Relaxed);
        });
    }
}

pub fn playing() -> bool {
    ACTIVE.load(Relaxed)
}

pub fn levels() -> [f32; BANDS] {
    std::array::from_fn(|i| f32::from_bits(LEVELS[i].load(Relaxed)))
}

fn silence() {
    ACTIVE.store(false, Relaxed);
    LEVELS.iter().for_each(|l| l.store(0, Relaxed));
}

fn capture() -> Result<()> {
    unsafe {
        let client: IAudioClient = device()?.Activate(CLSCTX_ALL, None)?;
        let format = client.GetMixFormat()?;
        let (channels, rate, bits) = ((*format).nChannels as usize, (*format).nSamplesPerSec as f32, (*format).wBitsPerSample);
        let started = client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 2_000_000, 0, format, None);
        CoTaskMemFree(Some(format as _));
        started?;
        if bits != 32 || channels == 0 {
            WANTED.store(false, Relaxed);
            log("spectrum", format!("unsupported {bits}-bit output"));
            return Ok(());
        }
        let input: IAudioCaptureClient = client.GetService()?;
        client.Start()?;

        let window: Vec<f32> = (0..N).map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / (N - 1) as f32).cos()).collect();
        let (mut ring, mut re, mut im) = (vec![0f32; N], vec![0f32; N], vec![0f32; N]);
        let mut bands = [0f32; BANDS];
        let mut at = 0;
        let opened = Instant::now();
        let mut heard = Instant::now();
        while WANTED.load(Relaxed) {
            let mut fresh = false;
            while input.GetNextPacketSize()? > 0 {
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
                input.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null();
                for f in 0..frames as usize {
                    let s = if silent { 0.0 } else { (0..channels).map(|c| *(data as *const f32).add(f * channels + c)).sum::<f32>() / channels as f32 };
                    if s.abs() > 0.0005 {
                        heard = Instant::now();
                    }
                    ring[at] = s;
                    at = (at + 1) % N;
                }
                input.ReleaseBuffer(frames)?;
                fresh = true;
            }
            if heard.elapsed() > Duration::from_millis(1200) {
                silence();
                bands = [0.0; BANDS];
                if opened.elapsed() > Duration::from_secs(60) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(250));
                continue;
            }
            ACTIVE.store(true, Relaxed);
            if fresh {
                for i in 0..N {
                    re[i] = ring[(at + i) % N] * window[i];
                    im[i] = 0.0;
                }
                fft(&mut re, &mut im);
                measure(&re, &im, rate, &mut bands);
            } else {
                bands.iter_mut().for_each(|b| *b *= 0.8);
            }
            LEVELS.iter().zip(&bands).for_each(|(l, b)| l.store(b.to_bits(), Relaxed));
            std::thread::sleep(Duration::from_millis(30));
        }
        client.Stop()
    }
}

fn measure(re: &[f32], im: &[f32], rate: f32, out: &mut [f32; BANDS]) {
    let bin = |k: f32| ((45.0 * (14_000.0f32 / 45.0).powf(k / BANDS as f32)) * N as f32 / rate) as usize;
    for (b, level) in out.iter_mut().enumerate() {
        let lo = bin(b as f32).clamp(1, N / 2 - 1);
        let hi = bin(b as f32 + 1.0).clamp(lo, N / 2 - 1);
        let peak = (lo..=hi).map(|i| re[i].hypot(im[i])).fold(0.0, f32::max);
        let db = 20.0 * (peak / (N / 4) as f32 + 1e-6).log10() + b as f32 * 0.22;
        let v = ((db + 62.0) / 58.0).clamp(0.0, 1.0);
        *level += (v - *level) * if v > *level { 0.7 } else { 0.22 };
    }
}

fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let (wi, wr) = (-2.0 * PI / len as f32).sin_cos();
        for i in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0, 0.0);
            for a in i..i + len / 2 {
                let b = a + len / 2;
                let (tr, ti) = (re[b] * cr - im[b] * ci, re[b] * ci + im[b] * cr);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                (cr, ci) = (cr * wr - ci * wi, cr * wi + ci * wr);
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::to_switch;

    #[test]
    fn the_microphone_button_undoes_what_it_did() {
        let state = |list: &[(&str, bool)]| list.iter().map(|(n, off)| (n.to_string(), *off)).collect::<Vec<_>>();
        let mut ours = Vec::new();
        assert_eq!(to_switch(&state(&[("a", false), ("own", true)]), &mut ours, false), ["a"]);
        assert_eq!(to_switch(&state(&[("a", true), ("own", true), ("b", false)]), &mut ours, false), ["b"]);
        assert_eq!(to_switch(&state(&[("a", true), ("own", true), ("b", true)]), &mut ours, true), ["a", "b"]);
        assert!(ours.is_empty());
        assert_eq!(to_switch(&state(&[("a", true), ("b", true)]), &mut ours, true), ["a", "b"]);
        ours.push("gone".into());
        assert_eq!(to_switch(&state(&[("a", true)]), &mut ours, true), ["a"]);
    }
}
