//! `timedatectl`, from systemd: the router's clock, its time zone, and
//! whether the clock was set from the network.
//!
//! In plain words: rules that work by the clock ("no internet after 21:00")
//! need to know which clock, and anything that checks a certificate (DNS
//! over TLS, HTTPS fetches) fails while the clock is wrong. The board has no
//! battery clock: it starts in 1970 and learns the time from the network
//! (NTP, through systemd-timesyncd), so jobs say so plainly instead of
//! failing later.
//!
//! `timedatectl show` prints `Key=Value` lines meant for programs (unlike
//! plain `timedatectl status`, which is for people):
//!
//! ```text
//! Timezone=Etc/UTC
//! LocalRTC=no
//! CanNTP=yes
//! NTP=yes
//! NTPSynchronized=yes
//! TimeUSec=Tue 2026-12-01 00:35:58 UTC
//! RTCTimeUSec=Thu 1970-01-01 21:03:51 UTC
//! ```
//!
//! `RTCTimeUSec` is the battery clock (the real-time clock, RTC).
//! `timedatectl list-timezones` prints every time zone the system knows,
//! one per line (`Europe/Berlin`).

use wick_core::{Allow, Look};

pub const READ_SHOW: Allow = Allow::Program { program: "timedatectl", args: &["show"] };
pub const READ_ZONES: Allow = Allow::Program { program: "timedatectl", args: &["list-timezones"] };

/// `timedatectl show`
pub fn show() -> Look {
    Look::command("timedatectl", &["show"])
}

/// `timedatectl list-timezones`
pub fn zones() -> Look {
    Look::command("timedatectl", &["list-timezones"])
}

/// What the board printed for these reads, by the look that asks: the
/// simulated machine answers with these (`simulated.rs` gathers every
/// program's through [`super::RECORDINGS`]).
pub const RECORDED: &[super::Recorded] = &[
    super::Recorded { asks: show, said: include_str!("../../fixtures/board/timedatectl.txt") },
    super::Recorded { asks: zones, said: include_str!("../../fixtures/board/timedatectl-list-timezones.txt") },
];

/// The clock as systemd sees it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    /// `Etc/UTC`, `Europe/Berlin`. Only letters, digits, `/`, `_`, `-`, `+`.
    pub time_zone: String,
    /// Time sync (NTP, through systemd-timesyncd) is switched on.
    pub ntp: bool,
    /// The clock has been set from a time server since the router started.
    pub synchronized: bool,
    /// The battery clock keeps local time instead of UTC (a Windows habit).
    pub local_rtc: bool,
    /// The system clock now: `Tue 2026-12-01 00:35:58 UTC`.
    pub time: String,
    /// The battery clock, if the board has one systemd can read.
    pub rtc_time: Option<String>,
}

impl Clock {
    /// Is the router's clock on UTC, so clock rules mean exactly what they
    /// say all year (no daylight-saving shifts)?
    pub fn is_utc(&self) -> bool {
        matches!(self.time_zone.as_str(), "UTC" | "Etc/UTC" | "Etc/UCT" | "UCT" | "Etc/Universal" | "Universal" | "Zulu" | "Etc/Zulu")
    }

    /// Known to be set from the network. Clock rules and certificate checks
    /// must not trust a clock that is not.
    pub fn is_set(&self) -> bool {
        self.synchronized
    }
}

/// Read `timedatectl show`. The time zone and the two time-sync lines must
/// be there, and the zone must be a plain zone name; anything else is
/// optional. An answer that does not say is an error sentence, never a
/// clock that looks set.
pub fn parse_show(text: &str) -> Result<Clock, String> {
    let value = |key: &str| text.lines().find_map(|l| l.trim().strip_prefix(key)?.strip_prefix('=')).map(str::trim);
    let yes = |key: &str| match value(key) {
        Some("yes") => Ok(true),
        Some("no") => Ok(false),
        _ => Err(format!("timedatectl did not say {key}=yes or {key}=no.")),
    };
    let time_zone = value("Timezone").filter(|z| !z.is_empty()).ok_or("timedatectl did not name a time zone.")?;
    if !time_zone.chars().all(|c| c.is_ascii_alphanumeric() || "/_-+".contains(c)) {
        return Err("timedatectl named a time zone that is not a plain zone name.".into());
    }
    Ok(Clock {
        time_zone: time_zone.to_string(),
        ntp: yes("NTP")?,
        synchronized: yes("NTPSynchronized")?,
        local_rtc: value("LocalRTC") == Some("yes"),
        time: value("TimeUSec").unwrap_or_default().to_string(),
        rtc_time: value("RTCTimeUSec").filter(|t| !t.is_empty()).map(str::to_string),
    })
}

/// The year in a timedatectl time: `Thu 1970-01-01 21:03:51 UTC` is 1970.
pub fn year(time: &str) -> Option<i32> {
    let date = time.split_whitespace().nth(1)?;
    let year = date.split('-').next()?;
    (year.len() == 4 && year.chars().all(|c| c.is_ascii_digit())).then(|| year.parse().ok()).flatten()
}

/// Every time zone name, one per line. Blank lines and `#` lines (never a
/// zone name) are skipped.
pub fn parse_zones(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(str::to_string).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;

    #[test]
    fn the_board_keeps_utc_and_its_time_is_synchronized() {
        let clock = parse_show(&fixture("timedatectl.txt"));
        assert_eq!(
            clock,
            Ok(Clock {
                time_zone: "Etc/UTC".into(),
                ntp: true,
                synchronized: true,
                local_rtc: false,
                time: "Tue 2026-12-01 00:35:58 UTC".into(),
                rtc_time: Some("Thu 1970-01-01 21:03:51 UTC".into()),
            })
        );
        assert!(clock.is_ok_and(|c| c.is_utc() && c.is_set()));
    }

    #[test]
    fn the_boards_battery_clock_reads_1970() {
        let clock = parse_show(&fixture("timedatectl.txt")).unwrap_or_default();
        assert_eq!(clock.rtc_time.as_deref().and_then(year), Some(1970));
        assert_eq!(year("Tue 2026-12-01 00:35:58 UTC"), Some(2026));
        assert_eq!(year("n/a"), None);
    }

    #[test]
    fn an_answer_without_the_time_sync_lines_is_an_error_sentence() {
        assert!(parse_show("Timezone=Etc/UTC\n").is_err_and(|e| e.contains("NTP=yes")));
        assert!(parse_show("NTP=yes\nNTPSynchronized=no\n").is_err_and(|e| e.contains("time zone")));
        assert!(parse_show("Failed to connect to bus").is_err());
    }

    #[test]
    fn a_strange_zone_name_is_not_taken() {
        assert!(parse_show("Timezone=a b\nNTP=yes\nNTPSynchronized=yes\n").is_err());
        assert!(parse_show("Timezone=Europe/Berlin\nNTP=yes\nNTPSynchronized=yes\n").is_ok_and(|c| !c.is_utc()));
    }

    #[test]
    fn the_time_zone_list_is_one_name_per_line() {
        let zones = parse_zones(&fixture("timedatectl-list-timezones.txt"));
        assert!(zones.contains(&"Etc/UTC".to_string()) && zones.contains(&"Europe/Berlin".to_string()));
        assert!(zones.iter().all(|z| !z.starts_with('#')), "the synthetic marker line is not a zone");
    }
}
