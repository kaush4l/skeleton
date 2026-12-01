//! The journal: one line for every apply, step, keep and undo, never edited.
//!
//! When something on the router changed, the journal says when, which plan
//! did it, and what happened:
//!
//! ```text
//! 2026-12-01T00:35:12Z p-3 apply wireless-network: 1 step
//! 2026-12-01T00:35:12Z p-3 step 1 of 1: Write the new Wi-Fi settings and restart the access point
//! 2026-12-01T00:35:12Z p-3 ran: write /etc/hostapd/wlp3s0.conf (39 lines)
//! 2026-12-01T00:36:20Z p-3 kept
//! ```
//!
//! Every line is made of step sentences and short command forms, which hide
//! secrets and never include a file's content. A line can never become two:
//! line breaks and other control characters are replaced, and long lines are
//! cut. The time comes from a clock that is handed in, so tests use a fixed
//! one.
//!
//! The journal is a file on the board (`/var/lib/wick/journal.log`), or a
//! list in memory for tests and the simulated machine.

use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// The longest a journal line may be.
const LONGEST_LINE: usize = 600;

/// How much of the end of the file [`Journal::recent`] reads.
const TAIL_BYTES: u64 = 64 * 1024;

/// Where journal lines go.
pub struct Journal {
    target: Target,
    clock: fn() -> SystemTime,
}

enum Target {
    File(PathBuf),
    Memory(Vec<String>),
}

impl Journal {
    /// A journal kept in a file, appended to, readable by its owner only.
    pub fn in_file(path: PathBuf) -> Journal {
        Journal { target: Target::File(path), clock: SystemTime::now }
    }

    /// A journal kept in memory.
    pub fn in_memory() -> Journal {
        Journal { target: Target::Memory(Vec::new()), clock: SystemTime::now }
    }

    /// Use another clock (tests use a fixed one).
    pub fn with_clock(mut self, clock: fn() -> SystemTime) -> Journal {
        self.clock = clock;
        self
    }

    /// Where the journal is, in words.
    pub fn place(&self) -> String {
        match &self.target {
            Target::File(path) => path.display().to_string(),
            Target::Memory(_) => "memory (it is lost when wickd stops)".to_string(),
        }
    }

    /// Write one line: the time, the plan, what happened.
    pub fn note(&mut self, plan: &str, what: &str) -> Result<(), String> {
        let line = format!("{} {} {}", utc_timestamp((self.clock)()), one_line(plan), one_line(what));
        let line: String = line.chars().take(LONGEST_LINE).collect();
        match &mut self.target {
            Target::Memory(lines) => {
                lines.push(line);
                Ok(())
            }
            Target::File(path) => append(path, &line),
        }
    }

    /// The newest `count` lines, oldest first.
    pub fn recent(&self, count: usize) -> Vec<String> {
        let lines: Vec<String> = match &self.target {
            Target::Memory(lines) => lines.clone(),
            Target::File(path) => read_tail(path).lines().map(str::to_string).collect(),
        };
        let skip = lines.len().saturating_sub(count);
        lines.into_iter().skip(skip).collect()
    }
}

fn append(path: &PathBuf, line: &str) -> Result<(), String> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|e| format!("Could not make the journal folder {}: {e}.", folder.display()))?;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)
        .map_err(|e| format!("Could not open the journal {}: {e}.", path.display()))?;
    writeln!(file, "{line}").map_err(|e| format!("Could not write to the journal {}: {e}.", path.display()))
}

/// The last few kilobytes of the file, starting at a whole line.
fn read_tail(path: &PathBuf) -> String {
    let Ok(mut file) = fs::File::open(path) else { return String::new() };
    let length = file.metadata().map(|m| m.len()).unwrap_or(0);
    let start = length.saturating_sub(TAIL_BYTES);
    let mut text = String::new();
    if file.seek(SeekFrom::Start(start)).is_err() || file.take(TAIL_BYTES).read_to_string(&mut text).is_err() {
        return String::new();
    }
    if start > 0 {
        if let Some(first_break) = text.find('\n') {
            text.drain(..=first_break);
        }
    }
    text
}

/// Replace line breaks and other control characters with spaces.
fn one_line(text: &str) -> String {
    text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// `2026-12-01T00:35:12Z`. Days are turned into a calendar date with the
/// well-known "days from civil" arithmetic (Howard Hinnant's), so no time
/// crate is needed.
pub fn utc_timestamp(at: SystemTime) -> String {
    let seconds = at.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    let (year, month, day) = civil_from_days(days as i64);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3600, rest % 3600 / 60, rest % 60)
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_index + 2) / 5 + 1) as u32;
    let month = if month_index < 10 { month_index + 3 } else { month_index - 9 } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn board_time() -> SystemTime {
        // 1796085357 s: the "current time" in the board's station dump.
        UNIX_EPOCH + Duration::from_secs(1_796_085_357)
    }

    #[test]
    fn timestamps_are_utc_calendar_dates() {
        assert_eq!(utc_timestamp(UNIX_EPOCH), "1970-01-01T00:00:00Z");
        assert_eq!(utc_timestamp(board_time()), "2026-12-01T00:35:57Z");
        assert_eq!(utc_timestamp(UNIX_EPOCH + Duration::from_secs(951_782_400)), "2000-02-29T00:00:00Z");
    }

    #[test]
    fn a_line_says_when_which_plan_and_what() {
        let mut journal = Journal::in_memory().with_clock(board_time);
        assert!(journal.note("p-3", "kept").is_ok());
        assert_eq!(journal.recent(10), ["2026-12-01T00:35:57Z p-3 kept"]);
    }

    #[test]
    fn a_line_break_in_a_note_cannot_make_a_second_line() {
        let mut journal = Journal::in_memory().with_clock(board_time);
        assert!(journal.note("p-1", "ran: x\n2026-01-01T00:00:00Z p-9 kept").is_ok());
        assert_eq!(journal.recent(10).len(), 1);
    }

    #[test]
    fn a_file_journal_appends_and_reads_back_the_newest_lines() {
        let path = std::env::temp_dir().join(format!("wick-journal-test-{}.log", std::process::id()));
        let _ = fs::remove_file(&path);
        let mut journal = Journal::in_file(path.clone()).with_clock(board_time);
        for n in 0..5 {
            assert!(journal.note("p-1", &format!("line {n}")).is_ok());
        }
        assert_eq!(journal.recent(2), ["2026-12-01T00:35:57Z p-1 line 3", "2026-12-01T00:35:57Z p-1 line 4"]);
        let _ = fs::remove_file(&path);
    }
}
