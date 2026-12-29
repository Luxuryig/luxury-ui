use crate::win::weather::escape;

const PAGES: &[(&str, &str, &str, &str)] = &[
    ("\u{E702}", "Bluetooth", "bluetooth", "devices headphones earbuds pair"),
    ("\u{E701}", "Wi-Fi", "network-wifi", "wireless internet network"),
    ("\u{E839}", "Network and internet", "network-status", "ethernet connection"),
    ("\u{E705}", "VPN", "network-vpn", "private network"),
    ("\u{E88A}", "Mobile hotspot", "network-mobilehotspot", "share internet tethering"),
    ("\u{E709}", "Airplane mode", "network-airplanemode", "flight"),
    ("\u{E968}", "Proxy", "network-proxy", ""),
    ("\u{E7F4}", "Display", "display", "screen resolution scale monitor hdr refresh rate brightness"),
    ("\u{E708}", "Night light", "nightlight", "blue light warm"),
    ("\u{E950}", "Graphics", "display-advancedgraphics", "gpu"),
    ("\u{E767}", "Sound", "sound", "audio speakers microphone output input volume"),
    ("\u{E995}", "Volume mixer", "apps-volume", "audio app volume"),
    ("\u{EA8F}", "Notification settings", "notifications", "banners do not disturb"),
    ("\u{E708}", "Focus", "quiethours", "do not disturb assist quiet"),
    ("\u{E7E8}", "Power and battery", "powersleep", "sleep energy screen time out"),
    ("\u{E83F}", "Battery saver", "batterysaver", "energy"),
    ("\u{EDA2}", "Storage", "storagesense", "disk space clean up"),
    ("\u{E7C4}", "Multitasking", "multitasking", "snap alt tab desktops"),
    ("\u{E77F}", "Clipboard settings", "clipboard", "history copy"),
    ("\u{E8AF}", "Remote Desktop", "remotedesktop", "rdp"),
    ("\u{E946}", "About this PC", "about", "system specs name version rename"),
    ("\u{E749}", "Printers and scanners", "printers", "print scan"),
    ("\u{E962}", "Mouse", "mousetouchpad", "pointer speed wheel"),
    ("\u{EFA5}", "Touchpad", "devices-touchpad", "gestures scroll"),
    ("\u{E765}", "Typing", "typing", "keyboard autocorrect spelling"),
    ("\u{E714}", "Camera settings", "camera", "webcam"),
    ("\u{E88E}", "USB", "usb", ""),
    ("\u{E8B9}", "Windows background", "personalization-background", "wallpaper desktop picture"),
    ("\u{E790}", "Windows colours", "personalization-colors", "accent dark light mode colors"),
    ("\u{E771}", "Windows themes", "themes", "personalise personalize"),
    ("\u{E72E}", "Lock screen", "lockscreen", "sign in picture"),
    ("\u{E90F}", "Taskbar settings", "taskbar", ""),
    ("\u{E8FC}", "Start menu settings", "personalization-start", ""),
    ("\u{E8D2}", "Fonts", "fonts", "typeface install"),
    ("\u{E71D}", "Installed apps", "appsfeatures", "uninstall remove programs"),
    ("\u{E7B8}", "Default apps", "defaultapps", "browser open with"),
    ("\u{E768}", "Startup apps", "startupapps", "autostart boot"),
    ("\u{E77B}", "Your account", "yourinfo", "user picture profile"),
    ("\u{E8D7}", "Sign-in options", "signinoptions", "pin password hello fingerprint face"),
    ("\u{E716}", "Other users", "otherusers", "family accounts"),
    ("\u{E823}", "Date and time", "dateandtime", "clock time zone"),
    ("\u{F2B7}", "Language and region", "regionlanguage", "keyboard layout input country"),
    ("\u{E7FC}", "Game Mode", "gaming-gamemode", "gaming performance"),
    ("\u{E7FC}", "Game Bar", "gaming-gamebar", "xbox recording"),
    ("\u{E776}", "Accessibility", "easeofaccess", "ease of access"),
    ("\u{E8E9}", "Text size", "easeofaccess-display", "bigger font"),
    ("\u{E7B3}", "Magnifier settings", "easeofaccess-magnifier", "zoom"),
    ("\u{E790}", "Colour filters", "easeofaccess-colorfilter", "color blind"),
    ("\u{E72E}", "Privacy and security", "privacy", "permissions"),
    ("\u{E720}", "Microphone privacy", "privacy-microphone", "permission mic"),
    ("\u{E707}", "Location privacy", "privacy-location", "permission gps"),
    ("\u{EA18}", "Windows Security", "windowsdefender", "virus antivirus firewall defender"),
    ("\u{E895}", "Windows Update", "windowsupdate", "check for updates"),
    ("\u{E777}", "Recovery", "recovery", "reset this pc restore"),
    ("\u{E90F}", "Troubleshoot", "troubleshoot", "fix problems"),
    ("\u{E943}", "For developers", "developers", "developer mode"),
];

