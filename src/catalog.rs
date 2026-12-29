#[derive(Clone, Copy, PartialEq)]
pub enum Input {
    Toggle,
    Slider { min: f32, max: f32, step: f32, unit: &'static str },
    Choice(&'static [&'static str]),
    Text,
    Lines,
    Picture,
    Folder,
    File,
    Code,
    Hidden,
    Apps,
}

pub struct Setting {
    pub key: &'static str,
    pub label: &'static str,
    pub input: Input,
    pub default: &'static str,
    pub advanced: bool,
}

pub struct Def {
    pub kind: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub icon: &'static str,
    pub settings: &'static [Setting],
    pub in_bars: bool,
    pub in_widgets: bool,
    pub size: (f32, f32),
}

const fn toggle(key: &'static str, label: &'static str, on: bool) -> Setting {
    Setting { key, label, input: Input::Toggle, default: if on { "true" } else { "false" }, advanced: false }
}
const fn slider(key: &'static str, label: &'static str, default: &'static str, min: f32, max: f32, step: f32, unit: &'static str) -> Setting {
    Setting { key, label, input: Input::Slider { min, max, step, unit }, default, advanced: false }
}
const fn choice(key: &'static str, label: &'static str, options: &'static [&'static str]) -> Setting {
    Setting { key, label, input: Input::Choice(options), default: options[0], advanced: false }
}
const fn text(key: &'static str, label: &'static str, default: &'static str) -> Setting {
    Setting { key, label, input: Input::Text, default, advanced: false }
}
const fn of(key: &'static str, label: &'static str, input: Input, default: &'static str) -> Setting {
    Setting { key, label, input, default, advanced: false }
}
const fn advanced(mut s: Setting) -> Setting {
    s.advanced = true;
    s
}

const WEIGHTS: Input = Input::Choice(&["Light", "Regular", "SemiBold", "Bold"]);

const fn def(kind: &'static str, name: &'static str, about: &'static str, icon: &'static str, size: (f32, f32), settings: &'static [Setting]) -> Def {
    Def { kind, name, about, icon, settings, in_bars: true, in_widgets: true, size }
}
const fn bar_only(mut d: Def) -> Def {
    d.in_widgets = false;
    d
}
const fn widget_only(mut d: Def) -> Def {
    d.in_bars = false;
    d
}

