use crate::feeds::{Msg, Post};
use crate::gfx::Image;
use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::*;
use windows::Storage::Streams::{Buffer, DataReader, InputStreamOptions};
use windows::Win32::Foundation::ERROR_TIMEOUT;
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::core::Result;

const PATIENCE: Duration = Duration::from_secs(2);
const RETRIES: u32 = 5;
const SOON: Duration = Duration::from_millis(150);
const SETTLE: Duration = Duration::from_secs(3);

type Session = GlobalSystemMediaTransportControlsSession;
type Manager = GlobalSystemMediaTransportControlsSessionManager;

#[derive(Clone, Default)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub art: Option<Image>,
    pub span: Span,
}

#[derive(Clone, Copy, Default)]
pub struct Span {
    pub at: f32,
    pub length: f32,
    pub read: Option<Instant>,
}

impl Track {
    pub fn same(&self, other: &Track) -> bool {
        self.title == other.title && self.artist == other.artist
    }

    pub fn moves(&self) -> bool {
        self.playing && self.span.length > 0.0
    }

    pub fn at(&self) -> f32 {
        let since = self.span.read.filter(|_| self.playing).map_or(0.0, |t| t.elapsed().as_secs_f32());
        (self.span.at + since).clamp(0.0, self.span.length.max(0.0))
    }

    pub fn progress(&self) -> f32 {
        if self.span.length > 0.0 { self.at() / self.span.length } else { 0.0 }
    }
}

#[derive(Default)]
pub struct Pressed(Option<(bool, Instant)>);

impl Pressed {
    pub fn press(&mut self, t: &mut Track) {
        let now = Instant::now();
        t.span = Span { at: t.at(), read: Some(now), ..t.span };
        t.playing = !t.playing;
        self.0 = Some((t.playing, now + SETTLE));
    }

    pub fn hold(&self, t: &mut Track, shown: Option<&Track>) {
        if let Some((playing, until)) = self.0
            && Instant::now() < until
            && shown.is_some_and(|s| s.same(t))
        {
            t.playing = playing;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Control {
    Toggle,
    Next,
    Previous,
    Session,
    Refresh,
    Timeline,
    Seek(u32),
}

impl Control {
    fn is_news(self) -> bool {
        matches!(self, Self::Session | Self::Refresh | Self::Timeline)
    }
}

pub fn start(post: Post) -> Sender<Control> {
    let (tx, rx) = channel();
    let inner = tx.clone();
    super::thread("media", move || {
        if let Err(e) = run(post, inner, rx) {
            crate::store::log("media", e);
        }
    });
    tx
}

fn wait(listen: impl FnOnce(Box<dyn FnOnce() + Send>) -> Result<()>, mut late: impl FnMut()) -> Result<()> {
    let (tx, rx) = channel();
    listen(Box::new(move || _ = tx.send(())))?;
    if rx.recv_timeout(SOON).is_ok() {
        return Ok(());
    }
    late();
    rx.recv_timeout(PATIENCE).map_err(|_| ERROR_TIMEOUT.to_hresult().into())
}

fn manager() -> Result<Manager> {
    let ask = || {
        let asked = Manager::RequestAsync()?;
        wait(|done| asked.when(|_| done()), || ())?;
        asked.GetResults()
    };
    let mut tries = 0;
    loop {
        match ask() {
            Err(_) if tries < 8 => {
                tries += 1;
                std::thread::sleep(Duration::from_secs(tries * 2));
            }
            done => return done,
        }
    }
}

fn run(post: Post, tx: Sender<Control>, rx: Receiver<Control>) -> Result<()> {
    let manager = manager()?;
    let notify = |tx: &Sender<Control>, c: Control| {
        let tx = std::sync::Mutex::new(tx.clone());
        move || {
            if let Ok(t) = tx.lock() {
                let _ = t.send(c);
            }
        }
    };
    let n = notify(&tx, Control::Session);
    manager.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
        n();
        Ok(())
    }))?;
    let mut session: Option<(Session, i64, i64, Option<i64>)> = None;
    let mut queue = VecDeque::from([Control::Session]);
    let (mut tries, mut again, mut check) = (0, None::<Instant>, None::<Instant>);
    loop {
        if queue.is_empty() {
            let due = again.into_iter().chain(check).min();
            let pause = due.map_or(Duration::MAX, |t| t.saturating_duration_since(Instant::now()));
            match rx.recv_timeout(pause) {
                Ok(c) => queue.push_back(c),
                Err(RecvTimeoutError::Timeout) if due == again => queue.push_back(Control::Session),
                Err(RecvTimeoutError::Timeout) => queue.push_back(Control::Refresh),
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
        }
        while let Ok(c) = rx.try_recv() {
            if !c.is_news() {
                let at = queue.iter().take_while(|q| !q.is_news()).count();
                queue.insert(at, c);
            } else if !queue.contains(&c) {
                queue.push_back(c);
            }
        }
        let Some(c) = queue.pop_front() else { continue };
        let current = session.as_ref().map(|s| s.0.clone());
        match c {
            Control::Toggle => {
                drop(current.map(|s| s.TryTogglePlayPauseAsync()));
                check = Some(Instant::now() + SETTLE + SOON);
            }
            Control::Next => drop(current.map(|s| s.TrySkipNextAsync())),
            Control::Previous => drop(current.map(|s| s.TrySkipPreviousAsync())),
            Control::Seek(ms) => {
                if let Some(s) = current {
                    let start = s.GetTimelineProperties().and_then(|t| t.StartTime()).map_or(0, |t| t.Duration);
                    drop(s.TryChangePlaybackPositionAsync(start + ms as i64 * 10_000));
                }
            }
            Control::Session => {
                if let Some((s, a, b, c)) = session.take() {
                    let _ = s.RemoveMediaPropertiesChanged(a);
                    let _ = s.RemovePlaybackInfoChanged(b);
                    let _ = c.map(|c| s.RemoveTimelinePropertiesChanged(c));
                }
                if let Ok(s) = manager.GetCurrentSession() {
                    let (p, q, r) = (notify(&tx, Control::Refresh), notify(&tx, Control::Refresh), notify(&tx, Control::Timeline));
                    let a = s.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
                        p();
                        Ok(())
                    }));
                    let b = s.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
                        q();
                        Ok(())
                    }));
                    let c = s.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
                        r();
                        Ok(())
                    }));
                    if let (Ok(a), Ok(b)) = (a, b) {
                        session = Some((s, a, b, c.ok()));
                    }
                }
                queue.retain(|c| *c != Control::Refresh);
                queue.push_front(Control::Refresh);
            }
            Control::Timeline => {
                if let Some(span) = current.and_then(|s| span(&s).ok())
                    && !post.send(Msg::Timeline(span))
                {
                    return Ok(());
                }
            }
            Control::Refresh => {
                check = check.filter(|t| *t > Instant::now());
                let found = current.map(|s| read(&s, |t| _ = post.send(Msg::Song(t))));
                let settled = match &found {
                    Some(Ok((_, whole))) => *whole,
                    Some(Err(_)) => false,
                    None => manager.GetCurrentSession().is_err(),
                };
                tries = if settled || tries == RETRIES { 0 } else { tries + 1 };
                again = (tries > 0).then(|| Instant::now() + PATIENCE * tries);
                let track = found.and_then(|f| f.ok()).map(|f| f.0).filter(|t| !t.title.is_empty());
                let news = match track {
                    Some(t) if !settled => Msg::Song(t),
                    t => Msg::Media(t),
                };
                if !post.send(news) {
                    return Ok(());
                }
            }
        }
    }
}

