use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::DirectWrite::*;
use windows::core::{BOOL, HSTRING, IUnknown, Interface, PCWSTR, Ref, Result, implement, w};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weight {
    Light = 300,
    Regular = 400,
    SemiBold = 600,
    Bold = 700,
}

impl Weight {
    pub fn parse(s: &str) -> Self {
        match s {
            "Light" => Weight::Light,
            "SemiBold" => Weight::SemiBold,
            "Bold" => Weight::Bold,
            _ => Weight::Regular,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Font {
    pub family: Rc<str>,
    pub size: f32,
    pub weight: Weight,
    pub tracking: f32,
}

impl Font {
    pub fn new(family: &str, size: f32) -> Self {
        Self { family: family.into(), size, weight: Weight::Regular, tracking: 0.0 }
    }
    pub fn weight(mut self, w: Weight) -> Self {
        self.weight = w;
        self
    }
    pub fn tracking(mut self, t: f32) -> Self {
        self.tracking = t;
        self
    }
}

pub struct Run {
    pub w: f32,
    pub h: f32,
    pub mx: i32,
    pub my: i32,
    pub mw: u32,
    pub mh: u32,
    pub mask: Vec<u8>,
}

struct Piece {
    left: i32,
    top: i32,
    w: i32,
    h: i32,
    data: Vec<u8>,
}

#[implement(IDWriteTextRenderer)]
struct Sink {
    factory: IDWriteFactory2,
    out: Rc<RefCell<Vec<Piece>>>,
}

impl IDWritePixelSnapping_Impl for Sink_Impl {
    fn IsPixelSnappingDisabled(&self, _: *const core::ffi::c_void) -> Result<BOOL> {
        Ok(false.into())
    }
    fn GetCurrentTransform(&self, _: *const core::ffi::c_void, t: *mut DWRITE_MATRIX) -> Result<()> {
        unsafe { t.write(DWRITE_MATRIX { m11: 1.0, m12: 0.0, m21: 0.0, m22: 1.0, dx: 0.0, dy: 0.0 }) };
        Ok(())
    }
    fn GetPixelsPerDip(&self, _: *const core::ffi::c_void) -> Result<f32> {
        Ok(1.0)
    }
}

impl IDWriteTextRenderer_Impl for Sink_Impl {
    fn DrawGlyphRun(
        &self,
        _: *const core::ffi::c_void,
        x: f32,
        y: f32,
        mode: DWRITE_MEASURING_MODE,
        run: *const DWRITE_GLYPH_RUN,
        _: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        _: Ref<IUnknown>,
    ) -> Result<()> {
        unsafe {
            let a = self.factory.CreateGlyphRunAnalysis(
                run,
                None,
                DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC,
                mode,
                DWRITE_GRID_FIT_MODE_DEFAULT,
                DWRITE_TEXT_ANTIALIAS_MODE_GRAYSCALE,
                x,
                y,
            )?;
            let b = a.GetAlphaTextureBounds(DWRITE_TEXTURE_ALIASED_1x1)?;
            let (w, h) = (b.right - b.left, b.bottom - b.top);
            if w <= 0 || h <= 0 || w as i64 * h as i64 > 32 << 20 {
                return Ok(());
            }
            let mut data = vec![0u8; (w * h) as usize];
            a.CreateAlphaTexture(DWRITE_TEXTURE_ALIASED_1x1, &b as *const RECT, &mut data)?;
            self.out.borrow_mut().push(Piece { left: b.left, top: b.top, w, h, data });
        }
        Ok(())
    }
    fn DrawUnderline(&self, _: *const core::ffi::c_void, _: f32, _: f32, _: *const DWRITE_UNDERLINE, _: Ref<IUnknown>) -> Result<()> {
        Ok(())
    }
    fn DrawStrikethrough(&self, _: *const core::ffi::c_void, _: f32, _: f32, _: *const DWRITE_STRIKETHROUGH, _: Ref<IUnknown>) -> Result<()> {
        Ok(())
    }
    fn DrawInlineObject(&self, _: *const core::ffi::c_void, _: f32, _: f32, _: Ref<IDWriteInlineObject>, _: BOOL, _: BOOL, _: Ref<IUnknown>) -> Result<()> {
        Ok(())
    }
}

#[derive(PartialEq, Eq, Hash)]
struct Key {
    text: Box<str>,
    family: Rc<str>,
    size: u32,
    weight: Weight,
    tracking: u32,
    wrap: u32,
}

struct Engine {
    factory: IDWriteFactory2,
    renderer: IDWriteTextRenderer,
    pieces: Rc<RefCell<Vec<Piece>>>,
    families: HashMap<Rc<str>, HSTRING>,
    runs: HashMap<Key, Rc<Run>>,
    old: HashMap<Key, Rc<Run>>,
    bytes: usize,
}

const CACHE_LIMIT: usize = 3 << 17;

impl Engine {
    fn new() -> Result<Self> {
        let factory: IDWriteFactory2 = unsafe { DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED)? }.cast()?;
        let pieces = Rc::new(RefCell::new(Vec::new()));
        let renderer = Sink { factory: factory.clone(), out: pieces.clone() }.into();
        Ok(Self { factory, renderer, pieces, families: HashMap::new(), runs: HashMap::new(), old: HashMap::new(), bytes: 0 })
    }

    fn family(&mut self, name: &Rc<str>) -> HSTRING {
        if let Some(f) = self.families.get(name) {
            return f.clone();
        }
        let wide = HSTRING::from(&**name);
        let found = unsafe {
            let mut set: Option<IDWriteFontCollection> = None;
            let (mut index, mut exists) = (0, BOOL(0));
            self.factory.GetSystemFontCollection(&mut set, false).is_ok()
                && set.is_some_and(|c| c.FindFamilyName(PCWSTR(wide.as_ptr()), &mut index, &mut exists).is_ok())
                && exists.as_bool()
        };
        let f = if found {
            wide
        } else if name.contains("Icons") {
            HSTRING::from("Segoe MDL2 Assets")
        } else {
            HSTRING::from("Segoe UI")
        };
        self.families.insert(name.clone(), f.clone());
        f
    }

    fn lay_out(&mut self, text: &str, font: &Font, px: f32, tracking: f32, wrap: Option<f32>) -> Result<(IDWriteTextLayout, DWRITE_TEXT_METRICS)> {
        let family = self.family(&font.family);
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let format = self.factory.CreateTextFormat(
                PCWSTR(family.as_ptr()),
                None,
                DWRITE_FONT_WEIGHT(font.weight as i32),
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                px,
                w!("en-us"),
            )?;
            format.SetWordWrapping(if wrap.is_some() { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP })?;
            let layout = self.factory.CreateTextLayout(&wide, &format, wrap.unwrap_or(1.0e6), 1.0e6)?;
            if tracking > 0.0
                && let Ok(l) = layout.cast::<IDWriteTextLayout1>()
            {
                l.SetCharacterSpacing(0.0, tracking, 0.0, DWRITE_TEXT_RANGE { startPosition: 0, length: wide.len() as u32 })?;
            }
            let mut m = DWRITE_TEXT_METRICS::default();
            let backwards = rtl(text);
            if backwards {
                layout.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT)?;
            }
            layout.GetMetrics(&mut m)?;
            if backwards {
                layout.SetMaxWidth(m.widthIncludingTrailingWhitespace.ceil().max(1.0))?;
            }
            Ok((layout, m))
        }
    }