pub static ALL: &[Def] = &[
    def("clock", "Clock", "Digital, analog or in words, with the date", "\u{E823}", (320.0, 180.0), &[
        choice("face", "Face", &["Digital", "Analog", "Words", "Poster", "Glass", "Flip", "Ring"]),
        toggle("hours24", "24-hour time", true),
        toggle("seconds", "Show seconds", false),
        advanced(toggle("zero", "Zero in front of single hours", false)),
        choice("date", "Date", &["Short", "Long", "Hidden"]),
        advanced(choice("order", "Order", &["Time first", "Date first"])),
        choice("stack", "Arrangement", &["Side by side", "Stacked"]),
        slider("size", "Size", "14", 10.0, 240.0, 1.0, "px"),
        of("weight", "Weight", WEIGHTS, "SemiBold"),
        toggle("depth", "Depth effect", false),
    ]),
    widget_only(def("calendar", "Calendar", "This month at a glance", "\u{E787}", (280.0, 300.0), &[
        choice("start", "Week starts on", &["Monday", "Sunday"]),
        toggle("weeks", "Week numbers", false),
        choice("layout", "Layout", &["Full", "Compact", "Day"]),
        slider("cell", "Day size", "32", 22.0, 56.0, 1.0, "px"),
    ])),
    def("weather", "Weather", "Now and the next five days, for a city you choose", "\u{E753}", (290.0, 230.0), &[
        text("city", "City (auto finds it from your connection)", ""),
        choice("units", "Units", &["Celsius", "Fahrenheit"]),
        choice("layout", "Layout (widgets)", &["Line", "Square", "Hours"]),
        toggle("place", "Show city name", true),
        toggle("forecast", "Next five days (widgets)", false),
        choice("tone", "Icon", &["Accent", "Colour"]),
        slider("size", "Size", "14", 10.0, 72.0, 1.0, "px"),
    ]),
    def("apps", "Apps", "Pinned and running apps", "\u{E71D}", (320.0, 90.0), &[
        of("pinned", "Pinned apps", Input::Apps, ""),
        toggle("running", "Show running apps", true),
        toggle("split", "Line between pinned and other apps", false),
        slider("icon", "Icon size", "26", 16.0, 72.0, 1.0, "px"),
        choice("shape", "Icon shape", &["As they are", "Rounded"]),
        choice("tone", "Icon colour", &["Original", "Grey", "Accent"]),
        slider("magnify", "Magnify on hover", "0", 0.0, 100.0, 5.0, "%"),
        choice("indicator", "Running indicator", &["Dot", "Line", "None", "Small dot", "One for each window"]),
        toggle("calls", "Mark apps that want your attention", true),
        advanced(slider("spacing", "Spacing", "4", 0.0, 24.0, 1.0, "px")),
    ]),
    def("launcher", "Launcher button", "Opens app search", "\u{E721}", (90.0, 90.0), &[
        choice("icon", "Icon", &["Logo", "Grid", "Search", "Home", "Ring", "Tiles", "Colours"]),
        choice("opens", "Opens", &["Launcher", "All apps, full screen"]),
        text("label", "Label", ""),
        slider("size", "Size", "16", 12.0, 72.0, 1.0, "px"),
    ]),
    bar_only(def("title", "Active window", "Name of the window you are using", "\u{E7C4}", (0.0, 0.0), &[
        slider("width", "Maximum width", "320", 80.0, 900.0, 10.0, "px"),
        text("empty", "Text when nothing is open", "Desktop"),
        toggle("icon", "Show the app's icon", false),
        toggle("app", "Show the app's name", false),
        toggle("only", "Leave out the window's own title", false),
    ])),
    def("media", "Now playing", "Track, artwork and controls", "\u{E8D6}", (340.0, 120.0), &[
        choice("layout", "Layout", &["Line", "Card", "Tile", "Player", "Wide"]),
        toggle("art", "Show artwork", true),
        toggle("controls", "Show controls", true),
        slider("width", "Text width", "180", 60.0, 500.0, 10.0, "px"),
        toggle("hide", "Hide when nothing plays", true),
    ]),
    def("visualizer", "Visualizer", "Moves with whatever is playing", "\u{E9D2}", (480.0, 130.0), &[
        choice("style", "Shape", &["Bars", "Mirror", "Line", "Wave", "Blocks", "Dots", "Circle"]),
        slider("bars", "Bars", "24", 8.0, 72.0, 1.0, ""),
        slider("width", "Width", "120", 40.0, 1200.0, 10.0, "px"),
        slider("height", "Height", "22", 10.0, 300.0, 1.0, "px"),
        advanced(slider("gain", "Sensitivity", "50", 10.0, 100.0, 5.0, "%")),
    ]),
    def("volume", "Volume", "Scroll to change, click to mute", "\u{E767}", (130.0, 80.0), &[
        toggle("percent", "Show percentage", false),
        advanced(slider("step", "Scroll step", "4", 1.0, 10.0, 1.0, "%")),
    ]),
    def("monitor", "System monitor", "CPU, graphics, memory, disk or network", "\u{E9D9}", (260.0, 130.0), &[
        choice("metric", "Measure", &["CPU", "GPU", "GPU heat", "Memory", "Disk", "Download", "Upload", "Network"]),
        of("style", "Display", Input::Choice(&["Text", "Bar", "Graph", "Filled graph", "Ring"]), "Graph"),
        toggle("label", "Show label", true),
        slider("width", "Width", "72", 30.0, 480.0, 2.0, "px"),
    ]),
    def("battery", "Battery", "Charge and charging state", "\u{E83F}", (130.0, 80.0), &[
        toggle("percent", "Show percentage", true),
        toggle("hide", "Hide on desktop PCs", true),
    ]),
    def("network", "Network", "Connection state and name", "\u{E701}", (160.0, 80.0), &[
        toggle("name", "Show connection name", false),
    ]),
    def("bluetooth", "Bluetooth", "Opens the Bluetooth settings", "\u{E702}", (80.0, 60.0), &[]),
    def("devices", "Bluetooth batteries", "Charge of your headphones, mouse and controller", "\u{E7F6}", (260.0, 150.0), &[
        slider("size", "Size", "14", 10.0, 40.0, 1.0, "px"),
        toggle("bars", "Bars (widgets)", true),
        toggle("warn", "Tell me when one is nearly empty", true),
    ]),
    widget_only(def("games", "Steam games", "The games you played last, one click away", "\u{E7FC}", (440.0, 210.0), &[
        slider("count", "How many", "4", 1.0, 8.0, 1.0, ""),
        toggle("names", "Show the names", true),
        slider("round", "Corner radius", "10", 0.0, 40.0, 1.0, "px"),
        slider("size", "Text size", "12", 9.0, 20.0, 1.0, "px"),
    ])),
    def("watched", "Camera and microphone", "Lights up while an app uses them", "\u{E722}", (240.0, 100.0), &[
        slider("size", "Size", "14", 10.0, 40.0, 1.0, "px"),
        toggle("names", "Show the app's name", true),
        toggle("hide", "Hide when nothing uses them", true),
    ]),
    bar_only(def("quick", "Quick settings", "Volume, Wi-Fi, Bluetooth and display", "\u{E713}", (0.0, 0.0), &[choice("icon", "Icon", &["Gear", "Sliders"])])),
    bar_only(def("tray", "Windows tray", "Shows the Windows taskbar for a moment", "\u{E70E}", (0.0, 0.0), &[choice("icon", "Icon", &["Arrow", "Circle"])])),
    bar_only(def("tile", "Arrange windows", "Tiles open windows. Right-click puts them back", "\u{E8A9}", (0.0, 0.0), &[])),
    bar_only(def("notifications", "Notifications", "Opens the notification centre", "\u{EA8F}", (0.0, 0.0), &[])),
    def("power", "Power", "Lock, sleep, restart or shut down", "\u{E7E8}", (90.0, 90.0), &[]),
    widget_only(def("photo", "Photo", "A picture from this PC", "\u{E8B9}", (260.0, 180.0), &[
        of("path", "Picture", Input::Picture, ""),
        choice("turns", "Take turns with the pictures next to it", &["Never", "Every 5 minutes", "Every hour", "Every day"]),
        slider("width", "Width", "240", 40.0, 1600.0, 10.0, "px"),
        slider("height", "Height", "160", 40.0, 1200.0, 10.0, "px"),
        slider("round", "Corner radius", "12", 0.0, 400.0, 1.0, "px"),
    ])),
    widget_only(def("note", "Note", "A sticky note on the desktop", "\u{E70B}", (260.0, 180.0), &[
        of("text", "Note", Input::Lines, "Write something"),
        slider("size", "Size", "14", 10.0, 60.0, 1.0, "px"),
    ])),
    def("countdown", "Countdown", "Days until something", "\u{E787}", (240.0, 150.0), &[
        text("title", "What", "New year"),
        text("date", "Date, and a time if you like", "1 January 00:00"),
        slider("size", "Size", "14", 10.0, 160.0, 1.0, "px"),
    ]),
    def("rates", "Exchange rates", "What other money is worth in yours", "\u{E8C7}", (240.0, 150.0), &[
        text("codes", "Currencies", "USD, EUR, GBP, CHF"),
        text("amount", "Amount", "1"),
        text("mine", "Yours (empty for the one Windows uses)", ""),
        slider("size", "Size", "14", 10.0, 60.0, 1.0, "px"),
    ]),
    def("dates", "Your dates", "Birthdays and other days, the next one first", "\u{E787}", (300.0, 200.0), &[
        of("items", "A day and a name per line", Input::Lines, "1 January New year\n14 February Valentine\n31 October Halloween\n25 December Christmas"),
        slider("size", "Size", "14", 10.0, 40.0, 1.0, "px"),
        toggle("day", "Show the date", true),
        toggle("mark", "Mark them in the calendar", true),
    ]),
    def("agenda", "Agenda", "What comes next in your own calendar", "\u{E8BF}", (300.0, 250.0), &[
        text("link", "Calendar link or .ics file", ""),
        text("second", "Another calendar", ""),
        choice("remind", "Remind me", &["5 minutes before", "10 minutes before", "30 minutes before", "When it starts", "Off"]),
        slider("size", "Size", "14", 10.0, 40.0, 1.0, "px"),
        toggle("place", "Show the place", true),
        toggle("mark", "Mark them in the calendar", true),
        toggle("hours24", "24-hour time", true),
    ]),
    def("news", "Headlines", "The latest from the sites you follow", "\u{E8A1}", (340.0, 300.0), &[
        text("link", "Website or feed", ""),
        text("second", "Another one", ""),
        text("third", "And another", ""),
        slider("count", "How many (widgets)", "6", 1.0, 20.0, 1.0, ""),
        slider("size", "Size", "14", 10.0, 40.0, 1.0, "px"),
        slider("width", "Width (bars)", "300", 100.0, 700.0, 10.0, "px"),
        toggle("age", "Show where and when", true),
    ]),
    def("timer", "Focus timer", "Click to start or pause, right-click to reset", "\u{E916}", (220.0, 120.0), &[
        choice("mode", "Kind", &["Timer", "Stopwatch"]),
        slider("minutes", "Minutes", "25", 1.0, 180.0, 1.0, "min"),
        slider("rest", "Break after it (0 for none)", "0", 0.0, 60.0, 1.0, "min"),
        slider("size", "Size", "14", 10.0, 120.0, 1.0, "px"),
    ]),
    def("text", "Text", "Your name, a quote, anything", "\u{E8D2}", (300.0, 100.0), &[
        text("text", "Text", "Luxury"),
        slider("size", "Size", "14", 9.0, 160.0, 1.0, "px"),
        of("weight", "Weight", WEIGHTS, "Regular"),
        choice("color", "Colour", &["Text", "Muted", "Accent"]),
        advanced(slider("tracking", "Letter spacing", "0", 0.0, 20.0, 1.0, "px")),
    ]),
    def("desktops", "Virtual desktops", "One mark for each desktop. Click to switch", "\u{E737}", (200.0, 70.0), &[
        choice("style", "Shape", &["Pills", "Numbers"]),
        slider("size", "Size", "8", 6.0, 40.0, 1.0, "px"),
        toggle("hide", "Hide when there is only one", false),
    ]),
    widget_only(def("todo", "To-do list", "Click a line to tick it off, right-click to remove it", "\u{E73A}", (280.0, 200.0), &[
        of("items", "One thing per line", Input::Lines, "Water the plants\nCall home\nBack up photos"),
        slider("size", "Size", "14", 10.0, 40.0, 1.0, "px"),
        toggle("sink", "Move finished lines down", true),
        toggle("more", "A line to add more", false),
        toggle("fresh", "Start fresh every day", false),
        of("day", "", Input::Hidden, ""),
    ])),
    widget_only(def("habits", "Habits", "Tick off each day and watch the row grow", "\u{E9D5}", (300.0, 190.0), &[
        of("items", "One habit per line", Input::Lines, "Drink water\nRead a page\nGo outside"),
        slider("size", "Size", "14", 10.0, 32.0, 1.0, "px"),
        toggle("streak", "Days in a row", true),
        toggle("letters", "Letters of the week", true),
        of("done", "", Input::Hidden, ""),
    ])),
    def("world", "World clock", "The time somewhere else", "\u{E774}", (200.0, 110.0), &[
        of("city", "City", Input::Choice(PLACES), "New York"),
        toggle("hours24", "24-hour time", true),
        slider("size", "Size", "14", 10.0, 120.0, 1.0, "px"),
    ]),
    widget_only(def("clocks", "World clocks", "Up to three cities, light by day and dark by night", "\u{E909}", (340.0, 164.0), &[
        of("first", "First city", Input::Choice(CITIES), "New York"),
        of("second", "Second city", Input::Choice(CITIES), "London"),
        of("third", "Third city", Input::Choice(CITIES), "Tokyo"),
    ])),
    widget_only(def("sun", "Sunrise and sunset", "When the sun comes up and goes down", "\u{E706}", (180.0, 164.0), &[
        text("city", "City (empty uses the one from your weather)", ""),
        toggle("hours24", "24-hour time", true),
    ])),
    def("rings", "Rings", "Up to four circles that fill, for your PC, your battery or your day", "\u{EA3A}", (340.0, 164.0), &[
        of("first", "First", Input::Choice(crate::board::MEASURES), "CPU"),
        of("second", "Second", Input::Choice(crate::board::MEASURES), "Memory"),
        of("third", "Third", Input::Choice(crate::board::MEASURES), "Disk"),
        of("fourth", "Fourth", Input::Choice(crate::board::MEASURES), "Nothing"),
        toggle("words", "Numbers and names (widgets)", true),
        slider("size", "Size (widgets)", "78", 30.0, 220.0, 1.0, "px"),
    ]),
    widget_only(def("levels", "Sliders", "Drag to set the volume and the brightness", "\u{E9E9}", (340.0, 164.0), &[
        choice("show", "Show", &["Both", "Volume", "Brightness"]),
        slider("size", "Height", "58", 20.0, 120.0, 1.0, "px"),
        slider("gap", "Space between", "12", 2.0, 40.0, 1.0, "px"),
    ])),
    def("search", "Search bar", "Click it to find an app, a file or an answer", "\u{E721}", (340.0, 54.0), &[
        text("text", "Words", "Search"),
        slider("width", "Width (bars)", "180", 90.0, 600.0, 10.0, "px"),
    ]),
    def("progress", "Time gone by", "How much of the day, week, month or year has passed", "\u{E823}", (260.0, 100.0), &[
        choice("span", "Measure", &["Year", "Month", "Week", "Day"]),
        choice("style", "Display", &["Bar", "Ring", "Dots"]),
        slider("width", "Width", "90", 30.0, 480.0, 2.0, "px"),
    ]),
    def("moon", "Moon", "Tonight's moon and the days until it is full", "\u{E708}", (220.0, 220.0), &[
        slider("size", "Size", "20", 14.0, 320.0, 2.0, "px"),
        toggle("name", "Name of the phase", true),
        toggle("next", "Days until full", true),
        toggle("south", "Seen from the southern half", false),
        choice("tone", "Colour", &["Moonlight", "Accent"]),
    ]),
    def("busy", "Busiest apps", "What uses the most of your PC right now", "\u{E9D9}", (280.0, 210.0), &[
        choice("by", "Measure", &["Memory", "Processor"]),
        slider("count", "How many (widgets)", "5", 1.0, 8.0, 1.0, ""),
        toggle("bars", "Bars (widgets)", true),
        slider("size", "Size", "13", 10.0, 30.0, 1.0, "px"),
    ]),
    def("specs", "My PC", "Processor, graphics, memory and more", "\u{E977}", (340.0, 210.0), &[
        toggle("processor", "Processor", true),
        toggle("graphics", "Graphics", true),
        toggle("memory", "Memory", true),
        toggle("display", "Display", true),
        toggle("uptime", "Time since start", true),
        toggle("colors", "Colour dots", true),
        toggle("mark", "Block letter beside it (widgets)", false),
        slider("size", "Size", "13", 10.0, 30.0, 1.0, "px"),
    ]),
    def("user", "You", "Your Windows picture and name", "\u{E77B}", (160.0, 70.0), &[
        text("name", "Name (empty for your Windows name)", ""),
        toggle("picture", "Show your picture", true),
        choice("shape", "Picture shape", &["Rounded", "Circle"]),
        slider("size", "Size", "16", 12.0, 96.0, 1.0, "px"),
    ]),
    def("greeting", "Greeting", "Good morning, by name", "\u{E76E}", (420.0, 90.0), &[
        text("name", "Your name", ""),
        slider("size", "Size", "14", 10.0, 90.0, 1.0, "px"),
        of("weight", "Weight", WEIGHTS, "SemiBold"),
    ]),
    def("language", "Keyboard language", "Shows it and switches to the next one", "\u{E765}", (80.0, 60.0), &[
        choice("letters", "Letters", &["Two", "Three"]),
        slider("size", "Size", "13", 10.0, 48.0, 1.0, "px"),
    ]),
    def("desk", "Show desktop", "Clears the windows away, and brings them back", "\u{E7F4}", (70.0, 60.0), &[
        choice("icon", "Icon", &["Line", "Windows"]),
        slider("size", "Size", "15", 12.0, 48.0, 1.0, "px"),
    ]),
    def("awake", "Stay awake", "Keeps the screen on while it is lit", "\u{E706}", (70.0, 60.0), &[
        slider("size", "Size", "15", 12.0, 48.0, 1.0, "px"),
    ]),
    def("bin", "Recycle bin", "Click to open, right-click to empty", "\u{E74D}", (90.0, 60.0), &[
        choice("icon", "Icon", &["Line", "Windows"]),
        toggle("count", "Show how many things are in it", true),
        slider("size", "Size", "15", 12.0, 72.0, 1.0, "px"),
    ]),
    def("group", "App group", "A few apps behind one icon", "\u{F168}", (90.0, 90.0), &[
        text("name", "Name", ""),
        of("apps", "Apps in it", Input::Apps, ""),
        slider("size", "Size", "26", 16.0, 72.0, 1.0, "px"),
    ]),
    def("folder", "Folder", "Opens into its newest files", "\u{E8B7}", (90.0, 70.0), &[
        choice("place", "Folder", &["Downloads", "Desktop", "Documents", "Pictures", "Another folder"]),
        of("path", "Another folder", Input::Folder, ""),
        choice("icon", "Icon", &["Windows", "Line"]),
        slider("size", "Size", "18", 12.0, 72.0, 1.0, "px"),
    ]),
    def("custom", "Custom", "Shows a text file you or a script writes", "\u{E8A5}", (280.0, 260.0), &[
        of("path", "Text file", Input::File, ""),
        slider("size", "Size", "14", 10.0, 40.0, 1.0, "px"),
    ]),
    def("script", "Code", "Your own widget, written in Lua", "\u{E943}", (300.0, 200.0), &[
        of("path", "Code file", Input::Code, ""),
        of("code", "", Input::Hidden, ""),
        of("pictures", "", Input::Hidden, ""),
    ]),
    def("shortcut", "Shortcut", "Opens a file, folder or website", "\u{E71B}", (140.0, 60.0), &[
        text("target", "Opens (a path or a web address)", ""),
        text("label", "Label", ""),
        choice("icon", "Icon", &["Link", "Folder", "Heart", "Star", "Play", "Game", "Mail", "Code", "None"]),
        slider("size", "Size", "15", 12.0, 48.0, 1.0, "px"),
    ]),
    def("separator", "Separator", "A thin divider", "\u{E738}", (200.0, 40.0), &[
        slider("length", "Length", "18", 4.0, 400.0, 1.0, "px"),
        slider("space", "Space around", "4", 0.0, 40.0, 1.0, "px"),
    ]),
    def("spacer", "Spacer", "Empty space", "\u{E740}", (100.0, 40.0), &[slider("size", "Size", "16", 2.0, 400.0, 1.0, "px")]),
];

