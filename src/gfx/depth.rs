use super::art;
use crate::model::{ArtStyle, PaperMode, Rect, Wallpaper};

const MOST: f32 = 0.2;
const MOST_IN_ONE_PLACE: f32 = 0.36;
const MOST_UNDER_A_PEAK: f32 = 0.43;
const LEAST: f32 = 0.02;

pub struct Front {
    pub w: i32,
    pub h: i32,
    cover: Vec<u8>,
}

pub fn has_front(w: &Wallpaper) -> bool {
    w.mode == PaperMode::Art && art::silhouette(w, 1.6, 0.001).is_some()
}

impl Front {
    pub fn new(w: &Wallpaper, paper: (u32, u32), screen: (f32, f32), at: (i32, i32), (wide, high): (i32, i32), words: Rect) -> Option<Self> {
        if w.mode != PaperMode::Art || wide <= 0 || high <= 0 || paper.0 == 0 || paper.1 == 0 {
            return None;
        }
        let (layers, cover) = art::silhouette(w, paper.0 as f32 / paper.1 as f32, 1.4 / paper.1 as f32)?;
        let (pw, ph) = (paper.0 as f32, paper.1 as f32);
        let grown = (screen.0 / pw).max(screen.1 / ph).max(1e-6);
        let spot = |x: f32, y: f32| (0.5 + (x - screen.0 / 2.0) / grown / pw, 0.5 + (y - screen.1 / 2.0) / grown / ph);
        let from = |layer: u32, x: f32, y: f32| {
            let (u, v) = spot(x, y);
            (layer..layers).map(|i| cover(i, u, v)).fold(0.0, f32::max)
        };
        let most = if w.art == ArtStyle::Alps { MOST_UNDER_A_PEAK } else { MOST_IN_ONE_PLACE };
        let layer = (0..layers).find(|layer| {
            let share = |c: usize| (0..12).map(|r| from(*layer, words.x + words.w * (c as f32 + 0.5) / 12.0, words.y + words.h * (r as f32 + 0.5) / 12.0)).sum::<f32>() / 12.0;
            let shares: [f32; 12] = std::array::from_fn(share);
            shares.iter().sum::<f32>() / 12.0 <= MOST && shares.iter().all(|s| *s <= most)
        })?;
        let mut mask = vec![0u8; (wide * high) as usize];
        for (y, line) in mask.chunks_exact_mut(wide as usize).enumerate() {
            for (x, m) in line.iter_mut().enumerate() {
                *m = (from(layer, (at.0 + x as i32) as f32, (at.1 + y as i32) as f32) * 255.0 + 0.5) as u8;
            }
        }
        let touched = mask.iter().map(|m| *m as f32 / 255.0).sum::<f32>() / mask.len() as f32;
        (touched > LEAST).then_some(Self { w: wide, h: high, cover: mask })
    }

    pub fn at(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h { 0 } else { self.cover[(y * self.w + x) as usize] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn front(style: ArtStyle, top: f32) -> Option<Front> {
        let w = Wallpaper { mode: PaperMode::Art, art: style, ..Default::default() };
        Front::new(&w, (1600, 900), (1600.0, 900.0), (600, top as i32), (400, 160), Rect::new(600.0, top, 400.0, 160.0))
    }

    #[test]
    fn a_clock_is_never_buried() {
        for style in [ArtStyle::Dunes, ArtStyle::Peaks, ArtStyle::Horizon, ArtStyle::City, ArtStyle::Tide, ArtStyle::Alps] {
            for top in (0..740).step_by(37) {
                let Some(f) = front(style, top as f32) else { continue };
                let share = f.cover.iter().map(|c| *c as f32 / 255.0).sum::<f32>() / f.cover.len() as f32;
                assert!(share < 0.4, "{style:?} at {top} covers {share}");
            }
        }
        assert!(front(ArtStyle::Silk, 300.0).is_none());
    }
}
