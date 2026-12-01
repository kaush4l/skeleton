//! The NetworkManager bridge way of running the home network: a bridge
//! profile in shared mode.
//!
//! On the board the home network is the NetworkManager profile `wick-lan`:
//! a bridge, `br-wick`, with the address 10.77.0.1/24, in "shared" mode, so
//! NetworkManager also runs dnsmasq for it (addresses and names) and shares
//! the uplink with it (NAT). hostapd puts the Wi-Fi radio `wlp3s0` into the
//! bridge itself.
//!
//! What only this way has: its own setting, the profile's name ([`Own`],
//! `wick-lan` unless `home-network.json` says otherwise), and its facts
//! ([`Facts`]: the profile's fields as read, the access points in the
//! bridge).
//!
//! What it reads: the profile's fields
//! (`nmcli -t -f connection.id,...,ipv6.addresses connection show wick-lan`),
//! `ip -j addr`, the IPv4 routes (which interface is the uplink), `iw dev`,
//! NetworkManager's device list, and the address pool's fixed-address file.
//!
//! What Apply does, as one step: `nmcli connection modify wick-lan
//! ipv4.addresses <address> bridge.stp <yes|no>`, `nmcli connection up
//! wick-lan`, and `systemctl restart hostapd@<radio>.service` for each access
//! point in the bridge (bringing the profile up can rebuild the bridge
//! without the radio). Undo sets both fields back as they were read and does
//! the same. Every device drops; a new address cuts this page off too.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use wick_core::{Allow, Answer, Answers, Change, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::{HomeNetwork, Member, Seen, Settings};
use crate::address_plan::{self, Prefix};
use crate::programs::{ip, iw, nmcli};

/// The profile the board's home network uses, when the settings name none.
const DEFAULT_PROFILE: &str = "wick-lan";

/// The address pool's fixed-address file (address_pool/nm_shared.rs). Read
/// only, so a new home address never strands a fixed address (A23: jobs
/// meet on the machine, never in each other's settings).
const POOL_FIXED_FILE: &str = "/etc/NetworkManager/dnsmasq-shared.d/wick-fixed-addresses.conf";

pub const WAY: WayAbout = WayAbout {
    job: "home-network",
    id: "nm-bridge",
    title: "NetworkManager bridge, shared mode",
    trade_off: "One setting gives the bridge, the address pool, local names and sharing the uplink, with nothing extra to install; NetworkManager chooses dnsmasq's options and its own NAT rules, and every change brings the whole bridge down and up (every device drops for a few seconds).",
    reads: &[nmcli::READ_HOME, nmcli::READ_DEVICE_LIST, ip::READ_ADDRESSES, ip::READ_ROUTES_V4, iw::READ_DEVICES, Allow::File { path: POOL_FIXED_FILE }],
    changes: &[
        Change::high(
            Allow::Program { program: "nmcli", args: &["connection", "modify", "*", "ipv4.addresses", "?", "bridge.stp", "*"] },
            "changes the router's home address or loop protection: every device must ask for a new address",
        ),
        Change::high(
            Allow::Program { program: "nmcli", args: &["connection", "up", "*"] },
            "restarts the home network: every device drops for a few seconds",
        ),
        Change::high(
            Allow::Program { program: "systemctl", args: &["restart", "hostapd@*.service"] },
            "restarts the access point: every Wi-Fi device drops and must rejoin",
        ),
    ],
    needs: &[Need { thing: Thing::Program("nmcli"), why: "drives NetworkManager, which runs the bridge", install: "apt install network-manager" }],
    source: file!(),
};

pub struct NmBridge;

/// This way's own setting: the home profile's name. Empty means `wick-lan`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Own {
    pub profile: String,
}

impl Own {
    fn profile(&self) -> &str {
        if self.profile.is_empty() {
            DEFAULT_PROFILE
        } else {
            &self.profile
        }
    }
}

/// What only this way needs from the machine.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// The profile's fields as NetworkManager printed them.
    pub fields: BTreeMap<String, String>,
    /// Access points that are ports of the bridge (restarted with it).
    pub access_points: Vec<String>,
}

