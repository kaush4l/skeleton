//! The NetworkManager way of sharing the address: what shared mode already
//! does, shown and never changed.
//!
//! On the board, the home network's profile (`wick-lan`, bridge `br-wick`)
//! is in NetworkManager's "shared" mode. For it, NetworkManager 1.46 keeps
//! its own nftables table, `table ip nm-shared-br-wick`
//! (`src/core/nm-firewall-utils.c`), whose `nat_postrouting` chain says
//! `ip saddr 10.77.0.0/24 ip daddr != 10.77.0.0/24 masquerade`: every
//! device on the home network shares whatever address the packet leaves
//! with. The same table refuses forwarded traffic into and out of the bridge
//! that does not belong to it.
//!
//! What it reads: the running ruleset (to find `nm-shared-<connection>`
//! tables with a masquerade rule), the connections and roads, and how long
//! Linux remembers conversations. It writes nothing: **NetworkManager does
//! this.** Any change is refused with that sentence: to choose for yourself,
//! the wick-table way does it, which needs the home network out of shared
//! mode first (a handover between these two ways is not written yet).

use wick_core::{Answers, Look, Need, Plan, Problem, Thing, Way, WayAbout};

use super::{machine_looks, see_machine, AddressSharing, Seen, Settings, TCP_ESTABLISHED_FILE, UDP_FILE, UDP_STREAM_FILE};
use crate::net::IfName;
use crate::programs::{ip, nft};

pub const WAY: WayAbout = WayAbout {
    job: "address-sharing",
    id: "nm-shared",
    title: "NetworkManager shared mode",
    trade_off: "Nothing to write: NetworkManager shares each network it runs in shared mode, by itself; nothing here can change it, and it never fixes the packet size.",
    reads: &[
        nft::READ_RULESET,
        ip::READ_ADDRESSES,
        ip::READ_ROUTES_V4,
        ip::READ_ROUTES_V6,
        wick_core::Allow::File { path: TCP_ESTABLISHED_FILE },
        wick_core::Allow::File { path: UDP_FILE },
        wick_core::Allow::File { path: UDP_STREAM_FILE },
    ],
    changes: &[],
    needs: &[
        Need { thing: Thing::Program("nmcli"), why: "is NetworkManager, which does the sharing", install: "apt install network-manager" },
        Need { thing: Thing::Program("nft"), why: "reads the rule NetworkManager made", install: "apt install nftables" },
    ],
    source: file!(),
};

/// The table NetworkManager keeps for a shared connection starts so.
const TABLE_PREFIX: &str = "nm-shared-";

pub struct NmShared;

/// What only this way knows: the connections NetworkManager shares now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    pub shared: Vec<IfName>,
}

