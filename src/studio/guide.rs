use super::*;
use crate::guard::PANIC_KEYS;

const STEPS: usize = 5;
const CHANGED: [u32; 3] = [0, 6, 1];
const REST: Duration = Duration::from_millis(280);

#[derive(Clone, Default, PartialEq)]
pub struct Guide {
    pub step: usize,
    pub pick: Option<String>,
    pub turned: f32,
    pub moved: Option<Instant>,
}

pub fn is_new_since(version: &str) -> bool {
    let had: Vec<u32> = version.split('.').filter_map(|n| n.parse().ok()).collect();
    had.as_slice() < CHANGED.as_slice()
}

impl Guide {
    fn go(&mut self, by: isize) {
        self.step = self.step.saturating_add_signed(by).min(STEPS - 1);
        self.turned = 0.0;
        self.moved = Some(Instant::now());
    }

    fn turn(&mut self, wheel: f32) {
        if self.moved.is_some_and(|t| t.elapsed() < REST) {
            return;
        }
        self.turned = if self.turned * wheel > 0.0 { 0.0 } else { self.turned } - wheel;
        if self.turned.abs() >= 0.9 {
            self.go(self.turned.signum() as isize);
        }
    }
}

impl Studio {
    pub(super) fn leave_guide(&mut self, g: &Guide) {
        let picked = g.pick.as_ref().and_then(|id| self.presets.iter().find(|q| q.id == *id));
        if let Some(q) = picked.filter(|q| q.name != self.profile.name) {
            self.todo.push(Todo::Adopt(Box::new(q.clone())));
        }
    }

    pub(super) fn guide(&mut self, ui: &mut Ui, room: Rect, g: &mut Guide) -> bool {
        let (w, h) = (660.0, 506.0);
        let r = Rect::new((room.w - w) / 2.0, ((room.h - h) / 2.0).max(10.0), w, h);
        ui.panel(r, 20.0);
        if ui.i.wheel != 0.0 {
            g.turn(ui.i.wheel);
            ui.i.wheel = 0.0;
        }
        match ui.i.key.map(VIRTUAL_KEY) {
            Some(VK_DOWN | VK_RIGHT | VK_NEXT) => g.go(1),
            Some(VK_UP | VK_LEFT | VK_PRIOR) => g.go(-1),
            _ => {}
        }

        let foot = Rect::new(r.x + 28.0, r.bottom() - 56.0, r.w - 56.0, 36.0);
        let last = g.step == STEPS - 1;
        let next = Rect::new(foot.right() - 150.0, foot.y, 150.0, foot.h);
        if ui.button_at(key_of("guide-next"), next, "", if last { "Get started" } else { "Next" }, Tone::Primary) {
            if last {
                self.leave_guide(g);
                return false;
            }
            g.go(1);
        }
        if !last && ui.button_at(key_of("guide-skip"), Rect::new(foot.x - 12.0, foot.y, 116.0, foot.h), "", "Skip", Tone::Quiet) {
            self.leave_guide(g);
            return false;
        }

        if g.step == 0 {
            ui.line("Scroll or press Next", &body(12.0), Rect::new(foot.x + 84.0, foot.y, 200.0, foot.h), FAINT);
        }

        let at = key_of("guide-at");
        if g.moved.is_none() {
            ui.k.anim.set(at, g.step as f32);
        }
        ui.k.anim.aim(at, g.step as f32);
        let now = ui.k.anim.get(at);
        let view = Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, foot.y - r.y - 11.0);
        let clip = ui.c.push_clip(view);
        let mut open = true;
        for step in 0..STEPS {
            let off = (step as f32 - now) * view.h;
            if off.abs() < view.h {
                (ui.x, ui.y, ui.w) = (r.x + 28.0, r.y + 24.0 + off, r.w - 76.0);
                let live = step == g.step;
                open &= match step {
                    0 => self.guide_hello(ui, view.y + off + view.h),
                    1 => self.guide_pick(ui, g, live),
                    2 => self.guide_make(ui, live),
                    3 => self.guide_edit(ui),
                    _ => self.guide_on(ui),
                };
            }
        }
        ui.c.pop_clip(clip);