    fn build(&mut self, text: &str, font: &Font, px: f32, tracking: f32, wrap: Option<f32>) -> Result<Run> {
        let (layout, m) = self.lay_out(text, font, px, tracking, wrap)?;
        self.pieces.borrow_mut().clear();
        unsafe { layout.Draw(None, &self.renderer, 0.0, 0.0)? };
        let pieces = std::mem::take(&mut *self.pieces.borrow_mut());
        Ok(merge(&pieces, m.widthIncludingTrailingWhitespace, m.height))
    }

    fn places(&mut self, text: &str, font: &Font, scale: f32) -> Result<Vec<(f32, f32)>> {
        let (layout, _) = self.lay_out(text, font, (font.size * scale).clamp(1.0, 600.0), font.tracking * scale, None)?;
        let mut unit = 0;
        let side = |at: u32, after: bool| {
            let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
            unsafe { layout.HitTestTextPosition(at, after, &mut x, &mut y, &mut m) }.map(|_| x / scale)
        };
        text.chars()
            .map(|c| {
                let at = unit;
                unit += c.len_utf16() as u32;
                Ok((side(at, false)?, side(at, true)?))
            })
            .collect()
    }

    fn run(&mut self, text: &str, font: &Font, scale: f32, wrap: Option<f32>) -> Rc<Run> {
        let px = (font.size * scale).clamp(1.0, 600.0);
        let key = Key {
            text: text.into(),
            family: font.family.clone(),
            size: px.to_bits(),
            weight: font.weight,
            tracking: (font.tracking * scale).to_bits(),
            wrap: wrap.map_or(0, |w| (w * scale).to_bits()),
        };
        if let Some(r) = self.runs.get(&key) {
            return r.clone();
        }
        let run = match self.old.remove(&key) {
            Some(r) => r,
            None => Rc::new(
                self.build(text, font, px, font.tracking * scale, wrap.map(|w| (w * scale).max(1.0)))
                    .unwrap_or(Run { w: 0.0, h: px * 1.33, mx: 0, my: 0, mw: 0, mh: 0, mask: Vec::new() }),
            ),
        };
        self.bytes += run.mask.len() + 160;
        if self.bytes > CACHE_LIMIT {
            self.old = std::mem::take(&mut self.runs);
            self.bytes = run.mask.len() + 160;
        }
        self.runs.insert(key, run.clone());
        run
    }
}

fn runs_left(c: char) -> bool {
    matches!(c as u32, 0x590..=0x8FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF)
}

pub fn rtl(text: &str) -> bool {
    text.chars().find(|c| c.is_alphabetic()).is_some_and(runs_left)
}

pub fn has_rtl(text: &[char]) -> bool {
    text.iter().any(|c| runs_left(*c))
}

