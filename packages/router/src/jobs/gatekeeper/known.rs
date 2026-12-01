//! Known-bad address lists: well-known lists of networks the gatekeeper
//! can turn away, chosen by a switch instead of a typed address.
//!
//! In plain words: a few groups watch the internet for networks that were
//! stolen or handed to criminals, and publish the list every day. The
//! Spamhaus DROP lists ("Don't Route Or Peer") are the best known: no home
//! has a reason to talk to those networks, in or out. This file is the
//! shelf: each list's keeper, address, format, usual size, licence and how
//! often it may be fetched. A chosen list becomes one of the gatekeeper's
//! downloaded address lists under its own name (the list's id), turned away
//! through the uplink both ways, with the same download checks as any other
//! (HTTPS only, size and time caps, a staging file, every line checked, the
//! list in use kept until the new one passed).
//!
//! Lists looked at and left out, and why, are in `docs/manual/gatekeeper.md`
//! ("Known address lists"): FireHOL level 1 holds the private ranges a home
//! uses (the lock-out check would refuse it), abuse.ch's feeds now need a
//! personal key or were empty, DShield's block list is not one network per
//! line.
//!
//! Expert terms: IP reputation feeds, hijacked-prefix filtering (Spamhaus
//! DROP and DROPv6), filtering at the edge in both directions.

use serde::{Deserialize, Serialize};

use super::rules::{Feed, ListUrl};
use crate::firewall::Label;

/// One well-known address list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KnownList {
    /// Its name as an address list (`spamhaus-drop`), and its settings name.
    pub id: &'static str,
    /// The form key of its toggle: `known_spamhaus_drop`.
    pub key: &'static str,
    pub title: &'static str,
    pub maintainer: &'static str,
    /// Its terms, as its keeper states them (checked 2026-12-01).
    pub licence: &'static str,
    pub url: &'static str,
    /// What its lines look like.
    pub format: &'static str,
    /// How many networks it held when checked, and its size in KiB.
    pub typical_entries: u32,
    pub typical_kib: u32,
    /// The fewest hours between two downloads its keeper allows: a fetch
    /// sooner than this is refused, so the router is never the one that
    /// gets the home's address blocked by the keeper.
    pub hours_apart: u64,
}

pub const SPAMHAUS_DROP: KnownList = KnownList {
    id: "spamhaus-drop",
    key: "known_spamhaus_drop",
    title: "Spamhaus DROP (IPv4): stolen and criminal networks",
    maintainer: "The Spamhaus Project (spamhaus.org)",
    licence: "free for everyone, any size or kind of user, with credit to The Spamhaus Project; keep its copyright line with the data; download at most once a day, never twice within an hour (its DROP page and FAQ)",
    url: "https://www.spamhaus.org/drop/drop.txt",
    format: "one IPv4 network per line, \"; SBL...\" after it; lines starting with ; are comments",
    typical_entries: 1_756,
    typical_kib: 46,
    hours_apart: 1,
};

pub const SPAMHAUS_DROP_V6: KnownList = KnownList {
    id: "spamhaus-dropv6",
    key: "known_spamhaus_dropv6",
    title: "Spamhaus DROPv6 (IPv6): stolen and criminal networks",
    maintainer: "The Spamhaus Project (spamhaus.org)",
    licence: SPAMHAUS_DROP.licence,
    url: "https://www.spamhaus.org/drop/dropv6.txt",
    format: "one IPv6 network per line, \"; SBL...\" after it; lines starting with ; are comments",
    typical_entries: 90,
    typical_kib: 3,
    hours_apart: 1,
};

/// The lists this page offers. None is on by default.
pub const KNOWN: &[KnownList] = &[SPAMHAUS_DROP, SPAMHAUS_DROP_V6];

impl KnownList {
    /// Its name as an address list.
    pub fn label(&self) -> Option<Label> {
        Label::parse(self.id).ok()
    }

    /// The download it becomes: the same pipeline as a list the owner names.
    pub fn feed(&self) -> Option<Feed> {
        Some(Feed { name: Label::parse(self.id).ok()?, url: ListUrl::parse(self.url).ok()? })
    }
}

/// A known list the owner turned on, by id. Only ids in [`KNOWN`] read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct KnownChoice(String);

impl KnownChoice {
    pub fn of(list: &KnownList) -> KnownChoice {
        KnownChoice(list.id.to_string())
    }

    pub fn list(&self) -> Option<&'static KnownList> {
        KNOWN.iter().find(|l| l.id == self.0)
    }
}

impl TryFrom<String> for KnownChoice {
    type Error = String;
    fn try_from(id: String) -> Result<KnownChoice, String> {
        if KNOWN.iter().any(|l| l.id == id) {
            Ok(KnownChoice(id))
        } else {
            Err(format!("\"{}\" is not a known list this page offers.", wick_core::plan::shown(&id, wick_core::plan::ECHO_MOST)))
        }
    }
}

impl From<KnownChoice> for String {
    fn from(choice: KnownChoice) -> String {
        choice.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_known_list_is_a_downloadable_list_under_its_own_name() {
        for list in KNOWN {
            let feed = list.feed().unwrap_or_else(|| panic!("{}", list.id));
            assert_eq!(feed.download(), format!("/var/lib/wick-gatekeeper/{}.download", list.id));
            assert_eq!(feed.url.host(), "www.spamhaus.org");
            assert_eq!(list.key, format!("known_{}", list.id.replace('-', "_")));
            assert!(list.hours_apart >= 1);
        }
    }

    #[test]
    fn spamhaus_lines_read_with_their_comments() {
        let text = "; Spamhaus DROP List 2026/12/01 - (c) 2026 The Spamhaus Project SLU\n; https://www.spamhaus.org/drop/drop.txt\n1.10.16.0/20 ; SBL256894\n223.254.0.0/16 ; SBL212803\n; EOF\n";
        assert_eq!(super::super::rules::read_download(text).map(|l| l.len()), Ok(2));
        let v6 = "; Spamhaus IPv6 DROP List\n2001:678:254::/48 ; SBL697648\n; EOF\n";
        assert_eq!(super::super::rules::read_download(v6).map(|l| l.len()), Ok(1));
    }
}
