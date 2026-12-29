use crate::lang::{fill, tr};
use super::registry::{self, MACHINE};
use super::{monitor, sensors};
use windows::Win32::System::SystemInformation::GetTickCount64;

pub type Specs = Vec<(&'static str, String)>;

pub fn uptime() -> u64 {
    unsafe { GetTickCount64() / 60_000 }
}

pub fn spell(minutes: u64) -> String {
    match (minutes / 1440, minutes / 60 % 24, minutes % 60) {
        (0, 0, m) => format!("{m} {}", tr("min")),
        (0, h, m) => format!("{h} {} {m} {}", tr("h"), tr("min")),
        (d, h, _) => format!("{d} {} {h} {}", tr("d"), tr("h")),
    }
}

pub fn read() -> Specs {
    let mut out = Vec::new();
    if let Some(cpu) = registry::get_str(MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString") {
        let clean = cpu.replace("(R)", "").replace("(TM)", "").replace("CPU", "");
        let clean = clean.split('@').next().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
        out.push(("Processor", clean));
    }
    let class = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    let gpus = (0..6).filter_map(|i| registry::get_str(MACHINE, &format!(r"{class}\{i:04}"), "DriverDesc"));
    let gpu = gpus.filter(|g| !g.contains("Virtual") && !g.contains("Basic")).max_by_key(|g| g.contains("RTX") || g.contains("GTX") || g.contains("Radeon RX") || g.contains("Arc"));
    if let Some(g) = gpu {
        out.push(("Graphics", g));
    }
    out.push(("Memory", format!("{:.0} GB", sensors::memory().total.ceil())));
    let screens: Vec<String> = monitor::all().iter().map(|m| format!("{} \u{D7} {}", m.size().0, m.size().1)).collect();
    if let Some(first) = screens.first() {
        out.push(("Display", if screens.len() > 1 { format!("{first}, {}", fill("{} screens", &[&screens.len().to_string()])) } else { first.clone() }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::spell;

    #[test]
    fn spells_time() {
        assert_eq!(spell(7), "7 min");
        assert_eq!(spell(134), "2 h 14 min");
        assert_eq!(spell(3 * 1440 + 65), "3 d 1 h");
    }
}
