//! The NetworkManager "shared" way of running the address pool.
//!
//! On the board, the home network is a NetworkManager profile (`wick-lan`,
//! bridge `br-wick`, address 10.77.0.1/24) in "shared" mode: NetworkManager
//! starts its own dnsmasq for the bridge, and that dnsmasq is the pool.
//! NetworkManager 1.46 has two settings for it, `ipv4.shared-dhcp-range`
//! and `ipv4.shared-dhcp-lease-time`; fixed addresses go in a dnsmasq file
//! under `/etc/NetworkManager/dnsmasq-shared.d/`, which every shared
//! profile's dnsmasq reads when it starts.
//!
//! What Apply does, as one step: write the fixed-address file (if it
//! changes), change the two profile settings (if they change), bring the
//! profile up again so its dnsmasq restarts with them, and restart hostapd
//! for every access point in the bridge. That last part matters: on the
//! board, hostapd adds the radio to `br-wick` itself, and bringing the
//! profile up again can rebuild the bridge without the radio. Undo writes
//! the old file back, sets the old values, and brings everything up again.

use wick_core::{Allow, Answer, Answers, Command, Look, Need, Plan, Problem, Step, Thing, Way, WayAbout};

use super::{AddressPool, Fixed, Seen, Settings};
use crate::net::Cidr;
use crate::programs::{dnsmasq, ip, iw, nmcli};

/// The profile the board's home network uses, when the settings name none.
const DEFAULT_PROFILE: &str = "wick-lan";

/// The file this way keeps fixed addresses in.
const FIXED_FILE: &str = "/etc/NetworkManager/dnsmasq-shared.d/wick-fixed-addresses.conf";

pub const WAY: WayAbout = WayAbout {
    job: "address-pool",
    id: "nm-shared",
    title: "NetworkManager shared mode (dnsmasq)",
    trade_off:
        "Nothing extra to install and it follows the home network's profile; every change restarts the home network for a few seconds.",
    reads: &[nmcli::READ_PROFILE, ip::READ_ADDRESSES, iw::READ_DEVICES, dnsmasq::READ_LEASES, Allow::File { path: FIXED_FILE }],
    changes: &[
        Allow::File { path: FIXED_FILE },
        Allow::Program {
            program: "nmcli",
            args: &["connection", "modify", "*", "ipv4.shared-dhcp-range", "?", "ipv4.shared-dhcp-lease-time", "?"],
        },
        Allow::Program { program: "nmcli", args: &["connection", "up", "*"] },
        Allow::Program { program: "systemctl", args: &["restart", "hostapd@*.service"] },
    ],
    needs: &[
        Need { thing: Thing::Program("nmcli"), why: "drives NetworkManager, which runs the pool", install: "apt install network-manager" },
        Need { thing: Thing::Program("dnsmasq"), why: "is the pool NetworkManager starts", install: "apt install dnsmasq-base" },
    ],
    source: file!(),
};

pub struct NmShared;

fn profile(settings: &Settings) -> &str {
    if settings.profile.is_empty() {
        DEFAULT_PROFILE
    } else {
        &settings.profile
    }
}

impl Way<AddressPool> for NmShared {
    fn about(&self) -> WayAbout {
        WAY
    }

    fn looks(&self, settings: &Settings, seen: &Seen) -> Vec<Look> {
        let mut looks = vec![nmcli::pool_profile(profile(settings)), ip::addresses(), iw::devices(), Look::file(FIXED_FILE)];
        if let Some(bridge) = &seen.bridge {
            looks.push(dnsmasq::leases(bridge));
        }
        looks
    }

