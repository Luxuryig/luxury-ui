use crate::lang::fill;
use crate::model::Module;
use crate::win::{clock, web};
use windows::Win32::Globalization::{MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar};

const LARGEST: usize = 6 << 20;
const MOST: usize = 20;
const LONGEST: usize = 220;
const RAW: usize = 4000;
const DAY: i64 = 86_400;

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub title: String,
    pub link: String,
    pub at: i64,
}

impl Item {
    pub fn age(&self, now: i64) -> String {
        match (now - self.at) / 60 {
            _ if self.at == 0 => String::new(),
            m @ ..60 => fill("{} min ago", &[&m.max(1).to_string()]),
            m @ 60..1440 => fill("{} h ago", &[&(m / 60).to_string()]),
            _ => clock::date(&clock::system(self.at.div_euclid(86_400) as i32), "d MMM"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Paper {
    pub name: String,
    pub items: Vec<Item>,
    pub known: bool,
    pub lost: u8,
}

impl Paper {
    pub fn ranked(&self, now: i64) -> impl Iterator<Item = (i64, &str, &Item)> {
        self.items.iter().enumerate().map(move |(n, i)| (if i.at == 0 { now - (n as i64 + 1) * 3 * 3600 } else { i.at }, self.name.as_str(), i))
    }
}

pub fn links(m: &Module) -> Vec<String> {
    ["link", "second", "third"].iter().map(|k| m.str(k).trim()).filter(|l| !l.is_empty()).map(String::from).collect()
}

fn address(link: &str) -> Option<(String, String)> {
    let bare = link.trim().split_once("://").map_or(link.trim(), |(_, rest)| rest);
    crate::agenda::address(&format!("https://{bare}"))
}

pub fn fetch(link: &str) -> Option<Paper> {
    let (host, path) = address(link)?;
    let (data, from) = web::get_from(&host, &path, LARGEST).ok()?;
    let page = decode(&data);
    if let Some(p) = read(&page) {
        return Some(p);
    }
    let (host, path) = address(&from).unwrap_or((host, path));
    let (host, path) = address(&feed_of(&page, &host, &path)?)?;
    read(&decode(&web::get(&host, &path, LARGEST).ok()?))
}

fn decode(data: &[u8]) -> String {
    let head = String::from_utf8_lossy(&data[..data.len().min(200)]).to_lowercase();
    let named = head.split_once("encoding=").and_then(|(_, r)| r.get(1..)).and_then(|r| r.split(['"', '\'']).next()).unwrap_or("utf-8");
    let page = match named {
        "iso-8859-1" | "us-ascii" => 1252,
        "koi8-r" => 20_866,
        n => match n.strip_prefix("windows-").or_else(|| n.strip_prefix("cp")).and_then(|n| n.parse().ok()) {
            Some(p @ 1250..=1258) => p,
            _ => n.strip_prefix("iso-8859-").and_then(|n| n.parse::<u32>().ok()).filter(|n| (2..=15).contains(n)).map_or(0, |n| 28_590 + n),
        },
    };
    if page == 0 || data.is_empty() {
        return String::from_utf8_lossy(data).into_owned();
    }
    unsafe {
        let mut wide = vec![0u16; data.len()];
        let n = MultiByteToWideChar(page, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), data, Some(&mut wide));
        if n > 0 { String::from_utf16_lossy(&wide[..n as usize]) } else { String::from_utf8_lossy(data).into_owned() }
    }
}

fn opens(rest: &str, name: &str) -> bool {
    rest.get(..name.len()).is_some_and(|r| r.eq_ignore_ascii_case(name)) && rest[name.len()..].starts_with(|c: char| c == '>' || c == '/' || c.is_ascii_whitespace())
}

fn tags<'a>(text: &'a str, name: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
    text.match_indices('<').filter(move |(at, _)| opens(&text[at + 1..], name)).map_while(move |(at, _)| {
        let inside = &text[at + 1 + name.len()..];
        let end = inside.find('>')?;
        Some((inside[..end].trim_end_matches('/'), if inside[..end].ends_with('/') { "" } else { &inside[end + 1..] }))
    })
}

fn body<'a>(text: &'a str, name: &'a str) -> Option<&'a str> {
    let (_, rest) = tags(text, name).next()?;
    let end = rest.match_indices("</").find(|(at, _)| opens(&rest[at + 2..], name))?.0;
    Some(&rest[..end])
}

fn value<'a>(inside: &'a str, name: &str) -> Option<&'a str> {
    let at = inside.match_indices(name).find(|(at, _)| inside[..*at].ends_with(|c: char| c.is_ascii_whitespace()) && inside[at + name.len()..].trim_start().starts_with('='))?.0;
    let rest = inside[at + name.len()..].trim_start()[1..].trim_start();
    let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    rest[1..].split(quote).next()
}

