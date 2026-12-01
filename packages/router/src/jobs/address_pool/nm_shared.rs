//! The NetworkManager "shared" way of running the address pool.
//!
//! On the board, the home network is a NetworkManager profile (`wick-lan`,
//! bridge `br-wick`, address 10.77.0.1/24) in "shared" mode: NetworkManager
//! starts its own dnsmasq for the bridge, and that dnsmasq is the pool.
//! Fixed addresses go in a dnsmasq file under
//! `/etc/NetworkManager/dnsmasq-shared.d/`, which every shared profile's
//! dnsmasq reads when it starts.
//!
//! **The range and the lease time.** NetworkManager before 1.52 (the board
//! runs 1.46) has no setting for them: it lends a range it works out from the
//! profile's address, for one hour (see [`networkmanager_range`]). So this
//! way asks `nmcli --version` first, reads only the profile fields that
//! version has, shows NetworkManager's own range, and refuses to change the
//! range or the lease, pointing at the dnsmasq way, which can. From 1.52 on
//! (`ipv4.shared-dhcp-range`, `ipv4.shared-dhcp-lease-time`) it reads and
//! changes them.
//!
//! What only this way has: its own setting, the profile's name ([`Own`],
//! `wick-lan` unless the settings file says otherwise), and its own facts
//! ([`Facts`]: the version, the profile's pool fields, the fixed-address file
//! as it is, the access points in the bridge).
//!
//! What Apply does, as one step: write the fixed-address file (if it
//! changes), change the profile's pool fields (1.52 and later, if they
//! change), bring the profile up again so its dnsmasq restarts, and restart
//! hostapd for every access point in the bridge. That last part matters: on
//! the board, hostapd adds the radio to `br-wick` itself, and bringing the
//! profile up again can rebuild the bridge without the radio. Undo writes the
//! old file back, sets the old values, and brings everything up again.
//! Bringing the profile up restarts the whole home network, so every plan of
//! this way is high impact (the declaration says so, and core rates each step
//! from it).

use std::net::{IpAddr, Ipv4Addr};