    fn see(&self, settings: &Settings, answers: &Answers) -> Seen {
        let mut seen = Seen { source: format!("NetworkManager profile {}", profile(settings)), ..Seen::default() };
        match answers.get(&nmcli::pool_profile(profile(settings))) {
            Some(Answer::Text(text)) => {
                let fields = nmcli::parse_fields(text);
                let get = |key: &str| fields.get(key).cloned().unwrap_or_default();
                if get("ipv4.method") != "shared" {
                    seen.notes
                        .push(format!("The profile {} is not in shared mode, so NetworkManager runs no pool for it.", profile(settings)));
                }
                seen.home = Cidr::parse(get("ipv4.addresses").split(',').next().unwrap_or_default().trim());
                seen.bridge = Some(get("connection.interface-name")).filter(|b| crate::net::is_interface_name(b));
                let range = get("ipv4.shared-dhcp-range");
                let (first, last) = range.split_once(',').map(|(a, b)| (a.trim().to_string(), b.trim().to_string())).unwrap_or_default();
                seen.range = Some((first, last));
                seen.lease_seconds = get("ipv4.shared-dhcp-lease-time").parse().ok().or(Some(0));
            }
            Some(Answer::Failed(why)) => seen.notes.push(format!("The profile could not be read: {why}")),
            _ => {}
        }
        match answers.get(&Look::file(FIXED_FILE)) {
            Some(Answer::Text(text)) => {
                seen.fixed = parse_fixed_file(text);
                seen.fixed_file = Some(text.clone());
            }
            Some(Answer::Failed(why)) => seen.notes.push(format!("The fixed-address file could not be read: {why}")),
            _ => {}
        }
        let interfaces = answers.text(&ip::addresses()).and_then(|t| ip::parse_interfaces(t).ok()).unwrap_or_default();
        let radios = answers.text(&iw::devices()).map(iw::parse_devices).unwrap_or_default();
        seen.access_points = radios
            .iter()
            .filter(|r| r.is_access_point())
            .filter(|r| interfaces.iter().any(|i| i.ifname == r.interface && i.master.is_some() && i.master == seen.bridge))
            .map(|r| r.interface.clone())
            .collect();
        if let Some(bridge) = &seen.bridge {
            match answers.get(&dnsmasq::leases(bridge)) {
                Some(Answer::Text(text)) => seen.leases = Some(dnsmasq::parse_leases(text).len()),
                Some(Answer::Failed(why)) => seen.notes.push(format!("The lease file could not be read: {why}")),
                _ => {}
            }
        }
        seen
    }

    fn in_use(&self, seen: &Seen) -> bool {
        seen.home.is_some() && seen.range.is_some()
    }

    fn adopt(&self, seen: &Seen) -> Settings {
        let (first, last) = seen.range.clone().unwrap_or_default();
        Settings {
            profile: DEFAULT_PROFILE.to_string(),
            first,
            last,
            lease_seconds: seen.lease_seconds.unwrap_or(0),
            fixed: seen.fixed.clone(),
            tuning: Default::default(),
        }
    }

    fn check(&self, _old: &Settings, new: &Settings, seen: &Seen) -> Vec<Problem> {
        if !crate::net::is_interface_name(profile(new)) {
            return vec![Problem::general("The profile name in address-pool.json must be a plain name like wick-lan.")];
        }
        if seen.bridge.is_none() {
            return vec![Problem::general("The home network's bridge could not be read from its profile, so nothing can be planned.")];
        }
        Vec::new()
    }

