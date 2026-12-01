//! `timedatectl show`: the router's clock, as `Key=value` lines.
//!
//! The board has no battery clock: it starts in 1970 and learns the time
//! from the network (NTP, through systemd-timesyncd). Anything that checks a
//! certificate (DNS over TLS, HTTPS fetches) fails until then, so jobs that
//! need it ask `NTPSynchronized` first and say so plainly instead of failing
//! later.

use wick_core::{Allow, Look};

pub const READ_SHOW: Allow = Allow::Program { program: "timedatectl", args: &["show"] };

/// `timedatectl show`
pub fn show() -> Look {
    Look::command("timedatectl", &["show"])
}

/// Has the clock been set from the network? `None` when the answer does
/// not say.
pub fn parse_synchronized(text: &str) -> Option<bool> {
    text.lines().find_map(|line| match line.trim().strip_prefix("NTPSynchronized=") {
        Some("yes") => Some(true),
        Some("no") => Some(false),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;

    #[test]
    fn the_boards_clock_was_set_from_the_network() {
        assert_eq!(parse_synchronized(&fixture("timedatectl.txt")), Some(true));
        assert_eq!(parse_synchronized("NTPSynchronized=no\n"), Some(false));
        assert_eq!(parse_synchronized("Failed to connect to bus"), None);
    }
}
