//! `systemctl`: which systemd units are loaded, and in what state.
//!
//! One unit's state is asked one way everywhere:
//! `systemctl show -p ActiveState --value <unit>` prints one word (`active`,
//! `inactive`, `failed`, `activating`...) and exits 0 whatever the state,
//! unlike `systemctl is-active`, which exits 3 for a unit that is not
//! running (the machine reports that as a failure, so "stopped" and "could
//! not ask" would look alike). The address pool's own dnsmasq, the software
//! job's background units and the health checks' service checks all use
//! [`active_state`] and [`running`].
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

use wick_core::{Allow, Answer, Look};

/// `systemctl show -p ActiveState --value <unit>`. Each way declares the
/// units it may ask about, as `Allow::Program { program: "systemctl", args:
/// &["show", "-p", "ActiveState", "--value", "<unit pattern>"] }`.
pub fn active_state(unit: &str) -> Look {
    Look::command("systemctl", &["show", "-p", "ActiveState", "--value", unit])
}

/// What the board printed for these reads, by the look that asks: the
/// simulated machine answers with these (`simulated.rs` gathers every
/// program's through [`super::RECORDINGS`]).
pub const RECORDED: &[super::Recorded] = &[
    super::Recorded {
        asks: || active_state("unattended-upgrades.service"),
        said: include_str!("../../fixtures/board/systemctl-activestate-unattended-upgrades.txt"),
    },
    super::Recorded {
        asks: || active_state("wick-software-upgrade.service"),
        said: include_str!("../../fixtures/board/systemctl-activestate-inactive.txt"),
    },
    super::Recorded {
        asks: || active_state("wick-software-refresh.service"),
        said: include_str!("../../fixtures/board/systemctl-activestate-inactive.txt"),
    },
    // Health checks ask one unit at a time; services.txt recorded the three
    // units together (`systemctl is-active hostapd@wlp3s0 NetworkManager
    // tailscaled`), each "active". One line each, from it.
    super::Recorded { asks: || active_state("hostapd@wlp3s0.service"), said: "active\n" },
    super::Recorded { asks: || active_state("NetworkManager.service"), said: "active\n" },
    super::Recorded { asks: || active_state("tailscaled.service"), said: "active\n" },
    // Synthetic: the address pool's own dnsmasq does not run on the board
    // (NetworkManager's shared mode lends its addresses); systemd says
    // "inactive" for a unit it does not run, installed or not.
    super::Recorded { asks: || active_state("wick-dnsmasq@br-wick.service"), said: "inactive\n" },
    // chrony is not installed on the board (board-tools.txt, 2026-12-01);
    // systemd says "inactive" for a unit it does not know.
    super::Recorded { asks: || active_state("chrony.service"), said: "inactive\n" },
];

/// The state word, from the first line that is not empty or a `#` comment.
/// Only lower-case letters and `-` are taken (`active`, `deactivating`).
pub fn state_word(text: &str) -> Option<&str> {
    let word = text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#'))?;
    word.chars().all(|c| c.is_ascii_lowercase() || c == '-').then_some(word)
}

/// Is the unit running (or starting, reloading, stopping)? `None` when the
/// answer could not be read: "cannot tell" is never "no".
pub fn running(answer: Option<&Answer>) -> Option<bool> {
    match answer? {
        Answer::Text(text) => state_word(text).map(|w| matches!(w, "active" | "activating" | "reloading" | "deactivating")),
        _ => None,
    }
}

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

    #[test]
    fn a_units_state_is_one_word_and_cannot_tell_is_not_no() {
        assert_eq!(active_state("hostapd@wlp3s0.service").shown(), "systemctl show -p ActiveState --value hostapd@wlp3s0.service");
        let inactive = crate::programs::fixture("systemctl-activestate-inactive.txt");
        assert_eq!(state_word(&inactive), Some("inactive"));
        assert_eq!(running(Some(&Answer::Text(inactive))), Some(false));
        assert_eq!(running(Some(&Answer::Text("active\n".into()))), Some(true));
        assert_eq!(running(Some(&Answer::Failed("no bus".into()))), None);
        assert_eq!(state_word("Active: yes"), None, "not a state word");
    }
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
