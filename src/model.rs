use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

macro_rules! choices {
    ($($name:ident { $first:ident = $fl:literal $(, $var:ident = $label:literal)* $(,)? })*) => {
        $(
            #[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize)]
            pub enum $name { #[default] $first $(, $var)* }

            impl<'de> Deserialize<'de> for $name {
                fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                    let word = String::deserialize(d)?;
                    Ok(match word.as_str() {
                        $(stringify!($var) => $name::$var,)*
                        _ => $name::$first,
                    })
                }
            }

            #[allow(dead_code)]
            impl $name {
                pub const ALL: &'static [$name] = &[$name::$first $(, $name::$var)*];
                pub const LABELS: &'static [&'static str] = &[$fl $(, $label)*];
                pub fn index(self) -> usize { Self::ALL.iter().position(|v| *v == self).unwrap_or(0) }
            }
        )*
    };
}

choices! {
    Kind { Bar = "Bar", Dock = "Dock", Widget = "Widget" }
    Edge { Top = "Top", Bottom = "Bottom", Left = "Left", Right = "Right" }
    Length { Fill = "Full width", Fit = "Fit content" }
    Align { Start = "Start", Center = "Centre", End = "End" }
    Blur { None = "Solid", Blur = "Blur", Acrylic = "Frosted", Liquid = "Liquid" }
    Hover { None = "None", Fill = "Fill", Lift = "Lift", Glow = "Glow" }
    Motion { None = "Off", Glide = "Glide", Spring = "Spring" }
    PaperMode { Keep = "Mine", Art = "Generated", Image = "Picture", Folder = "Folder" }
    ArtStyle { Silk = "Silk", Glow = "Glow", Horizon = "Horizon", Dunes = "Dunes", Peaks = "Peaks", Orbit = "Orbit", City = "City", Aurora = "Aurora", Rain = "Rain", Contours = "Contours", Tide = "Tide", Forest = "Forest", Petals = "Petals", Ribbons = "Ribbons", Bubbles = "Bubbles", Swell = "Swell", Reef = "Reef", Pixels = "Pixels", Alps = "Alps" }
    Paints { Off = "Off", Words = "Words", Bubbles = "Bubbles" }
    Corners { Default = "Normal", Square = "Square", Round = "Round", Small = "Small" }
    ColorMode { Keep = "Mine", Dark = "Dark", Light = "Light" }
    LauncherLayout { List = "List", Grid = "Grid", Full = "Full screen" }
    TileLayout { Main = "Main", Columns = "Columns", Grid = "Grid", Spiral = "Spiral" }
    HotCorner { Nothing = "Nothing", Launcher = "Launcher", Desktop = "Show desktop", Quick = "Quick settings", Tile = "Arrange windows", Paper = "Next wallpaper", Shot = "Screenshot", Standby = "Standby clock", Lock = "Lock" }
    ShortcutJob { App = "Open an app", Open = "Open a file or website", Setup = "Switch to a setup", Next = "Next setup", Quick = "Quick settings", Theme = "Light or dark", Desktop = "Show desktop", Paper = "Next wallpaper", Play = "Play or pause", Skip = "Next song", Back = "Previous song", Mute = "Mute", Hears = "Microphone on or off", Shot = "Screenshot", Color = "Pick a colour from the screen", Above = "Keep the window on top", Awake = "Stay awake", Power = "Power menu", Standby = "Standby clock" }
    GlancePlace { Off = "Off", Top = "Top", Bottom = "Bottom" }
    Face { Digits = "Digits", Glass = "Glass", Analog = "Analog", Words = "Words", Poster = "Poster", Flip = "Flip", Ring = "Ring" }
    Days { Every = "Every day", Week = "Weekdays", Weekend = "Weekend" }
    SceneKind { Time = "Time", App = "App", Battery = "Battery", Screens = "Screens" }
}

impl Blur {
    pub fn by_windows(self) -> bool {
        matches!(self, Blur::Blur | Blur::Acrylic)
    }
}