const PLACES: &[&str] = match CITIES.split_last() {
    Some((_, rest)) => rest,
    None => CITIES,
};

const CITIES: &[&str] = &[
    "Amsterdam", "Anchorage", "Athens", "Auckland", "Bangkok", "Beijing", "Berlin", "Bogot\u{E1}", "Brisbane", "Buenos Aires", "Cairo", "Cape Town",
    "Chicago", "Copenhagen", "Delhi", "Denver", "Dhaka", "Dubai", "Dublin", "Helsinki", "Hong Kong", "Honolulu", "Istanbul", "Jakarta", "Jerusalem",
    "Karachi", "Kyiv", "Lagos", "Lima", "Lisbon", "London", "Los Angeles", "Madrid", "Manila", "Mexico City", "Montreal", "Moscow", "Nairobi", "New York",
    "Oslo", "Paris", "Perth", "Prague", "Riyadh", "Rome", "Santiago", "S\u{E3}o Paulo", "Seoul", "Shanghai", "Singapore", "Stockholm", "Sydney", "Taipei",
    "Tehran", "Tokyo", "Toronto", "Vancouver", "Vienna", "Warsaw", "Zurich", "UTC", "None",
];

pub fn find(kind: &str) -> Option<&'static Def> {
    ALL.iter().find(|d| d.kind == kind)
}

pub fn default_of(kind: &str, key: &str) -> &'static str {
    find(kind).and_then(|d| d.settings.iter().find(|s| s.key == key)).map_or("", |s| s.default)
}
