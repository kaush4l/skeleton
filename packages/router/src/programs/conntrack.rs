//! The kernel's connection tracking table: every conversation passing
//! through the router right now, as the kernel lists it.
//!
//! In plain words: when a phone at home opens a web page, the router
//! remembers that conversation (who, to where, which door) so the answers
//! find their way back to the phone. That memory is a table with a limit;
//! when it is full, new conversations are refused. This file reads how full
//! it is, and, when the owner asks, the list itself.
//!
//! Expert terms: netfilter connection tracking (conntrack). The kernel's
//! own files, no program needed (the `conntrack` tool is not installed on
//! the board, recorded 2026-12-01):
//!
//! ```text
//! /proc/sys/net/netfilter/nf_conntrack_count   entries now (anyone may read)
//! /proc/sys/net/netfilter/nf_conntrack_max     the table's limit (anyone may read)
//! /proc/net/nf_conntrack                       one line per entry (root only: through the helper)
//! ipv4     2 tcp      6 431999 ESTABLISHED src=10.77.0.13 dst=198.51.100.14 sport=51234 dport=443 src=198.51.100.14 dst=192.168.10.212 sport=443 dport=51234 [ASSURED] mark=0 zone=0 use=2
//! ```
//!
//! A line: the family, its number, the protocol's name and number, seconds
//! left before the entry is forgotten, the TCP state (TCP only), then the
//! original direction's `src= dst= sport= dport=` (and `packets= bytes=`
//! when `nf_conntrack_acct` is on), then the reply direction's, then flags.
//! Only the original direction is kept: who started the conversation, and
//! where to. Sources: the kernel's `net/netfilter/nf_conntrack_standalone.c`
//! (`ct_seq_show`) and Documentation/networking/nf_conntrack-sysctl.rst.

use wick_core::{Allow, Look};

pub const LIST_FILE: &str = "/proc/net/nf_conntrack";
pub const COUNT_FILE: &str = "/proc/sys/net/netfilter/nf_conntrack_count";
pub const MAX_FILE: &str = "/proc/sys/net/netfilter/nf_conntrack_max";

pub const READ_LIST: Allow = Allow::File { path: LIST_FILE };
pub const READ_COUNT: Allow = Allow::File { path: COUNT_FILE };
pub const READ_MAX: Allow = Allow::File { path: MAX_FILE };

pub fn list() -> Look {
    Look::file(LIST_FILE)
}

pub fn count() -> Look {
    Look::file(COUNT_FILE)
}

pub fn max() -> Look {
    Look::file(MAX_FILE)
}

/// What the board printed for these files (the fill and the limit are synthetic, matching the list: fixtures/README.md), by the look that asks: the
/// simulated machine answers with these (`simulated.rs` gathers every
/// program's through [`super::RECORDINGS`]).
pub const RECORDED: &[super::Recorded] = &[
    super::Recorded { asks: list, said: include_str!("../../fixtures/board/proc-net-nf-conntrack.txt") },
    super::Recorded { asks: count, said: "4\n" },
    super::Recorded { asks: max, said: "262144\n" },
];

/// One conversation, in the direction it was started.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Connection {
    /// `ipv4` or `ipv6`.
    pub family: String,
    /// `tcp`, `udp`, `icmp`, ...
    pub protocol: String,
    /// TCP's state (`ESTABLISHED`, `TIME_WAIT`...); `None` for other protocols.
    pub state: Option<String>,
    pub from: String,
    pub to: String,
    pub from_port: Option<u16>,
    pub to_port: Option<u16>,
    /// Seconds before the kernel forgets it, unless more passes.
    pub seconds_left: u64,
    /// Bytes in the direction it was started, when accounting is on.
    pub bytes: Option<u64>,
}

/// Read the list, at most `most` entries; lines not in shape are skipped.
pub fn parse_list(text: &str, most: usize) -> Vec<Connection> {
    text.lines().filter_map(parse_line).take(most).collect()
}

fn parse_line(line: &str) -> Option<Connection> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let family = *words.first()?;
    if family != "ipv4" && family != "ipv6" {
        return None;
    }
    let protocol = words.get(2)?.to_string();
    let seconds_left = words.get(4)?.parse().ok()?;
    let state = words.get(5).filter(|w| !w.contains('=')).map(|w| w.to_string());
    // The original direction: the first of each key.
    let first = |key: &str| words.iter().find_map(|w| w.strip_prefix(key)).map(str::to_string);
    let address = |text: Option<String>| text.filter(|a| a.parse::<std::net::IpAddr>().is_ok());
    Some(Connection {
        family: family.to_string(),
        protocol,
        state,
        from: address(first("src="))?,
        to: address(first("dst="))?,
        from_port: first("sport=").and_then(|p| p.parse().ok()),
        to_port: first("dport=").and_then(|p| p.parse().ok()),
        seconds_left,
        bytes: first("bytes=").and_then(|b| b.parse().ok()),
    })
}

/// A whole number from a one-number file (`nf_conntrack_count`).
pub fn parse_number(text: &str) -> Option<u64> {
    text.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::fixture;

    #[test]
    fn each_line_keeps_the_direction_the_conversation_was_started_in() {
        let list = parse_list(&fixture("proc-net-nf-conntrack.txt"), 100);
        assert_eq!(list.len(), 4, "the synthetic note line is skipped");
        let web = &list[0];
        assert_eq!((web.protocol.as_str(), web.state.as_deref()), ("tcp", Some("ESTABLISHED")));
        assert_eq!((web.from.as_str(), web.to.as_str(), web.to_port), ("10.77.0.13", "198.51.100.14", Some(443)));
        assert_eq!(web.bytes, Some(18_302));
        let dns = &list[1];
        assert_eq!((dns.protocol.as_str(), dns.state.as_deref(), dns.to_port), ("udp", None, Some(53)));
        assert_eq!(list[3].family, "ipv6");
    }

    #[test]
    fn the_list_is_cut_at_the_most_asked_for() {
        assert_eq!(parse_list(&fixture("proc-net-nf-conntrack.txt"), 2).len(), 2);
        assert!(parse_list("ipv4 2 tcp 6 x\nnot a line\n", 10).is_empty());
    }

    #[test]
    fn the_count_is_one_number() {
        assert_eq!(parse_number("143\n"), Some(143));
        assert_eq!(parse_number("many"), None);
    }
}
