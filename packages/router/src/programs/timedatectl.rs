//! `timedatectl show`, from systemd: the router's time zone and whether its
//! clock is set.
//!
//! In plain words: rules that work by the clock ("no internet after 21:00")
//! need to know which clock, and anything that checks a certificate (DNS
//! over TLS, HTTPS fetches) fails while the clock is wrong. The board has no
//! battery clock: it starts in 1970 and learns the time from the network
//! (NTP, through systemd-timesyncd). `timedatectl show` prints `Key=value`
//! lines; this reads the time zone (`Timezone=Etc/UTC`) and whether the
//! clock was set from the network (`NTPSynchronized=yes`), so jobs can say
//! so plainly instead of failing later.

use wick_core::{Allow, Look};

pub const READ_SHOW: Allow = Allow::Program { program: "timedatectl", args: &["show"] };

/// `timedatectl show`
pub fn show() -> Look {
    Look::command("timedatectl", &["show"])
}

/// What `timedatectl show` says about the clock.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    /// `Etc/UTC`, `Europe/Berlin`. Only letters, digits, `/`, `_`, `-`, `+`.
    pub zone: Option<String>,
    /// Was the clock set from the network (NTP)? `None` when the answer
    /// does not say.
    pub synchronised: Option<bool>,
}

impl Clock {
    /// Is the router's clock on UTC, so clock rules mean exactly what they
    /// say all year (no daylight-saving shifts)?
    pub fn is_utc(&self) -> bool {
        matches!(self.zone.as_deref(), Some("UTC" | "Etc/UTC" | "Etc/UCT" | "UCT" | "Etc/Universal" | "Universal" | "Zulu" | "Etc/Zulu"))
    }

    /// Known to be set from the network. An answer that does not say counts
    /// as not set: clock rules and certificate checks must not trust it.
    pub fn is_set(&self) -> bool {
        self.synchronised == Some(true)
    }
}

/// Read `timedatectl show`. Unknown lines are skipped.
pub fn parse_show(text: &str) -> Clock {
    let mut clock = Clock::default();
    for line in text.lines() {
        match line.trim().split_once('=') {
            Some(("Timezone", zone)) if !zone.is_empty() && zone.chars().all(|c| c.is_ascii_alphanumeric() || "/_-+".contains(c)) => {
                clock.zone = Some(zone.to_string());
            }
            Some(("NTPSynchronized", "yes")) => clock.synchronised = Some(true),
            Some(("NTPSynchronized", "no")) => clock.synchronised = Some(false),
            _ => {}
        }
    }
    clock
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;

    #[test]
    fn the_board_runs_on_utc_and_is_synchronised() {
        let clock = parse_show(&fixture("timedatectl.txt"));
        assert_eq!(clock.zone.as_deref(), Some("Etc/UTC"));
        assert!(clock.is_utc() && clock.is_set());
    }

    #[test]
    fn a_strange_zone_name_is_not_taken() {
        assert!(!parse_show("Timezone=Europe/Berlin\n").is_utc());
        assert_eq!(parse_show("Timezone=a b\n").zone, None);
    }

    #[test]
    fn an_answer_that_does_not_say_is_not_a_set_clock() {
        assert_eq!(parse_show("NTPSynchronized=no\n").synchronised, Some(false));
        let unknown = parse_show("Failed to connect to bus");
        assert_eq!(unknown.synchronised, None);
        assert!(!unknown.is_set());
    }
}
