use crate::model::Rect;

const CELL: (f32, f32) = (150.0, 148.0);
const ABOVE: f32 = 150.0;
const BELOW: f32 = 90.0;
pub const FIELD: (f32, f32) = (340.0, 44.0);
pub const ICON: f32 = 76.0;

#[derive(Clone, Copy, Debug)]
pub struct Page {
    pub cols: usize,
    pub rows: usize,
    pub area: Rect,
    pub field: Rect,
    pub dots: f32,
}

impl Page {
    pub fn on(w: f32, h: f32) -> Self {
        let room = (h - ABOVE - BELOW).max(CELL.1);
        let cols = ((w * 0.8 / CELL.0) as usize).clamp(3, 9);
        let rows = ((room / CELL.1) as usize).clamp(1, 6);
        let (aw, ah) = ((w * 0.84).min(cols as f32 * 190.0), (rows as f32 * 172.0).min(room));
        let area = Rect::new((w - aw) / 2.0, ABOVE + (room - ah) / 2.0, aw, ah);
        let field = Rect::new((w - FIELD.0) / 2.0, (area.y - FIELD.1) * 0.5, FIELD.0, FIELD.1);
        Self { cols, rows, area, field, dots: (area.bottom() + h) / 2.0 }
    }

    pub fn holds(&self) -> usize {
        self.cols * self.rows
    }

    pub fn cell(&self, i: usize) -> Rect {
        let (w, h) = (self.area.w / self.cols as f32, self.area.h / self.rows as f32);
        Rect::new(self.area.x + (i % self.cols) as f32 * w, self.area.y + (i / self.cols) as f32 * h, w, h)
    }

    pub fn spot(&self, i: usize) -> Rect {
        let c = self.cell(i);
        Rect::new(c.cx() - 62.0, c.cy() - 62.0, 124.0, 124.0)
    }

    pub fn at(&self, x: f32, y: f32) -> Option<usize> {
        (0..self.holds()).find(|i| self.spot(*i).contains(x, y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_fits_every_screen() {
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (3440.0, 1440.0), (1080.0, 1920.0), (1280.0, 720.0), (800.0, 600.0)] {
            let p = Page::on(w, h);
            let last = p.cell(p.holds() - 1);
            assert!(p.area.x >= 0.0 && last.right() <= w + 0.5 && last.bottom() <= h - 40.0, "{w}x{h} {p:?}");
            assert!(p.field.y >= 0.0 && p.field.bottom() < p.area.y);
            assert!(p.dots > last.bottom() && p.dots < h);
            let (a, b) = (p.spot(0), p.spot(1));
            assert!(a.right() <= b.x + 0.5 && p.spot(p.cols).y >= a.bottom() - 0.5 || p.rows == 1);
            assert_eq!(p.at(b.cx(), b.cy()), Some(1));
        }
    }
}
