//! The routed way of running the home networks: the main home network as a
//! plain routed bridge, out of NetworkManager's shared mode.
//!
//! In plain words: in shared mode NetworkManager does four things for the
//! home street at once: it lends the addresses, answers the names, shares
//! the uplink's address, and turns away every new connection into the
//! street from outside. That last one is why no door to a home device can
//! ever open. This way keeps the same bridge, `br-wick`, with the same
//! address, 10.77.0.1/24, but tells NetworkManager it is a plain bridge
//! (`ipv4.method manual`): NetworkManager stops all four, and wick's own
//! pieces do the first three: the address pool's dnsmasq of its own lends
//! (and, after its next plan, answers names), and wick's own table shares
//! the uplink. Nothing turns new connections away but the gatekeeper and
//! door forwarding, which the owner controls (round-3 judging, NW3-01).
//!
//! **Before it**: this way's checks refuse to leave shared mode until both
//! of wick's pieces run, read as machine facts (jobs never read each
//! other's settings, A23): the address pool's own unit runs on the bridge
//! (`systemctl show ... wick-dnsmasq@br-wick.service`), and a table other
//! than NetworkManager's shares the bridge's network (`nft -j list
//! ruleset`). The page leads through them in order.
//!
//! **What it plans**: one step that sets `ipv4.method manual` on `wick-lan`,
//! brings the bridge up again, restarts its access points and the pool's
//! dnsmasq (bound to the old bridge), and keeps IPv4 forwarding on at boot
//! (`/etc/sysctl.d/90-wick-home-routed.conf`; shared mode turned it on, and
//! no longer does once nothing is shared), setting it now only if it is
//! off. Undo puts `shared` back the same way. Every other change (the main
//! address, the other networks, VLAN ports) is the shared way's own steps
//! ([`super::nm_bridge::steps_for`]): the other networks stay in shared
//! mode.
//!
//! **Handing over** ([`Way::HANDOVER`]): with the shared way, by the main
//! profile's method, which each way's plan sets to its own; both stops are
//! empty. So the handover to this way is its usual plan, and back is the
//! shared way's.
//!
//! What it changes for people, said on the plan: names on the bridge wait
//! for the address pool's next plan (NetworkManager's dnsmasq goes with
//! shared mode), and Name lookup's own settings no longer apply there, nor
//! IPv6 announcements made by NetworkManager's dnsmasq.
//!
//! **To verify on the board** (NetworkManager 1.46): that `ipv4.method
//! manual` on an active bridge removes `table ip nm-shared-br-wick` and
//! NetworkManager's dnsmasq for it, keeps the bridge's ports (hostapd's
//! radio is restarted anyway), and leaves `net.ipv4.ip_forward` at 1.