pub fn new_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let t = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let mut x = t ^ n.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ ((std::process::id() as u64) << 40);
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    format!("{:012x}", x & 0xFFFF_FFFF_FFFF)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Profile {
    pub schema: u32,
    pub id: String,
    pub name: String,
    pub author: String,
    pub tagline: String,
    pub theme: Theme,
    pub surfaces: Vec<Surface>,
    pub wallpaper: Wallpaper,
    pub system: System,
    pub launcher: Launcher,
    pub glance: Glance,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Glance {
    pub place: GlancePlace,
    pub volume: bool,
    pub songs: bool,
    pub charging: bool,
    pub battery: bool,
    pub timers: bool,
}

impl Default for Glance {
    fn default() -> Self {
        Self { place: GlancePlace::Off, volume: true, songs: true, charging: true, battery: true, timers: true }
    }
}

pub const SCHEMA: u32 = 1;

impl Default for Profile {
    fn default() -> Self {
        Self {
            schema: SCHEMA,
            id: String::new(),
            name: "Untitled".into(),
            author: String::new(),
            tagline: String::new(),
            theme: Theme::default(),
            surfaces: Vec::new(),
            wallpaper: Wallpaper::default(),
            system: System::default(),
            glance: Glance::default(),
            launcher: Launcher::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Theme {
    pub surface: String,
    pub surface_end: String,
    pub angle: f32,
    pub text: String,
    pub muted: String,
    pub accent: String,
    pub accent_end: String,
    pub music: bool,
    pub border: String,
    pub border_width: f32,
    pub accent_border: bool,
    pub radius: f32,
    pub opacity: f32,
    pub blur: Blur,
    pub frost: f32,
    pub shadow: f32,
    pub font: String,
    pub number_font: String,
    pub font_size: f32,
    pub padding: f32,
    pub gap: f32,
    pub hover: Hover,
    pub motion: Motion,
    pub speed: f32,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            surface: "#1C1418".into(),
            surface_end: "#1C1418".into(),
            angle: 90.0,
            text: "#F6ECEE".into(),
            muted: "#A8959C".into(),
            accent: "#F08CA6".into(),
            accent_end: "#F6C28B".into(),
            music: false,
            border: "#33FFFFFF".into(),
            border_width: 1.0,
            accent_border: false,
            radius: 14.0,
            opacity: 0.86,
            blur: Blur::None,
            frost: 0.2,
            shadow: 0.45,
            font: "Segoe UI Variable Text".into(),
            number_font: "Bahnschrift".into(),
            font_size: 13.0,
            padding: 8.0,
            gap: 6.0,
            hover: Hover::Fill,
            motion: Motion::Glide,
            speed: 1.0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Style {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub surface: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub surface_end: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border_width: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blur: Option<Blur>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_size: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub padding: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gap: Option<f32>,
}

impl Style {
    pub fn resolve(&self, t: &Theme) -> Theme {
        let mut r = t.clone();
        if let Some(v) = &self.surface {
            r.surface = v.clone();
            r.surface_end = v.clone();
        }
        if let Some(v) = &self.surface_end {
            r.surface_end = v.clone();
        }
        if let Some(v) = &self.text {
            r.text = v.clone();
        }
        if let Some(v) = &self.accent {
            r.accent = v.clone();
            r.accent_end = v.clone();
        }
        if let Some(v) = &self.border {
            r.border = v.clone();
            r.accent_border = false;
        }
        if let Some(v) = &self.font {
            r.font = v.clone();
        }
        r.border_width = self.border_width.unwrap_or(r.border_width);
        r.radius = self.radius.unwrap_or(r.radius);
        r.opacity = self.opacity.unwrap_or(r.opacity);
        r.blur = self.blur.unwrap_or(r.blur);
        r.shadow = self.shadow.unwrap_or(r.shadow);
        r.font_size = self.font_size.unwrap_or(r.font_size);
        r.padding = self.padding.unwrap_or(r.padding);
        r.gap = self.gap.unwrap_or(r.gap);
        r
    }

    pub fn clear_colors(&mut self) {
        self.surface = None;
        self.surface_end = None;
        self.text = None;
        self.accent = None;
        self.border = None;
        self.font = None;
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Surface {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub enabled: bool,
    pub monitor: String,
    pub edge: Edge,
    pub length: Length,
    pub align: Align,
    pub thickness: f32,
    pub edge_gap: f32,
    pub side_gap: f32,
    pub reserve: bool,
    pub auto_hide: bool,
    pub dodge: bool,
    pub clear: bool,
    pub bubbles: bool,
    pub tiles: bool,
    pub paints: Paints,
    pub framed: bool,
    pub above: bool,
    pub anchor_x: Align,
    pub anchor_y: Align,
    pub offset_x: f32,
    pub offset_y: f32,
    pub width: f32,
    pub height: f32,
    pub style: Style,
    pub modules: Vec<Module>,
}

impl Default for Surface {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: "Bar".into(),
            kind: Kind::Bar,
            enabled: true,
            monitor: "primary".into(),
            edge: Edge::Top,
            length: Length::Fill,
            align: Align::Center,
            thickness: 40.0,
            edge_gap: 8.0,
            side_gap: 8.0,
            reserve: true,
            auto_hide: false,
            dodge: false,
            clear: false,
            bubbles: false,
            tiles: false,
            paints: Paints::Off,
            framed: false,
            above: false,
            anchor_x: Align::End,
            anchor_y: Align::Start,
            offset_x: 40.0,
            offset_y: 80.0,
            width: 280.0,
            height: 160.0,
            style: Style::default(),
            modules: Vec::new(),
        }
    }
}

impl Profile {
    pub fn replaces_taskbar(&self) -> bool {
        self.surfaces.iter().any(|s| s.enabled && s.is_edge() && s.modules.iter().any(|m| m.enabled && matches!(m.kind.as_str(), "apps" | "launcher" | "group")))
    }
}

impl Surface {
    pub fn hides(&self) -> bool {
        self.enabled && self.is_edge() && (self.auto_hide || self.dodge)
    }

    pub fn always_show(&mut self, on: bool) {
        if self.enabled && self.is_edge() {
            (self.auto_hide, self.dodge) = (false, !on);
            self.reserve |= on;
        }
    }

    pub fn keeps_clear(&self) -> bool {
        self.is_edge() && self.reserve && !self.auto_hide && !self.dodge
    }

    pub fn dress(&self, theme: &Theme) -> Theme {
        let mut t = self.style.resolve(theme);
        if self.is_clear() || (self.in_bubbles() && t.blur.by_windows()) {
            t.blur = Blur::None;
        }
        if self.is_clear() {
            (t.opacity, t.shadow, t.border_width) = (0.0, 0.0, 0.0);
        }
        t
    }

    pub fn sees_through(&self, theme: &Theme) -> bool {
        let t = self.dress(theme);
        let words = |m: &Module| m.enabled && m.kind == "clock" && m.str("face") == "Glass";
        self.enabled && ((t.blur == Blur::Liquid && t.opacity > 0.0) || (!self.is_edge() && self.modules.iter().any(words)))
    }

    pub fn may_go_behind(&self) -> bool {
        let mut on = self.modules.iter().filter(|m| m.enabled);
        !self.is_edge() && on.next().is_some_and(|m| m.kind == "clock") && on.next().is_none()
    }

    pub fn goes_behind(&self, paper: &Wallpaper) -> bool {
        self.may_go_behind() && self.modules.iter().any(|m| m.enabled && m.on("depth")) && crate::gfx::depth::has_front(paper)
    }

    pub fn strip(&self, area: Rect) -> Rect {
        let deep = self.thickness + self.edge_gap;
        match self.edge {
            Edge::Top => Rect::new(area.x, area.y, area.w, deep),
            Edge::Bottom => Rect::new(area.x, area.bottom() - deep, area.w, deep),
            Edge::Left => Rect::new(area.x, area.y, deep, area.h),
            Edge::Right => Rect::new(area.right() - deep, area.y, deep, area.h),
        }
    }

    pub fn is_clear(&self) -> bool {
        self.clear && self.is_edge()
    }

    pub fn in_bubbles(&self) -> bool {
        self.bubbles && self.is_edge() && !self.clear
    }

    pub fn tile(&self, padding: f32) -> Option<f32> {
        (self.tiles && self.is_edge() && !self.clear && !self.in_bubbles()).then(|| (self.thickness - 2.0 * padding).max(16.0))
    }

    pub fn is_edge(&self) -> bool {
        self.kind != Kind::Widget
    }
    pub fn on_top(&self) -> bool {
        self.is_edge() || self.above
    }
    pub fn vertical(&self) -> bool {
        !self.is_edge() || matches!(self.edge, Edge::Left | Edge::Right)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Module {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub zone: Align,
    pub enabled: bool,
    pub settings: BTreeMap<String, String>,
}

impl Default for Module {
    fn default() -> Self {
        Self { id: String::new(), kind: String::new(), zone: Align::Start, enabled: true, settings: BTreeMap::new() }
    }
}

impl Module {
    pub fn new(kind: &str) -> Self {
        Self { id: new_id(), kind: kind.into(), ..Default::default() }
    }
    pub fn str(&self, key: &str) -> &str {
        match self.settings.get(key) {
            Some(v) => v,
            None => crate::catalog::default_of(&self.kind, key),
        }
    }
    pub fn on(&self, key: &str) -> bool {
        self.str(key) == "true"
    }
    pub fn num(&self, key: &str) -> f32 {
        self.str(key)
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
            .or_else(|| crate::catalog::default_of(&self.kind, key).parse().ok())
            .unwrap_or(0.0)
    }
    pub fn list(&self, key: &str) -> Vec<String> {
        self.str(key).split('|').filter(|s| !s.is_empty()).map(String::from).collect()
    }
    pub fn set(&mut self, key: &str, value: impl ToString) {
        self.settings.insert(key.into(), value.to_string());
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Wallpaper {
    pub mode: PaperMode,
    pub art: ArtStyle,
    pub a: String,
    pub b: String,
    pub c: String,
    pub seed: u32,
    pub image: String,
    pub folder: String,
    pub minutes: f32,
    pub shuffle: bool,
    pub daylight: bool,
    pub follow: bool,
    pub dark: f32,
    pub soft: f32,
}

impl Wallpaper {
    pub fn treated(&self) -> bool {
        matches!(self.mode, PaperMode::Image | PaperMode::Folder) && (self.dark > 0.0 || self.soft > 0.0)
    }
}

impl Default for Wallpaper {
    fn default() -> Self {
        Self {
            mode: PaperMode::Keep,
            art: ArtStyle::Silk,
            a: "#1A0F14".into(),
            b: "#7A2E46".into(),
            c: "#F2B48C".into(),
            seed: 7,
            image: String::new(),
            folder: String::new(),
            minutes: 30.0,
            shuffle: true,
            daylight: false,
            follow: false,
            dark: 0.0,
            soft: 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct System {
    pub hide_taskbar: bool,
    pub hide_icons: bool,
    pub color_mode: ColorMode,
    pub borders: bool,
    pub active_border: String,
    pub inactive_border: String,
    pub corners: Corners,
    pub screen_corners: f32,
    pub dim: f32,
    pub hot_corners: [HotCorner; 4],
    pub tiling: Tiling,
}

impl Default for System {
    fn default() -> Self {
        Self {
            hide_taskbar: false,
            hide_icons: false,
            color_mode: ColorMode::Keep,
            borders: false,
            active_border: "#F08CA6".into(),
            inactive_border: "#3A2A31".into(),
            corners: Corners::Default,
            screen_corners: 0.0,
            dim: 0.0,
            hot_corners: [HotCorner::Nothing; 4],
            tiling: Tiling::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Tiling {
    pub shortcuts: bool,
    pub auto: bool,
    pub layout: TileLayout,
    pub gap: f32,
    pub ratio: f32,
    pub skip: String,
}

impl Default for Tiling {
    fn default() -> Self {
        Self { shortcuts: true, auto: false, layout: TileLayout::Main, gap: 10.0, ratio: 0.58, skip: String::new() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Launcher {
    pub enabled: bool,
    pub hotkey: String,
    pub layout: LauncherLayout,
    pub width: f32,
    pub columns: u32,
    pub dim: bool,
    pub recent: bool,
    pub clips: bool,
}

impl Default for Launcher {
    fn default() -> Self {
        Self {
            enabled: true,
            hotkey: "Alt+Space".into(),
            layout: LauncherLayout::List,
            width: 640.0,
            columns: 6,
            dim: true,
            recent: true,
            clips: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct State {
    pub active: String,
    pub autostart: bool,
    pub advanced: bool,
    pub game_mode: bool,
    pub save_battery: bool,
    pub like_windows: bool,
    pub size: u32,
    pub language: String,
    pub welcomed: bool,
    pub guided: bool,
    pub version: String,
    pub updates: bool,
    pub scenes: Vec<Scene>,
    pub shortcuts: Vec<Shortcut>,
    pub words: Vec<Word>,
    pub mac: BTreeMap<String, String>,
    pub standby: Standby,
    pub allowed: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Standby {
    pub after: u32,
    pub face: Face,
    pub discreet: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Shortcut {
    pub keys: String,
    pub job: ShortcutJob,
    pub target: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Word {
    pub word: String,
    pub text: String,
}

impl Default for Shortcut {
    fn default() -> Self {
        Self { keys: String::new(), job: ShortcutJob::App, target: String::new() }
    }
}

impl Default for State {
    fn default() -> Self {
        Self { active: String::new(), autostart: false, advanced: false, game_mode: true, save_battery: true, like_windows: false, size: 100, language: String::new(), welcomed: false, guided: false, version: String::new(), updates: true, scenes: Vec::new(), shortcuts: Vec::new(), words: Vec::new(), mac: BTreeMap::new(), standby: Standby::default(), allowed: Vec::new() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Scene {
    pub enabled: bool,
    pub kind: SceneKind,
    pub days: Days,
    pub from: String,
    pub to: String,
    pub app: String,
    pub many: bool,
    pub profile: String,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Moment<'a> {
    pub minute: u32,
    pub weekday: i32,
    pub exe: &'a str,
    pub on_battery: bool,
    pub screens: usize,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            enabled: true,
            kind: SceneKind::Time,
            days: Days::Every,
            from: "20:00".into(),
            to: "07:00".into(),
            app: String::new(),
            many: true,
            profile: String::new(),
        }
    }
}

pub fn parse_clock(s: &str) -> Option<u32> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

impl Scene {
    fn on_day(&self, weekday: i32) -> bool {
        let free = matches!(weekday.rem_euclid(7), 0 | 6);
        match self.days {
            Days::Every => true,
            Days::Week => !free,
            Days::Weekend => free,
        }
    }

    pub fn matches(&self, now: &Moment) -> bool {
        let (minute, weekday) = (now.minute, now.weekday);
        if !self.enabled || self.profile.is_empty() {
            return false;
        }
        match self.kind {
            SceneKind::Battery => now.on_battery,
            SceneKind::Screens => (now.screens > 1) == self.many,
            SceneKind::App => !self.app.is_empty() && self.app.trim_end_matches(".exe").eq_ignore_ascii_case(now.exe),
            SceneKind::Time => match (parse_clock(&self.from), parse_clock(&self.to)) {
                (Some(a), Some(b)) if a < b => minute >= a && minute < b && self.on_day(weekday),
                (Some(a), Some(b)) if a > b => minute >= a && self.on_day(weekday) || minute < b && self.on_day(weekday - 1),
                (Some(_), Some(_)) => self.on_day(weekday),
                _ => false,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn cx(&self) -> f32 {
        self.x + self.w / 2.0
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h / 2.0
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
    pub fn inset(&self, d: f32) -> Self {
        Self::new(self.x + d, self.y + d, (self.w - 2.0 * d).max(0.0), (self.h - 2.0 * d).max(0.0))
    }
    pub fn shift(&self, dx: f32, dy: f32) -> Self {
        Self::new(self.x + dx, self.y + dy, self.w, self.h)
    }
    pub fn intersect(&self, o: &Rect) -> Rect {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        Rect::new(x, y, (self.right().min(o.right()) - x).max(0.0), (self.bottom().min(o.bottom()) - y).max(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_of_a_newer_version_do_no_harm() {
        for f in Face::ALL {
            assert_eq!(serde_json::from_str::<Face>(&serde_json::to_string(f).unwrap()).unwrap(), *f);
        }
        let s: State = serde_json::from_str(r#"{"active":"mine","scenes":[{"kind":"Moon","profile":"a"}],"shortcuts":[{"job":"Fly"}],"size":125}"#).unwrap();
        assert_eq!((s.active.as_str(), s.size, s.scenes.len(), s.shortcuts.len()), ("mine", 125, 1, 1));
        assert!(serde_json::from_str::<Face>("3").is_err());
    }

    #[test]
    fn a_night_belongs_to_the_day_it_starts() {
        let s = Scene { profile: "a".into(), days: Days::Weekend, ..Default::default() };
        let at = |hour: u32, weekday: i32| s.matches(&Moment { minute: hour * 60, weekday, ..Default::default() });
        assert!(at(21, 6) && at(3, 0) && at(21, 0) && at(3, 1));
        assert!(!at(21, 5) && !at(3, 6) && !at(3, 2) && !at(12, 6));
        let day = Scene { from: "00:00".into(), to: "00:00".into(), ..s.clone() };
        let noon = |weekday| Moment { minute: 720, weekday, ..Default::default() };
        assert!(day.matches(&noon(6)) && !day.matches(&noon(3)));
        let desk = Scene { kind: SceneKind::Screens, profile: "x".into(), ..Default::default() };
        let alone = Scene { many: false, ..desk.clone() };
        let screens = |screens| Moment { screens, ..Default::default() };
        assert!(desk.matches(&screens(2)) && !desk.matches(&screens(1)) && alone.matches(&screens(1)) && !alone.matches(&screens(3)));
    }
}
