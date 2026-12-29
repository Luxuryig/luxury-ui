use crate::gfx::Image;
use crate::gfx::glass::Behind;
use crate::model::Blur;
use crate::view::Look;
use crate::win::monitor::Monitor;
use crate::win::surface::Bitmap;
use std::rc::Rc;
use windows::Win32::Foundation::RECT;

#[derive(Default)]
pub struct Seen {
    img: Option<Rc<Image>>,
    corner: (i32, i32),
    pub behind: Option<Rc<Behind>>,
}

impl Seen {
    pub fn show(&mut self, look: &mut Look, (x, y): (i32, i32), (w, h): (i32, i32), monitor: &Monitor) {
        if look.blur != Blur::Liquid {
            return;
        }
        if self.img.is_none() {
            let (b, more) = (monitor.bounds, (60.0 * monitor.scale) as i32);
            let area = RECT { left: (x - more).max(b.left), top: (y - more).max(b.top), right: (x + w + more).min(b.right), bottom: (y + h + more).min(b.bottom) };
            self.corner = (area.left, area.top);
            self.img = Bitmap::seen(area).map(Rc::new);
        }
        let Some(img) = &self.img else {
            look.blur = Blur::None;
            look.opacity = 0.97;
            return;
        };
        let (size, at) = ((img.w as i32, img.h as i32), (x - self.corner.0, y - self.corner.1));
        match &self.behind {
            Some(g) if g.fits(img, size, at) => g.tidy(),
            _ => self.behind = Some(Rc::new(Behind::new(img.clone(), size, at))),
        }
    }
}