use wick_core::{Allow, Answer, Answers, Change, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::nm_bridge::{self, NmBridge, Own};
use super::{HomeNetwork, Seen, Settings};
use crate::programs::{dnsmasq, hostapd, ip, iw, nft, nmcli};

/// NetworkManager's IPv4 method for a plain routed bridge.
pub const MANUAL: &str = "manual";

/// Where Linux says whether it forwards IPv4 between connections.
const FORWARDING_NOW: &str = "/proc/sys/net/ipv4/ip_forward";

/// The drop-in that keeps forwarding on at every boot.
const FORWARDING_DROP_IN: &str = "/etc/sysctl.d/90-wick-home-routed.conf";

pub const WAY: WayAbout = WayAbout {
    job: "home-network",
    id: "nm-routed",
    title: "NetworkManager bridges, routed (wick lends and shares)",
    trade_off: "The main home network is a plain routed bridge, so doors, the DMZ, one-to-one addresses and tunnels to home devices work, and wick's own pool and table do what NetworkManager did; it needs both of them running first, names wait for the pool's next plan, and Name lookup's own settings do not reach this bridge until Name lookup has a way for it.",
    reads: &[
        nmcli::READ_HOME,
        nmcli::READ_LIST,
        nmcli::READ_VLAN,
        nmcli::READ_PARENT,
        nmcli::READ_DEVICE_LIST,
        ip::READ_ADDRESSES,
        ip::READ_ROUTES_V4,
        iw::READ_DEVICES,
        dnsmasq::READ_FIXED_ADDRESSES,
        dnsmasq::READ_OLD_FIXED_ADDRESSES,
        dnsmasq::READ_OWN_FIXED_ADDRESSES,
        dnsmasq::READ_POOL_UNIT,
        dnsmasq::READ_IPV6_DROP_IN,
        nft::READ_RULESET,
        Allow::File { path: FORWARDING_NOW },
    ],
    changes: &[
        nmcli::SET_HOME_METHOD,
        Change::high(
            Allow::Program { program: "nmcli", args: &["connection", "modify", "*", "ipv4.addresses", "?", "bridge.stp", "*"] },
            "changes the router's home address or loop protection: every device must ask for a new address",
        ),
        nmcli::BRING_UP,
        hostapd::RESTART,
        dnsmasq::RESTART_POOL_UNIT,
        nmcli::ADD_NETWORK,
        nmcli::CHANGE_NETWORK,
        nmcli::REMOVE_NETWORK,
        nmcli::ADD_VLAN,
        nmcli::REMOVE_VLAN,
        Change::high(
            Allow::File { path: FORWARDING_DROP_IN },
            "keeps the router passing traffic between the home network and the uplink at every boot",
        ),
        Change::high(
            Allow::Program { program: "sysctl", args: &["-w", "net.ipv4.ip_forward=*"] },
            "turns passing traffic between the home network and the uplink on now (off cuts the home off the internet)",
        ),
    ],
    needs: &[Need { thing: Thing::Program("nmcli"), why: "drives NetworkManager, which runs the bridges", install: "apt install network-manager" }],
    source: file!(),
};

pub struct Routed;

/// What only this way needs from the machine: the shared way's facts (the
/// same profiles), and whether Linux forwards IPv4 now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub bridge: nm_bridge::Facts,
    /// `/proc/sys/net/ipv4/ip_forward` says 1; `None` when unread.
    pub forwarding: Option<bool>,
}

impl Way<HomeNetwork> for Routed {
    type Own = Own;
    type Facts = Facts;
    const HANDOVER: bool = true;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, settings: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Vec<Look> {
        let mut looks = NmBridge.looks(settings, own, seen, &facts.bridge);
        looks.push(Look::file(FORWARDING_NOW));
        looks
    }

    fn see(&self, settings: &Settings, own: &Own, answers: &Answers) -> (Seen, Facts) {
        let (seen, bridge) = NmBridge.see(settings, own, answers);
        let forwarding = match answers.get(&Look::file(FORWARDING_NOW)) {
            Some(Answer::Text(text)) => Some(text.trim() == "1"),
            _ => None,
        };
        (seen, Facts { bridge, forwarding })
    }

    /// A positive claim from the main profile (A32): it is a plain routed
    /// bridge.
    fn in_use(&self, seen: &Seen, _facts: &Facts) -> bool {
        seen.bridge.is_some() && seen.address.is_some() && seen.method.as_deref() == Some(MANUAL)
    }

    fn adopt(&self, seen: &Seen, facts: &Facts) -> (Settings, Own) {
        NmBridge.adopt(seen, &facts.bridge)
    }

