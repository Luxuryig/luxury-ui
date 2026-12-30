use super::popup::floating;
use crate::lang::tr;
use crate::events::{Button, Event};
use crate::gfx::text::Weight;
use crate::gfx::{Canvas, Image};
use crate::model::{Module, Rect};
use crate::studio::kit::{Input, Kit, Ui};
use crate::view::Look;
use crate::win::monitor::Monitor;
use crate::win::surface::Bitmap;
use crate::window;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{SW_SHOW, ShowWindow};

const FIELD: u64 = 1;
const HEAD: f32 = 30.0;
const PAD: f32 = 10.0;
const MOST: usize = 4000;

pub fn setting(kind: &str) -> Option<(&'static str, &'static str)> {
    match kind {
        "note" => Some(("text", tr("Your note"))),
        "todo" => Some(("items", tr("One thing per line"))),
        "habits" => Some(("items", tr("One habit per line"))),
        "dates" => Some(("items", tr("A day and a name per line"))),
        _ => None,
    }
}

pub struct Pad {
    pub hwnd: HWND,
    pub part: String,
    pub text: String,
    before: String,
    pub saved: bool,
    title: &'static str,
    size: f32,
    kit: Kit,
    look: Look,
    monitor: Monitor,
    origin: (i32, i32),
    room: (f32, f32),
    bitmap: Option<Bitmap>,
    mouse: (f32, f32, bool),
}

impl Pad {
    pub fn open(m: &Module, look: &Look, monitor: &Monitor, over: RECT) -> Option<Self> {
        let hwnd = window::create_layered("Luxury UI", true, 0).inspect_err(|e| crate::store::log("pad", e)).ok()?;
        let mut p = Self::with(hwnd, m, look, monitor, over)?;
        p.frame(Input { x: -1.0, y: -1.0, ..Default::default() });
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        crate::win::windows::take_focus(hwnd);
        Some(p)
    }

    pub fn picture(m: &Module, look: &Look, monitor: &Monitor, size: (f32, f32)) -> Option<Image> {
        let mut p = Self::with(HWND::default(), m, look, monitor, RECT { left: 0, top: 0, right: (size.0 * monitor.scale) as i32, bottom: (size.1 * monitor.scale) as i32 })?;
        p.frame(Input { x: -1.0, y: -1.0, ..Default::default() });
        p.bitmap.as_mut().map(Bitmap::copy)
    }

    fn with(hwnd: HWND, m: &Module, look: &Look, monitor: &Monitor, over: RECT) -> Option<Self> {
        let (key, title) = setting(&m.kind)?;
        let mut look = floating(look);
        look.blur = crate::model::Blur::None;
        (look.surface, look.surface_end, look.opacity) = (look.surface.with_alpha(1.0), look.surface_end.with_alpha(1.0), 0.98);
        let (k, b, edge) = (monitor.scale, monitor.bounds, look.margin());
        let size = |px: i32| px as f32 / k;
        let w = (size(over.right - over.left) + 2.0 * PAD).clamp(280.0, 520.0).min(size(b.right - b.left) - 20.0);
        let h = (size(over.bottom - over.top) + 2.0 * PAD + HEAD).clamp(210.0, 520.0).min(size(b.bottom - b.top) - 20.0);
        let place = |at: i32, len: f32, low: i32, high: i32| ((at as f32 - (PAD * k)).min(high as f32 - (len + 10.0) * k).max(low as f32 + 10.0 * k) - edge * k) as i32;
        let origin = (place(over.left, w, b.left, b.right), place(over.top - (HEAD * k) as i32, h, b.top, b.bottom));
        let text = if m.kind == "todo" { crate::modules::read_list(m) } else { m.str(key).to_string() };
        let mut kit = Kit::default();
        (kit.accent, kit.ink) = (look.accent, look.text);
        kit.write_in(FIELD, &text);
        Some(Self {
            hwnd,
            part: m.id.clone(),
            before: text.clone(),
            saved: false,
            text,
            title,
            size: m.num("size").clamp(12.0, 22.0),
            kit,
            look,
            monitor: monitor.clone(),
            origin,
            room: (w + 2.0 * edge, h + 2.0 * edge),
            bitmap: None,
            mouse: (-1.0, -1.0, false),
        })
    }

    pub fn changed(&self) -> bool {
        self.text != self.before
    }

    pub fn kept(&mut self) {
        self.before.clone_from(&self.text);
        self.saved = true;
    }

