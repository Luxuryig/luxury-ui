use crate::win::ipc::Verb;
use std::cell::RefCell;
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum WinChange {
    Foreground,
    Title,
    Shown,
    Gone,
    Moved,
    List,
    Calls,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Button {
    Left,
    Right,
    Middle,
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Mods {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    Window(WinChange, isize),
    Move(isize, i32, i32),
    Leave(isize),
    Down(isize, Button, i32, i32),
    Up(isize, Button, i32, i32),
    Double(isize, i32, i32),
    Wheel(isize, f32),
    Key(isize, u16, Mods),
    Char(isize, char),
    Drop(isize, Vec<String>, (i32, i32)),
    Active(isize, bool),
    Size(isize, i32, i32),
    Dpi(isize),
    Paint(isize),
    Close(isize),
    Hotkey(i32),
    Command(Verb, String),
    Display,
    WorkArea,
    Paper,
    Motion,
    TaskbarCreated,
    Resume,
    Power,
    Clock,
    Copied,
}

thread_local!(static QUEUE: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) });

pub fn push(e: Event) {
    QUEUE.with_borrow_mut(|q| {
        let same = |a: &Event, b: &Event| match (a, b) {
            (Event::Move(x, ..), Event::Move(y, ..)) | (Event::Size(x, ..), Event::Size(y, ..)) => x == y,
            _ => a == b && !matches!(a, Event::Key(..) | Event::Char(..) | Event::Wheel(..)),
        };
        match q.back_mut() {
            Some(last) if same(last, &e) => *last = e,
            _ => q.push_back(e),
        }
    });
}

pub fn pop() -> Option<Event> {
    QUEUE.with_borrow_mut(|q| q.pop_front())
}