    fn check(&self, _old: &Settings, new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Vec<Problem> {
        let mut problems = nm_bridge::bridge_problems(new, own, seen, &facts.bridge);
        if seen.method.as_deref() != Some(MANUAL) {
            problems.extend(leaving_problems(own, seen));
        }
        problems
    }

    fn plan(&self, _old: &Settings, new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Plan {
        let mut steps = Vec::new();
        if let Some(step) = nm_bridge::method_step(MANUAL, own, seen, &facts.bridge) {
            steps.push(keep_forwarding(step, facts).notice(leaving_notice(seen)));
        }
        steps.extend(nm_bridge::steps_for(new, own, seen, &facts.bridge));
        Plan::new(steps)
    }
}

/// Why the home network cannot leave shared mode yet: the two pieces that
/// take over from NetworkManager must run first, read from the machine.
fn leaving_problems(own: &Own, seen: &Seen) -> Vec<Problem> {
    let bridge = seen.bridge.clone().unwrap_or_default();
    let mut problems = Vec::new();
    if own.profile() != nmcli::HOME_PROFILE {
        problems.push(Problem::general(format!("Only the home profile wick makes ({}) leaves shared mode this way.", nmcli::HOME_PROFILE)));
    }
    if seen.own_pool_runs != Some(true) {
        problems.push(Problem::general(format!(
            "Step 1 first: the address pool must lend on {bridge} with dnsmasq of its own (Address pool, Way), or devices would get no address once NetworkManager stops lending."
        )));
    }
    match seen.shared_elsewhere {
        Some(true) => {}
        Some(false) => problems.push(Problem::general(format!(
            "Step 2 first: address sharing must share {bridge} with wick's own table (Address sharing, Way), or the home would lose the internet once NetworkManager stops sharing."
        ))),
        None => problems.push(Problem::general(
            "Whether another table shares the home network is not known: the running firewall rules could not be read. Nothing is planned until they can.",
        )),
    }
    problems
}

/// Forwarding: kept on at every boot by a drop-in, and turned on now when
/// it is off (undo turns it off again only then).
fn keep_forwarding(step: Step, facts: &Facts) -> Step {
    let mut step = step.run(Command::write_file(
        FORWARDING_DROP_IN,
        "# Written by wick-router (home network, routed way): the router passes traffic between its networks and the uplink.\nnet.ipv4.ip_forward = 1\n",
    ));
    if facts.forwarding != Some(true) {
        step = step
            .run(Command::program("sysctl", &["-w", "net.ipv4.ip_forward=1"]))
            .undo(Command::program("sysctl", &["-w", "net.ipv4.ip_forward=0"]));
    }
    step
}

/// What people notice when the home network leaves shared mode.
fn leaving_notice(seen: &Seen) -> String {
    let bridge = seen.bridge.clone().unwrap_or_default();
    format!(
        "The home network restarts: every device drops for a few seconds, Wi-Fi devices too. NetworkManager stops lending, answering names, sharing and turning new connections away on {bridge}; wick's dnsmasq goes on lending and wick's table sharing. Names on {bridge} stop until you plan the address pool once more (its dnsmasq then answers them, passing them to the router's own resolver); Name lookup's own settings and IPv6 announcements made by NetworkManager's dnsmasq do not reach this bridge any more. Without Keep in time, all of it goes back."
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::{Impact, Proposal};

    /// The board's answers, with the pool's own dnsmasq running on
    /// `br-wick` when `pool`, wick's table sharing it when `table`, and the
    /// home profile in `method`.
    fn board(pool: bool, table: bool, method: &'static str) -> impl FnMut(&WayAbout, &Look) -> Answer {
        move |way, look| {
            let board = Simulated::new();
            if look == &dnsmasq::pool_unit_state("br-wick") {
                return Answer::Text(if pool { "active\n" } else { "inactive\n" }.into());
            }
            if look == &Look::file(FORWARDING_NOW) {
                return Answer::Text("1\n".into());
            }
            if look == &nft::ruleset() && table {
                let recorded = crate::programs::fixture("nft-ruleset.json");
                let ours = r#"{"table": {"family": "inet", "name": "wick_nat", "handle": 90}},
                    {"chain": {"family": "inet", "table": "wick_nat", "name": "srcnat", "handle": 1, "type": "nat", "hook": "postrouting", "prio": 100, "policy": "accept"}},
                    {"rule": {"family": "inet", "table": "wick_nat", "chain": "srcnat", "handle": 2, "comment": "home devices share the uplink's address", "expr": [{"match": {"op": "==", "left": {"meta": {"key": "iifname"}}, "right": "br-wick"}}, {"masquerade": null}]}},"#;
                return Answer::Text(recorded.replacen('[', &format!("[{ours}"), 1));
            }
            if look == &nmcli::show(nmcli::HOME_FIELDS, nmcli::HOME_PROFILE) {
                let recorded = crate::programs::fixture("nmcli-wick-lan-more.txt");
                return Answer::Text(recorded.replace("ipv4.method:shared", &format!("ipv4.method:{method}")));
            }
            board.look(way, look)
        }
    }

    fn held(pool: bool, table: bool, method: &'static str) -> Concept {
        let sim = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| sim.has(thing));
        concept.adopt(&mut board(pool, table, method));
        concept.look(&mut board(pool, table, method));
        concept
    }

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        concept.propose(&typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>())
    }

    fn says(proposal: &Proposal) -> String {
        proposal.problems().iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" | ")
    }

