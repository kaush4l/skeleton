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
//! Nothing here reads or changes the machine.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Minutes in a day: times are minutes since midnight, 0 to 1439.
pub const MINUTES_PER_DAY: u16 = 24 * 60;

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
        let shown: String = text.chars().filter(|c| !c.is_control()).take(20).collect();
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
        let shown: String = text.chars().filter(|c| !c.is_control()).take(40).collect();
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