pub fn pages(q: &str) -> impl Iterator<Item = (i32, &'static str, &'static str, &'static str)> {
    let q = q.strip_suffix(" settings").unwrap_or(q).to_string();
    let long = q.chars().count() > 1;
    PAGES.iter().filter(move |_| long).filter_map(move |(glyph, name, page, words)| {
        let by_name = super::launcher::score(name, &q).filter(|s| *s > 1100);
        let by_word = || words.split(' ').any(|w| w.starts_with(&q) && q.len() > 2).then_some(1000);
        Some((by_name.or_else(by_word)?, *glyph, *name, *page))
    })
}

const SITES: &[(&[&str], &str, &str)] = &[
    (&["g", "google"], "Google", "https://www.google.com/search?q="),
    (&["yt", "youtube"], "YouTube", "https://www.youtube.com/results?search_query="),
    (&["w", "wiki", "wikipedia"], "Wikipedia", "https://en.wikipedia.org/w/index.php?search="),
    (&["gh", "github"], "GitHub", "https://github.com/search?q="),
    (&["r", "reddit"], "Reddit", "https://www.reddit.com/search/?q="),
    (&["maps", "map"], "Google Maps", "https://www.google.com/maps/search/"),
    (&["tr", "translate"], "Google Translate", "https://translate.google.com/?sl=auto&tl=en&op=translate&text="),
    (&["steam"], "Steam", "https://store.steampowered.com/search/?term="),
    (&["images", "img"], "Google Images", "https://www.google.com/search?udm=2&q="),
];

pub fn site(q: &str) -> Option<(String, String)> {
    let (key, rest) = q.trim().split_once(' ')?;
    let rest = rest.trim();
    let (_, name, url) = SITES.iter().find(|s| s.0.contains(&key.to_lowercase().as_str()) && !rest.is_empty())?;
    Some((format!("Search {name} for \u{201C}{rest}\u{201D}"), format!("{url}{}", escape(rest))))
}

const ENDINGS: [&str; 30] = [
    "com", "org", "net", "io", "dev", "app", "gg", "tv", "me", "co", "ai", "edu", "gov", "info", "xyz", "uk", "de", "fr", "es", "it", "nl", "jp", "us", "ca", "au", "eu", "pl", "se", "br", "in",
];

pub fn address(q: &str) -> Option<String> {
    let q = q.trim();
    if q.contains(char::is_whitespace) || q.contains('@') {
        return None;
    }
    let secure = q.strip_prefix("https://");
    let bare = secure.or_else(|| q.strip_prefix("http://")).unwrap_or(q);
    let host = bare.split(['/', '?', '#']).next()?.split(':').next()?.to_lowercase();
    let (name, end) = host.rsplit_once('.')?;
    let good = !name.is_empty() && name.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '-'));
    let known = bare.len() < q.len() || ENDINGS.contains(&end);
    (good && known && end.len() > 1).then(|| if bare.len() < q.len() { q.to_string() } else { format!("https://{q}") })
}

