//! chrony: whether the router serves the time to home networks, as other
//! jobs read it from the machine.
//!
//! In plain words: when the Time server page is on, chrony answers home
//! devices that ask the router for the time. The address pool then tells
//! each device it lends an address to "ask me for the time" (DHCP option
//! 42). It learns that the time server runs from the machine, never from
//! the time server's settings (architecture A23): wick's chrony drop-in is
//! there with an `allow` line for the network, and chrony's unit is
//! running.
//!
//! What is read: the file `/etc/chrony/conf.d/wick-serve.conf` (written by
//! the time server's chrony way, one `allow <subnet>` per home network,
//! chrony.conf(5) "allow") and `systemctl show -p ActiveState --value
//! chrony.service` (programs::systemctl says why `show`, not `is-active`).
//!
//! Expert terms: NTP server access control (chrony `allow`); DHCP option 42,
//! NTP servers (RFC 2132, section 8.3).

use wick_core::{Allow, Answers, Look};

use crate::net::Cidr;
use crate::programs::systemctl;

/// wick's drop-in in chrony's `confdir` (Ubuntu's chrony.conf reads
/// `confdir /etc/chrony/conf.d`). The time server's chrony way writes it.
pub const DROP_IN: &str = "/etc/chrony/conf.d/wick-serve.conf";

/// chrony's unit on Ubuntu.
pub const UNIT: &str = "chrony.service";

/// Reading wick's drop-in, for a job that only wants to know what it allows.
pub const READ_DROP_IN: Allow = Allow::File { path: DROP_IN };

/// Asking whether chrony runs.
pub const READ_STATE: Allow = Allow::Program { program: "systemctl", args: &["show", "-p", "ActiveState", "--value", "chrony.service"] };

/// The two questions behind [`served`]; a way that asks them declares
/// [`READ_DROP_IN`] and [`READ_STATE`].
pub fn looks() -> Vec<Look> {
    vec![Look::file(DROP_IN), systemctl::active_state(UNIT)]
}

/// The subnets the router serves the time to now: chrony runs and wick's
/// drop-in allows them. Empty when it does not run, when the file is not
/// there, or when either could not be read: then no device is told to ask
/// the router for the time.
pub fn served(answers: &Answers) -> Vec<Cidr> {
    if systemctl::running(answers.get(&systemctl::active_state(UNIT))) != Some(true) {
        return Vec::new();
    }
    answers.text(&Look::file(DROP_IN)).map(allowed).unwrap_or_default()
}

/// The subnets of the `allow` lines (chrony.conf(5)); other lines and
/// anything that is not one subnet are skipped.
pub fn allowed(text: &str) -> Vec<Cidr> {
    text.lines().filter_map(|line| line.trim().strip_prefix("allow ")).filter_map(|subnet| Cidr::parse(subnet.trim())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use wick_core::Answer;

    fn answers(file: Option<&str>, state: &str) -> Answers {
        let mut answers = Answers::new();
        if let Some(text) = file {
            answers.insert(Look::file(DROP_IN), Answer::Text(text.into()));
        }
        answers.insert(systemctl::active_state(UNIT), Answer::Text(format!("{state}\n")));
        answers
    }

    #[test]
    fn the_router_serves_the_time_only_while_chrony_runs_with_wicks_allow_lines() {
        let file = "# Written by wick-router (time server)\nallow 10.77.0.0/24\nallow fd00:77::/64\nallow nonsense\n";
        let served = served(&answers(Some(file), "active"));
        assert_eq!(served.iter().map(|c| c.to_string()).collect::<Vec<_>>(), ["10.77.0.0/24", "fd00:77::/64"]);
        assert!(super::served(&answers(Some(file), "inactive")).is_empty(), "installed but stopped: nobody is told to ask");
        assert!(super::served(&answers(None, "active")).is_empty(), "chrony runs, but serves nobody");
        assert!(super::served(&Answers::new()).is_empty(), "not read: not served");
    }
}
