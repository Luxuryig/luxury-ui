use super::Color;
use std::path::Path;
use windows::Win32::Foundation::E_OUTOFMEMORY;
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantToUInt16};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IStream};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{HSTRING, Result, w};

#[derive(Clone, Default)]
pub struct Image {
    pub w: u32,
    pub h: u32,
    pub data: Vec<u8>,
}

fn factory() -> Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

unsafe fn orientation(frame: &IWICBitmapFrameDecode) -> Result<u16> {
    unsafe {
        let mut v = PROPVARIANT::default();
        frame.GetMetadataQueryReader()?.GetMetadataByName(w!("System.Photo.Orientation"), &mut v)?;
        PropVariantToUInt16(&v)
    }
}

impl Image {
    pub fn blank(w: u32, h: u32) -> Self {
        Self { w, h, data: vec![0; (w * h * 4) as usize] }
    }

    pub fn toned(&self, [dark, mid, light]: [Color; 3]) -> Self {
        let mut out = self.clone();
        for p in out.data.chunks_exact_mut(4).filter(|p| p[3] > 0) {
            let a = p[3] as f32 / 255.0;
            let l = (p[0] as f32 * 0.114 + p[1] as f32 * 0.587 + p[2] as f32 * 0.299) / 255.0 / a;
            let c = if l < 0.5 { dark.mix(mid, l * 2.0) } else { mid.mix(light, (l * 2.0 - 1.0).min(1.0)) };
            for (to, from) in p.iter_mut().zip([c.b, c.g, c.r]) {
                *to = (from * a * 255.0).round() as u8;
            }
        }
        out
    }

    pub fn load(path: &Path, max: u32) -> Option<Self> {
        Self::open(path, |w, h| max as f32 / w.max(h) as f32)
    }

    pub fn load_to_cover(path: &Path, (bw, bh): (u32, u32)) -> Option<Self> {
        Self::open(path, |w, h| (bw as f32 / w as f32).max(bh as f32 / h as f32).min(4096.0 / w.max(h) as f32))
    }