impl Way<AddressSharing> for NmShared {
    type Own = ();
    type Facts = Facts;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, _own: &(), _seen: &Seen, _facts: &Facts) -> Vec<Look> {
        machine_looks()
    }

    fn see(&self, _settings: &Settings, _own: &(), answers: &Answers) -> (Seen, Facts) {
        let seen = see_machine(answers, "the rules NetworkManager's shared mode made (nft -j list ruleset), ip -j addr and route");
        let mut facts = Facts::default();
        for found in seen.ruleset.iter().flat_map(|r| r.masquerades()) {
            let shared = found.table.strip_prefix(TABLE_PREFIX).and_then(|name| IfName::parse(name).ok());
            if let Some(name) = shared.filter(|n| !facts.shared.contains(n)) {
                facts.shared.push(name);
            }
        }
        (seen, facts)
    }

    fn in_use(&self, _seen: &Seen, facts: &Facts) -> bool {
        !facts.shared.is_empty()
    }

    fn adopt(&self, _seen: &Seen, facts: &Facts) -> (Settings, ()) {
        (Settings { share: !facts.shared.is_empty(), networks: facts.shared.clone(), ..Settings::default() }, ())
    }

    fn check(&self, _old: &Settings, new: &Settings, _own: &(), seen: &Seen, facts: &Facts) -> Vec<Problem> {
        if seen.ruleset.is_none() {
            // What NetworkManager shares is read from its rules; unread, it
            // is not known, and nothing is concluded from it (BD-05).
            return vec![Problem::general(
                "What NetworkManager's shared mode shares is not known: the running firewall rules could not be read (nft -j list ruleset needs root). Nothing can be planned here until they can.",
            )];
        }
        let (as_is, ()) = self.adopt(&Seen::default(), facts);
        let mut wanted = new.networks.clone();
        let mut shared = as_is.networks.clone();
        wanted.sort();
        shared.sort();
        let nothing_more = new.snat.is_empty() && new.one_to_one.is_empty();
        if new.share == as_is.share && wanted == shared && !new.fix_packet_size && nothing_more {
            return Vec::new();
        }
        let now = if facts.shared.is_empty() {
            "it shares nothing now".to_string()
        } else {
            format!("it shares {} and nothing else, and never fixes the packet size", crate::firewall::names_text(&facts.shared))
        };
        vec![Problem::general(format!(
            "NetworkManager does this: {now}. Its rules are its own and not wick's to change. To choose for yourself, the wick-table way does it, which needs the home network out of shared mode first (a handover between these two ways is not written yet)."
        ))]
    }

    fn plan(&self, _old: &Settings, _new: &Settings, _own: &(), _seen: &Seen, _facts: &Facts) -> Plan {
        // NetworkManager does this: nothing for wick to run. Every change
        // was refused in `check`.
        Plan::empty()
    }
}

#[cfg(test)]
mod tests {
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::Proposal;

    fn adopted() -> Concept {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| board.look(way, look));
        concept
    }

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        concept.propose(&typed)
    }

    #[test]
    fn the_board_adopts_networkmanagers_sharing_of_the_home_bridge() {
        let concept = adopted();
        assert_eq!(concept.way().map(|w| w.id), Some("nm-shared"));
        let settings = concept.settings();
        assert!(settings.contains("\"share\": true") && settings.contains("\"br-wick\""), "{settings}");
        let page = concept.page().labels().join("\n");
        assert!(page.contains("NetworkManager's shared mode") && page.contains("10.77.0.0/24"));
    }

    #[test]
    fn any_change_is_refused_because_networkmanager_does_this() {
        for typed in [[("share", "off")], [("fix_packet_size", "on")], [("networks", "br-wick br-lab")]] {
            let proposal = propose(&adopted(), &typed);
            assert!(proposal.problems().iter().any(|p| p.says.starts_with("NetworkManager does this: it shares br-wick")), "{typed:?}");
        }
    }

    #[test]
    fn nothing_changed_means_nothing_to_run() {
        let proposal = propose(&adopted(), &[("share", "on")]);
        assert!(proposal.is_ready() && proposal.plan().is_empty());
    }

    /// The board as the normal user sees it (round-2 board run): the rules
    /// need root, so `nft -j list ruleset` fails.
    fn without_root(way: &wick_core::WayAbout, look: &wick_core::Look) -> wick_core::Answer {
        if look == &crate::programs::nft::ruleset() {
            return wick_core::Answer::Failed("`nft -j list ruleset` failed (exit 1): Operation not permitted".into());
        }
        Simulated::new().look(way, look)
    }

    #[test]
    fn with_the_rules_unreadable_the_page_says_not_known_and_nothing_is_planned() {
        let mut concept = super::super::concept();
        concept.probe(&|_| true);
        concept.adopt(&mut without_root);
        concept.look(&mut without_root);
        let page = concept.page().labels().join("\n");
        assert!(page.contains("Who shares an address is not known") && !page.contains("nobody shares"), "{page}");
        let proposal = propose(&concept, &[("share", "on"), ("networks", "br-wick")]);
        assert!(proposal.problems().iter().any(|p| p.says.contains("shared mode shares is not known")), "{:?}", proposal.problems());
    }
}