        let top = view.cy() - STEPS as f32 * 11.0;
        for step in 0..STEPS {
            let id = key_of(&("guide-dot", step));
            let b = Rect::new(r.right() - 32.0, top + step as f32 * 22.0, 24.0, 22.0);
            if ui.press(id, b) {
                g.go(step as isize - g.step as isize);
            }
            let near = (1.0 - (step as f32 - now).abs()).clamp(0.0, 1.0);
            let ink = INK.with_alpha(0.22 + 0.3 * ui.heat(id)).mix(ui.k.accent, near);
            let tall = 6.0 + 10.0 * near;
            ui.c.fill(Rect::new(b.cx() - 3.0, b.cy() - tall / 2.0, 6.0, tall), 3.0, ink);
            ui.ring(id, b, 8.0);
        }
        open
    }

    fn guide_hello(&mut self, ui: &mut Ui, bottom: f32) -> bool {
        self.head(ui, "Welcome to Luxury UI", "Give your desktop its own bars, docks, widgets and wallpaper. Nothing on your PC changes until you press Turn on.");
        if let Some(img) = &self.stage.image {
            let (w, h) = (img.w as f32, img.h as f32);
            let k = (ui.w / w).min((bottom - ui.y - 8.0) / h);
            let pic = Rect::new(ui.x + (ui.w - w * k) / 2.0, ui.y, w * k, h * k);
            ui.c.image(img, pic, 12.0, 1.0, false);
            ui.c.stroke(pic, 12.0, 1.0, INK.with_alpha(0.14));
        }
        true
    }

    fn guide_pick(&mut self, ui: &mut Ui, g: &mut Guide, live: bool) -> bool {
        self.head(ui, "Pick a setup to start from", "Click one you like. There are more on the Setups page, and you can change everything about them.");
        let (gap, high) = (14.0, 24.0);
        let w = (ui.w - gap * 2.0) / 3.0;
        let tall = w * 0.5625;
        let list: Vec<Profile> = self.presets.iter().take(6).cloned().collect();
        for (n, q) in list.iter().enumerate() {
            let b = Rect::new(ui.x + (n % 3) as f32 * (w + gap), ui.y + (n / 3) as f32 * (tall + high + 6.0), w, tall + high);
            let pic = Rect::new(b.x, b.y, w, tall);
            let id = key_of(&("guide-setup", &q.id));
            if live && ui.press(id, b) {
                g.pick = if g.pick.as_ref() == Some(&q.id) { None } else { Some(q.id.clone()) };
                ui.k.again = true;
            }
            self.thumb(ui, q, pic);
            let on = g.pick.as_ref() == Some(&q.id);
            let edge = if on { ui.k.accent } else { INK.with_alpha(0.12 + 0.3 * ui.heat(id)) };
            ui.c.stroke(if on { pic.inset(-2.0) } else { pic }, if on { 12.0 } else { 10.0 }, if on { 2.0 } else { 1.0 }, edge);
            ui.name(&q.name, &if on { strong(12.5) } else { body(12.5) }, Rect::new(b.x + 2.0, pic.bottom() + 4.0, w - 4.0, 18.0), if on { INK } else { MUTED });
            ui.ring(id, pic, 10.0);
        }
        ui.y += 2.0 * (tall + high + 6.0) + 4.0;
        if self.seelen.is_some() {
            let b = Rect::new(ui.x, ui.y, 240.0, 34.0);
            if ui.button_at(key_of("guide-seelen"), b, "\u{E896}", "Copy my Seelen setup", Tone::Plain) && live {
                self.todo.push(Todo::Seelen);
                return false;
            }
        }
        true
    }

    fn guide_make(&mut self, ui: &mut Ui, live: bool) -> bool {
        self.head(ui, "Or make your own", "Five easy steps to a desktop that looks good");
        guide_row(ui, "\u{E8B9}", "Every wallpaper in six moods", "Autumn, moonlight, mist and more, each with matching colours");
        guide_row(ui, "\u{E8B1}", "Surprise me", "A whole new setup with every click, until you like one");
        guide_row(ui, "\u{E8A9}", "Tidy up", "One click puts all widgets in line. New ones find a free place");
        guide_row(ui, "\u{E8FB}", "Fix it for me", "Shows up when something is cut off, hard to read or in the way");
        ui.y += 4.0;
        if ui.button_at(key_of("guide-own"), Rect::new(ui.x, ui.y, 200.0, 34.0), "\u{E710}", "Make your own", Tone::Primary) && live {
            self.todo.push(Todo::Begin);
            return false;
        }
        true
    }

    fn guide_edit(&mut self, ui: &mut Ui) -> bool {
        self.head(ui, "Make it yours", "Use the pages on the left. The big preview shows every change right away, and Ctrl+Z takes it back.");
        let keys = fill("Press {} once your setup is on. Type ? to see what it can do", &[&self.profile.launcher.hotkey]);
        for (page, text) in [
            (Page::Look, "Colours, corners, fonts and animations"),
            (Page::Layout, "Drag bars, docks and widgets where you want them"),
            (Page::Wallpaper, "A drawn one, your own picture or a whole folder"),
            (Page::Launcher, keys.as_str()),
        ] {
            if let Some((_, name, glyph)) = PAGES.iter().find(|q| q.0 == page) {
                guide_row(ui, glyph, name, text);
            }
        }
        guide_row(ui, "\u{E713}", "Ctrl+K", "Finds any setting by a word, like size or taskbar");
        true
    }

    fn guide_on(&mut self, ui: &mut Ui) -> bool {
        self.head(ui, "Turn it on when you are ready", "The first time, it shows what will change before anything happens.");
        guide_row(ui, "\u{E7E8}", "Turn on", "Bottom left. Press it again to turn everything off");
        guide_row(ui, "\u{E7A7}", PANIC_KEYS, "Works anywhere and puts Windows back to how it was");
        guide_row(ui, "\u{E72D}", "Show it off", "Top right. Makes a picture of your setup to post");
        guide_row(ui, "\u{E897}", "This guide", "Open it again with the button next to the search");
        true
    }
}

fn guide_row(ui: &mut Ui, glyph: &str, name: &str, text: &str) {
    let r = Rect::new(ui.x, ui.y, ui.w, 62.0);
    let a = ui.k.accent;
    ui.c.fill(r, 12.0, INK.with_alpha(0.05));
    ui.glyph(glyph, 18.0, Rect::new(r.x + 12.0, r.y, 36.0, r.h), a);
    ui.line(name, &strong(14.0), Rect::new(r.x + 62.0, r.y + 11.0, r.w - 76.0, 20.0), INK);
    ui.line(text, &body(12.5), Rect::new(r.x + 62.0, r.y + 32.0, r.w - 76.0, 18.0), MUTED);
    ui.y += 70.0;
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_new_guide_shows_once() {
        let new = super::is_new_since;
        assert!(new("0.5.1") && new("0.6.0") && new("") && new("0.4.7"));
        assert!(!new("0.6.1") && !new("0.6.2") && !new("0.10.0") && !new("1.0.0"));
    }
}
