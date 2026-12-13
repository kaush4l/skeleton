//! `journalctl`: the newest lines of the system log (systemd's journal).
//!
//! `journalctl -o json --no-pager -n <count>` prints the newest `<count>`
//! entries, oldest first, one JSON object per line (the journal export
//! format's JSON form, `systemd.journal-fields(7)`). The fields this reader
//! takes:
//!
//! - `__REALTIME_TIMESTAMP`: when, in microseconds since 1970, as a string;
//! - `PRIORITY`: how important, `"0"` (emergency) to `"7"` (debug), the
//!   syslog levels of RFC 5424;
//! - `SYSLOG_IDENTIFIER`, else `_SYSTEMD_UNIT`, else `_COMM`: who wrote it;
//! - `MESSAGE`: the text. journald stores bytes that are not UTF-8 as an
//!   array of numbers, and a missing message as `null`; both are read.
//!
//! Every message comes from a program on the router, and some carry text
//! from the network (a user name tried over SSH, a device's name). So the
//! reader removes control characters (no line can pretend to be two, no
//! terminal escape survives) and cuts each to [`LONGEST_MESSAGE`]
//! characters. Only the tail is ever asked for, and the machine refuses an
//! answer larger than its answer limit.

use serde_json::Value;
use wick_core::{Allow, Look};

/// The `*` is the line count, a number from the job's parameter.
pub const READ_TAIL: Allow = Allow::Program { program: "journalctl", args: &["-o", "json", "--no-pager", "-n", "*"] };

/// The longest message shown; the rest is cut. A log line is for reading,
/// and a flood of long lines must not make the page endless.
pub const LONGEST_MESSAGE: usize = 300;

/// The longest name of the program that wrote a line.
const LONGEST_SOURCE: usize = 64;

/// The newest `count` entries.
pub fn tail(count: u32) -> Look {
    Look::command("journalctl", &["-o", "json", "--no-pager", "-n", &count.to_string()])
}

/// What the board printed for this read, by the look that asks: the
/// simulated machine answers with these (`simulated.rs` gathers every
/// program's through [`super::RECORDINGS`]).
pub const RECORDED: &[super::Recorded] =
    &[super::Recorded { asks: || tail(200), said: include_str!("../../fixtures/board/journalctl-json.txt") }];

/// One line of the system log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Seconds since 1970, if the entry said.
    pub at: Option<u64>,
    /// 0 (emergency) to 7 (debug), if the entry said.
    pub priority: Option<u8>,
    /// The program that wrote it: `hostapd`, `kernel`, `ssh.service`.
    pub source: String,
    pub message: String,
}

/// Read the JSON lines. Lines that are not JSON objects are skipped; an
/// answer with text but not one readable entry is an error sentence.
pub fn parse_entries(text: &str) -> Result<Vec<Entry>, String> {
    let entries: Vec<Entry> = text.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok()).filter_map(entry).collect();
    if entries.is_empty() && text.lines().any(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        return Err("journalctl's answer had no entry this reader could read.".into());
    }
    Ok(entries)
}

fn entry(value: Value) -> Option<Entry> {
    let object = value.as_object()?;
    let text = |key: &str| object.get(key).and_then(Value::as_str);
    let at = text("__REALTIME_TIMESTAMP").and_then(|t| t.parse::<u64>().ok()).map(|micros| micros / 1_000_000);
    let priority = text("PRIORITY").and_then(|p| p.parse::<u8>().ok()).filter(|p| *p <= 7);
    let source = text("SYSLOG_IDENTIFIER").or_else(|| text("_SYSTEMD_UNIT")).or_else(|| text("_COMM")).unwrap_or("?");
    let message = match object.get("MESSAGE") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(bytes)) => {
            let bytes: Vec<u8> = bytes.iter().filter_map(Value::as_u64).filter_map(|b| u8::try_from(b).ok()).collect();
            // UTF-8 keeps its buffer; only bad bytes are mended (RQ-L1).
            String::from_utf8(bytes).unwrap_or_else(|bad| String::from_utf8_lossy(bad.as_bytes()).into_owned())
        }
        _ => String::new(),
    };
    Some(Entry { at, priority, source: tidy(source, LONGEST_SOURCE), message: tidy(&message, LONGEST_MESSAGE) })
}

/// Control characters become spaces, and the text is cut to `most`
/// characters.
pub fn tidy(text: &str, most: usize) -> String {
    text.chars().map(|c| if c.is_control() { ' ' } else { c }).take(most).collect::<String>().trim_end().to_string()
}

/// The plain word for a syslog priority (RFC 5424, section 6.2.1).
pub fn priority_word(priority: u8) -> &'static str {
    match priority {
        0 => "emergency",
        1 => "alert",
        2 => "critical",
        3 => "error",
        4 => "warning",
        5 => "notice",
        6 => "info",
        _ => "debug",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;

    fn entries() -> Vec<Entry> {
        parse_entries(&fixture("journalctl-json.txt")).unwrap_or_default()
    }

    #[test]
    fn every_entry_of_the_recording_is_read_oldest_first() {
        let all = entries();
        assert_eq!(all.len(), 8);
        assert_eq!(all[0].source, "systemd-timesyncd");
        assert_eq!(all[0].at, Some(1_796_084_100));
        assert_eq!(all[2].message, "wlp3s0: AP-STA-CONNECTED 02:00:00:00:00:0d");
        assert_eq!(all[6].source, "wickd.service", "no identifier: the unit names it");
    }

    #[test]
    fn a_message_from_the_network_cannot_make_a_second_line_or_an_escape() {
        let sshd = entries().into_iter().find(|e| e.source == "sshd").unwrap_or_else(|| panic!("no sshd line"));
        assert!(!sshd.message.contains('\n') && !sshd.message.contains('\u{1b}'));
        assert!(sshd.message.starts_with("Invalid user admin from 192.0.2.44"));
        assert_eq!(sshd.priority, Some(4));
    }

    #[test]
    fn a_message_that_is_not_utf8_is_read_from_its_bytes() {
        let tailscale = entries().into_iter().find(|e| e.source == "tailscaled").map(|e| e.message);
        assert_eq!(tailscale.as_deref(), Some("control: \u{fffd} retry"));
    }

    #[test]
    fn a_missing_message_is_empty_and_its_writer_unknown() {
        let last = entries().pop().unwrap_or_else(|| panic!("no entries"));
        assert_eq!((last.source.as_str(), last.message.as_str()), ("?", ""));
    }

    #[test]
    fn a_long_message_is_cut() {
        let line = format!("{{\"MESSAGE\":\"{}\"}}", "x".repeat(1000));
        assert_eq!(parse_entries(&line).map(|e| e[0].message.chars().count()), Ok(LONGEST_MESSAGE));
    }

    #[test]
    fn an_answer_that_is_not_json_is_an_error_sentence() {
        assert!(parse_entries("-- No entries --\nnot json").is_err());
        assert_eq!(parse_entries(""), Ok(Vec::new()));
    }

    #[test]
    fn priorities_have_plain_words() {
        assert_eq!(priority_word(3), "error");
        assert_eq!(priority_word(6), "info");
    }
}