    fn open(path: &Path, scale: impl Fn(u32, u32) -> f32) -> Option<Self> {
        let open = || unsafe {
            let f = factory()?;
            let d = f.CreateDecoderFromFilename(&HSTRING::from(path), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
            Self::read(&f, &d, &scale)
        };
        open().inspect_err(|e| crate::store::log("image", format!("{}: {e}", path.display()))).ok()
    }

    pub fn decode(bytes: &[u8], max: u32) -> Option<Self> {
        let open = || unsafe {
            let f = factory()?;
            let s: IStream = SHCreateMemStream(Some(bytes)).ok_or_else(windows::core::Error::empty)?;
            let d = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
            Self::read(&f, &d, &|w, h| max as f32 / w.max(h) as f32)
        };
        open().ok()
    }

    pub fn size_of(bytes: &[u8]) -> Option<(u32, u32)> {
        let read = || unsafe {
            let s: IStream = SHCreateMemStream(Some(bytes)).ok_or_else(windows::core::Error::empty)?;
            let frame = factory()?.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
            let (mut w, mut h) = (0, 0);
            frame.GetSize(&mut w, &mut h)?;
            Ok::<_, windows::core::Error>((w, h))
        };
        read().ok()
    }

    pub fn orientation_of(bytes: &[u8]) -> u16 {
        let read = || unsafe {
            let s: IStream = SHCreateMemStream(Some(bytes)).ok_or_else(windows::core::Error::empty)?;
            orientation(&factory()?.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?)
        };
        read().ok().filter(|w| (1..=8).contains(w)).unwrap_or(1)
    }

    unsafe fn read(f: &IWICImagingFactory, d: &IWICBitmapDecoder, scale: &dyn Fn(u32, u32) -> f32) -> Result<Self> {
        unsafe {
            let frame = d.GetFrame(0)?;
            let (mut w, mut h) = (0, 0);
            frame.GetSize(&mut w, &mut h)?;
            if w as u64 * h as u64 > 250_000_000 {
                return Err(windows::core::Error::new(E_OUTOFMEMORY, "the picture is too large"));
            }
            let way = orientation(&frame).unwrap_or(1);
            let k = if (5..=8).contains(&way) { scale(h.max(1), w.max(1)) } else { scale(w.max(1), h.max(1)) }.min(1.0);
            let (w, h) = (((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1));
            let scaler = f.CreateBitmapScaler()?;
            scaler.Initialize(&frame, w, h, WICBitmapInterpolationModeFant)?;
            let conv = f.CreateFormatConverter()?;
            conv.Initialize(&scaler, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            let mut img = Self::blank(w, h);
            conv.CopyPixels(std::ptr::null(), w * 4, &mut img.data)?;
            Ok(img.upright(way))
        }
    }

    fn upright(self, way: u16) -> Self {
        if !(2..=8).contains(&way) {
            return self;
        }
        let (w, h) = (self.w as usize, self.h as usize);
        let (nw, nh) = if way > 4 { (h, w) } else { (w, h) };
        let mut out = Self::blank(nw as u32, nh as u32);
        for (i, px) in out.data.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % nw, i / nw);
            let (sx, sy) = match way {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (y, h - 1 - x),
                7 => (w - 1 - y, h - 1 - x),
                _ => (w - 1 - y, x),
            };
            let at = (sy * w + sx) * 4;
            px.copy_from_slice(&self.data[at..at + 4]);
        }
        out
    }

    pub fn save_png(&self, path: &Path) -> Result<()> {
        let rgb: Vec<u8> = self.data.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
        self.encode(path, GUID_ContainerFormatPng, GUID_WICPixelFormat24bppBGR, 3, &rgb)
    }

    pub fn save_photo(mut self, path: &Path) -> Result<()> {
        let n = self.data.len() / 4;
        for i in 0..n {
            self.data.copy_within(i * 4..i * 4 + 3, i * 3);
        }
        self.encode(path, GUID_ContainerFormatJpeg, GUID_WICPixelFormat24bppBGR, 3, &self.data[..n * 3])
    }

    pub fn softened(mut self, dark: f32, soft: f32) -> Self {
        let (w, h) = (self.w as usize, self.h as usize);
        let r = (self.w as f32 * soft * 0.016).round() as usize;
        if r > 0 {
            let mut line = Vec::with_capacity(w.max(h));
            for _ in 0..3 {
                (0..h).for_each(|y| smear(&mut self.data, y * w * 4, 4, w, r, &mut line));
                (0..w).for_each(|x| smear(&mut self.data, x * 4, w * 4, h, r, &mut line));
            }
        }
        if dark > 0.0 {
            let k = ((1.0 - dark.min(1.0)) * 256.0) as u32;
            self.data.chunks_exact_mut(4).for_each(|p| p[..3].iter_mut().for_each(|v| *v = (*v as u32 * k >> 8) as u8));
        }
        self
    }

    pub fn save_icon(&self, path: &Path) -> Result<()> {
        let full = |v: u8, a: u8| if a == 0 { 0 } else { ((v as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8 };
        let rgba: Vec<u8> = self.data.chunks_exact(4).flat_map(|p| [full(p[0], p[3]), full(p[1], p[3]), full(p[2], p[3]), p[3]]).collect();
        self.encode(path, GUID_ContainerFormatPng, GUID_WICPixelFormat32bppBGRA, 4, &rgba)
    }

    fn encode(&self, path: &Path, kind: windows::core::GUID, mut format: windows::core::GUID, depth: u32, bytes: &[u8]) -> Result<()> {
        let tmp = path.with_extension("tmp");
        unsafe {
            let f = factory()?;
            let s = f.CreateStream()?;
            s.InitializeFromFilename(&HSTRING::from(tmp.as_path()), 0x4000_0000)?;
            let e = f.CreateEncoder(&kind, std::ptr::null())?;
            e.Initialize(&s, WICBitmapEncoderNoCache)?;
            let mut frame = None;
            let mut options = None;
            e.CreateNewFrame(&mut frame, &mut options)?;
            let frame = frame.ok_or_else(windows::core::Error::empty)?;
            frame.Initialize(options.as_ref())?;
            frame.SetSize(self.w, self.h)?;
            frame.SetPixelFormat(&mut format)?;
            frame.WritePixels(self.h, self.w * depth, bytes)?;
            frame.Commit()?;
            e.Commit()?;
        }
        std::fs::rename(&tmp, path).map_err(|e| windows::core::Error::from(e))
    }

    pub fn resized(&self, w: u32, h: u32) -> Image {
        let mut out = Image::blank(w, h);
        let (kx, ky) = (self.w as f32 / w as f32, self.h as f32 / h as f32);
        for y in 0..h {
            let (y0, y1) = ((y as f32 * ky) as u32, (((y + 1) as f32 * ky).ceil() as u32).min(self.h));
            for x in 0..w {
                let (x0, x1) = ((x as f32 * kx) as u32, (((x + 1) as f32 * kx).ceil() as u32).min(self.w));
                let (mut sum, mut n) = ([0u32; 4], 0);
                for sy in y0..y1.max(y0 + 1) {
                    for sx in x0..x1.max(x0 + 1) {
                        let at = ((sy.min(self.h - 1) * self.w + sx.min(self.w - 1)) * 4) as usize;
                        (0..4).for_each(|c| sum[c] += self.data[at + c] as u32);
                        n += 1;
                    }
                }
                let at = ((y * w + x) * 4) as usize;
                (0..4).for_each(|c| out.data[at + c] = (sum[c] / n) as u8);
            }
        }
        out
    }

    pub fn luma_in(&self, r: crate::model::Rect) -> f32 {
        if self.w == 0 || self.h == 0 {
            return 0.0;
        }
        let (mut sum, mut n) = (0.0, 0.0);
        for j in 0..6 {
            for i in 0..64 {
                let x = (r.x + r.w * (i as f32 + 0.5) / 64.0).clamp(0.0, self.w as f32 - 1.0) as usize;
                let y = (r.y + r.h * (j as f32 + 0.5) / 6.0).clamp(0.0, self.h as f32 - 1.0) as usize;
                let p = &self.data[(y * self.w as usize + x) * 4..][..3];
                sum += p[0] as f32 * 0.114 + p[1] as f32 * 0.587 + p[2] as f32 * 0.299;
                n += 255.0;
            }
        }
        sum / n
    }

    pub fn blurred(&self) -> Image {
        let w = 160.min(self.w.max(1));
        let h = (self.h * w / self.w.max(1)).max(1);
        let mut a = self.resized(w, h);
        let mut b = Image::blank(w, h);
        for _ in 0..3 {
            box_blur(&a.data, &mut b.data, w as i32, h as i32, 4, w as usize * 4);
            box_blur(&b.data, &mut a.data, h as i32, w as i32, w as usize * 4, 4);
        }
        a
    }
}

fn smear(data: &mut [u8], from: usize, step: usize, len: usize, r: usize, line: &mut Vec<[u8; 3]>) {
    line.clear();
    line.extend((0..len).map(|i| [data[from + i * step], data[from + i * step + 1], data[from + i * step + 2]]));
    let (last, n) = (len - 1, 2 * r as u32 + 1);
    for c in 0..3 {
        let mut sum = line[0][c] as u32 * (r as u32 + 1) + (1..=r).map(|i| line[i.min(last)][c] as u32).sum::<u32>();
        for i in 0..len {
            data[from + i * step + c] = (sum / n) as u8;
            sum = sum + line[(i + r + 1).min(last)][c] as u32 - line[i.saturating_sub(r)][c] as u32;
        }
    }
}

fn box_blur(src: &[u8], dst: &mut [u8], len: i32, rows: i32, step: usize, row: usize) {
    const R: i32 = 3;
    for y in 0..rows as usize {
        for x in 0..len {
            for c in 0..4 {
                let sum: u32 = (-R..=R).map(|o| src[y * row + (x + o).clamp(0, len - 1) as usize * step + c] as u32).sum();
                dst[y * row + x as usize * step + c] = (sum / (2 * R as u32 + 1)) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tones {
    use super::*;

    #[test]
    fn colouring_keeps_the_shape() {
        let img = Image { w: 3, h: 1, data: vec![0, 0, 0, 0, 0, 0, 0, 255, 128, 128, 128, 128] };
        let out = img.toned([Color::BLACK, Color::rgb(0xFF0000), Color::WHITE]);
        assert_eq!(out.data[..8], [0, 0, 0, 0, 0, 0, 0, 255]);
        assert_eq!(out.data[8..], [128, 128, 128, 128]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn softening_spreads_light_and_darkens() {
        let mut img = Image { w: 200, h: 3, data: vec![255; 200 * 3 * 4] };
        assert!(img.clone().softened(0.0, 1.0).data.iter().all(|v| *v == 255));
        img.data[..].chunks_exact_mut(4).enumerate().for_each(|(i, p)| p[..3].fill(if i % 200 < 100 { 0 } else { 200 }));
        let out = img.clone().softened(0.5, 1.0);
        let at = |x: usize| out.data[x * 4];
        assert!(at(0) == 0 && at(100) > 30 && at(100) < 70 && at(199) == 100 && out.data[3] == 255);
        assert_eq!(img.clone().softened(0.0, 0.0).data, img.data);
    }

    #[test]
    fn turned_photos_stand_upright() {
        let mut img = Image::blank(2, 1);
        img.data[0] = 1;
        img.data[4] = 2;
        let turned = img.clone().upright(6);
        assert_eq!((turned.w, turned.h, turned.data[0], turned.data[4]), (1, 2, 1, 2));
        let back = img.clone().upright(8);
        assert_eq!((back.data[0], back.data[4]), (2, 1));
        assert_eq!(img.clone().upright(1).data, img.data);
    }
}