    #[test]
    fn on_the_recorded_board_the_routed_way_is_offered_and_refused_until_the_pool_and_the_table_run() {
        let concept = held(false, false, "shared");
        assert_eq!(concept.way().map(|w| w.id), Some("nm-bridge"), "the board's home network is shared");
        let refused = propose(&concept, &[("way", "nm-routed")]);
        assert!(!refused.is_ready());
        assert!(says(&refused).contains("Step 1 first") && says(&refused).contains("Step 2 first"), "{}", says(&refused));
        let page = concept.page().labels().join("\n");
        assert!(page.contains("Out of NetworkManager's shared mode") && page.contains("It is refused until steps 1 and 2 run"), "{page}");
        let half = held(true, false, "shared");
        let still = propose(&half, &[("way", "nm-routed")]);
        assert!(!says(&still).contains("Step 1 first") && says(&still).contains("Step 2 first"), "{}", says(&still));
    }

    #[test]
    fn with_the_pool_and_the_table_running_leaving_shared_mode_is_one_step_that_keeps_the_address_and_forwarding() {
        let concept = held(true, true, "shared");
        let proposal = propose(&concept, &[("way", "nm-routed")]);
        assert!(proposal.is_ready(), "{}", says(&proposal));
        assert_eq!((proposal.way().map(|w| w.id), proposal.impact()), (Some("nm-routed"), Impact::High));
        assert_eq!(proposal.plan().steps.len(), 1, "the shared way has nothing to stop: {:?}", proposal.plan().steps);
        let shown: Vec<String> = proposal.plan().steps[0].commands.iter().map(Command::short).collect();
        assert_eq!(
            shown,
            [
                "nmcli connection modify wick-lan ipv4.method manual",
                "nmcli connection up wick-lan",
                "systemctl restart hostapd@wlp3s0.service",
                "systemctl restart wick-dnsmasq@br-wick.service",
                "write /etc/sysctl.d/90-wick-home-routed.conf (2 lines)",
            ]
        );
        let undo: Vec<String> = proposal.plan().steps[0].undo.iter().map(Command::shown).collect();
        assert_eq!(undo[0], "nmcli connection modify wick-lan ipv4.method shared", "undo puts shared mode back");
        let notice = proposal.plan().steps[0].notice.clone().unwrap_or_default();
        assert!(notice.contains("Names on br-wick stop until you plan the address pool once more"), "{notice}");
        assert!(!shown.iter().any(|c| c.contains("ipv4.addresses")), "br-wick keeps 10.77.0.1/24 and its leases");
    }

    #[test]
    fn a_routed_bridge_is_this_ways_and_handing_back_is_the_shared_ways_usual_plan() {
        let concept = held(true, true, "manual");
        assert_eq!(concept.way().map(|w| w.id), Some("nm-routed"));
        assert_eq!(concept.way_note(), None, "only one way says it runs");
        assert!(propose(&concept, &[("address", "10.77.0.1/24")]).plan().is_empty(), "nothing changed, nothing to run");
        let back = propose(&concept, &[("way", "nm-bridge")]);
        assert!(back.is_ready(), "{}", says(&back));
        let shown: Vec<String> = back.plan().steps.iter().flat_map(|s| s.commands.iter().map(Command::short)).collect();
        assert_eq!(shown[0], "nmcli connection modify wick-lan ipv4.method shared");
    }
}
