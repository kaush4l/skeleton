//! `timedatectl`, from systemd: the router's time zone and whether its
//! clock is set.
//!
//! In plain words: rules that work by the clock ("no internet after 21:00")
//! need to know which clock. `timedatectl show` prints `Key=value` lines;
//! this reads the time zone (`Timezone=Etc/UTC`) and whether the clock was
//! set from the network (`NTPSynchronized=yes`). The board has no battery
//! clock, so until it has synchronised it believes it is 1970.

use wick_core::{Allow, Look};

pub const READ_SHOW: Allow = Allow::Program { program: "timedatectl", args: &["show"] };

pub fn show() -> Look {
    Look::command("timedatectl", &["show"])
}

/// What `timedatectl show` says about the clock.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    /// `Etc/UTC`, `Europe/Berlin`. Only letters, digits, `/`, `_`, `-`, `+`.
    pub zone: Option<String>,
    /// The clock was set from the network (NTP).
    pub synchronised: bool,
}

impl Clock {
    /// Is the router's clock on UTC, so clock rules mean exactly what they
    /// say all year (no daylight-saving shifts)?
    pub fn is_utc(&self) -> bool {
        matches!(self.zone.as_deref(), Some("UTC" | "Etc/UTC" | "Etc/UCT" | "UCT" | "Etc/Universal" | "Universal" | "Zulu" | "Etc/Zulu"))
    }
}

/// Read `timedatectl show`. Unknown lines are skipped.
pub fn parse_show(text: &str) -> Clock {
    let mut clock = Clock::default();
    for line in text.lines() {
        match line.split_once('=') {
            Some(("Timezone", zone)) if !zone.is_empty() && zone.chars().all(|c| c.is_ascii_alphanumeric() || "/_-+".contains(c)) => {
                clock.zone = Some(zone.to_string());
            }
            Some(("NTPSynchronized", value)) => clock.synchronised = value == "yes",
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
        assert!(clock.is_utc() && clock.synchronised);
    }

    #[test]
    fn a_strange_zone_name_is_not_taken() {
        assert!(!parse_show("Timezone=Europe/Berlin\n").is_utc());
        assert_eq!(parse_show("Timezone=a b\n").zone, None);
    }
}
