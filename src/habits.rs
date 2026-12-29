use std::collections::BTreeSet;

const KEPT_DAYS: i32 = 400;

pub fn names(items: &str) -> impl Iterator<Item = &str> {
    items.lines().map(str::trim).filter(|l| !l.is_empty())
}

pub fn days(done: &str, name: &str) -> BTreeSet<i32> {
    done.lines().filter_map(|l| l.split_once('\t')).filter(|(n, _)| *n == name).flat_map(|(_, d)| d.split(' ')).filter_map(|d| d.parse().ok()).collect()
}

pub fn flip(done: &str, name: &str, day: i32, today: i32) -> String {
    let mut mine = days(done, name);
    if !mine.remove(&day) {
        mine.insert(day);
    }
    mine.retain(|d| (today - KEPT_DAYS..=today).contains(d));
    let mut lines: Vec<String> = done.lines().filter(|l| l.split_once('\t').is_some_and(|(n, _)| n != name)).map(String::from).collect();
    if !mine.is_empty() {
        let list: Vec<String> = mine.iter().map(i32::to_string).collect();
        lines.push(format!("{name}\t{}", list.join(" ")));
    }
    let extra = lines.len().saturating_sub(40);
    lines.drain(..extra);
    lines.join("\n")
}

pub fn streak(days: &BTreeSet<i32>, today: i32) -> u32 {
    let from = if days.contains(&today) { today } else { today - 1 };
    (0..).take_while(|n| days.contains(&(from - n))).count() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_flips_and_the_rest_stays() {
        let one = flip("", "Read", 100, 100);
        let two = flip(&one, "Walk", 99, 100);
        assert_eq!(two, "Read\t100\nWalk\t99");
        assert_eq!(flip(&two, "Read", 100, 100), "Walk\t99");
        assert_eq!(flip("Read\t1 900", "Read", 1000, 1000), "Read\t900 1000");
    }

    #[test]
    fn a_streak_waits_for_today() {
        let days = |l: &[i32]| l.iter().copied().collect::<BTreeSet<_>>();
        assert_eq!(streak(&days(&[97, 98, 99]), 100), 3);
        assert_eq!(streak(&days(&[97, 99, 100]), 100), 2);
        assert_eq!(streak(&days(&[97, 98]), 100), 0);
    }
}