pub fn places(text: &str, font: &Font, scale: f32) -> Vec<(f32, f32)> {
    with(|e| e.places(text, font, scale).ok()).flatten().unwrap_or_default()
}

fn merge(pieces: &[Piece], w: f32, h: f32) -> Run {
    let left = pieces.iter().map(|p| p.left).min().unwrap_or(0);
    let top = pieces.iter().map(|p| p.top).min().unwrap_or(0);
    let right = pieces.iter().map(|p| p.left + p.w).max().unwrap_or(0);
    let bottom = pieces.iter().map(|p| p.top + p.h).max().unwrap_or(0);
    let (mw, mh) = ((right - left).max(0) as usize, (bottom - top).max(0) as usize);
    if mw * mh > 32 << 20 {
        return Run { w, h, mx: 0, my: 0, mw: 0, mh: 0, mask: Vec::new() };
    }
    let mut mask = vec![0u8; mw * mh];
    for p in pieces {
        let (dx, dy) = ((p.left - left) as usize, (p.top - top) as usize);
        for y in 0..p.h as usize {
            let src = &p.data[y * p.w as usize..(y + 1) * p.w as usize];
            let dst = &mut mask[(y + dy) * mw + dx..][..src.len()];
            dst.iter_mut().zip(src).for_each(|(d, s)| *d = (*d).max(*s));
        }
    }
    Run { w, h, mx: left, my: top, mw: mw as u32, mh: mh as u32, mask }
}

thread_local!(static ENGINE: RefCell<Option<Engine>> = const { RefCell::new(None) });

fn with<R>(f: impl FnOnce(&mut Engine) -> R) -> Option<R> {
    ENGINE.with_borrow_mut(|e| {
        if e.is_none() {
            match Engine::new() {
                Ok(n) => *e = Some(n),
                Err(x) => crate::store::log("text", x),
            }
        }
        e.as_mut().map(f)
    })
}

pub fn run(text: &str, font: &Font, scale: f32, wrap: Option<f32>) -> Rc<Run> {
    with(|e| e.run(text, font, scale, wrap)).unwrap_or_else(|| Rc::new(Run { w: 0.0, h: 0.0, mx: 0, my: 0, mw: 0, mh: 0, mask: Vec::new() }))
}

pub fn measure(text: &str, font: &Font, scale: f32, wrap: Option<f32>) -> (f32, f32) {
    let r = run(text, font, scale, wrap);
    (r.w / scale, r.h / scale)
}

pub fn fit(text: &str, font: &Font, scale: f32, max: f32) -> String {
    if text.is_empty() || measure(text, font, scale, None).0 <= max {
        return text.into();
    }
    let chars: Vec<char> = text.chars().take(400).collect();
    let (mut lo, mut hi) = (0, chars.len());
    let cut = |n: usize| chars[..n].iter().collect::<String>().trim_end().to_string() + "\u{2026}";
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if measure(&cut(mid), font, scale, None).0 <= max { lo = mid } else { hi = mid - 1 }
    }
    cut(lo)
}

pub fn trim() {
    ENGINE.with_borrow_mut(|e| {
        if let Some(e) = e {
            e.runs = HashMap::new();
            e.old = HashMap::new();
            e.bytes = 0;
        }
    });
}

pub fn families() -> Vec<String> {
    with(|e| unsafe {
        let mut set: Option<IDWriteFontCollection> = None;
        e.factory.GetSystemFontCollection(&mut set, false).ok()?;
        let set = set?;
        let mut names: Vec<String> = (0..set.GetFontFamilyCount())
            .filter_map(|i| {
                let n = set.GetFontFamily(i).ok()?.GetFamilyNames().ok()?;
                let (mut at, mut exists) = (0, BOOL(0));
                n.FindLocaleName(w!("en-us"), &mut at, &mut exists).ok()?;
                let at = if exists.as_bool() { at } else { 0 };
                let mut buf = vec![0u16; n.GetStringLength(at).ok()? as usize + 1];
                n.GetString(at, &mut buf).ok()?;
                buf.pop();
                Some(String::from_utf16_lossy(&buf))
            })
            .collect();
        names.sort_by_key(|n| n.to_lowercase());
        names.dedup();
        Some(names)
    })
    .flatten()
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_have_their_place_in_mixed_lines() {
        let font = Font::new("Segoe UI", 14.0);
        let p = places("\u{5D0}\u{5D1} abc", &font, 1.0);
        let wide = measure("\u{5D0}\u{5D1} abc", &font, 1.0, None).0;
        assert_eq!(p.len(), 6);
        assert!((p[0].0 - wide).abs() < 2.0 && p[0].1 < p[0].0);
        assert!(p[3].0 < 1.0 && p[3].1 < p[4].1 && p[4].1 < p[5].1 && p[5].1 < p[2].1 + 1.0);
        let plain = places("ab", &font, 1.0);
        assert!(plain[0].0 == 0.0 && plain[1].1 > plain[1].0);
        assert!(has_rtl(&['a', '\u{5D0}']) && !has_rtl(&['a', '1']));
    }
}
