//! Clock words every timed job shares: a time of day, and which days of
//! the week.
//!
//! In plain words: "no internet for the tablet on school nights from 21:00
//! to 07:00" (access rules) and "Wi-Fi off every night from 23:00"
//! (schedules) are both made of the same two words: some days of the week,
//! and a time on the clock. Both jobs read them here, with one spelling, so
//! a line written for one job means the same in the other.
//!
//! Expert terms: a local wall-clock time `HH:MM` (24-hour, minutes since
//! midnight); days of the week numbered as ISO 8601 does (1 = Monday ...
//! 7 = Sunday, which is what `date +%u` prints). Each job turns them into
//! its program's words itself: nftables' `meta day` names, systemd's
//! `OnCalendar=` days.
//!
//! **One window, two clocks.** A window is written on the router's clock
//! ("Sunday 21:00 to Monday 07:00 in New York"). Something that judges the
//! day on one clock and the time on another (the kernel's nftables time
//! matches: the day on the kernel's own clock, usually UTC, the time in
//! UTC) needs the window cut where a day ends on either clock: see
//! [`week_spans`]. The offset between the clocks is a [`UtcOffset`]
//! (`date +%z`: `+0530`).
//!
//! Nothing here reads or changes the machine.

use std::fmt;

use serde::{Deserialize, Serialize};
use wick_core::plan::{shown, ECHO_MOST};

/// Minutes in a day: times are minutes since midnight, 0 to 1439.
pub const MINUTES_PER_DAY: u16 = 24 * 60;

/// Days in a week.
pub const DAYS_PER_WEEK: u16 = 7;

/// How much of a bad time is shown back: a time is five characters.
const TIME_ECHO_MOST: usize = 20;

/// The days' short names, Monday first (`date +%u` counts 1 = Monday).
const SHORT: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
/// The days' full names, Monday first (also nftables' spelling).
pub const DAY_WORDS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
/// systemd's spelling of the same days (`systemd.time(7)`).
const SYSTEMD: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// A local time of day, `HH:MM` (24-hour), as minutes since midnight.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct TimeOfDay(u16);

impl TimeOfDay {
    pub const MIDNIGHT: TimeOfDay = TimeOfDay(0);

    /// Exactly two digits, a colon, two digits: `07:00`, `23:59`.
    pub fn parse(text: &str) -> Result<TimeOfDay, String> {
        let shown = shown(text, TIME_ECHO_MOST);
        let wrong = || format!("\"{shown}\" is not a time like 07:00 or 23:30 (24-hour, two digits each).");
        let (hours, minutes) = text.split_once(':').ok_or_else(wrong)?;
        let two_digits = |part: &str| part.len() == 2 && part.chars().all(|c| c.is_ascii_digit());
        if !two_digits(hours) || !two_digits(minutes) {
            return Err(wrong());
        }
        let (hours, minutes): (u16, u16) = (hours.parse().map_err(|_| wrong())?, minutes.parse().map_err(|_| wrong())?);
        if hours > 23 || minutes > 59 {
            return Err(wrong());
        }
        Ok(TimeOfDay(hours * 60 + minutes))
    }

    /// From minutes since midnight; `None` past 23:59.
    pub fn from_minute(minute: u16) -> Option<TimeOfDay> {
        (minute < MINUTES_PER_DAY).then_some(TimeOfDay(minute))
    }

    /// Minutes since midnight.
    pub fn minute(self) -> u16 {
        self.0
    }
}

impl fmt::Display for TimeOfDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.0 / 60, self.0 % 60)
    }
}

impl TryFrom<String> for TimeOfDay {
    type Error = String;
    fn try_from(text: String) -> Result<TimeOfDay, String> {
        TimeOfDay::parse(&text)
    }
}

impl From<TimeOfDay> for String {
    fn from(time: TimeOfDay) -> String {
        time.to_string()
    }
}

/// Some days of the week, one bit each, Monday first (bit 0 = Monday,
/// bit 6 = Sunday). Never empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Days(u8);

impl Days {
    pub const ALL: Days = Days(0b111_1111);
    pub const WEEKDAYS: Days = Days(0b001_1111);
    pub const WEEKENDS: Days = Days(0b110_0000);

