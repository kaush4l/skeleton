//! `systemctl`: which systemd units are loaded, and in what state.
//!
//! `systemctl list-units --all --type=timer --plain --no-legend` prints one
//! line per timer unit systemd has loaded, the columns separated by spaces:
//!
//! ```text
//! apt-daily.timer loaded active waiting Daily apt download activities
//! <unit> <load state> <active state> <sub state> <description...>
//! ```
//!
//! A timer that is not enabled and not started is usually not loaded at all,
//! so it is simply missing from the list. The reader takes the first four
//! words of each line and skips anything else (a `#` comment line, a line
//! with fewer words). systemd 255 has no JSON for this verb.

use wick_core::{Allow, Look};

pub const READ_TIMERS: Allow =
    Allow::Program { program: "systemctl", args: &["list-units", "--all", "--type=timer", "--plain", "--no-legend"] };

/// Every loaded timer unit, with its state.
pub fn timers() -> Look {
    Look::command("systemctl", &["list-units", "--all", "--type=timer", "--plain", "--no-legend"])
}

/// One loaded unit and its states.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitState {
    /// `apt-daily.timer`.
    pub unit: String,
    /// `loaded`, `not-found`, ...
    pub load: String,
    /// `active`, `inactive`, `failed`, ...
    pub active: String,
    /// `waiting`, `elapsed`, `dead`, ...
    pub sub: String,
}

/// Read the unit list. Lines that do not have at least four words are
/// skipped.
pub fn parse_units(text: &str) -> Vec<UnitState> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let (unit, load, active, sub) = (words.next()?, words.next()?, words.next()?, words.next()?);
            Some(UnitState { unit: unit.to_string(), load: load.to_string(), active: active.to_string(), sub: sub.to_string() })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;

    #[test]
    fn the_timer_list_reads_every_loaded_timer_and_its_state() {
        let units = parse_units(&fixture("systemctl-list-timers.txt"));
        assert!(units.len() >= 8, "the synthetic list has Ubuntu's usual timers");
        let apt = units.iter().find(|u| u.unit == "apt-daily.timer");
        assert!(apt.is_some_and(|u| u.load == "loaded" && u.active == "active" && u.sub == "waiting"));
        assert!(units.iter().all(|u| !u.unit.starts_with('#')), "the synthetic header line is skipped");
    }

    #[test]
    fn a_short_or_empty_line_is_skipped() {
        assert!(parse_units("\nonly three words\n").is_empty());
    }
}
