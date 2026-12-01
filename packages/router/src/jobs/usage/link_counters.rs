//! The link-counters way of counting usage: the counters every connection
//! already has.
//!
//! What it reads: `ip -j -s link` (each interface's 64-bit byte counters
//! since it came up) and the roads to the internet (which connection is the
//! uplink). It writes nothing, needs only `ip`, and cannot count devices:
//! turning on "Count each device" is refused with this way, which points at
//! the nft-counters way.
//!
//! Like the other way, it also reads the connection table and the monthly
//! history, and adds a snapshot when asked (`super::more_looks`,
//! `super::snapshot_step`).
//!
//! It never counts as "running" on its own (it runs nothing), so on first
//! start a machine with nftables adopts the nft-counters way instead, which
//! shows the same links and can count devices too.

use wick_core::{Allow, Answers, Change, Look, Need, Plan, Problem, Thing, Way, WayAbout};

use super::{links_from, Seen, Settings, Usage};
use crate::programs::{conntrack, ip, wickd};

/// What both ways may change: the history, through `wickd usage-snapshot`.
pub const SNAPSHOT_CHANGES: [Change; 2] = [
    Change::low(wickd::SNAPSHOT, "adds every connection's counters to the monthly history; nothing anyone uses changes"),
    Change::low(Allow::File { path: wickd::HISTORY_FILE }, "the monthly history, which only this page reads"),
];

pub const WAY: WayAbout = WayAbout {
    job: "usage",
    id: "link-counters",
    title: "Connection counters (ip -s link)",
    trade_off: "Free and always there, and changes nothing; counts per connection only, never per device.",
    reads: &[ip::READ_LINK_STATS, ip::READ_ROUTES_V4, ip::READ_ROUTES_V6, conntrack::READ_COUNT, conntrack::READ_MAX, conntrack::READ_LIST],
    changes: &SNAPSHOT_CHANGES,
    needs: &[Need { thing: Thing::Program("ip"), why: "reads each connection's counters", install: "apt install iproute2" }],
    source: file!(),
};

pub struct LinkCounters;

impl Way<Usage> for LinkCounters {
    type Own = ();
    type Facts = ();
    // It changes nothing on the machine, so taking the job runs only the
    // other way's stop; handing it on runs only the other way's start.
    const HANDOVER: bool = true;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, settings: &Settings, _own: &(), _seen: &Seen, _facts: &()) -> Vec<Look> {
        let mut looks = vec![ip::link_stats(), ip::routes_v4(), ip::routes_v6()];
        looks.extend(super::more_looks(settings));
        looks
    }

    fn see(&self, settings: &Settings, _own: &(), answers: &Answers) -> (Seen, ()) {
        let mut seen = see_links(answers, "ip -j -s link, ip -j route, the connection table and the history");
        super::see_more(&mut seen, settings, answers);
        (seen, ())
    }

    fn adopt(&self, seen: &Seen, _facts: &()) -> (Settings, ()) {
        (Settings { networks: home_networks(seen), ..Settings::default() }, ())
    }

    fn check(&self, _old: &Settings, new: &Settings, _own: &(), _seen: &Seen, _facts: &()) -> Vec<Problem> {
        if new.count_devices {
            return vec![Problem::about(
                "count_devices",
                "This way counts per connection only. Counting each device needs the nft-counters way (nftables): choose \"Per-device counters\" under Way (Advanced details), or turn Count each device off.",
            )];
        }
        Vec::new()
    }

    fn plan(&self, _old: &Settings, new: &Settings, _own: &(), _seen: &Seen, _facts: &()) -> Plan {
        // Reading counters changes nothing on the machine; a snapshot, when
        // asked for, adds to the history.
        Plan::new(super::snapshot_step(new).into_iter().collect())
    }
}

/// The links and the uplink, as both ways read them.
pub fn see_links(answers: &Answers, source: &str) -> Seen {
    let mut seen = Seen { source: source.to_string(), ..Seen::default() };
    match answers.text(&ip::link_stats()).map(ip::parse_link_stats) {
        Some(Ok(stats)) => seen.links = links_from(&stats),
        Some(Err(why)) => seen.notes.push(why),
        None => seen.notes.push("The connections' counters could not be read (ip -j -s link).".into()),
    }
    let mut routes = Vec::new();
    for (look, ipv6) in [(ip::routes_v4(), false), (ip::routes_v6(), true)] {
        if let Some(Ok(more)) = answers.text(&look).map(|t| ip::parse_routes(t, ipv6)) {
            routes.extend(more);
        }
    }
    seen.uplinks_now = ip::uplinks(&routes);
    seen
}

/// The home network to count on first start: the board's home bridge
/// ([`crate::programs::nmcli::HOME_BRIDGE`]), when it exists.
pub fn home_networks(seen: &Seen) -> Vec<crate::net::IfName> {
    let home = crate::programs::nmcli::HOME_BRIDGE;
    seen.links.iter().filter(|l| l.name == home).filter_map(|l| crate::net::IfName::parse(&l.name).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;

    /// A machine without nftables: only this way can run.
    fn concept() -> Concept {
        let board = Simulated::new().without(Thing::Program("nft"));
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| board.look(way, look));
        concept
    }

    #[test]
    fn without_nftables_the_links_are_still_counted() {
        let concept = concept();
        assert_eq!(concept.way().map(|w| w.id), Some("link-counters"));
        let text = concept.page().labels().join("\n");
        assert!(text.contains("wlx020000000a90") && text.contains("750.4 MB"));
    }

    #[test]
    fn counting_devices_is_refused_and_points_at_the_other_way() {
        let proposal = concept().propose(&[("count_devices".to_string(), "on".to_string())]);
        assert!(proposal.problems().iter().any(|p| p.says.contains("needs the nft-counters way")));
    }

    #[test]
    fn nothing_ever_runs() {
        let proposal = concept().propose(&[("count_devices".to_string(), "off".to_string())]);
        assert!(proposal.is_ready() && proposal.plan().is_empty());
    }
}
