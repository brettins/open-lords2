//! C410: when a save was made, in this machine's own time zone.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

fn unix(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

pub fn saved(path: &Path) -> i64 {
    std::fs::metadata(path).and_then(|m| m.modified()).map_or(0, unix)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    pub year: i32,
    pub month: usize,
    pub day: i32,
    pub hour: i32,
    pub minute: i32,
}

/// C's `struct tm`: nine `int`s on every target, then up to two words of zone.
#[repr(C)]
#[derive(Default)]
struct Tm {
    fields: [i32; 9],
    zone: [u64; 4],
}

extern "C" {
    #[cfg(not(windows))]
    fn localtime_r(t: *const i64, out: *mut Tm) -> *mut Tm;
    #[cfg(windows)]
    fn _localtime64_s(out: *mut Tm, t: *const i64) -> i32;
}

pub fn local(secs: i64) -> Stamp {
    let mut tm = Tm::default();
    // SAFETY: both write one `struct tm`, which `Tm` is at least as large as.
    unsafe {
        #[cfg(not(windows))]
        localtime_r(&secs, &mut tm);
        #[cfg(windows)]
        _localtime64_s(&mut tm, &secs);
    }
    let [_, minute, hour, day, month, year, ..] = tm.fields;
    Stamp { year: year + 1900, month: month.clamp(0, 11) as usize, day, hour, minute }
}

const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December",
];

/// "Today 21:40", "Yesterday 23:05", "3 December", and the year once it is another one.
pub fn text(saved: i64, now: i64) -> String {
    said(local(saved), local(now), local(now - 86_400))
}

fn said(at: Stamp, now: Stamp, yesterday: Stamp) -> String {
    let day = |s: Stamp| (s.year, s.month, s.day);
    let clock = format!("{:02}:{:02}", at.hour, at.minute);
    if day(at) == day(now) {
        format!("Today {clock}")
    } else if day(at) == day(yesterday) {
        format!("Yesterday {clock}")
    } else if at.year == now.year {
        format!("{} {}", at.day, MONTHS[at.month])
    } else {
        format!("{} {} {}", at.day, MONTHS[at.month], at.year)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ablation: drop the `yesterday` or the `at.year == now.year` arm.
    #[test]
    fn a_time_reads_as_a_day_then_a_date_then_a_year() {
        let at = |year, month, day| Stamp { year, month, day, hour: 9, minute: 5 };
        let (now, before) = (at(2027, 0, 1), at(2026, 11, 31));
        assert_eq!(said(now, now, before), "Today 09:05");
        assert_eq!(said(before, now, before), "Yesterday 09:05");
        assert_eq!(said(at(2027, 4, 3), now, before), "3 May");
        assert_eq!(said(at(2026, 11, 30), now, before), "30 December 2026");
    }

    /// `Tm`'s field order. Ablation: swap `month` and `year` in `local`.
    #[test]
    fn the_clock_library_answers_in_range() {
        let s = local(1_768_503_600);
        assert_eq!((s.year, s.month), (2026, 0));
        assert!((14..=16).contains(&s.day) && s.minute < 60, "{s:?}");
    }
}