    pub fn handle(&mut self, e: &Event) -> bool {
        let k = self.monitor.scale;
        let at = |x: i32, y: i32| (x as f32 / k, y as f32 / k);
        let mut i = Input { x: self.mouse.0, y: self.mouse.1, held: self.mouse.2, ..Default::default() };
        (i.ctrl, i.shift, i.alt) = (window::key_down(VK_CONTROL), window::key_down(VK_SHIFT), window::key_down(VK_MENU));
        match e {
            Event::Move(_, x, y) => (i.x, i.y) = at(*x, *y),
            Event::Leave(_) if !i.held => (i.x, i.y) = (-1.0, -1.0),
            Event::Down(_, Button::Left, x, y) => {
                (i.x, i.y) = at(*x, *y);
                (i.down, i.held) = (true, true);
                unsafe {
                    SetCapture(self.hwnd);
                }
            }
            Event::Up(_, Button::Left, x, y) if i.held => {
                (i.x, i.y) = at(*x, *y);
                (i.up, i.held) = (true, false);
                window::release_mouse();
            }
            Event::Double(..) => i.double = true,
            Event::Key(_, vk, m) => {
                if *vk == VK_ESCAPE.0 || *vk == VK_TAB.0 || (*vk == VK_RETURN.0 && m.ctrl) {
                    return *vk == VK_TAB.0;
                }
                (i.ctrl, i.shift, i.alt) = (m.ctrl, m.shift, m.alt);
                i.key = Some(*vk);
            }
            Event::Char(_, c) => i.ch = Some(*c),
            Event::Active(_, false) | Event::Close(_) => return false,
            _ => return true,
        }
        self.mouse = (i.x, i.y, i.held);
        self.frame(i);
        true
    }

    fn frame(&mut self, i: Input) {
        self.draw(i);
        if !self.kit.typing() {
            self.kit.write_in(FIELD, &self.text);
            self.kit.again = true;
        }
        for _ in 0..3 {
            if !std::mem::take(&mut self.kit.again) {
                break;
            }
            self.draw(Input { x: self.mouse.0, y: self.mouse.1, held: self.mouse.2, ..Default::default() });
        }
        if let Some(b) = self.bitmap.as_ref().filter(|_| !self.hwnd.is_invalid()) {
            window::set_cursor(self.kit.cursor);
            b.present(self.hwnd, self.origin.0, self.origin.1, b.w, b.h, 255);
        }
    }

    fn draw(&mut self, i: Input) {
        let k = self.monitor.scale;
        let (w, h) = ((self.room.0 * k).ceil() as i32, (self.room.1 * k).ceil() as i32);
        let Some(mut b) = self.bitmap.take().or_else(|| Bitmap::new(w, h)) else { return };
        b.draw(w, h, k, |c| self.compose(c, i));
        self.bitmap = Some(b);
    }

    fn compose(&mut self, c: &mut Canvas, i: Input) {
        let l = &self.look;
        let edge = l.margin();
        let r = Rect::new(edge, edge, self.room.0 - 2.0 * edge, self.room.1 - 2.0 * edge);
        l.paint_panel(c, r);
        let head = Rect::new(r.x + PAD + 4.0, r.y + 6.0, r.w - 2.0 * PAD - 8.0, 24.0);
        c.text_in(self.title, &l.font(13.0, Weight::SemiBold), head.x, head.y + 3.0, None, l.text);
        let hint = l.font(12.0, Weight::Regular);
        let wide = crate::gfx::text::measure(tr("Esc to save"), &hint, self.monitor.scale, None).0;
        c.text_in(tr("Esc to save"), &hint, head.right() - wide, head.y + 4.0, None, l.muted);
        let field = Rect::new(r.x + PAD, r.y + HEAD + 4.0, r.w - 2.0 * PAD, r.h - HEAD - PAD - 4.0);
        let font = l.font(self.size, Weight::Regular);
        let mut ui = Ui::new(c, &mut self.kit, i);
        ui.edit_at(FIELD, field, &mut self.text, tr("Type here"), MOST, &font, false);
        ui.finish();
    }
}

impl Drop for Pad {
    fn drop(&mut self) {
        if !self.hwnd.is_invalid() {
            window::destroy(self.hwnd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::Mods;
    use crate::model::Theme;

    #[test]
    fn typing_goes_to_the_end_and_esc_closes() {
        let mut m = Module::new("note");
        m.set("text", "Milk");
        let all = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let screen = Monitor { handle: 0, device: String::new(), primary: true, bounds: all, work: all, scale: 1.0 };
        let at = RECT { left: 1850, top: 1040, right: 1900, bottom: 1070 };
        let mut p = Pad::with(HWND::default(), &m, &Look::new(&Theme::default()), &screen, at).unwrap();
        p.frame(Input { x: -1.0, y: -1.0, ..Default::default() });
        assert!(!p.changed() && p.origin.0 + (p.room.0 * screen.scale) as i32 <= 1960 && p.origin.1 + (p.room.1 * screen.scale) as i32 <= 1120);
        let key = |p: &mut Pad, k: VIRTUAL_KEY| p.handle(&Event::Key(0, k.0, Mods::default()));
        assert!(key(&mut p, VK_RETURN));
        ['a', '\u{5D0}', 'b'].into_iter().for_each(|c| assert!(p.handle(&Event::Char(0, c))));
        assert!(key(&mut p, VK_BACK) && key(&mut p, VK_TAB));
        assert_eq!((p.text.as_str(), p.changed()), ("Milk\na\u{5D0}", true));
        assert!(!key(&mut p, VK_ESCAPE));
        assert!(setting("clock").is_none());
    }
}
