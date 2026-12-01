//! dnsmasq's own lines in the system journal: how many name questions the
//! blocklist turned away today, and which names.
//!
//! In plain words: dnsmasq keeps no tally of what it turned away. The only
//! honest count is its own diary: with `log-queries` on, it writes one line
//! for every question and one for every answer. A question the blocklist
//! answered says where the answer came from: the blocklist's own file
//! (`/etc/wick/dnsmasq/hosts.d/blocklist ads.example.com is 0.0.0.0`), or,
//! for the wildcard names, "config" (`config tracker.example is
//! NXDOMAIN`). This file counts those, and nothing else.
//!
//! **Privacy.** The diary also says which device asked for which name
//! (`query[A] example.com from 10.77.0.23`). That is why counting is off
//! until the owner turns it on, with a sentence saying so, and why this
//! reader never keeps a device's address: it skips every `query` line, and
//! keeps a name only when the owner also asked for the top names.
//!
//! The question is `journalctl -t dnsmasq --since today -o cat --no-pager
//! -n <lines>`: only dnsmasq's lines (its syslog name), since local
//! midnight, the message alone, at most `<lines>` of the newest.
//!
//! Expert terms: dnsmasq(8) `--log-queries`; the answer sources it logs
//! (`config`, a hosts file's path, `cached`, `reply`); journalctl(1) `-t`
//! (SYSLOG_IDENTIFIER), `--since today`, `-o cat`. The line shapes are
//! dnsmasq 2.90's (`cache.c`, `log_query`); to be confirmed on the board.

use std::collections::{BTreeMap, HashSet};

use wick_core::{Allow, Look};

/// The one line a drop-in needs for dnsmasq to write its diary.
pub const LOG_QUERIES: &str = "log-queries";

/// Reading today's lines; `?` is how many of the newest.
pub const READ_TODAY: Allow =
    Allow::Program { program: "journalctl", args: &["-t", "dnsmasq", "--since", "today", "-o", "cat", "--no-pager", "-n", "?"] };

/// `journalctl -t dnsmasq --since today -o cat --no-pager -n <lines>`.
pub fn today(lines: u32) -> Look {
    Look::command("journalctl", &["-t", "dnsmasq", "--since", "today", "-o", "cat", "--no-pager", "-n", &lines.to_string()])
}

/// What the lines say the blocklist turned away.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TurnedAway {
    /// Questions answered from the blocklist (each A and AAAA question
    /// counts once, as dnsmasq answered it).
    pub questions: u64,
    /// The names asked most, with how often, most first; empty unless the
    /// owner asked for them.
    pub top: Vec<(String, u64)>,
    /// How many lines were read: when this reaches the limit asked for,
    /// older lines from today were not read and the count is a floor.
    pub lines: usize,
}

/// Count the questions the blocklist answered in today's lines.
/// `hosts_files` are the blocklist's hosts files (exact names); `below` the
/// names of its wildcard drop-in (each with everything under it); `top`
/// how many names to keep (0: none, and no name is kept at all).
pub fn turned_away(text: &str, hosts_files: &[&str], below: &HashSet<&str>, top: usize) -> TurnedAway {
    let mut seen = TurnedAway::default();
    let mut names: BTreeMap<&str, u64> = BTreeMap::new();
    let from_files: Vec<String> = hosts_files.iter().map(|file| format!("{file} ")).collect();
    for line in text.lines() {
        seen.lines += 1;
        let name = if let Some(rest) = from_files.iter().find_map(|from| line.strip_prefix(from.as_str())) {
            rest.split_whitespace().next()
        } else if let Some(rest) = line.strip_prefix("config ").and_then(|r| r.strip_suffix(" is NXDOMAIN")) {
            Some(rest).filter(|name| under_any(name, below))
        } else {
            None
        };
        if let Some(name) = name {
            seen.questions += 1;
            if top > 0 {
                *names.entry(name).or_default() += 1;
            }
        }
    }
    let mut ranked: Vec<(String, u64)> = names.into_iter().map(|(name, count)| (name.to_string(), count)).collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked.truncate(top);
    seen.top = ranked;
    seen
}

/// Is `name` one of `below`, or under one of them (`x.tracker.example`
/// under `tracker.example`)? Walks up the name's labels.
fn under_any(name: &str, below: &HashSet<&str>) -> bool {
    let mut rest = name;
    loop {
        if below.contains(rest) {
            return true;
        }
        match rest.split_once('.') {
            Some((_, parent)) => rest = parent,
            None => return false,
        }
    }
}

/// The names a wildcard drop-in blocks: every name in its `local=/a/b/`
/// lines.
pub fn local_names(text: &str) -> HashSet<&str> {
    text.lines().filter_map(|l| l.strip_prefix("local=/")).flat_map(|l| l.split('/')).filter(|n| !n.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthetic, in the shape dnsmasq 2.90 writes with `log-queries`
    /// (`journalctl -o cat`): to be confirmed on the board.
    const TODAY: &str = include_str!("../../fixtures/board/journalctl-dnsmasq-today.txt");

    #[test]
    fn only_the_blocklists_answers_count_and_no_device_is_kept() {
        let below = local_names("# x\nlocal=/tracker.example/ads.example.org/\n");
        let seen = turned_away(TODAY, &["/etc/wick/dnsmasq/hosts.d/blocklist"], &below, 0);
        assert_eq!(seen.questions, 5, "two from the hosts file, three under wildcard names; home.arpa's NXDOMAIN is not the blocklist's");
        assert!(seen.top.is_empty(), "no name is kept unless the owner asked");
        let ranked = turned_away(TODAY, &["/etc/wick/dnsmasq/hosts.d/blocklist"], &below, 2);
        assert_eq!(ranked.top, [("ads.example.com".to_string(), 2), ("x.tracker.example".to_string(), 2)], "most first, then by name");
        assert!(ranked.top.iter().all(|(name, _)| !name.contains("10.77.0")), "never a device's address");
    }

    #[test]
    fn a_name_counts_under_a_wildcard_name_only_on_a_label_boundary() {
        let below = local_names("local=/tracker.example/\n");
        assert!(under_any("tracker.example", &below) && under_any("a.b.tracker.example", &below));
        assert!(!under_any("notracker.example", &below) && !under_any("example", &below));
    }
}
