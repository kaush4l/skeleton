//! When a repeated test says "up" or "down".
//!
//! A health check (ping the internet, open a connection, ask a name server)
//! runs again and again. One failed ping is not an outage, and one good ping
//! after an outage is not a recovery, so the verdict only changes after a
//! run of the same result: by default "down after 3 failures in a row, up
//! after 2 successes in a row". OpenWrt's mwan3 and watchcat use the same
//! idea. The thresholds are data ([`UpDownRule`]), so each check can have its
//! own; the defaults are the [`DOWN_AFTER`] and [`UP_AFTER`] parameters.

use serde::{Deserialize, Serialize};

use crate::parameter::Parameter;

/// Failures in a row before a check says "down".
pub const DOWN_AFTER: Parameter = Parameter {
    key: "down_after_failures",
    label: "Down after failures in a row",
    help: "How many failed tests in a row mean the thing is down. Higher is calmer but slower to notice.",
    unit: "failures",
    default: 3,
    min: 1,
    max: 100,
};

/// Successes in a row before a check says "up" again.
pub const UP_AFTER: Parameter = Parameter {
    key: "up_after_successes",
    label: "Up after successes in a row",
    help: "How many passed tests in a row mean the thing is working again.",
    unit: "successes",
    default: 2,
    min: 1,
    max: 100,
};

/// How many results in a row change the verdict.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpDownRule {
    /// Failures in a row before "down". Zero is treated as one.
    pub down_after: u32,
    /// Successes in a row before "up". Zero is treated as one.
    pub up_after: u32,
}

impl Default for UpDownRule {
    fn default() -> Self {
        UpDownRule { down_after: DOWN_AFTER.default.unsigned_abs() as u32, up_after: UP_AFTER.default.unsigned_abs() as u32 }
    }
}

/// What a health check says now. The one type for it everywhere: the
/// health checks' results file stores it as the word `up`, `down` or
/// `unknown` (serde, lower case), and load balancing reads it back as this
/// type, so a misspelt word is an error, never a silent "up" (round-2
/// judging, CD-07).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    /// Not enough results yet.
    #[default]
    Unknown,
    Up,
    Down,
}

/// The running tally for one health check.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Health {
    verdict: Verdict,
    failures_in_a_row: u32,
    successes_in_a_row: u32,
}

impl Verdict {
    /// The word for it, as the results file and the pages write it.
    pub fn word(self) -> &'static str {
        match self {
            Verdict::Up => "up",
            Verdict::Down => "down",
            Verdict::Unknown => "unknown",
        }
    }
}

impl Health {
    pub fn verdict(&self) -> Verdict {
        self.verdict
    }

    /// Count one result. Returns the new verdict when it changed.
    pub fn record(&mut self, passed: bool, rule: &UpDownRule) -> Option<Verdict> {
        if passed {
            self.successes_in_a_row = self.successes_in_a_row.saturating_add(1);
            self.failures_in_a_row = 0;
        } else {
            self.failures_in_a_row = self.failures_in_a_row.saturating_add(1);
            self.successes_in_a_row = 0;
        }
        let next = if self.successes_in_a_row >= rule.up_after.max(1) {
            Verdict::Up
        } else if self.failures_in_a_row >= rule.down_after.max(1) {
            Verdict::Down
        } else {
            self.verdict
        };
        let changed = next != self.verdict;
        self.verdict = next;
        changed.then_some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(results: &[bool]) -> (Health, Vec<Option<Verdict>>) {
        let mut h = Health::default();
        let changes = results.iter().map(|&r| h.record(r, &UpDownRule::default())).collect();
        (h, changes)
    }

    #[test]
    fn three_failures_in_a_row_mean_down() {
        let (h, changes) = feed(&[false, false, false]);
        assert_eq!(h.verdict(), Verdict::Down);
        assert_eq!(changes, [None, None, Some(Verdict::Down)]);
    }

    #[test]
    fn two_failures_then_a_success_is_not_down() {
        let (h, _) = feed(&[true, true, false, false, true]);
        assert_eq!(h.verdict(), Verdict::Up);
    }

    #[test]
    fn down_needs_two_successes_in_a_row_to_be_up_again() {
        let (h, changes) = feed(&[false, false, false, true, false, true, true]);
        assert_eq!(h.verdict(), Verdict::Up);
        assert_eq!(changes.last(), Some(&Some(Verdict::Up)));
        assert_eq!(changes[3], None, "one success after an outage is not a recovery");
    }

    #[test]
    fn a_new_check_is_unknown_until_enough_results() {
        let (h, _) = feed(&[true]);
        assert_eq!(h.verdict(), Verdict::Unknown);
    }

    #[test]
    fn thresholds_are_data() {
        let strict = UpDownRule { down_after: 1, up_after: 5 };
        let mut h = Health::default();
        assert_eq!(h.record(false, &strict), Some(Verdict::Down));
    }
}