    /// `daily`, `weekdays`, `weekends`, or days and ranges separated by
    /// commas: `mon,wed,fri`, `mon-fri`, `sun-thu`, `fri-mon` (a range may
    /// go past Sunday). Short or full names, any case. A day named twice
    /// is refused, so every spelling means one thing.
    pub fn parse(text: &str) -> Result<Days, String> {
        let shown = shown(text, ECHO_MOST);
        let lower = text.to_ascii_lowercase();
        match lower.as_str() {
            "daily" => return Ok(Days::ALL),
            "weekdays" => return Ok(Days::WEEKDAYS),
            "weekends" => return Ok(Days::WEEKENDS),
            _ => {}
        }
        let day = |word: &str| -> Result<usize, String> {
            let found = SHORT.iter().position(|d| *d == word).or_else(|| DAY_WORDS.iter().position(|d| d.eq_ignore_ascii_case(word)));
            found.ok_or_else(|| {
                format!("\"{shown}\" is not a day list: write daily, weekdays, weekends, or days like mon,wed,fri or mon-fri.")
            })
        };
        let mut bits = 0u8;
        let mut add = |index: usize| -> Result<(), String> {
            if bits & (1 << index) != 0 {
                return Err(format!("{} is listed twice in \"{shown}\".", SHORT[index]));
            }
            bits |= 1 << index;
            Ok(())
        };
        for part in lower.split(',') {
            match part.split_once('-') {
                Some((first, last)) => {
                    let (mut index, last) = (day(first)?, day(last)?);
                    loop {
                        add(index)?;
                        if index == last {
                            break;
                        }
                        index = (index + 1) % 7;
                    }
                }
                None => add(day(part)?)?,
            }
        }
        Ok(Days(bits))
    }

    /// Just one day, by its index (0 = Monday ... 6 = Sunday); `None` past
    /// Sunday.
    pub fn only(index: usize) -> Option<Days> {
        (index < usize::from(DAYS_PER_WEEK)).then(|| Days(1 << index))
    }

    /// The days of both.
    pub fn and(self, other: Days) -> Days {
        Days(self.0 | other.0)
    }

    /// Does it hold this weekday (1 = Monday ... 7 = Sunday, as `date +%u`)?
    pub fn has(self, weekday: u8) -> bool {
        (1..=7).contains(&weekday) && self.0 & (1 << (weekday - 1)) != 0
    }

    /// The day after each of these days (Sunday's is Monday): what a window
    /// that crosses midnight ends on.
    pub fn next_days(self) -> Days {
        Days(((self.0 << 1) | (self.0 >> 6)) & Days::ALL.0)
    }

    fn indexes(self) -> impl Iterator<Item = usize> {
        (0..7).filter(move |i| self.0 & (1 << i) != 0)
    }

    /// The full names, Monday first: `["Monday", "Tuesday"]`.
    pub fn full_names(self) -> Vec<&'static str> {
        self.indexes().map(|i| DAY_WORDS[i]).collect()
    }

    /// In plain words: "every day", "Monday to Friday", "Sundays".
    pub fn words(self) -> String {
        match self {
            Days::ALL => "every day".into(),
            Days::WEEKDAYS => "Monday to Friday".into(),
            Days::WEEKENDS => "Saturday and Sunday".into(),
            _ => self.indexes().map(|i| format!("{}s", DAY_WORDS[i])).collect::<Vec<_>>().join(", "),
        }
    }

    /// As systemd's `OnCalendar=` writes them: empty for every day, else
    /// `Mon,Tue`.
    pub fn systemd(self) -> String {
        if self == Days::ALL {
            String::new()
        } else {
            self.indexes().map(|i| SYSTEMD[i]).collect::<Vec<_>>().join(",")
        }
    }
}

impl fmt::Display for Days {
    /// `daily`, `weekdays`, `weekends`, or runs of three days or more as
    /// ranges, which may go past Sunday: `mon-fri`, `sun-thu`, `mon,wed,fri`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Days::ALL => return f.write_str("daily"),
            Days::WEEKDAYS => return f.write_str("weekdays"),
            Days::WEEKENDS => return f.write_str("weekends"),
            _ => {}
        }
        let held = |i: usize| self.0 & (1 << (i % 7)) != 0;
        let mut parts: Vec<String> = Vec::new();
        // A run starts on a held day whose day before is not held.
        for start in (0..7).filter(|&i| held(i) && !held(i + 6)) {
            let mut end = start;
            while held(end + 1) && (end + 1) % 7 != start {
                end += 1;
            }
            match end - start {
                0 => parts.push(SHORT[start].to_string()),
                1 => parts.extend([SHORT[start].to_string(), SHORT[end % 7].to_string()]),
                _ => parts.push(format!("{}-{}", SHORT[start], SHORT[end % 7])),
            }
        }
        f.write_str(&parts.join(","))
    }
}

