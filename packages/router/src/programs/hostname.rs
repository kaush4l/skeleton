//! `/etc/hostname`: the router's own name, as `hostnamectl` keeps it.
//!
//! In plain words: the router has a name of its own ("home-router"), and
//! dnsmasq answers it at home. A job that hands out names (the address
//! pool's fixed addresses, name lookup's local names, hosting's service
//! names) must never give a device the router's own name, so each reads
//! this file with the same look and the same reader, here.
//!
//! The file holds one name per line (only the first counts for the
//! system); blank lines and `#` comments are skipped. Names are compared
//! without case, as DNS does.

use wick_core::{Allow, Look};

/// Where the router keeps its name.
pub const FILE: &str = "/etc/hostname";

pub const READ: Allow = Allow::File { path: FILE };

/// Read `/etc/hostname`.
pub fn look() -> Look {
    Look::file(FILE)
}

/// What the board printed for this file, by the look that asks: the
/// simulated machine answers with these (`simulated.rs` gathers every
/// program's through [`super::RECORDINGS`]).
pub const RECORDED: &[super::Recorded] = &[super::Recorded { asks: look, said: include_str!("../../fixtures/board/hostname.txt") }];

/// The router's own names, lower case, from the file's text (none when it
/// could not be read).
pub fn router_names(text: Option<&str>) -> Vec<String> {
    text.into_iter().flat_map(str::lines).map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(str::to_lowercase).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_is_read_without_blanks_comments_or_case() {
        assert_eq!(router_names(Some("# the board\nHome-Router\n\n")), ["home-router"]);
        assert_eq!(router_names(None), Vec::<String>::new());
    }

    #[test]
    fn the_recorded_board_has_one_name() {
        assert_eq!(router_names(Some(&crate::programs::fixture("hostname.txt"))).len(), 1);
    }
}