fn entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let near = rest.bytes().take(9).position(|b| b == b';').map(|n| (&rest[..n], &rest[n + 1..]));
        let Some((name, after)) = near.filter(|(n, _)| n.len() > 1 && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'#')) else {
            out.push('&');
            continue;
        };
        let code = name.strip_prefix('#').and_then(|n| n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok()));
        let sign = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            "ndash" => Some('\u{2013}'),
            "mdash" => Some('\u{2014}'),
            "hellip" => Some('\u{2026}'),
            "lsquo" => Some('\u{2018}'),
            "rsquo" => Some('\u{2019}'),
            "ldquo" => Some('\u{201C}'),
            "rdquo" => Some('\u{201D}'),
            _ => code.and_then(char::from_u32),
        };
        match sign {
            Some(c) => out.push(c),
            None => {
                out.push('&');
                continue;
            }
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

fn untagged(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let tag = rest[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/');
        match rest.find('>').filter(|_| tag) {
            Some(end) => rest = &rest[end + 1..],
            None => {
                out.push('<');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn clean(s: &str) -> String {
    let s = &s[..s.floor_char_boundary(RAW)];
    let bare = s.replace("<![CDATA[", "").replace("]]>", "");
    let plain = entities(&untagged(&entities(&bare)));
    let words: Vec<&str> = plain.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty()).collect();
    words.join(" ").chars().filter(|c| !matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')).take(LONGEST).collect()
}

fn moment(s: &str) -> Option<i64> {
    let s = s.trim();
    let shift = |z: &str| -> Option<i64> {
        let digits: String = z.chars().filter(char::is_ascii_digit).collect();
        let sign = if z.starts_with('-') { -1 } else { 1 };
        match z {
            _ if z.starts_with(['+', '-']) && digits.len() == 4 => Some(sign * (digits[..2].parse::<i64>().ok()? * 60 + digits[2..].parse::<i64>().ok()?)),
            "EDT" => Some(-240),
            "CST" | "MDT" => Some(-360),
            "EST" | "CDT" => Some(-300),
            "MST" | "PDT" => Some(-420),
            "PST" => Some(-480),
            "BST" | "CET" | "WEST" => Some(60),
            "CEST" | "EET" => Some(120),
            "EEST" | "MSK" => Some(180),
            "JST" | "KST" => Some(540),
            "AEST" => Some(600),
            "AEDT" => Some(660),
            _ => Some(0),
        }
    };
    let clock_of = |t: &str| -> Option<i64> {
        let mut n = t.split(':').map(|p| p.split('.').next().unwrap_or("").parse::<i64>().ok());
        let (h, m, s) = (n.next()??, n.next()??, n.next().flatten().unwrap_or(0));
        ((0..24).contains(&h) && (0..60).contains(&m) && (0..=60).contains(&s)).then_some(h * 3600 + m * 60 + s)
    };
    let day = |y: i32, m: i32, d: i32| ((1970..2200).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d)).then(|| clock::days(y, m, d) as i64 * 86_400);
    if s.as_bytes().first()?.is_ascii_digit() && s.as_bytes().get(4) == Some(&b'-') {
        let (date, time) = s.split_once(['T', ' ']).unwrap_or((s, "00:00"));
        let mut n = date.split('-').map(|p| p.parse::<i32>().ok());
        let on = day(n.next()??, n.next()??, n.next()??)?;
        let cut = time.find(['Z', '+', '-', ' ']).unwrap_or(time.len());
        return Some(on + clock_of(&time[..cut])? - shift(time[cut..].trim())? * 60);
    }
    let rest = s.split_once(',').map_or(s, |(_, r)| r);
    let mut words = rest.split_whitespace();
    let d = words.next()?.parse().ok()?;
    let name = words.next()?.to_lowercase();
    let m = crate::dates::MONTHS.iter().position(|m| name.len() >= 3 && m.starts_with(&name)).map(|m| m as i32 + 1)?;
    let y = words.next()?.parse::<i32>().ok().map(|y| if y < 100 { y + 2000 } else { y })?;
    Some(day(y, m, d)? + clock_of(words.next().unwrap_or("00:00"))? - shift(words.next().unwrap_or(""))? * 60)
}

fn web_link(s: &str) -> Option<String> {
    let s = entities(s.trim().trim_start_matches("<![CDATA[").trim_end_matches("]]>").trim());
    let good = ["https://", "http://"].iter().any(|k| s.get(..k.len()).is_some_and(|h| h.eq_ignore_ascii_case(k)));
    (good && s.len() < 1500 && s.chars().all(|c| !c.is_whitespace() && !c.is_control() && !matches!(c, '"' | '\\' | '<' | '>'))).then_some(s)
}

fn short(name: &str) -> String {
    let first = [" - ", " | ", " \u{2013} ", " \u{2014} ", ": "].iter().filter_map(|c| name.split_once(c)).map(|p| p.0.trim()).filter(|p| p.chars().count() > 2).min_by_key(|p| p.len());
    first.filter(|_| name.chars().count() > 24).unwrap_or(name).chars().take(40).collect()
}

pub fn read(text: &str) -> Option<Paper> {
    read_at(text, clock::unix() as i64)
}

fn read_at(text: &str, now: i64) -> Option<Paper> {
    let head = text.trim_start_matches('\u{FEFF}');
    if !["rss", "feed", "rdf:RDF"].iter().any(|t| tags(head.get(..4000).unwrap_or(head), t).next().is_some()) {
        return None;
    }
    let kind = if tags(text, "item").next().is_some() { "item" } else { "entry" };
    let first = text.match_indices('<').find(|(at, _)| opens(&text[at + 1..], kind)).map_or(text.len(), |f| f.0);
    let name = body(&text[..first], "title").map(|n| short(&clean(n))).unwrap_or_default();
    let mut items: Vec<Item> = Vec::new();
    let mut rest = &text[first..];
    while let Some(piece) = body(rest, kind) {
        let at = piece.as_ptr() as usize - rest.as_ptr() as usize + piece.len();
        rest = &rest[at..];
        let title = body(piece, "title").map(clean).unwrap_or_default();
        let marked = tags(piece, "link").find(|(a, _)| value(a, "rel").is_none_or(|r| r == "alternate")).and_then(|(a, _)| value(a, "href"));
        let link = marked.or_else(|| body(piece, "link")).and_then(web_link).or_else(|| body(piece, "guid").and_then(web_link)).unwrap_or_default();
        let at = ["pubDate", "published", "updated", "dc:date"].iter().find_map(|t| body(piece, t).and_then(moment)).filter(|at| *at < now + DAY).map_or(0, |at| at.min(now));
        if !title.is_empty() && items.iter().all(|i| i.title != title) {
            items.push(Item { title, link, at });
        }
        if items.len() == 60 {
            break;
        }
    }
    items.sort_by_key(|i| std::cmp::Reverse(i.at));
    items.truncate(MOST);
    items.shrink_to_fit();
    Some(Paper { name, items, known: true, lost: 0 })
}

fn feed_of(page: &str, host: &str, path: &str) -> Option<String> {
    let found = tags(page, "link").find(|(a, _)| value(a, "type").is_some_and(|t| matches!(t, "application/rss+xml" | "application/atom+xml")))?;
    let to = entities(value(found.0, "href")?.trim());
    let folder = path.split(['?', '#']).next().and_then(|p| p.rsplit_once('/')).map_or("", |p| p.0);
    Some(match to.as_str() {
        t if ["https://", "http://"].iter().any(|k| t.get(..k.len()).is_some_and(|h| h.eq_ignore_ascii_case(k))) => to,
        t if t.starts_with("//") => t[2..].to_string(),
        t if t.starts_with('/') => format!("{host}{t}"),
        t => format!("{host}{folder}/{t}"),
    })
}

pub fn sample() -> Paper {
    let now = clock::unix() as i64;
    let one = |minutes: i64, title: &str| Item { title: title.into(), link: "https://example.com/".into(), at: now - minutes * 60 };
    let items = vec![
        one(12, "Night trains return to three more cities this spring"),
        one(48, "A small telescope finds a comet nobody was looking for"),
        one(130, "The town that planted a tree for every new neighbour"),
        one(250, "Why old keyboards are suddenly worth something again"),
        one(400, "Researchers record whales singing under the ice"),
        one(700, "A library opens its attic and finds a lost map"),
    ];
    Paper { name: "Morning Post".into(), items, known: true, lost: 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rss_is_read() {
        let text = "<?xml version=\"1.0\"?><rss version=\"2.0\"><channel><title>Sam &amp; Co</title><link>https://a.example/</link><items/>\
            <item><title><![CDATA[One &#8217;s <b>bold</b> day]]></title><link>https://a.example/1?x=1&amp;y=2</link><pubDate>Wed, 30 Dec 2026 01:00:00 +0100</pubDate><media:title>no</media:title></item>\
            <item><title>5 &lt; 6 &amp;amp; more</title><guid>https://a.example/2</guid><pubDate>30 Dec 2026 02:00 GMT</pubDate></item>\
            <item><title>Odd link</title><link>javascript:alert(1)</link></item></channel></rss>";
        let p = read_at(text, i64::MAX / 2).unwrap();
        assert_eq!(p.name, "Sam & Co");
        let titles: Vec<&str> = p.items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(titles, ["5 < 6 & more", "One \u{2019}s bold day", "Odd link"]);
        assert_eq!(p.items[1].link, "https://a.example/1?x=1&y=2");
        assert_eq!((p.items[0].link.as_str(), p.items[2].link.as_str()), ("https://a.example/2", ""));
        assert_eq!(p.items[0].at - p.items[1].at, 7200);
    }

    #[test]
    fn broken_feeds_are_quick() {
        let now = std::time::Instant::now();
        for bad in ["&".repeat(2 << 20), "<a".repeat(1 << 20), "<link ".repeat(400_000), "<item ".repeat(400_000)] {
            read(&format!("<rss><item><title>x{bad}</title></item></rss>"));
            read(&format!("<rss>{bad}"));
        }
        assert!(now.elapsed().as_secs() < 5, "{:?}", now.elapsed());
    }

    #[test]
    fn the_future_waits() {
        let item = |t: &str, d: &str| format!("<item><title>{t}</title><pubDate>{d}</pubDate></item>");
        let p = read(&format!("<rss>{}{}{}</rss>", item("Ball", "1 Jan 2199 10:00 GMT"), item("Old", "1 Jan 2020 10:00 GMT"), item("None", ""))).unwrap();
        assert_eq!(p.items.iter().map(|i| (i.title.as_str(), i.at > 0)).collect::<Vec<_>>(), [("Old", true), ("Ball", false), ("None", false)]);
        let now = clock::unix() as i64;
        assert!(p.ranked(now).all(|r| r.0 < now));
    }

    #[test]
    fn long_names_are_cut_at_a_sign() {
        assert_eq!(short("a.example - the first address for news"), "a.example");
        assert_eq!(short("Tom - Jerry"), "Tom - Jerry");
    }

    #[test]
    fn atom_is_read() {
        let text = "<feed xmlns=\"http://www.w3.org/2005/Atom\"><title type='text'>Notes</title><entry><title>First</title><link rel=\"self\" href=\"https://b.example/x.atom\"/><link rel='alternate' href='https://b.example/first'/><updated>2026-12-30T10:20:30.5+02:00</updated></entry></feed>";
        let p = read_at(text, i64::MAX / 2).unwrap();
        assert_eq!((p.name.as_str(), p.items[0].link.as_str()), ("Notes", "https://b.example/first"));
        assert_eq!(p.items[0].at, clock::days(2026, 12, 30) as i64 * 86_400 + 8 * 3600 + 20 * 60 + 30);
    }

    #[test]
    fn a_page_leads_to_its_feed() {
        let page = "<html><head><link rel=\"stylesheet\" href=\"/a.css\"><link rel=\"alternate\" type=\"application/rss+xml\" title=\"News\" href=\"/feed.xml\"></head></html>";
        assert_eq!(read(page), None);
        assert_eq!(feed_of(page, "c.example", "/").as_deref(), Some("c.example/feed.xml"));
        let near = |to: &str| feed_of(&format!("<link type='application/rss+xml' href='{to}'>"), "c.example", "/blog/index.html?a=/b").unwrap();
        assert_eq!(near("feed.xml"), "c.example/blog/feed.xml");
        assert_eq!(near("/feed?u=https://x.example"), "c.example/feed?u=https://x.example");
        assert_eq!((near("//d.example/f"), near("HTTPS://d.example/f")), ("d.example/f".into(), "HTTPS://d.example/f".into()));
        assert_eq!(address("c.example/news"), Some(("c.example".into(), "/news".into())));
        assert_eq!(address("http://c.example"), Some(("c.example".into(), "/".into())));
        assert_eq!(address("just words"), None);
    }

    #[test]
    fn broken_feeds_do_no_harm() {
        for text in ["", "<", "<rss>", "<rss><item>", "<rss><item><title>a", "<feed><entry><link href=></entry>", "<rss><item><title>&#99999999;&;&\u{E9};</title></item></rss>", "<rss \u{E9}><item \u{E9}"] {
            let _ = read(text);
            let _ = feed_of(text, "x", "/");
        }
        for date in ["", "x", "2026-", "2026-13-40T99:99", "30", "30 Dec", "\u{E9}2026-12-30", "2026-12-30T10:20:30+0\u{E9}"] {
            let _ = moment(date);
        }
        let old = b"<?xml version=\"1.0\" encoding=\"windows-1251\"?><rss><channel><title>\xCC\xE8\xF0</title></channel></rss>";
        assert_eq!(read(&decode(old)).unwrap().name, "\u{41C}\u{438}\u{440}");
    }

    #[test]
    #[ignore]
    fn real_feeds() {
        for e in std::fs::read_dir(std::env::var("FEEDS").unwrap()).unwrap().flatten() {
            let text = decode(&std::fs::read(e.path()).unwrap());
            match read(&text) {
                Some(p) => println!("{:?}: {} / {} / {:?}", e.file_name(), p.name, p.items.len(), p.items.first().zip(p.items.last())),
                None => println!("{:?}: leads to {:?}", e.file_name(), feed_of(&text, "host.example", "/")),
            }
        }
    }
}