use serde::{Deserialize, Serialize};
use wick_core::{Allow, Answer, Answers, Change, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::{router_names, AddressPool, Fixed, Seen, Settings};
use crate::net::{is_interface_name, Cidr};
use crate::programs::nmcli::{self, Version, POOL_FIELDS_SINCE};
use crate::programs::{dnsmasq, ip, iw};

/// The profile the board's home network uses, when the settings name none.
const DEFAULT_PROFILE: &str = "wick-lan";

/// The file this way keeps fixed addresses in.
const FIXED_FILE: &str = "/etc/NetworkManager/dnsmasq-shared.d/wick-fixed-addresses.conf";

/// How long NetworkManager's shared mode lends an address when it is not
/// told otherwise: `--dhcp-range=%s,%s,60m` in
/// `src/core/dnsmasq/nm-dnsmasq-manager.c` (NetworkManager 1.46.0).
const NETWORKMANAGER_LEASE_SECONDS: u32 = 3600;

pub const WAY: WayAbout = WayAbout {
    job: "address-pool",
    id: "nm-shared",
    title: "NetworkManager shared mode (dnsmasq)",
    trade_off: "Nothing extra to install and it follows the home network's profile; every change restarts the home network for a few seconds, and before NetworkManager 1.52 the range and lease are NetworkManager's own.",
    reads: &[
        nmcli::READ_VERSION,
        nmcli::READ_PROFILE,
        nmcli::READ_POOL,
        ip::READ_ADDRESSES,
        iw::READ_DEVICES,
        dnsmasq::READ_LEASES,
        Allow::File { path: FIXED_FILE },
        Allow::File { path: "/etc/hostname" },
    ],
    changes: &[
        Change::low(Allow::File { path: FIXED_FILE }, "writes the fixed-address list dnsmasq reads when it next starts"),
        Change::high(
            Allow::Program {
                program: "nmcli",
                args: &["connection", "modify", "*", "ipv4.shared-dhcp-range", "?", "ipv4.shared-dhcp-lease-time", "?"],
            },
            "changes the range and lease time every device gets",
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
    needs: &[
        Need { thing: Thing::Program("nmcli"), why: "drives NetworkManager, which runs the pool", install: "apt install network-manager" },
        Need { thing: Thing::Program("dnsmasq"), why: "is the pool NetworkManager starts", install: "apt install dnsmasq-base" },
    ],
    source: file!(),
};

pub struct NmShared;

/// This way's own setting: the NetworkManager profile of the home network.
/// Kept in `address-pool.json` under `way_settings`; empty means `wick-lan`.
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

/// What only this way needs to know from the machine.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// NetworkManager's version, if `nmcli --version` could be read.
    pub version: Option<Version>,
    /// The profile is in shared mode (so NetworkManager runs a pool for it).
    pub shared: bool,
    /// The profile's pool fields (1.52 and later): the range as written
    /// (`first,last` or empty) and the lease (0: the default).
    pub pool: Option<(String, u32)>,
    /// The fixed-address file as it is now (`None`: there is none).
    pub fixed_file: Option<String>,
    /// Access points that are ports of the bridge (restarted with it).
    pub access_points: Vec<String>,
}

impl Facts {
    /// Does this NetworkManager have the pool fields?
    fn has_pool_fields(&self) -> bool {
        self.version.is_some_and(|v| v >= POOL_FIELDS_SINCE)
    }
}

/// The range NetworkManager's shared mode lends when it is not told one,
/// worked out the way NetworkManager 1.46.0 does it
/// (`nm_dnsmasq_utils_get_range`, `src/core/dnsmasq/nm-dnsmasq-utils.c`):
///
/// - a prefix longer than /30 gets no pool; a shorter one than /24 is
///   treated as the /24 the router's address is in;
/// - the range is on the larger side of the router's address (above it when
///   the address is in the lower half of the network), skips up to 8
///   addresses next to the router (a tenth of that side) for fixed ones, and
///   holds at most 256 addresses.
///
/// For the board's 10.77.0.1/24 that is 10.77.0.10 to 10.77.0.254.
pub fn networkmanager_range(home: Cidr) -> Option<(Ipv4Addr, Ipv4Addr)> {
    const MOST: u32 = 256;
    const RESERVED_MOST: u32 = 8;
    let IpAddr::V4(address) = home.address else { return None };
    if home.prefix > 30 {
        return None;
    }
    let prefix = home.prefix.max(24);
    let mask = u32::MAX << (32 - u32::from(prefix));
    let mut host = u32::from(address);
    if host == host & mask {
        host += 1;
    } else if host == host | !mask {
        host -= 1;
    }
    let first = (host & mask) + 1;
    let last = (host | !mask) - 1;
    // First and last share their network bits, so their middle is the
    // network plus the middle of their host bits.
    let mid = (host & mask) | (((first & !mask) + (last & !mask)) / 2);
    let (first, last) = if host > mid {
        let last = host - 1 - ((host - first) / 10).min(RESERVED_MOST);
        (first.max(last.saturating_sub(MOST)), last)
    } else {
        let first = host + 1 + ((last - host) / 10).min(RESERVED_MOST);
        (first, last.min(first.saturating_add(MOST)))
    };
    Some((Ipv4Addr::from(first), Ipv4Addr::from(last)))
}

impl Way<AddressPool> for NmShared {
    type Own = Own;
    type Facts = Facts;

    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, _settings: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Vec<Look> {
        let mut looks = vec![
            nmcli::version(),
            nmcli::profile(own.profile()),
            ip::addresses(),
            iw::devices(),
            Look::file(FIXED_FILE),
            Look::file("/etc/hostname"),
        ];
        if let Some(bridge) = &seen.bridge {
            looks.push(dnsmasq::leases(bridge));
        }
        // Asked only when this NetworkManager has the fields: asking for a
        // field it does not know fails the whole command.
        if facts.has_pool_fields() {
            looks.push(nmcli::pool(own.profile()));
        }
        looks
    }

    fn see(&self, _settings: &Settings, own: &Own, answers: &Answers) -> (Seen, Facts) {
        let profile = own.profile();
        let mut seen = Seen { source: format!("NetworkManager profile {profile}"), ..Seen::default() };
        let mut facts = Facts { version: answers.text(&nmcli::version()).and_then(nmcli::parse_version), ..Facts::default() };
        match answers.get(&nmcli::profile(profile)) {
            Some(Answer::Text(text)) => {
                let fields = nmcli::parse_fields(text);
                let get = |key: &str| fields.get(key).cloned().unwrap_or_default();
                facts.shared = get("ipv4.method") == "shared";
                if !facts.shared {
                    seen.notes.push(format!("The profile {profile} is not in shared mode, so NetworkManager runs no pool for it."));
                }
                seen.home = Cidr::parse(get("ipv4.addresses").split(',').next().unwrap_or_default().trim());
                seen.bridge = Some(get("connection.interface-name")).filter(|b| is_interface_name(b));
            }
            Some(Answer::Failed(why)) => seen.notes.push(format!("The profile could not be read: {why}")),
            _ => {}
        }
        if let Some(Answer::Text(text)) = answers.get(&nmcli::pool(profile)) {
            let fields = nmcli::parse_fields(text);
            let range = fields.get("ipv4.shared-dhcp-range").cloned().unwrap_or_default();
            let lease = fields.get("ipv4.shared-dhcp-lease-time").and_then(|v| v.parse().ok()).unwrap_or(0);
            facts.pool = Some((range, lease));
        }
        see_pool(&mut seen, &facts);
        match answers.get(&Look::file(FIXED_FILE)) {
            Some(Answer::Text(text)) => {
                seen.fixed = text.lines().filter_map(|l| l.trim().strip_prefix("dhcp-host=")).filter_map(Fixed::from_dhcp_host).collect();
                facts.fixed_file = Some(text.clone());
            }
            Some(Answer::Failed(why)) => seen.notes.push(format!("The fixed-address file could not be read: {why}")),
            _ => {}
        }
        seen.router_names = router_names(answers.text(&Look::file("/etc/hostname")));
        let interfaces = answers.text(&ip::addresses()).and_then(|t| ip::parse_interfaces(t).ok()).unwrap_or_default();
        let radios = answers.text(&iw::devices()).map(iw::parse_devices).unwrap_or_default();
        facts.access_points = radios
            .iter()
            .filter(|r| r.is_access_point())
            .filter(|r| interfaces.iter().any(|i| i.ifname == r.interface && i.master.is_some() && i.master == seen.bridge))
            .map(|r| r.interface.clone())
            .collect();
        if let Some(bridge) = &seen.bridge {
            match answers.get(&dnsmasq::leases(bridge)) {
                Some(Answer::Text(text)) => seen.leases = Some(dnsmasq::parse_leases(text)),
                Some(Answer::Failed(why)) => seen.notes.push(format!("The lease file could not be read: {why}")),
                _ => {}
            }
        }
        (seen, facts)
    }

    fn in_use(&self, seen: &Seen, facts: &Facts) -> bool {
        facts.shared && seen.home.is_some()
    }

    fn adopt(&self, seen: &Seen, facts: &Facts) -> (Settings, Own) {
        let (first, last, lease_seconds) = match &facts.pool {
            Some((range, lease)) => {
                let (first, last) = parse_range(range);
                (first, last, *lease)
            }
            None => (None, None, 0),
        };
        let settings = Settings { first, last, lease_seconds, fixed: seen.fixed.clone(), tuning: Default::default() };
        (settings, Own { profile: DEFAULT_PROFILE.to_string() })
    }

    fn check(&self, _old: &Settings, new: &Settings, own: &Own, seen: &Seen, facts: &Facts) -> Vec<Problem> {
        if !is_interface_name(own.profile()) {
            return vec![Problem::general("The profile name in address-pool.json (way_settings) must be a plain name like wick-lan.")];
        }
        if seen.bridge.is_none() {
            return vec![Problem::general("The home network's bridge could not be read from its profile, so nothing can be planned.")];
        }
        let wants_own_pool = new.first.is_some() || new.last.is_some() || new.lease_seconds != 0;
        if wants_own_pool && !facts.has_pool_fields() {
            let version = facts.version.map_or("of unknown version".to_string(), |v| v.to_string());
            let range = seen.range.map(|(a, b)| format!(" ({a} to {b}, for an hour)")).unwrap_or_default();
            let says = format!(
                "NetworkManager {version} chooses the range and the lease time itself{range}: it has no setting for them before version {POOL_FIELDS_SINCE}. Leave the range and lease empty (0) with this way, or use the dnsmasq way, which runs its own dnsmasq with the range and lease you choose."
            );
            return vec![Problem::about("first", says)];
        }
        Vec::new()
    }

    fn plan(&self, _old: &Settings, new: &Settings, own: &Own, _seen: &Seen, facts: &Facts) -> Plan {
        let profile = own.profile().to_string();
        let file = fixed_file(&new.fixed);
        let file_changes = facts.fixed_file.as_deref().map_or(!new.fixed.is_empty(), |current| current != file);
        let new_range = match (new.first, new.last) {
            (Some(first), Some(last)) => format!("{first},{last}"),
            _ => String::new(),
        };
        let (old_range, old_lease) = facts.pool.clone().unwrap_or_default();
        let pool_changes = facts.has_pool_fields() && (new_range != old_range || new.lease_seconds != old_lease);
        if !file_changes && !pool_changes {
            return Plan::empty();
        }
        let modify = |range: &str, lease: u32| {
            let args =
                ["connection", "modify", &profile, "ipv4.shared-dhcp-range", range, "ipv4.shared-dhcp-lease-time", &lease.to_string()]
                    .map(String::from);
            Command::program_with("nmcli", args.to_vec())
        };
        let mut step = Step::new(format!("Change the address pool and restart the home network ({profile})"));
        if file_changes {
            step = step.run(Command::write_file(FIXED_FILE, file));
        }
        if pool_changes {
            step = step.run(modify(&new_range, new.lease_seconds)).undo(modify(&old_range, old_lease));
        }
        let restarts = restart_commands(&profile, &facts.access_points);
        for command in &restarts {
            step = step.run(command.clone());
        }
        for command in restarts {
            step = step.undo(command);
        }
        step = step.notice(
            "The home network restarts: every device drops for a few seconds, and Wi-Fi devices too, because the access point is restarted to rejoin the bridge. Devices keep their addresses until their lease ends.",
        );
        Plan::new(vec![step])
    }
}

/// The range and lease lent now: the profile's own (1.52 and later, when
/// set), or NetworkManager's.
fn see_pool(seen: &mut Seen, facts: &Facts) {
    let configured = facts.pool.as_ref().and_then(|(range, lease)| match parse_range(range) {
        (Some(first), Some(last)) => Some(((first, last), *lease)),
        _ => None,
    });
    match configured {
        Some((range, lease)) => {
            seen.range = Some(range);
            seen.lease_seconds = Some(if lease == 0 { NETWORKMANAGER_LEASE_SECONDS } else { lease });
        }
        None => {
            seen.range = seen.home.and_then(networkmanager_range);
            seen.lease_seconds =
                Some(facts.pool.as_ref().map_or(0, |(_, lease)| *lease)).filter(|l| *l != 0).or(Some(NETWORKMANAGER_LEASE_SECONDS));
            let version = facts.version.map_or("NetworkManager".to_string(), |v| format!("NetworkManager {v}"));
            seen.chosen_by = Some(version);
        }
    }
}

/// `10.77.0.100,10.77.0.200` (or empty) into its two addresses.
fn parse_range(text: &str) -> (Option<Ipv4Addr>, Option<Ipv4Addr>) {
    match text.split_once(',') {
        Some((first, last)) => (first.trim().parse().ok(), last.trim().parse().ok()),
        None => (None, None),
    }
}

fn restart_commands(profile: &str, access_points: &[String]) -> Vec<Command> {
    let mut commands = vec![Command::program_with("nmcli", vec!["connection".into(), "up".into(), profile.to_string()])];
    for ap in access_points {
        commands.push(Command::program_with("systemctl", vec!["restart".into(), format!("hostapd@{ap}.service")]));
    }
    commands
}

/// The fixed-address file: a header, one `dhcp-host=` line per device, and
/// two lines that make dnsmasq ignore a device that calls itself `wpad`
/// (Web Proxy Auto-Discovery: a device with that name could see and change
/// other devices' web traffic). Every value comes in a checked type (a
/// unicast MAC, an IPv4 address, a host name that is not reserved), so none
/// can start a new line or a new option.
fn fixed_file(fixed: &[Fixed]) -> String {
    let mut text = String::from("# Written by wick-router (address pool). Fixed addresses for the home network.\n");
    text.push_str("dhcp-name-match=set:wpad-ignore,wpad\ndhcp-ignore-names=tag:wpad-ignore\n");
    for f in fixed {
        text.push_str(&format!("dhcp-host={}\n", f.dhcp_host()));
    }
    text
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
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        concept.propose(&typed)
    }

    fn shown(proposal: &Proposal) -> Vec<String> {
        proposal.plan().steps.iter().flat_map(|s| s.commands.iter().map(Command::shown)).collect()
    }

    fn cidr(text: &str) -> Cidr {
        Cidr::parse(text).unwrap_or_else(|| panic!("{text}"))
    }

    #[test]
    fn networkmanager_lends_ten_to_254_of_the_boards_network() {
        let range = |home: &str| networkmanager_range(cidr(home)).map(|(a, b)| format!("{a}-{b}"));
        assert_eq!(range("10.77.0.1/24").as_deref(), Some("10.77.0.10-10.77.0.254"));
        assert_eq!(range("10.77.0.254/24").as_deref(), Some("10.77.0.1-10.77.0.245"), "below a router at the top");
        assert_eq!(range("192.168.0.100/16").as_deref(), Some("192.168.0.109-192.168.0.254"), "a /16 is treated as its /24");
        assert_eq!(range("10.0.0.1/31"), None, "too small for a pool");
    }

    #[test]
    fn the_board_pool_is_adopted_and_only_fields_1_46_has_are_asked() {
        let board = Simulated::new();
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        let answers = concept.look(&mut |way, look| board.look(way, look));
        assert!(answers.iter().all(|(look, _)| !look.shown().contains("shared-dhcp")), "NetworkManager 1.46 has no pool fields");
        assert!(answers.iter().all(|(_, answer)| !matches!(answer, Answer::Failed(_))), "every question is one the board answers");
        let settings = concept.settings();
        assert!(settings.contains("\"first\": null") && settings.contains("\"lease_seconds\": 0"));
        assert!(settings.contains("\"way_settings\"") && settings.contains("\"profile\": \"wick-lan\""));
    }

    #[test]
    fn the_page_shows_networkmanagers_own_range_and_the_leases() {
        let text = adopted().page().labels().join("\n");
        assert!(text.contains("10.77.0.1/24") && text.contains("br-wick"));
        assert!(text.contains("10.77.0.10 to 10.77.0.254 (chosen by NetworkManager 1.46.0)"));
        assert!(text.contains("3600 s (chosen by NetworkManager 1.46.0)"));
        assert!(text.lines().any(|l| l == "3"), "three leases in the synthetic lease file");
    }

    #[test]
    fn a_range_or_lease_change_is_refused_and_points_at_the_dnsmasq_way() {
        let proposal = propose(&adopted(), &[("first", "10.77.0.100"), ("last", "10.77.0.200")]);
        let says = proposal.problems().iter().map(|p| p.says.clone()).collect::<Vec<_>>().join(" ");
        assert!(says.contains("NetworkManager 1.46.0 chooses the range") && says.contains("dnsmasq way"), "{says}");
        assert!(!propose(&adopted(), &[("lease_seconds", "3600")]).is_ready());
    }

    #[test]
    fn on_networkmanager_1_52_the_range_can_change() {
        let board = Simulated::new();
        let answer = |way: &WayAbout, look: &Look| {
            if look == &nmcli::version() {
                Answer::Text("nmcli tool, version 1.52.0\n".into())
            } else if look == &nmcli::pool("wick-lan") {
                Answer::Text("ipv4.shared-dhcp-range:\nipv4.shared-dhcp-lease-time:0\n".into())
            } else {
                board.look(way, look)
            }
        };
        let mut concept = super::super::concept();
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut { answer });
        concept.look(&mut { answer });
        let proposal = propose(&concept, &[("first", "10.77.0.100"), ("last", "10.77.0.200"), ("lease_seconds", "3600")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(
            shown(&proposal),
            [
                "nmcli connection modify wick-lan ipv4.shared-dhcp-range 10.77.0.100,10.77.0.200 ipv4.shared-dhcp-lease-time 3600",
                "nmcli connection up wick-lan",
                "systemctl restart hostapd@wlp3s0.service",
            ]
        );
        assert!(proposal.plan().steps[0].undo[0].shown().ends_with("ipv4.shared-dhcp-range '' ipv4.shared-dhcp-lease-time 0"));
    }

    #[test]
    fn a_fixed_address_restarts_the_bridge_so_it_is_high_impact() {
        let proposal = propose(&adopted(), &[("fixed", "02:00:00:00:00:0e 10.77.0.50 tablet")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert!(step.commands[0].shown().contains("dhcp-host=02:00:00:00:00:0e,10.77.0.50,tablet"));
        assert!(step.commands[0].shown().contains("dhcp-ignore-names=tag:wpad-ignore"));
        assert!(shown(&proposal).contains(&"nmcli connection up wick-lan".to_string()));
        assert!(step.notice.as_deref().is_some_and(|n| n.contains("Wi-Fi devices too")));
        assert_eq!(step.impact(), Impact::High, "bringing the bridge up restarts the home network");
        assert_eq!(proposal.impact(), Impact::High);
    }

    #[test]
    fn nothing_changed_means_nothing_to_run() {
        let proposal = propose(&adopted(), &[("lease_seconds", "0")]);
        assert!(proposal.is_ready() && proposal.plan().is_empty());
    }

    #[test]
    fn the_fixed_file_reads_back_what_it_wrote() {
        let fixed = vec![Fixed {
            mac: crate::net::Mac::parse("02:00:00:00:00:0d").unwrap_or_else(|e| panic!("{e}")),
            address: Ipv4Addr::new(10, 77, 0, 50),
            name: crate::net::HostName::parse("pixel-9").ok(),
        }];
        let text = fixed_file(&fixed);
        let back: Vec<Fixed> = text.lines().filter_map(|l| l.strip_prefix("dhcp-host=")).filter_map(Fixed::from_dhcp_host).collect();
        assert_eq!(back, fixed);
    }
}