impl Facts {
    /// The two fields this way changes, as read and checked, for undo.
    fn now(&self) -> Option<(Prefix, &'static str)> {
        let address = self.fields.get("ipv4.addresses")?.split(',').next().map(str::trim).and_then(|a| Prefix::parse(a).ok())?;
        let stp = match self.fields.get("bridge.stp").map(String::as_str) {
            Some("yes") => "yes",
            Some("no") => "no",
            _ => return None,
        };
        Some((address, stp))
    }
}

impl Way<HomeNetwork> for NmBridge {
    type Own = Own;
    type Facts = Facts;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, own: &Own, _seen: &Seen, _facts: &Facts) -> Vec<Look> {
        vec![
            nmcli::show(nmcli::HOME_FIELDS, own.profile()),
            nmcli::device_list(),
            ip::addresses(),
            ip::routes_v4(),
            iw::devices(),
            Look::file(POOL_FIXED_FILE),
        ]
    }

    fn see(&self, _settings: &Settings, own: &Own, answers: &Answers) -> (Seen, Facts) {
        let profile = own.profile();
        let mut seen =
            Seen { profile: Some(profile.to_string()), source: format!("NetworkManager profile {profile}, ip and iw"), ..Seen::default() };
        let mut facts = Facts::default();
        match answers.get(&nmcli::show(nmcli::HOME_FIELDS, profile)) {
            Some(Answer::Text(text)) => {
                facts.fields = nmcli::parse_fields(text);
                let get = |key: &str| facts.fields.get(key).cloned().unwrap_or_default();
                seen.bridge = Some(get("connection.interface-name")).filter(|b| crate::net::is_interface_name(b));
                seen.method = Some(get("ipv4.method")).filter(|m| !m.is_empty());
                seen.address = get("ipv4.addresses").split(',').next().and_then(|a| Prefix::parse(a.trim()).ok());
                seen.spanning_tree = match get("bridge.stp").as_str() {
                    "yes" => Some(true),
                    "no" => Some(false),
                    _ => None,
                };
            }
            Some(Answer::Failed(why)) => seen.notes.push(format!("The profile {profile} could not be read: {why}")),
            _ => {}
        }
        let interfaces = answers.text(&ip::addresses()).and_then(|t| ip::parse_interfaces(t).ok()).unwrap_or_default();
        let radios = answers.text(&iw::devices()).map(iw::parse_devices).unwrap_or_default();
        let devices = answers.text(&nmcli::device_list()).map(nmcli::parse_device_list).unwrap_or_default();
        if let Some(bridge) = &seen.bridge {
            facts.access_points = iw::access_points_in(bridge, &interfaces, &radios);
            seen.members = interfaces
                .iter()
                .filter(|i| i.master.as_deref() == Some(bridge.as_str()))
                .map(|i| Member {
                    interface: i.ifname.clone(),
                    kind: member_kind(&i.ifname, &radios, &devices),
                    state: i.operstate.clone().unwrap_or_default(),
                })
                .collect();
            let routes = answers.text(&ip::routes_v4()).and_then(|t| ip::parse_routes(t, false).ok()).unwrap_or_default();
            let uplink =
                routes.iter().find(|r| r.dst == "default" && r.table() == "main" && r.kind() == "unicast").and_then(|r| r.dev.clone());
            let mut named = vec![(bridge.clone(), "the home network".to_string())];
            named.extend(uplink.map(|u| (u, "the uplink".to_string())));
            seen.claims = address_plan::seen_claims(&interfaces, &named);
        }
        match answers.get(&Look::file(POOL_FIXED_FILE)) {
            Some(Answer::Text(text)) => seen.fixed_addresses = fixed_addresses(text),
            Some(Answer::Failed(why)) => seen.notes.push(format!("The address pool's fixed-address file could not be read: {why}")),
            _ => {}
        }
        (seen, facts)
    }

    fn in_use(&self, seen: &Seen, _facts: &Facts) -> bool {
        seen.bridge.is_some() && seen.address.is_some()
    }

    fn adopt(&self, seen: &Seen, _facts: &Facts) -> (Settings, Own) {
        let settings = Settings { address: seen.address, spanning_tree: seen.spanning_tree.unwrap_or(false), tuning: Default::default() };
        (settings, Own { profile: DEFAULT_PROFILE.to_string() })
    }

    fn check(&self, _old: &Settings, _new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Vec<Problem> {
        if !crate::net::is_interface_name(own.profile()) {
            return vec![Problem::general("The profile name in home-network.json (way_settings) must be a plain name like wick-lan.")];
        }
        if seen.bridge.is_none() {
            return vec![Problem::general(format!(
                "The home profile {} or its bridge could not be read, so nothing can be planned.",
                own.profile()
            ))];
        }
        let mut problems = Vec::new();
        if seen.method.as_deref() != Some("shared") {
            problems.push(Problem::general(format!(
                "The profile {} is not in shared mode ({}); this way changes only a home network that NetworkManager shares.",
                own.profile(),
                seen.method.clone().unwrap_or_else(|| "unknown".into())
            )));
        }
        if facts.now().is_none() {
            problems.push(Problem::general(
                "The profile's address or spanning-tree field could not be read, so a change could not be undone exactly.",
            ));
        }
        problems
    }

    fn plan(&self, _old: &Settings, new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Plan {
        let (Some(wanted), Some((before, stp_before))) = (new.address, facts.now()) else { return Plan::empty() };
        let stp = if new.spanning_tree { "yes" } else { "no" };
        if wanted == before && stp == stp_before {
            return Plan::empty();
        }
        let profile = own.profile().to_string();
        let modify = |address: &Prefix, stp: &str| {
            let args = ["connection", "modify", &profile, "ipv4.addresses", &address.to_string(), "bridge.stp", stp];
            Command::program_with("nmcli", args.map(String::from).to_vec())
        };
        let restarts = nmcli::bring_up_bridge(&profile, &facts.access_points);
        let says = if wanted == before {
            format!("Turn cable-loop protection {} on the home network and restart it", if new.spanning_tree { "on" } else { "off" })
        } else {
            format!("Move the home network to {} (router {}) and restart it", wanted.network(), wanted.address())
        };
        let mut step = Step::new(says).run(modify(&wanted, stp));
        for command in &restarts {
            step = step.run(command.clone());
        }
        step = step.undo(modify(&before, stp_before));
        for command in restarts {
            step = step.undo(command);
        }
        Plan::new(vec![step.notice(notice(&before, &wanted, seen, new.spanning_tree))])
    }
}

/// What people notice, with the lock-out warning when the address moves
/// (docs/standard.md E-07).
fn notice(before: &Prefix, wanted: &Prefix, seen: &Seen, stp: bool) -> String {
    let mut says = String::from("The home network restarts: every device drops for a few seconds, and Wi-Fi devices too, because the access point is restarted to rejoin the bridge.");
    if before.address() != wanted.address() || before.length() != wanted.length() {
        says.push_str(&format!(
            " The router moves from {} to {}: devices keep their old addresses until they ask again (reconnect them). If you reach this page at {}, you are cut off: it answers only on the addresses wickd.json lists, so add {} there first or come back through Tailscale or the router itself; without Keep in time, everything goes back.",
            before.address(),
            wanted.address(),
            before.address(),
            wanted.address()
        ));
    }
    if stp && seen.spanning_tree != Some(true) {
        says.push_str(" With loop protection on, every port waits about 30 s before it carries anything.");
    }
    says
}

/// What a bridge port is, in plain words.
fn member_kind(interface: &str, radios: &[iw::Radio], devices: &[nmcli::Device]) -> String {
    if radios.iter().any(|r| r.interface == interface && r.is_access_point()) {
        return "Wi-Fi access point".to_string();
    }
    match devices.iter().find(|d| d.interface == interface).map(|d| d.kind.as_str()) {
        Some("ethernet") => "cable port".to_string(),
        Some("wifi") => "Wi-Fi radio".to_string(),
        Some(other) => other.to_string(),
        None => "port".to_string(),
    }
}

/// The addresses in the pool's `dhcp-host=<mac>,<address>[,<name>]` lines.
fn fixed_addresses(text: &str) -> Vec<std::net::Ipv4Addr> {
    let values = text.lines().filter_map(|l| l.trim().strip_prefix("dhcp-host="));
    values.filter_map(|v| v.split(',').nth(1)).filter_map(|a| a.trim().parse().ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::concept::Concept;
    use crate::machine::Machine;
    use crate::simulated::Simulated;
    use wick_core::{Impact, Proposal};

    fn adopted() -> Concept {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        concept.look(&mut |way, look| board.look(way, look));
        concept
    }

    fn propose(concept: &Concept, typed: &[(&str, &str)]) -> Proposal {
        concept.propose(&typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>())
    }

    #[test]
    fn the_boards_home_network_is_adopted_as_it_runs() {
        let concept = adopted();
        let settings = concept.settings();
        assert!(settings.contains("\"address\": \"10.77.0.1/24\"") && settings.contains("\"spanning_tree\": true"), "{settings}");
        let page = concept.page().labels().join("\n");
        for expected in [
            "br-wick",
            "wick-lan",
            "10.77.0.0/24",
            "253 devices",
            "shared: NetworkManager",
            "wlp3s0",
            "Wi-Fi access point",
            "172.17.0.0/16",
            "a Docker bridge",
        ] {
            assert!(page.contains(expected), "{expected} in {page}");
        }
    }

    #[test]
    fn moving_the_home_network_restarts_it_and_warns_of_the_lock_out() {
        let proposal = propose(&adopted(), &[("address", "10.78.0.1/24")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        let shown: Vec<String> = step.commands.iter().map(Command::shown).collect();
        assert_eq!(
            shown,
            [
                "nmcli connection modify wick-lan ipv4.addresses 10.78.0.1/24 bridge.stp yes",
                "nmcli connection up wick-lan",
                "systemctl restart hostapd@wlp3s0.service"
            ]
        );
        let undo: Vec<String> = step.undo.iter().map(Command::shown).collect();
        assert_eq!(
            undo,
            [
                "nmcli connection modify wick-lan ipv4.addresses 10.77.0.1/24 bridge.stp yes",
                "nmcli connection up wick-lan",
                "systemctl restart hostapd@wlp3s0.service"
            ]
        );
        assert!(step.notice.as_deref().is_some_and(|n| n.contains("you are cut off") && n.contains("wickd.json")));
        assert_eq!((step.impact(), proposal.impact()), (Impact::High, Impact::High));
    }

    #[test]
    fn turning_loop_protection_off_keeps_the_address() {
        let proposal = propose(&adopted(), &[("spanning_tree", "off")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert_eq!(step.commands[0].shown(), "nmcli connection modify wick-lan ipv4.addresses 10.77.0.1/24 bridge.stp no");
        assert!(step.notice.as_deref().is_some_and(|n| !n.contains("cut off")));
    }

    #[test]
    fn nothing_changed_means_nothing_to_run() {
        assert!(propose(&adopted(), &[("address", "10.77.0.1/24")]).plan().is_empty());
    }

    #[test]
    fn an_overlapping_or_public_address_plans_nothing() {
        for bad in ["192.168.9.1/24", "172.18.0.1/24", "8.8.8.1/24", "100.64.0.1/24"] {
            let proposal = propose(&adopted(), &[("address", bad)]);
            assert!(!proposal.is_ready() && proposal.plan().is_empty(), "{bad}");
        }
    }

    #[test]
    fn the_pools_fixed_addresses_are_read_from_its_file() {
        let found =
            fixed_addresses("# x\ndhcp-name-match=set:wpad-ignore,wpad\ndhcp-host=02:00:00:00:00:0d,10.77.0.50,printer\ndhcp-host=bad\n");
        assert_eq!(found, [std::net::Ipv4Addr::new(10, 77, 0, 50)]);
    }
}