    fn plan(&self, _old: &Settings, new: &Settings, seen: &Seen) -> Plan {
        let profile = profile(new).to_string();
        let new_range = if new.first.is_empty() { String::new() } else { format!("{},{}", new.first, new.last) };
        let (old_first, old_last) = seen.range.clone().unwrap_or_default();
        let old_range = if old_first.is_empty() { String::new() } else { format!("{old_first},{old_last}") };
        let old_lease = seen.lease_seconds.unwrap_or(0);
        let file = fixed_file(&new.fixed);
        let file_changes = seen.fixed_file.as_deref().map_or(!new.fixed.is_empty(), |current| current != file);
        let profile_changes = new_range != old_range || new.lease_seconds != old_lease;
        if !file_changes && !profile_changes {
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
        if profile_changes {
            step = step.run(modify(&new_range, new.lease_seconds)).undo(modify(&old_range, old_lease));
        }
        let restarts = restart_commands(&profile, &seen.access_points);
        for command in &restarts {
            step = step.run(command.clone());
        }
        for command in restarts {
            step = step.undo(command);
        }
        step = step.notice(
            "The home network restarts: every device drops for a few seconds, and Wi-Fi devices too, because the access point is restarted to rejoin the bridge. Devices keep their addresses until their lease ends.",
        );
        // Only fixed addresses changing cannot cut anyone off or open
        // anything up (the restart recovers by itself): low impact. A new
        // range or lease time changes what every device gets: high impact.
        if !profile_changes {
            step = step.low_impact();
        }
        Plan::new(vec![step])
    }
}

fn restart_commands(profile: &str, access_points: &[String]) -> Vec<Command> {
    let mut commands = vec![Command::program_with("nmcli", vec!["connection".into(), "up".into(), profile.to_string()])];
    for ap in access_points {
        commands.push(Command::program_with("systemctl", vec!["restart".into(), format!("hostapd@{ap}.service")]));
    }
    commands
}

/// The fixed-address file: a header, then one `dhcp-host=` line per device.
/// Every value in it was checked (a MAC address, an IPv4 address, a host
/// name), so none can start a new line or a new option.
fn fixed_file(fixed: &[Fixed]) -> String {
    let mut text = String::from("# Written by wick-router (address pool). Fixed addresses for the home network.\n");
    for f in fixed {
        if f.name.is_empty() {
            text.push_str(&format!("dhcp-host={},{}\n", f.mac, f.address));
        } else {
            text.push_str(&format!("dhcp-host={},{},{}\n", f.mac, f.address, f.name));
        }
    }
    text
}

/// Read back the `dhcp-host=` lines this way writes.
fn parse_fixed_file(text: &str) -> Vec<Fixed> {
    text.lines()
        .filter_map(|line| line.trim().strip_prefix("dhcp-host="))
        .filter_map(|value| {
            let parts: Vec<&str> = value.split(',').collect();
            match parts.as_slice() {
                [mac, address] => Some(Fixed { mac: mac.to_string(), address: address.to_string(), name: String::new() }),
                [mac, address, name] => Some(Fixed { mac: mac.to_string(), address: address.to_string(), name: name.to_string() }),
                _ => None,
            }
        })
        .collect()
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

    #[test]
    fn the_board_pool_is_adopted_with_its_defaults() {
        let settings = adopted().settings();
        assert!(
            settings.contains("\"profile\": \"wick-lan\"")
                && settings.contains("\"first\": \"\"")
                && settings.contains("\"lease_seconds\": 0")
        );
    }

    #[test]
    fn the_page_shows_the_home_network_and_the_leases() {
        let text = adopted().page().labels().join("\n");
        assert!(text.contains("10.77.0.1/24") && text.contains("br-wick"));
        assert!(text.contains("the program's own default"));
        assert!(text.lines().any(|l| l == "3"), "three leases in the synthetic lease file");
    }

    #[test]
    fn a_new_range_changes_the_profile_and_restarts_the_access_point_too() {
        let proposal = propose(&adopted(), &[("first", "10.77.0.100"), ("last", "10.77.0.200"), ("lease_seconds", "3600")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        assert_eq!(
            shown(&proposal),
            [
                "nmcli connection modify wick-lan ipv4.shared-dhcp-range 10.77.0.100,10.77.0.200 ipv4.shared-dhcp-lease-time 3600",
                "nmcli connection up wick-lan",
                "systemctl restart hostapd@wlp3s0.service",
            ]
        );
        let step = &proposal.plan().steps[0];
        assert!(step.undo[0].shown().ends_with("ipv4.shared-dhcp-range '' ipv4.shared-dhcp-lease-time 0"));
        assert!(step.notice.as_deref().is_some_and(|n| n.contains("Wi-Fi devices too")));
        assert_eq!(step.impact, Impact::High);
    }

    #[test]
    fn a_fixed_address_writes_the_dnsmasq_file_and_is_low_impact() {
        let proposal = propose(&adopted(), &[("fixed", "02:00:00:00:00:0d 10.77.0.50 pixel-9")]);
        assert!(proposal.is_ready(), "{:?}", proposal.problems());
        let step = &proposal.plan().steps[0];
        assert!(step.commands[0].shown().contains("dhcp-host=02:00:00:00:00:0d,10.77.0.50,pixel-9"));
        assert_eq!(step.impact, Impact::Low);
    }

    #[test]
    fn nothing_changed_means_nothing_to_run() {
        let proposal = propose(&adopted(), &[("lease_seconds", "0")]);
        assert!(proposal.is_ready() && proposal.plan().is_empty());
    }

    #[test]
    fn the_fixed_file_reads_back_what_it_wrote() {
        let fixed = vec![Fixed { mac: "02:00:00:00:00:0d".into(), address: "10.77.0.50".into(), name: "pixel-9".into() }];
        assert_eq!(parse_fixed_file(&fixed_file(&fixed)), fixed);
    }
}