/// How far a clock is ahead of UTC, in minutes: +330 in India
/// (UTC+05:30), -300 in New York in winter (UTC-05:00), +765 on the
/// Chatham Islands (UTC+12:45). The real ones run from -12:00 to +14:00.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UtcOffset(i16);

/// The farthest any clock is from UTC: 14 hours (Kiribati's Line Islands).
const FARTHEST_MINUTES: i16 = 14 * 60;

impl UtcOffset {
    pub const UTC: UtcOffset = UtcOffset(0);

    /// Minutes ahead of UTC (behind when negative); `None` farther than 14
    /// hours.
    pub fn from_minutes(minutes: i16) -> Option<UtcOffset> {
        (minutes.abs() <= FARTHEST_MINUTES).then_some(UtcOffset(minutes))
    }

    /// As `date +%z` prints it: a sign, two digits of hours, two of
    /// minutes (`+0530`, `-0330`, `+0000`). Anything else is `None`.
    pub fn parse(text: &str) -> Option<UtcOffset> {
        let (sign, digits) = match text.split_at_checked(1)? {
            ("+", digits) => (1, digits),
            ("-", digits) => (-1, digits),
            _ => return None,
        };
        if digits.len() != 4 || !digits.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let (hours, minutes): (i16, i16) = (digits[..2].parse().ok()?, digits[2..].parse().ok()?);
        if minutes >= 60 {
            return None;
        }
        UtcOffset::from_minutes(sign * (hours * 60 + minutes))
    }

    pub fn minutes(self) -> i16 {
        self.0
    }
}

impl fmt::Display for UtcOffset {
    /// `UTC+05:30`, `UTC-03:30`, `UTC`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0 == 0 {
            return f.write_str("UTC");
        }
        let sign = if self.0 < 0 { '-' } else { '+' };
        write!(f, "UTC{sign}{:02}:{:02}", self.0.abs() / 60, self.0.abs() % 60)
    }
}

/// Some days, and the same span of time on each: what one "on these days,
/// between these times" match can say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DaySpan {
    pub days: Days,
    /// The first minute, 0 to 1439.
    pub from: u16,
    /// The minute after the last, 1 to 1440 (1440: up to midnight).
    pub until: u16,
}

/// A weekly window written on the router's clock (`days`, `from` to
/// `until`; when `until` is not after `from` it runs past midnight into the
/// next day), cut into [`DaySpan`]s for a matcher that judges the **day**
/// on one clock (`day_clock`) and the **time** on another.
///
/// Each span's days are days on `day_clock`, and its times are times on
/// the router's clock (`local`). The window is cut wherever a day ends on
/// the router's clock, on UTC or on `day_clock`, so no span runs past a
/// midnight of any of them: its day is one day on `day_clock`, and its time
/// span stays one span, never wrapping, when it is moved to UTC. Spans with
/// the same times are joined, so the list stays short.
///
/// nftables is that matcher: `meta day` is judged on the kernel's clock
/// (UTC, unless the battery clock keeps local time), `meta hour` in UTC,
/// and nft turns the hours written in its file from the router's clock into
/// UTC when it loads the file.
pub fn week_spans(days: Days, from: TimeOfDay, until: TimeOfDay, local: UtcOffset, day_clock: UtcOffset) -> Vec<DaySpan> {
    let day = i32::from(MINUTES_PER_DAY);
    let week = day * i32::from(DAYS_PER_WEEK);
    // Minutes of the week on the router's clock (0 = Monday 00:00), and
    // where each clock's midnight falls on it.
    let utc_shift = i32::from(local.minutes());
    let day_clock_shift = utc_shift - i32::from(day_clock.minutes());
    let midnight = |minute: i32| [0, utc_shift, day_clock_shift].iter().any(|shift| (minute - shift).rem_euclid(day) == 0);
    let mut spans: Vec<DaySpan> = Vec::new();
    for index in days.indexes() {
        let start = index as i32 * day + i32::from(from.minute());
        let length = (i32::from(until.minute()) - i32::from(from.minute())).rem_euclid(day);
        let end = start + if length == 0 { day } else { length };
        let mut piece = start;
        for minute in start + 1..=end {
            if minute == end || midnight(minute) {
                let on_day_clock = (piece - day_clock_shift).rem_euclid(week) / day;
                add_span(&mut spans, on_day_clock, piece.rem_euclid(day), minute - piece);
                piece = minute;
            }
        }
    }
    spans
}