fn read(s: &Session, early: impl Fn(Track)) -> Result<(Track, bool)> {
    let asked = s.TryGetMediaPropertiesAsync()?;
    wait(|done| asked.when(|_| done()), || ())?;
    let p = asked.GetResults()?;
    let playing = s.GetPlaybackInfo()?.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let track = Track { title: p.Title()?.to_string(), artist: p.Artist()?.to_string(), playing, art: None, span: span(s).unwrap_or_default() };
    let art = artwork(&p, || {
        if !track.title.is_empty() {
            early(track.clone());
        }
    });
    let whole = art.is_ok() || p.Thumbnail().is_err();
    Ok((Track { art: art.ok().flatten(), ..track }, whole))
}

fn span(s: &Session) -> Result<Span> {
    let t = s.GetTimelineProperties()?;
    let seconds = |ticks: i64| ticks as f32 / 1.0e7;
    let playing = s.GetPlaybackInfo()?.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let now = unsafe { GetSystemTimeAsFileTime() };
    let now = (now.dwHighDateTime as i64) << 32 | now.dwLowDateTime as i64;
    let age = seconds(now - t.LastUpdatedTime()?.UniversalTime);
    let start = t.StartTime()?.Duration;
    let at = seconds(t.Position()?.Duration - start) + if playing && (0.0..86400.0).contains(&age) { age } else { 0.0 };
    Ok(Span { at, length: seconds(t.EndTime()?.Duration - start), read: Some(Instant::now()) })
}

fn artwork(p: &GlobalSystemMediaTransportControlsSessionMediaProperties, late: impl Fn()) -> Result<Option<Image>> {
    let opened = p.Thumbnail()?.OpenReadAsync()?;
    wait(|done| opened.when(|_| done()), &late)?;
    let stream = opened.GetResults()?;
    let size = stream.Size()?.min(8 << 20) as u32;
    let buffer = Buffer::Create(size)?;
    let reading = stream.ReadAsync(&buffer, size, InputStreamOptions::None)?;
    wait(|done| reading.when(|_| done()), &late)?;
    let filled = reading.GetResults()?;
    let mut bytes = vec![0u8; filled.Length()? as usize];
    DataReader::FromBuffer(&filled)?.ReadBytes(&mut bytes)?;
    Ok(Image::decode(&bytes, 160))
}