pub fn timer(q: &str) -> Option<(u32, String)> {
    let q = q.trim().to_lowercase();
    let rest = q.strip_prefix("timer").filter(|r| r.starts_with(' '))?.trim();
    let mut total = 0.0f64;
    let mut words = rest.split_whitespace().peekable();
    let mut found = false;
    while let Some(w) = words.peek().copied() {
        if let Some((m, s)) = w.split_once(':').filter(|_| !found) {
            let (m, s) = (m.parse::<u32>().ok()?, s.parse::<u32>().ok()?);
            if s > 59 {
                return None;
            }
            total = m as f64 * 60.0 + s as f64;
            found = true;
            words.next();
            break;
        }
        let split = w.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(w.len());
        let Ok(n) = w[..split].parse::<f64>() else { break };
        words.next();
        let unit = if split < w.len() { Some(&w[split..]) } else { words.peek().copied().filter(|u| length(u).is_some()) };
        let each = match unit {
            Some(u) => length(u)?,
            None => 60.0,
        };
        if split == w.len() && unit.is_some() {
            words.next();
        }
        total += n * each;
        found = true;
    }
    let name: Vec<&str> = words.skip_while(|w| *w == "for").collect();
    let seconds = total.round();
    (found && (1.0..=86_400.0).contains(&seconds)).then(|| (seconds as u32, name.join(" ")))
}

fn length(unit: &str) -> Option<f64> {
    Some(match unit {
        "s" | "sec" | "secs" | "second" | "seconds" => 1.0,
        "m" | "min" | "mins" | "minute" | "minutes" => 60.0,
        "h" | "hr" | "hrs" | "hour" | "hours" => 3600.0,
        _ => return None,
    })
}

pub fn spell(seconds: u32) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    let parts: Vec<String> = [(h, "h"), (m, "min"), (s, "s")].iter().filter(|p| p.0 > 0).map(|(n, u)| format!("{n} {u}")).collect();
    if parts.is_empty() { "0 s".into() } else { parts.join(" ") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timers_in_plain_words() {
        assert_eq!(timer("timer 10"), Some((600, String::new())));
        assert_eq!(timer("timer 10 min tea"), Some((600, "tea".into())));
        assert_eq!(timer("timer 1h 30m"), Some((5400, String::new())));
        assert_eq!(timer("timer 90s for green tea"), Some((90, "green tea".into())));
        assert_eq!(timer("timer 1:30"), Some((90, String::new())));
        assert_eq!(timer("timer 1.5 hours"), Some((5400, String::new())));
        assert_eq!(timer("Timer 5 Pasta"), Some((300, "pasta".into())));
        assert!(timer("timer").is_none() && timer("timer tea").is_none() && timer("timers 5").is_none() && timer("timer 0").is_none() && timer("timer 90h").is_none());
        assert_eq!(spell(5405), "1 h 30 min 5 s");
    }

    #[test]
    fn addresses_are_told_from_files_and_words() {
        assert_eq!(address("github.com").as_deref(), Some("https://github.com"));
        assert_eq!(address("luxury-ui.com/docs").as_deref(), Some("https://luxury-ui.com/docs"));
        assert_eq!(address("http://localhost.test:80/a").as_deref(), Some("http://localhost.test:80/a"));
        assert!(address("notes.txt").is_none() && address("3.14").is_none() && address("a@b.com").is_none() && address("hello world.com").is_none() && address(".com").is_none());
    }

    #[test]
    fn sites_need_something_to_look_for() {
        let (name, url) = site("yt lofi beats").unwrap();
        assert_eq!(name, "Search YouTube for \u{201C}lofi beats\u{201D}");
        assert_eq!(url, "https://www.youtube.com/results?search_query=lofi%20beats");
        assert!(site("yt").is_none() && site("yt ").is_none() && site("hello there").is_none());
    }

    #[test]
    fn settings_are_found_by_name_and_by_use() {
        let first = |q: &str| pages(q).max_by_key(|p| p.0).map(|p| p.3);
        assert_eq!(first("blu"), Some("bluetooth"));
        assert_eq!(first("bluetooth settings"), Some("bluetooth"));
        assert_eq!(first("resolution"), Some("display"));
        assert_eq!(first("uninstall"), Some("appsfeatures"));
        assert_eq!(first("b"), None);
        assert_eq!(first("qzx"), None);
    }
}