/// Put one piece (a day on the day clock, a first minute, a length) into
/// the list, joining it to a span with the same times.
fn add_span(spans: &mut Vec<DaySpan>, day_index: i32, first: i32, length: i32) {
    let (Ok(index), Ok(from), Ok(length)) = (usize::try_from(day_index), u16::try_from(first), u16::try_from(length)) else { return };
    let Some(day) = Days::only(index) else { return };
    let until = from + length;
    match spans.iter_mut().find(|s| s.from == from && s.until == until) {
        Some(span) => span.days = span.days.and(day),
        None => spans.push(DaySpan { days: day, from, until }),
    }
}

impl TryFrom<String> for Days {
    type Error = String;
    fn try_from(text: String) -> Result<Days, String> {
        let days = Days::parse(&text)?;
        if days.0 == 0 {
            return Err("no days".into());
        }
        Ok(days)
    }
}

impl From<Days> for String {
    fn from(days: Days) -> String {
        days.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_two_digits_a_colon_and_two_digits() {
        assert_eq!(TimeOfDay::parse("07:00").map(TimeOfDay::minute), Ok(420));
        assert_eq!(TimeOfDay::parse("23:59").map(|t| t.to_string()), Ok("23:59".into()));
        for bad in ["7:00", "24:00", "12:60", "12-30", "", "1200", " 07:00"] {
            assert!(TimeOfDay::parse(bad).is_err(), "{bad:?}");
        }
        assert!(serde_json::from_str::<TimeOfDay>("\"24:00\"").is_err(), "a hand-edited file cannot carry a bad time");
        assert_eq!(TimeOfDay::from_minute(MINUTES_PER_DAY), None);
    }

    #[test]
    fn days_read_words_lists_and_ranges_past_sunday() {
        assert_eq!(Days::parse("weekdays"), Ok(Days::WEEKDAYS));
        assert_eq!(Days::parse("mon-fri"), Ok(Days::WEEKDAYS));
        assert_eq!(Days::parse("Saturday,sun"), Ok(Days::WEEKENDS));
        assert_eq!(Days::parse("fri-mon").map(|d| d.to_string()), Ok("fri-mon".into()));
        assert_eq!(Days::parse("sun-thu").map(|d| d.to_string()), Ok("sun-thu".into()));
        assert_eq!(Days::parse("mon,wed,fri").map(|d| d.to_string()), Ok("mon,wed,fri".into()));
        assert!(Days::parse("someday").is_err());
        assert!(Days::parse("mon,mon").is_err_and(|e| e.contains("listed twice")));
        assert!(serde_json::from_str::<Days>("\"\"").is_err());
    }

    #[test]
    fn an_offset_reads_as_date_prints_it() {
        assert_eq!(UtcOffset::parse("+0530").map(UtcOffset::minutes), Some(330));
        assert_eq!(UtcOffset::parse("-0330").map(UtcOffset::minutes), Some(-210));
        assert_eq!(UtcOffset::parse("+1245").map(|o| o.to_string()), Some("UTC+12:45".into()));
        assert_eq!(UtcOffset::parse("+0000"), Some(UtcOffset::UTC));
        for bad in ["0530", "+530", "+05:30", "+0560", "+1500", "", "+", "-05300"] {
            assert_eq!(UtcOffset::parse(bad), None, "{bad:?}");
        }
    }

    /// What the kernel matches for one minute of the week on the router's
    /// clock: nft turned each span's times from the router's clock into
    /// UTC when it loaded them; the kernel compares the time of day in UTC
    /// and the day on its own clock.
    fn kernel_matches(spans: &[DaySpan], local_minute: i32, local: UtcOffset, day_clock: UtcOffset) -> bool {
        let (day, week) = (i32::from(MINUTES_PER_DAY), i32::from(MINUTES_PER_DAY) * 7);
        let utc = local_minute - i32::from(local.minutes());
        let time_in_utc = utc.rem_euclid(day);
        let day_index = (utc + i32::from(day_clock.minutes())).rem_euclid(week) / day;
        spans.iter().any(|span| {
            let first = (i32::from(span.from) - i32::from(local.minutes())).rem_euclid(day);
            let last = (i32::from(span.until) - 1 - i32::from(local.minutes())).rem_euclid(day);
            assert!(first <= last, "a span never wraps once it is in UTC: {span:?} at {local}");
            span.days.has(day_index as u8 + 1) && (first..=last).contains(&time_in_utc)
        })
    }

    /// Is this minute of the week (router's clock) inside the window?
    fn in_window(days: Days, from: TimeOfDay, until: TimeOfDay, local_minute: i32) -> bool {
        let day = i32::from(MINUTES_PER_DAY);
        let length = (i32::from(until.minute()) - i32::from(from.minute())).rem_euclid(day);
        let length = if length == 0 { day } else { length };
        days.indexes().any(|index| {
            let start = index as i32 * day + i32::from(from.minute());
            (local_minute - start).rem_euclid(day * 7) < length
        })
    }

    #[test]
    fn a_window_matches_exactly_its_own_minutes_in_every_zone_and_on_either_kernel_clock() {
        let zones = ["+0000", "-0500", "+0100", "+0530", "-0330", "+0545", "+1245", "-1200", "+1400", "-0930"];
        let windows = [
            "sun-thu 21:00-07:00",
            "mon-fri 21:00-23:59",
            "mon 00:00-02:00",
            "sat 20:00-00:00",
            "daily 12:00-13:00",
            "fri-mon 23:30-00:30",
            "weekends 06:15-06:45",
        ];
        for zone in zones {
            let local = UtcOffset::parse(zone).unwrap_or_default();
            for day_clock in [UtcOffset::UTC, local] {
                for window in windows {
                    let (days, span) = window.split_once(' ').unwrap_or_default();
                    let (from, until) = span.split_once('-').unwrap_or_default();
                    let days = Days::parse(days).unwrap_or(Days::ALL);
                    let (from, until) =
                        (TimeOfDay::parse(from).unwrap_or(TimeOfDay::MIDNIGHT), TimeOfDay::parse(until).unwrap_or(TimeOfDay::MIDNIGHT));
                    let spans = week_spans(days, from, until, local, day_clock);
                    for minute in 0..i32::from(MINUTES_PER_DAY) * 7 {
                        assert_eq!(
                            kernel_matches(&spans, minute, local, day_clock),
                            in_window(days, from, until, minute),
                            "{window} at {local}, days judged at {day_clock}, minute {minute} of the week"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn in_new_york_a_school_night_window_is_judged_on_the_next_utc_days() {
        let new_york = UtcOffset::parse("-0500").unwrap_or_default();
        let days = Days::parse("mon-fri").unwrap_or(Days::ALL);
        let (from, until) =
            (TimeOfDay::parse("21:00").unwrap_or(TimeOfDay::MIDNIGHT), TimeOfDay::parse("07:00").unwrap_or(TimeOfDay::MIDNIGHT));
        let spans = week_spans(days, from, until, new_york, UtcOffset::UTC);
        let shown: Vec<String> = spans.iter().map(|s| format!("{} {}-{}", s.days, s.from, s.until)).collect();
        assert_eq!(shown, ["tue-sat 1260-1440", "tue-sat 0-420"], "Monday 21:00 in New York is already Tuesday in UTC");
        assert_eq!(week_spans(days, from, until, UtcOffset::UTC, UtcOffset::UTC).len(), 2, "in UTC: the evening and the morning");
    }

    #[test]
    fn the_day_after_sunday_is_monday_and_weekdays_count_from_monday() {
        assert_eq!(Days::parse("sun-thu").map(Days::next_days), Ok(Days::WEEKDAYS));
        assert_eq!(Days::parse("sun").map(|d| d.next_days().to_string()), Ok("mon".into()));
        let weekends = Days::WEEKENDS;
        assert!(weekends.has(6) && weekends.has(7) && !weekends.has(1) && !weekends.has(0) && !weekends.has(8));
        assert_eq!(Days::WEEKDAYS.next_days().systemd(), "Tue,Wed,Thu,Fri,Sat");
        assert_eq!(Days::ALL.systemd(), "");
        assert_eq!(Days::parse("sat,sun").map(Days::full_names), Ok(vec!["Saturday", "Sunday"]));
    }
}
