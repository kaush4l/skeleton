//! `date`, from coreutils: the router's clock, as text.
//!
//! In plain words: wickd asks the machine what time it is, instead of
//! trusting its own process, so the simulated board shows the time of its
//! recordings and the real board shows its own. Two questions, each with a
//! fixed format, so the answer is one short line:
//!
//! - `date -u +%Y-%m-%dT%H:%M:%SZ`: the time in UTC (`2026-12-01T00:35:58Z`,
//!   RFC 3339), written into each backup;
//! - `date "+%u %H:%M"`: the local weekday (ISO 8601: 1 = Monday ... 7 =
//!   Sunday) and time (`2 00:35`), which the schedules follow;
//! - `date +%z`: how far the router's clock is from UTC right now
//!   (`+0530`, `-0500`), which access rules need to put a window on the
//!   right days (the kernel judges the day in UTC).
//!
//! Whether the clock can be trusted at all (the board has no battery clock)
//! is `timedatectl`'s answer (`programs/timedatectl.rs`), not this one.

use wick_core::{Allow, Look};

use crate::clock::{TimeOfDay, UtcOffset};

pub const READ_UTC_NOW: Allow = Allow::Program { program: "date", args: &["-u", "+%Y-%m-%dT%H:%M:%SZ"] };
pub const READ_LOCAL_TIME: Allow = Allow::Program { program: "date", args: &["+%u %H:%M"] };
pub const READ_UTC_OFFSET: Allow = Allow::Program { program: "date", args: &["+%z"] };

/// `date +%z`
pub fn utc_offset() -> Look {
    Look::command("date", &["+%z"])
}

/// Read [`utc_offset`]'s answer: its one line, `+0530`. Anything else is
/// `None`.
pub fn parse_utc_offset(text: &str) -> Option<UtcOffset> {
    UtcOffset::parse(text.trim())
}

/// `date -u +%Y-%m-%dT%H:%M:%SZ`
pub fn utc_now() -> Look {
    Look::command("date", &["-u", "+%Y-%m-%dT%H:%M:%SZ"])
}

/// `date "+%u %H:%M"`
pub fn local_time() -> Look {
    Look::command("date", &["+%u %H:%M"])
}

/// What the board printed for this read, by the look that asks: the
/// simulated machine answers with these (`simulated.rs` gathers every
/// program's through [`super::RECORDINGS`]).
pub const RECORDED: &[super::Recorded] =
    &[super::Recorded { asks: local_time, said: include_str!("../../fixtures/board/date-weekday-time.txt") }];

/// Is this exactly `YYYY-MM-DDTHH:MM:SSZ`, nothing before or after?
pub fn is_utc_time(text: &str) -> bool {
    let bytes = text.as_bytes();
    let digit = |i: usize| bytes.get(i).is_some_and(u8::is_ascii_digit);
    bytes.len() == 20
        && [0, 1, 2, 3, 5, 6, 8, 9, 11, 12, 14, 15, 17, 18].iter().all(|&i| digit(i))
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[10] == b'T'
        && bytes[13] == b':'
        && bytes[16] == b':'
        && bytes[19] == b'Z'
}

/// Read [`utc_now`]'s answer: its one line, when it has the right shape.
pub fn parse_utc_now(text: &str) -> Option<String> {
    Some(text.trim()).filter(|t| is_utc_time(t)).map(str::to_string)
}

/// Read [`local_time`]'s answer: `2 00:35` -> `(2, 35)`, the weekday and
/// the minute of the day. The last line that is not a `#` comment counts;
/// anything else is `None`.
pub fn parse_local_time(text: &str) -> Option<(u8, u16)> {
    let line = text.lines().map(str::trim).rfind(|l| !l.is_empty() && !l.starts_with('#'))?;
    let (day, time) = line.split_once(' ')?;
    let day: u8 = day.parse().ok().filter(|d| (1..=7).contains(d) && day.len() == 1)?;
    let time = TimeOfDay::parse(time).ok()?;
    Some((day, time.minute()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;

    #[test]
    fn the_local_weekday_and_time_are_read_from_the_recording() {
        assert_eq!(parse_local_time(&fixture("date-weekday-time.txt")), Some((2, 35)));
        for odd in ["8 00:35", "2 24:00", "2 0:35", "22 00:35", "x"] {
            assert_eq!(parse_local_time(odd), None, "{odd}");
        }
    }

    #[test]
    fn the_offset_from_utc_is_one_line() {
        assert_eq!(parse_utc_offset("+0530\n").map(UtcOffset::minutes), Some(330));
        assert_eq!(parse_utc_offset("-0500\n").map(UtcOffset::minutes), Some(-300));
        assert_eq!(parse_utc_offset("EST\n"), None);
    }

    #[test]
    fn a_utc_time_has_exactly_one_shape() {
        assert_eq!(parse_utc_now("2026-12-01T00:35:58Z\n").as_deref(), Some("2026-12-01T00:35:58Z"));
        assert!(!is_utc_time("2026-12-01 00:35:58") && !is_utc_time("2026-12-01T00:35:58Z\n") && !is_utc_time("x"));
    }
}
