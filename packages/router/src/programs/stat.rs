//! `stat`, from coreutils: when a file last changed, so a page can say how
//! old a downloaded list is.
//!
//! In plain words: every list the router downloads is a file. The file's
//! "last changed" time is the moment the download finished. Subtract it
//! from the router's clock now (`date -u`, [`super::date`]) and you have the
//! list's age: "downloaded 3 hours ago". When the clock or the file cannot
//! be read, the age is not known, never zero.
//!
//! The question is `stat --format=%Y <file>`: one line, the time in seconds
//! since 1970 (Unix time). The answer to `date -u +%Y-%m-%dT%H:%M:%SZ` is
//! turned into the same unit here, with the well-known "days from civil"
//! arithmetic (Howard Hinnant's), so no time crate is needed.
//!
//! Expert terms: mtime (`st_mtime`, stat(2)), Unix time, RFC 3339.

use wick_core::Look;

/// `stat --format=%Y <path>`. Ways declare the allowance with their own
/// download folder (`stat --format=%Y /var/lib/wick-blocklist/*.download`).
pub fn modified(path: &str) -> Look {
    Look::command("stat", &["--format=%Y", path])
}

/// What the board printed for this read, by the look that asks: the
/// simulated machine answers with these (`simulated.rs` gathers every
/// program's through [`super::RECORDINGS`]).
pub const RECORDED: &[super::Recorded] =
    &[super::Recorded { asks: || modified("/var/lib/apt/lists"), said: include_str!("../../fixtures/board/stat-apt-lists.txt") }];

/// Read [`modified`]'s answer: its one number. Anything else is `None`.
pub fn parse_modified(text: &str) -> Option<u64> {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
    let first = lines.next()?;
    if lines.next().is_some() {
        return None;
    }
    first.parse().ok()
}

/// `2026-12-01T00:35:58Z` (exactly that shape, as `date -u` prints it) in
/// seconds since 1970. `None` for anything else.
pub fn seconds_since_1970(utc: &str) -> Option<u64> {
    let text = utc.trim();
    if !super::date::is_utc_time(text) {
        return None;
    }
    let number = |range: std::ops::Range<usize>| text.get(range).and_then(|t| t.parse::<i64>().ok());
    let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
    let (hour, minute, second) = (number(11..13)?, number(14..16)?, number(17..19)?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    let seconds = days_from_civil(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second;
    u64::try_from(seconds).ok()
}

/// Days since 1970-01-01 of a calendar date (proleptic Gregorian).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month_from_march = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * month_from_march + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// How long ago, said the way a person says it: "40 min", "5 h", "3 days".
pub fn age_words(seconds: u64) -> String {
    match seconds {
        0..=119 => format!("{seconds} s"),
        120..=7_199 => format!("{} min", seconds / 60),
        7_200..=172_799 => format!("{} h", seconds / 3600),
        _ => format!("{} days", seconds / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_boards_clock_reads_as_unix_time() {
        // The simulated board's `date -u` answer; journal.rs turns
        // 1796085357 into 2026-12-01T00:35:57Z.
        assert_eq!(seconds_since_1970("2026-12-01T00:35:58Z\n"), Some(1_796_085_358));
        assert_eq!(seconds_since_1970("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(seconds_since_1970("2024-02-29T12:00:00Z"), Some(1_709_208_000), "a leap day");
        assert_eq!(seconds_since_1970("2026-13-01T00:00:00Z"), None);
        assert_eq!(seconds_since_1970("yesterday"), None);
    }

    #[test]
    fn the_last_change_is_one_number_or_nothing() {
        assert_eq!(parse_modified("1796022000\n"), Some(1_796_022_000));
        assert_eq!(parse_modified("# synthetic\n1796022000\n"), Some(1_796_022_000));
        assert_eq!(parse_modified("1\n2\n"), None);
        assert_eq!(parse_modified("stat: cannot stat\n"), None);
    }

    #[test]
    fn ages_read_the_way_a_person_says_them() {
        assert_eq!(age_words(30), "30 s");
        assert_eq!(age_words(2_400), "40 min");
        assert_eq!(age_words(18_000), "5 h");
        assert_eq!(age_words(3 * 86_400), "3 days");
    }
}
